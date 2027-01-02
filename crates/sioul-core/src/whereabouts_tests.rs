// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::persons;

const MIN: i64 = 60;

/// A home with a network and a point, a workshop with a network alone, an office with a point.
fn me() -> Person {
    let place = |label: &str, networks: &[&str], point: Option<(f64, f64)>, order: u32| persons::Place {
        label: label.into(),
        networks: networks.iter().map(|n| (*n).to_string()).collect(),
        latitude: point.map(|p| p.0),
        longitude: point.map(|p| p.1),
        order,
        ..persons::Place::default()
    };
    let places = [("h", place("home", &["Demo-Home"], Some((10.0, 10.0)), 0)), ("a", place("Atelier", &["Demo-Shop"], None, 1)), ("w", place("work", &[], Some((10.1, 10.0)), 2))];
    Person { places: places.into_iter().map(|(id, p)| (id.to_string(), p)).collect(), ..Person::default() }
}

fn book() -> Book {
    Book::of(&me())
}

fn needs(tokens: &[&str]) -> Place {
    Place { mine: tokens.iter().map(|t| (*t).to_string()).collect(), ..Place::default() }
}

fn stand(file: File) -> Stand {
    Stand { book: book(), file, device: "desk".into(), computer: true, ..Stand::default() }
}

fn at(text: &str) -> Zoned {
    text.parse().unwrap()
}

fn secs(now: &Zoned) -> i64 {
    now.timestamp().as_second()
}

/// A place is known by its networks alone; tasks name it by its label or its id; a place taken
/// out names nothing.
#[test]
fn places_are_named_by_label_and_by_id() {
    let book = book();
    assert_eq!(book.places().len(), 3, "the workshop has a network alone");
    assert_eq!((book.resolve("home"), book.resolve("me/h"), book.resolve("me/a")), (Some("me/h"), Some("me/h"), Some("me/a")));
    assert_eq!((book.resolve("work"), book.resolve("me/gone"), book.resolve(COMPUTER), book.resolve(AWAY)), (Some("me/w"), None, None, None));
    assert_eq!(book.resolve_or_away(AWAY), Some(AWAY));
    let none = Book::of(&Person::default());
    assert!(none.is_empty() && none.resolve("home").is_none());
}

/// A network of a place says it; another says nothing, and so does one that two places have.
#[test]
fn a_network_says_its_place_and_no_other() {
    let book = book();
    assert_eq!((book.by_network("Demo-Home"), book.by_network("Demo-Shop")), (Some("me/h"), Some("me/a")));
    assert_eq!((book.by_network("demo-home"), book.by_network("Neighbour"), book.by_network("")), (None, None, None), "a name is its exact letters");
    let mut two = me();
    two.places.get_mut("a").unwrap().networks.push("Demo-Home".into());
    assert_eq!(Book::of(&two).by_network("Demo-Home"), None);
}

/// A position inside a circle says its place; outside them all, elsewhere, once each place has a
/// point; too old, too rough or at the edge, nothing.
#[test]
fn a_position_says_its_place_elsewhere_or_nothing() {
    let mut me = me();
    let read = |latitude: f64, accuracy: f64, age: i64| Position { latitude, longitude: 10.0, accuracy, age };
    let book = Book::of(&me);
    assert_eq!(book.by_position(read(10.0005, 20.0, 0)), Some("me/h"), "55 m away");
    assert_eq!(book.by_position(read(10.05, 20.0, 0)), None, "the workshop has no point: perhaps there");
    me.places.get_mut("a").unwrap().latitude = Some(11.0);
    me.places.get_mut("a").unwrap().longitude = Some(10.0);
    let book = Book::of(&me);
    assert_eq!(book.by_position(read(10.05, 20.0, 0)), Some(AWAY));
    assert_eq!((book.by_position(read(10.0005, 20.0, FRESH + 1)), book.by_position(read(10.0005, 20.0, -1))), (None, None), "too old, or of no time");
    assert_eq!(book.by_position(read(10.0005, 2_000.0, 0)), None, "a town's width says nothing");
    assert_eq!(book.by_position(read(10.0015, 50.0, 0)), None, "167 m, 50 m rough: at the edge");
    assert_eq!(book.by_position(read(f64::NAN, 5.0, 0)), None);
    me.places.get_mut("h").unwrap().radius = Some(10_000.0);
    assert_eq!(Book::of(&me).by_position(read(10.03, 20.0, 0)), Some("me/h"), "its own radius, 5 km at most");
    // The network wins over the position.
    assert_eq!(book.sees(Some("Demo-Shop"), Some(read(10.0005, 20.0, 0))), Some("me/a"));
    assert_eq!(book.sees(Some("Neighbour"), Some(read(10.0005, 20.0, 0))), Some("me/h"));
}

/// The order: said, this device, another one less than ten minutes ago, the hours, unknown.
#[test]
fn what_is_said_then_seen_then_supposed() {
    let now = at("2027-03-01T10:00:00+00:00[UTC]");
    let t = secs(&now);
    let mut file = File::default();
    assert_eq!(stand(file.clone()).at(&now).how, How::Unknown);
    let week = |place: Option<&str>| AdminWindow { day: "monday".into(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: place.map(str::to_string) };
    let hours = Hours { windows: vec![week(Some("work"))], outside: "home".into(), off: DaysOff::default() };
    let with = |file: &File| Stand { hours: hours.clone(), ..stand(file.clone()) };
    assert_eq!((with(&file).at(&now).place.as_str(), with(&file).at(&now).how), ("me/w", How::Supposed));
    assert_eq!(with(&file).at(&at("2027-03-01T20:00:00+00:00[UTC]")).place, "me/h", "outside the hours");
    file.see("phone", Some("me/h"), t - 9 * MIN);
    assert_eq!((with(&file).at(&now).place.as_str(), with(&file).at(&now).how), ("me/h", How::Seen));
    file.see("desk", Some("me/a"), t - 9 * MIN);
    assert_eq!(with(&file).at(&now).place, "me/a", "this device first");
    let later = at("2027-03-01T10:02:00+00:00[UTC]");
    assert_eq!(with(&file).at(&later).how, How::Supposed, "old is unknown");
    file.say(Some(AWAY), t + 3600, t);
    assert_eq!((with(&file).at(&now).place.as_str(), with(&file).at(&now).how, with(&file).at(&now).until), (AWAY, How::Said, t + 3600));
    assert_eq!(with(&file).at(&at("2027-03-01T11:00:00+00:00[UTC]")).how, How::Supposed, "until its end");
    file.say(None, 0, t);
    assert_eq!(with(&file).at(&now).how, How::Seen, "given back");
}

/// What is said holds while a device goes on seeing what it saw, and ends when one sees the person
/// arrive elsewhere; that device silent since, it does not come back.
#[test]
fn what_is_said_ends_when_a_device_sees_an_arrival() {
    let t = 1_800_000_000;
    let now = |secs: i64| jiff::Timestamp::from_second(secs).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
    let mut file = File::default();
    file.see("desk", Some("me/h"), t - 3 * MIN);
    file.say(Some("me/w"), t + 8 * 3600, t);
    file.see("desk", Some("me/h"), t + 6 * MIN);
    assert_eq!(stand(file.clone()).at(&now(t + 6 * MIN)).place, "me/w", "the same home as before: no change");
    file.see("phone", Some("me/a"), t + 10 * MIN);
    let seen = stand(file.clone()).at(&now(t + 11 * MIN));
    assert_eq!(seen.how, How::Seen, "{file:?}");
    assert_eq!(stand(file.clone()).at(&now(t + 60 * MIN)).how, How::Unknown, "over for good");
    // A place no longer among theirs says nothing.
    file.say(Some("me/gone"), t + 8 * 3600, t + 20 * MIN);
    assert_eq!(stand(file).at(&now(t + 60 * MIN)).how, How::Unknown);
}

/// The stay begins once for every device, and again only after ten minutes away; the file keeps
/// the present alone, and is not changed by the same sight again within five minutes.
#[test]
fn a_stay_begins_once_and_nothing_of_before_is_kept() {
    let t = 1_800_000_000;
    let mut file = File::default();
    file.see("desk", Some("me/h"), t);
    let before = file.clone();
    file.see("desk", Some("me/h"), t + AGAIN - 1);
    assert_eq!(file, before, "nothing to write");
    file.see("desk", Some("me/h"), t + AGAIN);
    assert_eq!((file.seen["desk"].since, file.seen["desk"].at), (t, t + AGAIN));
    file.see("phone", Some("me/h"), t + 20 * MIN);
    assert_eq!(file.stay.as_ref().map(|s| s.since), Some(t), "one arrival, whoever sees it");
    // To the letterbox and back.
    file.see("desk", None, t + 21 * MIN);
    assert_eq!(file.stay.as_ref().map(|s| s.left), Some(0), "the phone still sees it");
    file.see("phone", None, t + 22 * MIN);
    assert_eq!(file.stay.as_ref().map(|s| s.left), Some(t + 22 * MIN));
    file.see("phone", Some("me/h"), t + 25 * MIN);
    assert_eq!(file.stay.as_ref().map(|s| (s.since, s.left)), Some((t, 0)));
    // Gone half an hour.
    file.see("phone", None, t + 30 * MIN);
    file.see("phone", Some("me/h"), t + 60 * MIN);
    assert_eq!(file.stay.as_ref().map(|s| (s.since, s.left)), Some((t + 60 * MIN, 0)));
    file.see("phone", Some("me/a"), t + 90 * MIN);
    file.see("desk", Some("me/a"), t + 90 * MIN);
    assert!(!toml::to_string(&file).unwrap().contains("me/h"), "where the person was is not kept: {file:?}");
    // Before it shared, this device had no id: its table goes once it has one.
    let mut alone = File::default();
    alone.see("", Some("me/h"), t);
    alone.see("desk", Some("me/h"), t + MIN);
    assert_eq!(alone.seen.keys().collect::<Vec<_>>(), ["desk"]);
}

/// « Elsewhere » said at a computer that then sleeps ends when it sees its place again; the stay
/// under way is not begun anew by a computer that wakes up.
#[test]
fn a_computer_that_wakes_up_ends_what_was_said_before() {
    let (book, t) = (book(), 1_000_000);
    let mut file = File::default();
    file.see("desk", Some("me/h"), t);
    file.say(Some(AWAY), t + 600 * MIN, t + 2 * MIN);
    file.see("desk", Some("me/h"), t + 4 * MIN);
    assert_eq!(file.sure_at(&book, "desk", t + 4 * MIN).unwrap().how, How::Said, "still at the computer: the word holds");
    file.see("desk", Some("me/h"), t + 90 * MIN);
    let back = file.sure_at(&book, "desk", t + 90 * MIN).unwrap();
    assert_eq!((back.place.as_str(), back.how), ("me/h", How::Seen));
    let stay = file.stay.clone().unwrap().since;
    file.see("desk", Some("me/h"), t + 300 * MIN);
    assert_eq!(file.stay.unwrap().since, stay);
}

/// A phone looks only while Sioul shows: opened again at home, half an hour after « at work » was
/// said there, it ends nothing; seen to arrive somewhere, it does.
#[test]
fn a_phone_opened_again_keeps_what_was_said() {
    let (book, t) = (book(), 1_000_000);
    let mut file = File::default();
    file.see("phone", Some("me/h"), t);
    file.say(Some("me/w"), t + 480 * MIN, t + 2 * MIN);
    for later in [30, 90, 91, 300] {
        file.see("phone", Some("me/h"), t + later * MIN);
        let at = file.sure_at(&book, "phone", t + later * MIN).unwrap();
        assert_eq!((at.place.as_str(), at.how), ("me/w", How::Said), "{later}");
    }
    file.see("phone", None, t + 301 * MIN);
    file.see("phone", Some("me/h"), t + 330 * MIN);
    assert_eq!(file.sure_at(&book, "phone", t + 330 * MIN).unwrap().how, How::Seen, "gone, and back home");
}

/// Two computers used in two places, one of them now and then: each place is arrived at once.
#[test]
fn a_computer_that_wakes_now_and_then_takes_no_stay() {
    let (book, t) = (book(), 1_000_000);
    let mut file = File::default();
    file.see("desk", Some("me/h"), t);
    for minute in 60..400 {
        file.see("laptop", Some("me/w"), t + minute * MIN);
        if [120, 150, 151, 152, 210].contains(&minute) {
            file.see("desk", Some("me/h"), t + minute * MIN);
        }
        let stay = file.stay.clone().unwrap();
        assert_eq!((stay.place.as_str(), stay.since), ("me/w", t + 60 * MIN), "{minute}");
    }
    assert_eq!(file.sure_at(&book, "laptop", t + 399 * MIN).unwrap().since, t + 60 * MIN);
    // The laptop put away: the computer at home woken later says an arrival, from then.
    file.see("desk", Some("me/h"), t + 480 * MIN);
    assert_eq!(file.stay.map(|s| (s.place, s.since)), Some(("me/h".into(), t + 480 * MIN)));
}

/// The file holds now alone: a word past its end and a device silent for a day go at the next
/// look; a word said while the clock was ahead says nothing.
#[test]
fn what_no_longer_says_where_is_forgotten() {
    let (book, t) = (book(), 1_000_000);
    let mut file = File::default();
    file.see("laptop", Some("me/a"), t);
    file.say(Some("me/a"), t + 60 * MIN, t);
    file.see("desk", Some("me/h"), t + 49 * 60 * MIN);
    assert!(!toml::to_string(&file).unwrap().contains("me/a"), "{file:?}");
    let mut alone = File::default();
    alone.see("laptop", Some("me/a"), t);
    alone.see("laptop", None, t + 49 * 60 * MIN);
    assert_eq!(alone.stay.as_ref().map(|s| s.since), Some(t), "its network may come back in a minute");
    alone.see("laptop", None, t + 49 * 60 * MIN + 11 * MIN);
    assert_eq!(alone, File::default(), "nothing seen for two days: nothing kept");
    let year = 365 * 24 * 60 * MIN;
    file.say(Some(AWAY), t + year + 60 * MIN, t + year);
    assert!(file.sure_at(&book, "desk", t + 50 * 60 * MIN).is_none_or(|w| w.how != How::Said));
}

/// A task's place: met by one of its alternatives; a label and an id are one place; a place gone,
/// a card's address and no place at all hold nothing back; supposed orders and never holds.
#[test]
fn a_task_waits_only_where_the_person_was_seen_or_said() {
    let here = |place: &str, how: How, computer: bool| Here { at: Where { place: place.into(), how, ..Where::default() }, book: book(), computer: Some(computer) };
    let home = here("me/h", How::Seen, true);
    for (place, fit, held) in [
        (needs(&["home"]), Fit::Met, false),
        (needs(&["me/h"]), Fit::Met, false),
        (needs(&["work", "home"]), Fit::Met, false),
        (needs(&["work"]), Fit::Unmet, true),
        (needs(&["work", "me/gone"]), Fit::Unmet, true),
        (needs(&["me/gone"]), Fit::Free, false),
        (needs(&[]), Fit::Free, false),
        (needs(&[COMPUTER]), Fit::Met, false),
        (needs(&["work", COMPUTER]), Fit::Met, false),
        (Place { contact: "urn:uuid:c-1".into(), ..Place::default() }, Fit::Free, false),
    ] {
        assert_eq!((home.fit(&place), home.holds_back(&place)), (fit, held), "{place:?}");
    }
    let away = here(AWAY, How::Said, true);
    assert!(away.holds_back(&needs(&["home"])) && !away.holds_back(&needs(&[])));
    let supposed = here("me/h", How::Supposed, true);
    assert_eq!((supposed.fit(&needs(&["work"])), supposed.holds_back(&needs(&["work"]))), (Fit::Unmet, false));
    let unknown = here("", How::Unknown, false);
    assert_eq!((unknown.fit(&needs(&["work"])), unknown.holds_back(&needs(&["work"]))), (Fit::Free, false));
    // On a phone, what needs a computer alone waits for one, wherever the person is.
    assert!(unknown.holds_back(&needs(&[COMPUTER])) && !unknown.holds_back(&needs(&["work", COMPUTER])));
    assert!(!here("me/h", How::Seen, false).holds_back(&needs(&["home", COMPUTER])));
    // Home declared nowhere: what the presets write for it can be done anywhere.
    let nothing = Here { at: Where { place: AWAY.into(), how: How::Seen, ..Where::default() }, book: Book::default(), computer: Some(true) };
    assert!(!nothing.holds_back(&needs(&["home"])));
}

/// What the hours say: the first range that names a place among those under way, the one value
/// outside, nothing on a day off but that value; and until when a word holds.
#[test]
fn the_hours_say_the_usual_place_and_how_long_a_word_holds() {
    let window = |start: &str, end: &str, kind: &str, place: Option<&str>| AdminWindow { day: "monday".into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: Some(kind.into()), place: place.map(str::to_string) };
    let hours = Hours { windows: vec![window("09:00", "12:00", "work", None), window("11:00", "13:00", "admin", Some("me/a")), window("14:00", "17:00", "work", Some("work"))], outside: "home".into(), off: DaysOff::default() };
    let monday = |clock: &str| at(&format!("2027-03-01T{clock}:00+00:00[UTC]"));
    assert_eq!((hours.usual(&monday("10:00")), hours.usual(&monday("11:30")), hours.usual(&monday("15:00")), hours.usual(&monday("13:30"))), (None, Some("me/a"), Some("work"), Some("home")));
    assert_eq!(hours.until(&monday("11:30")), secs(&monday("13:00")), "the last of the hours under way");
    assert_eq!(hours.until(&monday("13:30")), secs(&monday("14:00")), "the next hours");
    assert_eq!(hours.until(&monday("20:00")), secs(&at("2027-03-02T04:00:00+00:00[UTC]")), "the early morning, before the next week's hours");
    assert_eq!(hours.until(&at("2027-03-02T03:30:00+00:00[UTC]")), secs(&at("2027-03-03T04:00:00+00:00[UTC]")), "never half an hour");
    assert_eq!(Hours::default().usual(&monday("10:00")), None, "unsaid: nothing supposed");
}

/// The file: written whole, a later version's words kept, one that does not read set aside, never
/// written over; no network's name and no position in it.
#[test]
fn the_file_keeps_a_name_of_a_place_alone() {
    let dir = std::env::temp_dir().join(format!("sioul-where-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(FILE);
    let asked = std::cell::Cell::new(0);
    let network = |name: Option<&str>| {
        asked.set(asked.get() + 1);
        name.map(str::to_string)
    };
    assert!(!look(&path, &book(), "desk", || network(None), None, 1000).unwrap() && !path.exists(), "nothing seen, nothing written");
    assert!(look(&path, &book(), "desk", || network(Some("Demo-Home")), Some(Position { latitude: 10.0, longitude: 10.0, accuracy: 5.0, age: 0 }), 1000).unwrap());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("me/h") && !text.contains("Demo") && !text.contains("10.0"), "{text}");
    std::fs::write(&path, format!("later = \"kept\"\n{text}")).unwrap();
    assert!(look(&path, &book(), "desk", || network(Some("Demo-Shop")), None, 2000).unwrap());
    let read = File::load(&path);
    assert_eq!((read.seen["desk"].place.as_str(), read.other.get("later").and_then(toml::Value::as_str)), ("me/a", Some("kept")));
    std::fs::write(&path, "said = \"broken").unwrap();
    assert!(look(&path, &book(), "desk", || network(Some("Demo-Home")), None, 3000).unwrap());
    assert!(std::fs::read_dir(&dir).unwrap().flatten().any(|f| std::fs::read_to_string(f.path()).is_ok_and(|t| t == "said = \"broken")), "set aside whole");
    // No place has a network: its name is not even read.
    let before = asked.get();
    let mut me = me();
    me.places.values_mut().for_each(|p| p.networks.clear());
    let _ = look(&path, &Book::of(&me), "desk", || network(Some("Demo-Home")), None, 4000);
    assert_eq!(asked.get(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- what reads it

use crate::location::Place as Spot;
use crate::tasks::Task;
use std::collections::{BTreeMap as Map, BTreeSet as Set};

/// Work from nine to five at "work", the admin hours of the evening at home, nothing said of Friday.
fn config() -> Config {
    let mut text = String::from("case_store = \"~/Notes\"\n");
    for day in ["monday", "tuesday", "wednesday", "thursday"] {
        text.push_str(&format!("[[window]]\nday = \"{day}\"\nstart = \"09:00\"\nend = \"17:00\"\nplace = \"work\"\n"));
    }
    text.push_str("[[window]]\nday = \"friday\"\nstart = \"09:00\"\nend = \"17:00\"\n");
    toml::from_str(&text).unwrap()
}

fn job(uid: &str, mine: &[&str]) -> Task {
    Task { uid: uid.into(), title: uid.into(), estimate: 60, place: Spot { mine: mine.iter().map(|m| (*m).to_string()).collect(), ..Spot::default() }, ..Task::default() }
}

/// The plan at `now` with these places and this file.
fn planned(config: &Config, book: Book, file: File, now: &Zoned, tasks: &[Task]) -> crate::plan::Plan {
    let stand = Stand { book, file, hours: Hours::of(config), device: "desk".into(), computer: true };
    let settings = crate::plan::Settings::of_hours(&config.day_hours(), crate::areas::TaskAreas::usual()).with_stand(stand, now);
    let settings = crate::plan::Settings { now: Some(secs(now)), ..settings }.with_events(now, &[]);
    crate::plan::plan(tasks, now.date(), &settings, &Map::new(), &Set::new())
}

fn first_day(plan: &crate::plan::Plan, uid: &str) -> Option<String> {
    plan.items[uid].start.map(|d| d.to_string())
}

/// The plan lays a step where its hours are usually spent: one for home waits for the hours that do
/// not say work; one for work, one for either and one for anywhere go at once; an errand, a step
/// with an undeclared place and one that is not negotiable are never moved.
#[test]
fn the_plan_follows_the_usual_place_of_the_hours() {
    let config = config();
    // Monday morning, nothing seen.
    let now = at("2026-10-05T08:00[Europe/Paris]");
    let mut errand = job("errand", &["home"]);
    errand.place.contact = "card".into();
    let firm = Task { due: "2026-10-05".into(), non_negotiable: true, ..job("firm", &["home"]) };
    let tasks = [job("home", &["home"]), job("work", &["work"]), job("either", &["home", "me/w"]), job("any", &[]), job("gone", &["me/zz"]), job("computer", &["computer"]), errand, firm];
    let plan = planned(&config, book(), File::default(), &now, &tasks);
    assert_eq!(first_day(&plan, "home").as_deref(), Some("2026-10-09"), "Friday, whose hours say no place");
    for uid in ["work", "either", "any", "gone", "computer", "errand", "firm"] {
        assert_eq!(first_day(&plan, uid).as_deref(), Some("2026-10-05"), "{uid}");
    }
    // Seen at home during today's hours: they are spent there until they end; what needs work waits for the next day.
    let now = at("2026-10-05T10:00[Europe/Paris]");
    let mut file = File::default();
    file.see("desk", Some("me/h"), secs(&now));
    let plan = planned(&config, book(), file, &now, &tasks);
    assert_eq!((first_day(&plan, "home").as_deref(), first_day(&plan, "work").as_deref()), (Some("2026-10-05"), Some("2026-10-06")));
}

/// For somebody who declared no place, or said no usual place and named none in a task, the plan is
/// the one it was, whatever the hours and the file hold.
#[test]
fn nothing_declared_changes_nothing() {
    let mut plain = config();
    for window in &mut plain.windows {
        window.place = None;
    }
    let now = at("2026-10-05T10:00[Europe/Paris]");
    let mut seen = File::default();
    seen.see("desk", Some("me/h"), secs(&now));
    // Tasks some features make already name « home ».
    let tasks = [job("a", &["home"]), job("b", &[]), job("c", &["work"]), Task { due: "2026-10-07".into(), ..job("d", &["home"]) }];
    let as_before = crate::plan::plan(&tasks, now.date(), &crate::plan::Settings { now: Some(secs(&now)), ..crate::plan::Settings::of_hours(&plain.day_hours(), crate::areas::TaskAreas::usual()) }.with_events(&now, &[]), &Map::new(), &Set::new());
    for (config, book, file, why) in [(config(), Book::default(), seen, "no place declared"), (plain.clone(), book(), File::default(), "places, and nothing said of the hours")] {
        let plan = planned(&config, book.clone(), file.clone(), &now, &tasks);
        assert_eq!((&plan.order, &plan.next), (&as_before.order, &as_before.next), "{why}");
        for task in &tasks {
            assert_eq!(plan.items[&task.uid].start, as_before.items[&task.uid].start, "{why}: {}", task.uid);
        }
        let here = Stand { book, file, hours: Hours::of(&config), device: "desk".into(), computer: true }.here(&now);
        assert!(tasks.iter().all(|t| !here.holds_back(&t.place)), "{why}");
    }
}


/// Two computers in use in two places: each arrives once, and a device that sees nothing itself
/// takes the word of neither; what both see, since the first of them, whichever spoke last.
#[test]
fn two_computers_in_two_places_disagree_and_arrive_once() {
    let t = 1_800_000_000;
    let now = |secs: i64| jiff::Timestamp::from_second(secs).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
    let phone = |file: &File| Stand { device: "phone".into(), ..stand(file.clone()) };
    let mut file = File::default();
    file.see("desk", Some("me/h"), t);
    let mut stays = vec![file.stay.clone().unwrap().since];
    for minute in 1..=15 {
        for (id, place) in [("laptop", "me/w"), ("desk", "me/h")] {
            file.see(id, Some(place), t + minute * MIN);
            let since = file.stay.clone().unwrap().since;
            if stays.last() != Some(&since) {
                stays.push(since);
            }
        }
    }
    assert_eq!(stays, [t, t + MIN], "one arrival each");
    assert_eq!(file.stay.as_ref().map(|s| s.place.as_str()), Some("me/w"));
    let late = t + 15 * MIN;
    assert_eq!(phone(&file).at(&now(late)).how, How::Unknown, "they disagree: {file:?}");
    assert_eq!(stand(file.clone()).at(&now(late)).place, "me/h", "a device's own sight first");
    // The laptop looks no more: the one left is believed, and takes the stay back.
    file.see("desk", Some("me/h"), late + FRESH + MIN);
    assert_eq!((phone(&file).at(&now(late + FRESH + MIN)).place.as_str(), file.stay.as_ref().map(|s| s.place.as_str())), ("me/h", Some("me/h")));
    // The same sight said again changes nothing of the answer.
    let mut file = File::default();
    file.see("desk", Some("me/h"), t);
    file.see("laptop", Some("me/h"), t + MIN);
    let first = phone(&file).at(&now(t + MIN));
    for minute in 2..=60 {
        file.see(if minute % 2 == 0 { "desk" } else { "laptop" }, Some("me/h"), t + minute * MIN);
        assert_eq!(phone(&file).at(&now(t + minute * MIN)), first, "{minute}");
    }
}

/// How long what is sure lasts with nothing new, and what it says of a later moment: nothing.
#[test]
fn a_later_moment_supposes_alone() {
    let t = 1_800_000_000;
    let now = jiff::Timestamp::from_second(t).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
    let mut file = File::default();
    assert_eq!(stand(file.clone()).sure_until(&now), None);
    file.see("desk", Some("me/h"), t);
    assert_eq!(stand(file.clone()).sure_until(&now), Some(t + FRESH));
    file.say(Some("me/w"), t + 3600, t);
    let here = stand(file);
    assert_eq!(here.sure_until(&now), Some(t + 3600));
    assert_eq!(here.later().at(&now).how, How::Unknown);
}
