// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Chercher un lieu » in the window (places design §4, PlaceSearchDialog.qml):
//! two fields, « Quoi » and « Où » (filled with the town of the person's
//! first place, never its street), sent once on a press to the map's search
//! service with `layer=poi` (`sioul_sync::hours::find_places`); each answer
//! with its address, what is true now (« Ouvert jusqu'à 19:30 »), and
//! « Déjà dans vos contacts » for a place a card holds; a pick makes the
//! place's card (`hourslookup::place_card`) in the book new contacts go
//! into, said with Undo, or gives the card there already. Every part runs
//! on a thread of its own (the person's places, the config, the network,
//! the card's write) and answers in `place_search_said`: never I/O on the
//! window's thread. In the demo, the examples answer and nothing is asked.

use crate::backend::{QtThread, Shared, load_config, offline, say, tr};
use crate::pim;
use cxx_qt_lib::QString;
use serde::{Deserialize, Serialize};
use sioul_core::contacts::{self, Contact};
use sioul_core::hourslookup::{self, PlaceFound, PlaceSearch};
use sioul_core::opening;
use sioul_core::vdir;
use std::sync::Arc;

/// What the window is told, in one signal: `kind` "begin", "found" or "made".
fn tell_window(qt: &QtThread, said: serde_json::Value) {
    let _ = qt.queue(move |mut sioul| sioul.as_mut().place_search_said(QString::from(&said.to_string())));
}

/// Why the map's search service is not asked now: "off", "waiting", or "".
fn map_stopped() -> &'static str {
    match sioul_sync::geocode::stopped_now() {
        Some(sioul_sync::SyncError::Said(sioul_sync::geocode::SAID_OFF, _)) => "off",
        Some(_) => "waiting",
        None => "",
    }
}

/// The town of the person's first place (« Vos coordonnées »), never its street.
fn home_town() -> String {
    sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()).me.places_in_order().first().map(|p| p.city.trim().to_string()).unwrap_or_default()
}

/// The dialog opened: {kind: "begin", where (the home's town), map ("off",
/// "waiting", ""), map_name, offline}, read on a thread.
pub(crate) fn begin(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("places", move || {
        let map_name = sioul_core::mapsearch::service(&load_config().map);
        let map_name = match map_name {
            sioul_core::mapsearch::Service::At(address) if address != sioul_core::mapsearch::DEFAULT => {
                let host = address.strip_prefix("https://").unwrap_or(&address).split(['/', '?', '#']).next().unwrap_or("").to_string();
                say("hours-source-name-map-at", &[("host", host)])
            }
            _ => tr().text("hours-source-name-map", None),
        };
        tell_window(&qt, serde_json::json!({ "kind": "begin", "where": home_town(), "map": map_stopped(), "map_name": map_name, "offline": offline() }));
    });
}

/// A press of « Chercher »: what the person sees in the two fields, and the
/// press's number, which its answer carries back.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Press {
    what: String,
    r#where: String,
    press: u64,
}

/// One place as the window shows it: the place found, its hours in words,
/// what is true now, the card holding it named.
#[derive(Serialize)]
pub(crate) struct PlaceView {
    #[serde(flatten)]
    pub place: PlaceFound,
    /// « Ouvert jusqu'à 19:30 », « Fermé : ouvre demain à 7:00 »; "" without hours.
    pub now: String,
    /// Its hours in words, one line per run of days.
    pub lines: Vec<String>,
    /// The name of the card already holding it ("" none).
    pub known_name: String,
    /// That card's key, which opens it ("" none).
    pub known_key: String,
}

/// The places found, each with what the window says of it.
pub(crate) fn views(found: Vec<PlaceFound>, contacts: &[Contact], holidays: &std::collections::BTreeSet<jiff::civil::Date>, now: &jiff::Zoned) -> Vec<PlaceView> {
    found
        .into_iter()
        .map(|place| {
            let opening::Parsed { windows, closed, .. } = opening::parse(&place.found.hours);
            let followed = opening::Followed { windows: windows.clone(), holidays_off: !place.found.holidays_open, closed, whose: opening::Whose::Usual };
            let known = contacts.iter().find(|c| !place.known.is_empty() && c.uid == place.known);
            let (known_name, known_key) = known.map(|c| (c.name.clone(), c.key.clone())).unwrap_or_default();
            PlaceView { now: opening::now_line(&followed, holidays, now, None, tr()), lines: opening::day_lines(&windows, tr()), known_name, known_key, place }
        })
        .collect()
}

/// Searches for places on the person's press: the two fields alone, once,
/// on a thread; the answer {kind: "found", press, found: [PlaceView], failed:
/// \[sentence\], offline}. The cards already holding a place are named among
/// the loaded ones (read before the thread starts, nothing read here).
pub(crate) fn search(qt: &QtThread, shared: &Arc<Shared>, typed: &str) {
    let press: Press = serde_json::from_str(typed).unwrap_or_default();
    let number = press.press;
    let asked = PlaceSearch { what: press.what, r#where: press.r#where };
    let contacts = crate::work::loaded(shared).contacts.clone();
    let qt = qt.clone();
    crate::spawn_named("places", move || {
        let language = tr().text("qt-locale", None).replace('_', "-");
        let mut failed = Vec::new();
        let found = if asked.query().is_none() {
            Vec::new()
        } else if offline() {
            // The demo's examples, read as a real answer is.
            hourslookup::places_answer(include_str!("../../sioul-core/tests/fixtures/hours-nominatim.json"), &contacts).unwrap_or_default()
        } else {
            match sioul_sync::hours::find_places(&asked, &language, &contacts) {
                Ok(found) => found,
                Err(sioul_sync::SyncError::Said(id, detail)) => {
                    failed.push(sioul_sync::SyncError::Said(id, detail).sentence(tr(), "OpenStreetMap"));
                    Vec::new()
                }
                Err(e) => {
                    failed.push(say("hours-lookup-failed", &[("source", "OpenStreetMap".to_string()), ("error", e.sentence(tr(), "OpenStreetMap"))]));
                    Vec::new()
                }
            }
        };
        let now = sioul_core::zone::now();
        let holidays = holidays_around(&now);
        tell_window(&qt, serde_json::json!({ "kind": "found", "press": number, "found": views(found, &contacts, &holidays, &now), "failed": failed, "offline": offline() }));
    });
}

/// The public holidays around now, as a card's hours read them.
fn holidays_around(now: &jiff::Zoned) -> std::collections::BTreeSet<jiff::civil::Date> {
    let from = now.date().yesterday().unwrap_or(now.date());
    let until = now.date().checked_add(jiff::Span::new().days(20)).unwrap_or(now.date());
    opening::public_holidays(&load_config(), now.time_zone(), from, until)
}

/// What a pick gives the place's field: the card's pointer (its only
/// address) and its words (« name, address »).
fn chosen(uid: &str, key: &str, found: &hourslookup::Found) -> serde_json::Value {
    serde_json::json!({ "place": { "contact": sioul_core::links::contact_uri(uid), "address": "" }, "words": hourslookup::place_words(found), "uid": uid, "key": key, "name": found.name })
}

/// The card a place picked makes, in `book` ("account/id"), on `today`:
/// written, or the card already holding it (`known`, still there) given
/// back. Returns the card's UID, its path when it was written now, and the
/// place read again. No window needed: the tests run it.
pub(crate) fn card_made(given: &str, contacts: &[Contact], book: Option<&vdir::Collection>, today: jiff::civil::Date) -> Result<(String, Option<std::path::PathBuf>, PlaceFound), String> {
    let value: serde_json::Value = serde_json::from_str(given).map_err(|e| e.to_string())?;
    let place = hourslookup::place_given(&value)?;
    if !place.known.is_empty() && contacts.iter().any(|c| c.uid == place.known) {
        return Ok((place.known.clone(), None, place));
    }
    let book = book.ok_or_else(|| tr().text("dav-no-book", None))?;
    let uid = vdir::new_name();
    let path = book.dir.join(format!("{uid}.vcf"));
    vdir::write_item(&path, &hourslookup::place_card(&place, &uid, today))?;
    Ok((uid, Some(path), place))
}

/// A place picked (`given`, one of the answer's places, as JSON): its card
/// made on a thread in the book new contacts go into, said with Undo (the
/// card taken out again while it is as made), or the card there already;
/// the answer {kind: "made", press, place, words, uid, name} or {kind:
/// "made", press, error}.
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, given: &str, press: u64) {
    let given = given.to_string();
    let contacts = crate::work::loaded(shared).contacts.clone();
    let qt = qt.clone();
    let shared = Arc::clone(shared);
    crate::spawn_named("places", move || {
        let place = pim::new_contact_book(&shared);
        let book = contacts::writable_books().into_iter().find(|b| format!("{}/{}", b.account, b.id) == place);
        match card_made(&given, &contacts, book.as_ref(), sioul_core::zone::now().date()) {
            Ok((uid, path, found)) => {
                if let Some(path) = path.clone() {
                    if let Some(account) = pim::account_of(&path) {
                        pim::nudge(&shared, &account);
                    }
                    if let Ok(mut cache) = shared.loaded.lock() {
                        *cache = None;
                    }
                    pim::show_pim(&qt, &shared);
                    let written = crate::files::read_to_string(&path).unwrap_or_default();
                    crate::mail::offer_back(&qt, &shared, say("place-search-made", &[("name", found.found.name.clone())]), move |qt, shared| {
                        if crate::files::read_to_string(&path).ok().as_deref() != Some(written.as_str()) {
                            return tr().text("undo-too-late", None);
                        }
                        match vdir::remove_item(&path) {
                            Ok(()) => {
                                if let Ok(mut cache) = shared.loaded.lock() {
                                    *cache = None;
                                }
                                pim::show_pim(qt, shared);
                                tr().text("undo-done", None)
                            }
                            Err(e) => e,
                        }
                    });
                }
                let key = path.as_ref().map(|p| p.display().to_string()).or_else(|| contacts.iter().find(|c| c.uid == uid).map(|c| c.key.clone())).unwrap_or_default();
                let mut said = chosen(&uid, &key, &found.found);
                said["kind"] = "made".into();
                said["press"] = press.into();
                tell_window(&qt, said);
            }
            Err(e) => tell_window(&qt, serde_json::json!({ "kind": "made", "press": press, "error": e })),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places §4, §10 row 4: a pick makes the place's card in the book given,
    /// once; a place a card holds gives that card back and writes nothing; a
    /// place with no name is refused; no book, nothing written.
    #[test]
    fn a_place_picked_makes_its_card_once() {
        sioul_core::config::stand_ins_only();
        let book = vdir::create(vdir::Kind::Contacts, vdir::LOCAL, "places book", None, &[]).unwrap();
        let today = jiff::civil::date(2026, 12, 23);
        let given = r#"{"name":"Zz Boulangerie","address":"3 Rue Haute\n99999 Exempleville","hours":"Tu-Sa 07:00-19:30","reference":"W125551910","lat":45.1,"lon":4.2,"known":""}"#;
        let (uid, path, place) = card_made(given, &[], Some(&book), today).unwrap();
        let path = path.expect("written");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("UID:{uid}")) && text.contains("GEO:") && text.contains("W125551910"), "{text}");
        assert_eq!(hourslookup::place_words(&place.found), "Zz Boulangerie, 3 Rue Haute, 99999 Exempleville");
        let said = chosen(&uid, &path.display().to_string(), &place.found);
        assert_eq!(said["place"]["contact"].as_str(), Some(sioul_core::links::contact_uri(&uid).as_str()));
        // Known already: that card, nothing written.
        let known = Contact { uid: uid.clone(), name: "Zz Boulangerie".into(), ..Contact::default() };
        let again = format!(r#"{{"name":"Zz Boulangerie","known":"{uid}"}}"#);
        let (same, written, _) = card_made(&again, &[known], Some(&book), today).unwrap();
        assert_eq!((same.as_str(), written), (uid.as_str(), None));
        assert!(card_made(r#"{"name":"  "}"#, &[], Some(&book), today).is_err());
        assert!(card_made(r#"{"name":"Zz Elsewhere"}"#, &[], None, today).is_err(), "no book");
        assert_eq!(std::fs::read_dir(&book.dir).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "vcf")).count(), 1, "one card");
        let _ = std::fs::remove_dir_all(&book.dir);
    }

    /// What the window shows of a place: what is true now and its lines, and
    /// the card already holding it named.
    #[test]
    fn a_place_found_says_what_is_true_now_and_its_card() {
        let mut found = hourslookup::places_answer(r#"[{"osm_type":"node","osm_id":"42","name":"Fournil","extratags":{"opening_hours":"Mo-Su 00:00-24:00"}}]"#, &[]).unwrap();
        found[0].known = "c-fournil".into();
        let card = Contact { uid: "c-fournil".into(), name: "Fournil du Port".into(), ..Contact::default() };
        let now = jiff::civil::date(2026, 12, 23).at(10, 0, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        let views = views(found, &[card], &Default::default(), &now);
        assert_eq!(views[0].known_name, "Fournil du Port");
        assert!(!views[0].now.is_empty() && !views[0].lines.is_empty(), "{:?} {:?}", views[0].now, views[0].lines);
    }
}
