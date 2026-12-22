// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Search tab of the Tasks and the Agenda views (8 November 2026): the
//! window's query given to the core's one engine (`sioul_core::thingsearch`)
//! over everything read (`work::loaded`), whatever the hour: a full list is a
//! tool. A range of days reads the calendars' occurrences in it, for the
//! repeating events.
//!
//! The page's agenda filter holds there as in its other full views (20
//! November 2026): Tasks ▸ Search leaves out the lists its List, Board and
//! Gantt leave out (`FilterNow::hidden_by_hand`), Agenda ▸ Search the
//! calendars its Day, Week and Month leave out (`hidden_in_agenda_full`),
//! a set chosen by its button included. What they hold and the search would
//! have found is counted (`left_out`), and "Show them all" asks once more
//! with `every_agenda`, for that search alone.

use crate::backend::{Shared, load_config, tr};
use serde::{Deserialize, Serialize};
use sioul_core::thingsearch::{self, EventFilter, Found, Query, Which};

/// What the tab shows: the choices of its filters, and what was found.
#[derive(Serialize)]
struct Shown {
    projects: Vec<Choice>,
    kinds: Vec<Choice>,
    categories: Vec<String>,
    /// Where a batch can move things: the lists and calendars you may write.
    lists: Vec<Place>,
    found: Vec<Found>,
    /// What the agendas left out hold that the search would have found.
    left_out: usize,
    /// The page's agenda filter as its full views show it: the Agenda shows
    /// it while its Search tab is open, whatever tab it read its days for.
    agendas: crate::agenda::FilterShown,
}

/// What a test asks besides the core's query (`search`).
#[cfg(test)]
#[derive(Default, Deserialize)]
#[serde(default)]
struct Asked {
    /// Every agenda, whatever the filter: "Show them all", for this search.
    every_agenda: bool,
}

#[derive(Serialize)]
struct Place {
    /// "account/id".
    id: String,
    label: String,
    tasks: bool,
    events: bool,
    /// Where it is kept: this device only, or a server (its icon, PlaceMark.qml).
    kept: sioul_core::vdir::Kept,
}

#[derive(Serialize)]
struct Choice {
    id: String,
    label: String,
    /// A project open or waiting (`Project::is_current`): one the batch bar may put things in;
    /// the search's filter offers every project, closed and archived ones too. Always for a kind.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stale: bool,
}

/// The things `query` (JSON, `thingsearch::Query`) asks, with the filters' choices, as JSON:
/// the engine under « Liste » asked whole, for the tests (the window's Search tabs are gone,
/// and with them its synchronous call on the window's thread: review-1 A6).
#[cfg(test)]
pub(crate) fn search(shared: &Shared, query: &str) -> String {
    let asked: Asked = serde_json::from_str(query).unwrap_or_default();
    let query: Query = serde_json::from_str(query).unwrap_or_default();
    crate::backend::json(&searched(shared, query, asked.every_agenda, |_| true))
}

/// What the Agenda's « Liste » asks besides its kept display: its words, the
/// rarer criteria of « Plus de critères… » (days, guests), and "Show them all".
#[derive(Default, Deserialize)]
#[serde(default)]
struct ListAsked {
    words: String,
    from: String,
    to: String,
    guests: Option<bool>,
    every_agenda: bool,
}

/// The Agenda's « Liste » (22 December 2026), asked off the window's thread
/// (`ask("agenda-list")`): its events found by the words and criteria asked,
/// narrowed by the view's one state (`viewdisplays`, view "agenda":
/// `EventFilter`), ordered by date ("", or reversed) or by category
/// ("category": the first one, none last, then by date). With the
/// answer, the display it was made with, and the kept categories no event
/// holds any more (`gone`): the window clears them.
pub(crate) fn agenda_list(shared: &Shared, asked: &str) -> String {
    let asked: ListAsked = serde_json::from_str(asked).unwrap_or_default();
    let display = crate::viewdisplays::now(shared, VIEW);
    let filter = EventFilter::of(&display);
    let query = Query { words: asked.words, which: Which::Events, from: asked.from, to: asked.to, guests: asked.guests, status: filter.list_states(), ..Query::default() };
    let areas: std::collections::BTreeMap<String, sioul_core::areas::Area> = sioul_core::agendas::all(&load_config()).into_iter().map(|a| (a.id, a.area)).collect();
    let area_of = |key: &str| areas.get(&sioul_core::timeline::collection_of(key)).copied().unwrap_or_default();
    let mut shown = searched(shared, query, asked.every_agenda, |found: &Found| {
        // The states went into the query (the usual two until ticked): the rest of the state here.
        let rest = EventFilter { states: None, ..filter.clone() };
        let status = sioul_core::thingsearch::EventStatus::parse(&found.status).unwrap_or(sioul_core::thingsearch::EventStatus::Confirmed);
        rest.keeps(status, area_of(&found.key), &found.categories, &found.project_ids)
    });
    if display.sort == "category" {
        // « Par catégorie »: by the first category, what has none last, each part by date.
        shown.found.sort_by_key(|f| f.categories.first().map_or((true, String::new()), |c| (false, sioul_core::text::fold(c).into_iter().collect::<String>())));
    } else if display.reverse {
        reverse_within(&mut shown.found);
    }
    let gone = filter.categories_gone(&shown.categories);
    let mut value = serde_json::to_value(&shown).unwrap_or_default();
    value["display"] = serde_json::to_value(&display).unwrap_or_default();
    value["gone"] = serde_json::json!(gone);
    value.to_string()
}

/// The view whose display the Agenda's full views share.
pub(crate) const VIEW: &str = "agenda";

/// « Par date » reversed: each part (what comes, the past, what has no date) in the other order, the parts kept in theirs.
fn reverse_within(found: &mut [Found]) {
    let mut start = 0;
    while start < found.len() {
        let when = found[start].when;
        let end = found[start..].iter().position(|f| f.when != when).map_or(found.len(), |n| start + n);
        found[start..end].reverse();
        start = end;
    }
}

/// The search made, what `keeps` refuses left out of what is found (never counted as left out).
fn searched(shared: &Shared, mut query: Query, every_agenda: bool, keeps: impl Fn(&Found) -> bool) -> Shown {
    // The page's filter, never one the window would send.
    let filter = crate::agenda::filter_now();
    let tasks = query.which == Which::Tasks;
    let with_tasks = query.which != Which::Events;
    query.agendas_off = if every_agenda { Default::default() } else { filter.hidden_in_agenda_full() };
    let loaded = crate::work::loaded(shared);
    let config = load_config();
    let own = crate::mail::own_addresses(&config);
    let zone = sioul_core::zone::current();
    let today = sioul_core::zone::now().date();
    let occurrences = query.range(&zone).filter(|_| loaded.events.iter().any(|e| e.recurring)).map(|(from, to)| {
        // An open end reads a year past what is asked, at most: a repeating event placed by its first time there.
        let from = if from == i64::MIN { to.saturating_sub(366 * 86_400) } else { from };
        let to = if to == i64::MAX { from.saturating_add(366 * 86_400) } else { to };
        sioul_core::agenda::occurrences(from, to)
    });
    let cx = thingsearch::Context { own: &own, projects: &loaded.projects, zone: &zone, today, tr: tr() };
    let mut searched = thingsearch::search(&loaded.tasks, &loaded.events, occurrences.as_deref(), &query, &cx);
    searched.found.retain(|f| keeps(f));
    let mut categories = if with_tasks { crate::work::categories_of(&loaded.tasks) } else { Vec::new() };
    for category in loaded.events.iter().flat_map(|e| e.categories.iter()) {
        if !categories.iter().any(|c| c.to_lowercase() == category.to_lowercase()) {
            categories.push(category.clone());
        }
    }
    Shown {
        projects: loaded.projects.iter().map(|p| Choice { id: p.id.clone(), label: p.title.clone(), stale: !p.is_current() }).collect(),
        kinds: config.task_kinds(tr()).into_iter().map(|(id, label)| Choice { id, label, stale: false }).collect(),
        categories,
        lists: places(&config),
        found: searched.found,
        left_out: searched.left_out,
        agendas: filter.shown_as(tasks, true),
    }
}

/// The lists and calendars you may write, each once, with what it keeps.
fn places(config: &sioul_core::config::Config) -> Vec<Place> {
    use sioul_core::vdir::{Kind, collections};
    let mut out: Vec<Place> = Vec::new();
    // Never a calendar of busy blocks Sioul keeps for your availability.
    let mirrors = sioul_core::availability::mirror_places();
    for c in sioul_core::tasks::lists().into_iter().chain(collections(Kind::Calendars)).filter(|c| !c.read_only && !mirrors.iter().any(|(a, id)| *a == c.account && *id == c.id)) {
        let id = format!("{}/{}", c.account, c.id);
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        let (tasks, events) = (c.holds("VTODO"), c.holds("VEVENT"));
        if tasks || events {
            out.push(Place { id, label: c.label(config, tr()), kept: c.kept(config, tr()), tasks, events });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::vdir::{self, Kind};

    /// Each page's search leaves out what the agenda filter leaves out of its
    /// full views, counts it, and finds it again with `every_agenda`: Tasks a
    /// task by its list, the Agenda an event by its calendar. The answer
    /// carries the filter as those views show it.
    #[test]
    fn the_search_follows_the_page_s_agenda_filter() {
        let _view = crate::agenda::tests::view_held();
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Search's list", None, &["VTODO"]).unwrap();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Search's calendar", None, &["VEVENT"]).unwrap();
        std::fs::write(list.dir.join("search-filter-task.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:search-filter-task\r\nDTSTAMP:20261120T100000Z\r\nSUMMARY:Quillwort form\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        std::fs::write(calendar.dir.join("search-filter-event.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:search-filter-event\r\nDTSTAMP:20261120T100000Z\r\nDTSTART:20261201T090000Z\r\nDTEND:20261201T100000Z\r\nSUMMARY:Quillwort meeting\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = Shared::default();
        let answer = |query: &str| -> serde_json::Value { serde_json::from_str(&search(&shared, query)).unwrap() };
        let ask = |query: &str| {
            let shown = answer(query);
            let found: Vec<String> = shown["found"].as_array().unwrap().iter().map(|f| f["uid"].as_str().unwrap_or_default().to_string()).collect();
            (found, shown["left_out"].as_u64().unwrap())
        };
        let one = |uid: &str| vec![uid.to_string()];
        assert_eq!(ask(r#"{"which":"tasks","words":"quillwort"}"#), (one("search-filter-task"), 0), "every list shown: a task alone in Tasks");
        assert_eq!(ask(r#"{"which":"events","words":"quillwort"}"#), (one("search-filter-event"), 0), "an event alone in the Agenda");
        let place = sioul_core::agendas::place;
        assert_eq!(crate::agenda::turn_by_hand(&[place(&list), place(&calendar)], false), "");
        assert_eq!(ask(r#"{"which":"tasks","words":"quillwort"}"#), (Vec::new(), 1), "its list left out: counted, not listed");
        assert_eq!(ask(r#"{"which":"events","words":"quillwort"}"#), (Vec::new(), 1), "its calendar left out: counted, not listed");
        assert_eq!(ask(r#"{"which":"tasks","words":"quillwort","every_agenda":true}"#), (one("search-filter-task"), 0), "Show them all, for this search");
        assert_eq!(ask(r#"{"which":"events","words":"quillwort","every_agenda":true}"#), (one("search-filter-event"), 0));
        let off = |which: &str, id: &str| answer(&format!(r#"{{"which":"{which}"}}"#))["agendas"]["groups"].as_array().unwrap().iter().flat_map(|g| g["agendas"].as_array().unwrap().clone()).any(|a| a["id"] == id && a["on"] == false);
        assert!(off("tasks", &place(&list)) && off("events", &place(&calendar)), "the filter as the full views show it");
        assert_eq!(crate::agenda::as_the_hours_say(), "");
        for c in [list, calendar] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// The Agenda's « Liste » (22 December 2026): the view's one state narrows
    /// what it finds (the cancelled left out as usual, a category ticked, a state
    /// ticked), its words and days as asked; « Par date » reversed turns each
    /// part round; a kept category no event holds is said gone; the display it
    /// was made with comes back with the answer.
    #[test]
    fn the_agenda_s_list_follows_the_view_s_one_state() {
        let _view = crate::agenda::tests::view_held();
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Agenda list", None, &["VEVENT"]).unwrap();
        let event = |uid: &str, start: &str, more: &str| {
            std::fs::write(calendar.dir.join(format!("{uid}.ics")), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T100000Z\r\nDTSTART:{start}\r\nDTEND:{start}\r\nSUMMARY:Bryony {uid}\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
        };
        event("list-choir", "20991201T090000Z", "CATEGORIES:Musique\r\n");
        event("list-concert", "20991215T090000Z", "CATEGORIES:Musique\r\nSTATUS:TENTATIVE\r\n");
        event("list-dentist", "20991202T090000Z", "");
        event("list-off", "20991203T090000Z", "STATUS:CANCELLED\r\n");
        let shared = Shared::default();
        let found = |shared: &Shared, asked: &str| -> (Vec<String>, serde_json::Value) {
            let answer: serde_json::Value = serde_json::from_str(&agenda_list(shared, asked)).unwrap();
            (answer["found"].as_array().unwrap().iter().map(|f| f["uid"].as_str().unwrap_or_default().to_string()).collect(), answer)
        };
        let uids = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let (all, answer) = found(&shared, r#"{"words":"bryony"}"#);
        assert_eq!(all, uids(&["list-choir", "list-dentist", "list-concert"]), "the cancelled left out as usual, soonest first");
        assert!(answer["categories"].as_array().unwrap().iter().any(|c| c == "Musique"), "the events' categories offered");
        assert!(answer["display"].is_object() && answer["gone"].as_array().unwrap().is_empty());
        crate::viewdisplays::hold_for_tests(&shared, VIEW, sioul_core::viewdisplay::Display { categories: vec!["musique".into()], ..Default::default() });
        assert_eq!(found(&shared, r#"{"words":"bryony"}"#).0, uids(&["list-choir", "list-concert"]), "a category ticked, case aside");
        crate::viewdisplays::hold_for_tests(&shared, VIEW, sioul_core::viewdisplay::Display { categories: vec!["none".into()], states: Some(vec!["cancelled".into(), "confirmed".into()]), ..Default::default() });
        assert_eq!(found(&shared, r#"{"words":"bryony"}"#).0, uids(&["list-dentist", "list-off"]), "« Sans catégorie », the cancelled ticked");
        crate::viewdisplays::hold_for_tests(&shared, VIEW, sioul_core::viewdisplay::Display { reverse: true, ..Default::default() });
        assert_eq!(found(&shared, r#"{"words":"bryony"}"#).0, uids(&["list-concert", "list-dentist", "list-choir"]), "« Par date » reversed");
        assert_eq!(found(&shared, r#"{"words":"bryony","from":"2099-12-10","to":"2099-12-31"}"#).0, uids(&["list-concert"]), "between two days");
        crate::viewdisplays::hold_for_tests(&shared, VIEW, sioul_core::viewdisplay::Display { sort: "category".into(), ..Default::default() });
        assert_eq!(found(&shared, r#"{"words":"bryony"}"#).0, uids(&["list-choir", "list-concert", "list-dentist"]), "« Par catégorie »: none last, each by date");
        crate::viewdisplays::hold_for_tests(&shared, VIEW, sioul_core::viewdisplay::Display { categories: vec!["Chorale".into()], ..Default::default() });
        let (none, answer) = found(&shared, r#"{"words":"bryony"}"#);
        assert!(none.is_empty());
        assert_eq!(answer["gone"], serde_json::json!(["Chorale"]), "a kept category nobody holds: said gone, for the window to clear");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }
}
