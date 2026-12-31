// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The medicines' new fields through MCP (the medicines' redesign of 30
//! December 2026, phase E; docs/mcp.md, "The medicines' fields"): what a
//! medicine says besides its times, read by `health` and written by
//! `update_medicine` in `health-medicines.toml` alone; its boxes, supplies of
//! the health list, read and written by the supplies' tools while the
//! person's own health is open to agents, a box already started received
//! through `supply_stock`; the health list left out, counted and refused by
//! address while it is closed. No call here writes a dose file.
//!
//! The shared home keeps the person's own health closed: the tests that need
//! it open set it so under the home's and the persons' locks, with a health
//! file of their own, and put everything back.

use super::{ask, call, home, home_lock, persons_lock, said_about, server, text};
use serde_json::{Value, json};
use sioul_core::health::Health;
use sioul_core::healthsupplies;
use sioul_core::medicine_extras::Extras;
use std::path::PathBuf;

/// Files and folders as they were, put back when a test ends, a failed one too.
struct Back {
    files: Vec<(PathBuf, Option<Vec<u8>>)>,
    /// A folder that was not there: taken away again.
    folder: Option<PathBuf>,
}

impl Drop for Back {
    fn drop(&mut self) {
        for (path, was) in &self.files {
            match was {
                Some(bytes) => drop(std::fs::write(path, bytes)),
                None => drop(std::fs::remove_file(path)),
            }
        }
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// The frozen dose files (design §7, "The guard"): no part of the medicines' redesign writes them.
fn dose_files() -> Vec<PathBuf> {
    let data = Health::default_path();
    let data = data.parent().unwrap();
    ["health.toml", "health-doses.toml", "health-reminders.toml", "health-back.toml"].iter().map(|name| data.join(name)).chain([sioul_core::health::HealthState::default_path()]).collect()
}

fn bytes_of(paths: &[PathBuf]) -> Vec<Option<Vec<u8>>> {
    paths.iter().map(|p| std::fs::read(p).ok()).collect()
}

/// A health file of these tests' own, with made-up medicines: one of a
/// prescription taken twice a day, one bought freely every two days, one
/// every six hours; two usual meals. The health list of supplies starts
/// empty. `open`: the person's own health opened to agents.
fn health_of_its_own(open: bool) -> Back {
    let _ = home();
    let health = Health::default_path();
    let persons = sioul_core::persons::Persons::default_path();
    let extras = Extras::default_path();
    let shelf = healthsupplies::default_root();
    let back = Back { files: [&health, &persons, &extras].iter().map(|p| ((*p).clone(), std::fs::read(p).ok())).collect(), folder: Some(shelf.clone()) };
    let _ = std::fs::remove_dir_all(&shelf);
    let _ = std::fs::remove_file(&extras);
    let from = jiff::Zoned::now().date();
    std::fs::write(
        &health,
        format!(
            "[[prescription]]\nid = \"rx-solvanil\"\ntitle = \"Solvanil 20\"\n\n[[medicine]]\nid = \"solvanil\"\nname = \"Solvanil\"\ndose = \"1 tablet\"\nprescription = \"rx-solvanil\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"09:15\", \"20:45\"]\n\n[[medicine]]\nid = \"meadowmint\"\nname = \"Meadowmint\"\ndose = \"1 capsule\"\n[medicine.schedule]\nevery = \"days\"\ndays = 2\ntime = \"10:00\"\nfrom = {from}\n\n[[medicine]]\nid = \"paxidrine\"\nname = \"Paxidrine\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = 1790000000\n\n[needs]\nmeals_on = true\n\n[[needs.meals]]\nname = \"Breakfast\"\nat = \"07:30\"\nminutes = 30\n\n[[needs.meals]]\nname = \"Lunch\"\nat = \"12:30\"\nminutes = 30\n"
        ),
    )
    .unwrap();
    if open {
        let was = std::fs::read_to_string(&persons).unwrap();
        std::fs::write(&persons, was.replacen("health_to_agents = false", "health_to_agents = true", 1)).unwrap();
    }
    back
}

/// The medicine `id` as `health` gives it.
fn medicine(server: &mut super::super::protocol::Server, id: &str) -> Value {
    let health = call(server, "health", json!({}));
    assert_ne!(health["isError"], true, "{health}");
    health["structuredContent"]["medicine"].as_array().and_then(|all| all.iter().find(|m| m["id"] == id)).cloned().unwrap_or_else(|| panic!("no medicine {id}: {health}"))
}

/// What a medicine says besides its times: read by `health` as it reads
/// unsaid, written by `update_medicine` only on the person's word, read back
/// as written, given back as read changing nothing, put back by Undo. The
/// minutes for every medicine are written with no `id`. Its supply, made in
/// the health list by `add_supply` with `medicine`, reads and writes what a
/// medicine's supply alone says; `health` then says its stock. What does
/// not read is refused, saying why, nothing written.
#[test]
fn a_medicine_s_new_fields_read_and_write_and_round_trip() {
    let _home = home_lock();
    let _persons = persons_lock();
    let _back = health_of_its_own(true);
    let mut server = server();
    let path = Extras::default_path();
    // Unsaid: every 15 minutes, a prescription needed since one is tied, nothing kept ahead, no take tied.
    let health = call(&mut server, "health", json!({}));
    assert_eq!(health["structuredContent"]["repeat"], 15, "{health}");
    let first = medicine(&mut server, "solvanil");
    assert_eq!((first["repeat"].as_u64(), first["repeat_said"].as_bool(), first["needs_prescription"].as_bool(), first["needs_prescription_said"].as_bool(), first["ahead_days"].as_u64()), (Some(15), Some(false), Some(true), Some(false), Some(0)), "{first}");
    assert_eq!(first["takes"], json!([{ "time": "09:15", "meal": "", "name": "", "when": "", "minutes": 0 }, { "time": "20:45", "meal": "", "name": "", "when": "", "minutes": 0 }]), "{first}");
    assert_eq!(medicine(&mut server, "meadowmint")["needs_prescription"], false, "no prescription tied: none needed");
    assert_eq!(medicine(&mut server, "paxidrine")["takes"], json!([]), "every few hours: no take to tie");
    // Only on the person's word.
    let unasked = call(&mut server, "update_medicine", json!({ "id": "solvanil", "repeat": 30 }));
    assert!(unasked["isError"] == true && text(&unasked).contains("person_asked"), "{unasked}");
    assert!(!path.exists(), "nothing written");
    // Every setting at once.
    let asked = json!({ "id": "solvanil", "repeat": 30, "needs_prescription": false, "ahead_days": 10, "takes": [{ "time": "09:15", "meal": "meal:0", "when": "before" }, { "time": "20:45", "meal": "meal:1", "when": "after", "minutes": 20 }], "person_asked": true });
    let changed = call(&mut server, "update_medicine", asked);
    assert!(changed["isError"] != true && changed["structuredContent"]["changed"] == true, "{changed}");
    let second = medicine(&mut server, "solvanil");
    assert_eq!((second["repeat"].as_u64(), second["repeat_said"].as_bool(), second["needs_prescription"].as_bool(), second["needs_prescription_said"].as_bool(), second["ahead_days"].as_u64()), (Some(30), Some(true), Some(false), Some(true), Some(10)), "{second}");
    assert_eq!(second["takes"], json!([{ "time": "09:15", "meal": "meal:0", "name": "Breakfast", "when": "before", "minutes": 30 }, { "time": "20:45", "meal": "meal:1", "name": "Lunch", "when": "after", "minutes": 20 }]), "{second}");
    assert_eq!(changed["structuredContent"]["takes"], second["takes"], "the answer says what is read: {changed}");
    // As the file keeps it: the meal by its own name, by the medicine's id.
    let kept = Extras::load(&path);
    assert_eq!(kept.tie_of("solvanil", "09:15").map(|t| (t.meal.as_str(), t.when.as_str(), t.minutes)), Some(("0", "before", 30)), "{kept:?}");
    // Today's doses: the take tied to breakfast keeps its time on the clock and says its meal.
    let today = jiff::Zoned::now().date();
    let health = call(&mut server, "health", json!({}));
    let doses = health["structuredContent"]["doses_today"].as_array().cloned().unwrap_or_default();
    assert!(doses.iter().all(|d| d["medicine"] != "paxidrine"), "an every-few-hours medicine's doses are never given: {doses:?}");
    let morning = doses.iter().find(|d| d["medicine"] == "solvanil" && d["meal"]["meal"] == "meal:0").unwrap_or_else(|| panic!("the morning's dose: {health}"));
    assert_eq!((morning["meal"]["when"].as_str(), morning["meal"]["minutes"].as_u64()), (Some("before"), Some(30)), "{morning}");
    assert!(morning["at"].as_str().is_some_and(|at| at.starts_with(&today.to_string())) && morning["set"].as_str().is_none_or(|set| set == format!("{today}T09:15")), "{morning}");
    assert!(morning.get("reminded_at").is_some() && morning.get("taken").is_none(), "when it was reminded, never whether it was taken: {morning}");
    // What is read, given back, changes nothing.
    let same = call(&mut server, "update_medicine", json!({ "id": "solvanil", "repeat": second["repeat"], "needs_prescription": second["needs_prescription"], "ahead_days": second["ahead_days"], "takes": second["takes"], "person_asked": true }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // One take named: the other keeps its tie; an empty meal unties.
    let untied = call(&mut server, "update_medicine", json!({ "id": "solvanil", "takes": [{ "time": "20:45", "meal": "" }], "person_asked": true }));
    assert_eq!((untied["structuredContent"]["takes"][0]["meal"].as_str(), untied["structuredContent"]["takes"][1]["meal"].as_str()), (Some("meal:0"), Some("")), "{untied}");
    assert!(said_about("Solvanil").put_back(), "Undo");
    assert_eq!(medicine(&mut server, "solvanil")["takes"], second["takes"], "the tie put back");
    // Unsaid again: as the other medicines, and as its prescription says.
    let unsaid = call(&mut server, "update_medicine", json!({ "id": "solvanil", "repeat": null, "needs_prescription": null, "person_asked": true }));
    assert_eq!((unsaid["structuredContent"]["repeat_said"].as_bool(), unsaid["structuredContent"]["needs_prescription_said"].as_bool(), unsaid["structuredContent"]["needs_prescription"].as_bool()), (Some(false), Some(false), Some(true)), "{unsaid}");
    // The minutes for every medicine that says none of its own.
    let usual = call(&mut server, "update_medicine", json!({ "repeat": 0, "person_asked": true }));
    assert!(usual["isError"] != true && usual["structuredContent"]["repeat"] == 0, "{usual}");
    let health = call(&mut server, "health", json!({}));
    assert_eq!((health["structuredContent"]["repeat"].as_u64(), medicine(&mut server, "meadowmint")["repeat"].as_u64()), (Some(0), Some(0)), "{health}");
    // Refused, saying why, nothing written.
    let before = std::fs::read(&path).unwrap();
    for (arguments, why) in [
        (json!({ "id": "solvanil", "repeat": 20, "person_asked": true }), "15, 30, or 0"),
        (json!({ "id": "none-such", "repeat": 30, "person_asked": true }), "No medicine has the id"),
        (json!({ "id": "solvanil", "person_asked": true }), "at least one"),
        (json!({ "ahead_days": 3, "person_asked": true }), "one medicine's"),
        (json!({ "id": "solvanil", "ahead_days": 400, "person_asked": true }), "0 to 365"),
        (json!({ "id": "solvanil", "takes": [{ "time": "06:00", "meal": "meal:0", "when": "with" }], "person_asked": true }), "06:00"),
        (json!({ "id": "solvanil", "takes": [{ "time": "09:15", "meal": "meal:7", "when": "with" }], "person_asked": true }), "meal's key"),
        (json!({ "id": "solvanil", "takes": [{ "time": "09:15", "meal": "meal:0", "when": "during" }], "person_asked": true }), "Before, with or after"),
        (json!({ "id": "solvanil", "takes": [{ "time": "09:15", "meal": "meal:1", "when": "after" }, { "time": "20:45", "meal": "meal:1", "when": "after" }], "person_asked": true }), "same meal the same way"),
        (json!({ "id": "solvanil", "takes": [{ "time": "09:15", "meal": "meal:0", "when": "with", "dose": "2" }], "person_asked": true }), "takes no"),
        (json!({ "id": "paxidrine", "takes": [{ "time": "09:15", "meal": "meal:0", "when": "with" }], "person_asked": true }), "every few hours"),
    ] {
        let refused = call(&mut server, "update_medicine", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(why), "{arguments}: {refused}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing written by a refusal");
    // Its supply: made in the health list, tied from now on; a second one for the same medicine refused.
    let added = call(&mut server, "add_supply", json!({ "fields": { "name": "Solvanil 20 mg", "unit": "tablet", "medicine": "solvanil", "per_pack": 30, "ean": "3400930000120" } }));
    assert!(added["isError"] != true && added["structuredContent"]["health"] == true, "{added}");
    let supply = added["structuredContent"]["supply"].as_str().unwrap().to_string();
    let fields = &added["structuredContent"]["fields"];
    assert_eq!((fields["medicine"].as_str(), fields["per_pack"].as_i64(), fields["medicine_since"].is_i64()), (Some("solvanil"), Some(30), true), "{added}");
    assert!(healthsupplies::default_root().join("sioul-supplies.toml").exists(), "in the health list's own file");
    let twice = call(&mut server, "add_supply", json!({ "fields": { "name": "Solvanil, another", "medicine": "solvanil" } }));
    assert!(twice["isError"] == true && text(&twice).contains("stock already"), "{twice}");
    let unknown = call(&mut server, "add_supply", json!({ "fields": { "name": "Nothing", "medicine": "none-such" } }));
    assert!(unknown["isError"] == true && text(&unknown).contains("No medicine has the id"), "{unknown}");
    // What a medicine's supply alone says, written and read back; untied, tied again.
    let more = json!({ "per_pack": 28, "per_take": 2, "ean_also": ["3400930000137"], "medicine": "" });
    let changed = call(&mut server, "update_supply", json!({ "supply": supply, "fields": more }));
    assert_ne!(changed["isError"], true, "{changed}");
    let read = call(&mut server, "get_supply", json!({ "supply": supply }));
    let fields = read["structuredContent"]["fields"].clone();
    assert_eq!((fields["per_pack"].as_i64(), fields["per_take"].as_i64(), fields["ean_also"].clone(), fields["medicine"].as_str(), fields["medicine_since"].is_null()), (Some(28), Some(2), json!(["3400930000137"]), Some(""), true), "{read}");
    let same = call(&mut server, "update_supply", json!({ "supply": supply, "fields": fields }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    let tied = call(&mut server, "update_supply", json!({ "supply": supply, "fields": { "medicine": "solvanil", "per_take": null } }));
    assert_eq!((tied["structuredContent"]["fields"]["medicine"].as_str(), tied["structuredContent"]["fields"]["per_take"].is_null()), (Some("solvanil"), true), "{tied}");
    for (fields, why) in [
        (json!({ "medicine": "none-such" }), "No medicine has the id"),
        (json!({ "medicine_since": 5 }), "read only"),
        (json!({ "per_take": 0 }), "above 0"),
        (json!({ "per_pack": "many" }), "above 0"),
        (json!({ "ean_also": ["12"] }), "12"),
        (json!({ "ean_also": "3400930000137" }), "list of codes"),
    ] {
        let refused = call(&mut server, "update_supply", json!({ "supply": supply, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains(why), "{fields}: {refused}");
    }
    // Listed with the others, said to be a medicine's; its medicine says its stock.
    let listed = call(&mut server, "supplies", json!({}));
    let row = listed["structuredContent"]["supplies"].as_array().unwrap().iter().find(|s| s["uri"] == supply.as_str()).cloned().unwrap_or_else(|| panic!("{listed}"));
    assert_eq!((row["health"].as_bool(), row["medicine"].as_str()), (Some(true), Some("solvanil")), "{row}");
    assert_ne!(call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "received", "boxes": 1 }))["isError"], true);
    let stocked = medicine(&mut server, "solvanil");
    assert_eq!((stocked["supply"].as_str(), stocked["stock"]["units"].as_i64(), stocked["stock"]["full_boxes"].as_i64(), stocked["stock"]["doses"].as_i64(), stocked["stock"]["recount"].as_bool()), (Some(supply.as_str()), Some(28), Some(1), Some(28), Some(false)), "{stocked}");
    assert!(stocked["stock"]["until"].as_str().is_some_and(|day| day.len() == 10), "the day the stock ends: {stocked}");
    assert!(medicine(&mut server, "meadowmint").get("stock").is_none(), "no supply tied: no stock said");
}

/// A medicine's boxes through `supply_stock`: full boxes, each a lot of its
/// own of what a full one holds; a box already started, by what is left in
/// it or what is missing; a box read twice refused by its serial; a count
/// in full boxes and units. Refused where the numbers do not go together,
/// or where the supply does not say what a full box holds.
#[test]
fn a_started_box_received_through_mcp() {
    let _home = home_lock();
    let _persons = persons_lock();
    let _back = health_of_its_own(true);
    let mut server = server();
    let added = call(&mut server, "add_supply", json!({ "fields": { "name": "Meadowmint capsules", "unit": "capsule", "medicine": "meadowmint", "per_pack": 30 } }));
    assert_ne!(added["isError"], true, "{added}");
    let supply = added["structuredContent"]["supply"].as_str().unwrap().to_string();
    let lots = |answer: &Value| answer["structuredContent"]["fields"]["lots"].as_array().cloned().unwrap_or_default();
    // Two full boxes of one lot: two lots of 30.
    let full = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "received", "boxes": 2, "lot": { "expiry": "2031-03-31", "batch": "AB12" } }));
    assert_eq!(full["structuredContent"]["fields"]["stock"], 60, "{full}");
    assert!(lots(&full).len() == 2 && lots(&full).iter().all(|l| l["quantity"] == 30 && l["full"] == 30 && l["batch"] == "AB12" && l["expiry"] == "2031-03-31"), "{full}");
    // One already started, 12 left, with its serial.
    let started = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "received", "left": 12, "lot": { "batch": "CD34", "serial": "71203984512345" } }));
    assert_eq!(started["structuredContent"]["fields"]["stock"], 72, "{started}");
    let one = lots(&started).into_iter().find(|l| l["serial"] == "71203984512345").unwrap_or_else(|| panic!("{started}"));
    assert_eq!((one["quantity"].as_i64(), one["full"].as_i64(), one["batch"].as_str()), (Some(12), Some(30), Some("CD34")), "what is left, of what a full one holds: {one}");
    assert!(started["structuredContent"]["fields"]["items"].as_array().is_some_and(|items| items.iter().any(|i| i["serial"] == "71203984512345" && i["full"] == 30)), "{started}");
    // The same box again: refused by its serial, in boxes or in units.
    for again in [json!({ "supply": supply, "kind": "received", "boxes": 1, "lot": { "serial": "71203984512345" } }), json!({ "supply": supply, "kind": "received", "quantity": 30, "lot": { "serial": "71203984512345" } })] {
        let refused = call(&mut server, "supply_stock", again.clone());
        assert!(refused["isError"] == true && text(&refused).contains("already recorded"), "{again}: {refused}");
    }
    // Its medicine says boxes, units and doses left: one capsule every two days.
    let health = call(&mut server, "health", json!({}));
    let stock = health["structuredContent"]["medicine"].as_array().unwrap().iter().find(|m| m["id"] == "meadowmint").map(|m| m["stock"].clone()).unwrap();
    assert_eq!((stock["units"].as_i64(), stock["full_boxes"].as_i64(), stock["loose"].as_i64(), stock["doses"].as_i64(), stock["per_take"].as_i64()), (Some(72), Some(2), Some(12), Some(72), Some(1)), "{stock}");
    assert!(text(&health).contains("Stock of Meadowmint"), "{}", text(&health));
    // Started, by what is missing from a full one.
    let missing = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "received", "missing": 5 }));
    assert_eq!(missing["structuredContent"]["fields"]["stock"], 97, "{missing}");
    assert!(said_about("Meadowmint capsules").put_back(), "Undo of a receipt");
    let back = call(&mut server, "get_supply", json!({ "supply": supply }));
    assert_eq!(back["structuredContent"]["fields"]["stock"], 72, "{back}");
    // A lot's serial and what it held when full, put right through update_supply.
    let lot = lots(&back).into_iter().find(|l| l["serial"].is_null()).and_then(|l| l["id"].as_str().map(str::to_string)).unwrap();
    let put = call(&mut server, "update_supply", json!({ "supply": supply, "fields": { "items": [{ "id": lot, "serial": "55500011122233", "full": 28 }] } }));
    assert!(put["structuredContent"]["fields"]["items"].as_array().is_some_and(|items| items.iter().any(|i| i["id"] == lot.as_str() && i["serial"] == "55500011122233" && i["full"] == 28)), "{put}");
    // Counted again in full boxes and units: written as units.
    let counted = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "count", "boxes": 1, "quantity": 12 }));
    assert_eq!(counted["structuredContent"]["fields"]["stock"], 42, "{counted}");
    let list = std::fs::read(healthsupplies::default_root().join("sioul-supplies.toml")).unwrap();
    for (arguments, why) in [
        (json!({ "supply": supply, "kind": "received", "left": 3, "missing": 2 }), "give one of them"),
        (json!({ "supply": supply, "kind": "received", "boxes": 2, "quantity": 60 }), "give one of them"),
        (json!({ "supply": supply, "kind": "received", "boxes": 2, "left": 3 }), "is one box"),
        (json!({ "supply": supply, "kind": "received", "boxes": 0 }), "1 or more"),
        (json!({ "supply": supply, "kind": "received", "boxes": 2, "lot": { "serial": "999" } }), "one box's"),
        (json!({ "supply": supply, "kind": "received", "missing": 31 }), "at most what a full box holds"),
        (json!({ "supply": supply, "kind": "received", "left": -1 }), "0 or more"),
        (json!({ "supply": supply, "kind": "count", "left": 3 }), "kind received"),
        (json!({ "supply": supply, "kind": "count", "boxes": 1, "item": lot }), "counts the whole supply"),
        (json!({ "supply": supply, "kind": "received" }), "0 or more"),
    ] {
        let refused = call(&mut server, "supply_stock", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(why), "{arguments}: {refused}");
    }
    assert_eq!(std::fs::read(healthsupplies::default_root().join("sioul-supplies.toml")).unwrap(), list, "nothing written by a refusal");
    // A supply that does not say what a full box holds: boxes are refused; what is left in one is taken.
    let bare = call(&mut server, "add_supply", json!({ "fields": { "name": "Zz medicines drops", "unit": "bottle" } }));
    let bare = bare["structuredContent"]["supply"].as_str().unwrap_or_else(|| panic!("{bare}")).to_string();
    for arguments in [json!({ "supply": bare, "kind": "received", "boxes": 1 }), json!({ "supply": bare, "kind": "received", "missing": 1 }), json!({ "supply": bare, "kind": "count", "boxes": 1 })] {
        let refused = call(&mut server, "supply_stock", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains("how many a full box holds"), "{arguments}: {refused}");
    }
    let left = call(&mut server, "supply_stock", json!({ "supply": bare, "kind": "received", "left": 3 }));
    assert_eq!(left["structuredContent"]["fields"]["stock"], 3, "{left}");
    // What a medicine's supply alone says is refused for a supply of the plain list.
    for fields in [json!({ "per_take": 1 }), json!({ "medicine": "meadowmint" })] {
        let refused = call(&mut server, "update_supply", json!({ "supply": bare, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains("medicines' list"), "{fields}: {refused}");
    }
    let root = super::session().config.records_root().unwrap();
    sioul_core::supplies::take_supply(&root, &sioul_core::links::id_of(&bare)).unwrap();
}

/// The guard of the frozen dose files (design §7), for the agents' side:
/// `update_medicine` and the supplies' tools on a medicine's boxes, and
/// `health` reading them, leave `health.toml`, `health-state.toml`,
/// `health-doses.toml`, `health-reminders.toml` and `health-back.toml` byte
/// for byte as they were; the settings go to `health-medicines.toml`.
#[test]
fn update_medicine_never_writes_health_toml() {
    let _home = home_lock();
    let _persons = persons_lock();
    let _back = health_of_its_own(true);
    let mut server = server();
    let frozen = dose_files();
    let before = bytes_of(&frozen);
    assert!(before[0].is_some(), "the health file is there");
    let mut made_supply = String::new();
    for (tool, arguments) in [
        ("update_medicine", json!({ "id": "solvanil", "repeat": 30, "needs_prescription": false, "ahead_days": 5, "takes": [{ "time": "09:15", "meal": "meal:0", "when": "with" }], "person_asked": true })),
        ("update_medicine", json!({ "repeat": 30, "person_asked": true })),
        ("update_medicine", json!({ "id": "solvanil", "takes": [{ "time": "09:15", "meal": "" }], "person_asked": true })),
        ("add_supply", json!({ "fields": { "name": "Solvanil 20 mg", "unit": "tablet", "medicine": "solvanil", "per_pack": 30 } })),
        ("supply_stock", json!({ "kind": "received", "boxes": 2 })),
        ("supply_stock", json!({ "kind": "received", "left": 4 })),
        ("supply_stock", json!({ "kind": "count", "boxes": 1, "quantity": 3 })),
        ("update_supply", json!({ "fields": { "per_take": 2, "medicine": "" } })),
        ("get_supply", json!({})),
        ("supplies", json!({})),
        ("health", json!({})),
    ] {
        // The supply just made, by the address `add_supply` gave (its id is drawn, not made from its name).
        let mut arguments = arguments;
        if tool.contains("supply") && tool != "add_supply" {
            arguments["supply"] = json!(made_supply);
        }
        let answer = call(&mut server, tool, arguments.clone());
        assert_ne!(answer["isError"], true, "{tool} {arguments}: {answer}");
        if tool == "add_supply" {
            made_supply = answer["structuredContent"]["supply"].as_str().unwrap_or_else(|| panic!("{answer}")).to_string();
        }
    }
    // An Undo too: it puts the list of boxes back, never a dose file.
    let _ = said_about("Solvanil 20 mg").put_back();
    assert_eq!(bytes_of(&frozen), before, "the dose files as they were");
    let kept = std::fs::read_to_string(Extras::default_path()).unwrap();
    assert!(kept.contains("[medicine.solvanil]") && kept.contains("repeat = 30"), "the settings are in their own file: {kept}");
}

/// Boxes that come in one after the other: when one cannot be written, the
/// answer says how many are in, so that asking again does not record them
/// twice (review 07, 5).
#[test]
fn boxes_recorded_before_a_failure_are_said() {
    use super::super::filed::{boxes_partly, each_box};
    use sioul_core::supplies::Qty;
    let thirty = Qty::whole(30);
    let mut calls = 0;
    // Six boxes, the fourth fails before anything of it is written: three are in.
    let (done, units, failed) = each_box(
        6,
        || {
            calls += 1;
            if calls == 4 { Err((false, "The disk is full.".to_string())) } else { Ok(()) }
        },
        thirty,
    );
    assert_eq!((done, units, failed.as_deref(), calls), (3, Qty::whole(90), Some("The disk is full."), 4));
    // The second is written, then what is said of it refused: two are in.
    let mut calls = 0;
    let (done, units, failed) = each_box(
        6,
        || {
            calls += 1;
            if calls == 2 { Err((true, "No.".to_string())) } else { Ok(()) }
        },
        thirty,
    );
    assert_eq!((done, units, failed.is_some(), calls), (2, Qty::whole(60), true, 2));
    // All written.
    assert_eq!(each_box(2, || Ok(()), thirty), (2, Qty::whole(60), None));
    let said = boxes_partly(3, 6, "90 tablets", "The disk is full.");
    assert!(said.starts_with("3 of 6 boxes were recorded (90 tablets)") && said.contains("The disk is full.") && said.contains("3 left to record"), "{said}");
    // The last box is in, what was said of it is not: none is left to record.
    let said = boxes_partly(6, 6, "180 tablets", "No.");
    assert!(said.starts_with("All 6 boxes were recorded (180 tablets)") && !said.contains("next") && !said.contains("left to record"), "{said}");
}

/// `get_supply` on a medicine's boxes gives what came in and what was
/// counted, never the doses' lines: each says when a dose fell due or was
/// marked taken, which `health` never gives (review 05, 11).
#[test]
fn a_medicine_s_supply_gives_no_dose_s_line() {
    use sioul_core::healthsupplies::Counts;
    let _home = home_lock();
    let _persons = persons_lock();
    let _back = health_of_its_own(true);
    let mut server = server();
    let added = call(&mut server, "add_supply", json!({ "fields": { "name": "Solvanil 20 mg", "unit": "tablet", "medicine": "solvanil", "per_pack": 30 } }));
    let supply = added["structuredContent"]["supply"].as_str().unwrap_or_else(|| panic!("{added}")).to_string();
    let id = sioul_core::links::id_of(&supply);
    // Tied since two days ago, a box received then, as if its doses had been followed since: each dose due since has its line.
    let root = healthsupplies::default_root();
    let now = jiff::Zoned::now();
    let since = now.checked_sub(jiff::Span::new().hours(48)).unwrap();
    sioul_core::supplies::change(&root, &id, &sioul_core::supplies::Change { medicine: Some("solvanil".into()), medicine_since: Some(since.timestamp().as_second()), ..Default::default() }).unwrap();
    let tied = sioul_core::supplies::List::load(&root).unwrap().get(&id).unwrap().clone();
    healthsupplies::receive(&root, "another-device", &tied, &healthsupplies::BoxIn::default(), since.timestamp().as_second()).unwrap();
    let health = Health::read(&Health::default_path()).unwrap();
    let due: Vec<String> = health.doses(&since, &now).into_iter().filter(|d| d.medicine == "solvanil").map(|d| d.key).collect();
    assert!(due.len() >= 3, "twice a day for two days: {due:?}");
    let marked = now.timestamp().as_second() - 4321;
    let mut state = sioul_core::health::HealthState::default();
    state.taken.insert(due[0].clone(), marked);
    state.not_taken.insert(due[1].clone(), marked + 1);
    let written = healthsupplies::settle(&root, "another-device", &health, &state, &sioul_core::doses::DoseRecords::default(), Some(Counts::Due), &now).unwrap();
    assert_eq!(written.len(), due.len(), "one line a dose: {written:?}");
    let got = call(&mut server, "get_supply", json!({ "supply": supply }));
    let fields = &got["structuredContent"]["fields"];
    assert_eq!(fields["stock"].as_i64(), Some(30 - (due.len() as i64 - 1)), "the stock holds the doses, the one said not taken given back: {got}");
    let moves = fields["moves"].as_array().unwrap_or_else(|| panic!("{got}"));
    assert_eq!(moves.iter().map(|m| m["kind"].as_str().unwrap_or_default()).collect::<Vec<_>>(), ["received"], "what came in, no dose's line: {got}");
    let all = got.to_string();
    assert!(!all.contains(&marked.to_string()) && !all.contains(&(marked + 1).to_string()), "no moment a dose was answered at: {got}");
    assert!(due.iter().all(|key| !all.contains(key.as_str())) && !all.contains("\"dose\"") && !all.contains("\"said\""), "no dose's key: {got}");
    // The same after a count through the tool, which answers with the record.
    let counted = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "count", "quantity": 20 }));
    let kinds: Vec<&str> = counted["structuredContent"]["fields"]["moves"].as_array().unwrap().iter().map(|m| m["kind"].as_str().unwrap_or_default()).collect();
    assert!(kinds.iter().all(|kind| *kind != "used") && kinds.contains(&"count"), "{counted}");
    assert!(!counted.to_string().contains(&marked.to_string()), "{counted}");
}

/// While the person's own health is closed to agents (Settings ▸ AI agents,
/// "Your own health"), a medicine's supply is as one that is not there:
/// every answer is the same with it and without it (review 05, 12). It is
/// left out of `supplies` and not counted there, its address is answered as
/// an address nothing is at, a plain supply of its name gets the id it would
/// get without it, its code is not said to be taken; nothing of it is
/// written. A supply cannot be made a medicine's; `update_medicine` is
/// neither listed nor answered. The plain list is given as before.
#[test]
fn a_medicine_s_supply_is_as_not_there_while_own_health_is_closed() {
    let _home = home_lock();
    let _persons = persons_lock();
    let _back = health_of_its_own(false);
    let mut server = server();
    let plain_root = super::session().config.records_root().unwrap();
    let root = healthsupplies::default_root();
    let file = root.join("sioul-supplies.toml");
    // What an agent can ask, and every answer it gets, the ids made taken out again each time.
    let asked = |server: &mut super::super::protocol::Server, id: &str| -> Vec<String> {
        let supply = format!("sioul:supply/{id}");
        let mut answers = Vec::new();
        answers.push(call(server, "supplies", json!({ "archived": true })).to_string());
        for (tool, arguments) in [
            ("get_supply", json!({ "supply": supply })),
            ("update_supply", json!({ "supply": supply, "fields": { "per_pack": 30 } })),
            ("supply_stock", json!({ "supply": supply, "kind": "received", "left": 3 })),
            ("supply_stock", json!({ "supply": id, "kind": "count", "quantity": 3 })),
        ] {
            let refused = call(server, tool, arguments.clone());
            assert!(refused["isError"] == true && text(&refused).contains("No supply is at") && !refused.to_string().contains("Solvanil"), "{tool} {arguments}: {refused}");
            answers.push(refused.to_string());
        }
        // A plain supply of the medicine's name, then given the medicine's box's code.
        let plain = call(server, "add_supply", json!({ "fields": { "name": "Solvanil" } }));
        let plain_id = plain["structuredContent"]["fields"]["id"].as_str().unwrap_or_else(|| panic!("{plain}")).to_string();
        let coded = call(server, "update_supply", json!({ "supply": plain_id, "fields": { "ean_also": ["3400930000120"] } }));
        answers.extend([plain_id.clone(), text(&plain), coded["isError"].to_string(), text(&coded)]);
        let _ = said_about("Solvanil");
        sioul_core::supplies::take_supply(&plain_root, &plain_id).unwrap();
        answers
    };
    // A medicine's box, made as the window makes it.
    let shelves = healthsupplies::Shelves::load(Some(&plain_root), Some(&root)).unwrap();
    let health = Health::read(&Health::default_path()).unwrap();
    let id = shelves.add_for(&health.medicines[0], "3400930000120", "tablet", jiff::Timestamp::now().as_second()).unwrap();
    assert!(id.starts_with("box-") && !id.contains("solvanil"), "its id says nothing of its name: {id}");
    let before = std::fs::read(&file).unwrap();
    let with = asked(&mut server, &id);
    assert!(with.iter().all(|answer| !answer.contains(&id) || answer.contains("No supply is at")), "its id is given nowhere: {with:?}");
    assert!(with.contains(&"solvanil".to_string()) && with.contains(&"false".to_string()), "the plain supply has its name's id, and takes the code: {with:?}");
    assert_eq!(std::fs::read(&file).unwrap(), before, "nothing written in the health list");
    assert!(!root.join("sioul-supplies-moves").exists(), "no movement written");
    // Without it: the same answers, word for word.
    sioul_core::supplies::take_supply(&root, &id).unwrap();
    assert_eq!(asked(&mut server, &id), with);
    let made = call(&mut server, "add_supply", json!({ "fields": { "name": "Zz medicines closed", "medicine": "meadowmint" } }));
    assert!(made["isError"] == true && text(&made).contains("Your own health"), "{made}");
    // The medicines' own tool: not listed, refused by its gate, with the person's word too.
    let tools = ask(&mut server, "tools/list", json!({}));
    assert!(!tools["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "update_medicine"), "not listed while closed");
    let refused = ask(&mut server, "tools/call", json!({ "name": "update_medicine", "arguments": { "id": "solvanil", "repeat": 30, "person_asked": true } }));
    assert!(refused["error"]["message"].as_str().unwrap_or_default().contains("Your own health"), "{refused}");
    assert!(!Extras::default_path().exists(), "nothing written");
}
