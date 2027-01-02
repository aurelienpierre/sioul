// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Texts, the clock, bookmarks and projects as rules read them and act on
//! them (phase 6): each new field read and named in English and French; a
//! text acts once whatever device carries it; a text from no whole number
//! reads as nobody; a rule on the clock tells at the moment's start, never
//! in a pause or a do-not-disturb; the first look acts on nothing; a
//! bookmark's category and folder given once, never over a folder you chose,
//! a rule's own write no change, Undo only while as the rule left it.
//! Invented names and numbers only.

use crate::i18n::Translator;
use crate::wiring::acts::Acts;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::{Item, Memory, holds};
use crate::wiring::store::{Condition, Param, Rule, Rules, Then, When};
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC: a Monday.
fn noon() -> jiff::Zoned {
    at_zoned("2026-11-23T12:00")
}

fn at_zoned(day_time: &str) -> jiff::Zoned {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> i64 {
    at_zoned(day_time).timestamp().as_second()
}

fn rule(id: &str, kind: &str, event: &str, conditions: Vec<Condition>, then: (&str, &str), with: Vec<(&str, Param)>) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: at("2026-11-20T00:00"),
        when: When { kind: kind.into(), event: event.into(), conditions, ..When::default() },
        then: Then { kind: then.0.into(), action: then.1.into(), with: with.into_iter().map(|(k, v)| (k.to_string(), v)).collect() },
        ..Rule::default()
    }
}

fn text(value: &str) -> Param {
    Param::Text(value.into())
}

fn condition(field: &str, test: &str, value: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: value.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-moments-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An engine of `device` at `now`: the record of acts every device shares
/// (the sharing carries it), its own ties; told here; the moment as `free`.
fn engine(dir: &Path, device: &str, rules: Vec<Rule>, now: &jiff::Zoned, free: bool) -> Engine<'static> {
    let mut all = Rules::default();
    all.rules = rules;
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, now, all, None, crate::porch::Senders::default(), Vec::new());
    let acts = dir.join("acts");
    engine.acts = Acts::read(&acts);
    engine.place = Place { device: device.into(), acts, ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.scratch = dir.join("scratch");
    engine.presets_since = 0;
    engine.moved = crate::wiring::engine::Moved::at(0);
    engine.tells_here = true;
    engine.moment = Box::new(move |_: &crate::notice::Notice| free);
    engine
}

fn no_list(_: &str) -> Option<crate::vdir::Collection> {
    None
}

fn no_lists() -> Vec<crate::vdir::Collection> {
    Vec::new()
}

fn pass(engine: &Engine, items: &[Item], kind: &'static str, memory: &mut Memory) -> crate::wiring::engine::Outcome {
    engine.on_items(items, &[kind].into(), memory, &Translator::new("en"))
}

/// A text of `phone`'s log: `who` writes `words` at `at`.
fn a_text(phone: &str, who: &str, words: &str, at: &str) -> crate::texts::Text {
    let mut fields = std::collections::BTreeMap::new();
    fields.insert("address".to_string(), serde_json::Value::String(who.into()));
    crate::texts::Text { id: format!("sms-7@{}", at_zoned(at).timestamp().as_millisecond()), at: at_zoned(at).timestamp().as_millisecond(), direction: "in".into(), with: vec![who.into()], body: words.into(), sub: 1, device: phone.into(), fields, ..Default::default() }
}

fn mode(time: crate::areas::Time, reason: crate::quiet::Reason, until: Option<&str>) -> crate::quiet::Mode {
    crate::quiet::Mode { quiet: false, time, week: Default::default(), reason, until: until.map(at_zoned), back: None, label: String::new(), here: Default::default() }
}

/// Each field of the new types holds on an object that has it, its turned
/// test does not; every new type, event, field, choice and action is named
/// in English and in French, its heading too.
#[test]
fn each_new_field_is_read_and_named() {
    let zone = jiff::tz::TimeZone::UTC;
    let sms = a_text("phone-a", "+33612345678", "Your parcel waits at the shop", "2026-11-23T09:30");
    let fr = crate::phones::chosen(Some("FR"), "fr_FR");
    let from_card = super::of_text(&sms, "+33612345678", Some(("card-1", "Ilsa Fernwood")), "safe", "Small phone", fr, &zone);
    let clock = super::of_clock(&mode(crate::areas::Time::Work, crate::quiet::Reason::Working, Some("2026-11-23T17:00")), None, &at_zoned("2026-11-23T09:05"), &Default::default());
    let work = clock.iter().find(|i| i.list == "moment").unwrap();
    let mark = crate::bookmarks::Bookmark { format: 1, id: "b1".into(), title: "Hosts list".into(), address: Some("https://list.example/hosts".into()), file: None, folder: "Health".into(), categories: vec!["HDS".into()], note: String::new(), links: vec!["sioul:project/home".into()], made: "2026-11-23T11:00:00+00:00".into(), changed: String::new(), other: Default::default() };
    let bookmark = super::of_bookmark(&mark);
    let project = super::of_project(&crate::projects::Project { id: "shop".into(), title: "Shop".into(), kind: Some("project".into()), client: Some("Fernwood Studio".into()), area: Some("work".into()), status: Some("waiting".into()), ..Default::default() });
    let cases: Vec<(&Item, &str, &str, &[&str], &str)> = vec![
        (&from_card, "card", "is", &["card-1"], ""),
        (&from_card, "card", "exists", &[], "missing"),
        (&from_card, "number", "is", &["06 12 34 56 78"], "is-not"),
        (&from_card, "number", "is", &["+33 6 12 34 56 78"], "is-not"),
        (&from_card, "circle", "is", &["safe"], "is-not"),
        (&from_card, "words", "has-words", &["parcel"], ""),
        (&from_card, "sim", "is", &["1"], "is-not"),
        (&from_card, "phone", "is", &["small phone"], "is-not"),
        (&from_card, "date", "after", &["2026-11-22"], "before"),
        (&from_card, "weekday", "is", &["sat,mon"], "is-not"),
        (&from_card, "hour", "after", &["09:00"], "before"),
        (work, "moment", "is", &["work"], "is-not"),
        (work, "weekday", "is", &["mon"], "is-not"),
        (work, "hour", "before", &["10:00"], "after"),
        (&bookmark, "title", "has-words", &["hosts"], ""),
        (&bookmark, "folder", "is", &["health"], "is-not"),
        (&bookmark, "category", "is", &["hds"], "is-not"),
        (&bookmark, "domain", "contains", &["list.example"], "not-contains"),
        (&bookmark, "kind", "is", &["page"], "is-not"),
        (&bookmark, "project", "is", &["home"], "is-not"),
        (&project, "type", "is", &["for-a-client"], "is-not"),
        (&project, "client", "contains", &["fernwood"], "not-contains"),
        (&project, "area", "is", &["work"], "is-not"),
        (&project, "state", "is", &["waiting"], "is-not"),
    ];
    for (item, field, test, value, turned) in cases {
        let when = |test: &str| When { conditions: vec![condition(field, test, value)], ..When::default() };
        assert!(holds(&when(test), item), "{} {field} {test} {value:?}: {:?}", item.kind, item.fields);
        if !turned.is_empty() {
            assert!(!holds(&when(turned), item), "{} {field} {turned}", item.kind);
        }
    }
    let between = Condition { until: "10:00".into(), ..condition("hour", "between", &["09:00"]) };
    assert!(holds(&When { conditions: vec![between], ..When::default() }, &from_card));
    assert_eq!(from_card.title, "Ilsa Fernwood");
    // Every field each new type declares has its reader.
    for (item, kind) in [(&from_card, "text"), (work, "clock"), (&bookmark, "bookmark"), (&project, "project")] {
        for field in crate::wiring::declare::of(kind).unwrap().fields.iter().filter(|f| f.id != "picture") {
            assert!(item.fields.contains_key(field.id), "{kind}: {} has no reader", field.id);
        }
    }
    // Others send texts: a condition is needed; the clock, bookmarks and projects are yours.
    assert!(!holds(&When::default(), &from_card) && [work, &bookmark, &project].iter().all(|i| holds(&When::default(), i)));
    for language in ["en", "fr"] {
        let tr = Translator::new(language);
        let catalogue = crate::wiring::declare::catalogue(&tr);
        for t in catalogue.types.iter().filter(|t| matches!(t.id, "text" | "clock" | "bookmark" | "project")) {
            assert!(t.available && !t.name.starts_with("rules-"), "{language} {}", t.id);
            for e in &t.events {
                assert!(!e.name.starts_with("rules-"), "{language} {}/{}", t.id, e.id);
                let heading = format!("rule-heading-{}-{}", t.id, e.id);
                assert_ne!(tr.text(&heading, None), heading, "{language}");
            }
            for f in &t.fields {
                assert!(!f.name.starts_with("rules-"), "{language} {}.{}", t.id, f.id);
                assert!(f.choices.iter().all(|c| !c.name.starts_with("rules-")), "{language} {}.{}", t.id, f.id);
            }
            for a in &t.actions {
                assert!(!a.name.starts_with("rules-") && a.params.iter().all(|p| !p.name.starts_with("rules-")), "{language} {}/{}", t.id, a.id);
            }
        }
        let body = |event: &str| {
            let mut args = crate::i18n::args();
            args.set("title", "X");
            args.set("event", event);
            tr.text("rules-tell-body-item", Some(&args))
        };
        for event in ["text-arrives", "text-is-sent", "clock-moment-begins", "clock-day-comes", "bookmark-is-made", "project-state-changes", "event-session-unwritten"] {
            assert_ne!(body(event), body("event-is-over"), "{language} {event}");
        }
    }
}

/// A text a restore put in two phones' logs is one object, named alike on
/// every device; the device that sees it first tells, the other finds it
/// told. A rule acts on it once whatever device carries it.
#[test]
fn a_text_acts_once_whatever_device_carries_it() {
    let dir = scratch("text-once");
    let senders = crate::porch::Senders::default();
    let names = std::collections::BTreeMap::new();
    let now = noon();
    let ms = now.timestamp().as_millisecond();
    let a = a_text("phone-a", "+33612345678", "Your parcel waits at the shop", "2026-11-23T11:50");
    let b = crate::texts::Text { device: "phone-b".into(), id: "sms-90@1".into(), ..a.clone() };
    let on_desk = super::of_texts(vec![a.clone(), b.clone()], &senders, &names, ms, &jiff::tz::TimeZone::UTC);
    let on_phone = super::of_texts(vec![b], &senders, &names, ms, &jiff::tz::TimeZone::UTC);
    assert_eq!(on_desk.len(), 1, "one text, whatever the logs that hold it");
    assert_eq!(on_desk[0].address, on_phone[0].address, "named alike on every device");
    assert!(on_desk[0].address.starts_with("sioul:text/") && !on_desk[0].address.contains("612345678"), "no number in its address");
    let tell = rule("r-text", "text", "arrives", vec![condition("words", "has-words", &["parcel"])], ("none", "tell"), vec![("level", text("now"))]);
    let (mut desk_memory, mut phone_memory) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    // The first look at texts, before it came: nothing.
    assert!(pass(&engine(&dir, "desk", vec![tell.clone()], &now, true), &[], "text", &mut desk_memory).done.is_empty());
    assert!(pass(&engine(&dir, "phone", vec![tell.clone()], &now, true), &[], "text", &mut phone_memory).done.is_empty());
    let desk = pass(&engine(&dir, "desk", vec![tell.clone()], &now, true), &on_desk, "text", &mut desk_memory);
    assert_eq!(desk.notices.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["A text arrived: +33612345678"], "{:?}", desk.refused);
    let phone = pass(&engine(&dir, "phone", vec![tell.clone()], &now, true), &on_phone, "text", &mut phone_memory);
    assert!(phone.done.is_empty() && phone.notices.is_empty(), "told once: {:?}", phone.done);
    assert!(pass(&engine(&dir, "desk", vec![tell], &now, true), &on_desk, "text", &mut desk_memory).notices.is_empty(), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A sender that is a name or a short code, which anyone can write, reads
/// as nobody: no card, no number, no circle, as a call from a hidden
/// number. A whole number reads as a call's: its circle for you.
#[test]
fn a_text_from_an_unproven_number_reads_as_nobody() {
    let senders = crate::porch::Senders::default();
    let names = std::collections::BTreeMap::new();
    let ms = noon().timestamp().as_millisecond();
    let zone = jiff::tz::TimeZone::UTC;
    let named = super::of_texts(vec![a_text("phone-a", "PARCELS", "Your parcel waits", "2026-11-23T11:00")], &senders, &names, ms, &zone);
    let short = super::of_texts(vec![a_text("phone-a", "38100", "Your parcel waits", "2026-11-23T11:01")], &senders, &names, ms, &zone);
    let whole = super::of_texts(vec![a_text("phone-a", "+33612345678", "Your parcel waits", "2026-11-23T11:02")], &senders, &names, ms, &zone);
    let reads = |items: &[Item], field: &str, test: &str, value: &[&str]| holds(&When { conditions: vec![condition(field, test, value)], ..When::default() }, &items[0]);
    for nobody in [&named, &short] {
        assert!(!nobody[0].fields.contains_key("card") && !nobody[0].fields.contains_key("number") && !nobody[0].fields.contains_key("circle"), "{:?}", nobody[0].fields);
        for circle in ["known", "safe", "neutral", "restricted", "stranger"] {
            assert!(!reads(nobody, "circle", "is", &[circle]), "{circle}");
        }
        assert!(reads(nobody, "card", "missing", &[]) && !reads(nobody, "number", "is", &["38100"]));
    }
    assert!(reads(&whole, "circle", "is", &["stranger"]) && reads(&whole, "number", "is", &["+33612345678"]));
}

/// A rule on the clock: nothing at the first look (a rule made in the
/// afternoon does not tell that the morning began); told when a moment
/// begins, once; a notice in a pause or a do-not-disturb waits, never told
/// then, and is told once the moment lets it.
#[test]
fn a_rule_on_the_clock_tells_at_the_moment_s_start_never_in_a_pause_or_a_do_not_disturb() {
    use crate::areas::Time;
    use crate::quiet::Reason;
    let dir = scratch("clock");
    let tell = rule("r-work", "clock", "moment-begins", vec![condition("moment", "is", &["work"])], ("none", "tell"), vec![("level", text("now")), ("words", text("Start with the first step"))]);
    let morning = at_zoned("2026-11-23T08:55");
    let nine = at_zoned("2026-11-23T09:00");
    let leisure = super::of_clock(&mode(Time::Leisure, Reason::Evening, Some("2026-11-23T09:00")), None, &morning, &Default::default());
    let work = super::of_clock(&mode(Time::Work, Reason::Working, Some("2026-11-23T12:00")), None, &nine, &std::collections::BTreeMap::from([("work", at("2026-11-23T09:00"))]));
    let mut memory = Memory::load(&dir.join("memory.json"));
    assert!(pass(&engine(&dir, "desk", vec![tell.clone()], &morning, true), &leisure, "clock", &mut memory).done.is_empty(), "the first look");
    // Work begins in a do-not-disturb: refused for the moment, nothing told.
    let held = pass(&engine(&dir, "desk", vec![tell.clone()], &nine, false), &work, "clock", &mut memory);
    assert!(held.notices.is_empty() && held.refused.iter().any(|r| r.why == "rules-refused-moment"), "{:?}", held.refused);
    // The moment lets it: told, once.
    let told = pass(&engine(&dir, "desk", vec![tell.clone()], &at_zoned("2026-11-23T09:01"), true), &work, "clock", &mut memory);
    assert_eq!(told.notices.len(), 1, "{:?}", told.refused);
    assert!(pass(&engine(&dir, "desk", vec![tell.clone()], &at_zoned("2026-11-23T09:02"), true), &work, "clock", &mut memory).notices.is_empty(), "once");
    // A pause begins: a rule about it never tells while it holds every notice.
    let pause_rule = rule("r-pause", "clock", "moment-begins", vec![condition("moment", "is", &["pause"])], ("none", "tell"), vec![("level", text("now"))]);
    let paused = super::of_clock(&mode(Time::Sleep, Reason::Paused, None), Some(at("2026-11-23T10:00")), &at_zoned("2026-11-23T10:00"), &Default::default());
    assert_eq!(paused[1].fields["moment"], ["pause"]);
    let mut memory = Memory::load(&dir.join("memory-2.json"));
    assert!(pass(&engine(&dir, "desk", vec![pause_rule.clone()], &morning, true), &leisure, "clock", &mut memory).done.is_empty());
    let in_pause = pass(&engine(&dir, "desk", vec![pause_rule], &at_zoned("2026-11-23T10:00"), false), &paused, "clock", &mut memory);
    assert!(in_pause.notices.is_empty(), "never in a pause");
    // A day comes: its start, after the rule.
    let day = rule("r-day", "clock", "day-comes", Vec::new(), ("none", "tell"), vec![("level", text("now"))]);
    let mut memory = Memory::load(&dir.join("memory-3.json"));
    let came = pass(&engine(&dir, "desk", vec![day], &nine, true), &work, "clock", &mut memory);
    assert_eq!(came.notices.len(), 1, "{:?}", came.refused);
    assert_eq!(super::moments_of(&mode(Time::Any, Reason::NoHours, None)), Vec::<&str>::new(), "no hours set: no moment");
    // Review 23 R23-14: overlapping hours say each kind open, « Ménage » as leisure; never admin where none is open.
    let overlap = |open: crate::areas::Area| super::moments_of(&mode(Time::Several(open), Reason::Working, None));
    assert_eq!(overlap(crate::areas::Area { household: true, ..crate::areas::Area::WORK }), ["work", "leisure"]);
    assert_eq!(overlap(crate::areas::Area::MIXED), ["work", "admin"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// C1 (review of rules-3-4): a moment begins once. "A little longer" (its
/// end moved), admin hours beginning inside work's, or a time zone that
/// reads its start an hour off while it lasts never begin it again; work
/// after lunch does; another device that wakes during it tells nothing more.
/// Its start is found by the hours (`began_of`), to the minute.
#[test]
fn a_moment_begins_once() {
    use crate::areas::{Area, Time};
    use crate::quiet::Reason;
    let dir = scratch("begins-once");
    let tell = rule("r-work", "clock", "moment-begins", vec![condition("moment", "is", &["work"])], ("none", "tell"), vec![("level", text("now"))]);
    let morning = at_zoned("2026-11-23T08:55");
    let leisure = super::of_clock(&mode(Time::Leisure, Reason::Evening, Some("2026-11-23T09:00")), None, &morning, &Default::default());
    let clock = |now: &str, time: Time, until: &str, began: &str| {
        let began = std::collections::BTreeMap::from([("work", at(began)), ("admin", at("2026-11-23T14:00"))]);
        super::of_clock(&mode(time, Reason::Working, Some(until)), None, &at_zoned(now), &began)
    };
    let told = |device: &str, now: &str, items: &[Item], memory: &mut Memory| pass(&engine(&dir, device, vec![tell.clone()], &at_zoned(now), true), items, "clock", memory).notices.len();
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut phone = Memory::load(&dir.join("phone.json"));
    assert_eq!((told("desk", "2026-11-23T08:55", &leisure, &mut desk), told("phone", "2026-11-23T08:55", &leisure, &mut phone)), (0, 0), "the first look");
    assert_eq!(told("desk", "2026-11-23T09:05", &clock("2026-11-23T09:05", Time::Work, "2026-11-23T12:00", "2026-11-23T09:00"), &mut desk), 1, "work begins");
    // The phone wakes at eleven: the same moment, told already.
    assert_eq!(told("phone", "2026-11-23T11:00", &clock("2026-11-23T11:00", Time::Work, "2026-11-23T12:00", "2026-11-23T09:00"), &mut phone), 0, "once on every device");
    // After lunch: work begins anew.
    assert_eq!(told("desk", "2026-11-23T13:05", &clock("2026-11-23T13:05", Time::Work, "2026-11-23T17:00", "2026-11-23T13:00"), &mut desk), 1, "work after lunch");
    // Admin hours begin inside work's; "A little longer"; a time zone that reads its start an hour off.
    assert_eq!(told("desk", "2026-11-23T14:05", &clock("2026-11-23T14:05", Time::Several(Area::MIXED), "2026-11-23T17:00", "2026-11-23T13:00"), &mut desk), 0, "admin begins, work goes on");
    assert_eq!(told("desk", "2026-11-23T17:00", &clock("2026-11-23T17:00", Time::Work, "2026-11-23T18:00", "2026-11-23T13:00"), &mut desk), 0, "a little longer");
    assert_eq!(told("desk", "2026-11-23T17:30", &clock("2026-11-23T17:30", Time::Work, "2026-11-23T18:00", "2026-11-23T12:00"), &mut desk), 0, "a time zone");
    // Its start, by the hours, to the minute: work from 09:00 to 12:00, read at 11:07.
    let hours = |z: &jiff::Zoned| if (9..12).contains(&z.hour()) { vec!["work"] } else { vec!["leisure"] };
    assert_eq!(super::began_of(&at_zoned("2026-11-23T11:07"), hours).get("work"), Some(&at("2026-11-23T09:00")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A bookmark added: the first look acts on nothing; one added after is
/// given a category once and filed in an existing folder while it is in
/// none; one you filed keeps its folder; a folder that does not exist is
/// never made; the rule's own write is no change; Undo only while the
/// bookmark is as the rule left it.
#[test]
fn a_bookmark_is_given_a_category_and_filed_once() {
    use crate::bookmarks::{self, New};
    let dir = scratch("bookmarks");
    let door: std::sync::Arc<dyn crate::clients::door::Door> = std::sync::Arc::new(crate::clients::door::Memory::new());
    bookmarks::install(door.clone());
    bookmarks::add_folder(door.as_ref(), "Health").unwrap();
    let before = bookmarks::add(door.as_ref(), New { title: "Old".into(), address: Some("https://old.example/".into()), ..New::default() }).unwrap();
    let read = || bookmarks::list(door.as_ref()).unwrap().bookmarks.iter().map(super::of_bookmark).collect::<Vec<_>>();
    let category = rule("r-cat", "bookmark", "is-made", vec![condition("domain", "contains", &["list.example"])], ("bookmark", "give-category"), vec![("category", text("HDS"))]);
    let file = rule("r-file", "bookmark", "is-made", vec![condition("domain", "contains", &["list.example"])], ("bookmark", "file-in-folder"), vec![("folder", text("Health"))]);
    let nowhere = rule("r-nowhere", "bookmark", "is-made", Vec::new(), ("bookmark", "file-in-folder"), vec![("folder", text("Never made"))]);
    let rules = vec![category.clone(), file.clone(), nowhere];
    let mut memory = Memory::load(&dir.join("memory.json"));
    assert!(pass(&engine(&dir, "desk", rules.clone(), &noon(), true), &read(), "bookmark", &mut memory).done.is_empty(), "the first look");
    let new = bookmarks::add(door.as_ref(), New { title: "Hosts".into(), address: Some("https://list.example/hosts".into()), ..New::default() }).unwrap();
    let chosen = bookmarks::add(door.as_ref(), New { title: "Hosts, mine".into(), address: Some("https://list.example/mine".into()), folder: "Health".into(), ..New::default() }).unwrap();
    let out = pass(&engine(&dir, "desk", rules.clone(), &noon(), true), &read(), "bookmark", &mut memory);
    let did: Vec<(&str, String, bool)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.clone(), d.act.wrote)).collect();
    assert!(did.contains(&("bookmark-category", new.uri(), true)) && did.contains(&("bookmark-folder", new.uri(), true)), "{did:?} {:?}", out.refused);
    assert!(did.contains(&("bookmark-folder", chosen.uri(), false)), "your folder kept: {did:?}");
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-no-folder"), "{:?}", out.refused);
    assert!(!did.iter().any(|(_, r, _)| *r == before.uri()));
    let now = bookmarks::get(door.as_ref(), &new.id).unwrap();
    assert_eq!((now.folder.as_str(), now.categories.as_slice()), ("Health", &["HDS".to_string()][..]));
    assert!(bookmarks::list(door.as_ref()).unwrap().folders.iter().all(|f| f != "Never made"), "a rule never makes a folder");
    // The rule's own write is no change, and nothing acts twice.
    let changes = rule("r-changes", "bookmark", "changes", Vec::new(), ("none", "tell"), vec![("level", text("now"))]);
    let again = pass(&engine(&dir, "desk", vec![category, file, changes], &noon(), true), &read(), "bookmark", &mut memory);
    assert!(again.done.is_empty() && again.notices.is_empty(), "{:?}", again.done);
    // Undo: the folder back to the top while it is still the rule's; the category off.
    let place = engine(&dir, "desk", Vec::new(), &noon(), true).place.clone();
    let undoing = crate::wiring::dispatch::Undoing { place: &place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() };
    let folder_act = out.done.iter().find(|d| d.act.act == "bookmark-folder" && d.act.wrote).unwrap().act.clone();
    let category_act = out.done.iter().find(|d| d.act.act == "bookmark-category" && d.act.wrote).unwrap().act.clone();
    bookmarks::change(door.as_ref(), &new.id, bookmarks::Edit { folder: Some("Elsewhere".into()), ..bookmarks::Edit::default() }).unwrap();
    assert!(!crate::wiring::dispatch::put_back(&folder_act, &undoing).unwrap(), "you moved it since: left");
    bookmarks::change(door.as_ref(), &new.id, bookmarks::Edit { folder: Some("Health".into()), ..bookmarks::Edit::default() }).unwrap();
    assert!(crate::wiring::dispatch::put_back(&folder_act, &undoing).unwrap() && crate::wiring::dispatch::put_back(&category_act, &undoing).unwrap());
    let back = bookmarks::get(door.as_ref(), &new.id).unwrap();
    assert!(back.folder.is_empty() && back.categories.is_empty(), "{back:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A project's state changes: told once, on every device that sees the
/// change, as one object; the first look acts on nothing.
#[test]
fn a_project_s_state_change_is_told_once() {
    let dir = scratch("project");
    let shop = |status: &str| super::of_project(&crate::projects::Project { id: "shop".into(), title: "Shop".into(), status: Some(status.into()), ..Default::default() });
    let tell = rule("r-state", "project", "state-changes", vec![condition("state", "is", &["closed"])], ("none", "tell"), vec![("level", text("now"))]);
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    for memory in [&mut desk, &mut phone] {
        assert!(pass(&engine(&dir, "x", vec![tell.clone()], &noon(), true), &[shop("open")], "project", memory).done.is_empty(), "the first look");
    }
    let told = pass(&engine(&dir, "desk", vec![tell.clone()], &noon(), true), &[shop("closed")], "project", &mut desk);
    assert_eq!(told.notices.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["A project changed state: Shop"], "{:?}", told.refused);
    assert!(pass(&engine(&dir, "phone", vec![tell], &noon(), true), &[shop("closed")], "project", &mut phone).notices.is_empty(), "once, on any device");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A place: what its rule names it by; an arrival told once, named alike on two devices; a walk of
/// less than ten minutes is no leaving; gone longer, it is left, once; an arrival of another day, or
/// seen at this device's first look, is never told; nothing at all without a sign nor a word said.
#[test]
fn a_place_is_arrived_at_and_left_once() {
    use crate::persons::{Person, Place as Mine};
    use crate::whereabouts::{AWAY, Book, File};
    let dir = scratch("place");
    let mut me = Person::default();
    me.places.insert("h".into(), Mine { label: "home".into(), networks: vec!["Demo".into()], ..Mine::default() });
    me.places.insert("a".into(), Mine { label: "Atelier".into(), ..Mine::default() });
    me.places.insert("b".into(), Mine { label: "Library".into(), city: "Exempleville".into(), ..Mine::default() });
    let book = Book::of(&me);
    let arrives = rule("r", "place", "you-arrive", vec![condition("place", "is", &["home"])], ("none", "tell"), vec![("level", text("now"))]);
    let leaves = rule("l", "place", "you-leave", vec![condition("place", "is-not", &["atelier"])], ("none", "tell"), vec![("level", text("now"))]);
    let day = "2026-11-23T";
    let time = |t: &str| at(&format!("{day}{t}"));
    let look = |memory: &mut Memory, file: &File, device: &str, t: &str| {
        let engine = engine(&dir, device, vec![arrives.clone(), leaves.clone()], &at_zoned(&format!("{day}{t}")), true);
        pass(&engine, &super::of_places(&book, file, time(t)), "place", memory).done.iter().map(|d| d.act.object.clone()).collect::<Vec<_>>()
    };
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    let mut file = File::default();
    assert!(!super::of_places(&book, &file, 0).is_empty() && super::of_places(&Book::of(&Person { places: [("h".to_string(), Mine { label: "home".into(), city: "Exempleville".into(), ..Mine::default() })].into(), ..Person::default() }), &file, 0).is_empty(), "an address alone: nothing to hear");
    file.see("desk", Some("me/a"), time("08:00"));
    assert!(look(&mut desk, &file, "desk", "08:00").is_empty() && look(&mut phone, &file, "phone", "08:00").is_empty(), "the first look tells nothing");
    file.see("desk", Some("me/h"), time("09:00"));
    let told = look(&mut desk, &file, "desk", "09:01");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("sioul:place/me/h"), "{told:?}");
    file.see("phone", Some("me/h"), time("09:03"));
    assert!(look(&mut phone, &file, "phone", "09:03").is_empty(), "told already, by the other device");
    file.see("desk", None, time("10:00"));
    file.see("phone", None, time("10:01"));
    assert!(look(&mut desk, &file, "desk", "10:05").is_empty(), "a short walk");
    file.see("desk", Some("me/h"), time("10:08"));
    assert!(look(&mut desk, &file, "desk", "10:08").is_empty(), "back from it");
    file.see("desk", None, time("11:00"));
    assert_eq!(look(&mut desk, &file, "desk", "11:20").len(), 1, "left");
    assert!(look(&mut desk, &file, "desk", "11:30").is_empty());
    file.say(Some(AWAY), time("12:00"), time("11:40"));
    assert!(look(&mut desk, &file, "desk", "11:40").is_empty(), "elsewhere is not home");
    // A computer that wakes after a day looks before its network is back: nobody left nor arrived.
    let (mut woken, mut one) = (File::default(), Memory::load(&dir.join("woken.json")));
    woken.see("desk", Some("me/h"), time("12:00") - 25 * 3600);
    look(&mut one, &woken, "desk", "12:00");
    woken.see("desk", None, time("12:30"));
    assert!(look(&mut one, &woken, "desk", "12:30").is_empty());
    woken.see("desk", Some("me/h"), time("12:31"));
    assert!(look(&mut one, &woken, "desk", "12:31").is_empty(), "the same stay");
    // A place without a sign, only said: the word's end is no leaving.
    let (mut said, mut two) = (File::default(), Memory::load(&dir.join("said.json")));
    said.say(Some("me/b"), time("13:00"), time("12:00"));
    look(&mut two, &said, "desk", "12:00");
    said.see("desk", None, time("13:01"));
    said.see("desk", None, time("13:20"));
    assert!(look(&mut two, &said, "desk", "13:20").is_empty(), "said no longer, never seen gone");
    said.say(Some("me/b"), time("15:00"), time("14:00"));
    look(&mut two, &said, "desk", "14:00");
    said.see("desk", Some("me/h"), time("14:30"));
    let gone = look(&mut two, &said, "desk", "14:30");
    assert_eq!(gone.iter().filter(|o| o.starts_with("sioul:place/me/b")).count(), 1, "seen elsewhere: left: {gone:?}");
    // Another day's arrival, heard by a device off until now.
    let engine = engine(&dir, "desk", vec![arrives.clone()], &at_zoned("2026-11-25T09:00"), true);
    file.say(Some("me/h"), at("2026-11-24T20:00"), at("2026-11-24T18:00"));
    assert!(pass(&engine, &super::of_places(&book, &file, at("2026-11-25T09:00")), "place", &mut desk).done.is_empty(), "yesterday's");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Where a task can be done, as a condition reads it: by the place's label, its id, or « home ».
#[test]
fn a_condition_reads_where_a_task_can_be_done() {
    use crate::persons::{Person, Place as Mine};
    use crate::tasks::Task;
    let mut me = Person::default();
    me.places.insert("h".into(), Mine { label: "home".into(), city: "Exempleville".into(), ..Mine::default() });
    me.places.insert("a".into(), Mine { label: "Atelier".into(), networks: vec!["Demo".into()], ..Mine::default() });
    let book = crate::whereabouts::Book::of(&me);
    let task = |uid: &str, mine: &[&str]| Task { uid: uid.into(), place: crate::location::Place { mine: mine.iter().map(|m| (*m).to_string()).collect(), ..Default::default() }, ..Task::default() };
    let tasks = [task("here", &["home"]), task("there", &["me/a", "computer"]), task("any", &[])];
    let mut items: Vec<Item> = tasks.iter().map(crate::wiring::objects::of_task).collect();
    let before: Vec<String> = items.iter().map(Item::digest).collect();
    crate::wiring::objects::mark_done_at(&mut items, &tasks, &book);
    assert_eq!(items.iter().map(Item::digest).collect::<Vec<_>>(), before, "read by a newer Sioul, no task changed");
    let yes = |test: &str, value: &[&str]| {
        let when = When { kind: "task".into(), event: "changes".into(), conditions: vec![condition("done-at", test, value)], ..When::default() };
        items.iter().map(|i| holds(&when, i)).collect::<Vec<_>>()
    };
    assert_eq!(yes("is", &["home"]), [true, false, false]);
    assert_eq!(yes("is", &["me/h"]), [true, false, false]);
    assert_eq!(yes("is", &["atelier"]), [false, true, false]);
    assert_eq!(yes("is", &["computer"]), [false, true, false]);
    assert_eq!(yes("is-not", &["home"]), [false, true, true]);
    assert_eq!(yes("exists", &[]), [true, true, false]);
    assert_eq!(yes("missing", &[]), [false, false, true]);
}

/// The picker of places a rule's value offers: each of the person's by its id, its hand-written
/// names known for the same; none of their places for where they are, with a computer for a task;
/// said in words, a label written by hand as it is.
#[test]
fn a_rule_picks_one_of_the_person_s_places() {
    use crate::persons::{Person, Place as Mine};
    let mut me = Person::default();
    me.places.insert("h".into(), Mine { label: "home".into(), city: "Exempleville".into(), ..Mine::default() });
    me.places.insert("a".into(), Mine { label: "Atelier".into(), networks: vec!["Demo".into()], ..Mine::default() });
    let book = crate::whereabouts::Book::of(&me);
    let tr = crate::i18n::Translator::new("en");
    let picks = crate::wiring::declare::place_picks(&book, &tr);
    let said: Vec<(&str, &str, &str)> = picks.iter().map(|p| (p.id.as_str(), p.name.as_str(), p.only)).collect();
    assert_eq!(said, [("me/a", "Atelier", ""), ("me/h", "Home", ""), ("away", "None of your places", "place"), ("computer", "With a computer", "done-at")]);
    assert!(picks[1].also.contains(&"home".to_string()));
    let mut names = crate::wiring::words::Names::default();
    names.places.insert("me/a".into(), "Atelier".into());
    let sentence = |value: &str| {
        let rule = Rule { when: When { kind: "task".into(), event: "changes".into(), conditions: vec![condition("done-at", "is", &[value])], ..When::default() }, ..Rule::default() };
        crate::wiring::words::sentence(&rule, &names, &tr)
    };
    for (value, words) in [("me/a", "Atelier"), ("home", "Home"), ("computer", "With a computer"), ("away", "None of your places"), ("Shed", "“Shed”")] {
        assert!(sentence(value).contains(words), "{}", sentence(value));
    }
    assert!(!sentence("me/a").contains("me/a"));
}
