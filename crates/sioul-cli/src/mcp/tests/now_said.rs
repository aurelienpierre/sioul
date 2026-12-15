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

use super::{call, home, home_lock, server, text};
use crate::mcp::nowsaid::{card, now_written};
use serde_json::json;
use sioul_core::needs::{DayEdit, Days, Needs};
use sioul_core::quiet::{Blocks, Overrides};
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
    config.windows = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| sioul_core::window::AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None }).collect();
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
    let mode = sioul_core::quiet::mode(&s.config.week_hours(), &sioul_core::vacations::DaysOff::default(), &Overrides::default(), &blocks, &now);
    let read = card(&s, &Overrides::default(), &blocks, &mode, &now);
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

    // Work done for today in work's hours, then back to today's plan.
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
    let mode = sioul_core::quiet::mode(&s.config.week_hours(), &sioul_core::vacations::DaysOff::default(), &Overrides::load(&path), &blocks, &now);
    let read = card(&s, &Overrides::load(&path), &blocks, &mode, &now);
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
