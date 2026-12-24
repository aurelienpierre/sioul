// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An office's opening hours looked up, because the person pressed "Look
//! up" on its card (`sioul_core::hourslookup`, which builds the questions
//! and reads the answers): one request to each source per press, never by
//! batch or by timer, over https only, with the user agent that names Sioul
//! (`suggest::AGENT`). The map's search service (OpenStreetMap's Nominatim
//! by default, `map.search`) takes its turn with the contacts' map
//! (`geocode`): at most one question a second across the whole program, as
//! its usage policy asks; set to None, or after its refusal today, it is
//! not asked.

use crate::SyncError;
use sioul_core::hourslookup::{self, Asked, Found};
use sioul_core::publicservices::{self, Book, Question};
use std::path::Path;

/// The administration's directory's offices for `asked`; none asked when
/// the name has no word of its own (`Asked::directory_query`).
pub fn directory(asked: &Asked) -> Result<Vec<Found>, SyncError> {
    directory_at(hourslookup::DIRECTORY_ENDPOINT, asked)
}

/// The map's places for `asked`, in `language` ("fr"), its turn waited for:
/// at the map's search service's address (`geocode::search_address`),
/// nothing asked when it is set to None or refused today.
pub fn map(asked: &Asked, language: &str) -> Result<Vec<Found>, SyncError> {
    let endpoint = crate::geocode::search_address()?;
    crate::geocode::wait_turn();
    map_at(&endpoint, asked, language, &sioul_core::config::state_dir())
}

/// The map's places for `asked` at an agent's request (MCP `look_up_hours`
/// with `map`; review 21, R21-9): the same turn as every question to the
/// map, answered from the day's kept answers when asked already today, and
/// counted against the agents' ceiling (`AGENTS_A_DAY`) otherwise.
pub fn map_for_agent(asked: &Asked, language: &str) -> Result<Vec<Found>, SyncError> {
    let state = sioul_core::config::state_dir();
    let today = sioul_core::zone::now().date();
    let key = PlacesKept::key(&asked.map_query(), language);
    if let Some(text) = PlacesKept::answer(&state, today, &key) {
        return hourslookup::map_answer(&text).map_err(SyncError::Server);
    }
    let endpoint = crate::geocode::search_address()?;
    if !PlacesKept::agent_turn(&state, today) {
        return Err(SyncError::Server(format!("agents may ask the map {AGENTS_A_DAY} times a day; the next question can be asked tomorrow")));
    }
    crate::geocode::wait_turn();
    map_kept_at(&endpoint, asked, language, &state, today)
}

/// `map_at`, its answer kept for the day.
pub(crate) fn map_kept_at(endpoint: &str, question: &Asked, language: &str, state: &Path, today: jiff::civil::Date) -> Result<Vec<Found>, SyncError> {
    let (status, text) = asked(endpoint, &question.map_query(), Some(language))?;
    if let Some(refused) = crate::geocode::refusal(endpoint, status, state) {
        return Err(refused);
    }
    let found = hourslookup::map_answer(&text).map_err(SyncError::Server)?;
    PlacesKept::keep(state, today, &PlacesKept::key(&question.map_query(), language), &text);
    Ok(found)
}

/// One GET with these parameters, over https only (redirects included); its
/// body and status.
fn asked(endpoint: &str, query: &[(&str, String)], language: Option<&str>) -> Result<(u16, String), SyncError> {
    let mut request = crate::geocode::agent().get(endpoint).header("User-Agent", crate::suggest::AGENT);
    for (key, value) in query {
        request = request.query(*key, value);
    }
    if let Some(language) = language {
        request = request.header("Accept-Language", language);
    }
    let mut response = request.call().map_err(|e| SyncError::Network(e.to_string()))?;
    let status = response.status().as_u16();
    Ok((status, response.body_mut().read_to_string().unwrap_or_default()))
}

pub(crate) fn directory_at(endpoint: &str, question: &Asked) -> Result<Vec<Found>, SyncError> {
    let Some(query) = question.directory_query() else { return Ok(Vec::new()) };
    let (status, text) = asked(endpoint, &query, None)?;
    if status != 200 {
        return Err(SyncError::Server(format!("service-public.gouv.fr: {status}")));
    }
    hourslookup::directory_answer(&text).map_err(SyncError::Server)
}

/// A refusal (403, 429) keeps the map's search service unasked until the
/// next local day, for the contacts' map too (`geocode::refusal`, in `state`).
pub(crate) fn map_at(endpoint: &str, question: &Asked, language: &str, state: &Path) -> Result<Vec<Found>, SyncError> {
    let (status, text) = asked(endpoint, &question.map_query(), Some(language))?;
    if let Some(refused) = crate::geocode::refusal(endpoint, status, state) {
        return Err(refused);
    }
    hourslookup::map_answer(&text).map_err(SyncError::Server)
}

/// Places found for a search (places §4, « Chercher un lieu »), on the
/// person's press or an agent's request, one question each: only its two
/// fields go, with `layer=poi`, to the map's search service (`map.search`),
/// its turn waited for (one a second for the whole device); none asked
/// when the service is set to none or refused today (403, 429: until the
/// next local day). The same question asked again the same day is answered
/// from the day's kept answers (`PlacesKept`), as the service's policy asks.
/// `contacts` names the cards already holding a place.
pub fn find_places(search: &sioul_core::hourslookup::PlaceSearch, language: &str, contacts: &[sioul_core::contacts::Contact]) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    find_places_as(search, language, contacts, false)
}

/// How many questions to the map agents may ask a day (review 20, R20-8):
/// past it, refused until the next local day; an answer kept today is free.
pub const AGENTS_A_DAY: u32 = 30;

/// `find_places` at an agent's request: counted against `AGENTS_A_DAY`.
pub fn find_places_for_agent(search: &sioul_core::hourslookup::PlaceSearch, language: &str, contacts: &[sioul_core::contacts::Contact]) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    find_places_as(search, language, contacts, true)
}

fn find_places_as(search: &sioul_core::hourslookup::PlaceSearch, language: &str, contacts: &[sioul_core::contacts::Contact], agent: bool) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    let state = sioul_core::config::state_dir();
    let today = sioul_core::zone::now().date();
    if let Some(query) = search.query()
        && let Some(text) = PlacesKept::answer(&state, today, &PlacesKept::key(&query, language))
    {
        return sioul_core::hourslookup::places_answer(&text, contacts).map_err(SyncError::Server);
    }
    let endpoint = crate::geocode::search_address()?;
    if agent && search.query().is_some() && !PlacesKept::agent_turn(&state, today) {
        return Err(SyncError::Server(format!("agents may ask the map {AGENTS_A_DAY} times a day; the next question can be asked tomorrow")));
    }
    crate::geocode::wait_turn();
    find_places_at(&endpoint, search, language, contacts, &state)
}

pub(crate) fn find_places_at(endpoint: &str, search: &sioul_core::hourslookup::PlaceSearch, language: &str, contacts: &[sioul_core::contacts::Contact], state: &Path) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    let Some(query) = search.query() else { return Ok(Vec::new()) };
    let today = sioul_core::zone::now().date();
    let key = PlacesKept::key(&query, language);
    if let Some(text) = PlacesKept::answer(state, today, &key) {
        return sioul_core::hourslookup::places_answer(&text, contacts).map_err(SyncError::Server);
    }
    let (status, text) = asked(endpoint, &query, Some(language))?;
    if let Some(refused) = crate::geocode::refusal(endpoint, status, state) {
        return Err(refused);
    }
    let found = sioul_core::hourslookup::places_answer(&text, contacts).map_err(SyncError::Server)?;
    PlacesKept::keep(state, today, &key, &text);
    Ok(found)
}

/// The place of today's kept answers whose OpenStreetMap reference is
/// `reference` (review 21, R21-10): what an agent's `add_contact`
/// `from_place` writes, so that hours under the map's name come from the
/// map's own answer, never from what an agent typed. None when no search of
/// today answered it.
pub fn kept_place(reference: &str) -> Option<sioul_core::hourslookup::PlaceFound> {
    kept_place_in(&sioul_core::config::state_dir(), sioul_core::zone::now().date(), reference)
}

fn kept_place_in(state: &Path, today: jiff::civil::Date, reference: &str) -> Option<sioul_core::hourslookup::PlaceFound> {
    let reference = reference.trim();
    if reference.is_empty() {
        return None;
    }
    let kept = sioul_core::filelock::with_lock_or_unlocked(&PlacesKept::path(state), || PlacesKept::today(state, today));
    kept.answers.values().filter_map(|text| sioul_core::hourslookup::places_answer(text, &[]).ok()).flatten().find(|p| p.found.reference == reference)
}

/// The map's answers to today's searches, and how many questions agents
/// asked today (`state/map-places.json`, in the device's state folder,
/// sealed with the profile and never shared): the person's own searches
/// (what « Quoi » and « Où » asked, and the places answered) and a count;
/// another day's are taken out of the file the first time it is read
/// (review 21, R21-9).
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct PlacesKept {
    #[serde(default)]
    day: String,
    #[serde(default)]
    answers: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    agents: u32,
}

impl PlacesKept {
    /// At most this many answers kept a day.
    const MOST: usize = 200;

    fn path(state: &Path) -> std::path::PathBuf {
        state.join("map-places.json")
    }

    /// A question's key: what it asks and in which language.
    fn key(query: &[(&str, String)], language: &str) -> String {
        let mut key = query.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
        key.push_str("&lang=");
        key.push_str(language);
        key
    }

    /// Today's, read; another day's, empty, and its file taken out (under
    /// its lock) so that earlier searches never outlive their day.
    fn today(state: &Path, today: jiff::civil::Date) -> PlacesKept {
        let read = crate::files::read_to_string(Self::path(state)).ok().and_then(|t| serde_json::from_str::<PlacesKept>(&t).ok());
        match read {
            Some(kept) if kept.day == today.to_string() => kept,
            Some(_) => {
                let _ = crate::files::remove_file(Self::path(state));
                PlacesKept { day: today.to_string(), ..PlacesKept::default() }
            }
            None => PlacesKept { day: today.to_string(), ..PlacesKept::default() },
        }
    }

    fn save(&self, state: &Path) {
        let _ = crate::files::create_dir_all(state);
        if let Ok(text) = serde_json::to_string(self) {
            let _ = crate::files::write(Self::path(state), text);
        }
    }

    fn answer(state: &Path, today: jiff::civil::Date, key: &str) -> Option<String> {
        sioul_core::filelock::with_lock_or_unlocked(&Self::path(state), || Self::today(state, today).answers.get(key).cloned())
    }

    /// An answer kept for the day. A cache of public answers: written all the same when its lock is refused.
    fn keep(state: &Path, today: jiff::civil::Date, key: &str, text: &str) {
        sioul_core::filelock::with_lock_or_unlocked(&Self::path(state), || {
            let mut kept = Self::today(state, today);
            if kept.answers.len() < Self::MOST {
                kept.answers.insert(key.to_string(), text.to_string());
                kept.save(state);
            }
        });
    }

    /// An agent's question counted; false past `AGENTS_A_DAY` (nothing counted then).
    fn agent_turn(state: &Path, today: jiff::civil::Date) -> bool {
        sioul_core::filelock::with_lock_or_unlocked(&Self::path(state), || {
            let mut kept = Self::today(state, today);
            if kept.agents >= AGENTS_A_DAY {
                return false;
            }
            kept.agents += 1;
            kept.save(state);
            true
        })
    }
}

/// One place asked again by its OpenStreetMap reference (places §4, « Les
/// chercher à nouveau… »), on the person's press or an agent's request: one
/// request to the lookup beside the map's search service (Nominatim's
/// `/lookup`), its reference alone, its turn waited for; none asked when
/// the service is set to none, refused today, has no lookup, or the
/// reference is not OpenStreetMap's.
pub fn look_again(reference: &str, language: &str, contacts: &[sioul_core::contacts::Contact]) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    let search = crate::geocode::search_address()?;
    let Some(endpoint) = hourslookup::lookup_endpoint(&search) else { return Ok(Vec::new()) };
    crate::geocode::wait_turn();
    look_again_at(&endpoint, reference, language, contacts, &sioul_core::config::state_dir())
}

pub(crate) fn look_again_at(endpoint: &str, reference: &str, language: &str, contacts: &[sioul_core::contacts::Contact], state: &Path) -> Result<Vec<sioul_core::hourslookup::PlaceFound>, SyncError> {
    let Some(query) = hourslookup::lookup_query(reference) else { return Ok(Vec::new()) };
    let (status, text) = asked(endpoint, &query, Some(language))?;
    if let Some(refused) = crate::geocode::refusal(endpoint, status, state) {
        return Err(refused);
    }
    sioul_core::hourslookup::places_answer(&text, contacts).map_err(SyncError::Server)
}

// ---------------------------------------------------------------- public services, by themselves

/// At most this many questions are asked at each step (each one or two
/// requests): an import of many cards never makes a burst, the rest waits
/// for the next step.
pub const MOST_PER_STEP: usize = 5;

/// What a step of public services' hours did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stepped {
    /// Questions answered (the rules' next pass writes what they say).
    pub answered: usize,
    /// Questions that failed, asked again the next day at the earliest.
    pub failed: usize,
    /// The first lookup this device ever made: said once, with where to turn it off.
    pub first: bool,
}

/// The questions the rules left in this device's book (`publicservices::Book`
/// at `path`), asked of the State's directory on `today`, `MOST_PER_STEP` at
/// most, each a type of service and a commune's code (or the references of
/// records it gave): never your words, a title or a name; never
/// OpenStreetMap. The caller runs it off the window's thread, on a network
/// the device allows; the book is read and written under its lock, never
/// while a request is out. A failure is quiet: the question waits for the
/// next day.
pub fn ask_due(path: &Path, today: jiff::civil::Date) -> Stepped {
    ask_due_at(hourslookup::DIRECTORY_ENDPOINT, publicservices::SERVING_ENDPOINT, path, today)
}

pub(crate) fn ask_due_at(records: &str, serving: &str, path: &Path, today: jiff::civil::Date) -> Stepped {
    let due: Vec<Question> = sioul_core::filelock::with_lock_or_unlocked(path, || Book::load(path).due(today)).into_iter().take(MOST_PER_STEP).collect();
    if due.is_empty() {
        return Stepped::default();
    }
    let asked: Vec<(Question, Result<Vec<Found>, SyncError>)> = due.into_iter().map(|q| {
        let answer = question_at(records, serving, &q);
        (q, answer)
    }).collect();
    // The book is a cache of the directory's answers, nothing of yours: written all the same when its lock is refused.
    sioul_core::filelock::with_lock_or_unlocked(path, || {
        let mut book = Book::load(path);
        let mut stepped = Stepped { first: !book.told, ..Stepped::default() };
        book.told = true;
        for (question, answer) in asked {
            match answer {
                Ok(found) => {
                    book.answered(&question, found, today);
                    stepped.answered += 1;
                }
                Err(e) => {
                    eprintln!("sioul: public services' hours: {}: {e}", question.sent());
                    book.failed_today(&question, today);
                    stepped.failed += 1;
                }
            }
        }
        if let Err(e) = book.save(path) {
            eprintln!("sioul: public services' hours: {e}");
        }
        stepped
    })
}

/// One question asked of the State's directory now (an agent's `look_up_hours`,
/// as a press would): a type of service and a commune's code, or references.
pub fn ask(question: &Question) -> Result<Vec<Found>, SyncError> {
    question_at(hourslookup::DIRECTORY_ENDPOINT, publicservices::SERVING_ENDPOINT, question)
}

/// One question: who serves the commune, then their records; or records by their references.
pub(crate) fn question_at(records: &str, serving: &str, question: &Question) -> Result<Vec<Found>, SyncError> {
    let references = match question {
        Question::Serving { .. } => {
            let query = question.serving_query().ok_or_else(|| SyncError::Server("not a question to ask".into()))?;
            let (status, text) = asked(serving, &query, None)?;
            if status != 200 {
                return Err(SyncError::Server(format!("service-public.gouv.fr: {status}")));
            }
            publicservices::serving_answer(&text).map_err(SyncError::Server)?
        }
        Question::Records { references } => references.clone(),
    };
    if references.is_empty() {
        return Ok(Vec::new());
    }
    let query = publicservices::records_query(&references).ok_or_else(|| SyncError::Server("no reference to ask".into()))?;
    let (status, text) = asked(records, &query, None)?;
    if status != 200 {
        return Err(SyncError::Server(format!("service-public.gouv.fr: {status}")));
    }
    hourslookup::directory_answer(&text).map_err(SyncError::Server)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Duration;

    /// A stand-in server that answers `body` once, with `status`, and gives back the request it read.
    fn stand_in(status: &'static str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/records", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut request = vec![0u8; 8192];
            let n = stream.read(&mut request).unwrap();
            write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&request[..n]).to_string()
        });
        (url, served)
    }

    fn town_hall() -> Asked {
        Asked { name: "Mairie de Exempleville".into(), place: "1 place de l'Exemple\n99999 Exempleville".into(), france: true, town_hall: false }
    }

    fn state(name: &str) -> std::path::PathBuf {
        let state = std::env::temp_dir().join(format!("sioul-hours-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        state
    }

    /// The name and the place, nothing else, with Sioul named; the answer read.
    #[test]
    fn only_the_office_is_sent() {
        let body = include_str!("../../sioul-core/tests/fixtures/hours-directory.json");
        let (url, served) = stand_in("200 OK", body);
        let found = directory_at(&url, &town_hall()).unwrap();
        assert_eq!(found[0].hours, "Mo-Fr 09:00-17:00; PH off");
        let request = served.join().unwrap();
        let line = request.lines().next().unwrap();
        assert!(line.contains("where=nom+LIKE+%22Mairie+Exempleville%22") || line.contains("where=nom%20LIKE%20%22Mairie%20Exempleville%22"), "{line}");
        assert!(line.contains("code_postal+99999") || line.contains("code_postal%2099999"), "{line}");
        assert!(request.to_lowercase().contains("user-agent: sioul/"), "{request}");
        assert!(!request.to_lowercase().contains("cookie") && !request.to_lowercase().contains("authorization"), "{request}");

        let body = include_str!("../../sioul-core/tests/fixtures/hours-nominatim.json");
        let (url, served) = stand_in("200 OK", body);
        let found = map_at(&url, &town_hall(), "fr", &state("sent")).unwrap();
        assert_eq!(found.len(), 3);
        let request = served.join().unwrap();
        let line = request.lines().next().unwrap();
        assert!(line.contains("extratags=1") && line.contains("format=jsonv2") && line.contains("addressdetails=1"), "{line}");
        assert!(request.to_lowercase().contains("accept-language: fr"), "{request}");
    }

    /// Places §10 row 4: a search sends its two fields and `layer=poi`,
    /// nothing else of the person's; a refresh asks `/lookup` by the
    /// reference alone; a 403 stops the map for the day; a reference that is
    /// not OpenStreetMap's asks nothing.
    #[test]
    fn a_place_search_sends_two_fields_and_a_refresh_its_reference() {
        let body = r#"[{"osm_type":"way","osm_id":125551910,"lat":"45.1","lon":"4.2","name":"Boulangerie des Exemples","address":{"road":"Rue Haute","city":"Exempleville"},"extratags":{"opening_hours":"Tu-Sa 07:00-19:30"}}]"#;
        let (url, served) = stand_in("200 OK", body);
        let search = sioul_core::hourslookup::PlaceSearch { what: "boulangerie".into(), r#where: "Exempleville".into() };
        let found = find_places_at(&url, &search, "fr", &[], &state("places")).unwrap();
        assert_eq!(found[0].found.reference, "W125551910");
        let request = served.join().unwrap();
        let line = request.lines().next().unwrap();
        assert!(line.contains("layer=poi") && (line.contains("q=boulangerie%2C+Exempleville") || line.contains("q=boulangerie%2C%20Exempleville")), "{line}");
        assert!(!request.to_lowercase().contains("cookie") && !request.to_lowercase().contains("from:"), "{request}");

        let (url, served) = stand_in("200 OK", body);
        let again = look_again_at(&url, "W125551910", "fr", &[], &state("again")).unwrap();
        assert_eq!(again.len(), 1);
        let line = served.join().unwrap().lines().next().unwrap().to_string();
        assert!(line.contains("osm_ids=W125551910") && !line.contains("q="), "{line}");
        assert_eq!(look_again_at("http://127.0.0.1:9/never", "W1; DROP", "fr", &[], &state("bad")).unwrap(), Vec::new(), "nothing asked");

        // Review 20, R20-8: the same question the same day is answered from the day's kept answers.
        let cached = state("places-kept");
        let (url, served) = stand_in("200 OK", body);
        assert_eq!(find_places_at(&url, &search, "fr", &[], &cached).unwrap().len(), 1);
        served.join().unwrap();
        assert_eq!(find_places_at("http://127.0.0.1:9/never", &search, "fr", &[], &cached).unwrap().len(), 1, "kept: nothing asked");
        let today = sioul_core::zone::now().date();
        // Review 21, R21-10: a place an agent writes is today's answer's, found by its reference
        // (asked before the turn of a new day below, which takes today's answers out of the file).
        assert_eq!(kept_place_in(&cached, today, "W125551910").map(|p| p.found.reference), Some("W125551910".to_string()));
        assert!(kept_place_in(&cached, today, "N1").is_none(), "no search of today answered it");
        for _ in 0..AGENTS_A_DAY {
            assert!(PlacesKept::agent_turn(&cached, today));
        }
        assert!(!PlacesKept::agent_turn(&cached, today), "past the day's ceiling");
        assert!(PlacesKept::agent_turn(&cached, today.tomorrow().unwrap()), "a new day");
        // Review 21, R21-9: the day after, yesterday's searches are out of the file.
        let held = std::fs::read_to_string(cached.join("map-places.json")).unwrap();
        assert!(!held.contains("boulangerie"), "no answer of another day kept: {held}");
        assert!(PlacesKept::answer(&cached, today.tomorrow().unwrap(), &PlacesKept::key(&search.query().unwrap(), "fr")).is_none());
        // An agent's question to the map for a card's hours is kept for the day: the second is free.
        let asked = sioul_core::hourslookup::Asked { name: "Boulangerie Exemple".into(), place: "99999 Exempleville".into(), ..Default::default() };
        let (url, served) = stand_in("200 OK", "[]");
        assert!(map_kept_at(&url, &asked, "fr", &cached, today).unwrap().is_empty());
        served.join().unwrap();
        assert!(PlacesKept::answer(&cached, today, &PlacesKept::key(&asked.map_query(), "fr")).is_some(), "kept for the day");
        let _ = std::fs::remove_dir_all(&cached);
        let kept = state("places-refused");
        let (url, served) = stand_in("403 Forbidden", "");
        assert!(matches!(find_places_at(&url, &search, "fr", &[], &kept), Err(SyncError::Said(crate::geocode::SAID_WAIT, _))));
        served.join().unwrap();
        assert!(sioul_core::mapsearch::waiting(&kept, sioul_core::zone::now().date(), &url));
        let _ = std::fs::remove_dir_all(&kept);
    }

    /// A refusal or a page that is no answer: said, never read as nothing
    /// found. The map's refusal (403, 429) stops it for the day, the
    /// contacts' map too; the directory's does not touch the map.
    #[test]
    fn a_refusal_is_no_answer() {
        let kept = state("refused");
        let (url, served) = stand_in("429 Too Many Requests", "slow down");
        let refused = map_at(&url, &town_hall(), "en", &kept).unwrap_err();
        served.join().unwrap();
        assert!(matches!(refused, SyncError::Said(crate::geocode::SAID_WAIT, _)), "{refused:?}");
        assert!(sioul_core::mapsearch::waiting(&kept, sioul_core::zone::now().date(), &url));
        let (url, served) = stand_in("403 Forbidden", "");
        assert!(matches!(directory_at(&url, &town_hall()), Err(SyncError::Server(_))));
        served.join().unwrap();
        let (url, served) = stand_in("200 OK", "<html>maintenance</html>");
        assert!(matches!(directory_at(&url, &town_hall()), Err(SyncError::Server(_))));
        served.join().unwrap();
        // A name made only of small words: the directory is not asked at all (no server needed).
        let small = Asked { name: "La".into(), ..town_hall() };
        assert_eq!(directory_at("http://127.0.0.1:9/never", &small).unwrap(), Vec::new());
        let _ = std::fs::remove_dir_all(&kept);
    }

    /// A server that answers more than a body may hold (ureq's 10 MB): said
    /// as no answer, never read whole (review 11).
    #[test]
    fn a_flood_is_no_answer() {
        // A body larger than ureq's 10 MB limit.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/records", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut request = vec![0u8; 8192];
            let _ = stream.read(&mut request);
            let size = 11 * 1024 * 1024;
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
            let chunk = vec![b' '; 64 * 1024];
            for _ in 0..(size / chunk.len()) {
                if stream.write_all(&chunk).is_err() {
                    break;
                }
            }
        });
        assert!(directory_at(&url, &town_hall()).is_err(), "never read whole");
        let _ = served.join();
    }

    /// A stand-in server that answers each of `bodies` in turn, and gives back the requests it read.
    fn stand_in_many(bodies: Vec<(&'static str, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/records", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in bodies {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut request = vec![0u8; 8192];
                let n = stream.read(&mut request).unwrap();
                write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                requests.push(String::from_utf8_lossy(&request[..n]).to_string());
            }
            requests
        });
        (url, served)
    }

    /// Who serves the commune, then the record: two requests, each with a
    /// type and a commune's code or a reference, nothing else of the person's;
    /// answered, the question leaves the book's list; the first lookup said once.
    #[test]
    fn a_question_sends_a_type_and_a_commune_code_alone() {
        let state = state("public");
        std::fs::create_dir_all(&state).unwrap();
        let path = state.join("public.json");
        let today: jiff::civil::Date = "2026-12-15".parse().unwrap();
        let question = Question::serving("mairie", "99999").unwrap();
        let mut book = Book::default();
        assert_eq!(book.look(&question, today, 7), publicservices::Lookup::Waiting);
        book.save(&path).unwrap();
        let serving = r#"{"total_count": 1, "results": [{"id_service_local": "[\"ex-record-1\"]"}]}"#.to_string();
        let records = include_str!("../../sioul-core/tests/fixtures/hours-directory.json").to_string();
        let (serving_url, serving_served) = stand_in_many(vec![("200 OK", serving)]);
        let (records_url, records_served) = stand_in_many(vec![("200 OK", records)]);
        let stepped = ask_due_at(&records_url, &serving_url, &path, today);
        assert_eq!(stepped, Stepped { answered: 1, failed: 0, first: true });
        let first = serving_served.join().unwrap().remove(0);
        let second = records_served.join().unwrap().remove(0);
        let line = |r: &str| r.lines().next().unwrap_or_default().to_string();
        assert!(line(&first).contains("99999") && line(&first).contains("mairie"), "{first}");
        assert!(line(&second).contains("ex-record-1"), "{second}");
        for request in [&first, &second] {
            let lower = request.to_lowercase();
            assert!(lower.contains("user-agent: sioul/") && !lower.contains("cookie") && !lower.contains("authorization"), "{request}");
            assert!(!lower.contains("affectation_personne"), "never the officials' names");
        }
        let book = Book::load(&path);
        assert!(book.wanted.is_empty() && book.told);
        assert!(matches!(book.answers.get(&question.key()), Some(a) if a.found.len() == 2));
        // Nothing left to ask: no request at all (no server listens).
        assert_eq!(ask_due_at("http://127.0.0.1:9/never", "http://127.0.0.1:9/never", &path, today), Stepped::default());
        let _ = std::fs::remove_dir_all(&state);
    }

    /// A refusal (429) is quiet: the question waits for the next day, and is
    /// not asked again today.
    #[test]
    fn a_refusal_waits_for_the_next_day() {
        let state = state("public-refused");
        std::fs::create_dir_all(&state).unwrap();
        let path = state.join("public.json");
        let today: jiff::civil::Date = "2026-12-15".parse().unwrap();
        let question = Question::records(&["ex-record-1".to_string()]).unwrap();
        let mut book = Book { told: true, ..Book::default() };
        let _ = book.look(&question, today, 0);
        book.save(&path).unwrap();
        let (url, served) = stand_in_many(vec![("429 Too Many Requests", "slow down".to_string())]);
        let stepped = ask_due_at(&url, "http://127.0.0.1:9/never", &path, today);
        served.join().unwrap();
        assert_eq!(stepped, Stepped { answered: 0, failed: 1, first: false });
        assert_eq!(ask_due_at("http://127.0.0.1:9/never", "http://127.0.0.1:9/never", &path, today), Stepped::default(), "not again today");
        assert_eq!(Book::load(&path).due("2026-12-16".parse().unwrap()), vec![question], "tomorrow");
        let _ = std::fs::remove_dir_all(&state);
    }
}
