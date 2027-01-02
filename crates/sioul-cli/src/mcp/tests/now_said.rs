// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The card « Maintenant » through MCP (docs/mcp.md, `now`'s `card` and
//! `say_now`; the redesign of « now », 15 December 2026): every state the
//! card can set, read and written as the window does it, on a `quiet.toml`
//! of the test's own, on Friday 2 October 2026 with work from 9:00 to 17:00,
//! lunch 12:10–13:00, dinner 19:00–20:00 and the night from 22:00: what the
//! card offers, « Je travaille » for a length, Free time and its end, Work
//! done for today, back to the plan, each said in the window with Undo; what
//! the card does not offer now refused, nothing written (« Je travaille »
//! while a meal the person started goes on, in work's hours); « C'est trop »
//! never without the person's word, and its end.

use super::super::protocol::Server;
use super::{call, home, home_lock, server, text, write_config_with};
use crate::mcp::nowsaid::{card, now_written};
use serde_json::json;
use sioul_core::needs::{DayEdit, Days, Needs};
use sioul_core::quiet::{Blocks, Overrides, mode};
use sioul_core::statements::WorkFor;

fn at(time: &str) -> jiff::Zoned {
    format!("2026-10-02T{time}[Europe/Paris]").parse().unwrap()
}

fn needs() -> Needs {
    Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }
}

/// A session whose configuration has work from 9:00 to 17:00 on weekdays.
fn session() -> crate::Session {
    let mut config = sioul_core::config::Config::default();
    config.windows = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| sioul_core::window::AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect();
    crate::Session { config, config_path: home().config.clone(), tr: sioul_core::i18n::Translator::new("en") }
}

#[test]
fn an_agent_says_what_now_is_for_as_the_card_does() {
    let _home = home_lock();
    let s = session();
    let path = home().root.join("data/sioul/now-said-agent-test.toml");
    let _ = std::fs::remove_file(&path);
    let write = |action: &str, length: Option<WorkFor>, time: &str, days: &Days| {
        let now = at(time);
        let blocks = Blocks::of(&needs(), days, &[], &now);
        now_written(&s, &s.config, &path, action, length, &now, &blocks, &[])
    };
    let none = Days::default();

    // The card in the evening: « Je travaille » until the night, for an hour; Free time; nothing to go back to.
    let now = at("20:30");
    let blocks = Blocks::of(&needs(), &none, &[], &now);
    let moment = mode(&s.config.day_hours(), &sioul_core::vacations::DaysOff::default(), &Overrides::default(), &blocks, &now);
    let read = card(&s, &Overrides::default(), &blocks, &moment, &now);
    let lengths: Vec<&str> = read["work"].as_array().unwrap().iter().map(|w| w["length"].as_str().unwrap()).collect();
    assert_eq!(lengths, ["this-time", "60"], "{read}");
    assert!(read["work"][0]["until"].as_str().unwrap().contains("T22:00"), "{read}");
    assert_eq!((read["free_time"].as_bool(), read["work_done"].as_bool(), read["said_by_person"].as_bool(), read["too_much"].as_bool()), (Some(true), Some(false), Some(false), Some(false)));
    assert_eq!(read["then"], "Leisure until 22:00, then the night");

    // « Je travaille » for an hour: said with Undo, which puts the file back.
    let line = write("work", Some(WorkFor::Minutes(60)), "20:30", &none).unwrap().expect("a change, said");
    assert!(line.contains("21:30"), "{line}");
    assert_eq!(Overrides::load(&path).work_until, Some(at("21:30").timestamp().as_second()));
    let (journal, _) = sioul_core::agentwrites::since(0);
    let entry = journal.into_iter().find(|said| said.line == line).expect("said in the window");
    assert!(entry.put_back(), "Undo puts the file back");
    assert_eq!(Overrides::load(&path).work_until, None);

    // What is said last replaces what was said before: Free time ends « Je travaille ».
    write("work", Some(WorkFor::Minutes(60)), "20:30", &none).unwrap();
    write("free_time", None, "20:35", &none).unwrap().expect("Free time, said");
    let o = Overrides::load(&path);
    assert!(o.free_from().is_some() && o.work_until.is_none(), "{o:?}");
    assert!(write("free_time", None, "20:36", &none).unwrap_err().contains("already"));
    write("back_from_free_time", None, "20:40", &none).unwrap().expect("back, said");
    assert!(Overrides::load(&path).free_from().is_none());
    assert!(write("back_from_free_time", None, "20:41", &none).unwrap_err().contains("does not offer"));

    // Work done in work's hours, then back to today's plan.
    assert!(write("work", None, "10:00", &none).unwrap_err().contains("does not offer"), "« Je travaille » in work's hours: nothing to say");
    write("done_for_today", None, "15:00", &none).unwrap().expect("the day closed");
    assert!(Overrides::load(&path).rest_until.is_some());
    write("back_to_plan", None, "15:05", &none).unwrap().expect("back to the plan");
    assert_eq!(Overrides::load(&path).rest_until, None);
    assert!(write("back_to_plan", None, "15:06", &none).unwrap_err().contains("does not offer"));

    // A meal the person started goes on: « Je travaille » waits for « J'ai fini »; Free time comes after it.
    let mut lunch = Days::default();
    let pressed = at("15:10");
    needs().change_day(&mut lunch, pressed.date(), &DayEdit { key: "meal:1".into(), action: "now".into(), ..DayEdit::default() }, &pressed, &[]).unwrap();
    let before = std::fs::read(&path).ok();
    assert!(write("work", Some(WorkFor::ThisTime), "15:15", &lunch).unwrap_err().contains("eating"));
    assert_eq!(std::fs::read(&path).ok(), before, "nothing written");
    let now = at("15:15");
    let blocks = Blocks::of(&needs(), &lunch, &[], &now);
    let moment = mode(&s.config.day_hours(), &sioul_core::vacations::DaysOff::default(), &Overrides::load(&path), &blocks, &now);
    let read = card(&s, &Overrides::load(&path), &blocks, &moment, &now);
    assert!(read["work"].as_array().unwrap().is_empty() && read["free_time_after_meal"].as_str().unwrap().contains("T15:40"), "{read}");

    // « C'est trop »: never without the person's word, through the tool; with it, held, then ended.
    let mut server = server();
    let refused = call(&mut server, "say_now", json!({ "action": "too_much" }));
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(text(&refused).contains("person_asked"), "{}", text(&refused));
    let refused = call(&mut server, "say_now", json!({ "action": "work", "length": "a while" }));
    assert!(text(&refused).contains("length is"), "{}", text(&refused));
    write("too_much", None, "16:00", &none).unwrap().expect("everything on hold");
    assert!(Overrides::load(&path).paused_from().is_some());
    assert!(write("too_much", None, "16:01", &none).unwrap_err().contains("already"));
    assert!(write("work", Some(WorkFor::Minutes(60)), "16:02", &none).unwrap_err().contains("Too much"), "nothing else said during it");
    write("back_from_too_much", None, "16:30", &none).unwrap().expect("back");
    assert!(Overrides::load(&path).paused_from().is_none());
    assert!(write("nap", None, "16:31", &none).unwrap_err().contains("action is"));
    let _ = std::fs::remove_file(&path);
}

/// « Où j'en suis »: the person's one line on where they stopped, read in
/// `now`'s card and written by `say_now` `stopped` only with their word,
/// said in the window with Undo; "" takes it away.
#[test]
fn an_agent_leaves_the_line_on_where_the_person_stopped_at_their_word() {
    let _home = home_lock();
    home();
    let mut server = server();
    let path = sioul_core::stopped::Stopped::default_path();
    let kept = std::fs::read_to_string(&path).ok();
    let refused = call(&mut server, "say_now", json!({ "action": "stopped", "text": "the second page" }));
    assert!(refused["isError"] == true && text(&refused).contains("person_asked"), "{refused}");
    assert_eq!(std::fs::read_to_string(&path).ok(), kept, "nothing written");
    let missing = call(&mut server, "say_now", json!({ "action": "stopped", "person_asked": true }));
    assert!(missing["isError"] == true && text(&missing).contains("takes it away"), "no text given is refused: {missing}");
    assert_eq!(std::fs::read_to_string(&path).ok(), kept, "nothing written");
    let said = call(&mut server, "say_now", json!({ "action": "stopped", "text": "the second page", "person_asked": true }));
    assert_eq!(said["isError"], false, "{said}");
    let now = call(&mut server, "now", json!({}));
    assert_eq!(now["structuredContent"]["card"]["stopped"]["text"].as_str(), Some("the second page"), "{now}");
    let (journal, _) = sioul_core::agentwrites::since(0);
    let entry = journal.into_iter().rev().find(|said| said.line.contains("the second page")).expect("said in the window");
    assert!(entry.put_back(), "Undo");
    // None left before: the file stays and holds none, so that the sharing takes the line out elsewhere too.
    match &kept {
        Some(_) => assert_eq!(std::fs::read_to_string(&path).ok(), kept, "put back"),
        None => assert!(path.exists() && sioul_core::stopped::Stopped::load(&path).is_none(), "no line left"),
    }
    // "" takes it away: done.
    sioul_core::stopped::Stopped::keep(&path, "a line left", "", 1_790_000_000).unwrap();
    let done = call(&mut server, "say_now", json!({ "action": "stopped", "text": "", "person_asked": true }));
    assert_eq!(done["isError"], false, "{done}");
    assert!(sioul_core::stopped::Stopped::load(&path).is_none());
    assert!(call(&mut server, "now", json!({}))["structuredContent"]["card"]["stopped"].is_null());
    match kept {
        Some(before) => std::fs::write(&path, before).unwrap(),
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Health in the plan (docs/mcp.md, `say_now`'s night and nap): an agent
/// says bed, waking, a nap, « Not today » and its Undo as the window does,
/// on a days' file of the test's own: last night found as lived after a
/// late bed, the nap going on ended by « I'm getting up », a block named
/// where it must be, an action this version does not know refused, nothing
/// written for a refusal.
#[test]
fn an_agent_says_bed_and_up_as_the_window_does() {
    let _home = home_lock();
    let s = session();
    let path = home().root.join("data/sioul/need-said-agent-test.toml");
    let _ = std::fs::remove_file(&path);
    let needs = needs();
    let on = |text: &str| -> jiff::Zoned { format!("2026-10-{text}[Europe/Paris]").parse().unwrap() };
    let write = |action: &str, block: &str, when: &str| crate::mcp::health::need_written(&s, &path, &needs, action, block, "", &on(when), &[]);
    let (friday, saturday) = (jiff::civil::date(2026, 10, 2), jiff::civil::date(2026, 10, 3));
    assert!(write("to_bed", "", "02T23:10").unwrap().is_some_and(|said| said.contains("23:10")));
    assert_eq!(Days::load(&path).get(friday, "sleep").map(|b| b.down.clone()), Some("23:10".to_string()));
    assert!(write("up", "", "03T07:40").unwrap().is_some());
    assert_eq!(Days::load(&path).get(friday, "sleep").map(|b| (b.down.clone(), b.up.clone())), Some(("23:10".to_string(), "07:40".to_string())), "last night's, its bedtime kept");
    assert!(write("nap", "", "03T14:05").unwrap().is_some());
    assert!(Days::load(&path).get(saturday, "nap:0").is_some_and(|b| b.taken && b.down == "14:05"));
    assert!(write("up", "", "03T14:20").unwrap().is_some());
    assert_eq!(Days::load(&path).get(saturday, "nap:0").map(|b| b.up.clone()), Some("14:20".to_string()), "the nap going on, not the night");
    assert!(write("not_today", "meal:2", "03T15:00").unwrap().is_some());
    assert!(Days::load(&path).get(saturday, "meal:2").is_some_and(|b| b.off));
    assert!(write("take_back", "meal:2", "03T15:01").unwrap().is_some());
    assert_eq!(Days::load(&path).get(saturday, "meal:2"), None);
    // Review 35 R35-8: only what the statements write is taken back; the day's other changes of it stay.
    Days::change_file(&path, saturday, |days| days.change(saturday, "meal:2", |b| (b.told, b.before) = (true, Some(5)))).unwrap();
    assert!(write("not_today", "meal:2", "03T15:01").unwrap().is_some());
    assert!(write("take_back", "meal:2", "03T15:01").unwrap().is_some());
    assert!(Days::load(&path).get(saturday, "meal:2").is_some_and(|b| !b.off && b.told && b.before == Some(5)), "{:?}", Days::load(&path).get(saturday, "meal:2"));
    Days::change_file(&path, saturday, |days| days.forget(saturday, "meal:2")).unwrap();
    let before = Days::load(&path);
    assert!(write("later", "", "03T15:02").is_err(), "« Later » names its block");
    assert!(write("jump", "", "03T15:02").is_err());
    assert_eq!(Days::load(&path), before, "nothing written for a refusal");
    let _ = std::fs::remove_file(&path);
}

/// B12 (29 December 2026: no way to say tomorrow's waking; the person set
/// the phone's alarm by hand): an agent says tonight's waking to come
/// (`say_now` `wake_at`, « Demain, réveil à 08:15 »), as the window's card
/// « Maintenant » does: that night ends then and its alarm rings then, that
/// night alone, the next night as usual; said in the window with its time.
/// Without a time, with one that does not read, or one already past, refused,
/// nothing written. Asked in the morning before the planned waking, or once up,
/// it is the next night's, never this morning's (R1b1-7); the line names the morning.
#[test]
fn an_agent_says_tomorrow_s_waking() {
    let _home = home_lock();
    let s = session();
    let path = home().root.join("data/sioul/need-wake-agent-test.toml");
    let _ = std::fs::remove_file(&path);
    let needs = needs();
    let at = |text: &str| -> jiff::Zoned { format!("2026-10-{text}[Europe/Paris]").parse().unwrap() };
    let write = |waking: &str, when: &str| crate::mcp::health::need_written(&s, &path, &needs, "wake_at", "", waking, &at(when), &[]);
    let wednesday = jiff::civil::date(2026, 10, 7);
    let said = write("08:15", "07T21:00").unwrap();
    assert!(said.as_deref().is_some_and(|line| line.contains("Wake up on Thursday 8 October at 08:15")), "{said:?}");
    let days = Days::load(&path);
    assert_eq!(days.get(wednesday, "sleep").map(|b| b.wake.clone()), Some("08:15".to_string()), "tonight's: the night starting Wednesday evening");
    let rings: Vec<String> = needs.wakings(&at("07T21:00"), &days, 2).iter().map(|a| jiff::Timestamp::from_second(a.at).unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Paris").unwrap()).strftime("%d %H:%M").to_string()).collect();
    assert_eq!(rings, ["08 08:15"], "its alarm then, the next night's morning not ticked: {rings:?}");
    for (waking, when) in [("", "07T21:30"), ("25:00", "07T21:30"), ("00:30", "08T01:00")] {
        assert!(write(waking, when).is_err(), "{waking} at {when}: refused");
    }
    assert_eq!(Days::load(&path), days, "nothing written for a refusal");
    // Up at 07:30 with the usual waking at 09:00, nothing said: tomorrow's, this morning's left.
    let late = Needs { sleep: sioul_core::needs::Sleep { wake: "09:00".into(), ..needs.sleep.clone() }, ..needs.clone() };
    let thursday = jiff::civil::date(2026, 10, 8);
    for up in [false, true] {
        let _ = std::fs::remove_file(&path);
        if up {
            crate::mcp::health::need_written(&s, &path, &late, "up", "", "", &at("08T07:20"), &[]).unwrap();
        }
        let before = Days::load(&path);
        let said = crate::mcp::health::need_written(&s, &path, &late, "wake_at", "", "08:15", &at("08T07:30"), &[]).unwrap();
        assert!(said.as_deref().is_some_and(|line| line.contains("Friday 9 October at 08:15")), "{said:?}");
        let after = Days::load(&path);
        assert_eq!(after.get(thursday, "sleep").map(|b| b.wake.clone()), Some("08:15".to_string()), "the next night's");
        assert_eq!(after.get(wednesday, "sleep"), before.get(wednesday, "sleep"), "this morning's as it was");
    }
    let _ = std::fs::remove_file(&path);
}

/// `now`'s `card.need.sleep`: « Je dors » as the card offers it, always, even with no moment
/// (`nowsaid::need_view`): the nap first by day, the night first in the evening, nothing while
/// a nap said goes on; null during « It's too much ».
#[test]
fn now_gives_je_dors_whenever_the_card_offers_it() {
    use crate::mcp::nowsaid::need_view;
    let needs = Needs { meals_on: false, ..needs() };
    let days = Days::default();
    let view = |text: &str| {
        let now: jiff::Zoned = format!("2026-10-07T{text}[Europe/Paris]").parse().unwrap();
        need_view(&needs, &days, &needs.kept_around(&now, &days, &[]), &now, false)
    };
    let afternoon = view("16:00");
    assert!(afternoon.get("key").is_none(), "no moment: {afternoon}");
    assert_eq!(afternoon["sleep"], json!(["nap", "to_bed"]));
    assert_eq!(view("22:30")["sleep"], json!(["to_bed", "nap"]));
    let now: jiff::Zoned = "2026-10-07T16:00[Europe/Paris]".parse().unwrap();
    assert_eq!(need_view(&needs, &days, &needs.kept_around(&now, &days, &[]), &now, true), serde_json::Value::Null, "during « It's too much »");
    let mut napping = Days::default();
    needs.change_day(&mut napping, now.date(), &DayEdit { key: "nap:0".into(), action: "now".into(), ..DayEdit::default() }, &now, &[]).unwrap();
    let later: jiff::Zoned = "2026-10-07T16:05[Europe/Paris]".parse().unwrap();
    assert_eq!(need_view(&needs, &napping, &needs.kept_around(&later, &napping, &[]), &later, false)["sleep"], json!([]), "asleep");
}

/// `say_now` `nap` with no block, the nap taken out of the day, as the window's « Je fais la
/// sieste » (`Needs::nap_to_say`): the settings' first nap starts now, put back that day; with
/// no nap in the settings, refused, nothing written.
#[test]
fn say_now_nap_with_the_nap_taken_out_goes_through() {
    let _home = home_lock();
    let s = session();
    let path = home().root.join("data/sioul/need-nap-agent-test.toml");
    let _ = std::fs::remove_file(&path);
    let needs = needs();
    let now: jiff::Zoned = "2026-10-07T13:00[Europe/Paris]".parse().unwrap();
    let wednesday = jiff::civil::date(2026, 10, 7);
    Days::change_file(&path, wednesday, |days| days.change(wednesday, "nap:0", |b| b.off = true)).unwrap();
    let said = crate::mcp::health::need_written(&s, &path, &needs, "nap", "", "", &now, &[]);
    assert!(said.is_ok(), "{said:?}");
    let nap = Days::load(&path).get(wednesday, "nap:0").cloned().expect("the nap written");
    assert!(nap.taken && !nap.off && nap.down == "13:00", "{nap:?}");
    let none = Needs { naps: Vec::new(), ..needs.clone() };
    let before = Days::load(&path);
    assert!(crate::mcp::health::need_written(&s, &path, &none, "nap", "", "", &now, &[]).is_err(), "no nap in the settings: refused");
    assert_eq!(Days::load(&path), before, "nothing written for a refusal");
    let _ = std::fs::remove_file(&path);
}

/// B13 (29 December 2026: a light breakfast at 09:10 before leaving, the
/// next morning, could only be written as a task): `need_day`'s `at` says a
/// meal's own time on a coming day, its time to get it ready counted back:
/// that day's breakfast moved to be eaten from 09:10, that day alone; a meal
/// added for that day at 09:10 for its minutes, under an `added-…` key.
/// `at` for another action, a time that does not read, or one whose getting
/// ready falls on the day before: refused.
#[test]
fn a_meal_is_moved_or_added_at_its_hour_on_a_coming_day() {
    use crate::mcp::health::at_as_times;
    let needs = needs();
    let (tomorrow, after) = (jiff::civil::date(2026, 10, 8), jiff::civil::date(2026, 10, 9));
    let now: jiff::Zoned = "2026-10-07T21:00[Europe/Paris]".parse().unwrap();
    let mut days = Days::default();
    let mut moved = DayEdit { key: "meal:0".into(), action: "move".into(), ..DayEdit::default() };
    at_as_times(&mut moved, "09:10", &needs, &days, tomorrow).unwrap();
    assert_eq!(moved.from, "09:00", "its ten minutes to get it ready counted back");
    needs.change_day(&mut days, tomorrow, &moved, &now, &[]).unwrap();
    assert_eq!(days.get(tomorrow, "meal:0").map(|b| b.at.clone()), Some("09:10".to_string()), "eaten from 09:10");
    assert!(days.get(after, "meal:0").is_none(), "that day alone");
    let mut added = DayEdit { action: "add".into(), kind: "meal".into(), name: "Light breakfast".into(), minutes: 15, ..DayEdit::default() };
    at_as_times(&mut added, "09:10", &needs, &days, tomorrow).unwrap();
    assert_eq!((added.from.as_str(), added.to.as_str()), ("09:10", "09:25"));
    needs.change_day(&mut days, tomorrow, &added, &now, &[]).unwrap();
    let new = days.0[&tomorrow].iter().find(|(key, _)| key.starts_with("added-")).map(|(_, b)| b.clone()).expect("added that day");
    assert_eq!((new.kind.as_str(), new.name.as_str(), new.at.as_str(), new.minutes), ("meal", "Light breakfast", "09:10", Some(15)));
    let mut later = DayEdit { key: "meal:0".into(), action: "later".into(), ..DayEdit::default() };
    assert!(at_as_times(&mut later, "09:10", &needs, &days, tomorrow).is_err(), "at is for move and add");
    for wrong in ["25:10", "nine", "00:05"] {
        let mut edit = DayEdit { key: "meal:0".into(), action: "move".into(), ..DayEdit::default() };
        assert!(at_as_times(&mut edit, wrong, &needs, &days, tomorrow).is_err(), "{wrong}");
    }
}

/// Review 35 R35-3: `need_day` changes the person's own day only on their word, as `say_now`'s
/// statements: without `person_asked`, refused before anything is read or written (its gate,
/// the person's own health, comes before it on the server; called here behind the gate).
#[test]
fn need_day_waits_for_the_person_s_word() {
    let _home = home_lock();
    let s = session();
    let path = sioul_core::needs::Days::default_path();
    let before = std::fs::read(&path).ok();
    for arguments in [json!({ "action": "later", "key": "meal:1" }), json!({ "action": "down", "key": "sleep", "person_asked": false })] {
        let map = arguments.as_object().unwrap().clone();
        let refused = crate::mcp::health::need_day(&s, &crate::mcp::tools::Args::of(&map)).err().unwrap_or_default();
        assert!(refused.contains("person_asked"), "{arguments}: {refused}");
        assert_eq!(std::fs::read(&path).ok(), before, "nothing written");
    }
}

/// « Où j'en suis » is the person's time (the sharing files it with the
/// time): with the `time` row of Settings ▸ AI agents off, `now` gives no
/// line and `say_now` `stopped` is refused; read only, the line is read and
/// never written; nothing written either way. A line that names a task kept
/// from agents (a closed project's) is not given, its words neither.
#[test]
fn the_line_on_where_the_person_stopped_follows_the_time_row() {
    let _home = home_lock();
    let home = home();
    let path = sioul_core::stopped::Stopped::default_path();
    let kept = std::fs::read_to_string(&path).ok();
    sioul_core::stopped::Stopped::keep(&path, "the third page", "", 1_790_000_000).unwrap();
    let written = std::fs::read_to_string(&path).ok();
    for (reach, why) in [("off", "kept from agents"), ("read", "read only for agents")] {
        let config = home.root.join(format!("config/sioul/stopped-time-{reach}.toml"));
        write_config_with(&config, &std::fs::read_to_string(&home.config).unwrap(), "mcp.reach.time", &format!("\"{reach}\""));
        let mut server = Server::new(&config, "en");
        let now = call(&mut server, "now", json!({}));
        let line = &now["structuredContent"]["card"]["stopped"];
        if reach == "off" {
            assert!(line.is_null() && !now.to_string().contains("the third page"), "{now}");
        } else {
            assert_eq!(line["text"].as_str(), Some("the third page"), "{now}");
        }
        for text_given in ["", "the fourth page"] {
            let refused = call(&mut server, "say_now", json!({ "action": "stopped", "text": text_given, "person_asked": true }));
            assert!(refused["isError"] == true && text(&refused).contains(why), "time {reach}: {refused}");
            assert_eq!(std::fs::read_to_string(&path).ok(), written, "nothing written, time {reach}");
        }
        drop(server);
        let _ = std::fs::remove_file(config);
    }
    // A line about a task of a project the person keeps from agents.
    sioul_core::stopped::Stopped::keep(&path, "the Zz fifth page", "zeugma-pay", 1_790_000_000).unwrap();
    let now = call(&mut server(), "now", json!({}));
    assert!(now["structuredContent"]["card"]["stopped"].is_null() && !now.to_string().contains("Zz fifth page"), "{now}");
    match kept {
        Some(before) => std::fs::write(&path, before).unwrap(),
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}
