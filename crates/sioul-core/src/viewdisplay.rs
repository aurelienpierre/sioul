// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a full view's head shows, kept on this device (`view-display.toml`
//! in the state folder): its states, its domains, its categories, its
//! project, the sources switched off, its own filter, its sort and the
//! sort's direction, one table per view (docs/qt-quick.md, rule 14, "What a
//! view keeps"). One shape for every view; a view uses the fields it has.
//!
//! A full list never follows the hours by itself (docs/areas.md): `areas`
//! is every domain until you tick others, and stays as you left it at any
//! hour. "Selon vos heures" ticked (`hours`) gives the choice back to the
//! hours. Nothing here expires.
//!
//! Never shared with other devices: screens and habits differ. Read and
//! set field by field for agents (the standing rule of 12 December 2026:
//! every field through MCP; `view_display` in the MCP tools). The window
//! writes one view at a time, under the file's lock, the others kept as
//! they are on disk: what an agent set for another view stays.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The full views that keep a display, by the name the file gives them.
pub const VIEWS: &[&str] = &["mail", "tasks", "day", "routines", "agenda", "projects", "time", "budgets", "movements", "invoices", "supplies", "letters", "bookmarks", "notes", "papers", "texts", "contacts"];

/// The fields of a view's display, as the file and the agents name them.
pub const FIELDS: &[&str] = &["states", "areas", "hours", "categories", "project", "sources_off", "own", "sort", "reverse", "columns", "passed"];

/// The columns the supplies' inventory may show (« Colonnes », SuppliesTable.qml), beside
/// `fields.<id>`, a field of the person's own. `batch`, `expiry`, `opened`, `limit`, `in` and `order` are a lot's;
/// `keeps_months` is the supply's usual, and a lot's own on its line.
pub const SUPPLY_COLUMNS: &[&str] = &["name", "category", "area", "counted", "batch", "expiry", "opened", "keeps_months", "limit", "low_at", "unit", "packaging", "per_pack", "ean", "buy", "buy_vat", "sell", "bought_by", "reference", "sku", "link", "project", "place", "in", "order", "note"];

/// The columns a later Sioul shows from the start, each with the first `columns_known` that holds
/// it: columns chosen before are shown with them once (`with_new_columns`).
const COLUMNS_SINCE: &[(u32, &str)] = &[(1, "area"), (1, "batch"), (1, "expiry"), (2, "opened"), (2, "keeps_months"), (2, "limit")];

/// The latest of them: what `columns_known` says once columns are chosen.
const COLUMNS_KNOWN: u32 = 2;

/// The four domains, as `areas` names them.
pub const AREAS: &[&str] = &["work", "admin", "household", "leisure"];

/// What one view's head shows. Every field empty or off is the view's usual state.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    /// The states ticked, by the type's own words ("todo", "open"…); none: the view's usual states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<Vec<String>>,
    /// The domains ticked; none: every domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub areas: Option<Vec<String>>,
    /// "Selon vos heures" ticked: the domains as the hours say, not `areas`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hours: bool,
    /// The categories ticked, by id ("none" for what has no category); empty: every one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// One project, by id; empty: every project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// The sources switched off (addresses, agendas, lists, address books, accounts), by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources_off: Vec<String>,
    /// The view's own filter (the person in Papers, the client in Invoices…); empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub own: String,
    /// The order, by the view's own words ("date", "created"…); empty: the view's usual.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sort: String,
    /// The order reversed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// The columns of a table, by its fields' names, in their order (the supplies' «
    /// Inventaire »: "name", "counted", a field of the person's own as `fields.<id>`…); empty:
    /// the table's usual columns. Older devices read past it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// Which of the columns shown from the start existed when `columns` were chosen
    /// (`COLUMNS_SINCE`): a newer one is shown once, and taken off stays so. Kept by
    /// `set_in`, no one's to set; an older Sioul drops it, and they are shown once more.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub columns_known: u32,
    /// « Date passée » (Tasks' full views, and « La journée » as the view "day"): what was asked
    /// before today and is still open; empty, shown with the rest; "hidden"; "only". Older devices read past it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passed: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A view's columns chosen before newer ones came, with them.
fn with_new_columns(mut display: Display) -> Display {
    if !display.columns.is_empty() {
        for (since, column) in COLUMNS_SINCE {
            if display.columns_known < *since && !display.columns.iter().any(|c| c == column) {
                display.columns.push((*column).to_string());
            }
        }
        display.columns_known = COLUMNS_KNOWN.max(display.columns_known);
    }
    display
}

/// The file, in Sioul's state folder.
pub fn path() -> PathBuf {
    crate::config::state_dir().join("view-display.toml")
}

/// Every view's display as the file at `path` says it; a view it does not
/// name, or a file that does not read, is the usual state.
pub fn read_in(path: &Path) -> BTreeMap<String, Display> {
    let all: BTreeMap<String, Display> = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    all.into_iter().map(|(view, display)| (view, with_new_columns(display))).collect()
}

/// One view's display, as the file at `path` says it.
pub fn of(path: &Path, view: &str) -> Display {
    read_in(path).remove(view).unwrap_or_default()
}

fn known(view: &str) -> Result<(), String> {
    if VIEWS.contains(&view) { Ok(()) } else { Err(format!("“{view}” is none of the views that keep a display: {}.", VIEWS.join(", "))) }
}

/// One view's display written into the file at `path`, under its lock, the
/// other views kept as the file holds them; whether it changed. A view the
/// list does not know is refused, and nothing is written.
pub fn set_in(path: &Path, view: &str, display: &Display) -> Result<bool, String> {
    known(view)?;
    // Columns given now were chosen among those of now.
    let display = &Display { columns_known: if display.columns.is_empty() { 0 } else { COLUMNS_KNOWN.max(display.columns_known) }, ..display.clone() };
    crate::filelock::with_lock(path, || -> Result<bool, String> {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let mut all: BTreeMap<String, Display> = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let before = all.get(view).cloned().unwrap_or_default();
        if before == *display {
            return Ok(false);
        }
        if *display == Display::default() {
            all.remove(view);
        } else {
            all.insert(view.to_string(), display.clone());
        }
        let written = toml::to_string(&all).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        crate::filelock::replace(path, written.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
}

/// A list as an agent writes it: words between commas, blanks dropped.
fn list(value: &str) -> Vec<String> {
    value.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn yes_or_no(field: &str, value: &str) -> Result<bool, String> {
    match value.trim() {
        "yes" | "true" | "on" => Ok(true),
        "no" | "false" | "off" | "" => Ok(false),
        other => Err(format!("“{field}” is yes or no; not “{other}”.")),
    }
}

/// One field of a view's display as an agent gives it, as text: lists
/// between commas; `areas` "all" (or nothing) for every domain; `states`
/// nothing for the view's usual states; `hours` and `reverse` yes or no.
pub fn with_field(mut display: Display, field: &str, value: &str) -> Result<Display, String> {
    match field {
        "states" => display.states = if value.trim().is_empty() { None } else { Some(list(value)) },
        "areas" => {
            let areas = list(value);
            if areas.is_empty() || (areas.len() == 1 && areas[0] == "all") {
                display.areas = None;
            } else {
                if let Some(wrong) = areas.iter().find(|a| !AREAS.contains(&a.as_str())) {
                    return Err(format!("“{wrong}” is no domain: {} (or all).", AREAS.join(", ")));
                }
                display.areas = Some(AREAS.iter().filter(|a| areas.iter().any(|b| b == *a)).map(|a| (*a).to_string()).collect());
            }
        }
        "hours" => display.hours = yes_or_no(field, value)?,
        "categories" => display.categories = list(value),
        "project" => display.project = value.trim().to_string(),
        "sources_off" => display.sources_off = list(value),
        "own" => display.own = value.trim().to_string(),
        "sort" => display.sort = value.trim().to_string(),
        "reverse" => display.reverse = yes_or_no(field, value)?,
        "columns" => display.columns = list(value),
        "passed" => display.passed = value.trim().to_string(),
        other => return Err(format!("“{other}” is none of a view's display fields: {}.", FIELDS.join(", "))),
    }
    Ok(display)
}

/// The words a view gives a field its own meaning with, where it has a fixed
/// set (review-1 A4): the Agenda's states (an event's status, RFC 5545) and its
/// orders ("" by date, "category"). A word outside the set would narrow the
/// view to nothing, so it is refused. None: the field takes any word.
pub fn words_of(view: &str, field: &str) -> Option<&'static [&'static str]> {
    match (view, field) {
        ("agenda", "states") => Some(&["confirmed", "tentative", "cancelled"]),
        ("agenda", "sort") => Some(&["", "category"]),
        // The tab « Routines »'s states (chores-routines §5.1): « À faire », « Au repos », « Arrêtées ».
        ("routines", "states") => Some(&["today", "resting", "stopped"]),
        ("tasks" | "day", "passed") => Some(&["", "hidden", "only"]),
        _ => None,
    }
}

/// A field's words checked against the view's own (`words_of`).
fn view_words(view: &str, field: &str, value: &str) -> Result<(), String> {
    let Some(words) = words_of(view, field) else { return Ok(()) };
    let said: Vec<String> = if matches!(field, "sort" | "passed") { vec![value.trim().to_string()] } else { list(value) };
    match said.iter().find(|w| !words.contains(&w.as_str())) {
        Some(wrong) => Err(format!("“{wrong}” is no word of the {view} view's {field}: {}.", words.iter().map(|w| if w.is_empty() { "nothing (the usual)" } else { *w }).collect::<Vec<_>>().join(", "))),
        None => Ok(()),
    }
}

/// A field's value in the view's own words, where it has some (`words_of`):
/// case aside, and the Agenda's "canceled" as "cancelled", as the Agenda reads
/// them (`thingsearch::EventStatus::parse`; review-3 A8). Any other: as said.
fn in_view_words(view: &str, field: &str, value: &str) -> String {
    if words_of(view, field).is_none() {
        return value.to_string();
    }
    let word = |w: &str| {
        let w = w.trim().to_lowercase();
        if view == "agenda" && w == "canceled" { "cancelled".to_string() } else { w }
    };
    if matches!(field, "sort" | "passed") { word(value) } else { list(value).iter().map(|w| word(w)).collect::<Vec<_>>().join(",") }
}

/// One field of one view set in the file at `path`; whether it changed.
/// A word the view does not give that field is refused (`words_of`).
pub fn set_field_in(path: &Path, view: &str, field: &str, value: &str) -> Result<bool, String> {
    known(view)?;
    // The tab « Routines » keeps its states alone: its domains and categories are the tasks' view's.
    if view == "routines" && field != "states" {
        return Err(format!("The routines' view keeps its states alone (today, resting, stopped); its {field} is the tasks' view's: set it there."));
    }
    // « La journée » keeps « Date passée » alone, which only Tasks' views have.
    if (view == "day") != (field == "passed") && !(view == "tasks" && field == "passed") {
        return Err(if view == "day" { format!("The day's page keeps « Date passée » alone (passed): it has no {field}.") } else { format!("The {view} view has no « Date passée »: only the tasks' and the day's do.") });
    }
    let value = in_view_words(view, field, value);
    view_words(view, field, &value)?;
    // Columns are the inventory's alone, each a supply's field (review 34 R34-10: refused before
    // writing, never kept as a word the table ignores).
    if field == "columns" {
        if view != "supplies" {
            return Err(format!("The {view} view shows no columns: only the supplies' inventory does."));
        }
        if let Some(wrong) = list(&value).iter().find(|c| !SUPPLY_COLUMNS.contains(&c.as_str()) && c.strip_prefix("fields.").is_none_or(|id| id.trim().is_empty())) {
            return Err(format!("“{wrong}” is no column of the inventory: {}, or fields.<id> for a field of the person's own.", SUPPLY_COLUMNS.join(", ")));
        }
    }
    let display = with_field(of(path, view), field, &value)?;
    set_in(path, view, &display)
}

/// A field said as text, the way an agent writes it back (`with_field`).
pub fn field_text(display: &Display, field: &str) -> String {
    match field {
        "states" => display.states.as_ref().map(|s| s.join(",")).unwrap_or_default(),
        "areas" => display.areas.as_ref().map(|s| s.join(",")).unwrap_or_else(|| "all".to_string()),
        "hours" => if display.hours { "yes" } else { "no" }.to_string(),
        "categories" => display.categories.join(","),
        "project" => display.project.clone(),
        "sources_off" => display.sources_off.join(","),
        "own" => display.own.clone(),
        "sort" => display.sort.clone(),
        "reverse" => if display.reverse { "yes" } else { "no" }.to_string(),
        "columns" => display.columns.join(","),
        "passed" => display.passed.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-viewdisplay-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Nothing kept is the usual state: every domain, no hours; a view
    /// written, then another, the first kept; the usual state written
    /// again leaves the file without that view.
    #[test]
    fn each_view_keeps_its_own_display_and_the_others_stay() {
        let dir = scratch("views");
        let file = dir.join("view-display.toml");
        assert_eq!(of(&file, "mail"), Display::default());
        assert_eq!(of(&file, "mail").areas, None, "every domain until you tick others");
        let mail = Display { areas: Some(vec!["work".into(), "leisure".into()]), sort: "conversation".into(), ..Display::default() };
        assert_eq!(set_in(&file, "mail", &mail), Ok(true));
        assert_eq!(set_in(&file, "mail", &mail), Ok(false), "the same again changes nothing");
        let projects = Display { states: Some(vec!["open".into(), "closed".into()]), ..Display::default() };
        assert_eq!(set_in(&file, "projects", &projects), Ok(true));
        assert_eq!(of(&file, "mail"), mail);
        assert_eq!(of(&file, "projects"), projects);
        assert_eq!(set_in(&file, "mail", &Display::default()), Ok(true));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("[mail]"));
        assert!(set_in(&file, "kitchen", &mail).is_err(), "an unknown view is refused");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Each field as an agent writes it, read back as it wrote it; a wrong
    /// domain, field or yes-or-no refused with nothing written.
    #[test]
    fn every_field_is_set_and_read_as_text() {
        let dir = scratch("fields");
        let file = dir.join("view-display.toml");
        for (field, value) in [("states", "todo,doing"), ("areas", "work,admin"), ("hours", "yes"), ("categories", "home,none"), ("project", "garden"), ("sources_off", "a/b,c/d"), ("own", "me"), ("sort", "created"), ("reverse", "yes")] {
            assert_eq!(set_field_in(&file, "tasks", field, value), Ok(true), "{field}");
            assert_eq!(field_text(&of(&file, "tasks"), field), value, "{field}");
        }
        // « Date passée » is the tasks' and the day's page's, which keeps nothing else (TODO 15ed).
        for view in ["tasks", "day"] {
            assert_eq!(set_field_in(&file, view, "passed", "Only"), Ok(true), "{view}");
            assert_eq!(field_text(&of(&file, view), "passed"), "only", "{view}");
            assert!(set_field_in(&file, view, "passed", "late").is_err(), "{view}");
            assert_eq!(set_field_in(&file, view, "passed", ""), Ok(true), "{view}: back to the usual");
        }
        assert!(set_field_in(&file, "day", "sort", "due").is_err() && set_field_in(&file, "mail", "passed", "only").is_err());
        // Columns are the supplies' inventory's alone (review 34 R34-10): refused for tasks.
        assert!(set_field_in(&file, "tasks", "columns", "name").is_err());
        assert_eq!(set_field_in(&file, "tasks", "areas", "leisure, work"), Ok(true));
        assert_eq!(of(&file, "tasks").areas, Some(vec!["work".to_string(), "leisure".to_string()]), "in the domains' order");
        // Review 24 R24-11: « Ménage » is a domain an agent may set, in the head's order.
        assert_eq!(set_field_in(&file, "tasks", "areas", "leisure, household"), Ok(true));
        assert_eq!(of(&file, "tasks").areas, Some(vec!["household".to_string(), "leisure".to_string()]));
        assert_eq!(set_field_in(&file, "tasks", "areas", "all"), Ok(true));
        assert_eq!(of(&file, "tasks").areas, None);
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(set_field_in(&file, "tasks", "areas", "garden").is_err());
        assert!(set_field_in(&file, "tasks", "colour", "red").is_err());
        assert!(set_field_in(&file, "tasks", "reverse", "maybe").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written on a refusal");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The Agenda's own words (review-1 A4): its states and orders set and read
    /// back; a state or an order it does not know refused with nothing written;
    /// empty, back to the usual; another view's states take any word.
    #[test]
    fn the_agenda_s_words_are_its_own() {
        let dir = scratch("agenda-words");
        let file = dir.join("view-display.toml");
        assert_eq!(set_field_in(&file, "agenda", "states", "confirmed, cancelled"), Ok(true));
        assert_eq!(field_text(&of(&file, "agenda"), "states"), "confirmed,cancelled");
        assert_eq!(set_field_in(&file, "agenda", "sort", "category"), Ok(true));
        assert_eq!(set_field_in(&file, "agenda", "categories", "Santé,none"), Ok(true), "categories are the person's own words");
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(set_field_in(&file, "agenda", "states", "todo").is_err_and(|e| e.contains("confirmed")));
        assert!(set_field_in(&file, "agenda", "states", "confirmed,done").is_err());
        assert!(set_field_in(&file, "agenda", "sort", "due").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written on a refusal");
        assert_eq!(set_field_in(&file, "agenda", "states", ""), Ok(true));
        assert_eq!(of(&file, "agenda").states, None, "empty: the usual states");
        assert_eq!(set_field_in(&file, "agenda", "sort", ""), Ok(true));
        assert_eq!(set_field_in(&file, "tasks", "states", "todo"), Ok(true), "another view keeps its own words");
        // Review-3 A8: the Agenda's words in any case, "canceled" too, kept as the Agenda reads them.
        assert_eq!(set_field_in(&file, "agenda", "states", "Confirmed, CANCELED"), Ok(true));
        assert_eq!(field_text(&of(&file, "agenda"), "states"), "confirmed,cancelled");
        assert_eq!(set_field_in(&file, "agenda", "sort", " Category "), Ok(true));
        assert_eq!(of(&file, "agenda").sort, "category");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The tab « Routines » (chores-routines R5): its states in its own words,
    /// anything else refused with nothing written (its domains and categories
    /// are the tasks' view's).
    #[test]
    fn the_routines_keep_their_states_alone() {
        let dir = scratch("routines-words");
        let file = dir.join("view-display.toml");
        assert_eq!(set_field_in(&file, "routines", "states", "Today, stopped"), Ok(true));
        assert_eq!(field_text(&of(&file, "routines"), "states"), "today,stopped");
        let before = std::fs::read_to_string(&file).unwrap();
        assert!(set_field_in(&file, "routines", "states", "todo").is_err_and(|e| e.contains("resting")));
        assert!(set_field_in(&file, "routines", "areas", "work").is_err_and(|e| e.contains("tasks")));
        assert!(set_field_in(&file, "routines", "categories", "Linge").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written on a refusal");
        assert_eq!(set_field_in(&file, "routines", "states", ""), Ok(true));
        assert_eq!(of(&file, "routines").states, None, "empty: the usual two");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Kept choices never depend on the hour: the file holds no time.
    #[test]
    fn a_display_holds_no_time_and_never_expires() {
        let text = toml::to_string(&BTreeMap::from([("mail".to_string(), Display { areas: Some(vec!["work".into()]), ..Display::default() })])).unwrap();
        assert!(!text.contains("until") && !text.contains("expires"), "{text}");
    }

    /// The inventory's columns (side cards, step 10): kept per device in their order, read
    /// back as written, emptied back to the usual; a file of an older device, without them,
    /// reads as the usual columns.
    #[test]
    fn the_inventory_s_columns_are_kept_in_their_order() {
        let dir = scratch("columns");
        let file = dir.join("view-display.toml");
        assert!(of(&file, "supplies").columns.is_empty(), "the usual columns");
        assert_eq!(set_field_in(&file, "supplies", "columns", "name, counted, ean, fields.colour"), Ok(true));
        assert_eq!(of(&file, "supplies").columns, ["name", "counted", "ean", "fields.colour"]);
        assert!(std::fs::read_to_string(&file).unwrap().contains("columns"));
        assert_eq!(set_field_in(&file, "supplies", "columns", ""), Ok(true));
        assert!(of(&file, "supplies").columns.is_empty());
        // Review 34 R34-10: a word that is no column, or columns on another view, refused, nothing written.
        let before = std::fs::read_to_string(&file).ok();
        assert!(set_field_in(&file, "supplies", "columns", "name, colour").unwrap_err().contains("“colour” is no column"));
        assert!(set_field_in(&file, "supplies", "columns", "fields.").is_err());
        assert!(set_field_in(&file, "projects", "columns", "name").unwrap_err().contains("shows no columns"));
        assert_eq!(std::fs::read_to_string(&file).ok(), before, "nothing written");
        std::fs::write(&file, "[supplies]\ncategories = [\"Post\"]\n").unwrap();
        assert_eq!(of(&file, "supplies").categories, ["Post"], "an older file reads");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Columns chosen before the domain, the lot number and the expiry came are shown with them
    /// once; taken off since, they stay off; another view's change leaves that choice as it is.
    #[test]
    fn columns_chosen_before_get_the_new_ones_once() {
        let dir = scratch("new-columns");
        let file = dir.join("view-display.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "[supplies]\ncolumns = [\"counted\", \"batch\", \"fields.colour\"]\n").unwrap();
        assert_eq!(set_field_in(&file, "tasks", "sort", "created"), Ok(true));
        assert_eq!(of(&file, "supplies").columns, ["counted", "batch", "fields.colour", "area", "expiry", "opened", "keeps_months", "limit"]);
        // Those chosen when the lot's columns were the newest get the later ones alone.
        std::fs::write(&file, "[supplies]\ncolumns = [\"counted\", \"batch\"]\ncolumns_known = 1\n").unwrap();
        assert_eq!(of(&file, "supplies").columns, ["counted", "batch", "opened", "keeps_months", "limit"]);
        // As the window gives a choice, which says nothing of what it knew.
        assert_eq!(set_in(&file, "supplies", &Display { columns: vec!["counted".into(), "batch".into()], ..Display::default() }), Ok(true));
        assert_eq!(of(&file, "supplies").columns, ["counted", "batch"]);
        assert_eq!(set_field_in(&file, "supplies", "sort", "name"), Ok(true));
        assert_eq!(of(&file, "supplies").columns, ["counted", "batch"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every field of a supply's card is a column of the inventory, and its lot's.
    #[test]
    fn every_field_of_a_supply_is_a_column() {
        for spot in crate::sheets::sheet("supply").unwrap().spots {
            // Its first count is « Compté », and its own fields are `fields.<id>`.
            assert!(matches!(spot.field, "stock" | "fields") || SUPPLY_COLUMNS.contains(&spot.field), "{}", spot.field);
        }
    }
}
