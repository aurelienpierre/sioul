// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What records used, in the stock, on invented data: two devices, a stop
//! between the two writes, an older Sioul, an Undo.

use crate::clients::door::{Door, Expect, Memory};
use crate::clients::file::{self, Row, RowChange, SupplyUse};
use crate::clients::record::{self, Billing};
use crate::clients::template::Settings;
use crate::clients::used::{self, Stock};
use crate::clients::{copies, keep, ties};
use crate::supplies::{self, Kind, Move, Qty};
use jiff::tz::TimeZone;
use std::path::PathBuf;

fn settings() -> Settings {
    Settings::of(&toml::from_str("kinds_version = 1\n[kind.care]\nname = \"Care\"\n[kind.care.field.what]\nname = \"What\"\ntype = \"line\"\n[kind.care.field.oils]\nname = \"Oils\"\ntype = \"supply\"\n[kind.care.field.masks]\nname = \"Masks\"\ntype = \"supply\"\n").unwrap())
}

/// A supplies' folder of a test's own: oil in millilitres, and clay.
fn supplies_folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sioul-clients-used-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("sioul-supplies.toml"), "[[supply]]\nid = \"oil\"\nname = \"Jojoba oil\"\nunit = \"ml\"\n[[supply]]\nid = \"clay\"\nname = \"Clay\"\n").unwrap();
    supplies::record(&root, "one", &[Move { id: "c".into(), at: 1_000, supply: "oil".into(), kind: Kind::Count, quantity: Qty::whole(100), ..Move::default() }], &[]).unwrap();
    root
}

fn oils(pairs: &[(&str, f64)]) -> toml::Value {
    let mut all: Vec<toml::Value> = pairs.iter().map(|(id, quantity)| toml::Value::try_from(SupplyUse { id: id.to_string(), quantity: *quantity }).unwrap()).collect();
    if all.len() == 1 { all.pop().unwrap() } else { toml::Value::Array(all) }
}

struct Here {
    door: Memory,
    root: PathBuf,
    settings: Settings,
    client: String,
    zone: TimeZone,
}

impl Here {
    fn new(name: &str) -> Here {
        let door = Memory::new();
        let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
        Here { door, root: supplies_folder(name), settings: settings(), client, zone: TimeZone::UTC }
    }

    fn stock_as<'a>(&'a self, device: &'a str) -> Stock<'a> {
        Stock { root: &self.root, device, zone: &self.zone }
    }

    fn add(&self, when: &str, used: toml::Value) -> Row {
        file::add_row(&self.door, &self.client, "care", when, [("oils".to_string(), used)].into(), &self.settings).unwrap()
    }

    fn change(&self, row: &str, oils: Option<toml::Value>) -> Row {
        file::change_row(&self.door, &self.client, "care", row, &RowChange { fields: vec![("oils".into(), oils)], ..RowChange::default() }, &self.settings).unwrap()
    }

    fn follow(&self, device: &str, row: &Row) -> Vec<String> {
        used::follow(&self.stock_as(device), &self.settings, &self.client, row).unwrap()
    }

    fn sweep(&self, device: &str, whole: bool) -> usize {
        used::sweep(&self.stock_as(device), &self.door, &self.settings, whole).unwrap()
    }

    fn left(&self, supply: &str) -> String {
        let last = supplies::latest(&supplies::read_moves(&self.root, "one").lines);
        let list = supplies::List::load(&self.root).unwrap();
        supplies::stock_in(list.get(supply).unwrap(), &supplies::lines_of(&last, supply)).text()
    }

    fn line(&self, row: &str, supply: &str) -> Move {
        supplies::latest(&supplies::read_moves(&self.root, "one").lines)[&used::line_id(row, supply)].clone()
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The stock follows the record: its supplies, a quantity corrected, one taken out, the record
/// taken out, its Undo. Nothing is counted twice, whatever is said again, and the movement names
/// the record by its address alone.
#[test]
fn the_stock_follows_the_record() {
    let h = Here::new("follows");
    let row = h.add("2026-11-03", oils(&[("oil", 30.0), ("clay", 1.5)]));
    assert!(row.used_at > 0);
    assert_eq!(h.follow("one", &row), ["clay", "oil"]);
    assert_eq!((h.left("oil"), h.left("clay")), ("70".into(), "-1.5".into()));
    assert!(h.follow("one", &row).is_empty(), "said already");
    let text = std::fs::read_to_string(supplies::moves_dir(&h.root).join("one.toml")).unwrap();
    assert!(text.contains(&format!("for = \"{}\"", row.uri(&h.client))) && !text.contains("Marie") && !text.contains("Care"), "{text}");
    // Corrected, on another device too: one movement, the last one said.
    let row = h.change(&row.id, Some(oils(&[("oil", 10.0)])));
    assert_eq!(h.follow("two", &row), ["oil", "clay"]);
    assert_eq!((h.left("oil"), h.left("clay")), ("90".into(), "0".into()));
    // A supply in two fields is one use of it.
    let both = file::change_row(&h.door, &h.client, "care", &row.id, &RowChange { fields: vec![("masks".into(), Some(oils(&[("oil", 5.0)])))], ..RowChange::default() }, &h.settings).unwrap();
    assert_eq!(both.used(h.settings.kind.get("care")), [SupplyUse { id: "oil".into(), quantity: 15.0 }]);
    h.follow("one", &both);
    assert_eq!(h.left("oil"), "85");
    // Taken out, then put back by its Undo.
    let path = file::row_path(&h.client, "care", &row.id);
    let before = file::part_text(&h.door, &path).unwrap();
    file::remove_row(&h.door, &h.client, "care", &row.id).unwrap();
    used::taken_out(&h.stock_as("one"), &h.client, &row.id).unwrap();
    assert_eq!((h.left("oil"), h.line(&row.id, "oil").for_row), ("100".into(), crate::clients::client_uri(&h.client)));
    assert_eq!(h.sweep("one", true), 0);
    assert!(file::put_part_back(&h.door, &path, before.as_deref(), None).unwrap());
    let back = file::row(&h.door, &h.client, "care", &row.id).unwrap().unwrap();
    assert!(back.used_at > both.used_at);
    h.follow("one", &back);
    assert_eq!(h.left("oil"), "85");
}

/// What one record writes of another field leaves its supplies as they were said, and its Undo says them anew.
#[test]
fn only_what_changes_the_use_says_it_anew() {
    let h = Here::new("said");
    let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
    let change = |change: RowChange| file::change_row(&h.door, &h.client, "care", &row.id, &change, &h.settings).unwrap();
    let other = change(RowChange { fields: vec![("what".into(), Some("Facial".into())), ("oils".into(), Some(oils(&[("oil", 30.0)])))], ..RowChange::default() });
    assert_eq!(other.used_at, row.used_at);
    let path = file::row_path(&h.client, "care", &row.id);
    let before = file::part_text(&h.door, &path).unwrap();
    let day = change(RowChange { when: Some("2026-11-04".into()), ..RowChange::default() });
    assert!(day.used_at > row.used_at, "another day, another moment of the stock");
    let after = file::part_text(&h.door, &path).unwrap();
    assert!(file::put_part_back(&h.door, &path, before.as_deref(), after.as_deref()).unwrap());
    let back = file::row(&h.door, &h.client, "care", &row.id).unwrap().unwrap();
    assert!(back.used_at > day.used_at && back.when == "2026-11-03");
    // A record with no supply says nothing of it; its first ones, undone, are said too.
    let plain = file::add_row(&h.door, &h.client, "care", "2026-11-03", [("what".to_string(), "x".into())].into(), &h.settings).unwrap();
    let path = file::row_path(&h.client, "care", &plain.id);
    let before = file::part_text(&h.door, &path).unwrap().unwrap();
    assert!(plain.used_at == 0 && !before.contains("used_at"));
    h.follow("one", &h.change(&plain.id, Some(oils(&[("oil", 1.0)]))));
    let after = file::part_text(&h.door, &path).unwrap();
    file::put_part_back(&h.door, &path, Some(&before), after.as_deref()).unwrap();
    assert_eq!(h.sweep("one", true), 2, "this one at nothing, the other taken");
    assert_eq!(h.left("oil"), "70");
}

/// A stop between the record and its movement, in each place: caught up once, then nothing more.
#[test]
fn a_stop_between_the_two_is_caught_up() {
    let h = Here::new("stop");
    let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
    assert_eq!((h.sweep("one", false), h.left("oil"), h.sweep("one", false)), (1, "70".into(), 0));
    h.change(&row.id, Some(oils(&[("oil", 40.0)])));
    assert_eq!((h.sweep("one", false), h.left("oil")), (1, "60".into()));
    h.change(&row.id, None);
    file::change_row(&h.door, &h.client, "care", &row.id, &RowChange { fields: vec![("what".into(), Some("Facial".into())), ("oils".into(), None)], ..RowChange::default() }, &h.settings).unwrap();
    assert_eq!((h.sweep("one", false), h.left("oil"), h.sweep("one", true)), (1, "100".into(), 0));
    // The record taken out, by this device alone, or by an older Sioul that says nothing of the stock.
    h.follow("one", &h.change(&row.id, Some(oils(&[("oil", 5.0)]))));
    file::remove_row(&h.door, &h.client, "care", &row.id).unwrap();
    assert_eq!((h.sweep("one", false), h.left("oil")), (0, "95".into()), "what is gone may still be on its way");
    assert_eq!((h.sweep("two", true), h.left("oil")), (0, "95".into()), "another device's movement");
    assert_eq!((h.sweep("one", true), h.left("oil"), h.sweep("one", true)), (1, "100".into(), 0));
}

/// Two devices that hold the same record never take turns: the same movement, of one id, and the
/// last one said stays whoever sweeps. A record changed on one while the other took it out is here:
/// it counts again.
#[test]
fn two_devices_never_take_turns() {
    let h = Here::new("turns");
    let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
    // The record arrived before its movement: the other device says the same.
    h.sweep("two", true);
    h.follow("one", &row);
    assert_eq!(h.left("oil"), "70");
    assert_eq!((h.sweep("one", true), h.sweep("two", true)), (0, 0));
    // A movement said later than the record shows (its new version still on its way) stays.
    supplies::record(&h.root, "two", &[Move { at: row.used_at + 5, quantity: Qty::whole(20), ..h.line(&row.id, "oil") }], &[]).unwrap();
    assert_eq!((h.sweep("one", true), h.left("oil")), (0, "80".into()));
    // The person's word here goes over it, its clock ahead or not.
    h.follow("one", &h.change(&row.id, Some(oils(&[("oil", 25.0)]))));
    assert_eq!((h.left("oil"), h.sweep("two", true)), ("75".into(), 0));
    used::taken_out(&h.stock_as("two"), &h.client, &row.id).unwrap();
    assert_eq!((h.sweep("one", false), h.left("oil")), (0, "100".into()), "the removal may still come");
    assert_eq!((h.sweep("one", true), h.left("oil"), h.sweep("two", true)), (1, "75".into(), 0));
}

/// Two versions of one record kept side by side: whichever the person keeps, the stock is its.
#[test]
fn the_version_kept_is_the_one_counted() {
    for choice in [copies::Choice::Leave, copies::Choice::Use] {
        let h = Here::new(&format!("copies-{choice:?}"));
        let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
        let path = file::row_path(&h.client, "care", &row.id);
        let ours = file::part_text(&h.door, &path).unwrap().unwrap();
        let theirs = ours.replace("30.0", "10.0").replace(&format!("used_at = {}", row.used_at), &format!("used_at = {}", row.used_at + 60));
        assert_ne!(ours, theirs);
        let copy = format!("{} (conflict 2026-11-05 16.05).toml", path.strip_suffix(".toml").unwrap());
        h.door.write_copy(&copy, theirs.as_bytes()).unwrap();
        h.follow("one", &row);
        supplies::record(&h.root, "two", &[Move { at: row.used_at + 60, quantity: Qty::whole(10), ..h.line(&row.id, "oil") }], &[]).unwrap();
        let done = copies::settle(&h.door, &copy, choice).unwrap();
        let (kept, other) = if choice == copies::Choice::Use { ("90", "70") } else { ("70", "70") };
        h.sweep("one", true);
        assert_eq!(h.left("oil"), kept, "{choice:?}");
        assert!(copies::unsettle(&h.door, &done).unwrap());
        h.sweep("one", true);
        assert_eq!(h.left("oil"), other, "{choice:?} undone");
    }
    // The same said twice, at two moments, is no other version.
    let text = "id = \"r\"\nkind = \"care\"\nused_at = 5\n";
    assert!(file::same_but_used_at(text, &text.replace('5', "9")) && !file::same_but_used_at(text, "id = \"r\"\nkind = \"care\"\n"));
}

/// A client joined into another keeps its records' use; one erased leaves what was used, and no
/// movement of this device that names them.
#[test]
fn a_client_joined_or_erased_changes_no_stock() {
    // The record is with the one kept, then with the one joined into it.
    for (name, with_kept) in [("erased", true), ("erased-joined", false)] {
        let mut h = Here::new(name);
        let other = record::make(&h.door, "Robin Exemple", &[], Billing::default()).unwrap().id;
        let (least, most) = if h.client < other { (h.client.clone(), other) } else { (other, h.client.clone()) };
        h.client = if with_kept { least.clone() } else { most.clone() };
        let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
        h.follow("one", &row);
        let kept = keep::same_as(&h.door, &least, &most).unwrap().id;
        assert!(file::row(&h.door, &kept, "care", &row.id).unwrap().is_some());
        assert_eq!((h.sweep("one", true), h.left("oil")), (0, "70".into()));
        keep::erase(&h.door, &kept, &h.settings, &ties::Index::default(), "2026-11-10".parse().unwrap(), None).unwrap();
        used::erased(&h.stock_as("one"), &h.door).unwrap();
        assert_eq!((h.left("oil"), h.line(&row.id, "oil").for_row), ("70".into(), String::new()));
        assert!(!std::fs::read_to_string(supplies::moves_dir(&h.root).join("one.toml")).unwrap().contains(&h.client));
        assert_eq!((h.sweep("one", true), h.left("oil")), (0, "70".into()));
    }
}

/// What does not read stops nothing else and is never taken for nothing: the record, this device's
/// movements, the list. A supply the list does not hold (a medicine, one gone) is left alone.
#[test]
fn what_does_not_read_is_never_nothing() {
    let h = Here::new("unread");
    let (row, other) = (h.add("2026-11-03", oils(&[("oil", 30.0)])), h.add("2026-11-04", oils(&[("oil", 7.0), ("doliprane", 2.0)])));
    h.follow("one", &row);
    h.door.damage(&file::row_path(&h.client, "care", &row.id));
    assert_eq!((h.sweep("one", true), h.left("oil")), (1, "63".into()));
    assert!(!supplies::read_moves(&h.root, "one").lines.iter().any(|m| m.supply == "doliprane"));
    let moves = supplies::moves_dir(&h.root).join("one.toml");
    std::fs::write(&moves, "cut [").unwrap();
    let changed = h.change(&other.id, Some(oils(&[("oil", 1.0)])));
    assert!(used::follow(&h.stock_as("one"), &h.settings, &h.client, &changed).is_err() && used::sweep(&h.stock_as("one"), &h.door, &h.settings, true).is_err());
    assert_eq!(std::fs::read_to_string(&moves).unwrap(), "cut [");
    std::fs::write(h.root.join("sioul-supplies.toml"), "cut [").unwrap();
    assert!(used::follow(&h.stock_as("two"), &h.settings, &h.client, &changed).is_err() && used::offered(&h.root).is_err());
}

/// When it was used: the record's hour; else when it was said, within the record's day. A count
/// made after keeps what it counted, the same day corrected or not.
#[test]
fn a_use_is_at_the_record_s_moment() {
    let h = Here::new("moment");
    let on = |when: &str| {
        let row = h.add(when, oils(&[("oil", 1.0)]));
        h.follow("one", &row);
        (h.line(&row.id, "oil").when(), row)
    };
    assert_eq!(on("2026-11-03T14:00:00+01:00").0, "2026-11-03T13:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second());
    let (past, row) = on("2026-11-03");
    assert_eq!(past, "2026-11-03T23:59:59Z".parse::<jiff::Timestamp>().unwrap().as_second());
    let (coming, _) = on("2099-01-01");
    assert!((coming - jiff::Timestamp::now().as_second()).abs() < 60, "a day to come: now");
    // Its first moment stays when its quantity is corrected.
    let line = h.line(&row.id, "oil");
    supplies::record(&h.root, "one", &[Move { on: Some(past - 3600), ..line }], &[]).unwrap();
    h.follow("one", &h.change(&row.id, Some(oils(&[("oil", 2.0)]))));
    assert_eq!((h.line(&row.id, "oil").when(), h.line(&row.id, "oil").quantity), (past - 3600, Qty::whole(2)));
}

/// A record as an older Sioul leaves it: it keeps when its use was said, and its own way of
/// writing one supply; a list of them it does not know is kept as it is.
#[test]
fn one_supply_is_written_as_an_older_sioul_reads_it() {
    let h = Here::new("older");
    let row = h.add("2026-11-03", oils(&[("oil", 30.0)]));
    assert!(row.fields["oils"].is_table());
    let field = &h.settings.kind["care"].field["oils"];
    let typed = |value: serde_json::Value| crate::clients::view::typed(field, &value, "en").unwrap();
    assert_eq!(typed(serde_json::json!([{ "id": "oil", "quantity": 2 }])), Some(oils(&[("oil", 2.0)])));
    assert_eq!(typed(serde_json::json!([{ "id": "oil", "quantity": 2 }, { "id": "clay", "quantity": 0 }, { "id": "oil", "quantity": 1 }])), Some(oils(&[("oil", 3.0)])), "one supply once, none of one left out");
    assert!(typed(serde_json::json!([{ "id": "oil", "quantity": 2 }, { "id": "clay", "quantity": 1 }])).unwrap().is_array());
    assert_eq!((typed(serde_json::json!([])), typed(serde_json::json!([{ "id": "oil", "quantity": 0 }]))), (None, None));
    assert!(crate::clients::view::typed(field, &serde_json::json!([{ "id": "oil", "quantity": -1 }]), "en").is_err());
    // What can't be a use reads as written before, and uses nothing.
    for bad in ["{ id = \"oil\", quantity = -2 }", "{ id = \"oil\" }", "\"oil\"", "[]"] {
        let value = toml::from_str::<toml::Table>(&format!("v = {bad}")).unwrap()["v"].clone();
        let row = Row { kind: "care".into(), fields: [("oils".to_string(), value)].into(), ..Row::default() };
        assert!(matches!(row.value(h.settings.kind.get("care"), "oils"), file::Value::AsWrittenBefore(_)) && row.used(h.settings.kind.get("care")).is_empty(), "{bad}");
    }
    // Keys it does not know stay through a change.
    let path = file::row_path(&h.client, "care", &row.id);
    let text = file::part_text(&h.door, &path).unwrap().unwrap();
    h.door.write(&path, format!("later = 1\n{text}").as_bytes(), Expect::Any).unwrap();
    h.change(&row.id, Some(oils(&[("oil", 3.0), ("clay", 1.0)])));
    let text = file::part_text(&h.door, &path).unwrap().unwrap();
    assert!(text.contains("later = 1") && text.contains("oils = [{"), "{text}");
}

/// What a form offers, and a stock under zero in words.
#[test]
fn the_form_offers_the_supplies_and_says_a_stock_under_zero() {
    let h = Here::new("offered");
    std::fs::write(h.root.join("sioul-supplies.toml"), "[[supply]]\nid = \"oil\"\nname = \"Jojoba oil\"\nunit = \"ml\"\n[[supply]]\nid = \"clay\"\nname = \"Clay\"\n[[supply]]\nid = \"old\"\nname = \"Old\"\narchived = true\n").unwrap();
    let offered: Vec<(String, String)> = used::offered(&h.root).unwrap().into_iter().map(|s| (s.id, s.unit)).collect();
    assert_eq!(offered, [("clay".to_string(), String::new()), ("oil".to_string(), "ml".to_string())]);
    let touched = h.follow("one", &h.add("2026-11-03", oils(&[("oil", 103.0), ("clay", 1.0)])));
    let tr = crate::i18n::Translator::new("en");
    assert_eq!(used::under_zero(&h.stock_as("one"), &touched, &tr), "Clay (−1), Jojoba oil (−3 ml)");
    assert_eq!(used::under_zero(&h.stock_as("one"), &[], &tr), "");
}

/// An attachment says how many records show it, one or several in a field.
#[test]
fn an_attachment_says_who_shows_it() {
    let h = Here::new("shown");
    let s = Settings::of(&toml::from_str("kinds_version = 1\n[kind.care]\nname = \"Care\"\n[kind.care.field.photos]\nname = \"Photos\"\ntype = \"attachment\"\n").unwrap());
    let ids: Vec<String> = ["Before.jpg", "After.jpg"].iter().map(|n| file::attach(&h.door, &h.client, n, "", "", "image/jpeg", b"x", &s).unwrap().id).collect();
    let typed = |value: serde_json::Value| crate::clients::view::typed(&s.kind["care"].field["photos"], &value, "en");
    let (one, both) = (typed(serde_json::json!([ids[0]])).unwrap().unwrap(), typed(serde_json::json!(ids)).unwrap().unwrap());
    assert!(one.is_str() && both.is_array());
    assert_eq!((typed(serde_json::json!([])), typed(serde_json::json!(["../x"])).is_err()), (Ok(None), true));
    for value in [one, both] {
        file::add_row(&h.door, &h.client, "care", "2026-11-03", [("photos".to_string(), value)].into(), &s).unwrap();
    }
    let shown = |id: &str| file::shown_by(&h.door, &h.client, id, &s).unwrap();
    assert_eq!((shown(&ids[0]), shown(&ids[1]), shown("none")), (2, 1, 0));
}
