// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Contacts on a map: where each postal address is, from the places your
//! devices placed (`sioul_core::places`, shared with the settings); placing
//! the others, once you allow it, one address a second, on a thread, the map
//! told as they come. The maps draw their tiles from this device's own relay
//! (sioul-sync's `tiles`), which asks the tile server set through Sioul's
//! HTTP door: Qt's map never reaches the network itself.

use crate::backend::{QtThread, Shared, json, load_config, tell, tr};
use crate::work::loaded;
use serde::Serialize;
use sioul_core::places::{Place, Places};
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[derive(Serialize)]
struct Pin {
    key: String,
    name: String,
    address: String,
    lat: f64,
    lon: f64,
}

#[derive(Serialize)]
struct MapView {
    /// Addresses may be placed (you allowed it).
    allowed: bool,
    /// Where the map asks its tiles: this device's relay (`tiles`), "" until it runs.
    tiles: String,
    pins: Vec<Pin>,
    /// Addresses not placed yet.
    waiting: usize,
    /// Placing is under way.
    locating: bool,
    /// Why no address is placed now, in a sentence: the map's search service
    /// set to None, or refused today (`geocode::stopped_now`); "" otherwise.
    stopped: String,
}

/// The tile server set (Contacts ⚙, `[map] tiles`), as the relay asks it: its template with
/// `{z}`, `{x}` and `{y}`, or its address before them; OpenStreetMap's by default.
pub(crate) fn tiles_set() -> String {
    let configured = load_config().map.tiles.unwrap_or_default();
    let configured = configured.trim();
    if configured.split("{z}").next().unwrap_or("").trim().is_empty() { "https://tile.openstreetmap.org/".to_string() } else { configured.to_string() }
}

/// Where the maps ask their tiles: this device's relay, `http://127.0.0.1:<port>/<token>/`;
/// "" until it runs (`start_relay`), when no map is drawn: never a request of Qt's own.
pub(crate) fn tiles(shared: &Shared) -> String {
    shared.tiles.get().map(|relay| relay.address().to_string()).unwrap_or_default()
}

/// The maps' relay started once, on a thread of its own, at the window's start: it reads the
/// tile server set at each tile (a server changed in the settings is followed at once), none
/// in a demo; the open maps told once it runs (`places_changed`).
pub(crate) fn start_relay(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("map-tiles", move || {
        if shared.tiles.get().is_some() {
            return;
        }
        match sioul_sync::tiles::start(|| if crate::backend::offline() { String::new() } else { tiles_set() }) {
            Ok(relay) => {
                if shared.tiles.set(relay).is_ok() {
                    let _ = qt.queue(|mut sioul| sioul.as_mut().places_changed());
                }
            }
            Err(e) => eprintln!("sioul: the map's tiles: no relay on this device: {e}"),
        }
    });
}

/// Every contact with a postal address placed, and how many are not yet.
pub(crate) fn view(shared: &Shared) -> String {
    let loaded = loaded(shared);
    let places = Places::load_here();
    let mut pins = Vec::new();
    let mut waiting = 0;
    for contact in &loaded.contacts {
        for address in contact.addresses.iter().filter(|a| !a.value.trim().is_empty()) {
            match places.get(&address.value) {
                Some(Place { lat, lon }) => pins.push(Pin { key: contact.key.clone(), name: contact.name.clone(), address: address.value.clone(), lat, lon }),
                None if !places.asked(&address.value) => waiting += 1,
                None => {}
            }
        }
    }
    let allowed = load_config().map.geocode;
    let stopped = if allowed && waiting > 0 { sioul_sync::geocode::stopped_now().map(|e| e.sentence(tr(), "OpenStreetMap")).unwrap_or_default() } else { String::new() };
    json(&MapView { allowed, tiles: tiles(shared), pins, waiting, locating: shared.locating.load(Ordering::Relaxed), stopped })
}

/// Where a contact lives: its card's own point (`geo`, its `GEO`: "48.85;2.35") for its first
/// address, at once, its address sent to no search, else the first of `addresses` placed,
/// {"address", "lat", "lon", "tiles", "map"} (`tiles`: this device's relay, which the card's map
/// draws from as the Map tab does, "" until it runs; `map`: whether the card draws its map, which asks the tile
/// server for the tiles around the point: for a card's own point only when maps are allowed,
/// `[map] geocode`; the point still gives « Itinéraire » its way), else
/// "null"; the places' file and the settings read once. Asked off the window's thread
/// (`ask("contact-place")`, ContactBlock.qml).
pub(crate) fn first_placed(shared: &Shared, geo: &str, addresses: &[String]) -> String {
    if addresses.iter().all(|a| a.trim().is_empty()) {
        return "null".to_string();
    }
    let tiles = tiles(shared);
    own_point(geo, addresses, &tiles, load_config().map.geocode).unwrap_or_else(|| first_placed_in(&Places::load_here(), addresses, &tiles))
}

/// A card's own point for its first address (`first_placed`), its map drawn when `map`; none
/// without one that reads.
fn own_point(geo: &str, addresses: &[String], tiles: &str, map: bool) -> Option<String> {
    let (lat, lon) = sioul_core::contacts::geo_of_value(geo)?;
    let address = addresses.iter().find(|a| !a.trim().is_empty())?;
    Some(serde_json::json!({ "address": address, "lat": lat, "lon": lon, "tiles": tiles, "map": map }).to_string())
}

/// `first_placed` among `places` (placed by a search you allowed, or a place you chose), its
/// map drawn from `tiles`.
fn first_placed_in(places: &Places, addresses: &[String], tiles: &str) -> String {
    addresses
        .iter()
        .filter(|a| !a.trim().is_empty())
        .find_map(|a| places.get(a).map(|p| serde_json::json!({ "address": a, "lat": p.lat, "lon": p.lon, "tiles": tiles, "map": true })))
        .map_or_else(|| "null".to_string(), |v| v.to_string())
}

/// Places the addresses not asked yet, when you allowed it: one a second, on a
/// thread; the map is told every few, and at the end. Nothing starts while
/// the map's search service is set to None or refused today (`map.search`,
/// `geocode::stopped_now`: the map says why); a refusal met on the way is
/// said once, and what is left waits.
pub(crate) fn locate(qt: &QtThread, shared: &Arc<Shared>) {
    if !load_config().map.geocode || crate::backend::offline() || sioul_sync::geocode::stopped_now().is_some() || shared.locating.swap(true, Ordering::Relaxed) {
        return;
    }
    let loaded = loaded(shared);
    let mut addresses: Vec<String> = loaded.contacts.iter().flat_map(|c| c.addresses.iter().map(|a| a.value.clone())).filter(|a| !a.trim().is_empty()).collect();
    addresses.sort();
    addresses.dedup();
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    let changed = |qt: &QtThread| {
        let _ = qt.queue(|mut sioul| sioul.as_mut().places_changed());
    };
    changed(&qt);
    crate::spawn_named("map", move || {
        let language = tr().text("qt-locale", None).replace('_', "-");
        let mut asked = 0;
        for address in addresses {
            // Read again for each: another device's exchange may have placed it meanwhile.
            if Places::load_here().asked(&address) {
                continue;
            }
            if asked > 0 {
                std::thread::sleep(sioul_sync::geocode::PAUSE);
            }
            asked += 1;
            match sioul_sync::geocode::locate(&address, &language, crate::eventplace::service()) {
                Ok(place) => {
                    if let Err(e) = Places::change_here(|places| places.set(&address, place)) {
                        tell(&qt, &shared, e);
                        break;
                    }
                }
                // The network or the service is away: what is left waits for the next time.
                Err(e) => {
                    tell(&qt, &shared, e.sentence(tr(), "OpenStreetMap"));
                    break;
                }
            }
            if asked % 5 == 0 {
                changed(&qt);
            }
        }
        shared.locating.store(false, Ordering::Relaxed);
        changed(&qt);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A contact's place for its card (`ask("contact-place")`): the first of its addresses the
    /// map placed, with that address and the tile server set; none placed, or none given, null
    /// (an answer, so that the card's `Asked` takes it).
    #[test]
    fn a_contact_s_place_is_its_first_address_placed() {
        let mut places = Places::default();
        places.set("2 rue de l'Exemple\n99999 Exempleville", Some(Place { lat: 45.5, lon: 4.5 }));
        let addresses = ["".to_string(), "1 rue Inconnue".to_string(), "2 rue de l'Exemple\n99999 Exempleville".to_string()];
        let found: serde_json::Value = serde_json::from_str(&first_placed_in(&places, &addresses, "https://tiles.example.org/")).unwrap();
        assert_eq!((found["address"].as_str(), found["lat"].as_f64(), found["lon"].as_f64()), (Some(addresses[2].as_str()), Some(45.5), Some(4.5)));
        assert_eq!(found["tiles"].as_str(), Some("https://tiles.example.org/"), "the card's map draws from the tile server set");
        assert_eq!(first_placed_in(&places, &addresses[..2], "https://tiles.example.org/"), "null");
        assert_eq!(first_placed(&Shared::default(), "", &[]), "null", "nothing given: nothing read");
        assert_eq!(first_placed(&Shared::default(), "45.5000001;4.5000001", &["  ".to_string()]), "null");
        assert_eq!(found["map"].as_bool(), Some(true), "a place kept draws its map");
    }

    /// An address another device placed, its place written in the state folder as the sharing
    /// writes it (each address a table of its own), is drawn on this device's card with no
    /// search; the cache folder's copy from before is read beside it.
    #[test]
    fn a_card_s_address_another_device_placed_is_drawn_here() {
        let _files = crate::health::health_files_held();
        sioul_core::config::stand_ins_only();
        let (path, former) = (Places::default_path(), Places::former_path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "missed = [\"Nowhere at all\"]\n\n[found.\"4 rue de l'Exemple, 99999 Exempleville\"]\nlat = 45.5\nlon = 4.5\n").unwrap();
        let _ = std::fs::remove_file(&former);
        let found: serde_json::Value = serde_json::from_str(&first_placed(&Shared::default(), "", &["4 rue de l'Exemple\n99999 Exempleville".to_string()])).unwrap();
        assert_eq!((found["lat"].as_f64(), found["lon"].as_f64(), found["map"].as_bool()), (Some(45.5), Some(4.5), Some(true)));
        assert_eq!(first_placed(&Shared::default(), "", &["Nowhere at all".to_string()]), "null", "missed: no point");
        let mut before = Places::default();
        before.set("5 rue de l'Exemple, 99999 Exempleville", Some(Place { lat: 44.5, lon: 3.5 }));
        before.save(&former).unwrap();
        let found: serde_json::Value = serde_json::from_str(&first_placed(&Shared::default(), "", &["5 rue de l'Exemple, 99999 Exempleville".to_string()])).unwrap();
        assert_eq!(found["lat"].as_f64(), Some(44.5), "the cache's place from before");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&former);
    }

    /// The maps draw from this device's relay, never from the server set: no address before
    /// it runs (no map drawn, nothing asked by Qt itself), the loopback's once it does (a card's
    /// place; the Map tab's view reads the same `tiles`); the server set is what the relay asks.
    #[test]
    fn the_map_draws_from_the_relay_never_from_the_server_set() {
        let _files = crate::health::health_files_held();
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        assert_eq!(tiles(&shared), "", "no relay yet: no address");
        let card = |shared: &Shared| serde_json::from_str::<serde_json::Value>(&first_placed(shared, "45.5000001;4.5000001", &["Rue de l'Exemple, 99999 Exempleville".to_string()])).unwrap();
        assert_eq!(card(&shared)["tiles"].as_str(), Some(""));
        let _ = shared.tiles.set(sioul_sync::tiles::start(String::new).unwrap());
        let relay = tiles(&shared);
        assert!(relay.starts_with("http://127.0.0.1:") && relay.ends_with('/'), "{relay}");
        assert_eq!(card(&shared)["tiles"].as_str(), Some(relay.as_str()), "a card's map draws from the relay");
        assert!(tiles_set().starts_with("https://"), "the server set, OpenStreetMap's unless another is set: {}", tiles_set());
        let sources = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml/ContactBlock.qml")).unwrap() + &std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml/ContactMap.qml")).unwrap();
        assert!(!sources.contains("\"https://tile.openstreetmap.org/\""), "no map asks OpenStreetMap's tile server itself");
    }

    /// A card's own point (`GEO`) places its first address at once, its address sent to no
    /// search and no place of this device's list read; its map drawn only when maps are allowed
    /// (the tiles around it are asked of the tile server); a point that does
    /// not read is no point.
    #[test]
    fn a_card_s_own_point_places_its_address_at_once() {
        let addresses = ["".to_string(), "Rue de l'Exemple, 99999 Exempleville".to_string()];
        let found: serde_json::Value = serde_json::from_str(&own_point("45.5000001;4.5000001", &addresses, "https://tiles.example.org/", true).unwrap()).unwrap();
        assert_eq!((found["address"].as_str(), found["lat"].as_f64(), found["lon"].as_f64()), (Some(addresses[1].as_str()), Some(45.5000001), Some(4.5000001)));
        assert_eq!((found["tiles"].as_str(), found["map"].as_bool()), (Some("https://tiles.example.org/"), Some(true)));
        let unmapped: serde_json::Value = serde_json::from_str(&own_point("45.5000001;4.5000001", &addresses, "", false).unwrap()).unwrap();
        assert_eq!((unmapped["lat"].as_f64(), unmapped["map"].as_bool()), (Some(45.5000001), Some(false)), "maps not allowed: the point for the way there, no map");
        assert!(own_point("geo:45.5000001,4.5000001", &addresses, "", true).is_some(), "vCard 4.0's form");
        for none in ["", "north", "91;2", "48.7"] {
            assert!(own_point(none, &addresses, "", true).is_none(), "{none:?}");
        }
        assert!(own_point("45.5000001;4.5000001", &["".to_string()], "", true).is_none(), "no address to place");
    }
}
