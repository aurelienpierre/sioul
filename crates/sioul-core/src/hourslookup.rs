// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An office's opening hours looked up (design of 20 November 2026, §4):
//! only when the person presses "Look them up…" on a card that says it is
//! an organisation's or already holds hours (`Asked::of`), never by itself,
//! by batch or by timer. What is sent: the
//! office's name and where it is, nothing else; what comes back: a short
//! list, "Is it this one?", which the person picks from (`opening` writes
//! the hours on the card, with their source and the day).
//!
//! Two sources (docs/research.md, "Offices' opening hours"):
//!
//! - **The French administration's directory**, "API Annuaire de
//!   l'administration et des services publics" (the DILA, open licence 2.0,
//!   no key): an Opendatasoft "explore" API (v2.1) over the dataset
//!   `api-lannuaire-administration`. Its `plage_ouverture` is a JSON array
//!   written as a string, each item a run of days (`nom_jour_debut`,
//!   `nom_jour_fin`, in French) with two ranges at most
//!   (`valeur_heure_debut_1`, `valeur_heure_fin_1`, `…_2`, "09:00:00") and a
//!   comment; `commentaire_plage_ouverture` comments them all. Asked for
//!   public services in France.
//! - **OpenStreetMap through Nominatim**, its search with `extratags=1`: a
//!   place's `opening_hours` in the map's own syntax. Its usage policy:
//!   one request per press, at most one a second for the whole program
//!   (`sioul_sync::geocode`'s turn), the user agent naming Sioul, the source
//!   named beside the hours ("© OpenStreetMap contributors").
//!
//! The answers are read here, the requests made in `sioul_sync::hours`.

use crate::contacts::Contact;
use serde::{Deserialize, Serialize};

/// The directory's records.
pub const DIRECTORY_ENDPOINT: &str = "https://api-lannuaire.service-public.gouv.fr/api/explore/v2.1/catalog/datasets/api-lannuaire-administration/records";
/// OpenStreetMap's search.
pub const MAP_ENDPOINT: &str = "https://nominatim.openstreetmap.org/search";
/// Five answers at most from each.
pub const MOST: usize = 5;

/// The directory's type of a town hall.
pub const TOWN_HALL: &str = "mairie";

/// What a town hall is named on the map, before its town (France's usage:
/// Nominatim found Exempleville's town hall by it, and nothing by "Mairie
/// Exempleville" but a bus stop of that name).
pub const TOWN_HALL_ON_THE_MAP: &str = "Hôtel de Ville";

/// What is looked for: the office's name and where it is, as the person
/// sees them before anything is sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// Its organisation, else the name its card is shown by: "Mairie de Exempleville".
    #[serde(default)]
    pub name: String,
    /// Where: "99999 Exempleville", or its street too; "" when the card has no address.
    #[serde(default)]
    pub place: String,
    /// Whether the administration's directory is asked too: an address in
    /// France, or none and the person's region France.
    #[serde(default)]
    pub france: bool,
    /// A town hall, by the words of the country's pack (`town_hall_by`): the
    /// map is asked for "Hôtel de Ville, <town>", as town halls are named
    /// there (decided 15 December 2026, point 14).
    #[serde(default)]
    pub town_hall: bool,
}

/// A five-digit word at the start of a line: a French postal code, and the town after it.
fn code_and_town(place: &str) -> Option<(String, String)> {
    place.lines().map(str::trim).find_map(|line| {
        let (code, town) = line.split_once(' ').unwrap_or((line, ""));
        (code.len() == 5 && code.chars().all(|c| c.is_ascii_digit())).then(|| (code.to_string(), town.trim().to_string()))
    })
}

impl Asked {
    /// What a card looks for: its organisation, else its name, and its first
    /// postal address. Only for a card that says it is an organisation's
    /// (`Contact::card`, "org": `KIND:org`, its name its organisation's,
    /// Apple's mark), or that already holds hours or a free line (the
    /// person's own word that it is an office's); None for any other card, a
    /// person's above all: a person's name is never sent anywhere (decided
    /// 20 November 2026). `region_france`: the person's region is France.
    pub fn of(contact: &Contact, region_france: bool) -> Option<Asked> {
        if contact.card != "org" && contact.hours.is_empty() {
            return None;
        }
        let name = if contact.org.trim().is_empty() { contact.name.trim() } else { contact.org.trim() };
        if name.is_empty() {
            return None;
        }
        let place = contact.addresses.first().map(|a| a.value.trim().to_string()).unwrap_or_default();
        Some(Asked { name: name.to_string(), france: in_france(&place, region_france), place, town_hall: false })
    }

    /// The same, marked a town hall when its name names one by the country's
    /// words of public services (`publicservices::spot`, type "mairie").
    pub fn town_hall_by(mut self, words: &crate::words::OfficeWords) -> Asked {
        self.town_hall = crate::publicservices::spot(words, &self.name).is_some_and(|s| s.kind == TOWN_HALL);
        self
    }

    /// The words of the name the directory looks for, what says nothing left
    /// out ("de", "la", "l’"), quotes and backslashes taken out.
    fn name_words(&self) -> String {
        const SAY_NOTHING: &[&str] = &["de", "du", "des", "la", "le", "les", "l", "d", "et", "à", "a", "au", "aux", "en", "-", "–"];
        self.name
            .replace(['’', '\''], " ")
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\\' | '(' | ')' | ',' | ';'))
            .filter(|w| !w.is_empty() && !SAY_NOTHING.contains(&w.to_lowercase().as_str()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Whether the administration's directory is asked: an office in France
    /// whose name has words of its own (one made only of small words, "La",
    /// is never sent there).
    pub fn asks_directory(&self) -> bool {
        self.france && !self.name_words().is_empty()
    }

    /// The directory's question: its name's words (`nom LIKE`, every word,
    /// any order), and its postal code when the card says one, as the
    /// publisher's documentation asks for one (`suggest(adresse, "code_postal …")`).
    /// None when the name has no word of its own.
    pub fn directory_query(&self) -> Option<Vec<(&'static str, String)>> {
        let words = self.name_words();
        if words.is_empty() {
            return None;
        }
        let mut clause = format!("nom LIKE \"{words}\"");
        match code_and_town(&self.place) {
            Some((code, _)) => clause.push_str(&format!(" AND suggest(adresse, \"code_postal {code}\")")),
            None if !self.place.trim().is_empty() => {
                let town: String = self.place.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").chars().filter(|c| !matches!(c, '"' | '\\')).collect();
                if !town.is_empty() {
                    clause.push_str(&format!(" AND adresse LIKE \"{town}\""));
                }
            }
            None => {}
        }
        Some(vec![("where", clause), ("select", "nom,adresse,telephone,plage_ouverture,commentaire_plage_ouverture".into()), ("limit", MOST.to_string())])
    }

    /// Nominatim's question: its name and its town, never its street (decided
    /// 15 December 2026, point 14: with the street, Nominatim found nothing),
    /// "Hôtel de Ville, <town>" for a town hall; its tags asked for
    /// (`extratags`), and the address in its parts (`addressdetails`).
    pub fn map_query(&self) -> Vec<(&'static str, String)> {
        let town = code_and_town(&self.place).map(|(_, town)| town).filter(|t| !t.is_empty()).or_else(|| self.place.lines().map(str::trim).filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("france")).last().map(str::to_string)).unwrap_or_default();
        let name = if self.town_hall && !town.is_empty() { TOWN_HALL_ON_THE_MAP.to_string() } else { self.name.trim().to_string() };
        let q = if town.is_empty() { name } else { format!("{name}, {town}") };
        vec![("q", q), ("format", "jsonv2".into()), ("extratags", "1".into()), ("addressdetails", "1".into()), ("limit", MOST.to_string())]
    }
}

/// How many places one search gives (places §4).
pub const PLACES_MOST: usize = 8;

/// A search for places (places §4, « Chercher un lieu »): what (a name, or
/// « boulangerie ») and where (a town: the home's, never its street). One
/// question per press, to the map's search service, with `layer=poi` so
/// that shops come before streets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaceSearch {
    pub what: String,
    pub r#where: String,
}

impl PlaceSearch {
    /// The question: only the two fields, on one line each, nothing else of the person's.
    pub fn query(&self) -> Option<Vec<(&'static str, String)>> {
        let one = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let (what, at) = (one(&self.what), one(&self.r#where));
        if what.is_empty() {
            return None;
        }
        let q = if at.is_empty() { what } else { format!("{what}, {at}") };
        Some(vec![("q", q), ("format", "jsonv2".into()), ("layer", "poi".into()), ("extratags", "1".into()), ("addressdetails", "1".into()), ("limit", PLACES_MOST.to_string())])
    }
}

/// A place found by a search: what an office's lookup finds, and its point
/// and its OpenStreetMap reference (« N123 », « W125551910 », « R45 »), which
/// a refresh asks again by (`/lookup?osm_ids=`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaceFound {
    #[serde(flatten)]
    pub found: Found,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// The card already holding it, by its UID (« Déjà dans vos contacts »); "" for none.
    #[serde(default)]
    pub known: String,
}

/// OpenStreetMap's reference of a place in an answer: its type's letter and its id.
fn osm_reference(place: &serde_json::Value) -> String {
    let letter = match text_of(place, "osm_type").as_str() {
        "node" | "N" => "N",
        "way" | "W" => "W",
        "relation" | "R" => "R",
        _ => return String::new(),
    };
    let id = place.get("osm_id").and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string))).unwrap_or_default();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) { String::new() } else { format!("{letter}{id}") }
}

/// A search's answer read (`PlaceSearch::query`): each place as an office's
/// lookup reads it, with its point, its reference and its site; a card of
/// `contacts` already holding it named (its reference in its hours' source,
/// else its name and the first line of its address).
pub fn places_answer(json: &str, contacts: &[crate::contacts::Contact]) -> Result<Vec<PlaceFound>, String> {
    let answer: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let fold = |t: &str| crate::text::fold(t).into_iter().filter(|c| c.is_alphanumeric()).collect::<String>();
    Ok(answer
        .iter()
        .take(PLACES_MOST)
        // Each place read as an office's lookup reads it; one with no name is left.
        .filter_map(|place| map_answer(&serde_json::Value::Array(vec![place.clone()]).to_string()).ok().and_then(|mut one| one.pop()).map(|found| (place, found)))
        .map(|(place, mut found)| {
            let tags = place.get("extratags").cloned().unwrap_or(serde_json::Value::Null);
            found.reference = osm_reference(place);
            found.site = [text_of(&tags, "website"), text_of(&tags, "contact:website")].into_iter().find(|w| web_address(w)).unwrap_or_default();
            let number = |key: &str| place.get(key).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())));
            let first_line = found.address.lines().next().unwrap_or_default().to_string();
            let known = contacts
                .iter()
                .find(|c| (!found.reference.is_empty() && c.hours.open.as_ref().is_some_and(|h| h.reference.trim() == found.reference)) || (fold(&c.name) == fold(&found.name) && c.addresses.iter().any(|a| !first_line.is_empty() && fold(&a.value).contains(&fold(&first_line)))))
                .map(|c| c.uid.clone())
                .unwrap_or_default();
            PlaceFound { lat: number("lat"), lon: number("lon"), known, found }
        })
        .collect())
}

/// OpenStreetMap's reference of a place as Sioul keeps it (`N123`, `W125551910`,
/// `R45`): its type's letter and up to twenty digits, nothing else, so that a
/// reference never carries anything into the question that asks for it again.
pub fn osm_reference_of(text: &str) -> Option<String> {
    let text = text.trim();
    let (letter, digits) = text.split_at_checked(1)?;
    (matches!(letter, "N" | "W" | "R") && !digits.is_empty() && digits.len() <= 20 && digits.chars().all(|c| c.is_ascii_digit())).then(|| text.to_string())
}

/// The question that asks the map again for one place by its reference
/// (places §4, « Les chercher à nouveau… »): one request to `/lookup`, its
/// reference alone; none for a reference that is not OpenStreetMap's.
pub fn lookup_query(reference: &str) -> Option<Vec<(&'static str, String)>> {
    let reference = osm_reference_of(reference)?;
    Some(vec![("osm_ids", reference), ("format", "jsonv2".into()), ("extratags", "1".into()), ("addressdetails", "1".into())])
}

/// The lookup's address beside the search's (Nominatim's `…/search` →
/// `…/lookup`); none when the service chosen has no address ending so (a
/// service that is not Nominatim is never asked by reference).
pub fn lookup_endpoint(search: &str) -> Option<String> {
    let search = search.trim().trim_end_matches('/');
    let base = search.strip_suffix("/search").or_else(|| search.strip_suffix("/search.php"))?;
    Some(format!("{base}/lookup"))
}

/// A place given back by the window or an agent (`add_contact`'s
/// `from_place`), read as Sioul would have read it, never trusted: its
/// source the map's, its hours written again from what Sioul counts, its
/// reference and site only when they read as one, its point only on the
/// globe, its words cut to one card's room. An error for a place with no name.
pub fn place_given(value: &serde_json::Value) -> Result<PlaceFound, String> {
    let mut place: PlaceFound = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    let found = &mut place.found;
    let cut = |t: &str, most: usize| t.trim().chars().filter(|c| *c == '\n' || !c.is_control()).take(most).collect::<String>();
    found.name = cut(&found.name, 200).replace('\n', " ");
    if found.name.is_empty() {
        return Err("a place needs its name".into());
    }
    found.source = crate::opening::MAP.into();
    found.address = cut(&found.address, 400);
    found.phone = cut(&found.phone, 40).replace('\n', " ");
    found.note = crate::opening::cut(found.note.trim(), crate::opening::MOST_NOTE);
    let parsed = crate::opening::parse(&found.hours);
    found.holidays_open = found.holidays_open || (parsed.holidays_said && !parsed.holidays_off);
    found.hours = if parsed.windows.is_empty() { String::new() } else { crate::opening::written(&parsed.windows, !found.holidays_open) };
    found.reference = osm_reference_of(&found.reference).unwrap_or_default();
    found.site = if web_address(&found.site) { found.site.trim().to_string() } else { String::new() };
    found.page = String::new();
    found.updated = String::new();
    let on_globe = |lat: Option<f64>, lon: Option<f64>| matches!((lat, lon), (Some(a), Some(o)) if a.is_finite() && o.is_finite() && a.abs() <= 90.0 && o.abs() <= 180.0);
    if !on_globe(place.lat, place.lon) {
        place.lat = None;
        place.lon = None;
    }
    place.known = place.known.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@')).take(200).collect();
    Ok(place)
}

/// The card a place found makes (places §2.1, §4): an organisation's card
/// (`KIND:org` in 4.0, Apple's mark in 3.0) with its name, its address
/// (labelled « work », as a service's card), its number, its site, its point
/// (`GEO`) and its hours with their source (« D'OpenStreetMap », checked
/// `today`) and its reference, which a refresh asks by (`lookup_query`).
/// No category: the person gives one if they want.
pub fn place_card(place: &PlaceFound, uid: &str, today: jiff::civil::Date) -> String {
    let found = &place.found;
    let edit = crate::contacts::ContactEdit {
        name: found.name.trim().to_string(),
        org: found.name.trim().to_string(),
        phones: if found.phone.trim().is_empty() { Vec::new() } else { vec![crate::contacts::Labeled { label: "work".into(), value: found.phone.trim().to_string() }] },
        addresses: if found.address.trim().is_empty() { Vec::new() } else { vec![crate::contacts::Labeled { label: "work".into(), value: found.address.trim().to_string() }] },
        urls: if found.site.trim().is_empty() { Vec::new() } else { vec![found.site.trim().to_string()] },
        geo: match (place.lat, place.lon) {
            (Some(lat), Some(lon)) => Some(crate::agenda::geo_value(lat, lon)),
            _ => None,
        },
        ..crate::contacts::ContactEdit::default()
    };
    let card = crate::contacts::new_card_with_uid(&edit, uid);
    let card = crate::contacts::as_office(&card).unwrap_or(card);
    let hours = picked(&crate::opening::CardHours::default(), found, today);
    if hours == crate::opening::CardHours::default() {
        return card;
    }
    crate::contacts::with_hours(&card, &hours).unwrap_or(card)
}

/// The words a place's field takes once its card is picked: its name, then
/// its address on one line (« Boulangerie des Exemples, 3 Rue Haute, 99999
/// Exempleville »), as « @ » writes a card's address.
pub fn place_words(found: &Found) -> String {
    std::iter::once(found.name.trim()).chain(found.address.lines().map(str::trim)).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Whether an office at `place` is in France: a line with a five-digit
/// postal code and "France" last; or the postal code's line last and the
/// person's region France (Germany, Italy, Spain and Finland write five
/// digits too: a postal code alone is not France, review 7); no address at
/// all and the region France.
pub fn in_france(place: &str, region_france: bool) -> bool {
    if place.trim().is_empty() {
        return region_france;
    }
    let last = place.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").to_lowercase();
    code_and_town(place).is_some() && (last == "france" || (region_france && code_and_town(&last).is_some()))
}

/// One office found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    /// `opening::DIRECTORY` or `opening::MAP`.
    pub source: String,
    pub name: String,
    /// On its lines.
    pub address: String,
    /// Its first number; "" when it gives none.
    pub phone: String,
    /// Its hours as Sioul writes them on a card (`opening::written`); "" when
    /// the source gives none it can count.
    pub hours: String,
    /// What it says that Sioul cannot count, for the free line.
    pub note: String,
    /// It says the office is open on public holidays (hours of their own on
    /// `PH`, `24/7`): the pick ticks "Open on public holidays".
    #[serde(default)]
    pub holidays_open: bool,
    /// The directory's own reference of its record (`id`), which a refresh
    /// asks again by; "" for the map's.
    pub reference: String,
    /// The day the directory last changed its record
    /// (`date_modification_datetime`), "2025-08-05"; "" unsaid.
    pub updated: String,
    /// Its page on the directory's site (`url_service_public`): "See its page".
    pub page: String,
    /// Its own site, as the directory gives it (`site_internet`): "Its site".
    pub site: String,
}

/// An address a card may link to: https, or http, and nothing else
/// (never `javascript:`, a file, a mail address).
fn web_address(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && !lower.contains(char::is_whitespace) && lower.len() < 500
}

/// A record's reference as the directory writes it (a UUID, "f4a6cd55-a127-…"):
/// letters, digits and hyphens alone, else none, so that a reference never
/// carries anything into the question that asks for it again.
pub fn reference_of(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.len() <= 64 && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).then(|| text.to_string())
}

/// A JSON array the directory writes as a string, read; nothing when it is not one.
fn inner(value: &serde_json::Value) -> Vec<serde_json::Value> {
    match value {
        serde_json::Value::String(text) => serde_json::from_str::<Vec<serde_json::Value>>(text).unwrap_or_default(),
        serde_json::Value::Array(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn text_of(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(serde_json::Value::as_str).unwrap_or("").trim().to_string()
}

/// The directory's `plage_ouverture` as windows, its comments apart.
fn directory_hours(record: &serde_json::Value) -> (Vec<crate::window::AdminWindow>, Vec<String>) {
    let mut windows = Vec::new();
    let mut notes = Vec::new();
    for run in inner(record.get("plage_ouverture").unwrap_or(&serde_json::Value::Null)) {
        let first = text_of(&run, "nom_jour_debut");
        let last = text_of(&run, "nom_jour_fin");
        let (Some(from), to) = (crate::window::day_index(&first), crate::window::day_index(if last.is_empty() { &first } else { &last })) else { continue };
        let Some(to) = to else { continue };
        let clock = |key: &str| {
            let text = text_of(&run, key);
            crate::window::tidy_time(text.get(..5).unwrap_or(&text))
        };
        let ranges: Vec<(String, String)> = [("valeur_heure_debut_1", "valeur_heure_fin_1"), ("valeur_heure_debut_2", "valeur_heure_fin_2")].iter().filter_map(|(s, e)| Some((clock(s)?, clock(e)?))).filter(|(s, e)| s < e).collect();
        let mut day = from;
        loop {
            for (start, end) in &ranges {
                windows.push(crate::window::AdminWindow { day: crate::window::NAMES[day].into(), start: start.clone(), end: Some(end.clone()), minutes: 0, kind: None });
            }
            if day == to {
                break;
            }
            day = (day + 1) % 7;
        }
        let comment = text_of(&run, "commentaire");
        if !comment.is_empty() && !notes.contains(&comment) {
            notes.push(comment);
        }
    }
    let all = record.get("commentaire_plage_ouverture").and_then(serde_json::Value::as_str).unwrap_or("").trim().to_string();
    if !all.is_empty() && !notes.contains(&all) {
        notes.push(all);
    }
    (windows, notes)
}

/// The directory's answer (`{"total_count", "results": [record]}`) read:
/// each office with its address, number and hours.
pub fn directory_answer(json: &str) -> Result<Vec<Found>, String> {
    let answer: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let results = answer.get("results").and_then(serde_json::Value::as_array).ok_or("no results")?;
    Ok(results
        .iter()
        .take(MOST)
        .map(|record| {
            let addresses = inner(record.get("adresse").unwrap_or(&serde_json::Value::Null));
            let address = addresses.iter().find(|a| text_of(a, "type_adresse") == "Adresse").or_else(|| addresses.first()).map(|a| {
                let street = [text_of(a, "complement1"), text_of(a, "complement2"), text_of(a, "numero_voie")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n");
                let town = [text_of(a, "code_postal"), text_of(a, "nom_commune")].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
                [street, town].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
            });
            let phone = inner(record.get("telephone").unwrap_or(&serde_json::Value::Null)).first().map(|t| text_of(t, "valeur")).unwrap_or_default();
            let (windows, notes) = directory_hours(record);
            let site = inner(record.get("site_internet").unwrap_or(&serde_json::Value::Null)).first().map(|t| text_of(t, "valeur")).filter(|v| web_address(v)).unwrap_or_default();
            let page = Some(text_of(record, "url_service_public")).filter(|v| web_address(v)).unwrap_or_default();
            // Its day alone, "2025-08-05", from "2025-08-05T09:12:00+00:00".
            let updated = text_of(record, "date_modification_datetime").get(..10).filter(|d| d.parse::<jiff::civil::Date>().is_ok()).unwrap_or_default().to_string();
            Found {
                source: crate::opening::DIRECTORY.into(),
                name: text_of(record, "nom"),
                address: address.unwrap_or_default(),
                phone,
                hours: if windows.is_empty() { String::new() } else { crate::opening::written(&windows, true) },
                note: notes.join("; "),
                holidays_open: false,
                reference: reference_of(&text_of(record, "id")).unwrap_or_default(),
                updated,
                page,
                site,
            }
        })
        .filter(|f| !f.name.is_empty())
        .collect())
}

/// A place's address in its parts (`addressdetails=1`): its street, its
/// postal code and town, on their lines ("1 Place de l'Exemple\n99999
/// Exempleville"); without them, the rest of its displayed name.
fn map_address(place: &serde_json::Value, display: &str, name: &str) -> String {
    let parts = place.get("address").cloned().unwrap_or(serde_json::Value::Null);
    let first = |keys: &[&str]| keys.iter().map(|k| text_of(&parts, k)).find(|v| !v.is_empty()).unwrap_or_default();
    let street = [first(&["house_number"]), first(&["road", "pedestrian", "square", "footway", "place"])].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let town = [first(&["postcode"]), first(&["city", "town", "village", "municipality", "hamlet", "suburb"])].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if street.is_empty() && town.is_empty() {
        return display.strip_prefix(name).unwrap_or(display).trim_start_matches([',', ' ']).to_string();
    }
    [street, town].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Nominatim's answer (`format=jsonv2`, `extratags=1`, `addressdetails=1`)
/// read: each place, its address from its parts, its `opening_hours` as
/// Sioul writes them, what it cannot count apart; a value it does not
/// understand at all whole in the note, no hours.
pub fn map_answer(json: &str) -> Result<Vec<Found>, String> {
    let answer: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(answer
        .iter()
        .take(MOST)
        .map(|place| {
            let display = text_of(place, "display_name");
            let name = Some(text_of(place, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| display.split(',').next().unwrap_or("").trim().to_string());
            let address = map_address(place, &display, &name);
            let tags = place.get("extratags").cloned().unwrap_or(serde_json::Value::Null);
            let phone = [text_of(&tags, "phone"), text_of(&tags, "contact:phone")].into_iter().find(|p| !p.is_empty()).unwrap_or_default();
            let parsed = crate::opening::parse(&text_of(&tags, "opening_hours"));
            let (hours, note) = crate::opening::tidied(&text_of(&tags, "opening_hours"));
            Found { source: crate::opening::MAP.into(), name, address, phone, hours, note, holidays_open: parsed.holidays_said && !parsed.holidays_off, ..Found::default() }
        })
        .filter(|f| !f.name.is_empty())
        .collect())
}

/// A card's hours once `found` is picked, on `today`: its hours as found,
/// with their source and the day; the card's own kept where the source has
/// none (a lookup never empties hours that are there); what the source says
/// that Sioul cannot count added to the free line, never in the place of
/// what is there. The phone's hours stay as they are.
pub fn picked(card: &crate::opening::CardHours, found: &Found, today: jiff::civil::Date) -> crate::opening::CardHours {
    let mut out = card.clone();
    if !found.hours.trim().is_empty() {
        out.open = Some(crate::opening::Hours { value: found.hours.trim().to_string(), source: found.source.clone(), checked: today.to_string(), holidays_open: found.holidays_open, updated: found.updated.clone(), reference: found.reference.clone(), page: found.page.clone() });
        // Followed now: the same source's hours shown beside them have nothing more to say.
        if out.other.as_ref().is_some_and(|o| o.source == found.source) {
            out.other = None;
        }
    }
    let note = found.note.trim();
    if !note.is_empty() && !out.note.contains(note) {
        out.note = if out.note.trim().is_empty() { note.to_string() } else { format!("{}; {note}", out.note.trim()) };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The directory's answer as it came on 20 November 2026 (a town hall
    /// and a prefecture, each asked once while building), turned into
    /// invented offices: its shape kept, every value made up.
    const DIRECTORY: &str = include_str!("../tests/fixtures/hours-directory.json");
    /// Nominatim's answer with `extratags`, after the documentation's own
    /// example of one (nominatim.org/release-docs/latest/api/Search/), for
    /// invented places: never asked while building.
    const MAP: &str = include_str!("../tests/fixtures/hours-nominatim.json");

    fn office(name: &str, org: &str, address: &str, card: &'static str) -> Contact {
        Contact { name: name.into(), org: org.into(), card, addresses: if address.is_empty() { Vec::new() } else { vec![crate::contacts::Labeled { label: String::new(), value: address.into() }] }, ..Contact::default() }
    }

    #[test]
    fn what_is_sent_and_to_whom() {
        // A person's card, or a card that says neither and holds no hours: nothing is ever looked up.
        assert_eq!(Asked::of(&office("Jeanne Exemple", "", "", "person"), true), None);
        assert_eq!(Asked::of(&office("Jeanne Exemple", "", "1 rue de l’Exemple\n99999 Exempleville", ""), true), None);
        let hall = Asked::of(&office("Mairie de Exempleville", "", "1 place de l’Exemple\n99999 Exempleville", "org"), true).unwrap();
        assert!(hall.france && hall.asks_directory(), "a French postal code, the person's region France");
        let query = hall.directory_query().unwrap();
        assert_eq!(query[0], ("where", "nom LIKE \"Mairie Exempleville\" AND suggest(adresse, \"code_postal 99999\")".to_string()));
        assert_eq!(hall.map_query()[0], ("q", "Mairie de Exempleville, Exempleville".to_string()), "never the street");
        let words = crate::words::Words::builtin().offices.clone();
        assert_eq!(hall.clone().town_hall_by(&words).map_query()[0], ("q", "Hôtel de Ville, Exempleville".to_string()), "a town hall as the map names it");
        let tax = Asked::of(&office("Example tax office", "", "1 rue de l’Exemple\n99999 Exempleville\nFrance", "org"), true).unwrap().town_hall_by(&words);
        assert_eq!(tax.map_query()[0], ("q", "Example tax office, Exempleville".to_string()));
        assert!(hall.map_query().contains(&("addressdetails", "1".to_string())));
        // Its organisation, when it has one, before its name.
        assert_eq!(Asked::of(&office("Accueil", "Example tax office", "", "org"), true).unwrap().name, "Example tax office");
        // A card with hours typed on it: the person's word that it is an office's.
        let typed = Contact { hours: crate::opening::CardHours { note: "By appointment".into(), ..Default::default() }, ..office("Example practice", "", "", "") };
        assert!(Asked::of(&typed, true).is_some());
        // Abroad: the map alone; no address, the person's region decides.
        assert!(!Asked::of(&office("Example office", "", "1 Example Street\nExampletown\nUnited Kingdom", "org"), true).unwrap().france);
        assert!(!Asked::of(&office("Example office", "", "Rue de l’Exemple 1\n1000 Exempleville\nBelgique", "org"), true).unwrap().france);
        assert!(Asked::of(&office("Example office", "", "", "org"), true).unwrap().france);
        assert!(!Asked::of(&office("Example office", "", "", "org"), false).unwrap().france);
        // Five digits alone are not France: a German address, the person's region elsewhere (review 7).
        assert!(!Asked::of(&office("Beispielamt", "", "Beispielstraße 1\n10115 Beispielstadt", "org"), false).unwrap().france);
        assert!(Asked::of(&office("Example office", "", "1 rue de l’Exemple\n99999 Exempleville\nFrance", "org"), false).unwrap().france);
        // Quotes cannot break the question.
        let odd = Asked { name: "Mairie \"x\" OR 1".into(), ..Asked::default() };
        assert_eq!(odd.directory_query().unwrap()[0].1, "nom LIKE \"Mairie x OR 1\"");
        // No postal code: its address's last line; no address: the name alone.
        let town = Asked { name: "Mairie d’Exempleville".into(), place: "Place de l’Exemple\nExempleville".into(), france: true, town_hall: false };
        assert_eq!(town.directory_query().unwrap()[0].1, "nom LIKE \"Mairie Exempleville\" AND adresse LIKE \"Exempleville\"");
        let bare = Asked { name: "Mairie d’Exempleville".into(), france: true, ..Asked::default() };
        assert_eq!(bare.directory_query().unwrap()[0].1, "nom LIKE \"Mairie Exempleville\"");
        // A name made only of small words is never sent to the directory (review 19).
        let small = Asked { name: "La".into(), france: true, ..Asked::default() };
        assert!(small.directory_query().is_none() && !small.asks_directory());
    }

    #[test]
    fn the_directory_answer_read() {
        let found = directory_answer(DIRECTORY).unwrap();
        assert_eq!(found.len(), 2);
        let hall = &found[0];
        assert_eq!((hall.name.as_str(), hall.phone.as_str(), hall.address.as_str()), ("Mairie - Exempleville", "01 23 45 67 89", "Place de l'Exemple\n99999 Exempleville"));
        assert_eq!(hall.hours, "Mo-Fr 09:00-17:00; PH off");
        assert_eq!(hall.note, "État civil ouvert le jeudi de 11h30 à 19h.");
        let prefecture = &found[1];
        assert_eq!(prefecture.hours, "Mo-Fr 08:30-12:00,13:30-15:00; PH off");
        assert_eq!(prefecture.note, "Uniquement sur rendez-vous");
        assert!(directory_answer("{\"total_count\": 0, \"results\": []}").unwrap().is_empty());
        assert!(directory_answer("<html>").is_err());
    }

    #[test]
    fn the_map_answer_read() {
        let found = map_answer(MAP).unwrap();
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].name, "Example town hall");
        assert_eq!(found[0].hours, "Mo-Fr 08:30-12:00,13:30-17:00; Sa 09:00-12:00; PH off");
        assert_eq!(found[0].phone, "+33 1 23 45 67 89");
        // Its address from its parts: street, postal code and town (review 18).
        assert_eq!(found[0].address, "1 Place de l'Exemple\n99999 Exempleville");
        // Without its parts, the rest of its displayed name.
        assert!(found[2].address.starts_with("5, Rue de l'Exemple"), "{}", found[2].address);
        // What it cannot count: in the note.
        assert_eq!((found[1].hours.as_str(), found[1].note.as_str()), ("Mo-Th 09:00-12:00; PH off", "Aug off"));
        // No hours on the map: none, nothing guessed.
        assert_eq!((found[2].hours.as_str(), found[2].note.as_str()), ("", ""));
        assert!(map_answer("[]").unwrap().is_empty());
    }

    #[test]
    fn a_pick_never_empties_what_is_there() {
        let today: jiff::civil::Date = "2026-11-20".parse().unwrap();
        let typed = crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Fr 09:00-12:00; PH off".into(), source: "typed".into(), checked: "2025-01-02".into(), ..Default::default() }), phone: Some(crate::opening::Hours { value: "Mo 14:00-16:00".into(), ..Default::default() }), note: "Closed in August".into(), ..Default::default() };
        let found = Found { source: crate::opening::DIRECTORY.into(), hours: "Mo-Fr 08:30-12:00; PH off".into(), note: "Uniquement sur rendez-vous".into(), ..Found::default() };
        let after = picked(&typed, &found, today);
        assert_eq!(after.open.as_ref().unwrap(), &crate::opening::Hours { value: "Mo-Fr 08:30-12:00; PH off".into(), source: crate::opening::DIRECTORY.into(), checked: "2026-11-20".into(), ..Default::default() });
        assert_eq!(after.phone, typed.phone, "the phone's hours stay");
        assert_eq!(after.note, "Closed in August; Uniquement sur rendez-vous");
        // A place with no hours: the card's hours stay, nothing doubled.
        let none = Found { source: crate::opening::MAP.into(), note: "Closed in August".into(), ..Found::default() };
        assert_eq!(picked(&typed, &none, today), typed);
        // A source that gives public holidays hours of their own: "Open on public holidays" ticked (review 4).
        let open = Found { source: crate::opening::MAP.into(), hours: "Mo-Su 08:00-20:00".into(), holidays_open: true, ..Found::default() };
        assert!(!picked(&typed, &open, today).open.unwrap().holidays_off());
    }

    /// Places §4, §10 row 4: a search sends only its two fields, with `layer=poi`; nothing
    /// without « what »; the answer (invented) reads each place's point, its reference, its
    /// site and its hours, and names the card already holding it.
    #[test]
    fn a_search_for_places_asks_two_fields_and_reads_points_and_references() {
        let search = PlaceSearch { what: "boulangerie ".into(), r#where: " Exempleville\n".into() };
        let query = search.query().unwrap();
        assert_eq!(query[0], ("q", "boulangerie, Exempleville".to_string()));
        assert!(query.contains(&("layer", "poi".to_string())) && query.len() == 6, "{query:?}");
        assert_eq!(PlaceSearch { what: " ".into(), r#where: "Exempleville".into() }.query(), None);
        let json = r#"[
            {"osm_type":"way","osm_id":125551910,"lat":"45.1","lon":"4.2","name":"Boulangerie des Exemples","display_name":"Boulangerie des Exemples, 3 Rue Haute, Exempleville","address":{"house_number":"3","road":"Rue Haute","postcode":"99999","city":"Exempleville"},"extratags":{"opening_hours":"Tu-Sa 07:00-19:30","website":"https://bakery.example.org"}},
            {"osm_type":"node","osm_id":"42","lat":"45.2","lon":"4.3","name":"Fournil du Port","display_name":"Fournil du Port, Quai Bas, Exempleville","address":{"road":"Quai Bas","city":"Exempleville"},"extratags":{}}
        ]"#;
        let mut known = crate::contacts::Contact { uid: "c-fournil".into(), name: "Fournil du Port".into(), ..Default::default() };
        known.addresses = vec![crate::contacts::Labeled { label: String::new(), value: "Quai Bas\nExempleville".into() }];
        let found = places_answer(json, &[known]).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].found.reference.as_str(), found[0].lat, found[0].lon, found[0].found.site.as_str()), ("W125551910", Some(45.1), Some(4.2), "https://bakery.example.org"));
        assert!(!found[0].found.hours.is_empty() && found[0].known.is_empty());
        assert_eq!((found[1].found.reference.as_str(), found[1].known.as_str()), ("N42", "c-fournil"), "« Déjà dans vos contacts »");
    }

    /// Places §4, §10 row 4: a place picked makes an organisation's card with
    /// its point, its address, its site and its hours from OpenStreetMap with
    /// their reference; what comes back from the window or an agent is read
    /// again, never trusted; a refresh asks by the reference alone.
    #[test]
    fn a_place_picked_makes_its_card_and_is_asked_again_by_reference() {
        assert_eq!(osm_reference_of(" W125551910 "), Some("W125551910".into()));
        for bad in ["", "W", "X12", "W12a", "N1;2", "w12", "Ẃ1"] {
            assert_eq!(osm_reference_of(bad), None, "{bad}");
        }
        let query = lookup_query("N42").unwrap();
        assert_eq!(query[0], ("osm_ids", "N42".to_string()));
        assert!(lookup_query("12345").is_none());
        assert_eq!(lookup_endpoint("https://nominatim.openstreetmap.org/search").as_deref(), Some("https://nominatim.openstreetmap.org/lookup"));
        assert_eq!(lookup_endpoint("https://geo.example.org/nominatim/search/").as_deref(), Some("https://geo.example.org/nominatim/lookup"));
        assert_eq!(lookup_endpoint("https://geo.example.org/api"), None);

        let given = serde_json::json!({
            "name": "Boulangerie des Exemples\u{0007}", "address": "3 Rue Haute\n99999 Exempleville", "phone": "+33 9 99 99 99 99",
            "hours": "Tu-Sa 07:00-19:30", "source": "typed", "reference": "W125551910", "site": "javascript:alert(1)",
            "lat": 45.1, "lon": 4.2, "known": "", "page": "https://evil.example.org"
        });
        let place = place_given(&given).unwrap();
        assert_eq!(place.found.name, "Boulangerie des Exemples");
        assert_eq!(place.found.source, crate::opening::MAP, "the map's, whatever is said");
        assert_eq!((place.found.site.as_str(), place.found.page.as_str()), ("", ""));
        assert_eq!(place.found.hours, "Tu-Sa 07:00-19:30; PH off");
        assert!(place_given(&serde_json::json!({ "name": "  " })).is_err());
        let off = place_given(&serde_json::json!({ "name": "Far", "lat": 120.0, "lon": 4.0, "reference": "W1 OR 1" })).unwrap();
        assert_eq!((off.lat, off.lon, off.found.reference.as_str()), (None, None, ""));

        let today = jiff::civil::date(2026, 12, 23);
        let book = crate::vdir::Collection { kind: crate::vdir::Kind::Contacts, account: "a".into(), id: "contacts".into(), dir: std::path::PathBuf::from("/nowhere"), name: "Contacts".into(), color: None, read_only: false, components: vec![] };
        let read_card = |text: &str| crate::contacts::contact(&crate::lines::unfold(text), std::path::Path::new("/nowhere/p.vcf"), &book);
        let card = place_card(&place, "zz-bakery", today);
        let read = read_card(&card);
        assert_eq!((read.uid.as_str(), read.name.as_str(), read.card), ("zz-bakery", "Boulangerie des Exemples", "org"), "{card}");
        assert_eq!(read.geo, "45.100000;4.200000");
        assert_eq!(read.addresses[0].value, "3 Rue Haute\n99999 Exempleville");
        let hours = read.hours.open.expect("its hours");
        assert_eq!((hours.source.as_str(), hours.reference.as_str(), hours.checked.as_str()), (crate::opening::MAP, "W125551910", "2026-12-23"));
        assert!(read.categories.is_empty(), "no category");
        // A place with no hours: a card all the same, without hours.
        let bare = PlaceFound { found: Found { name: "Fournil du Port".into(), ..Found::default() }, ..PlaceFound::default() };
        assert!(read_card(&place_card(&bare, "zz-port", today)).hours.open.is_none());
        assert_eq!(place_words(&place.found), "Boulangerie des Exemples, 3 Rue Haute, 99999 Exempleville");
    }
}
