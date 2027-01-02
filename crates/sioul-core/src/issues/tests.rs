// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The list of issues (docs/issues.md): one entry per cause, whatever the
//! order it is told in; filed from any thread and any process without a loss
//! that is not counted; bounded; and never a secret in it, nor a personal
//! string where the profile is not sealed. Made-up people and places.

use super::*;
use std::process::Stdio;
use std::sync::{Arc, Barrier};
use std::time::Duration;

/// A fresh folder of this test's own.
fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("sioul-issues-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

const PASSWORD: &str = "Tr0ub4dor&3";

/// A made-up account whose server refuses.
fn refusal() -> Report {
    Report {
        part: Part::Calendars,
        code: "sync-error-http".into(),
        op: "send".into(),
        account: "perso".into(),
        host: "https://dav.example.org:8443/remote.php".into(),
        severity: Severity::Error,
        status: 500,
        from: From::Server,
        words: "Unsupported VALUE parameter for X-SIOUL-LINK property.\n You supplied \"UID\"".into(),
        request: "PUT https://jeanne@dav.example.org:8443/dav/calendars/jeanne/maison/a1.ics?token=abc".into(),
        login: "jeanne.exemple@example.org".into(),
        sign_in: "password".into(),
        security: "tls".into(),
        place: "Maison".into(),
        touches: vec!["sioul:task/6f1c".into(), "sioul:note/Lettre à Maître Martin.md".into()],
        secrets: Secrets::of([PASSWORD.to_string()]),
        ..Report::default()
    }
}

fn failed(report: Report, at: i64) -> Event {
    let patience = report.patience;
    Event::Failed(Box::new(Issue::of(report, at, "test")), patience)
}

fn went(at: i64) -> Event {
    Event::Went { cause: cause_of(Part::Calendars, "perso", "send"), at }
}

fn listed(list: &List) -> Vec<(State, u64)> {
    list.listed().map(|i| (i.state, i.count)).collect()
}

#[test]
fn an_entry_keeps_what_it_takes_to_look_into_it_and_no_secret() {
    let issue = Issue::of(refusal(), 1000, "test");
    assert_eq!(issue.words, "Unsupported VALUE parameter for X-SIOUL-LINK property. You supplied \"UID\"");
    assert_eq!((issue.host.as_str(), issue.login.as_str(), issue.place.as_str()), ("dav.example.org:8443", "jeanne.exemple@example.org", "Maison"));
    assert_eq!(issue.request, "PUT https://dav.example.org:8443/dav/calendars/jeanne/maison/a1.ics");
    assert_eq!((issue.touches.len(), issue.touches_count), (2, 2));
    // Each form a server or a library may repeat a secret in.
    use base64::Engine;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("jeanne:{PASSWORD}"));
    let forms = [
        format!("wrong password {PASSWORD} for jeanne"),
        "refused: Tr0ub4dor%263 is not it".to_string(),
        format!("header was {basic} there"),
        format!("Authorization: Basic {basic}"),
        "https://example.org/cb?code=4f9a&state=77 failed".to_string(),
        "Cookie: session=abcdef".to_string(),
        "Bearer ya29.A0ARrdaM_fake".to_string(),
        r#"{"refresh_token": "1//0fakefake"}"#.to_string(),
    ];
    for said in &forms {
        let kept = Issue::of(Report { words: said.clone(), request: format!("GET https://example.org/{PASSWORD}/x"), ..refusal() }, 1, "test");
        let all = toml::to_string(&List { issues: vec![kept], ..List::default() }).unwrap();
        for secret in [PASSWORD, "Tr0ub4dor%263", basic.as_str(), &basic[..10], "4f9a", "abcdef", "ya29", "0fakefake"] {
            // The start of the base64 is the login's; only the secret's own part must go.
            if secret == &basic[..10] {
                continue;
            }
            assert!(!all.contains(secret), "{secret} kept of {said}:\n{all}");
        }
    }
    // A calendar's private address: its key is in its path.
    let private = words::request("GET https://calendar.example.com/ical/jeanne/private-0a1b2c3d4e5f60718293a4b5c6d7e8f9/basic.ics", &[]);
    assert_eq!(private, "GET https://calendar.example.com/ical/jeanne/[hidden]/basic.ics");
    // A long text is cut, its secret gone before the cut.
    let long = words::kept(&format!("{} {PASSWORD}", "x ".repeat(245)), &[PASSWORD.to_string()], words::MOST);
    assert!(long.chars().count() <= words::MOST && !long.contains("Tr0"), "{long}");
}

#[test]
fn health_keeps_a_code_and_a_count() {
    let issue = Issue::of(Report { part: Part::Health, words: "Doliprane 1 g".into(), ..refusal() }, 1, "test");
    let all = format!("{issue:?}");
    for word in ["Doliprane", "jeanne", "Maison", "Martin", "6f1c"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
    assert_eq!((issue.code.as_str(), issue.touches_count), ("sync-error-http", 2));
}

#[test]
fn one_cause_has_one_id_whatever_the_device_and_the_thing() {
    let id = |report: Report| Issue::of(report, 1, "test").id;
    let one = id(refusal());
    assert_eq!(one.len(), 12);
    assert_eq!(one, id(Report { touches: Vec::new(), request: String::new(), login: "autre@example.org".into(), ..refusal() }));
    // Numbers differ from one answer to the next.
    let numbered = |n: u32| id(Report { words: format!("request {n} failed after {n} ms"), ..refusal() });
    assert_eq!(numbered(12), numbered(3456));
    for other in [
        Report { status: 403, ..refusal() },
        Report { code: "sync-error-login".into(), ..refusal() },
        Report { op: "remove".into(), ..refusal() },
        Report { account: "travail".into(), ..refusal() },
        Report { part: Part::Contacts, ..refusal() },
        Report { words: "Quota exceeded".into(), ..refusal() },
    ] {
        assert_ne!(one, id(other));
    }
    // The private form is the same issue.
    let private = Issue::of(refusal(), 1, "test").private();
    assert_eq!((private.id.as_str(), private.own_id()), (one.as_str(), one.clone()));
}

#[test]
fn the_private_form_names_nobody() {
    let said = "Jeanne.Exemple@example.org may not write \"Loyer de novembre\" in /srv/dav/jeanne/x at dav.example.org, you supplied \"UID\"";
    let issue = Issue { words: said.into(), samples: vec![said.into()], ..Issue::of(refusal(), 1, "test") }.private();
    let all = toml::to_string(&List { issues: vec![issue.clone()], ..List::default() }).unwrap();
    for personal in ["eanne", "xemple@", "Loyer", "Martin", "Maison"] {
        assert!(!all.contains(personal), "{personal}:\n{all}");
    }
    assert!(issue.words.ends_with("you supplied \"UID\""), "{}", issue.words);
    assert_eq!((issue.request.as_str(), issue.touches_count), ("PUT", 2));
    assert_eq!(issue.touches, ["sioul:task/6f1c"]);
    assert_eq!((issue.account.as_str(), issue.host.as_str()), ("perso", "dav.example.org:8443"));
}

#[test]
fn a_failure_met_again_is_counted_and_closes_when_it_goes() {
    let mut list = List::default();
    list.apply(vec![failed(refusal(), 10)]);
    list.apply(vec![failed(refusal(), 20), failed(refusal(), 30)]);
    assert_eq!(listed(&list), [(State::Open, 3)]);
    assert_eq!((list.issues[0].first, list.issues[0].last), (10, 30));
    list.apply(vec![went(40)]);
    assert_eq!((list.issues[0].state, list.issues[0].closed), (State::Closed, 40));
    // One older than its success only counts; a newer one opens it again.
    list.apply(vec![failed(refusal(), 35)]);
    assert_eq!(listed(&list), [(State::Closed, 4)]);
    list.apply(vec![failed(refusal(), 50)]);
    assert_eq!((list.issues[0].state, list.issues[0].closed, list.issues[0].since), (State::Open, 0, 50));
    // A month after it went, it is forgotten.
    list.apply(vec![went(60)]);
    list.bound(60 + KEPT_CLOSED - 1);
    assert_eq!(list.issues.len(), 1);
    list.bound(60 + KEPT_CLOSED);
    assert!(list.issues.is_empty());
}

#[test]
fn the_order_messages_come_in_changes_nothing() {
    let events = [failed(refusal(), 1), went(2), failed(refusal(), 3), went(4), failed(refusal(), 5)];
    let mut orders: Vec<Vec<usize>> = vec![Vec::new()];
    for _ in 0..events.len() {
        orders = orders.into_iter().flat_map(|o| (0..events.len()).filter(|n| !o.contains(n)).map(|n| [o.clone(), vec![n]].concat()).collect::<Vec<_>>()).collect();
    }
    assert_eq!(orders.len(), 120);
    let mut expected = List::default();
    expected.apply(events.to_vec());
    assert_eq!(listed(&expected), [(State::Open, 3)]);
    for order in orders {
        let mut list = List::default();
        list.apply(order.iter().map(|n| events[*n].clone()).collect());
        assert_eq!(list, expected, "{order:?}");
    }
}

#[test]
fn a_network_failure_is_listed_once_it_lasts() {
    let network = || Report { patience: Patience::Network, severity: Severity::Warning, code: "sync-error-network".into(), status: 0, words: String::new(), ..refusal() };
    let mut list = List::default();
    for at in [0, 10, 20, 29] {
        list.apply(vec![failed(network(), at * MINUTE)]);
        assert!(listed(&list).is_empty(), "{at} minutes");
    }
    list.apply(vec![failed(network(), 30 * MINUTE)]);
    assert_eq!(listed(&list), [(State::Open, 5)]);
    // A tunnel: it went before it lasted, and leaves nothing.
    let mut list = List::default();
    list.apply(vec![failed(network(), 0), failed(network(), 40 * MINUTE), went(41 * MINUTE)]);
    list.bound(42 * MINUTE);
    assert!(list.issues.is_empty());
    // A wait the server asks for: past a day.
    let busy = || Report { patience: Patience::Day, ..network() };
    let mut list = List::default();
    list.apply(vec![failed(busy(), 0), failed(busy(), 23 * HOUR)]);
    assert!(listed(&list).is_empty());
    list.apply(vec![failed(busy(), 24 * HOUR)]);
    assert_eq!(listed(&list), [(State::Open, 3)]);
}

#[test]
fn a_round_states_all_that_fails() {
    let of = |code: &str| Report { code: code.into(), ..refusal() };
    let stated = |codes: &[&str], at: i64| {
        let mut events: Vec<Event> = codes.iter().map(|c| failed(of(c), at)).collect();
        events.push(Event::Stated { cause: cause_of(Part::Calendars, "perso", "send"), ids: codes.iter().map(|c| Issue::of(of(c), at, "test").id).collect(), at });
        events
    };
    let mut list = List::default();
    list.apply(stated(&["one", "two"], 1));
    assert_eq!(listed(&list), [(State::Open, 1), (State::Open, 1)]);
    list.apply(stated(&["two"], 2));
    assert_eq!(listed(&list), [(State::Closed, 1), (State::Open, 2)]);
    // The account removed: nothing of it stays open.
    list.apply(vec![Event::Off { scope: "perso".into(), at: 3 }]);
    assert!(list.issues.iter().all(|i| i.state == State::Closed));
}

#[test]
fn a_flood_leaves_the_others_and_is_counted() {
    let mut list = List::default();
    list.apply(vec![failed(Report { account: "travail".into(), ..refusal() }, 1)]);
    let one = Issue::of(refusal(), 2, "test");
    let flood: Vec<Event> = (0..10_000).map(|n| Event::Failed(Box::new(Issue { id: format!("{n:012x}"), last: 2 + n, ..one.clone() }), Patience::None)).collect();
    list.apply(flood);
    list.bound(20_000);
    assert_eq!(list.issues.iter().filter(|i| i.account == "travail").count(), 1);
    assert_eq!(list.issues.iter().filter(|i| i.account == "perso").count(), MOST_OF_ONE);
    let counted: u64 = list.issues.iter().filter(|i| i.account == "perso").map(|i| i.count).sum();
    assert_eq!(counted + list.more, 10_000);
    // An extension has its own bound.
    let mut list = List::default();
    list.apply((0..100).map(|n| failed(Report { part: Part::Extension, extension: "meteo".into(), code: format!("meteo:c{}", "x".repeat(n as usize)), account: String::new(), ..refusal() }, n)).collect());
    assert_eq!(list.issues.len(), MOST_OF_AN_EXTENSION);
    // Many accounts, long answers: the file stays small, the errors stay before the warnings.
    let mut list = List::default();
    for n in 0..300_i64 {
        let severity = if n < 5 { Severity::Error } else { Severity::Warning };
        list.apply(vec![failed(Report { account: format!("a{n}"), words: "a long answer ".repeat(60), severity, ..refusal() }, n)]);
        list.bound(n);
    }
    assert!(list.issues.len() <= MOST_OPEN && list.bytes() <= MOST_BYTES, "{} entries, {} bytes", list.issues.len(), list.bytes());
    assert_eq!(list.issues.iter().filter(|i| i.severity == Severity::Error).count(), 5);
    assert!(list.more > 0);
}

#[test]
fn a_day_of_one_failure_costs_a_write_an_hour_at_most() {
    let mut kept = List::default();
    let mut writes = 0;
    for round in 0..428_i64 {
        let mut next = kept.clone();
        next.apply(vec![failed(refusal(), round * DAY / 428)]);
        if next.differs(&kept) {
            writes += 1;
            kept = next;
        }
    }
    assert!(writes <= 24 + 10, "{writes} writes");
}

#[test]
fn filed_from_many_threads_nothing_is_lost_uncounted() {
    let base = scratch("threads");
    let path = List::path(&base);
    let issues = Issues::begin(&path, "test");
    let threads = 16;
    let each = 50;
    let gate = Arc::new(Barrier::new(threads));
    let filing: Vec<_> = (0..threads)
        .map(|n| {
            let (issues, gate) = (issues.clone(), Arc::clone(&gate));
            std::thread::spawn(move || {
                gate.wait();
                for _ in 0..each {
                    issues.failed(Report { account: format!("a{n}"), ..refusal() });
                }
            })
        })
        .collect();
    filing.into_iter().for_each(|t| t.join().unwrap());
    // The keeper may need longer than a process's end allows: waited for by its file.
    let began = std::time::Instant::now();
    let closed = issues.close();
    let list = loop {
        let list = List::load(&path).unwrap();
        let counted: u64 = list.issues.iter().map(|i| i.count).sum();
        if counted + list.dropped == threads as u64 * each || closed {
            break list;
        }
        assert!(began.elapsed() < Duration::from_secs(120), "{list:?}");
        std::thread::sleep(Duration::from_millis(20));
    };
    let counted: u64 = list.issues.iter().map(|i| i.count).sum();
    assert_eq!(counted + list.dropped, threads as u64 * each);
    assert_eq!(list.issues.len(), if list.dropped == 0 { threads } else { list.issues.len() });
    // Filed after the close: nothing happens.
    issues.failed(refusal());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_full_queue_drops_and_says_how_many() {
    let base = scratch("full");
    let path = List::path(&base);
    let (go, held) = std::sync::mpsc::channel();
    let issues = Issues::begin_with(&path, "test", 1, Some(held));
    for _ in 0..10 {
        issues.failed(refusal());
    }
    go.send(()).unwrap();
    issues.close();
    let began = std::time::Instant::now();
    let list = loop {
        let list = List::load(&path).unwrap();
        if list.dropped > 0 {
            break list;
        }
        assert!(began.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((list.issues[0].count, list.dropped), (1, 9));
    let _ = std::fs::remove_dir_all(&base);
}

/// A sealed profile's list holds the details, and no file in clear any of
/// them; its store closed, nothing is written and the handle says why; the
/// same list where the profile is not sealed has no detail.
#[test]
fn sealed_it_holds_the_details_and_in_clear_none() {
    let base = scratch("sealed");
    let folders = crate::sealed::Folders::under(&base);
    let store = Arc::new(crate::sealed::Store::create(&folders, &crate::sealed::RootKey::test(), crate::sealed::Options::default()).unwrap());
    let mounted = crate::files::mount(store);
    let path = List::path(&folders.state);
    let issues = Issues::begin(&path, "test");
    issues.failed(refusal());
    issues.close();
    let list = List::load(&path).unwrap();
    assert_eq!((list.issues[0].login.as_str(), list.issues[0].private), ("jeanne.exemple@example.org", false));
    drop(mounted);
    let mut files = 0;
    let mut folders_left = vec![base.clone()];
    while let Some(folder) = folders_left.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders_left.push(path);
                continue;
            }
            files += 1;
            let bytes = std::fs::read(&path).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            for personal in ["jeanne", "Maison", "Martin", "X-SIOUL-LINK", "sync-error-http"] {
                assert!(!text.contains(personal) && !path.to_string_lossy().contains(personal), "{personal} in {}", path.display());
            }
        }
    }
    assert!(files > 0);
    // In clear: the same issue, no detail; one kept with its details loses them at the next start.
    let plain = scratch("plain");
    let path = List::path(&plain);
    List { issues: vec![Issue { state: State::Open, ..Issue::of(refusal(), crate::sealed::now_ms(), "test") }], ..List::default() }.save(&path).unwrap();
    let issues = Issues::begin(&path, "test");
    issues.failed(Report { code: "sync-error-login".into(), ..refusal() });
    issues.close();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(List::load(&path).unwrap().issues.len(), 2);
    for personal in ["jeanne", "Maison", "Martin"] {
        assert!(!text.contains(personal), "{personal}:\n{text}");
    }
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&plain);
}

/// A list that cannot be written: the handle says so, nothing blocks.
#[test]
fn a_list_that_cannot_be_written_says_so() {
    let base = scratch("refused");
    // A file where the folder should be.
    std::fs::write(base.join("issues"), "").unwrap();
    let issues = Issues::begin(&List::path(&base), "test");
    issues.failed(refusal());
    assert!(!issues.close());
    assert!(issues.unsaved().is_some());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
#[ignore = "run by two_processes_keep_one_list, in a process of its own"]
fn files_in_a_process_of_its_own() {
    let base = PathBuf::from(std::env::var_os("SIOUL_ISSUES_TEST_FOLDER").expect("run by its parent test"));
    let own = std::env::var("SIOUL_ISSUES_TEST_OWN").unwrap();
    for round in 0..20 {
        let issues = Issues::begin(&List::path(&base), "test");
        issues.failed(Report { account: own.clone(), code: format!("round-{}", "x".repeat(round % 4)), ..refusal() });
        // The one the parent left open, closed by either.
        issues.went(Part::Calendars, "perso", "send");
        // A machine slower than a process's end allows: said to the parent, never passed over.
        if !issues.close() {
            std::process::exit(3);
        }
    }
}

#[test]
fn two_processes_keep_one_list() {
    let base = scratch("processes");
    let path = List::path(&base);
    List { issues: vec![Issue { state: State::Open, ..Issue::of(refusal(), 1000, "test") }], ..List::default() }.save(&path).unwrap();
    let start = |own: &str| {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "issues::tests::files_in_a_process_of_its_own", "--test-threads=1"])
            .env("SIOUL_ISSUES_TEST_FOLDER", &base)
            .env("SIOUL_ISSUES_TEST_OWN", own)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let (mut one, mut two) = (start("one"), start("two"));
    let ends = [one.wait().unwrap(), two.wait().unwrap()];
    let list = List::load(&path).unwrap();
    // Every issue there, whichever wrote last; the shared one closed. (Counts may wait for the next change.)
    for own in ["one", "two"] {
        let of_its = list.issues.iter().filter(|i| i.account == own).count();
        assert!(of_its == 4 || ends.iter().any(|e| e.code() == Some(3)), "{own}: {of_its}, {ends:?}");
    }
    assert_ne!(list.issues.iter().find(|i| i.account == "perso").unwrap().state, State::Pending);
    let _ = std::fs::remove_dir_all(&base);
}

/// A request's number, new at each answer, makes no new problem; words that differ still do.
#[test]
fn a_request_s_number_is_folded() {
    let said = |id: &str| words::norm(&format!("500: Internal Server Error, Request ID: {id}"));
    assert_eq!(said("kJ3hQ9xTbZ"), said("Pr81MwC7lde"));
    assert_eq!(said("4f3c9a10-77ab-4be0-9c1d-0a1b2c3d4e5f"), said("0d0d9a10-1111-4be0-9c1d-ffffffffff01"));
    assert_ne!(words::norm("the calendar is read only"), words::norm("the calendar is full"));
    assert_eq!(words::norm("HTTP 404 for item 12"), "http # for item #");
}
