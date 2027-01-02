// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's places and where they are, through MCP (docs/mcp.md, "Where the person is"): a
//! place's networks, point and radius read and written, where the person is read in `now` and said
//! through `place_now`, a range's usual place, a task done with a computer; and the switch that
//! keeps the signs and the whereabouts from agents, nothing of them then read, written or lost.

use super::super::protocol::Server;
use super::{call, home, home_lock, persons_lock, server, text, write_config_with};
use serde_json::{Value, json};
use sioul_core::persons::Persons;
use sioul_core::whereabouts::File;

const ME: &str = "sioul:person/me";

/// A server whose person opened where they are to agents: closed until then.
fn open() -> Server {
    let home = home();
    let path = home.root.join("config/sioul/whereabouts-open.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "mcp.whereabouts", "true");
    Server::new(&path, "en")
}

/// The person's list as it was, and nobody said to be anywhere, once the test ends.
struct Back(Vec<u8>);

impl Back {
    fn keep() -> Back {
        let _ = std::fs::remove_file(File::default_path());
        Back(std::fs::read(Persons::default_path()).unwrap())
    }
}

impl Drop for Back {
    fn drop(&mut self) {
        let _ = std::fs::write(Persons::default_path(), &self.0);
        let _ = std::fs::remove_file(File::default_path());
    }
}

fn two_places(server: &mut Server) -> Value {
    let set = call(server, "update_profile", json!({ "person": ME, "places": [
        { "label": "home", "lines": ["1 rue de l'Exemple"], "postcode": "75011", "city": "Exempleville", "country": "FR", "latitude": 10.0, "longitude": 20.0, "radius": 200, "networks": ["Example-Home", "Example-Home", "Example-Attic"] },
        { "label": "work", "networks": ["Example-Office"] },
    ] }));
    assert_eq!(set["isError"], false, "{set}");
    set["structuredContent"]["person"]["places"].clone()
}

/// A place's signs are read and written; left out they stay, emptied they go; a place known by its
/// network alone is a place.
#[test]
fn a_place_s_signs_are_read_and_written() {
    let _home = home_lock();
    let _ = home();
    let _persons = persons_lock();
    let _back = Back::keep();
    let mut server = open();
    let places = two_places(&mut server);
    assert_eq!((places[0]["networks"].clone(), places[0]["radius"].as_f64(), places[0]["latitude"].as_f64()), (json!(["Example-Attic", "Example-Home"]), Some(200.0), Some(10.0)), "{places}");
    assert_eq!(places[1]["networks"], json!(["Example-Office"]), "{places}");
    let id = places[0]["id"].as_str().unwrap().to_string();
    // Given back as they read: nothing changes, by the list and by every field.
    let read = call(&mut server, "profile", json!({ "person": ME }));
    let fields = read["structuredContent"]["persons"][0]["fields"]["places"].clone();
    assert_eq!(fields[&id]["networks"], json!(["Example-Attic", "Example-Home"]), "{fields}");
    let same = call(&mut server, "update_profile", json!({ "person": ME, "fields": { "places": fields } }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // By its id, its signs not said: kept. Its networks emptied: gone, its point kept.
    let named = call(&mut server, "update_profile", json!({ "person": ME, "places": [{ "id": id, "label": "home", "name": "The house", "lines": ["1 rue de l'Exemple"], "postcode": "75011", "city": "Exempleville", "country": "FR" }, { "label": "work" , "id": places[1]["id"] }] }));
    let after = &named["structuredContent"]["person"]["places"];
    assert_eq!((after[0]["name"].as_str(), after[0]["networks"].as_array().map(Vec::len), after[0]["latitude"].as_f64(), after[1]["networks"].clone()), (Some("The house"), Some(2), Some(10.0), json!(["Example-Office"])), "{named}");
    let emptied = call(&mut server, "update_profile", json!({ "person": ME, "fields": { "places": { id.clone(): { "networks": [] } } } }));
    assert_eq!(emptied["isError"], false, "{emptied}");
    let me = Persons::load(&Persons::default_path()).me();
    assert_eq!((me.places[&id].networks.len(), me.places[&id].latitude, me.places.len()), (0, Some(10.0), 2), "{emptied}");
    // What does not read is refused whole.
    for (place, why) in [
        (json!({ "label": "home", "city": "X", "latitude": 10.0 }), "come together"),
        (json!({ "label": "home", "city": "X", "radius": 2 }), "in metres"),
        (json!({ "label": "home", "city": "X", "networks": "Example" }), "a list of texts"),
        (json!({ "id": "zz", "label": "home", "city": "X" }), "No place has the id"),
        (json!({ "label": "home" }), "a network or a point"),
    ] {
        let refused = call(&mut server, "update_profile", json!({ "person": ME, "places": [place.clone()] }));
        assert!(refused["isError"] == true && text(&refused).contains(why), "{place}: {refused}");
    }
    assert_eq!(Persons::load(&Persons::default_path()).me().places, me.places, "nothing written for a refusal");
}

/// Where the person is: said at their word alone, one of their places or none, given back; `now`
/// gives its name and how it is known, never what it was known by.
#[test]
fn the_person_says_where_they_are_through_an_agent() {
    let _home = home_lock();
    let _ = home();
    let _persons = persons_lock();
    let _back = Back::keep();
    let mut server = open();
    let places = two_places(&mut server);
    let home_id = format!("me/{}", places[0]["id"].as_str().unwrap());
    let refused = call(&mut server, "place_now", json!({ "place": "home", "person_asked": false }));
    assert!(refused["isError"] == true && text(&refused).contains("theirs to say"), "{refused}");
    let nowhere = call(&mut server, "place_now", json!({ "place": "the moon", "person_asked": true }));
    assert!(nowhere["isError"] == true && text(&nowhere).contains("none of the person's places"), "{nowhere}");
    assert!(!File::default_path().exists(), "nothing written for a refusal");
    let before = sioul_core::agentwrites::since(0).0.len();
    let said = call(&mut server, "place_now", json!({ "place": "home", "person_asked": true }));
    assert_eq!(said["isError"], false, "{said}");
    let now = call(&mut server, "now", json!({}));
    let at = &now["structuredContent"]["where"];
    assert_eq!((at["place"].as_str(), at["how"].as_str()), (Some(home_id.as_str()), Some("said")), "{at}");
    assert!(text(&now).contains("Where the person is: "), "{}", text(&now));
    for private in ["Example-Home", "latitude", "20.0"] {
        assert!(!now.to_string().contains(private), "{private}: {now}");
    }
    // Said in the window, naming no place: these lines are kept a month.
    let lines = sioul_core::agentwrites::since(0).0;
    assert_eq!(lines.len(), before + 1, "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.line.contains("where you are")).filter(|l| l.line.contains("home") || !l.files.is_empty()).count(), 0, "{lines:?}");
    let away = call(&mut server, "place_now", json!({ "place": "away", "person_asked": true }));
    assert_eq!(away["structuredContent"]["where"]["place"], "away", "{away}");
    let back = call(&mut server, "place_now", json!({ "place": "unsaid", "person_asked": true }));
    assert_ne!(back["structuredContent"]["where"]["how"], "said", "{back}");
    // The agents' log says that it was called, never with which place.
    let month = jiff::Zoned::now().strftime("%Y-%m").to_string();
    let log = std::fs::read_to_string(home().root.join(format!("state/sioul/mcp/{month}.jsonl"))).unwrap();
    let calls: Vec<&str> = log.lines().filter(|l| l.contains("\"tool\":\"place_now\"")).collect();
    assert!(calls.len() >= 5 && calls.iter().all(|l| !l.contains("home") && !l.contains("moon") && !l.contains("away")), "{calls:?}");
}

/// The switch unsaid: nothing says where the person is, nor what recognises their places; an agent
/// that changes an address neither reads nor loses them.
#[test]
fn the_switch_keeps_where_the_person_is_from_agents() {
    let _home = home_lock();
    let _ = home();
    let _persons = persons_lock();
    let _back = Back::keep();
    let mut open = open();
    two_places(&mut open);
    let said = call(&mut open, "place_now", json!({ "place": "home", "person_asked": true }));
    assert_eq!(said["isError"], false, "{said}");
    let was = Persons::load(&Persons::default_path()).me().places;
    let mut server = server();
    let now = call(&mut server, "now", json!({}));
    assert!(now["structuredContent"]["where"].is_null() && !text(&now).contains("Where the person is"), "{now}");
    // The steps of now neither, nor the names of their places; open, where they are alone.
    let steps = call(&mut server, "list_tasks", json!({ "view": "now" }));
    assert!(steps["isError"] == false && steps["structuredContent"]["place"].is_null(), "{steps}");
    let steps = call(&mut open, "list_tasks", json!({ "view": "now" }));
    assert_eq!((steps["structuredContent"]["place"]["how"].as_str(), steps["structuredContent"]["place"]["choices"].as_array().map(Vec::len)), (Some("said"), Some(0)), "{steps}");
    let profile = call(&mut server, "profile", json!({ "person": ME }));
    assert!(profile.to_string().contains("Exempleville"), "{profile}");
    for sign in ["Example-", "networks", "latitude", "longitude", "radius"] {
        assert!(!profile.to_string().contains(sign), "{sign}: {profile}");
    }
    for (tool, arguments) in [
        ("place_now", json!({ "place": "away", "person_asked": true })),
        ("update_profile", json!({ "person": ME, "places": [{ "label": "home", "city": "X", "networks": [] }] })),
        ("update_profile", json!({ "person": ME, "fields": { "places": { "new": { "label": "x", "latitude": 1.0, "longitude": 1.0 } } } })),
    ] {
        let refused = call(&mut server, tool, arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains("kept from agents until the person opens them"), "{tool} {arguments}: {refused}");
    }
    // What a rule on a place would do now says where they are (asked of the default profile alone).
    let session = |whereabouts: bool| {
        let mut config = sioul_core::config::Config::load(&home().config).unwrap();
        config.mcp.whereabouts = Some(whereabouts);
        crate::Session { config, config_path: sioul_core::config::default_path(), tr: sioul_core::i18n::Translator::new("en") }
    };
    let rule = json!({ "rule": { "on": true, "when": { "type": "place", "event": "you-arrive", "if": [] }, "then": { "type": "none", "action": "tell", "with": { "level": "quiet" } } } });
    let previewed = |open: bool| crate::mcp::read::preview_rule(&session(open), &crate::mcp::tools::Args::of(rule.as_object().unwrap())).map(|_| ());
    assert_eq!(previewed(false).unwrap_err(), crate::mcp::access::WHEREABOUTS_CLOSED);
    assert_eq!(previewed(true), Ok(()));
    let id = profile["structuredContent"]["persons"][0]["places"][0]["id"].clone();
    let moved = call(&mut server, "update_profile", json!({ "person": ME, "places": [{ "id": id, "label": "home", "name": "The house", "lines": ["1 rue de l'Exemple"], "postcode": "75011", "city": "Exempleville", "country": "FR" }] }));
    assert_eq!(moved["isError"], false, "{moved}");
    let places = Persons::load(&Persons::default_path()).me().places;
    assert_eq!(places.len(), 2, "the one known by its network alone is not taken out unseen: {places:?}");
    for (id, place) in &places {
        assert_eq!((&place.networks, place.latitude, place.radius), (&was[id].networks, was[id].latitude, was[id].radius), "{id}");
    }
    let access = |server: &mut Server| call(server, "access", json!({}))["structuredContent"]["whereabouts"].clone();
    assert_eq!((access(&mut open), access(&mut server)), (json!(true), json!(false)));
    // The switch is the person's: no agent's tool writes it.
    let switched = call(&mut server, "edit_config", json!({ "action": "set", "key": "mcp.whereabouts", "value": true }));
    assert_eq!(switched["isError"], true, "{switched}");
}

/// A range's usual place is one of the person's, by its token or its label, and stays when its
/// hours change; a task is done with a computer, an appointment never is.
#[test]
fn hours_and_tasks_name_a_place() {
    use crate::mcp::settings::{hours_after, usual_place};
    use sioul_core::config::WindowValue;
    let _home = home_lock();
    let _ = home();
    let _persons = persons_lock();
    let _back = Back::keep();
    let mut server = open();
    two_places(&mut server);
    assert_eq!((usual_place("home").as_deref(), usual_place("away").as_deref(), usual_place(" ").as_deref()), (Ok("home"), Ok("away"), Ok("")));
    assert!(usual_place("me/zz").unwrap_err().contains("none of the person's places"));
    let week = [WindowValue { day: "monday".into(), start: "09:00".into(), end: "17:00".into(), minutes: 0, place: Some("work".into()) }];
    let after = hours_after(&week, "change", "work", "monday", None, Some(("10:00".into(), "18:00".into()))).unwrap();
    assert_eq!((after[0].start.as_str(), after[0].place.as_deref()), ("10:00", Some("work")));
    let made = call(&mut server, "add_task", json!({ "title": "Zz at a desk", "fields": { "place": { "mine": ["home", "computer"] } } }));
    assert_eq!(made["isError"], false, "{made}");
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    let read = call(&mut server, "get_task", json!({ "task": uid }));
    assert_eq!(read["structuredContent"]["fields"]["place"]["mine"], json!(["home", "computer"]), "{read}");
    let event = call(&mut server, "add_event", json!({ "title": "Zz meeting", "start": "2026-12-01 10:00", "end": "2026-12-01 11:00", "fields": { "place": { "mine": ["computer"] } } }));
    assert_eq!(event["isError"], true, "{event}");
    let _ = call(&mut server, "delete_task", json!({ "task": uid }));
}
