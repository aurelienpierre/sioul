// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Projects: every matter you follow, in one list.
//!
//! A project is work for a client, its time billable, or a matter of your
//! own: a tax return, a health-cover request, a bill to contest. Its detailed
//! record lives outside Sioul, in your notes folder: Markdown files you own
//! (an Obsidian vault, a git repository, a folder of notes). Sioul reads one
//! file at its root, `sioul-projects.toml`, which names each project, points
//! at its files, and says which mail belongs to it (docs/notes-folder.md).
//! Sioul links to the record; it never owns it.
//!
//! The file's first name was `sioul-cases.toml`, its tables `[[case]]`. Both
//! names are still read, and writing keeps the names a file already has, so
//! that a device not yet updated reads it as before. Renaming it is the
//! person's choice, made once every device is updated (`rename_file`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::areas::Area;
use crate::card::Card;
use crate::text::{contains_word, fold};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table};

/// The projects' file, at the root of the notes folder.
pub const FILE: &str = "sioul-projects.toml";
/// The file's first name: still read when only it is there (`file_in`).
pub const OLD_FILE: &str = "sioul-cases.toml";
/// The copy of the old file that renaming keeps beside the new one (`rename_file`).
pub const BEFORE_RENAME: &str = "sioul-cases.toml.before-rename";
/// The table each project is written in: `[[project]]`.
const TABLE: &str = "project";
/// The table's first name, `[[case]]`: a file written before keeps it.
const OLD_TABLE: &str = "case";

/// The projects' file of a notes folder: `sioul-projects.toml`, or
/// `sioul-cases.toml` when only that one is there. With neither, the new
/// name: the first project made makes it.
pub fn file_in(root: &Path) -> PathBuf {
    let (new, old) = (root.join(FILE), root.join(OLD_FILE));
    if !new.present() && old.present() { old } else { new }
}

/// Both files are in the notes folder: `sioul-projects.toml` is read, and
/// `sioul-cases.toml` is left as it is (Settings says so).
pub fn both_in(root: &Path) -> bool {
    root.join(FILE).present() && root.join(OLD_FILE).present()
}

/// Only the file's first name is there: Settings offers to rename it.
pub fn only_old_in(root: &Path) -> bool {
    !root.join(FILE).present() && root.join(OLD_FILE).present()
}

#[derive(Debug, Deserialize)]
struct Manifest {
    #[serde(rename = "project", default)]
    projects: Vec<Project>,
    /// The table's first name, `[[case]]`.
    #[serde(rename = "case", default)]
    older: Vec<Project>,
}

/// The projects a file's text names, under either table's name.
fn read_projects(text: &str) -> Result<Vec<Project>, toml::de::Error> {
    let manifest: Manifest = toml::from_str(text)?;
    let mut projects = manifest.projects;
    projects.extend(manifest.older);
    Ok(projects)
}

/// One project, as its file describes it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Project {
    /// Short and stable: tasks, events and notes refer to it (RFC 9253 REFID).
    pub id: String,
    pub title: String,
    /// Files of the record, relative to the notes folder's root.
    #[serde(default)]
    pub files: Vec<String>,
    /// "open", "waiting" or "closed"; free text is kept as written. Where it
    /// stands is read by `Project::state`: a word no Sioul knows reads as
    /// closed, never as open.
    #[serde(default)]
    pub status: Option<String>,
    /// Put away (`archived = true`, beside `status = "closed"`): done and out
    /// of every list and picker (`State::Archived`). Written beside "closed"
    /// rather than as a status of its own, so that a device still on an older
    /// Sioul, which knows "closed" and not this key, reads an archived project
    /// as closed, never as open. Read only with "closed": a project an older
    /// device opened again is open.
    #[serde(default)]
    pub archived: bool,
    /// Which mail belongs here: a message matches if any route matches.
    #[serde(rename = "route", default)]
    pub routes: Vec<Route>,
    /// "project" for work done for a client, its time billable; unsaid for a
    /// matter of your own (housing, health, a trip).
    #[serde(default)]
    pub kind: Option<String>,
    /// Who it is for: a name, or a contact's address ("sioul:contact/…").
    #[serde(default)]
    pub client: Option<String>,
    /// An hour's fee; the invoice settings' when unsaid.
    #[serde(default)]
    pub rate: Option<f64>,
    /// The budget its invoices are expected in.
    #[serde(default)]
    pub budget: Option<String>,
    /// What it is for (docs/areas.md): the areas' words, `work`, `admin`,
    /// `leisure`, joined by `+` ("admin+leisure"); "personal", the word of
    /// an older Sioul, reads as admin and leisure (`Project::area_of`).
    #[serde(default)]
    pub area: Option<String>,
    /// Open to AI agents (`ai = true`): an agent connected with `sioul mcp`
    /// reads its things and writes into it (`consent`, docs/ai.md). A new
    /// project is written open only when its maker says so, with the
    /// profile's default (`agents::opens_unsaid`, rule 5 of 15 December
    /// 2026; `save_project` keeps closed one said nothing of); absent reads
    /// closed, so that a file written before, or by an older Sioul, opens
    /// nothing it did not open.
    #[serde(default)]
    pub ai: bool,
    /// Its models of task (`[[project.model]]`): what a task made of a
    /// message is, which a route that makes tasks points at (`Route::makes`;
    /// docs/notes-folder.md, "Routes that make tasks"). Read leniently: a
    /// model that does not read is left out, never the whole file.
    #[serde(rename = "model", default, deserialize_with = "models_of")]
    pub models: Vec<Model>,
    /// What should be true when it is done (`outcome`): one optional line,
    /// the first of "Where things stand" on its page; unsaid when its title
    /// says it already. Read leniently, as every key below: a value of
    /// another type than text is read as its text, never the whole file
    /// lost.
    #[serde(default, deserialize_with = "text_of")]
    pub outcome: Option<String>,
    /// What it waits for, said by hand where none of its tasks says it
    /// (`waiting_for`): "The landlord's answer". Its tasks say it first
    /// (`projectview::Standing`).
    #[serde(default, deserialize_with = "text_of")]
    pub waiting_for: Option<String>,
    /// When to look at it again (`look_again`), a local date
    /// ("2026-12-20"): the person's own date, beside what it waits for.
    #[serde(default, deserialize_with = "text_of")]
    pub look_again: Option<String>,
    /// Its main note or file (`record`): a path in the notes folder
    /// ("Housing/lease.md", a folder ending in "/"), or a whole path on this
    /// device; shown first on its page. Its other files are `files`.
    #[serde(default, deserialize_with = "text_of")]
    pub record: Option<String>,
    /// Who helps with it (`helper`): a card's address (`sioul:contact/<UID>`),
    /// kept when a page is made for them (`dossier`).
    #[serde(default, deserialize_with = "text_of")]
    pub helper: Option<String>,
    /// What that page holds (`dossier_parts`), the parts' ids joined by "+"
    /// (`dossier::PARTS`, and `dossier::HIDE_NUMBERS`); unsaid, every part.
    #[serde(default, deserialize_with = "text_of")]
    pub dossier_parts: Option<String>,
    /// When it was made (`created`), "2026-12-16T21:30:00Z", written once by
    /// the Sioul that made it; unsaid for a project made before 0.6 or by
    /// hand: such a project sorts last, its date never guessed.
    #[serde(default, deserialize_with = "text_of")]
    pub created: Option<String>,
    /// When it last changed (`changed`), renewed by every writer of its entry
    /// that changes it (`touch`); unsaid until it first changes.
    #[serde(default, deserialize_with = "text_of")]
    pub changed: Option<String>,
}

/// A key's text, whatever TOML type it was written in (a date written bare,
/// `look_again = 2026-12-20`, a number): never a file that no longer reads
/// for one value written by hand. Empty text reads as unsaid.
fn text_of<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let text = match toml::Value::deserialize(deserializer)? {
        toml::Value::String(text) => Some(text),
        toml::Value::Datetime(date) => Some(date.to_string()),
        toml::Value::Integer(n) => Some(n.to_string()),
        toml::Value::Float(n) => Some(n.to_string()),
        toml::Value::Boolean(_) | toml::Value::Array(_) | toml::Value::Table(_) => None,
    };
    Ok(text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty()))
}

/// The business days a new model's form is filled with
/// (`routetasks::BUSINESS_DAYS`), and a model's value when its file does not say them.
pub const BUSINESS_DAYS: u32 = 3;

/// A model of task, on its project (`[[project.model]]`): what a task made
/// of a message is (its list, the date asked, its first estimate, its title's
/// prefix, the supplies it will use), apart from what makes it (a route's
/// `makes`; later, a shop's orders), so that two routes may use one model.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Model {
    /// Short, stable, unique among the project's models.
    pub id: String,
    /// "Send a gift card".
    pub name: String,
    /// The task list its tasks go into, "account/id"; "" for the usual one.
    pub list: String,
    /// Put in front of each task's title ("Send:"); "" for none.
    pub prefix: String,
    /// The date asked: so many business days after the mail came
    /// (`routetasks::date_asked`). Required; none when a file written by
    /// hand leaves it out or says no number: the first business day after
    /// the mail, and the route's line says it is missing.
    pub business_days: Option<u32>,
    /// The first estimate, in minutes; none unsaid.
    pub estimate: Option<u32>,
    /// What each task plans to use (`supplies::PLANNED`).
    pub supplies: Vec<crate::supplies::Use>,
}

/// A model as its table says it; none without an id.
fn model_of(value: &toml::Value) -> Option<Model> {
    let table = value.as_table()?;
    let text = |key: &str| table.get(key).and_then(toml::Value::as_str).map(|s| s.trim().to_string()).unwrap_or_default();
    let number = |key: &str| table.get(key).and_then(toml::Value::as_integer).and_then(|n| u32::try_from(n).ok());
    let id = text("id");
    if id.is_empty() {
        return None;
    }
    let supplies = table
        .get("supplies")
        .and_then(toml::Value::as_array)
        .map(|list| list.iter().filter_map(|u| u.clone().try_into::<crate::supplies::Use>().ok()).filter(|u| crate::supplies::is_id(&u.id) && u.quantity >= crate::supplies::Qty::ZERO).collect())
        .unwrap_or_default();
    let prefix = table.get("prefix").and_then(toml::Value::as_str).unwrap_or_default().to_string();
    Some(Model { id, name: text("name"), list: text("list"), prefix, business_days: number("business_days"), estimate: number("estimate").filter(|m| *m > 0), supplies: crate::supplies::merged(supplies) })
}

/// The models of a project's file, each read alone (`model_of`).
fn models_of<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Model>, D::Error> {
    let values: Vec<toml::Value> = match toml::Value::deserialize(deserializer)? {
        toml::Value::Array(list) => list,
        _ => Vec::new(),
    };
    Ok(values.iter().filter_map(model_of).collect())
}

/// A route's `makes`, when it says a word; anything else, none.
fn makes_of<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(toml::Value::deserialize(deserializer)?.as_str().map(|s| s.trim().to_string()).unwrap_or_default())
}

impl Project {
    /// One of its models, by id.
    pub fn model(&self, id: &str) -> Option<&Model> {
        (!id.is_empty()).then(|| self.models.iter().find(|m| m.id == id)).flatten()
    }

    /// Where it stands (`state_of`).
    pub fn state(&self) -> State {
        state_of(self.status.as_deref(), self.archived)
    }

    /// Open or waiting: in the lists and pickers, its routes bringing mail in (`State::is_current`).
    pub fn is_current(&self) -> bool {
        self.state().is_current()
    }

    /// Work done for a client: its time can be billed.
    pub fn is_for_client(&self) -> bool {
        self.kind.as_deref() == Some("project")
    }

    /// What it is for (docs/areas.md), as `mailbox::area_of` says an
    /// address's and `Budget::area_of` a budget's: what its record says
    /// (`form_area`), and nothing else. A client says nothing of what a
    /// project is (decided 3 December 2026: "clientless projects may also be
    /// personal, creative, artistic, etc. Don't assume admin if no client"):
    /// unsaid, none, with or without a client, whatever its tasks are for.
    /// Its tasks read it as one of their tags (`areas::TaskAreas`); the
    /// Projects and Time pages show a project that says none only when
    /// every area is ticked (issue #5, 8 December 2026: a new project with no
    /// purpose ticked was listed under Work).
    pub fn area_of(&self) -> Option<Area> {
        form_area(self.area.as_deref())
    }

    /// What its record says (`form_area`): the same as `area_of`.
    pub fn said_area(&self) -> Option<Area> {
        self.area_of()
    }

    /// The day to look at it again (`look_again`), when it reads as a date;
    /// a date and time written bare reads as its day.
    pub fn look_again_on(&self) -> Option<jiff::civil::Date> {
        self.look_again.as_deref().and_then(day_of)
    }
}

/// Whether a path names a place by itself rather than one within the notes
/// folder, read the same on every system: rooted (`/`, `\`), with a drive
/// (`C:`, `C:foo`) or a Windows prefix (`\\server\share`, `\\?\`).
/// `Path::is_absolute` alone says no to `/etc/hosts` on Windows (no drive),
/// and to `C:\x` elsewhere (a plain name there).
pub fn names_its_own_place(path: &str) -> bool {
    use std::path::Component;
    let path = path.trim();
    let given = Path::new(path);
    let drive = path.as_bytes().get(..2).is_some_and(|b| b[0].is_ascii_alphabetic() && b[1] == b':');
    path.starts_with(['/', '\\']) || drive || given.has_root() || given.is_absolute() || given.components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
}

/// Whether a path climbs out of where it starts: a `..` between either
/// separator, on every system.
pub fn climbs_out(path: &str) -> bool {
    path.split(['/', '\\']).any(|part| part.trim() == "..") || Path::new(path).components().any(|c| matches!(c, std::path::Component::ParentDir))
}

/// A local date's day ("2026-12-20", or the day of "2026-12-20T09:00:00").
pub fn day_of(text: &str) -> Option<jiff::civil::Date> {
    let text = text.trim();
    text.get(..10).unwrap_or(text).parse().ok()
}

/// Where a project stands (`Project::state`): open and waiting are current,
/// in every list and picker; closed is done, its routes no longer bring new
/// mail into it, out of the list's default view and out of pickers; archived
/// is done and put away: out of every list and picker too, read-only in the
/// window, found by the Projects page's search and its "Archived" filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Open,
    Waiting,
    Closed,
    Archived,
}

impl State {
    /// Every state, in their order.
    pub const ALL: [State; 4] = [State::Open, State::Waiting, State::Closed, State::Archived];

    /// Its word, as the window and the agents name it.
    pub fn id(self) -> &'static str {
        match self {
            State::Open => "open",
            State::Waiting => "waiting",
            State::Closed => "closed",
            State::Archived => "archived",
        }
    }

    /// A state by its word ("" is open); none for a word that names none.
    pub fn parse(word: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.id() == word.trim()).or_else(|| word.trim().is_empty().then_some(State::Open))
    }

    /// Open or waiting: in the lists and pickers, its routes bringing mail in.
    pub fn is_current(self) -> bool {
        matches!(self, State::Open | State::Waiting)
    }
}

/// Where a project stands, from its `status` and `archived` keys: nothing,
/// "open" (and older words for it), open; "waiting", waiting; "closed",
/// closed, or archived beside `archived = true`; "archived", archived. Any
/// other word, one a newer Sioul or a hand wrote, reads as open (the owner's
/// word of 28 December 2026): a project is never closed, nor left out of the
/// lists and its mail, by a word this Sioul does not know.
pub fn state_of(status: Option<&str>, archived: bool) -> State {
    let word = status.unwrap_or_default().trim().to_lowercase();
    match word.as_str() {
        "waiting" | "en attente" => State::Waiting,
        "closed" if archived => State::Archived,
        "closed" | "fermé" | "clos" => State::Closed,
        "archived" | "archivé" => State::Archived,
        _ => State::Open,
    }
}

/// What a project's `status` and `archived` keys were, for an Undo
/// (`set_state`, `put_state_back`): as written, a word of a newer Sioul too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StateWas {
    pub status: Option<String>,
    pub archived: Option<bool>,
}

/// A project's state written into its table: open takes `status` out,
/// archived writes "closed" with `archived = true`, the others their word;
/// `archived` goes with any other state.
fn write_state(project: &mut Table, state: State) {
    use toml_edit::value;
    match state {
        State::Open => {
            project.remove("status");
        }
        State::Archived => project["status"] = value(State::Closed.id()),
        other => project["status"] = value(other.id()),
    }
    if state == State::Archived {
        project["archived"] = value(true);
    } else {
        project.remove("archived");
    }
}

/// A project's state changed in its file, in place, its other fields and the
/// file's comments kept; what its keys were, for `put_state_back`.
pub fn set_state(file: &Path, project_id: &str, state: State) -> Result<StateWas, String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let was = StateWas { status: project.get("status").and_then(Item::as_str).map(str::to_string), archived: project.get("archived").and_then(Item::as_bool) };
        let before = project.to_string();
        write_state(project, state);
        touch(project, &before);
        write_doc(file, &doc)?;
        Ok(was)
    })
}

/// A project's state put back as `set_state` found it (its Undo); nothing
/// when the project is gone.
pub fn put_state_back(file: &Path, project_id: &str, was: &StateWas) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let Some(project) = entry_mut(&mut doc, project_id) else { return Ok(()) };
        let before = project.to_string();
        match &was.status {
            Some(status) => project["status"] = toml_edit::value(status.as_str()),
            None => {
                project.remove("status");
            }
        }
        match was.archived {
            Some(archived) => project["archived"] = toml_edit::value(archived),
            None => {
                project.remove("archived");
            }
        }
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// What a project's record says it is for (its `area`), whatever its
/// client: its kinds (`area_words`: work, admin, personal, the older
/// creative and leisure read as personal) as the hours' areas
/// (`areas::Area::parse`): work's, admin's, and personal as admin and
/// leisure, your own time; none when unsaid, or in words no Sioul reads.
pub fn form_area(area: Option<&str>) -> Option<Area> {
    Area::parse(&area_words(area))
}

/// The kinds a project's form offers, in its order (`AreaSwitches.qml`'s
/// `kinds` for a project): work, your admin, personal. Creative and leisure,
/// offered until 12 December 2026, read as personal (`kind_of`) and are
/// written so at the file's next write (`kinds_migrated`).
/// « Ménage » (`household`, M4) comes after admin: a project of the home's
/// (a move, a renovation); an older Sioul reads it alone as nothing said.
pub const KINDS: [&str; 4] = ["work", "admin", "household", "personal"];

/// A word of a project's `area` as its kind (`KINDS`), French and older
/// words read as theirs: "creative", "leisure" and their words as personal;
/// "mixed" as itself (work and admin); none for a word no Sioul reads.
fn kind_of(word: &str) -> Option<&'static str> {
    match word.trim().to_lowercase().as_str() {
        "work" | "travail" | "pro" => Some("work"),
        "admin" | "démarches" | "demarches" => Some("admin"),
        "household" | "ménage" | "menage" => Some("household"),
        "personal" | "perso" | "personnel" => Some("personal"),
        // Kinds of their own until 12 December 2026: one personal kind now, your own time.
        "creative" | "créatif" | "creatif" | "créative" | "artistic" | "artistique" | "leisure" | "loisirs" | "fun" | "rest" => Some("personal"),
        "mixed" => Some("mixed"),
        _ => None,
    }
}

/// A project's words as its form shows them: the kinds it says
/// (`KINDS`, in their order, French and older words read as theirs:
/// `kind_of`), joined by "+"; "" for none, or for words no Sioul reads.
pub fn area_words(area: Option<&str>) -> String {
    let found: Vec<&str> = area.unwrap_or_default().split(['+', ',', ' ', '/']).filter_map(kind_of).collect();
    KINDS.iter().filter(|k| found.contains(k) || (found.contains(&"mixed") && (**k == "work" || **k == "admin"))).copied().collect::<Vec<_>>().join("+")
}

/// Whether a word of an `area` is one of the kinds left on 12 December
/// 2026 (creative, leisure and their words), which read as personal.
fn is_former_kind(word: &str) -> bool {
    kind_of(word) == Some("personal") && !matches!(word.trim().to_lowercase().as_str(), "personal" | "perso" | "personnel")
}

/// An `area` with the kinds left on 12 December 2026 written as personal
/// ("admin+leisure" → "admin+personal", "creative" → "personal"), each
/// other word kept as written, in its place, once; none when it holds none
/// of them. The hours it reads as do not change for a combined value with
/// admin (personal is admin and leisure); a lone creative or leisure, read
/// as personal since, comes in admin's hours too.
pub fn kind_migrated(area: &str) -> Option<String> {
    let words: Vec<&str> = area.split(['+', ',', ' ', '/']).map(str::trim).filter(|w| !w.is_empty()).collect();
    if !words.iter().any(|w| is_former_kind(w)) {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let word = if is_former_kind(word) { "personal".to_string() } else { word.to_string() };
        if !out.iter().any(|w| w.eq_ignore_ascii_case(&word) || (kind_of(w) == Some("personal") && word == "personal")) {
            out.push(word);
        }
    }
    Some(out.join("+"))
}

/// Every project's `area` in a file with the kinds left on 12 December
/// 2026 written as personal (`kind_migrated`), in place; the projects whose
/// `area` changed, by id. Done at each write of the file (`write_doc`), so
/// that it travels with a change the person made and every device reads the
/// same kinds; a device still on an older Sioul reads personal as admin and
/// leisure, as it always did.
fn kinds_migrated(doc: &mut DocumentMut) -> Vec<String> {
    let mut changed = Vec::new();
    for name in [TABLE, OLD_TABLE] {
        let Some(list) = doc.get_mut(name).and_then(Item::as_array_of_tables_mut) else { continue };
        for table in list.iter_mut() {
            let Some(new) = table.get("area").and_then(Item::as_str).and_then(kind_migrated) else { continue };
            changed.push(id_of(table).unwrap_or_default().to_string());
            // Its comment on the same line, and its spacing, kept.
            if let Some(value) = table.get_mut("area").and_then(Item::as_value_mut) {
                let decor = value.decor().clone();
                let mut written = toml_edit::Value::from(new);
                *written.decor_mut() = decor;
                *value = written;
            }
        }
    }
    changed
}

/// The projects' file with the kinds left on 12 December 2026 written as
/// personal (`kinds_migrated`), at once: the projects whose `area` changed,
/// by id; nothing written when none did.
pub fn migrate_kinds(file: &Path) -> Result<Vec<String>, String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let changed = kinds_migrated(&mut doc);
        if !changed.is_empty() {
            write_doc(file, &doc)?;
        }
        Ok(changed)
    })
}

/// What a record's `area` becomes when its form says `asked` (its kinds,
/// "work+creative"): none to write when the form gives back what it showed
/// of the record (`was`, `area_words`), so that an area the person did not
/// touch is never rewritten and a word another Sioul wrote stays; else the
/// kinds ticked, as the form gives them; "" to take the key out. A client
/// changes nothing of it (decided 3 December 2026).
pub fn area_written(was: Option<&str>, asked: &str) -> Option<String> {
    let asked = area_words(Some(asked));
    (area_words(was) != asked).then_some(asked)
}

/// A project as its form gives it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, Deserialize)]
pub struct ProjectEdit {
    pub title: String,
    /// "project" for work for a client, "" for one of yours.
    #[serde(default)]
    pub kind: String,
    /// Where it stands, by its word (`State::id`, "" for open); written only
    /// when it is another state than the file's (`save_project`).
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub client: String,
    /// 0 when unsaid.
    #[serde(default)]
    pub rate: f64,
    #[serde(default)]
    pub budget: String,
    /// What it is for, as the areas' switches give it ("admin+leisure"); ""
    /// for nothing ticked (`Project::area_of`). Written only when it differs
    /// from what the record says (`area_written`).
    #[serde(default)]
    pub area: String,
    /// Open to AI agents; unsaid (a form that does not show it), the file's value stays.
    #[serde(default)]
    pub ai: Option<bool>,
    /// What should be true when it is done, "" for unsaid (`Project::outcome`).
    /// Absent (a form or an agent that does not give it), the file's stays;
    /// so for the three below.
    #[serde(default)]
    pub outcome: Option<String>,
    /// What it waits for, said by hand; "" for nothing.
    #[serde(default)]
    pub waiting_for: Option<String>,
    /// When to look at it again, "2026-12-20"; "" for no day. Anything else
    /// is refused, nothing written (`save_project`).
    #[serde(default)]
    pub look_again: Option<String>,
    /// Its main note or file: a path in the notes folder, or a whole path
    /// outside it; "" for none (`Project::record`).
    #[serde(default)]
    pub record: Option<String>,
    /// Who helps with it, a card's address; "" for nobody (`Project::helper`).
    #[serde(default)]
    pub helper: Option<String>,
    /// What the page made for them holds; "" for every part (`Project::dossier_parts`).
    #[serde(default)]
    pub dossier_parts: Option<String>,
    /// When it was made, an instant ("2026-12-16T21:30:00Z") or a day; given,
    /// it is written as given (an import, an agent setting history); absent,
    /// the file's stays, and a new project takes now.
    #[serde(default)]
    pub created: Option<String>,
    /// When it last changed, as `created`; absent, a save that changes the
    /// entry writes now (`touch`).
    #[serde(default)]
    pub changed: Option<String>,
}

impl ProjectEdit {
    /// A project as its form shows it.
    pub fn of(project: &Project) -> ProjectEdit {
        ProjectEdit {
            title: project.title.clone(),
            kind: project.kind.clone().unwrap_or_default(),
            // Where it stands, as the form's choices name it ("" for open).
            status: Some(project.state()).filter(|s| *s != State::Open).map(|s| s.id().to_string()).unwrap_or_default(),
            client: project.client.clone().unwrap_or_default(),
            rate: project.rate.unwrap_or(0.0),
            budget: project.budget.clone().unwrap_or_default(),
            area: area_words(project.area.as_deref()),
            ai: Some(project.ai),
            outcome: Some(project.outcome.clone().unwrap_or_default()),
            waiting_for: Some(project.waiting_for.clone().unwrap_or_default()),
            look_again: Some(project.look_again.clone().unwrap_or_default()),
            record: Some(project.record.clone().unwrap_or_default()),
            helper: Some(project.helper.clone().unwrap_or_default()),
            dossier_parts: Some(project.dossier_parts.clone().unwrap_or_default()),
            created: Some(project.created.clone().unwrap_or_default()),
            changed: Some(project.changed.clone().unwrap_or_default()),
        }
    }
}

/// One line of text as a project's keys keep it: its lines joined by a
/// space, trimmed.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A key of text written as the form or an agent says it: none, nothing
/// written; "", taken out; the same text as the file's, left as it is (its
/// line's comment kept); else written.
fn put_text(project: &mut Table, key: &str, text: Option<&str>) {
    let Some(text) = text else { return };
    // Lines joined, except for a path, which is kept as typed but for its ends.
    let text = if key == "record" { text.trim().to_string() } else { one_line(text) };
    if text.is_empty() {
        project.remove(key);
    } else if project.get(key).and_then(Item::as_str) != Some(text.as_str()) {
        project[key] = toml_edit::value(text);
    }
}

/// A day to look again as asked: "" or a date; anything else refused.
fn look_again_checked(asked: Option<&str>) -> Result<(), String> {
    match asked.map(str::trim).filter(|d| !d.is_empty()) {
        Some(day) if day_of(day).is_none() || day.len() != 10 => Err(format!("“{day}” is no date: a day to look again is written as 2026-12-20.")),
        _ => Ok(()),
    }
}

/// A project's instant as asked: "" (unsaid), an instant (RFC 3339) or a day; anything else refused.
fn instant_checked(key: &str, asked: Option<&str>) -> Result<(), String> {
    match asked.map(str::trim).filter(|d| !d.is_empty()) {
        Some(when) if when.parse::<jiff::Timestamp>().is_err() && (day_of(when).is_none() || when.len() != 10) => Err(format!("“{when}” is no date: `{key}` is written as 2026-12-16T21:30:00Z, or a day as 2026-12-16.")),
        _ => Ok(()),
    }
}

/// Now, as a project's stamps say it: "2026-12-16T21:30:00Z".
fn stamp_now() -> String {
    crate::zone::now().timestamp().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// A project's entry changed by a writer (its text before, `before`): its
/// `changed` renewed; nothing when the writer left it as it was, so that a
/// save of the same values is no change.
fn touch(project: &mut Table, before: &str) {
    if project.to_string() != before {
        // Last among the entry's keys, so that the keys a writer puts side by side stay so.
        project.remove("changed");
        project.insert("changed", toml_edit::value(stamp_now()));
    }
}

/// A short, stable id from a title: "Studio Lumen — site" → "studio-lumen-site";
/// another number when it is taken.
pub fn new_id(title: &str, taken: &[String]) -> String {
    let folded: String = crate::text::fold(title).into_iter().collect();
    let mut id = String::new();
    for c in folded.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c);
        } else if !id.ends_with('-') && !id.is_empty() {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-').chars().take(40).collect::<String>();
    let id = if id.is_empty() { "project".to_string() } else { id };
    let mut candidate = id.clone();
    let mut n = 2;
    while taken.iter().any(|t| t == &candidate) {
        candidate = format!("{id}-{n}");
        n += 1;
    }
    candidate
}

/// The file's text as toml_edit holds it, comments and all. A file not there
/// yet reads as empty when `missing_empty`; one there but unreadable (its
/// rights, an encoding other than UTF-8) is an error: written over, every
/// project would go.
fn read_doc(file: &Path, missing_empty: bool) -> Result<DocumentMut, String> {
    let fail = |e: String| format!("{}: {e}", file.display());
    // Not there while its folder is: nothing yet; its folder missing, or empty beside an earlier copy: said (`files::read_list`).
    let text = match crate::files::read_list(file) {
        Ok(Some(text)) => text,
        Ok(None) if missing_empty => String::new(),
        Ok(None) => return Err(fail("no projects' list yet".into())),
        Err(e) => return Err(fail(e.to_string())),
    };
    text.parse().map_err(|e: toml_edit::TomlError| fail(e.to_string()))
}

/// Writes the file whole, through a file beside it, so that it is never half
/// written; the kinds left on 12 December 2026 written as personal on the
/// way (`kinds_migrated`).
fn write_doc(file: &Path, doc: &DocumentMut) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    let temporary = file.with_extension("toml.new");
    let mut doc = doc.clone();
    kinds_migrated(&mut doc);
    crate::files::write_whole(file, &temporary, crate::files::list_text(doc.to_string())).map_err(fail)?;
    crate::changes::said(crate::changes::Kind::Projects);
    Ok(())
}

/// The table a file's new projects go in: the one it has, `[[project]]` or
/// `[[case]]`. A file with neither gets `[[case]]` under its first name, so
/// that an older Sioul still reads it, and `[[project]]` otherwise.
fn table_of(doc: &DocumentMut, file: &Path) -> &'static str {
    if doc.contains_key(TABLE) {
        TABLE
    } else if doc.contains_key(OLD_TABLE) || file.file_name().is_some_and(|name| name == OLD_FILE) {
        OLD_TABLE
    } else {
        TABLE
    }
}

fn id_of(table: &Table) -> Option<&str> {
    table.get("id").and_then(Item::as_str)
}

/// Every project's id in the file, under either table's name.
fn ids_in(doc: &DocumentMut) -> Vec<String> {
    [TABLE, OLD_TABLE].iter().filter_map(|name| doc.get(name).and_then(Item::as_array_of_tables)).flat_map(|list| list.iter()).filter_map(|t| id_of(t).map(str::to_string)).collect()
}

/// A project's entry in the file, whichever table holds it.
fn entry_mut<'d>(doc: &'d mut DocumentMut, id: &str) -> Option<&'d mut Table> {
    let name = [TABLE, OLD_TABLE].into_iter().find(|name| doc.get(name).and_then(Item::as_array_of_tables).is_some_and(|list| list.iter().any(|t| id_of(t) == Some(id))))?;
    doc.get_mut(name)?.as_array_of_tables_mut()?.iter_mut().find(|t| id_of(t) == Some(id))
}

/// Writes a project's fields from its form, in place, its comments and routes
/// kept; a new project (`id` not there yet) goes at the end, and an empty
/// `id` is made from its title. Returns its id. `file` is the notes folder's
/// projects' file (`file_in`): a file not there yet is made.
pub fn save_project(file: &Path, id: &str, edit: &ProjectEdit) -> Result<String, String> {
    look_again_checked(edit.look_again.as_deref())?;
    instant_checked("created", edit.created.as_deref())?;
    instant_checked("changed", edit.changed.as_deref())?;
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(file, || {
        use toml_edit::{ArrayOfTables, value};
        let fail = |e: String| format!("{}: {e}", file.display());
        let mut doc = read_doc(file, true)?;
        let taken = ids_in(&doc);
        let id = if id.is_empty() { new_id(&edit.title, &taken) } else { id.to_string() };
        let new = !taken.contains(&id);
        if new {
            let name = table_of(&doc, file);
            let list = doc.entry(name).or_insert(Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| fail(format!("`{name}` is not a list of tables")))?;
            let mut table = Table::new();
            table["id"] = value(id.as_str());
            list.push(table);
        }
        let project = entry_mut(&mut doc, &id).ok_or_else(|| fail(format!("no project {id}")))?;
        let before = project.to_string();
        project["title"] = value(edit.title.trim());
        // What it is for: only what the switches changed (`area_written`), so that a save never
        // takes out a word another Sioul wrote and this one reads the same.
        let area = area_written(project.get("area").and_then(Item::as_str), edit.area.trim());
        // Where it stands: written only when the form asks another state than the one it read
        // (`state_of`), so that a word a newer Sioul wrote stays; a word no state names, as written.
        let was = state_of(project.get("status").and_then(Item::as_str), project.get("archived").and_then(Item::as_bool).unwrap_or(false));
        match State::parse(&edit.status) {
            Some(asked) if asked == was => {}
            Some(asked) => write_state(project, asked),
            None => {
                project["status"] = value(edit.status.trim());
                project.remove("archived");
            }
        }
        for (key, text) in [("kind", edit.kind.trim()), ("client", edit.client.trim()), ("budget", edit.budget.trim())] {
            if text.is_empty() {
                project.remove(key);
            } else {
                project[key] = value(text);
            }
        }
        match area.as_deref() {
            None => {}
            Some("") => {
                project.remove("area");
            }
            Some(text) => project["area"] = value(text),
        }
        if edit.rate > 0.0 {
            project["rate"] = value(edit.rate);
        } else {
            project.remove("rate");
        }
        // Where things stand, said by hand: only what the form or the agent gives.
        put_text(project, "outcome", edit.outcome.as_deref());
        put_text(project, "waiting_for", edit.waiting_for.as_deref());
        put_text(project, "look_again", edit.look_again.as_deref());
        // A note's address ("sioul:note/Housing/lease.md", a chooser's) is written as its path.
        let record = edit.record.as_deref().map(|r| crate::notes::path_of(r.trim()).unwrap_or_else(|| r.to_string()));
        put_text(project, "record", record.as_deref());
        put_text(project, "helper", edit.helper.as_deref());
        put_text(project, "dossier_parts", edit.dossier_parts.as_deref());
        // A new project opens to agents unless its form says otherwise (since
        // 0.5.2); one written before keeps what its file says.
        // A new project its form or its maker said nothing of stays closed (the owner's rule 5 of
        // 15 December 2026): whoever makes one (the window, an agent, a route) says the profile's
        // default (`agents::opens_unsaid`), never this file's writer.
        if let Some(open) = edit.ai.or(new.then_some(false)) {
            write_ai(project, open);
        }
        // Its stamps: as given, else a new project made now, and changed now when the save changed it.
        put_text(project, "created", edit.created.as_deref());
        if new && project.get("created").is_none() {
            project["created"] = value(stamp_now());
        }
        match edit.changed.as_deref().map(str::trim) {
            Some(given) if !given.is_empty() && project.get("changed").and_then(Item::as_str) != Some(given) => {
                project.remove("changed");
                project.insert("changed", value(given));
            }
            _ => touch(project, &before),
        }
        write_doc(file, &doc)?;
        Ok(id)
    })
}

/// A project open to AI agents says so (`ai = true`); a closed one says
/// nothing, as every project is closed until opened.
fn write_ai(project: &mut Table, open: bool) {
    if open {
        project["ai"] = toml_edit::value(true);
    } else {
        project.remove("ai");
    }
}

/// Who helps with a project and what the page made for them holds
/// (`Project::helper`, `Project::dossier_parts`), kept in its entry, in place;
/// the same values again write nothing.
pub fn set_helper(file: &Path, project_id: &str, helper: &str, parts: &str) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        put_text(project, "helper", Some(helper));
        put_text(project, "dossier_parts", Some(parts));
        if project.to_string() == before {
            return Ok(());
        }
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// Says what a project waits for and the day to look at it again, in its
/// file, in place; "" takes the line out.
pub fn set_waiting(file: &Path, project_id: &str, waiting_for: &str, look_again: &str) -> Result<(), String> {
    look_again_checked(Some(look_again))?;
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        put_text(project, "waiting_for", Some(waiting_for));
        put_text(project, "look_again", Some(look_again));
        if project.to_string() == before {
            return Ok(());
        }
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// Opens a project to AI agents, or closes it, in its file, in place: its
/// other fields and the file's comments stay. The sharing carries the
/// project's entry, so the choice holds on every device.
pub fn set_ai(file: &Path, project_id: &str, open: bool) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        write_ai(project, open);
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// Renames the file's first name, `sioul-cases.toml`, to
/// `sioul-projects.toml`, and its `[[case]]` tables to `[[project]]`, in one
/// write: every field, route and comment kept, and checked to be so before
/// anything is written. The old file stays beside the new one, as
/// `sioul-cases.toml.before-rename`. Never done by itself: an older Sioul
/// reads only the first name, so the person chooses when (Settings ▸ Your
/// folder and sharing). Refused when `sioul-projects.toml` is already there.
/// Returns where the old file was kept.
pub fn rename_file(root: &Path) -> Result<PathBuf, String> {
    let (old, new) = (root.join(OLD_FILE), root.join(FILE));
    if new.present() {
        return Err(format!("{}: already there; {OLD_FILE} is left as it is.", new.display()));
    }
    let text = crate::files::read_to_string(&old).map_err(|e| format!("{}: {e}", old.display()))?;
    let fail = |e: String| format!("{}: {e}", old.display());
    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| fail(e.to_string()))?;
    if let Some(older) = doc.remove(OLD_TABLE) {
        let Item::ArrayOfTables(older) = older else { return Err(fail(format!("`{OLD_TABLE}` is not a list of tables"))) };
        match doc.get_mut(TABLE) {
            None => {
                doc.insert(TABLE, Item::ArrayOfTables(older));
            }
            Some(Item::ArrayOfTables(list)) => {
                for table in older.iter() {
                    list.push(table.clone());
                }
            }
            Some(_) => return Err(fail(format!("`{TABLE}` is not a list of tables"))),
        }
    }
    let renamed = doc.to_string();
    // Nothing lost: the same projects in the same order, every field the
    // same, and the rest of the file as it was.
    let before: toml::Table = text.parse().map_err(|e: toml::de::Error| fail(e.to_string()))?;
    let after: toml::Table = renamed.parse().map_err(|e: toml::de::Error| fail(e.to_string()))?;
    let split = |mut table: toml::Table| {
        let mut list = match table.remove(TABLE) {
            Some(toml::Value::Array(list)) => list,
            _ => Vec::new(),
        };
        if let Some(toml::Value::Array(older)) = table.remove(OLD_TABLE) {
            list.extend(older);
        }
        (list, table)
    };
    if split(before) != split(after) {
        return Err(fail("renaming it would change what it says: it is left as it is".into()));
    }
    crate::files::write(new.with_extension("toml.new"), &renamed).map_err(|e| fail(e.to_string()))?;
    crate::files::rename(new.with_extension("toml.new"), &new).map_err(|e| format!("{}: {e}", new.display()))?;
    crate::changes::said(crate::changes::Kind::Projects);
    let kept = (1..)
        .map(|n| if n == 1 { root.join(BEFORE_RENAME) } else { root.join(format!("{BEFORE_RENAME}-{n}")) })
        .find(|path| !path.present())
        .unwrap_or_else(|| root.join(BEFORE_RENAME));
    crate::files::rename(&old, &kept).map_err(|e| fail(e.to_string()))?;
    Ok(kept)
}

/// A route matches when every list it fills has at least one match.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Route {
    /// A rule of the list does its work now (`wiring::migrate`: a rule whose
    /// `origin` names this route): never run as a route here, its words kept
    /// for a device on an older Sioul, which goes on running it. Not written.
    #[serde(skip)]
    pub retired: bool,
    /// Its id, given when it is written (`set_routes`, `ids::new`): an edit
    /// of it names it so, and one route changed on two devices stays one
    /// (`settings::rebased_by`). "" for one written before 10 November 2026,
    /// by an older Sioul or by hand, which takes one at its next edit.
    #[serde(default)]
    pub id: String,
    /// The sender's domain or any of its subdomains: "finances.example" covers "dgfip.finances.example".
    #[serde(default)]
    pub from_domains: Vec<String>,
    #[serde(default)]
    pub from_addresses: Vec<String>,
    /// Whole words or phrases, case and accents ignored.
    #[serde(default)]
    pub subject_contains: Vec<String>,
    #[serde(default)]
    pub text_contains: Vec<String>,
    /// Words in an attachment's file name: "devis", "facture", ".ics".
    #[serde(default)]
    pub attachment_contains: Vec<String>,
    /// The model of task it makes of each message it takes (`Model::id`,
    /// among its project's); "" for none (`routetasks`).
    #[serde(default, deserialize_with = "makes_of")]
    pub makes: String,
    /// Kept a route by your word (the Undo of the routes' fold,
    /// `wiring::migrate::unfold_routes_here`): no fold makes it a rule by
    /// itself; your project's mail card, or the Rules page's conversion,
    /// still does. Written by `keep_routes`, kept by every edit of the route.
    #[serde(default)]
    pub stays: bool,
}

/// Which field of a message matched a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RouteField {
    SenderDomain,
    Sender,
    Subject,
    Text,
    Attachment,
    /// Not a route: a message of the same conversation belongs to the project.
    Thread,
}

/// Whether a file name holds a word, case and accents aside: names are not prose.
fn name_contains(name: &str, word: &str) -> bool {
    let folded = |s: &str| fold(s.trim()).into_iter().flat_map(char::to_lowercase).collect::<String>();
    let word = folded(word);
    !word.is_empty() && folded(name).contains(&word)
}

/// One condition of a route that a message met: the field and the value it matched.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RouteMatch {
    pub field: RouteField,
    pub value: String,
}

impl Route {
    /// What in the card this route matched; none if it does not take the card.
    pub fn explain(&self, card: &Card) -> Option<Vec<RouteMatch>> {
        if self.is_empty() || self.retired {
            return None;
        }
        let domain = card.sender_domain().unwrap_or("");
        let address = card.from_address.as_deref().unwrap_or("");
        let checks = [
            any_match(&self.from_domains, |d| domain_matches(domain, d), RouteField::SenderDomain),
            any_match(&self.from_addresses, |a| address.eq_ignore_ascii_case(a), RouteField::Sender),
            any_match(&self.subject_contains, |w| contains_word(&card.subject, w), RouteField::Subject),
            any_match(&self.text_contains, |w| contains_word(&card.excerpt, w), RouteField::Text),
            any_match(&self.attachment_contains, |w| card.attachments.iter().any(|name| name_contains(name, w)), RouteField::Attachment),
        ];
        let mut matched = Vec::new();
        for check in checks {
            match check {
                Check::Unused => {}
                Check::Matched(m) => matched.push(m),
                Check::Failed => return None,
            }
        }
        Some(matched)
    }

    /// Whether it names this sender (lower case), by its address or its
    /// domain, whatever its other words: one the project deals with.
    pub fn names_sender(&self, address: &str) -> bool {
        let domain = address.rsplit_once('@').map_or("", |(_, d)| d);
        self.from_addresses.iter().any(|a| a.trim().eq_ignore_ascii_case(address)) || self.from_domains.iter().any(|d| !domain.is_empty() && domain_matches(domain, d))
    }

    /// Whether a message with this sender and subject is taken, as far as
    /// they tell: a route that needs words in the text or an attachment never
    /// matches here (such mail is tied to its project when it arrives).
    pub fn takes_header(&self, address: &str, subject: &str) -> bool {
        if self.is_empty() || self.retired || !self.text_contains.is_empty() || !self.attachment_contains.is_empty() {
            return false;
        }
        let domain = address.rsplit_once('@').map_or("", |(_, d)| d);
        (self.from_domains.is_empty() || self.from_domains.iter().any(|d| domain_matches(domain, d)))
            && (self.from_addresses.is_empty() || self.from_addresses.iter().any(|a| address.eq_ignore_ascii_case(a)))
            && (self.subject_contains.is_empty() || self.subject_contains.iter().any(|w| contains_word(subject, w)))
    }

    fn is_empty(&self) -> bool {
        self.from_domains.is_empty()
            && self.from_addresses.is_empty()
            && self.subject_contains.is_empty()
            && self.text_contains.is_empty()
            && self.attachment_contains.is_empty()
    }

    /// Whether only the whole message tells: words in its text or an attachment.
    pub fn needs_body(&self) -> bool {
        !self.text_contains.is_empty() || !self.attachment_contains.is_empty()
    }
}

enum Check {
    Unused,
    Matched(RouteMatch),
    Failed,
}

fn any_match(list: &[String], test: impl Fn(&str) -> bool, field: RouteField) -> Check {
    if list.is_empty() {
        return Check::Unused;
    }
    list.iter()
        .find(|item| test(item))
        .map_or(Check::Failed, |item| Check::Matched(RouteMatch { field, value: item.clone() }))
}

/// "dgfip.finances.example" matches "finances.example"; "notfinances.example" does not.
fn domain_matches(domain: &str, pattern: &str) -> bool {
    let domain = domain.to_ascii_lowercase();
    let pattern = pattern.trim_start_matches('@').to_ascii_lowercase();
    domain == pattern || domain.ends_with(&format!(".{pattern}"))
}


/// The projects' list, and the notes folder their notes are named from.
#[derive(Debug, Clone)]
pub struct ProjectStore {
    /// Where the list is (`file_in`): Sioul's lists' folder.
    pub root: PathBuf,
    /// The notes folder a project's `files` are named from: `root` until
    /// this device's lists moved (`ProjectStore::open`).
    pub notes: PathBuf,
    pub projects: Vec<Project>,
    /// Messages tied to a project, by Message-ID (bare): by hand, or when they
    /// arrived. A reply in their conversation goes to the same project, from
    /// that conversation's own people only (`route`).
    pub ties: std::collections::BTreeMap<String, String>,
    /// Who wrote or received a tied message, asked when a message cites it
    /// (`with_people`); none known: a conversation brings in mail only from
    /// a sender the project's routes name.
    pub people: People,
}

/// Who took part in a message, by its bare Message-ID: the addresses of its
/// From, To and Cc, lower case (`people_in`), read from a copy whose sender
/// something proves; nothing when it is not found, or when no copy is
/// proven. A Message-ID this device's copies show from more than one sender
/// is contested (`contested`): it gives nobody, and no tie counts through it
/// (`ProjectStore::route`). Each asked once in the store's life.
#[derive(Clone, Default)]
pub struct People(Option<std::sync::Arc<dyn Fn(&str) -> Known + Send + Sync>>);

impl std::fmt::Debug for People {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "People(asked)" } else { "People(none)" })
    }
}

/// One copy of a message on this device, as `People` reads it: the address
/// its From shows, whether something proves that sender as the Porch judges
/// one (`MessageCopy::read`), and who took part.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageCopy {
    pub from: String,
    pub proven: bool,
    pub people: Vec<String>,
}

impl MessageCopy {
    /// A copy read from its header block, judged with the results its
    /// account trusts (`trusted_ids`) and your own domains' seals: proven
    /// when authenticated (`trust::authenticated`) and not disowned by its
    /// domain, as the Porch's sender is (a mailing list excused as there).
    pub fn read(raw: &[u8], trusted_ids: &[String], own_domains: &[String]) -> Option<MessageCopy> {
        let card = Card::from_bytes(raw)?;
        let sealers = crate::trust::sealers(trusted_ids, own_domains);
        let auth = crate::trust::read_auth_results(&card.headers, trusted_ids);
        let excused = card.is_list.then(|| crate::trust::list_excused(auth.as_ref(), &card.headers, &sealers)).flatten();
        let (trust, _) = crate::trust::judge_sender(auth.as_ref(), excused.as_ref(), card.sender_domain());
        let proven = trust != crate::trust::Trust::Forged && crate::trust::authenticated(auth.as_ref(), &card.headers, &sealers);
        Some(MessageCopy { from: card.from_address.clone().unwrap_or_default(), proven, people: people_in(raw) })
    }
}

/// What this device's copies of one Message-ID say (`People`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// Who took part, from the first proven copy; nobody when contested.
    pub people: Vec<String>,
    /// Its copies show more than one sender.
    pub contested: bool,
}

impl Known {
    /// From the copies of one Message-ID, the first ranked first.
    pub fn of(copies: &[MessageCopy]) -> Known {
        let senders: std::collections::BTreeSet<&str> = copies.iter().map(|c| c.from.as_str()).collect();
        if senders.len() > 1 {
            return Known { people: Vec::new(), contested: true };
        }
        Known { people: copies.iter().find(|c| c.proven).map(|c| c.people.clone()).unwrap_or_default(), contested: false }
    }
}

impl People {
    /// Asked of `lookup`, each Message-ID once: the people of a message
    /// known otherwise (one copy, proven).
    pub fn of(lookup: impl Fn(&str) -> Vec<String> + Send + Sync + 'static) -> People {
        People::of_copies(move |id| {
            let people = lookup(id);
            if people.is_empty() { Vec::new() } else { vec![MessageCopy { from: String::new(), proven: true, people }] }
        })
    }

    /// Asked of `lookup`, each Message-ID once: its copies, the first ranked first.
    pub fn of_copies(lookup: impl Fn(&str) -> Vec<MessageCopy> + Send + Sync + 'static) -> People {
        let asked: std::sync::Mutex<std::collections::HashMap<String, Known>> = std::sync::Mutex::default();
        People(Some(std::sync::Arc::new(move |id: &str| {
            if let Some(known) = asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(id) {
                return known.clone();
            }
            // Read outside the lock: another ask never waits for this one's files.
            let found = Known::of(&lookup(id));
            asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.to_string(), found.clone());
            found
        })))
    }

    /// From the mail folders of `config`'s accounts: at the first ask, their
    /// index made and the results each account trusts read (`mail_sources`,
    /// your own domains); each copy's header block read for its From, To
    /// and Cc, and judged (`MessageCopy::read`).
    pub fn of_mail(config: &crate::config::Config) -> People {
        struct Mail {
            roots: Vec<crate::mailindex::Root>,
            index: crate::mailindex::MailIndex,
            trusted: std::collections::BTreeMap<String, Vec<String>>,
            own_domains: Vec<String>,
        }
        let config = config.clone();
        let mail: std::sync::OnceLock<Mail> = std::sync::OnceLock::new();
        People::of_copies(move |id| {
            let mail = mail.get_or_init(|| {
                let roots = crate::mailindex::MailIndex::roots_of(&config);
                let index = crate::mailindex::MailIndex::build_ranked(&roots);
                let trusted = config.mail_sources().into_iter().filter_map(|src| src.account.map(|account| (account, src.trusted_ids))).collect();
                Mail { roots, index, trusted, own_domains: config.own_domains() }
            });
            mail.index
                .paths(id)
                .iter()
                .filter_map(|path| {
                    let raw = crate::mailcache::headers_of(path)?;
                    let account = mail.roots.iter().find(|root| path.starts_with(&root.path)).map(|root| root.account.as_str()).unwrap_or_default();
                    MessageCopy::read(&raw, mail.trusted.get(account).map(Vec::as_slice).unwrap_or_default(), &mail.own_domains)
                })
                .collect()
        })
    }

    /// Who took part in the message `id`; nothing when none is asked, it is
    /// not found, no copy of it is proven, or it is contested.
    pub fn get(&self, id: &str) -> Vec<String> {
        self.known(id).people
    }

    /// Whether this device's copies of the message `id` show more than one
    /// sender: then no tie by that id counts, and it gives nobody.
    pub fn contested(&self, id: &str) -> bool {
        self.known(id).contested
    }

    fn known(&self, id: &str) -> Known {
        self.0.as_ref().map(|lookup| lookup(id)).unwrap_or_default()
    }
}

/// The addresses of a header block's From, To and Cc, lower case.
pub fn people_in(raw: &[u8]) -> Vec<String> {
    let Some(headers) = mail_parser::MessageParser::default().parse_headers(raw) else { return Vec::new() };
    let mut out: Vec<String> = [headers.from(), headers.to(), headers.cc()].into_iter().flatten().flat_map(|a| a.iter()).filter_map(|a| a.address()).map(|a| a.trim().to_ascii_lowercase()).filter(|a| a.contains('@')).collect();
    out.sort();
    out.dedup();
    out
}

/// Who took part in a message read already: its From, To and Cc, lower case.
pub fn people_of_card(card: &Card) -> Vec<String> {
    let mut block = String::new();
    for name in ["From", "To", "Cc"] {
        for value in card.headers.all(name) {
            block.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    block.push_str("\r\n");
    let mut out = people_in(block.as_bytes());
    if let Some(from) = card.from_address.as_deref().map(|a| a.trim().to_ascii_lowercase()).filter(|a| a.contains('@'))
        && !out.contains(&from)
    {
        out.push(from);
    }
    out
}

/// A project a message was routed to, and what matched.
#[derive(Debug, Clone)]
pub struct Routing<'a> {
    pub project: &'a Project,
    pub matched: Vec<RouteMatch>,
}

impl ProjectStore {
    /// Reads the projects' file at the root of a notes folder
    /// (`file_in`: `sioul-projects.toml`, or `sioul-cases.toml`). No file
    /// yet in a folder that is there (a blank profile): no projects, never an
    /// error; the first project made writes it (`save_project`). The folder
    /// itself missing (a drive not plugged in) is said, never "no projects"
    /// (`files::read_list`), and never made by a write; a file there that
    /// does not read, or empty beside an earlier copy, stays an error, so
    /// that nothing is written over it.
    pub fn load(root: &Path) -> Result<ProjectStore, String> {
        let path = file_in(root);
        let text = match crate::files::read_list(&path) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let projects = read_projects(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut store = ProjectStore { root: root.to_path_buf(), notes: root.to_path_buf(), projects, ties: Default::default(), people: Default::default() };
        store.retire_converted(&crate::wiring::store::Rules::load(&crate::wiring::store::path()).unwrap_or_default());
        Ok(store)
    }

    /// The routes a rule of the list does the work of now, marked retired
    /// (`Route::retired`): any rule whose `origin` names the route by its id
    /// (`project/<project>/route/<id>`, or its task's), on, off or changed
    /// since; and any route of a project one of whose converted rules says
    /// exactly what the route says (the same "when", tying to that
    /// project), whatever id names it: a route given another id on another
    /// device, or none, is the same route. Such a route never acts here;
    /// only its rule does.
    pub fn retire_converted(&mut self, rules: &crate::wiring::store::Rules) {
        let parts = |origin: &str| -> Option<(String, String)> {
            match origin.split('/').collect::<Vec<_>>().as_slice() {
                ["project", project, "route", id] | ["project", project, "route", id, "task"] => Some(((*project).to_string(), (*id).to_string())),
                _ => None,
            }
        };
        let named: std::collections::BTreeSet<(String, String)> = rules.rules.iter().filter_map(|r| parts(&r.origin)).collect();
        // A converted route's rule, by its project: what it says.
        let said: Vec<(String, &crate::wiring::store::When)> = rules
            .rules
            .iter()
            .filter(|r| r.then.kind == "message" && r.then.action == "tie-to-project")
            .filter_map(|r| parts(&r.origin).map(|(project, _)| (project, &r.when)))
            .collect();
        for project in &mut self.projects {
            for route in &mut project.routes {
                let by_id = !route.id.is_empty() && named.contains(&(project.id.clone(), route.id.clone()));
                let when = crate::wiring::readers::when_of(route);
                let by_words = !when.conditions.is_empty() && said.iter().any(|(p, w)| *p == project.id && **w == when);
                route.retired = by_id || by_words;
            }
        }
    }

    /// The projects where this device keeps them (`Config::places`), their notes named from its notes folder.
    pub fn open(places: &crate::storage::Places) -> Result<ProjectStore, String> {
        let mut store = ProjectStore::load(&places.records)?;
        if let Some(notes) = &places.notes {
            store.notes.clone_from(notes);
        }
        Ok(store)
    }

    /// The file its projects are written to (`file_in`).
    pub fn file(&self) -> PathBuf {
        file_in(&self.root)
    }

    /// With the messages tied to projects, from the links Sioul keeps.
    pub fn with_ties(mut self, links: &crate::links::LocalLinks) -> ProjectStore {
        self.ties = crate::links::mail_projects(links);
        self
    }

    /// With who took part in the tied messages, read from this device's
    /// mail when a message cites one or bears one's id (`People::of_mail`,
    /// each copy judged with the results its account trusts): nothing is
    /// read before.
    pub fn with_people(mut self, config: &crate::config::Config) -> ProjectStore {
        self.people = People::of_mail(config);
        self
    }

    /// Every project a message belongs to, in the file's order: the first is
    /// its home. Without a route, a message tied to a project belongs to it,
    /// unless its Message-ID is contested (`People::contested`); one
    /// answering or citing a tied message belongs to its project only
    /// when its sender belongs to that conversation (`in_conversation`). The
    /// caller gives a card without its sender's address when nothing proves
    /// the sender: then no conversation brings it in.
    ///
    /// A closed or archived project takes no new mail: its routes and its
    /// conversations bring nothing in (`Project::is_current`); what it took
    /// before stays tied to it.
    pub fn route(&self, card: &Card) -> Vec<Routing<'_>> {
        let routed: Vec<Routing<'_>> = self
            .projects
            .iter()
            .filter(|project| project.is_current())
            .filter_map(|project| {
                let matched = project.routes.iter().find_map(|r| r.explain(card))?;
                Some(Routing { project, matched })
            })
            .collect();
        if !routed.is_empty() || self.ties.is_empty() {
            return routed;
        }
        let thread = |project| Routing { project, matched: vec![RouteMatch { field: RouteField::Thread, value: String::new() }] };
        let tied = |id: &str| self.ties.get(id).and_then(|project| self.get(project)).filter(|project| project.is_current());
        // Tied itself (by hand, or when it came): its project's, unless this device holds copies of
        // that id from more than one sender (`People::contested`): then neither is, through the id.
        let own = card.message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty());
        if let Some(project) = own.as_deref().and_then(tied)
            && !own.as_deref().is_some_and(|id| self.people.contested(id))
        {
            return vec![thread(project)];
        }
        crate::threads::ids_of(card)
            .iter()
            .filter(|id| own.as_deref() != Some(id.as_str()))
            .find_map(|id| tied(id).filter(|project| self.in_conversation(card, project, id)))
            .map(thread)
            .into_iter()
            .collect()
    }

    /// The project whose conversation `card` answers or cites, when it is
    /// not that project's (`route` gave it none): the first current project
    /// one of the messages it names is tied to. Said on its row
    /// (`porch::Reason::CitesProject`), so that « Link to… » brings it in.
    pub fn cited(&self, card: &Card) -> Option<&Project> {
        let own = card.message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty());
        crate::threads::ids_of(card)
            .iter()
            .filter(|id| own.as_deref() != Some(id.as_str()))
            .find_map(|id| self.ties.get(id.as_str()).and_then(|project| self.get(project)).filter(|project| project.is_current()))
    }

    /// Whether the sender of `card` belongs to the conversation of the tied
    /// message `id` of `project`: an address, proven (the caller gives none
    /// for a sender nothing proves), that the project's routes name, or that
    /// wrote or received that message (`people`: your own addresses among
    /// them, read from a copy whose sender is proven; nobody for a contested
    /// id). Anyone else citing it keeps the lane it would have had.
    pub fn in_conversation(&self, card: &Card, project: &Project, id: &str) -> bool {
        let Some(from) = card.from_address.as_deref().map(|a| a.trim().to_ascii_lowercase()).filter(|a| a.contains('@')) else { return false };
        project.routes.iter().any(|r| r.names_sender(&from)) || self.people.get(id).contains(&from)
    }

    /// Files the projects' file names that are not there (moved or renamed).
    pub fn missing_files(&self) -> Vec<(String, String)> {
        self.projects
            .iter()
            .flat_map(|p| p.files.iter().map(move |f| (p.id.clone(), f.clone())))
            .filter(|(_, f)| !self.notes.join(f).present())
            .collect()
    }

    /// A project by id.
    pub fn get(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| fold(&p.id) == fold(id))
    }
}

/// A route as the settings edit it: each list may be empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct RouteValue {
    /// A rule of the list does its work now (`Route::retired`): its page shows
    /// it read-only, with the way to its rule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retired: bool,
    /// Its id, when it has one (`Route::id`): the window sends it back with
    /// the route's new words, so that the edit names it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default)]
    pub from_domains: Vec<String>,
    #[serde(default)]
    pub from_addresses: Vec<String>,
    #[serde(default)]
    pub subject_contains: Vec<String>,
    #[serde(default)]
    pub text_contains: Vec<String>,
    #[serde(default)]
    pub attachment_contains: Vec<String>,
    /// The model of task it makes of each message (`Route::makes`); "" for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub makes: String,
    /// Kept a route by your word (`Route::stays`): read only here, an edit
    /// of the route keeps it as it is in the file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stays: bool,
}

impl From<&Route> for RouteValue {
    fn from(route: &Route) -> RouteValue {
        RouteValue {
            retired: route.retired,
            id: route.id.clone(),
            from_domains: route.from_domains.clone(),
            from_addresses: route.from_addresses.clone(),
            subject_contains: route.subject_contains.clone(),
            text_contains: route.text_contains.clone(),
            attachment_contains: route.attachment_contains.clone(),
            makes: route.makes.clone(),
            stays: route.stays,
        }
    }
}

impl RouteValue {
    /// The route as a project's routes read it.
    pub fn route(&self) -> Route {
        Route {
            retired: false,
            id: self.id.clone(),
            from_domains: self.from_domains.clone(),
            from_addresses: self.from_addresses.clone(),
            subject_contains: self.subject_contains.clone(),
            text_contains: self.text_contains.clone(),
            attachment_contains: self.attachment_contains.clone(),
            makes: self.makes.clone(),
            stays: self.stays,
        }
    }

    /// The same words as `other`, whatever their ids and what they make.
    pub fn same_words(&self, other: &RouteValue) -> bool {
        let words = |r: &RouteValue| {
            let clean = |list: &[String]| {
                let mut out: Vec<String> = list.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect();
                out.sort();
                out
            };
            [clean(&r.from_domains), clean(&r.from_addresses), clean(&r.subject_contains), clean(&r.text_contains), clean(&r.attachment_contains)]
        };
        words(self) == words(other)
    }
}

/// A model of task as its form gives it (`save_route_task`): "" or 0 for
/// what is unsaid, an empty `id` for a new one.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, Deserialize)]
pub struct ModelValue {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub list: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub business_days: u32,
    #[serde(default)]
    pub estimate: u32,
    #[serde(default)]
    pub supplies: Vec<crate::supplies::Use>,
}

impl From<&Model> for ModelValue {
    fn from(model: &Model) -> ModelValue {
        ModelValue {
            id: model.id.clone(),
            name: model.name.clone(),
            list: model.list.clone(),
            prefix: model.prefix.clone(),
            business_days: model.business_days.unwrap_or(BUSINESS_DAYS),
            estimate: model.estimate.unwrap_or(0),
            supplies: model.supplies.clone(),
        }
    }
}


/// A route's first id, from its project and what it holds (and how many
/// routes of the same words have one already): two devices giving ids to
/// the same routes, written before ids, give them the same (review of
/// wt/sync, R1); never one `taken` holds.
fn first_id(project_id: &str, lists: &[(&str, Vec<&str>)], taken: &[String]) -> String {
    let words: String = lists.iter().map(|(key, list)| format!("{key}={}", list.join("\u{1f}"))).collect::<Vec<_>>().join("\u{1e}");
    (0u32..)
        .map(|n| {
            // FNV-1a, 64 bits: the same on every device and every version.
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in format!("{project_id}\u{1d}{words}\u{1d}{n}").bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            format!("route-{hash:016x}")
        })
        .find(|id| !taken.contains(id))
        .unwrap_or_default()
}

/// Takes a project out of its file, the file's comments elsewhere kept. Its
/// tasks, notes, mail and time stay; they are no longer gathered under it.
pub fn remove_project(file: &Path, project_id: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let mut found = false;
        for name in [TABLE, OLD_TABLE] {
            if let Some(list) = doc.get_mut(name).and_then(Item::as_array_of_tables_mut) {
                let before = list.len();
                list.retain(|t| id_of(t) != Some(project_id));
                found |= list.len() != before;
            }
        }
        if !found {
            return Err(format!("{}: no project {project_id}", file.display()));
        }
        write_doc(file, &doc)
    })
}

/// Project `project_id` taken out of the list, as `remove_project`, its entry given back as
/// the file held it (its files, routes, models and every key a newer Sioul wrote), so that its
/// Undo puts back the same project under the same id (`put_project_back`).
pub fn take_project(file: &Path, project_id: &str) -> Result<String, String> {
    use toml_edit::ArrayOfTables;
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let mut taken: Option<Table> = None;
        for name in [TABLE, OLD_TABLE] {
            if let Some(list) = doc.get_mut(name).and_then(Item::as_array_of_tables_mut) {
                // `let … else`, not `while let`: the position's iterator is dropped before the
                // list is changed (a `while let` scrutinee keeps it to the end of the body).
                loop {
                    let Some(at) = list.iter().position(|t| id_of(t) == Some(project_id)) else { break };
                    if taken.is_none() {
                        taken = list.get(at).cloned();
                    }
                    list.remove(at);
                }
            }
        }
        let Some(table) = taken else { return Err(format!("{}: no project {project_id}", file.display())) };
        write_doc(file, &doc)?;
        let mut kept = DocumentMut::new();
        let mut list = ArrayOfTables::new();
        list.push(table);
        kept.insert(TABLE, Item::ArrayOfTables(list));
        Ok(kept.to_string())
    })
}

/// A project taken out (`take_project`) put back whole at the end of the list, under its own
/// id; its id. Refused when a project of that id is there again.
pub fn put_project_back(file: &Path, kept: &str) -> Result<String, String> {
    use toml_edit::ArrayOfTables;
    let fail = |e: String| format!("{}: {e}", file.display());
    let read: DocumentMut = kept.parse().map_err(|e: toml_edit::TomlError| fail(e.to_string()))?;
    let mut table = read.get(TABLE).and_then(Item::as_array_of_tables).and_then(|list| list.get(0)).cloned().ok_or_else(|| fail("no project to put back".into()))?;
    // Its places (and its models' and routes') were the kept text's: with them it would print
    // among the file's own tables, and an earlier project's models would come out under it
    // (review 34 R34-1). Without a place, it prints after the last table.
    crate::rotation::unplaced(&mut table);
    let id = id_of(&table).ok_or_else(|| fail("a project with no id".into()))?.to_string();
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, true)?;
        if ids_in(&doc).contains(&id) {
            return Err(fail(format!("project {id} is there again")));
        }
        let name = table_of(&doc, file);
        doc.entry(name).or_insert(Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| fail(format!("`{name}` is not a list of tables")))?.push(table);
        write_doc(file, &doc)?;
        Ok(id)
    })
}

/// What a route's table holds that this Sioul writes: every other key (a
/// newer Sioul's) stays as it is when the route is written again.
const ROUTE_KEYS: [&str; 7] = ["id", "from_domains", "from_addresses", "subject_contains", "text_contains", "attachment_contains", "makes"];

/// What a route says, without its id or its layout: each key this Sioul
/// writes and its values, trimmed, in a fixed order (`derived_route_id`).
fn route_words(table: &Table) -> String {
    let mut out = String::new();
    for key in ROUTE_KEYS.iter().filter(|k| **k != "id") {
        let values: Vec<String> = match table.get(key) {
            Some(item) => match item.as_array() {
                Some(list) => list.iter().map(|v| v.as_str().map_or_else(|| v.to_string().trim().to_string(), |s| s.trim().to_string())).collect(),
                None => vec![item.as_str().map_or_else(|| item.to_string().trim().to_string(), |s| s.trim().to_string())],
            },
            None => Vec::new(),
        };
        out.push_str(key);
        out.push('=');
        out.push_str(&values.join("\u{1f}"));
        out.push('\n');
    }
    out
}

/// The id a route written without one is given (`give_route_ids`): worked
/// out from its project, what it says, and how many routes saying the same
/// come before it in that project, so that two devices giving ids to the
/// same file give the same ids, and the rules they convert from it are one
/// (3 December 2026: a phone and a computer converting within a minute
/// each gave random ids, and every route became two rules).
pub fn derived_route_id(project_id: &str, words: &str, nth: usize) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("route\n{project_id}\n{nth}\n{words}"))
}

/// Gives an id to every route written without one (an older Sioul's, or one
/// written by hand), in place, its words untouched: the routes' identity
/// before they are converted into rules (`wiring::migrate`), which name them
/// by it alone. The id is the same on every device (`derived_route_id`).
/// What it gave: each project's id and the id given.
pub fn give_route_ids(file: &Path) -> Result<Vec<(String, String)>, String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let ids: Vec<String> = [TABLE, OLD_TABLE].iter().filter_map(|name| doc.get(name).and_then(Item::as_array_of_tables)).flat_map(|l| l.iter().filter_map(id_of).map(str::to_string).collect::<Vec<_>>()).collect();
        let mut given = Vec::new();
        for project_id in ids {
            let Some(project) = entry_mut(&mut doc, &project_id) else { continue };
            let Some(routes) = project.get_mut("route").and_then(Item::as_array_of_tables_mut) else { continue };
            let taken: std::collections::BTreeSet<String> = routes.iter().filter_map(id_of).map(str::to_string).collect();
            let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
            for table in routes.iter_mut() {
                let words = route_words(table);
                let nth = seen.entry(words.clone()).or_insert(0);
                *nth += 1;
                if id_of(table).is_some_and(|id| !id.trim().is_empty()) {
                    continue;
                }
                let mut n = *nth;
                let mut id = derived_route_id(&project_id, &words, n);
                // Never an id another route of the project has already.
                while taken.contains(&id) || given.iter().any(|(p, g): &(String, String)| *p == project_id && *g == id) {
                    n += 1;
                    id = derived_route_id(&project_id, &words, n);
                }
                table["id"] = toml_edit::value(id.as_str());
                given.push((project_id.clone(), id));
            }
        }
        if !given.is_empty() {
            write_doc(file, &doc)?;
        }
        Ok(given)
    })
}

/// The routes `routes` names (each by its project and its id) kept routes
/// by your word (`stays`: true, the Undo of the routes' fold) or let go
/// (false: the mark taken off), in place, their words untouched, under the
/// file's lock; written only when a mark changes.
pub fn keep_routes(file: &Path, routes: &[(String, String)], stays: bool) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let mut changed = false;
        for (project_id, id) in routes {
            let Some(project) = entry_mut(&mut doc, project_id) else { continue };
            let Some(list) = project.get_mut("route").and_then(Item::as_array_of_tables_mut) else { continue };
            for table in list.iter_mut().filter(|t| id_of(t) == Some(id.as_str())) {
                let marked = table.get("stays").and_then(Item::as_bool).unwrap_or(false);
                if marked == stays {
                    continue;
                }
                if stays {
                    table["stays"] = toml_edit::value(true);
                } else {
                    table.remove("stays");
                }
                changed = true;
            }
        }
        if changed { write_doc(file, &doc) } else { Ok(()) }
    })
}

/// The ids `give_route_ids` gave taken off again (its Undo): each route that
/// still has it, its words untouched.
pub fn take_route_ids(file: &Path, given: &[(String, String)]) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        for (project_id, id) in given {
            let Some(project) = entry_mut(&mut doc, project_id) else { continue };
            let Some(routes) = project.get_mut("route").and_then(Item::as_array_of_tables_mut) else { continue };
            for table in routes.iter_mut().filter(|t| id_of(t) == Some(id.as_str())) {
                table.remove("id");
            }
        }
        write_doc(file, &doc)
    })
}

/// Replaces a project's routes in its file, in place: its other fields and
/// the file's comments stay. Routes left empty are dropped. Each keeps its
/// id, and one without (new, or written before routes had ids) takes one.
pub fn set_routes(file: &Path, project_id: &str, routes: &[RouteValue]) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        write_routes(project, project_id, routes);
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// Replaces a project's files (`files`, each relative to the notes folder),
/// in place: trimmed, each once, in the order given; none takes the key
/// out. Its other fields and the file's comments stay.
pub fn set_files(file: &Path, project_id: &str, files: &[String]) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        let mut kept: Vec<&str> = Vec::new();
        for name in files.iter().map(|f| f.trim()).filter(|f| !f.is_empty()) {
            if !kept.contains(&name) {
                kept.push(name);
            }
        }
        if kept.is_empty() {
            project.remove("files");
        } else {
            project["files"] = toml_edit::value(kept.into_iter().collect::<toml_edit::Array>());
        }
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// Replaces a project's models of task (`[[project.model]]`), in place, as
/// given: each written by its id as the route's form writes one
/// (`write_model`: a new one's id made from its name, every key a newer
/// Sioul wrote in it kept), in the order given; a model left out taken out.
/// The models' ids as written, in order.
pub fn set_models(file: &Path, project_id: &str, models: &[ModelValue]) -> Result<Vec<String>, String> {
    use toml_edit::ArrayOfTables;
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| format!("{}: no project {project_id}", file.display()))?;
        let before = project.to_string();
        let mut ids: Vec<String> = Vec::new();
        for model in models {
            let id = write_model(project, model).map_err(|e| format!("{}: {e}", file.display()))?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let written: Vec<Table> = project.get("model").and_then(Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
        let mut list = ArrayOfTables::new();
        for id in &ids {
            if let Some(table) = written.iter().find(|t| id_of(t) == Some(id.as_str())) {
                let mut table = table.clone();
                table.set_position(None);
                list.push(table);
            }
        }
        if list.is_empty() {
            project.remove("model");
        } else {
            project["model"] = Item::ArrayOfTables(list);
        }
        touch(project, &before);
        write_doc(file, &doc)?;
        Ok(ids)
    })
}

/// One of a project's models of task changed by what is given (a JSON object
/// of its fields, as the rule editor's fold sends them), set over the model as
/// the file holds it, under its lock: a field not given keeps what it holds, one
/// given as null is taken out; the project's other models and every key a newer
/// Sioul wrote in this one stay. Refused, nothing written: a model gone
/// (`rules-model-gone`), left without a name (`rules-model-no-name`), a value of
/// the wrong kind (serde's words).
pub fn put_model_over(file: &Path, project_id: &str, model_id: &str, given: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let project = entry_mut(&mut doc, project_id).ok_or("rules-model-gone")?;
        let before = project.to_string();
        let stored = project.get("model").and_then(Item::as_array_of_tables).and_then(|list| list.iter().find(|t| id_of(t) == Some(model_id))).ok_or("rules-model-gone")?;
        let stored = toml::from_str::<toml::Value>(&stored.to_string()).ok().as_ref().and_then(model_of).ok_or("rules-model-gone")?;
        let serde_json::Value::Object(mut whole) = serde_json::to_value(ModelValue::from(&stored)).map_err(|e| e.to_string())? else { return Err("rules-model-gone".into()) };
        for (key, value) in given {
            if value.is_null() {
                whole.remove(key);
            } else {
                whole.insert(key.clone(), value.clone());
            }
        }
        whole.insert("id".to_string(), model_id.into());
        let model: ModelValue = serde_json::from_value(serde_json::Value::Object(whole)).map_err(|e| e.to_string())?;
        if model.name.trim().is_empty() {
            return Err("rules-model-no-name".to_string());
        }
        write_model(project, &model)?;
        touch(project, &before);
        write_doc(file, &doc)
    })
}

/// One route taken out of its project (`take_route`), kept whole, every key
/// a newer Sioul wrote in it included, with its place, for its Undo.
#[derive(Debug, Clone)]
pub struct TakenRoute {
    project: String,
    id: String,
    at: usize,
    table: Table,
}

/// The route `route_id` taken out of its project, in place, the other
/// routes and the file's comments untouched; what was taken, none when it
/// is not there. Undone by `put_route_back`, which puts back only that
/// route, so that a route changed in between on any device stays changed.
pub fn take_route(file: &Path, project_id: &str, route_id: &str) -> Result<Option<TakenRoute>, String> {
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let Some(project) = entry_mut(&mut doc, project_id) else { return Ok(None) };
        let Some(routes) = project.get_mut("route").and_then(Item::as_array_of_tables_mut) else { return Ok(None) };
        let Some(at) = routes.iter().position(|t| id_of(t) == Some(route_id)) else { return Ok(None) };
        let Some(table) = routes.get(at).cloned() else { return Ok(None) };
        routes.remove(at);
        if routes.is_empty() {
            project.remove("route");
        }
        write_doc(file, &doc)?;
        Ok(Some(TakenRoute { project: project_id.to_string(), id: route_id.to_string(), at, table }))
    })
}

/// A route `take_route` took out, put back at its place among the project's
/// routes as they are now (after the last when fewer are left); nothing when
/// a route of its id is there again, or its project is gone.
pub fn put_route_back(file: &Path, taken: &TakenRoute) -> Result<(), String> {
    use toml_edit::ArrayOfTables;
    crate::filelock::with_lock(file, || {
        let mut doc = read_doc(file, false)?;
        let Some(project) = entry_mut(&mut doc, &taken.project) else { return Ok(()) };
        let mut routes: Vec<Table> = project.get("route").and_then(Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
        if routes.iter().any(|t| id_of(t) == Some(taken.id.as_str())) {
            return Ok(());
        }
        // Its place in the file as read then means nothing now: written where it is put (an old
        // place could print it under the project that follows).
        let mut table = taken.table.clone();
        table.set_position(None);
        routes.insert(taken.at.min(routes.len()), table);
        let mut list = ArrayOfTables::new();
        for table in routes {
            list.push(table);
        }
        project["route"] = Item::ArrayOfTables(list);
        write_doc(file, &doc)
    })
}

/// A project's routes written into its table (`set_routes`), and their ids
/// as written, in order (none for a route left empty, which is dropped).
fn write_routes(project: &mut Table, project_id: &str, routes: &[RouteValue]) -> Vec<Option<String>> {
    use toml_edit::{Array, ArrayOfTables, value};
    // Each route as written before, by its id: what a newer Sioul wrote there stays.
    let before: Vec<Table> = project.get("route").and_then(Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
    let mut tables = ArrayOfTables::new();
    let mut given: Vec<String> = routes.iter().map(|r| r.id.trim().to_string()).filter(|id| !id.is_empty()).collect();
    let mut ids = Vec::with_capacity(routes.len());
    for route in routes {
        let lists: Vec<(&str, Vec<&str>)> = [
            ("from_domains", &route.from_domains),
            ("from_addresses", &route.from_addresses),
            ("subject_contains", &route.subject_contains),
            ("text_contains", &route.text_contains),
            ("attachment_contains", &route.attachment_contains),
        ]
        .into_iter()
        .map(|(key, list)| (key, list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<&str>>()))
        .filter(|(_, cleaned)| !cleaned.is_empty())
        .collect();
        if lists.is_empty() {
            ids.push(None);
            continue;
        }
        let id = if route.id.trim().is_empty() { first_id(project_id, &lists, &given) } else { route.id.trim().to_string() };
        given.push(id.clone());
        let mut table = before.iter().find(|t| !route.id.trim().is_empty() && id_of(t) == Some(route.id.trim())).cloned().unwrap_or_default();
        for key in ROUTE_KEYS {
            table.remove(key);
        }
        table["id"] = value(id.as_str());
        for (key, cleaned) in lists {
            table[key] = value(cleaned.into_iter().collect::<Array>());
        }
        if !route.makes.trim().is_empty() {
            table["makes"] = value(route.makes.trim());
        }
        tables.push(table);
        ids.push(Some(id));
    }
    if tables.is_empty() {
        project.remove("route");
    } else {
        project["route"] = Item::ArrayOfTables(tables);
    }
    ids
}

/// What a model's table holds that this Sioul writes.
const MODEL_KEYS: [&str; 7] = ["id", "name", "list", "prefix", "business_days", "estimate", "supplies"];

/// A model written into its project's table, by its id; a new one (`id`
/// empty or not there) takes an id made from its name, unique among the
/// project's models. Every key a newer Sioul wrote in it stays. Returns its id.
fn write_model(project: &mut Table, model: &ModelValue) -> Result<String, String> {
    use toml_edit::{Array, ArrayOfTables, InlineTable, value};
    let list = project.entry("model").or_insert(Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or("`model` is not a list of tables")?;
    let taken: Vec<String> = list.iter().filter_map(|t| id_of(t).map(str::to_string)).collect();
    let id = if !model.id.trim().is_empty() && taken.iter().any(|t| t == model.id.trim()) { model.id.trim().to_string() } else { new_id(if model.name.trim().is_empty() { "task" } else { &model.name }, &taken) };
    if !taken.contains(&id) {
        let mut table = Table::new();
        table["id"] = value(id.as_str());
        list.push(table);
    }
    let table = list.iter_mut().find(|t| id_of(t) == Some(id.as_str())).ok_or("model not written")?;
    for key in MODEL_KEYS {
        if key != "id" {
            table.remove(key);
        }
    }
    for (key, text) in [("name", model.name.trim()), ("list", model.list.trim()), ("prefix", model.prefix.as_str())] {
        if !text.trim().is_empty() {
            table[key] = value(text);
        }
    }
    // Always said: the date asked is required (0, the first business day on or after the mail).
    table["business_days"] = value(i64::from(model.business_days));
    if model.estimate > 0 {
        table["estimate"] = value(i64::from(model.estimate));
    }
    let uses = crate::supplies::merged(model.supplies.iter().filter(|u| crate::supplies::is_id(&u.id) && u.quantity > crate::supplies::Qty::ZERO).cloned().collect());
    if !uses.is_empty() {
        let mut array = Array::new();
        for used in &uses {
            let mut one = InlineTable::new();
            one.insert("id", used.id.as_str().into());
            one.insert("quantity", used.quantity.toml());
            if !used.by.is_empty() {
                one.insert("by", used.by.as_str().into());
            }
            array.push(toml_edit::Value::InlineTable(one));
        }
        table["supplies"] = value(array);
    }
    Ok(id)
}

/// What `save_route_task` wrote: the project's, the route's and the model's ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct RouteTask {
    pub project: String,
    pub route: String,
    pub model: String,
}

/// A route that makes a task of each message, and its model, written in one
/// step under the file's lock (docs/notes-folder.md, "Routes that make
/// tasks"): the model by its id (new when it has none); the route by its id,
/// else one of the same words, else a new one at the end, its `makes` the
/// model's. A route given with no words names one by its id alone: its words
/// stay as they are. The rest of the file, comments and every other route
/// with them, as it was.
pub fn save_route_task(file: &Path, project_id: &str, route: &RouteValue, model: &ModelValue) -> Result<RouteTask, String> {
    crate::filelock::with_lock(file, || {
        let fail = |e: &str| format!("{}: {e}", file.display());
        let mut doc = read_doc(file, false)?;
        // The routes as the file holds them now.
        let mut routes: Vec<RouteValue> = read_projects(&doc.to_string())
            .map_err(|e| fail(&e.to_string()))?
            .into_iter()
            .find(|p| p.id == project_id)
            .map(|p| p.routes.iter().map(RouteValue::from).collect())
            .unwrap_or_default();
        let project = entry_mut(&mut doc, project_id).ok_or_else(|| fail(&format!("no project {project_id}")))?;
        let before = project.to_string();
        let model_id = write_model(project, model).map_err(|e| fail(&e))?;
        let wanted = route.id.trim();
        let at = routes.iter().position(|r| !wanted.is_empty() && r.id == wanted).or_else(|| routes.iter().position(|r| r.same_words(route)));
        let words = !route.same_words(&RouteValue::default());
        let at = match at {
            Some(at) => {
                if words {
                    routes[at] = RouteValue { id: routes[at].id.clone(), makes: model_id.clone(), ..route.clone() };
                } else {
                    routes[at].makes.clone_from(&model_id);
                }
                at
            }
            None if words => {
                routes.push(RouteValue { id: String::new(), makes: model_id.clone(), ..route.clone() });
                routes.len() - 1
            }
            None => return Err(fail("a route takes some mail: a sender, words of the subject…")),
        };
        let ids = write_routes(project, project_id, &routes);
        let route_id = ids.get(at).cloned().flatten().ok_or_else(|| fail("a route takes some mail: a sender, words of the subject…"))?;
        touch(project, &before);
        write_doc(file, &doc)?;
        Ok(RouteTask { project: project_id.to_string(), route: route_id, model: model_id })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project taken out and put back (the side card's Delete and its Undo, review 31
    /// R31-6) is the same project: its id, its files, its models, a newer Sioul's keys; put
    /// back twice, the second is refused.
    #[test]
    fn a_project_taken_out_comes_back_whole() {
        let dir = scratch("project-take-back");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"garden\"\ntitle = \"Garden\"\nfiles = [\"garden/\"]\nlater = \"a newer Sioul's\"\n\n[[project.model]]\nid = \"order\"\nname = \"Order seeds\"\n\n[[project]]\nid = \"shed\"\ntitle = \"Shed\"\n").unwrap();
        let before = ProjectStore::load(&dir).unwrap().get("garden").unwrap().clone();
        let kept = take_project(&file, "garden").unwrap();
        assert!(ProjectStore::load(&dir).unwrap().get("garden").is_none(), "taken out");
        assert!(ProjectStore::load(&dir).unwrap().get("shed").is_some(), "the others stay");
        assert!(take_project(&file, "garden").is_err(), "no such project now");
        assert_eq!(put_project_back(&file, &kept).unwrap(), "garden");
        let after = ProjectStore::load(&dir).unwrap().get("garden").unwrap().clone();
        assert_eq!((after.title.as_str(), after.files.clone(), after.models.len()), (before.title.as_str(), before.files.clone(), 1));
        assert!(std::fs::read_to_string(&file).unwrap().contains("later = \"a newer Sioul's\""), "every key kept");
        assert!(put_project_back(&file, &kept).is_err(), "there again: refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 34 R34-1: three projects, the first two with a model and a route each; the
    /// second taken out and put back: every model and route is still its own project's.
    #[test]
    fn a_project_put_back_takes_no_other_project_s_models() {
        let dir = scratch("project-put-back-models");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"a\"\ntitle = \"A\"\n\n[[project.model]]\nid = \"a-model\"\nname = \"A's model\"\n\n[[project.route]]\nid = \"a-route\"\nfrom_domains = [\"a.example\"]\n\n[[project]]\nid = \"b\"\ntitle = \"B\"\n\n[[project.model]]\nid = \"b-model\"\nname = \"B's model\"\n\n[[project.route]]\nid = \"b-route\"\nfrom_domains = [\"b.example\"]\n\n[[project]]\nid = \"c\"\ntitle = \"C\"\n").unwrap();
        let models = |id: &str| -> Vec<String> { ProjectStore::load(&dir).unwrap().get(id).unwrap().models.iter().map(|m| m.id.clone()).collect() };
        let routes = |id: &str| -> Vec<String> { ProjectStore::load(&dir).unwrap().get(id).unwrap().routes.iter().map(|r| r.id.clone()).collect() };
        // B put back while A comes before it, then A put back after B: both orders.
        for first in ["b", "a"] {
            let kept = take_project(&file, first).unwrap();
            assert_eq!(put_project_back(&file, &kept).unwrap(), first);
            assert_eq!((models("a"), routes("a")), (vec!["a-model".to_string()], vec!["a-route".to_string()]), "A keeps its own, {first} put back");
            assert_eq!((models("b"), routes("b")), (vec!["b-model".to_string()], vec!["b-route".to_string()]), "B keeps its own, {first} put back");
            assert!(models("c").is_empty() && routes("c").is_empty(), "C has none, {first} put back");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A project's files and models written whole, in place (`set_files`,
    /// `set_models`, what agents' update_project writes): each once, in the
    /// order given, a model by its id, one left out taken out, a newer
    /// Sioul's keys and the file's comments kept; none takes the key out.
    #[test]
    fn a_project_s_files_and_models_are_written_whole() {
        let dir = scratch("project-files-models");
        let file = dir.join(FILE);
        std::fs::write(&file, "# Mine\n[[project]]\nid = \"garden\"\ntitle = \"Garden\"\nfiles = [\"garden/\"]\n\n[[project.model]]\nid = \"order\"\nname = \"Order seeds\"\nlater = \"a newer Sioul's\"\n\n[[project.model]]\nid = \"old\"\nname = \"Gone\"\n").unwrap();
        set_files(&file, "garden", &["garden/plan.md".into(), " garden/plan.md ".into(), "seeds/".into()]).unwrap();
        let read = || ProjectStore::load(&dir).unwrap().get("garden").unwrap().clone();
        assert_eq!(read().files, ["garden/plan.md", "seeds/"]);
        let order = ModelValue { id: "order".into(), name: "Order the seeds".into(), business_days: 2, ..ModelValue::default() };
        let new = ModelValue { name: "Water the beds".into(), estimate: 10, ..ModelValue::default() };
        let ids = set_models(&file, "garden", &[new, order]).unwrap();
        assert_eq!(ids, ["water-the-beds", "order"]);
        let project = read();
        let names: Vec<&str> = project.models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Water the beds", "Order the seeds"], "in the order given, the one left out gone");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Mine") && text.contains("later = \"a newer Sioul's\""), "{text}");
        // One alone changed by what is given: the rest of it, a newer Sioul's key and the other model stay.
        let given = |text: &str| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text).unwrap();
        put_model_over(&file, "garden", "order", &given(r#"{"id": "garden/order", "prefix": "Order:", "supplies": [{"id": "seeds", "quantity": 2, "by": "a@example.org"}]}"#)).unwrap();
        let project = read();
        let order = project.model("order").unwrap();
        assert_eq!((order.name.as_str(), order.prefix.as_str(), order.business_days, order.supplies[0].by.as_str()), ("Order the seeds", "Order:", Some(2), "a@example.org"));
        assert_eq!((project.models.len(), project.model("water-the-beds").unwrap().estimate), (2, Some(10)));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("later = \"a newer Sioul's\"") && !text.contains("garden/order"), "{text}");
        assert_eq!(put_model_over(&file, "garden", "gone", &given(r#"{"name": "Visit"}"#)), Err("rules-model-gone".to_string()));
        assert_eq!(put_model_over(&file, "garden", "order", &given(r#"{"name": " "}"#)), Err("rules-model-no-name".to_string()));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "a refusal writes nothing");
        set_files(&file, "garden", &[]).unwrap();
        set_models(&file, "garden", &[]).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("files") && !text.contains("[[project.model]]") && text.contains("title = \"Garden\""), "{text}");
        assert!(set_files(&file, "nowhere", &[]).is_err(), "no such project");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An empty folder of its own for a test, under the system's temporary folder.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Where things stand, said by hand (B48, 3 December 2026): what should
    /// be true when it is done, what it waits for, the day to look again and
    /// its main note or file are read leniently (a date written bare, a
    /// number), and written only as the form or an agent gives them, each
    /// alone, the rest of the record and its comments kept; given empty,
    /// taken out; a day that is no date is refused, nothing written.
    #[test]
    fn where_things_stand_said_by_hand_is_read_and_written() {
        let dir = scratch("project-standing");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"lease\"\ntitle = \"New lease\"\nstatus = \"waiting\"\nlook_again = 2027-01-15\nfiles = [\"Housing/\"]\n\n[[project]]\nid = \"choir\"\ntitle = \"Choir\"\noutcome = 12\nrecord = true\nwaiting_for = \"The conductor's list\" # asked in May\n").unwrap();
        let of = |id: &str| ProjectStore::load(&dir).unwrap().get(id).unwrap().clone();
        let lease = of("lease");
        assert_eq!((lease.look_again.as_deref(), lease.look_again_on()), (Some("2027-01-15"), Some(jiff::civil::date(2027, 1, 15))), "a date written bare");
        assert_eq!((lease.outcome.clone(), lease.waiting_for.clone(), lease.record.clone()), (None, None, None));
        let choir = of("choir");
        assert_eq!((choir.outcome.as_deref(), choir.record.as_deref()), (Some("12"), None), "read leniently, never the whole file lost");
        // Said in the form: each written, its lines joined.
        let said = ProjectEdit {
            outcome: Some("The new lease is signed\nand the deposit is back.".into()),
            waiting_for: Some("The landlord's answer".into()),
            look_again: Some("2027-01-20".into()),
            record: Some(" Housing/lease.md ".into()),
            ..ProjectEdit::of(&lease)
        };
        save_project(&file, "lease", &said).unwrap();
        let lease = of("lease");
        assert_eq!(lease.outcome.as_deref(), Some("The new lease is signed and the deposit is back."));
        assert_eq!((lease.waiting_for.as_deref(), lease.look_again.as_deref(), lease.record.as_deref()), (Some("The landlord's answer"), Some("2027-01-20"), Some("Housing/lease.md")));
        assert_eq!((lease.files.clone(), lease.state()), (vec!["Housing/".to_string()], State::Waiting), "its other files and its state as they were");
        // A note's address, as the chooser gives it: written as its path.
        save_project(&file, "lease", &ProjectEdit { record: Some("sioul:note/Housing/lease%20signed.md".into()), ..ProjectEdit::of(&lease) }).unwrap();
        assert_eq!(of("lease").record.as_deref(), Some("Housing/lease signed.md"));
        let lease = of("lease");
        // Not given (an older form, an agent changing one field): the file's stay.
        save_project(&file, "lease", &ProjectEdit { title: "Lease".into(), outcome: None, waiting_for: None, look_again: None, record: None, ..ProjectEdit::of(&lease) }).unwrap();
        assert_eq!((of("lease").title, of("lease").waiting_for), ("Lease".to_string(), Some("The landlord's answer".to_string())));
        // Given empty: taken out.
        save_project(&file, "lease", &ProjectEdit { waiting_for: Some(String::new()), look_again: Some(" ".into()), ..ProjectEdit::of(&of("lease")) }).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("waiting_for = \"The landlord") && !text.contains("look_again"), "{text}");
        // A day that is no date: refused, nothing written.
        for wrong in ["next week", "2027-02-30", "2027-01-20T09:00"] {
            assert!(save_project(&file, "lease", &ProjectEdit { look_again: Some(wrong.into()), title: "Changed".into(), ..ProjectEdit::of(&of("lease")) }).is_err(), "{wrong}");
        }
        assert_eq!(of("lease").title, "Lease");
        // The same words as the file's: its line and its comment kept.
        save_project(&file, "choir", &ProjectEdit { title: "Choir 2027".into(), ..ProjectEdit::of(&of("choir")) }).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("waiting_for = \"The conductor's list\" # asked in May"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A main note named by an agent stays in the notes folder on every
    /// system (review of CI 49193491530: `/etc/hosts` has no drive, so
    /// Windows' `is_absolute` let it through): rooted, with a drive or a
    /// prefix, or climbing out with `..`, by either separator, it names its
    /// own place or climbs out; a path in the folder does neither.
    #[test]
    fn a_path_names_its_own_place_on_every_system() {
        for own in ["/etc/hosts", "\\etc\\hosts", "C:\\Windows\\win.ini", "c:/Windows/win.ini", "C:notes.md", "\\\\server\\share\\x", "\\\\?\\C:\\x", "//server/share/x"] {
            assert!(names_its_own_place(own), "{own}");
        }
        for out in ["..\\x", "../x", "Housing/../../x", "Housing\\..\\..\\x", " .. /x"] {
            assert!(climbs_out(out), "{out}");
        }
        for inside in ["Housing/lease.md", "Housing\\lease.md", "lease.md", "Garden/", "./notes/x.md", "a..b.md"] {
            assert!(!names_its_own_place(inside) && !climbs_out(inside), "{inside}");
        }
    }

    /// A project is what its record says, whatever its client (decided
    /// 3 December 2026): unsaid, none, with a client or without; its tasks
    /// then come by what they say themselves, any hours when they say
    /// nothing, never admin by default; personal is admin and leisure, and
    /// so are creative and leisure, kinds of their own until 12 December
    /// 2026 (`creative_and_leisure_become_personal`). The form shows the
    /// record's kinds and writes only what was changed; a word no Sioul
    /// reads stays.
    #[test]
    fn a_project_s_area_is_read_defaulted_and_written() {
        use crate::areas::{Area, TaskAreas};
        let dir = scratch("project-areas");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"garden\"\ntitle = \"Garden\"\narea = \"personal\"\n\n[[project]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\nkind = \"project\"\nclient = \"Studio Lumen\"\n\n[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n\n[[project]]\nid = \"choir\"\ntitle = \"Choir\"\narea = \"leisure+work\"\n\n[[project]]\nid = \"atelier\"\ntitle = \"Atelier Fougère\"\nkind = \"project\"\nclient = \"Atelier Fougère\"\narea = \"personal\"\n\n[[project]]\nid = \"paintings\"\ntitle = \"Paintings\"\narea = \"creative\"\n\n[[project]]\nid = \"later\"\ntitle = \"Later\"\narea = \"someday\"\n").unwrap();
        let store = || ProjectStore::load(&dir).unwrap();
        let of = |id: &str| store().get(id).unwrap().clone();
        assert_eq!(of("garden").area_of(), Some(Area::PERSONAL));
        assert_eq!(of("lumen").area_of(), None, "a client's, unsaid: none, never work by its client");
        assert_eq!(of("taxes").area_of(), None, "unsaid without a client: none, never admin");
        assert_eq!(of("choir").area_of(), Some(Area::MIXED.with(Area::PERSONAL)), "leisure is personal now: admin and leisure (« Ménage » never said)");
        assert_eq!(of("atelier").area_of(), Some(Area::PERSONAL), "what it says beside a client: its own words alone");
        assert_eq!(of("paintings").area_of(), Some(Area::PERSONAL), "creative: personal now");
        assert_eq!(of("later").area_of(), None);
        // Its tasks: what it says; unsaid, by what they say, else any hours, never admin by default.
        let areas = TaskAreas::of_config(&crate::config::Config::default(), &store().projects);
        let of_task = |project: &str| areas.of(&crate::tasks::Task { projects: vec![project.to_string()], ..crate::tasks::Task::default() });
        assert_eq!((of_task("garden"), of_task("lumen"), of_task("taxes"), of_task("choir"), of_task("paintings")), (Area::PERSONAL, Area::ALL, Area::ALL, Area::MIXED.with(Area::PERSONAL), Area::PERSONAL), "the choir's « leisure+work » never says « Ménage »");
        assert_eq!(of_task(""), Area::ALL, "a task in no project that says nothing: every area (B67, 4 December 2026)");
        // The form's view of it, and saves.
        let form = |id: &str| ProjectEdit::of(&of(id));
        let area_in = |id: &str| store().get(id).unwrap().area.clone();
        assert_eq!((form("garden").area, form("atelier").area, form("taxes").area, form("later").area, form("paintings").area), ("personal".to_string(), "personal".to_string(), String::new(), String::new(), "personal".to_string()));
        let save = |id: &str, area: &str| save_project(&file, id, &ProjectEdit { area: area.into(), ..form(id) }).unwrap();
        save("garden", "personal");
        save("later", "");
        assert_eq!((area_in("garden"), area_in("later")), (Some("personal".into()), Some("someday".into())), "saved as shown: every word stays, one this Sioul does not read too");
        save("garden", "leisure+creative");
        assert_eq!(area_in("garden"), Some("personal".into()), "the former kinds are personal: nothing changed, nothing written");
        save("garden", "personal+work");
        assert_eq!(area_in("garden"), Some("work+personal".into()), "the kinds ticked, in their order");
        save("taxes", "admin");
        save("lumen", "work+creative");
        // « work+personal » is the three kinds, never « Ménage » (a fourth since M1).
        assert_eq!((area_in("taxes"), area_in("lumen"), of("lumen").area_of()), (Some("admin".into()), Some("work+personal".into()), Some(Area::ALL.but(Area::HOUSEHOLD))));
        // A client added or taken out rewrites nothing.
        save_project(&file, "taxes", &ProjectEdit { kind: "project".into(), client: "Office".into(), ..form("taxes") }).unwrap();
        assert_eq!(area_in("taxes"), Some("admin".into()));
        save("garden", "");
        assert_eq!((area_in("garden"), of("garden").area_of()), (None, None), "nothing ticked: unsaid");
        save("later", "someday");
        assert_eq!(area_in("later"), Some("someday".into()), "a word no Sioul reads is never written, nor taken out");
        assert_eq!(area_words(Some("Travail, créatif")), "work+personal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where a project stands: open (nothing said), waiting, closed,
    /// archived; a word no state names reads as open, never as closed.
    /// Closing and archiving write in place, comments and other keys kept;
    /// archived is "closed" with `archived = true`; the Undo puts back the
    /// keys as they were, a newer Sioul's word too; a form that gives back
    /// the state it read writes nothing, so that such a word stays.
    #[test]
    fn a_project_is_closed_archived_reopened_and_put_back() {
        assert_eq!(
            [state_of(None, false), state_of(Some("open"), false), state_of(Some("waiting"), false), state_of(Some("closed"), false), state_of(Some("closed"), true), state_of(Some("archived"), false), state_of(Some("someday"), false), state_of(Some("open"), true)],
            [State::Open, State::Open, State::Waiting, State::Closed, State::Archived, State::Archived, State::Open, State::Open]
        );
        assert!(State::Open.is_current() && State::Waiting.is_current() && !State::Closed.is_current() && !State::Archived.is_current());
        assert_eq!(State::ALL.map(State::id).map(State::parse), State::ALL.map(Some));
        assert_eq!((State::parse(""), State::parse("later")), (Some(State::Open), None));
        let dir = scratch("project-states");
        let file = dir.join(FILE);
        std::fs::write(&file, "# Mine.\n[[project]]\nid = \"garden\"\ntitle = \"Garden\" # the allotment\nai = true\n\n[[project]]\nid = \"later\"\ntitle = \"Later\"\nstatus = \"someday\"\n").unwrap();
        let state = |id: &str| ProjectStore::load(&dir).unwrap().get(id).unwrap().state();
        let was = set_state(&file, "garden", State::Closed).unwrap();
        assert_eq!(was, StateWas::default());
        assert_eq!(state("garden"), State::Closed);
        let was = set_state(&file, "garden", State::Archived).unwrap();
        assert_eq!(was, StateWas { status: Some("closed".into()), archived: None });
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Mine.") && text.contains("# the allotment") && text.contains("ai = true"), "in place: {text}");
        assert!(text.contains("status = \"closed\"\narchived = true"), "archived is closed, and put away: {text}");
        assert_eq!(state("garden"), State::Archived);
        // Its Undo: the keys as they were.
        put_state_back(&file, "garden", &was).unwrap();
        assert_eq!(state("garden"), State::Closed);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("archived"));
        set_state(&file, "garden", State::Open).unwrap();
        let garden = ProjectStore::load(&dir).unwrap().get("garden").unwrap().clone();
        assert_eq!((garden.status.as_deref(), garden.archived, garden.state()), (None, false, State::Open), "reopened: nothing said, as a new one");
        // A newer Sioul's word reads as open, and stays through a form that does not change it.
        assert_eq!(state("later"), State::Open);
        let later = ProjectEdit::of(ProjectStore::load(&dir).unwrap().get("later").unwrap());
        assert_eq!(later.status, "", "open, as the form says it");
        assert_eq!((state_of(Some("fermé"), false), state_of(Some("Closed"), false)), (State::Closed, State::Closed));
        save_project(&file, "later", &ProjectEdit { title: "Later on".into(), ..later.clone() }).unwrap();
        assert_eq!(ProjectStore::load(&dir).unwrap().get("later").unwrap().status.as_deref(), Some("someday"));
        // Archived from its form, and its Undo puts back that word.
        save_project(&file, "later", &ProjectEdit { status: "archived".into(), ..later.clone() }).unwrap();
        assert_eq!(state("later"), State::Archived);
        let was = set_state(&file, "later", State::Open).unwrap();
        assert_eq!(was, StateWas { status: Some("closed".into()), archived: Some(true) });
        save_project(&file, "later", &ProjectEdit { status: "waiting".into(), ..later }).unwrap();
        assert_eq!(state("later"), State::Waiting);
        assert!(set_state(&file, "nowhere", State::Closed).is_err());
        put_state_back(&file, "nowhere", &StateWas::default()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An older Sioul (0.1.x, 0.2.x) knows "closed" and no `archived` key:
    /// an archived project reads there as closed (its list's `status !=
    /// "closed"` filters, its form's "Closed"), never as open; one it opens
    /// again is open here too, its `archived` key left behind read only with
    /// "closed".
    #[test]
    fn an_older_device_reads_an_archived_project_as_closed() {
        #[derive(Deserialize)]
        struct Older {
            project: Vec<OlderProject>,
        }
        #[derive(Deserialize)]
        struct OlderProject {
            id: String,
            status: Option<String>,
        }
        let dir = scratch("project-archived-older");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"choir\"\ntitle = \"Choir\"\n").unwrap();
        set_state(&file, "choir", State::Archived).unwrap();
        let older: Older = toml::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(older.project.iter().map(|p| (p.id.as_str(), p.status.as_deref())).collect::<Vec<_>>(), [("choir", Some("closed"))]);
        // The older device opens it again from its form: `status` taken out, the key it does not know left.
        let text = std::fs::read_to_string(&file).unwrap().replace("status = \"closed\"\n", "");
        std::fs::write(&file, text).unwrap();
        let choir = ProjectStore::load(&dir).unwrap().get("choir").unwrap().clone();
        assert_eq!((choir.archived, choir.state()), (true, State::Open));
        // Closed here again: closed, the stale key taken out.
        set_state(&file, "choir", State::Closed).unwrap();
        assert_eq!(ProjectStore::load(&dir).unwrap().get("choir").unwrap().state(), State::Closed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A closed or archived project takes no new mail, by its routes nor by
    /// a conversation one of its messages is in; reopened, it takes it again.
    #[test]
    fn a_closed_project_s_routes_bring_no_new_mail() {
        let mut store = store();
        let card = card("dgfip@finances.example", "Avis des sommes à payer");
        assert_eq!(store.route(&card).iter().map(|r| r.project.id.as_str()).collect::<Vec<_>>(), ["taxes", "bill"]);
        store.projects[0].status = Some("closed".into());
        assert_eq!(store.route(&card).iter().map(|r| r.project.id.as_str()).collect::<Vec<_>>(), ["bill"], "closed: its routes take nothing");
        store.projects[1].status = Some("closed".into());
        store.projects[1].archived = true;
        assert!(store.route(&card).is_empty(), "archived: nothing either");
        // A reply in a conversation tied to it, from one who received its message: nothing either.
        store.ties.insert("q1@finances.example".into(), "taxes".into());
        store.people = People::of(|id| if id == "q1@finances.example" { vec!["jane@else.example".into()] } else { Vec::new() });
        let answer = Card::from_bytes(b"From: Jane <jane@else.example>\r\nSubject: Re: avis\r\nIn-Reply-To: <q1@finances.example>\r\n\r\nAny question?\r\n").unwrap();
        assert!(store.route(&answer).is_empty());
        store.projects[0].status = Some("waiting".into());
        assert_eq!(store.route(&answer).first().map(|r| r.project.id.as_str()), Some("taxes"), "waiting is current: it takes mail");
    }

    /// Three kinds (12 December 2026): work, admin, personal. Creative and
    /// leisure, and their words, read as personal (admin and leisure's
    /// hours), and are written so at the file's next write, every other word
    /// kept in its place; a combined value keeps its other parts.
    #[test]
    fn creative_and_leisure_become_personal() {
        use crate::areas::Area;
        assert_eq!(KINDS, ["work", "admin", "household", "personal"]);
        // M4: « Ménage » a kind of its own, read and written as the others.
        assert_eq!((area_words(Some("household+work")), area_words(Some("Ménage")), form_area(Some("household"))), ("work+household".into(), "household".into(), Some(Area::HOUSEHOLD)));
        for (was, now) in [("creative", Some("personal")), ("leisure", Some("personal")), ("admin+leisure", Some("admin+personal")), ("work+creative", Some("work+personal")), ("creative+leisure", Some("personal")), ("personal+loisirs", Some("personal")), ("Travail, créatif", Some("Travail+personal")), ("leisure+someday", Some("personal+someday")), ("work", None), ("personal", None), ("someday", None), ("", None)] {
            assert_eq!(kind_migrated(was).as_deref(), now, "{was}");
        }
        assert_eq!((area_words(Some("creative")), area_words(Some("admin+leisure")), area_words(Some("fun")), area_words(Some("mixed"))), ("personal".into(), "admin+personal".into(), "personal".into(), "work+admin".into()));
        assert_eq!((form_area(Some("creative")), form_area(Some("leisure")), form_area(Some("admin+leisure")), form_area(Some("work"))), (Some(Area::PERSONAL), Some(Area::PERSONAL), Some(Area::PERSONAL), Some(Area::WORK)));
        let dir = scratch("project-kinds");
        let file = dir.join(FILE);
        std::fs::write(&file, "# Mine.\n[[project]]\nid = \"paintings\"\ntitle = \"Paintings\"\narea = \"creative\"\n\n[[case]]\nid = \"choir\"\ntitle = \"Choir\"\narea = \"admin+leisure\" # Tuesdays\n\n[[project]]\nid = \"later\"\ntitle = \"Later\"\narea = \"someday\"\n").unwrap();
        // Read as personal before anything is written.
        assert_eq!(ProjectStore::load(&dir).unwrap().get("paintings").unwrap().area_of(), Some(Area::PERSONAL));
        assert_eq!(migrate_kinds(&file).unwrap(), ["paintings", "choir"]);
        let area = |id: &str| ProjectStore::load(&dir).unwrap().get(id).unwrap().area.clone();
        assert_eq!((area("paintings"), area("choir"), area("later")), (Some("personal".into()), Some("admin+personal".into()), Some("someday".into())));
        assert!(std::fs::read_to_string(&file).unwrap().contains("# Tuesdays"), "in place, comments kept");
        assert!(migrate_kinds(&file).unwrap().is_empty(), "once");
        // Any write carries it: an older device's "leisure" becomes personal at the next.
        let text = std::fs::read_to_string(&file).unwrap().replace("area = \"personal\"", "area = \"leisure\"");
        std::fs::write(&file, text).unwrap();
        set_ai(&file, "later", true).unwrap();
        assert_eq!(area("paintings"), Some("personal".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The projects' file: a model and its route written in one step, read
    /// back; a second save of the same route changes the model in place; a model
    /// that does not read is left out, never the whole file; a model without
    /// its number reads as none; what a newer Sioul wrote in a route and a model
    /// stays through this one's writes; `set_routes` keeps `makes`.
    #[test]
    fn a_model_and_its_route_in_the_projects_file() {
        let dir = scratch("project-models");
        let file = dir.join(FILE);
        std::fs::write(&file, "# Mine\n[[project]]\nid = \"gift-cards\"\ntitle = \"Gift cards\"\n\n[[project.route]]\nid = \"r1\"\nfrom_addresses = [\"shop@example.org\"]\nsubject_contains = [\"New sale\"]\nlater = \"a newer Sioul's\"\n\n[[project.model]]\nid = \"broken\"\nsupplies = \"many\"\nbusiness_days = \"three\"\n\n[[project.model]]\nname = \"no id\"\n").unwrap();
        let store = || ProjectStore::load(&dir).unwrap();
        let project = store().get("gift-cards").unwrap().clone();
        assert_eq!(project.models.len(), 1, "a model without an id is left out");
        assert_eq!((project.models[0].business_days, project.models[0].supplies.len()), (None, 0), "what does not read reads as unsaid");
        let model = ModelValue { name: "Send a gift card".into(), list: "local/work".into(), prefix: "Send:".into(), business_days: 3, estimate: 15, supplies: vec![crate::supplies::Use::of("stamps", crate::supplies::Qty::whole(1)), crate::supplies::Use::of("cards", crate::supplies::Qty::whole(1))], ..ModelValue::default() };
        let route = RouteValue { id: "r1".into(), ..RouteValue::default() };
        let saved = save_route_task(&file, "gift-cards", &route, &model).unwrap();
        assert_eq!((saved.route.as_str(), saved.model.as_str()), ("r1", "send-a-gift-card"));
        let project = store().get("gift-cards").unwrap().clone();
        let made = project.model("send-a-gift-card").unwrap();
        assert_eq!((made.business_days, made.estimate, made.prefix.as_str(), made.list.as_str()), (Some(3), Some(15), "Send:", "local/work"));
        assert_eq!(made.supplies, model.supplies);
        assert_eq!((project.routes[0].makes.as_str(), project.routes[0].subject_contains.clone()), ("send-a-gift-card", vec!["New sale".to_string()]), "a route named by its id alone keeps its words");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# Mine") && text.contains("later = \"a newer Sioul's\""), "{text}");
        // Changed: the same model, in place.
        let again = save_route_task(&file, "gift-cards", &route, &ModelValue { id: "send-a-gift-card".into(), business_days: 0, ..model.clone() }).unwrap();
        assert_eq!(again.model, "send-a-gift-card");
        assert_eq!(store().get("gift-cards").unwrap().models.len(), 2);
        assert_eq!(store().get("gift-cards").unwrap().model("send-a-gift-card").unwrap().business_days, Some(0));
        // A new route of other words, from a message: added, its makes the model.
        let other = RouteValue { from_domains: vec!["market.example.org".into()], subject_contains: vec!["Order".into()], ..RouteValue::default() };
        let added = save_route_task(&file, "gift-cards", &other, &ModelValue { id: "send-a-gift-card".into(), ..model.clone() }).unwrap();
        assert_ne!(added.route, "r1");
        assert_eq!(store().get("gift-cards").unwrap().routes.len(), 2);
        // The routes' editor writes them back: `makes` and the newer Sioul's key stay; one switched off loses `makes`.
        let mut routes: Vec<RouteValue> = store().get("gift-cards").unwrap().routes.iter().map(RouteValue::from).collect();
        routes[1].makes.clear();
        set_routes(&file, "gift-cards", &routes).unwrap();
        let project = store().get("gift-cards").unwrap().clone();
        assert_eq!((project.routes[0].makes.as_str(), project.routes[1].makes.as_str()), ("send-a-gift-card", ""));
        assert!(std::fs::read_to_string(&file).unwrap().contains("later = \"a newer Sioul's\""));
        // No words at all and no route of that id: refused, nothing written.
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(save_route_task(&file, "gift-cards", &RouteValue::default(), &model).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A project's stamps (the views redesign: « Par création », « Par modification »): a
    /// new one made now; a save that changes it renews `changed`, one that changes nothing
    /// leaves the file as it was; the state, the routes and the files renew it too; a project
    /// written before says none, never guessed; given dates are written as given, anything
    /// else refused.
    #[test]
    fn a_project_says_when_it_was_made_and_changed() {
        let dir = scratch("stamps");
        let file = dir.join(FILE);
        std::fs::write(&file, "[[project]]\nid = \"old\"\ntitle = \"Old\"\n").unwrap();
        let read = |id: &str| ProjectStore::load(&dir).unwrap().get(id).unwrap().clone();
        assert_eq!((read("old").created, read("old").changed), (None, None), "written before: no date guessed");
        let id = save_project(&file, "", &ProjectEdit { title: "Garden".into(), ..ProjectEdit::default() }).unwrap();
        let made = read(&id);
        let created = made.created.clone().expect("a new project says when it was made");
        assert!(created.parse::<jiff::Timestamp>().is_ok(), "{created}");
        // The same values given back: nothing written.
        let before = std::fs::read_to_string(&file).unwrap();
        save_project(&file, &id, &ProjectEdit::of(&made)).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "no change, no stamp");
        // A change: `changed` said, `created` kept.
        save_project(&file, &id, &ProjectEdit { title: "Garden 2027".into(), ..ProjectEdit::of(&made) }).unwrap();
        let changed = read(&id);
        assert!(changed.changed.as_deref().is_some_and(|c| c.parse::<jiff::Timestamp>().is_ok()));
        assert_eq!(changed.created.as_deref(), Some(created.as_str()));
        // The state, the files and the routes renew it on a project written before.
        set_state(&file, "old", State::Closed).unwrap();
        assert!(read("old").changed.is_some() && read("old").created.is_none());
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("status = \"closed\"\nchanged = "), "the stamp last among its keys: {text}");
        // Given dates, as an import or an agent gives them; anything else refused, nothing written.
        save_project(&file, &id, &ProjectEdit { created: Some("2024-03-01".into()), changed: Some("2025-01-02T10:00:00Z".into()), ..ProjectEdit::of(&read(&id)) }).unwrap();
        assert_eq!((read(&id).created.as_deref(), read(&id).changed.as_deref()), (Some("2024-03-01"), Some("2025-01-02T10:00:00Z")));
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(save_project(&file, &id, &ProjectEdit { created: Some("last spring".into()), ..ProjectEdit::of(&read(&id)) }).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn projects_are_written_in_place() {
        let dir = scratch("projects");
        let file = dir.join(FILE);
        std::fs::write(&file, "# My projects\n[[project]]\nid = \"housing\"\ntitle = \"Housing\"\n\n[[project.route]]\nfrom_domains = [\"caf.example\"]\n").unwrap();
        let edit = ProjectEdit { title: "Studio Lumen — site".into(), kind: "project".into(), client: "Studio Lumen".into(), rate: 60.0, ..ProjectEdit::default() };
        let id = save_project(&file, "", &edit).unwrap();
        assert_eq!(id, "studio-lumen-site");
        let store = ProjectStore::load(&dir).unwrap();
        let lumen = store.get(&id).unwrap();
        assert!(lumen.is_for_client());
        assert_eq!((lumen.client.as_deref(), lumen.rate), (Some("Studio Lumen"), Some(60.0)));
        // Edited in place: the routes and the comment stay.
        save_project(&file, "housing", &ProjectEdit { title: "Housing".into(), status: "waiting".into(), ..ProjectEdit::default() }).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# My projects"));
        assert!(text.contains("from_domains = [\"caf.example\"]"));
        assert_eq!(ProjectStore::load(&dir).unwrap().get("housing").unwrap().status.as_deref(), Some("waiting"));
        assert_eq!(new_id("Studio Lumen — site", &[id]), "studio-lumen-site-2");
        // A file that cannot be read (here, not UTF-8) is never written over.
        let broken = b"# Mes projets\n[[project]]\nid = \"caf\xe9\"\n".to_vec();
        std::fs::write(&file, &broken).unwrap();
        assert!(save_project(&file, "", &ProjectEdit { title: "New".into(), ..ProjectEdit::default() }).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), broken);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_old_file_reads_and_is_written_as_before() {
        let dir = scratch("old-file");
        let old = dir.join(OLD_FILE);
        std::fs::write(&old, "# My cases\n[[case]]\nid = \"taxes\"\ntitle = \"Taxes\"\n[[case.route]]\nfrom_domains = [\"finances.example\"]\n").unwrap();
        assert_eq!(file_in(&dir), old);
        assert!(only_old_in(&dir) && !both_in(&dir));
        let store = ProjectStore::load(&dir).unwrap();
        assert_eq!((store.projects.len(), store.projects[0].routes[0].from_domains[0].as_str()), (1, "finances.example"));
        // Everything written keeps its names: an older Sioul still reads it.
        save_project(&store.file(), "", &ProjectEdit { title: "Lease".into(), ..ProjectEdit::default() }).unwrap();
        set_ai(&store.file(), "taxes", true).unwrap();
        set_routes(&store.file(), "lease", &[RouteValue { from_domains: vec!["landlord.example".into()], ..RouteValue::default() }]).unwrap();
        let text = std::fs::read_to_string(&old).unwrap();
        assert!(!dir.join(FILE).exists());
        assert!(text.starts_with("# My cases") && !text.contains("[[project") && text.matches("[[case]]").count() == 2 && text.contains("[[case.route]]"), "{text}");
        let store = ProjectStore::load(&dir).unwrap();
        // The lease, made now, stays closed to agents as every new project does (agents' access is
        // conservative by default, the owner's rule 5 of 15 December 2026); taxes, opened, stays open.
        assert_eq!(store.projects.iter().map(|p| (p.id.as_str(), p.ai, p.routes.len())).collect::<Vec<_>>(), [("taxes", true, 1), ("lease", false, 1)]);
        remove_project(&old, "lease").unwrap();
        assert!(ProjectStore::load(&dir).unwrap().get("lease").is_none());
        assert!(remove_project(&old, "lease").is_err());
        // An old file with no project yet: its first one is written as an older Sioul reads it.
        std::fs::write(&old, "# Nothing yet.\n").unwrap();
        save_project(&old, "", &ProjectEdit { title: "Garden".into(), ..ProjectEdit::default() }).unwrap();
        assert!(std::fs::read_to_string(&old).unwrap().contains("[[case]]"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_folder_gets_the_new_names() {
        let dir = scratch("new-file");
        assert_eq!(file_in(&dir), dir.join(FILE));
        // No file yet: no project, never an error (a report on 0.0.1: "file not found").
        assert!(ProjectStore::load(&dir).unwrap().projects.is_empty());
        save_project(&file_in(&dir), "", &ProjectEdit { title: "Garden".into(), ..ProjectEdit::default() }).unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains("[[project]]") && !text.contains("case"), "{text}");
        assert_eq!(ProjectStore::load(&dir).unwrap().projects[0].id, "garden");
        // Both files there: the new one is read, and the old one left as it is.
        std::fs::write(dir.join(OLD_FILE), "[[case]]\nid = \"old\"\ntitle = \"Old\"\n").unwrap();
        assert!(both_in(&dir) && !only_old_in(&dir));
        assert_eq!(ProjectStore::load(&dir).unwrap().projects.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["garden"]);
        // A file holding both tables, edited by hand: every project is read and found.
        std::fs::write(dir.join(FILE), "[[project]]\nid = \"a\"\ntitle = \"A\"\n\n[[case]]\nid = \"b\"\ntitle = \"B\"\n").unwrap();
        assert_eq!(ProjectStore::load(&dir).unwrap().projects.len(), 2);
        set_ai(&dir.join(FILE), "b", true).unwrap();
        assert!(ProjectStore::load(&dir).unwrap().get("b").unwrap().ai);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A blank profile, on Windows and on a phone (a report on 0.0.1): the
    /// notes folder there and empty. The window's "New project" reads the
    /// list first (`ProjectStore::load`), then writes the first project:
    /// neither says "file not found". A notes folder that is set and missing
    /// (a drive not plugged in) is said as one, and "New project" never makes
    /// it. A file there that does not read, or empty beside an earlier copy
    /// (a write cut short by the system), stays an error, and is never
    /// written over.
    #[test]
    fn a_first_project_on_a_blank_profile_is_made() {
        let base = scratch("blank-projects");
        let root = base.join("empty");
        std::fs::create_dir_all(&root).unwrap();
        let store = ProjectStore::load(&root).unwrap();
        assert!(store.projects.is_empty());
        let id = save_project(&store.file(), "", &ProjectEdit { title: "Taxes".into(), ..ProjectEdit::default() }).unwrap();
        assert_eq!(ProjectStore::load(&root).unwrap().get(&id).map(|p| p.title.as_str()), Some("Taxes"));
        assert!(!root.join("sioul-projects.toml.new").exists(), "nothing half written left");
        // Set and missing: said, and never made.
        let unplugged = base.join("unplugged").join("Notes");
        let said = ProjectStore::load(&unplugged).unwrap_err();
        assert!(said.contains("not reachable"), "{said}");
        assert!(save_project(&file_in(&unplugged), "", &ProjectEdit { title: "Lost".into(), ..ProjectEdit::default() }).is_err());
        assert!(!unplugged.exists() && !base.join("unplugged").exists(), "a chosen folder is never made by a write");
        // A folder by the list's name: an error.
        let broken = base.join("broken");
        std::fs::create_dir_all(broken.join(FILE)).unwrap();
        assert!(ProjectStore::load(&broken).is_err(), "a list that does not read is an error");
        // Empty beside an earlier copy: an error, and the copy kept; empty alone: no project.
        let cut = base.join("cut");
        std::fs::create_dir_all(&cut).unwrap();
        std::fs::write(cut.join(FILE), "").unwrap();
        assert!(ProjectStore::load(&cut).unwrap().projects.is_empty(), "empty, nothing beside: no project");
        std::fs::write(cut.join("sioul-projects.toml.new"), "[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n").unwrap();
        assert!(ProjectStore::load(&cut).unwrap_err().contains("earlier copy"));
        assert!(save_project(&cut.join(FILE), "", &ProjectEdit { title: "New".into(), ..ProjectEdit::default() }).is_err(), "never written over");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn renaming_keeps_everything_and_a_copy() {
        let dir = scratch("rename");
        let old = dir.join(OLD_FILE);
        let text = "# My cases: kept as I wrote them.\n\n[[case]] # the taxes\nid = \"taxes\"\ntitle = \"Taxes\"\nfiles = [\"admin/taxes.md\"]\nstatus = \"open\"\n\n[[case.route]]\nfrom_domains = [\"finances.example\"]\nsubject_contains = [\"avis\"]\n\n[[case.route]]\nattachment_contains = [\"devis\"]\n\n# A client.\n[[case]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\nkind = \"project\"\nclient = \"sioul:contact/lumen\"\nrate = 60.5\nbudget = \"work\"\narea = \"personal\"\nai = true\n";
        std::fs::write(&old, text).unwrap();
        let before = ProjectStore::load(&dir).unwrap().projects;
        assert_eq!(before.len(), 2);
        let kept = rename_file(&dir).unwrap();
        // The copy, beside it, byte for byte; the old name gone; the new one read.
        assert_eq!((kept.clone(), std::fs::read_to_string(&kept).unwrap()), (dir.join(BEFORE_RENAME), text.to_string()));
        assert!(!old.exists() && file_in(&dir) == dir.join(FILE));
        let renamed = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(renamed.starts_with("# My cases: kept as I wrote them.") && renamed.contains("[[project]] # the taxes") && renamed.contains("# A client.\n[[project]]"), "{renamed}");
        assert!(renamed.matches("[[project.route]]").count() == 2 && !renamed.contains("[[case"), "{renamed}");
        // Every field, the AI field included, in the same order.
        assert_eq!(ProjectStore::load(&dir).unwrap().projects, before);
        assert!(ProjectStore::load(&dir).unwrap().get("lumen").unwrap().ai);
        // Never twice, and never over a file of the new name.
        assert!(rename_file(&dir).is_err());
        std::fs::write(&old, text).unwrap();
        assert!(rename_file(&dir).is_err());
        assert_eq!(std::fs::read_to_string(&old).unwrap(), text);
        // A second renaming, later, keeps the first copy.
        std::fs::remove_file(dir.join(FILE)).unwrap();
        assert_eq!(rename_file(&dir).unwrap(), dir.join(format!("{BEFORE_RENAME}-2")));
        assert_eq!(std::fs::read_to_string(dir.join(BEFORE_RENAME)).unwrap(), text);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn routes_are_written_in_place() {
        let dir = scratch("routes");
        let path = dir.join(FILE);
        std::fs::write(&path, "# My projects.\n[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n[[project.route]]\nfrom_domains = [\"old.example\"]\n\n[[project]]\nid = \"bill\"\ntitle = \"Bill\"\n").unwrap();
        set_routes(&path, "taxes", &[RouteValue { from_domains: vec!["finances.example".into()], subject_contains: vec!["avis".into()], ..RouteValue::default() }, RouteValue::default()]).unwrap();
        let store = ProjectStore::load(&dir).unwrap();
        assert_eq!(store.projects[0].routes.len(), 1);
        assert_eq!((store.projects[0].routes[0].from_domains.clone(), store.projects[0].routes[0].subject_contains.clone()), (vec!["finances.example".to_string()], vec!["avis".to_string()]));
        assert_eq!(store.projects[1].title, "Bill");
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# My projects."));
        // Each route written takes an id, and keeps it when it is edited; a new one takes its own.
        let id = store.projects[0].routes[0].id.clone();
        assert!(!id.is_empty());
        let edited = RouteValue { subject_contains: vec!["avis".into(), "taxe".into()], ..RouteValue::from(&store.projects[0].routes[0]) };
        set_routes(&path, "taxes", &[edited, RouteValue { from_addresses: vec!["impots@example.org".into()], ..RouteValue::default() }]).unwrap();
        let routes = ProjectStore::load(&dir).unwrap().projects[0].routes.clone();
        assert!(routes.len() == 2 && routes[0].id == id && routes[0].subject_contains.len() == 2 && !routes[1].id.is_empty() && routes[1].id != id, "{routes:?}");
        // Routes written before ids take the same first ids on any device (R1); two alike, two ids.
        let text = "[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n[[project.route]]\nfrom_domains = [\"old.example\"]\n";
        let ids_of = |name: &str| {
            let d = scratch(name);
            std::fs::write(d.join(FILE), text).unwrap();
            let shown: Vec<RouteValue> = ProjectStore::load(&d).unwrap().projects[0].routes.iter().map(RouteValue::from).collect();
            let twice: Vec<RouteValue> = shown.iter().chain(shown.iter()).cloned().collect();
            set_routes(&d.join(FILE), "taxes", &twice).unwrap();
            let ids: Vec<String> = ProjectStore::load(&d).unwrap().projects[0].routes.iter().map(|r| r.id.clone()).collect();
            std::fs::remove_dir_all(&d).unwrap();
            ids
        };
        let (one, other) = (ids_of("routes-desk"), ids_of("routes-phone"));
        assert!(one == other && one.len() == 2 && one[0] != one[1] && one.iter().all(|id| id.starts_with("route-")), "{one:?} {other:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A route taken out (a removed rule did its work) and put back by its
    /// Undo: back at its place, whole, a key a newer Sioul wrote included,
    /// and a route added in between on another device kept; never twice.
    #[test]
    fn a_route_taken_out_comes_back_alone_at_its_place() {
        let dir = scratch("route-back");
        let path = dir.join(FILE);
        std::fs::write(&path, "# Mine.\n[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n[[project.route]]\nid = \"r1\"\nfrom_domains = [\"one.example\"]\n[[project.route]]\nid = \"r2\"\nfrom_domains = [\"two.example\"]\nlater = \"kept\"\n[[project.route]]\nid = \"r3\"\nfrom_domains = [\"three.example\"]\n\n[[project]]\nid = \"bill\"\ntitle = \"Bill\"\n").unwrap();
        let taken = take_route(&path, "taxes", "r2").unwrap().expect("taken");
        assert!(take_route(&path, "taxes", "nothing").unwrap().is_none());
        let ids = |dir: &Path| ProjectStore::load(dir).unwrap().projects[0].routes.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&dir), ["r1", "r3"]);
        // Another device adds a route meanwhile; the Undo keeps it.
        let mut now: Vec<RouteValue> = ProjectStore::load(&dir).unwrap().projects[0].routes.iter().map(RouteValue::from).collect();
        now.push(RouteValue { id: "r4".into(), from_domains: vec!["four.example".into()], ..RouteValue::default() });
        set_routes(&path, "taxes", &now).unwrap();
        put_route_back(&path, &taken).unwrap();
        assert_eq!(ids(&dir), ["r1", "r2", "r3", "r4"]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Mine.") && text.contains("later = \"kept\""), "{text}");
        put_route_back(&path, &taken).unwrap();
        assert_eq!(ids(&dir), ["r1", "r2", "r3", "r4"], "never twice");
        // The last route taken out, then every other removed elsewhere: it comes back under its own
        // project, never under the one that now follows closer in the file.
        let last = take_route(&path, "taxes", "r4").unwrap().expect("taken");
        set_routes(&path, "taxes", &[]).unwrap();
        put_route_back(&path, &last).unwrap();
        let store = ProjectStore::load(&dir).unwrap();
        assert_eq!(ids(&dir), ["r4"]);
        assert!(store.projects[1].id == "bill" && store.projects[1].routes.is_empty(), "{:?}", store.projects[1].routes);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn projects_are_closed_to_agents_until_opened_and_new_ones_open() {
        let dir = scratch("ai");
        let path = dir.join(FILE);
        // A file written before the field: every project closed.
        std::fs::write(&path, "# Mine.\n[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n\n[[project]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\nkind = \"project\"\n").unwrap();
        assert!(ProjectStore::load(&dir).unwrap().projects.iter().all(|p| !p.ai));
        set_ai(&path, "lumen", true).unwrap();
        let store = ProjectStore::load(&dir).unwrap();
        assert_eq!(store.projects.iter().map(|p| (p.id.as_str(), p.ai)).collect::<Vec<_>>(), [("taxes", false), ("lumen", true)]);
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Mine."));
        // A form that does not say it keeps it; one that does changes it.
        save_project(&path, "lumen", &ProjectEdit { title: "Studio Lumen".into(), kind: "project".into(), ..ProjectEdit::default() }).unwrap();
        assert!(ProjectStore::load(&dir).unwrap().get("lumen").unwrap().ai);
        assert_eq!(ProjectEdit::of(ProjectStore::load(&dir).unwrap().get("lumen").unwrap()).ai, Some(true));
        save_project(&path, "lumen", &ProjectEdit { title: "Studio Lumen".into(), ai: Some(false), ..ProjectEdit::default() }).unwrap();
        assert!(!ProjectStore::load(&dir).unwrap().get("lumen").unwrap().ai);
        // Closed writes nothing: absent is closed.
        assert!(!std::fs::read_to_string(&path).unwrap().contains("ai ="));
        assert!(set_ai(&path, "nowhere", true).is_err());
        // A project made now opens only as its maker says (the profile's default, rule 5 of 15
        // December 2026); said nothing of, it stays closed.
        let made = save_project(&path, "", &ProjectEdit { title: "Garden".into(), ..ProjectEdit::default() }).unwrap();
        let open = save_project(&path, "", &ProjectEdit { title: "Choir".into(), ai: Some(true), ..ProjectEdit::default() }).unwrap();
        let shut = save_project(&path, "", &ProjectEdit { title: "Diary".into(), ai: Some(false), ..ProjectEdit::default() }).unwrap();
        let store = ProjectStore::load(&dir).unwrap();
        assert!(!store.get(&made).unwrap().ai && store.get(&open).unwrap().ai && !store.get(&shut).unwrap().ai && !store.get("taxes").unwrap().ai);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn card(from: &str, subject: &str) -> Card {
        let raw = format!("From: {from}\r\nSubject: {subject}\r\n\r\nBonjour.\r\n");
        Card::from_bytes(raw.as_bytes()).unwrap()
    }

    fn store() -> ProjectStore {
        let projects = read_projects(
            r#"
            [[project]]
            id = "taxes"
            title = "Taxes"
            [[project.route]]
            from_domains = ["finances.example"]

            [[project]]
            id = "bill"
            title = "The canteen bill"
            [[project.route]]
            from_domains = ["finances.example"]
            subject_contains = ["titre", "avis des sommes"]
            "#,
        )
        .unwrap();
        ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects, ties: Default::default(), people: Default::default() }
    }

    #[test]
    fn routes_by_domain_and_subject() {
        let s = store();
        let notice = card("DGFiP <ne-pas-repondre@dgfip.finances.example>", "Votre avis d'impôt");
        let ids: Vec<&str> = s.route(&notice).iter().map(|r| r.project.id.as_str()).collect();
        assert_eq!(ids, vec!["taxes"]);
        let bill = card("<noreply@dgfip.finances.example>", "Avis des sommes à payer");
        let ids: Vec<&str> = s.route(&bill).iter().map(|r| r.project.id.as_str()).collect();
        assert_eq!(ids, vec!["taxes", "bill"]);
    }

    #[test]
    fn attachments_and_conversations() {
        let projects = read_projects("[[case]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\n[[case.route]]\nattachment_contains = [\"devis\"]\n").unwrap();
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects, ties: Default::default(), people: Default::default() };
        let quote = "From: Jane <jane@lumen.example.net>\r\nSubject: Our offer\r\nMessage-ID: <q1@lumen.example.net>\r\nMIME-Version: 1.0\r\n\
            Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nHere it is.\r\n--b\r\n\
            Content-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"Devis_Lumen_2026.pdf\"\r\n\r\nJVBERi0=\r\n--b--\r\n";
        let quote = Card::from_bytes(quote.as_bytes()).unwrap();
        let routed = store.route(&quote);
        assert_eq!(routed.first().map(|r| (r.project.id.as_str(), r.matched[0].field)), Some(("lumen", RouteField::Attachment)));
        // The answer has no attachment: it follows the quote once the quote is tied to the project.
        let answer = Card::from_bytes(b"From: Jane <jane@lumen.example.net>\r\nSubject: Re: Our offer\r\nIn-Reply-To: <q1@lumen.example.net>\r\n\r\nAny question?\r\n").unwrap();
        assert!(store.route(&answer).is_empty());
        store.ties.insert("q1@lumen.example.net".into(), "lumen".into());
        store.people = People::of(|id| if id == "q1@lumen.example.net" { vec!["jane@lumen.example.net".into(), "you@home.example".into()] } else { Vec::new() });
        assert_eq!(store.route(&answer).first().map(|r| (r.project.id.as_str(), r.matched[0].field)), Some(("lumen", RouteField::Thread)));
    }

    /// A Message-ID this device holds from two senders is contested: a
    /// message bearing it is not the project's through it, whoever sent it,
    /// and it gives nobody, so a message citing it joins only from a sender
    /// the project's routes name. A copy nothing proves is never where a
    /// conversation's people come from.
    #[test]
    fn a_message_id_shown_by_two_senders_ties_nothing() {
        let projects = read_projects("[[project]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\n[[project.route]]\nfrom_addresses = [\"bob@partner.example\"]\nsubject_contains = [\"devis\"]\n").unwrap();
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects, ties: Default::default(), people: Default::default() };
        store.ties.insert("q1@lumen.example.net".into(), "lumen".into());
        store.ties.insert("q2@lumen.example.net".into(), "lumen".into());
        let copy = |from: &str, proven: bool, people: &[&str]| MessageCopy { from: from.into(), proven, people: people.iter().map(|p| (*p).to_string()).collect() };
        let (jane, mallory) = (copy("jane@lumen.example.net", true, &["jane@lumen.example.net", "you@home.example"]), copy("mallory@else.example", true, &["mallory@else.example", "you@home.example"]));
        let (q1, q2) = (vec![mallory.clone(), jane.clone()], vec![jane.clone(), jane.clone()]);
        store.people = People::of_copies(move |id| match id {
            "q1@lumen.example.net" => q1.clone(),
            "q2@lumen.example.net" => q2.clone(),
            _ => Vec::new(),
        });
        let bearing = |from: &str, id: &str| Card::from_bytes(format!("From: {from}\r\nSubject: Quote\r\nMessage-ID: <{id}>\r\n\r\nHi.\r\n").as_bytes()).unwrap();
        let citing = |from: &str, cites: &str| Card::from_bytes(format!("From: {from}\r\nSubject: Re: Quote\r\nMessage-ID: <r-{}@x.example>\r\nReferences: <{cites}>\r\n\r\nHi.\r\n", from.len()).as_bytes()).unwrap();
        let project = |card: &Card| store.route(card).first().map(|r| r.project.id.clone());
        assert!(store.people.contested("q1@lumen.example.net") && store.people.get("q1@lumen.example.net").is_empty(), "two senders: nobody");
        assert_eq!(project(&bearing("Jane <jane@lumen.example.net>", "q1@lumen.example.net")), None, "the genuine copy is not the project's through the id");
        assert_eq!(project(&bearing("Mallory <mallory@else.example>", "q1@lumen.example.net")), None, "nor the other one");
        assert_eq!(project(&Card { from_address: None, ..bearing("Mallory <mallory@else.example>", "q1@lumen.example.net") }), None, "proven or not");
        assert_eq!(project(&citing("Jane <jane@lumen.example.net>", "q1@lumen.example.net")), None, "citing it: nobody's conversation");
        assert_eq!(project(&citing("Mallory <mallory@else.example>", "q1@lumen.example.net")), None);
        assert_eq!(project(&citing("Bob <bob@partner.example>", "q1@lumen.example.net")).as_deref(), Some("lumen"), "a sender the routes name");
        // One sender, two copies (a message in two folders): its tie and its people hold.
        assert!(!store.people.contested("q2@lumen.example.net"));
        assert_eq!(project(&bearing("Jane <jane@lumen.example.net>", "q2@lumen.example.net")).as_deref(), Some("lumen"));
        assert_eq!(project(&citing("You <you@home.example>", "q2@lumen.example.net")).as_deref(), Some("lumen"));
        // The people come from the first copy something proves, never from an unproven one.
        let unproven = copy("jane@lumen.example.net", false, &["jane@lumen.example.net", "mallory@else.example"]);
        assert_eq!(Known::of(&[unproven.clone(), jane.clone()]), Known { people: jane.people.clone(), contested: false });
        assert_eq!(Known::of(std::slice::from_ref(&unproven)), Known::default(), "no proven copy: nobody");
        assert!(Known::of(&[jane.clone(), copy("", true, &[])]).contested, "a copy without a sender counts as another");
        // A copy read from its headers: proven unless its checks both fail with nothing to vouch for it, or its domain disowns it.
        let trusted = ["mx.provider.example".to_string()];
        let head = |auth: &str| format!("{auth}From: Jane <Jane@Lumen.example.net>\r\nTo: you@home.example\r\nCc: Ann <ann@lumen.example.net>\r\nMessage-ID: <q1@lumen.example.net>\r\n\r\n");
        let read = |auth: &str| MessageCopy::read(head(auth).as_bytes(), &trusted, &[]).unwrap();
        assert_eq!(read(""), MessageCopy { from: "jane@lumen.example.net".into(), proven: true, people: vec!["ann@lumen.example.net".into(), "jane@lumen.example.net".into(), "you@home.example".into()] });
        assert!(read("Authentication-Results: mx.provider.example; spf=pass smtp.mailfrom=lumen.example.net; dkim=pass header.d=lumen.example.net; dmarc=pass header.from=lumen.example.net\r\n").proven);
        assert!(!read("Authentication-Results: mx.provider.example; spf=fail smtp.mailfrom=lumen.example.net; dkim=fail header.d=lumen.example.net\r\n").proven, "nothing proves it");
        assert!(!read("Authentication-Results: mx.provider.example; dmarc=fail policy.dmarc=reject header.from=lumen.example.net\r\n").proven, "its domain disowns it");
        assert!(read("Authentication-Results: elsewhere.example; spf=fail smtp.mailfrom=lumen.example.net; dkim=fail header.d=lumen.example.net\r\n").proven, "results its account does not trust say nothing");
    }

    /// A conversation brings a message into its project only from its own
    /// people: one who wrote or received the message it cites (your own
    /// address among them), or a sender the project's routes name. A sender
    /// who neither wrote nor received the message it cites stays out, and so
    /// does a sender nothing proves (given without its address); a message
    /// tied itself is its project's.
    #[test]
    fn a_conversation_brings_in_only_its_own_people() {
        let projects = read_projects("[[project]]\nid = \"lumen\"\ntitle = \"Studio Lumen\"\n[[project.route]]\nfrom_addresses = [\"bob@partner.example\"]\nsubject_contains = [\"devis\"]\n").unwrap();
        let mut store = ProjectStore { root: PathBuf::from("."), notes: PathBuf::from("."), projects, ties: Default::default(), people: Default::default() };
        store.ties.insert("q1@lumen.example.net".into(), "lumen".into());
        store.ties.insert("n7@lists.example.org".into(), "lumen".into());
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = std::sync::Arc::clone(&asked);
        store.people = People::of(move |id| {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            match id {
                "q1@lumen.example.net" => vec!["jane@lumen.example.net".into(), "you@home.example".into()],
                "n7@lists.example.org" => vec!["news@lists.example.org".into(), "you@home.example".into()],
                _ => Vec::new(),
            }
        });
        let citing = |from: &str, cites: &str| Card::from_bytes(format!("From: {from}\r\nSubject: Re: hello\r\nMessage-ID: <{}@x.example>\r\nReferences: <{cites}>\r\n\r\nHi.\r\n", from.replace(['<', '>', ' ', '@'], "")).as_bytes()).unwrap();
        let project = |card: &Card| store.route(card).first().map(|r| (r.project.id.clone(), r.matched[0].field));
        let thread = Some(("lumen".to_string(), RouteField::Thread));
        assert_eq!(project(&citing("Jane <jane@lumen.example.net>", "q1@lumen.example.net")), thread, "the cited message is from this sender");
        assert_eq!(project(&citing("You <you@home.example>", "q1@lumen.example.net")), thread, "you received it");
        assert_eq!(project(&citing("Bob <bob@partner.example>", "q1@lumen.example.net")), thread, "the routes name him");
        assert_eq!(project(&citing("Mallory <mallory@else.example>", "q1@lumen.example.net")), None, "a stranger citing it");
        // What it cites all the same: said on its row (`porch::Reason::CitesProject`); never its own tie.
        assert_eq!(store.cited(&citing("Mallory <mallory@else.example>", "q1@lumen.example.net")).map(|p| p.id.as_str()), Some("lumen"));
        assert_eq!(store.cited(&citing("Mallory <mallory@else.example>", "nothing@else.example")).map(|p| p.id.as_str()), None, "no tied message cited");
        assert_eq!(project(&citing("Mallory <mallory@else.example>", "n7@lists.example.org")), None, "a message of the project this sender neither wrote nor received");
        assert_eq!(project(&citing("News <news@lists.example.org>", "n7@lists.example.org")), thread);
        let unproven = Card { from_address: None, ..citing("Jane <jane@lumen.example.net>", "q1@lumen.example.net") };
        assert_eq!(project(&unproven), None, "nothing proves its sender");
        let own = Card::from_bytes(b"From: Mallory <mallory@else.example>\r\nSubject: Hello\r\nMessage-ID: <m9@else.example>\r\n\r\nHi.\r\n").unwrap();
        store.ties.insert("m9@else.example".into(), "lumen".into());
        assert_eq!(store.route(&own).first().map(|r| r.project.id.as_str()), Some("lumen"), "tied itself");
        assert!(store.cited(&own).is_none(), "its own tie is no citation");
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 3, "each tied message asked once, cited or borne");
        assert_eq!(people_in(b"From: A <A@One.example>\r\nTo: b@two.example, C <c@three.example>\r\nCc: d@four.example\r\n\r\n"), ["a@one.example", "b@two.example", "c@three.example", "d@four.example"]);
    }

    #[test]
    fn domain_boundaries() {
        assert!(domain_matches("dgfip.finances.example", "finances.example"));
        assert!(!domain_matches("notfinances.example", "finances.example"));
        assert!(domain_matches("insurer.example", "@insurer.example"));
    }
}
