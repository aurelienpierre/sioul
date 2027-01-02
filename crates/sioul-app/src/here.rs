// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Where the person is, for the window (docs/tasks.md, "Where a task can be
//! done"): what they say of it on Now, what a phone reads of it while Sioul
//! shows, and the networks and the points of their own places, said on their
//! page (PlaceSigns.qml).
//!
//! A network's name and a position are read only when one of their places is
//! recognised by one, compared on the device (`whereabouts::look`), and
//! dropped: never in a log, an error, nor anything sent. Nothing here runs on
//! the window's thread: each read waits for the system, each write for a file.

use crate::backend::{QtThread, Shared, load_config, tr};
use serde_json::{Value, json};
use sioul_core::persons::{self, Person, Persons};
use sioul_core::whereabouts::{Book, File, Hours, Position, label_said, look};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// At the window's minute, and when a phone comes back to Sioul: a phone looks where it is, then Now
/// and the day's plan follow if the place changed (`work::place_moved`). A computer's look is made
/// by the system's reading thread (`devices::where_here`). On a thread of its own, one at a time: a
/// position may take ten seconds.
pub(crate) fn follow(qt: &QtThread, shared: &Arc<Shared>) {
    static LOOKING: AtomicBool = AtomicBool::new(false);
    if LOOKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("where", move || {
        if looks(cfg!(target_os = "android"), crate::backend::AWAY.load(Ordering::SeqCst)) {
            phone_looks();
        }
        LOOKING.store(false, Ordering::SeqCst);
        crate::work::place_moved(&qt, &shared);
    });
}

/// Whether this device looks here: a phone, while Sioul is on its screen alone.
fn looks(phone: bool, away: bool) -> bool {
    phone && !away
}

/// What this phone sees of where it is, written for every device. Places that cannot be read say
/// nothing: what was seen stays as it was.
fn phone_looks() {
    let Ok(persons) = Persons::read(&Persons::default_path()) else { return };
    let book = Book::of(&persons.me);
    let now = sioul_core::zone::now().timestamp().as_second();
    if look_by(&File::default_path(), &book, &sioul_core::everywhere::own_id(), || crate::steps::java("where-network", "{}"), || crate::steps::java("where-position", "{}"), now).is_err() {
        eprintln!("sioul: where this phone is could not be written");
    }
}

/// `whereabouts::look` by what Android answers: the network's name asked only when a place has one,
/// the position only when a place has a point and the network said no place. Without the permission
/// Android answers nothing, and the sight is none.
fn look_by(path: &Path, book: &Book, id: &str, network: impl FnOnce() -> Value, position: impl FnOnce() -> Value, now: i64) -> Result<bool, String> {
    let name = if book.has_networks() { network_of(&network()) } else { None };
    let known = name.as_deref().is_some_and(|name| book.by_network(name).is_some());
    let position = if !known && book.has_points() { position_of(&position()) } else { None };
    look(path, book, id, || name, position, now)
}

/// The network's name in Android's answer; None when it has none to give.
fn network_of(said: &Value) -> Option<String> {
    said["name"].as_str().filter(|name| !name.is_empty()).map(str::to_string)
}

/// The position in Android's answer; None when it has none to give.
fn position_of(said: &Value) -> Option<Position> {
    Some(Position { latitude: said["latitude"].as_f64()?, longitude: said["longitude"].as_f64()?, accuracy: said["accuracy"].as_f64()?, age: said["age"].as_i64()? })
}

/// « I am here » on Now, off the window's thread: `place`, one of the person's places' ids or
/// `AWAY`, until their hours under way end; "" takes back what they said. Told when it could not be
/// written.
pub(crate) fn say(qt: &QtThread, shared: &Arc<Shared>, place: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    shared.clone().form_writes.put(
        "formwrites",
        Box::new(move || {
            let said = Persons::read(&Persons::default_path()).and_then(|persons| say_in(&File::default_path(), &Book::of(&persons.me), &Hours::of(&load_config()), &place, &sioul_core::zone::now()));
            if said.is_err() {
                crate::backend::tell(&qt, &shared, tr().text("where-not-said", None));
            }
            crate::work::place_moved(&qt, &shared);
        }),
    );
}

/// `say`, in the file at `path`. A place no longer declared says nothing.
fn say_in(path: &Path, book: &Book, hours: &Hours, place: &str, now: &jiff::Zoned) -> Result<bool, String> {
    let at = if place.is_empty() { None } else { Some(book.resolve_or_away(place).ok_or_else(String::new)?.to_string()) };
    File::change_in(path, |file| file.say(at.as_deref(), hours.until(now), now.timestamp().as_second()))
}

/// The person's places with what each is recognised by, for their page: `{places: [{id, name,
/// networks, point}], phone, allowed}`, `allowed` whether Android lets Sioul read them; null
/// without a place.
pub(crate) fn signs(me: &Person) -> Value {
    signs_with(me, cfg!(target_os = "android"), || crate::steps::java("where-state", "{}"))
}

fn signs_with(me: &Person, phone: bool, state: impl FnOnce() -> Value) -> Value {
    let mut places: Vec<(&String, &persons::Place)> = me.places.iter().filter(|(_, p)| !p.says_nothing()).collect();
    if places.is_empty() {
        return Value::Null;
    }
    places.sort_by_key(|(id, p)| (p.order, id.as_str()));
    let name = |p: &persons::Place| if p.label.trim().is_empty() { p.name.trim().to_string() } else { label_said(&p.label, tr()) };
    json!({
        "places": places.iter().map(|(id, p)| json!({ "id": id, "name": name(p), "networks": p.networks, "point": p.latitude.is_some() && p.longitude.is_some() })).collect::<Vec<_>>(),
        "phone": phone,
        "allowed": !phone || state()["precise"].as_bool().unwrap_or(false),
    })
}

/// An act of PlaceSigns.qml, by the forms' thread (`persons::act_off`): "place-network" {place}, the
/// network this device is on given to that place; "place-network-off" {place, network}; "place-point"
/// {place}, a phone's position kept as that place's; "place-point-off" {place}; "place-allow",
/// Android's question, "place-allow-page", its page for Sioul. What went wrong, "" for nothing.
pub(crate) fn act(act: &str, place: &str, network: &str) -> String {
    let path = Persons::default_path();
    let refused = |id: &str| tr().text(id, None);
    match act {
        "place-network" => match network_here() {
            Some(name) => changed(persons::change(&path, |p| give_network(&mut p.me, place, &name))),
            None => refused(if cfg!(target_os = "android") { "place-network-none-phone" } else { "place-network-none" }),
        },
        "place-network-off" => changed(persons::change(&path, |p| take_network(&mut p.me, place, network))),
        "place-point" => match position_of(&crate::steps::java("where-position", "{\"fresh\":true}")) {
            Some(at) => match persons::change(&path, |p| give_point(&mut p.me, place, at)) {
                Ok(false) => refused("place-point-rough"),
                done => changed(done),
            },
            None => refused("place-point-none"),
        },
        "place-point-off" => changed(persons::change(&path, |p| take_point(&mut p.me, place))),
        "place-allow" | "place-allow-page" => {
            crate::steps::java(if act == "place-allow" { "where-ask" } else { "where-page" }, "{}");
            String::new()
        }
        _ => refused("task-save-failed-unknown"),
    }
}

/// What a change of the store answers: "" once made, or why not; a place gone meanwhile changes nothing.
fn changed(done: Result<bool, String>) -> String {
    done.err().unwrap_or_default()
}

/// The name of the network this device is on, asked now: by the person's press alone.
fn network_here() -> Option<String> {
    // Never the system of whoever runs the tests.
    if cfg!(test) {
        None
    } else if cfg!(target_os = "android") {
        network_of(&crate::steps::java("where-network", "{}"))
    } else {
        sioul_sync::network::name_now()
    }
}

/// `name` given to the place `id`, and taken from any other: a network two places share says neither.
fn give_network(me: &mut Person, id: &str, name: &str) -> bool {
    if !me.places.contains_key(id) {
        return false;
    }
    for (other, place) in &mut me.places {
        if other == id {
            place.networks = persons::networks_tidy(place.networks.drain(..).chain([name.to_string()]));
        } else if place.networks.iter().any(|n| n == name) {
            place.networks.retain(|n| n != name);
        }
    }
    true
}

fn take_network(me: &mut Person, id: &str, name: &str) -> bool {
    me.places.get_mut(id).is_some_and(|place| {
        let had = place.networks.len();
        place.networks.retain(|n| n != name);
        place.networks.len() != had
    })
}

/// A phone's position kept as the place's point; false when it is rougher than the place is wide, or old.
fn give_point(me: &mut Person, id: &str, at: Position) -> bool {
    let Some(place) = me.places.get_mut(id) else { return false };
    let wide = place.radius.unwrap_or(f64::from(sioul_core::whereabouts::RADIUS));
    if !(0..=60).contains(&at.age) || !(0.0..=wide).contains(&at.accuracy) {
        return false;
    }
    (place.latitude, place.longitude) = (Some(at.latitude), Some(at.longitude));
    true
}

fn take_point(me: &mut Person, id: &str) -> bool {
    me.places.get_mut(id).is_some_and(|place| {
        let had = place.latitude.is_some() || place.longitude.is_some();
        (place.latitude, place.longitude) = (None, None);
        had
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::whereabouts::AWAY;
    use sioul_core::persons::Place;

    fn me() -> Person {
        let home = Place { label: "home".into(), city: "Ville".into(), networks: vec!["Demo-Home".into()], ..Place::default() };
        let shed = Place { label: "Atelier".into(), city: "Ville".into(), latitude: Some(10.0), longitude: Some(20.0), order: 1, ..Place::default() };
        Person { places: [("h".to_string(), home), ("a".to_string(), shed)].into(), ..Person::default() }
    }

    fn file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-here-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::files::create_dir_all(&dir).unwrap();
        dir.join("where.toml")
    }

    /// A phone asks Android for no more than what its places need: no name without a network, no
    /// position once the network said the place, nothing at all without a sign; refused, nothing is
    /// seen and nothing breaks.
    #[test]
    fn a_phone_reads_only_what_its_places_need() {
        assert!(looks(true, false) && !looks(true, true) && !looks(false, false), "a phone, on its screen alone");
        let never = || -> Value { panic!("asked for nothing") };
        let path = file("needs");
        let network = || json!({ "name": "Demo-Home" });
        let at = || json!({ "latitude": 10.0, "longitude": 20.0, "accuracy": 20.0, "age": 3 });
        let book = Book::of(&me());
        look_by(&path, &book, "phone", network, never, 1_000).unwrap();
        assert_eq!(File::load(&path).seen["phone"].place, "me/h", "by its network: no position asked");
        look_by(&path, &book, "phone", || json!({}), at, 2_000).unwrap();
        assert_eq!(File::load(&path).seen["phone"].place, "me/a", "by its position");
        // Refused, or off: Android answers nothing.
        let refused = file("refused");
        assert_eq!(look_by(&refused, &book, "phone", || Value::Null, || Value::Null, 1_000), Ok(false));
        // A home's address alone: neither is asked.
        let mut plain = me();
        plain.places.remove("a");
        plain.places.get_mut("h").unwrap().networks.clear();
        assert_eq!(look_by(&refused, &Book::of(&plain), "phone", never, never, 1_000), Ok(false));
        // No point: the network alone is asked, though it is a neighbour's.
        plain.places.get_mut("h").unwrap().networks = vec!["Demo-Home".into()];
        look_by(&refused, &Book::of(&plain), "phone", || json!({ "name": "Demo-Other" }), never, 1_000).unwrap();
        for path in [path, refused] {
            let _ = std::fs::remove_dir_all(path.parent().unwrap());
        }
    }

    /// Said on Now: kept until the hours under way end, taken back, and a place no longer declared
    /// writes nothing.
    #[test]
    fn a_place_said_is_kept_and_taken_back() {
        let path = file("said");
        let (book, hours) = (Book::of(&me()), Hours::default());
        let now: jiff::Zoned = "2026-10-05T10:00[Europe/Paris]".parse().unwrap();
        say_in(&path, &book, &hours, "me/h", &now).unwrap();
        let said = File::load(&path).said.unwrap();
        assert_eq!((said.place.as_str(), said.until), ("me/h", hours.until(&now)));
        say_in(&path, &book, &hours, AWAY, &now).unwrap();
        assert_eq!(File::load(&path).said.unwrap().place, AWAY);
        assert!(say_in(&path, &book, &hours, "me/gone", &now).is_err());
        assert_eq!(File::load(&path).said.unwrap().place, AWAY, "nothing written over it");
        say_in(&path, &book, &hours, "", &now).unwrap();
        assert_eq!(File::load(&path).said, None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// The network of this device given to a place leaves the other that had it; a point is kept
    /// only when it is finer than the place; each comes off alone.
    #[test]
    fn a_place_is_given_its_network_and_its_point() {
        let mut me = me();
        assert!(give_network(&mut me, "a", "Demo-Home"));
        assert_eq!((me.places["a"].networks.clone(), me.places["h"].networks.len()), (vec!["Demo-Home".to_string()], 0));
        assert!(!give_network(&mut me, "gone", "Demo-Home") && me.places["a"].networks.len() == 1);
        assert!(take_network(&mut me, "a", "Demo-Home") && !take_network(&mut me, "a", "Demo-Home"));
        let at = |accuracy: f64, age: i64| Position { latitude: 1.0, longitude: 2.0, accuracy, age };
        for rough in [at(900.0, 0), at(f64::NAN, 0), at(10.0, 500)] {
            assert!(!give_point(&mut me, "h", rough) && me.places["h"].latitude.is_none());
        }
        assert!(give_point(&mut me, "h", at(20.0, 2)) && me.places["h"].longitude == Some(2.0));
        assert!(take_point(&mut me, "h") && me.places["h"].latitude.is_none());
    }

    /// The page's list: each place by its name, in order, with its signs; Android asked only on a
    /// phone; nothing for who declared no place.
    #[test]
    fn the_page_lists_each_place_s_signs() {
        let shown = signs_with(&me(), false, || panic!("no Android here"));
        assert_eq!((shown["places"][0]["id"].as_str(), shown["places"][0]["networks"][0].as_str(), shown["places"][0]["point"].as_bool()), (Some("h"), Some("Demo-Home"), Some(false)));
        assert_eq!((shown["places"][1]["name"].as_str(), shown["places"][1]["point"].as_bool(), shown["allowed"].as_bool()), (Some("Atelier"), Some(true), Some(true)));
        assert_eq!(signs_with(&me(), true, || Value::Null)["allowed"], json!(false), "no answer: not allowed");
        assert!(signs_with(&Person::default(), true, || panic!("nothing to read")).is_null());
    }
}
