// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The list of what needs fixing, read whole (docs/issues.md): what has its
//! own place is read there and leaves with it; one cause is one entry,
//! whatever the number of things it stops; what others read names nobody.
//! Made-up people and servers.

use super::*;
use crate::devices::Entry;
use crate::hostclock::LoginRefused;
use sioul_core::refused::Refusal;

const DAY: i64 = 86_400;
const NOW: i64 = 1_800_000_000;

fn config() -> Config {
    toml::from_str(
        r#"
[[account]]
id = "cloud"
kind = "dav"
address = "jeanne.exemple@example.org"
username = "jeanne"
url = "https://cloud.example.org/remote.php/dav"
[[account]]
id = "perso"
kind = "imap"
address = "jeanne.exemple@example.org"
host = "imap.example.org"
port = 993
"#,
    )
    .unwrap()
}

fn account(id: &str) -> Account {
    config().accounts.into_iter().find(|a| a.id == id).unwrap()
}

fn refusal(n: usize) -> Refusal {
    Refusal {
        account: "cloud".into(),
        place: Place::Calendars,
        collection: "maison".into(),
        file: format!("{n}.ics"),
        uid: format!("uid-{n}"),
        what: "task".into(),
        title: "Loyer de novembre".into(),
        tried: Tried::Send,
        status: 500,
        words: "Unsupported VALUE parameter for X-SIOUL-LINK property. You supplied \"UID\"".into(),
        request: format!("PUT https://cloud.example.org/remote.php/dav/calendars/jeanne/maison/{n}.ics"),
    }
}

/// Forty-eight items that one server refuses with one answer are one issue,
/// which goes with its last item; another answer is another issue.
#[test]
fn one_answer_of_one_server_is_one_issue() {
    let mut log = Log::default();
    for round in 0..3 {
        for n in 0..48 {
            log.refused(refusal(n), NOW + round * 900);
        }
    }
    let issues = of_refusals(&log, &config());
    let [issue] = issues.as_slice() else { panic!("{issues:?}") };
    assert_eq!((issue.count, issue.touches_count, issue.touches.len(), issue.status), (144, 48, 48, 500));
    assert_eq!((issue.first, issue.last), (NOW * 1000, (NOW + 1800) * 1000));
    assert_eq!((issue.host.as_str(), issue.login.as_str(), issue.sign_in.as_str()), ("cloud.example.org:443", "jeanne", "password"));
    assert_eq!((issue.code.as_str(), issue.home.as_str(), issue.retries), ("refused-cause-server-error-new", "refused", true));
    assert_eq!(likely(issue).0, "sioul");
    assert_eq!(ways(issue), ["retry", "as-new", "move", "keep-here", "open", "remove-here"]);
    // Never the title of what did not go.
    assert!(!format!("{issue:?}").contains("Loyer"), "{issue:?}");
    log.refused(Refusal { status: 403, words: String::new(), ..refusal(0) }, NOW + 2000);
    assert_eq!(of_refusals(&log, &config()).len(), 2);
    log.entries.clear();
    assert!(of_refusals(&log, &config()).is_empty());
    // The network, and a busy server: only once it lasts.
    let mut log = Log::default();
    log.refused(Refusal { status: 0, ..refusal(1) }, NOW);
    log.refused(Refusal { status: 503, ..refusal(2) }, NOW);
    assert!(of_refusals(&log, &config()).is_empty());
    for at in [900, 1800, DAY] {
        log.refused(Refusal { status: 0, ..refusal(1) }, NOW + at);
        log.refused(Refusal { status: 503, ..refusal(2) }, NOW + at);
    }
    assert_eq!(of_refusals(&log, &config()).len(), 2);
}

/// What a sync's error files: its request and status told apart from the
/// server's words, no title, nothing for what has its own place.
#[test]
fn an_error_files_what_it_says_and_no_title() {
    let cloud = account("cloud");
    let filed = |error: SyncError| of_error(Part::Calendars, "sync", &cloud, &error);
    let server = filed(SyncError::Server("PROPFIND https://cloud.example.org/remote.php/dav/calendars/jeanne/: 502: Bad Gateway".into())).unwrap();
    assert_eq!((server.status, server.words.as_str(), server.request.as_str()), (502, "Bad Gateway", "PROPFIND https://cloud.example.org/remote.php/dav/calendars/jeanne/"));
    assert_eq!((server.severity, server.from), (Severity::Error, From::Server));
    let network = filed(SyncError::Network("timed out".into())).unwrap();
    assert_eq!((network.severity, network.patience, network.retries), (Severity::Warning, Patience::Network, true));
    let wait = filed(SyncError::Wait { host: "cloud.example.org:443".into(), until: NOW, status: 429 }).unwrap();
    assert_eq!((wait.patience, wait.next, wait.status), (Patience::Day, NOW, 429));
    let login = of_error(Part::Mail, "fetch", &account("perso"), &SyncError::Login("[AUTHENTICATIONFAILED] no".into())).unwrap();
    assert_eq!((login.code.as_str(), login.host.as_str(), login.login.as_str(), login.security.as_str()), ("sync-error-login", "imap.example.org:993", "jeanne.exemple@example.org", "tls"));
    for titled in ["sync-said-refused", "sync-said-refused-dates", "sync-said-not-taken", "sync-said-waiting"] {
        assert!(filed(SyncError::Said(titled, "Loyer de novembre".into())).is_none(), "{titled}");
    }
    assert!(filed(SyncError::Refused("jeanne.exemple@example.org: unknown".into())).is_none());
}

#[test]
fn a_refused_login_an_extension_s_problem_a_crash_and_a_silent_device_are_read_where_they_are() {
    let refused = LoginRefused { host: "imap.example.org:993".into(), login: "jeanne.exemple@example.org".into(), at: NOW, said: "Invalid credentials".into() };
    let logins = of_logins(&[refused], &config());
    assert_eq!((logins[0].account.as_str(), logins[0].code.as_str(), logins[0].part), ("perso", "sync-error-login", Part::Mail));
    // Extensions: the enabled ones with a problem.
    let state: extensions::State = {
        let mut state = extensions::State::default();
        for (id, problem) in [("meteo", Some("changed")), ("ecole", None)] {
            let offer: sioul_core::extensions::manifest::Offer = toml::from_str(&format!("id = \"{id}\"\nversion = \"1.2.0\"\ninterface = 1\nbrings = [\"agenda\"]\nfile = \"{id}-1.2.0.wasm\"\nsha256 = \"00\"\n[name]\nen = \"{id}\"\nfr = \"{id}\"\n[about]\nen = \"\"\nfr = \"\"\n")).unwrap();
            let mut installed = extensions::Installed::new(offer);
            installed.note_problem(problem.map(str::to_string), "status 406 from api.example.com");
            installed.last_run = NOW;
            state.extensions.push(installed);
        }
        state
    };
    let found = of_extensions(&state);
    let [meteo] = found.as_slice() else { panic!("{found:?}") };
    assert_eq!((meteo.extension.as_str(), meteo.version.as_str(), meteo.code.as_str(), meteo.words.as_str()), ("meteo", "1.2.0", "extension-problem-changed", "status 406 from api.example.com"));
    assert_eq!(likely(meteo).0, "extension:meteo");
    // The same from the window that met it: one entry.
    assert_eq!(Issue::of(of_problem("meteo", "1.3.0", "changed", "status 406 from api.example.com"), 1, "window").id, meteo.id);
    // Two crashes of one place are one issue, open two weeks.
    let dir = std::env::temp_dir().join(format!("sioul-issues-crashes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for day in ["20270113", "20270114"] {
        std::fs::write(dir.join(format!("crash-{day}-080000.txt")), "Sioul stopped.\nSioul 0.8.0 (abc) on linux x86_64.\n\nError:\n  Rust panic on the thread main at crates/sioul-app/src/mail.rs:120:5: a test\n").unwrap();
    }
    let crashes = of_crashes(&dir, crash_time("crash-20270115-080000.txt").unwrap());
    let [crash] = crashes.as_slice() else { panic!("{crashes:?}") };
    assert_eq!((crash.count, crash.state, crash.sioul.as_str()), (2, State::Open, "0.8.0 (abc)"));
    assert_eq!(crash.touches, ["log/crash-20270113-080000.txt", "log/crash-20270114-080000.txt"]);
    assert_eq!(of_crashes(&dir, crash_time("crash-20270214-080000.txt").unwrap())[0].state, State::Closed);
    let _ = std::fs::remove_dir_all(&dir);
    // A device of the sharing not heard for a day, never one said off.
    let mut peers = Peers::default();
    for (id, ago) in [("phone", 2 * DAY), ("tablet", 60), ("gone", 30 * DAY)] {
        let mut seen = crate::peers::PeerSeen { entry: Some(Entry { name: format!("My {id}"), ..Entry::default() }), ..Default::default() };
        seen.peer.heard = NOW - ago;
        peers.peers.insert(id.into(), seen);
    }
    let silent = of_silent(&peers, NOW);
    assert_eq!(silent.iter().map(|i| i.place.as_str()).collect::<Vec<_>>(), ["My phone"]);
    peers.peers.get_mut("phone").unwrap().off = Some(crate::peers::Mark::default());
    assert!(of_silent(&peers, NOW).is_empty());
}

fn open(code: &str) -> Issue {
    Issue { state: State::Open, ..Issue::of(Report { code: code.into(), words: "refused for Jeanne".into(), ..of_account(&account("cloud")) }, NOW * 1000, "window") }
}

/// What a device says in its entry: sixteen short issues at most, said again
/// when the set changes, once an hour at most; an older Sioul's entry says none.
#[test]
fn a_device_says_its_issues_in_its_entry_seldom_and_short() {
    let issues: Vec<Issue> = (0..40).map(|n| Issue { samples: vec!["another".into()], ..open(&format!("code-{}", "x".repeat(n))) }).collect();
    let mut listed = Listed { issues, ..Listed::default() };
    let short = said(&listed);
    assert_eq!(short.len(), SAID_MOST);
    assert!(short.iter().all(|i| i.samples.is_empty() && i.login == "jeanne"));
    let mut entry = Entry { working: true, ..Entry::default() };
    say_in_entry(&mut entry, short.clone(), NOW);
    assert_eq!((entry.issues.as_ref().unwrap().len(), entry.issues_at), (SAID_MOST, NOW));
    // A count alone, for a day of rounds: a few writings, not one a round.
    let mut writings = 0;
    for round in 1..=96 {
        let counted: Vec<Issue> = short.iter().map(|i| Issue { count: round, last: i.last + round as i64, ..i.clone() }).collect();
        let before = entry.issues_at;
        say_in_entry(&mut entry, counted, NOW + round as i64 * 900);
        writings += usize::from(entry.issues_at != before);
    }
    assert_eq!(writings, 4);
    // The set changes: said, an hour after the last at the earliest.
    let at = entry.issues_at;
    say_in_entry(&mut entry, Vec::new(), at + 60);
    assert_eq!(entry.issues.as_ref().unwrap().len(), SAID_MOST);
    say_in_entry(&mut entry, Vec::new(), at + SAID_AGAIN);
    assert_eq!(entry.issues, Some(Vec::new()));
    // Its size: well within an entry's bound.
    let whole = Entry { issues: Some(short), ..entry };
    assert!(serde_json::to_string(&whole).unwrap().len() < 24 << 10);
    let older: Entry = toml::from_str("id = \"p\"\nworking = true\n").unwrap();
    assert_eq!(older.issues, None);
    // From a profile that is not sealed: no detail.
    listed.private = true;
    assert!(said(&listed).iter().all(|i| i.login.is_empty() && i.private));
}

/// What is copied for someone else names nobody and nothing; the text and
/// the JSON of the whole list hold every field.
#[test]
fn a_report_for_others_names_nobody() {
    let tr = Translator::new("en");
    let mut log = Log::default();
    log.refused(Refusal { words: "jeanne may not write \"Loyer de novembre\" on cloud.example.org, see https://cloud.example.org/x?token=abc".into(), ..refusal(1) }, NOW);
    let mut issues = of_refusals(&log, &config());
    issues.push(Issue { state: State::Open, place: "Maison".into(), samples: vec!["another for jeanne.exemple@example.org".into()], ..open("sync-error-login") });
    issues.extend(of_silent(&{
        let mut peers = Peers::default();
        let mut seen = crate::peers::PeerSeen { entry: Some(Entry { name: "Jeanne's phone".into(), ..Entry::default() }), ..Default::default() };
        seen.peer.heard = NOW - 2 * DAY;
        peers.peers.insert("c0ffee00-1111".into(), seen);
        peers
    }, NOW));
    let lists = vec![Listed { device: "d1".into(), name: "jeanne-laptop".into(), here: true, issues, ..Listed::default() }];
    let whole = text(&tr, &lists, |_| true);
    for said in ["jeanne", "cloud.example.org", "Maison", "sioul:task/uid-1", "PUT https://cloud.example.org"] {
        assert!(whole.contains(said), "{said}:\n{whole}");
    }
    assert!(!whole.contains("token=abc") && !whole.contains("title"), "{whole}");
    let others = for_others(&lists);
    let copied = format!("{}\n{}", text(&tr, &others, |_| true), json(&tr, &others, |_| true));
    for personal in ["eanne", "xemple@", "Loyer", "Maison", "cloud.example", "imap.example", "uid-1", "c0ffee", "laptop", "\"cloud\"", ": cloud"] {
        assert!(!copied.contains(personal), "{personal}:\n{copied}");
    }
    assert!(copied.contains("<account 1>") && copied.contains("<server 1>"), "{copied}");
}

/// One issue on two devices is one entry of the JSON, each device's count in it.
#[test]
fn the_same_issue_on_two_devices_is_one_entry() {
    let tr = Translator::new("en");
    let here = Listed { device: "c".into(), name: "computer".into(), here: true, issues: vec![open("sync-error-login")], ..Listed::default() };
    let phone = Listed { device: "p".into(), name: "phone".into(), heard: NOW, issues: vec![Issue { count: 7, ..open("sync-error-login") }], ..Listed::default() };
    let older = Listed { device: "o".into(), name: "tablet".into(), sioul: "0.7.0".into(), silent: true, ..Listed::default() };
    let data = json(&tr, &[here, phone, older], |_| true);
    assert_eq!(data["issues"].as_array().unwrap().len(), 1);
    let seen = data["issues"][0]["seen"].as_array().unwrap();
    assert_eq!((seen.len(), seen[1]["count"].as_u64(), seen[1]["name"].as_str()), (2, Some(7), Some("phone")));
    assert_eq!(data["devices"][2]["says"], serde_json::Value::Null, "an older Sioul says nothing, never « nothing to look at »");
}

/// Every code this module gives a message of its own has one in English and
/// in French, and each field and each part too.
#[test]
fn every_word_has_its_message() {
    for language in ["en", "fr"] {
        let tr = Translator::new(language);
        let mut issue = Issue { samples: vec!["a".into()], held: 1, status: 500, private: true, version: "1".into(), extension: "x".into(), process: "window".into(), place: "p".into(), request: "PUT x".into(), touches: vec!["t".into()], touches_count: 3, ..open("sync-error-login") };
        issue.sioul = "0.8.0".into();
        let mut names: Vec<String> = fields(&tr, &issue).into_iter().flat_map(|(name, value)| [name, value]).collect();
        issue.from = From::Server;
        for part in Part::ALL {
            names.extend(fields(&tr, &Issue { part, ..issue.clone() }).into_iter().map(|(_, value)| value));
        }
        for (word, _) in EXTENSION_PROBLEMS {
            names.push(says(&tr, &Issue { part: Part::Extension, code: extension_code(word).into(), ..open("x") }));
        }
        for code in ["issue-crash", "issue-error-met", "issue-device-silent", "refused-cause-gone", "meteo:late", "a-newer-code"] {
            names.push(says(&tr, &Issue { extension: "meteo".into(), code: code.into(), ..open("x") }));
        }
        for name in names {
            assert!(!name.starts_with("issue-") && !name.starts_with("extension-") && !name.contains("{$"), "{language}: {name}");
        }
    }
}

/// An exchange's problems, one for each code with what it touches; what is no
/// failure is none; what is in the health's files names nothing.
#[test]
fn an_exchange_says_each_code_once() {
    let said = |codes: &[&str]| of_exchange(&codes.iter().map(|c| (*c).to_string()).collect::<Vec<_>>());
    let all = said(&["share-too-big:files/notes/plan.md", "share-too-big:files/papers/scan.pdf", "share-busy", "share-vanished:files/notes/:20", "share-emptied:data/health.toml", "share-host-full:12000000:17800000"]);
    assert_eq!(all.iter().map(|r| (r.part, r.code.as_str(), r.touches_count)).collect::<Vec<_>>(), [(Part::Sharing, "share-host-full", 0), (Part::Sharing, "share-too-big", 2), (Part::Health, "share-emptied", 1)]);
    assert_eq!(all[1].touches, ["sioul:note/plan.md", "files/papers/scan.pdf"]);
    assert!(all[2].touches.is_empty() && all[2].words.is_empty(), "{:?}", all[2]);
    let en = i18n::Translator::new("en");
    let full = Issue::of(all[0].clone(), 1, "test");
    assert!(says(&en, &full).contains("12 MB") && says(&en, &full).contains("18 MB"), "{}", says(&en, &full));
    let stopped = said(&["the disk is gone: input/output error"]);
    assert_eq!((stopped[0].code.as_str(), stopped[0].words.as_str()), ("issue-exchange-stopped", "the disk is gone: input/output error"));
    let newer = Issue::of(said(&["share-newer:settings"]).remove(0), 1, "test");
    assert!(!says(&en, &newer).contains("{"), "{}", says(&en, &newer));
}

/// Sioul's own link to the sharing folder: a side that went says none, so that what failed before closes.
#[test]
fn the_link_to_the_folder_s_server_says_each_side() {
    let mut state = crate::remote::State { url: "https://cloud.example.org/remote.php/dav/files/jeanne/Sioul/".into(), account: "cloud".into(), ..Default::default() };
    let sending = crate::remote::Sending { said: "network:cloud.example.org".into(), ..Default::default() };
    let sides = of_link(&state, &sending);
    assert_eq!(sides.iter().map(|(op, scope, all)| (*op, scope.as_str(), all.len())).collect::<Vec<_>>(), [("fetch", "cloud", 0), ("send", "cloud", 1)]);
    let issue = Issue::of(sides[1].2[0].clone(), 1, "test");
    let line = says(&i18n::Translator::new("en"), &issue);
    assert!(line.contains("cloud.example.org") && line.contains("could not be reached"), "{line}");
    state.url.clear();
    assert!(of_link(&state, &sending).is_empty(), "no server, nothing said");
}

/// The calendars that fail the same way are one report; a book of contacts is another part's.
#[test]
fn calendars_that_fail_alike_are_one_report() {
    use sioul_core::vdir::Kind;
    let failed = vec![(Kind::Calendars, "a".to_string(), SyncError::Server("PUT https://cloud.example.org/a: 500: no".into())), (Kind::Calendars, "b".to_string(), SyncError::Server("PUT https://cloud.example.org/b: 500: no".into())), (Kind::Contacts, "c".to_string(), SyncError::Network("timed out".into()))];
    let [(first, calendars), (second, books)] = of_collections(&account("cloud"), &failed, |id| format!("calendar {id}"));
    assert_eq!((first, calendars.len(), calendars[0].touches_count, second, books.len()), (Part::Calendars, 1, 2, Part::Contacts, 1));
    assert_eq!(calendars[0].status, 500);
}

/// What an extension files is its own, by its code: one issue whatever its
/// words say each time, closed by a refresh that no longer says it, and
/// handed back to it alone.
#[test]
fn an_extension_s_own_issues_are_its_own() {
    let folder = std::env::temp_dir().join(format!("sioul-issues-of-an-extension-{}", std::process::id()));
    let path = List::path(&folder);
    let said = |code: &str, words: &str| sioul_core::extensions::reply::IssueReply { code: code.into(), error: true, words: words.into(), touches: vec!["shift-4".into()], retries: true };
    let issues = sioul_core::issues::Issues::begin(&path, "extension");
    let whole = |list: &[sioul_core::extensions::reply::IssueReply], more| issues.stated(Part::Extension, "shifts", "issues", of_said("shifts", "1.4", list, more));
    whole(&[said("feed-refused", "the week of the 4th: 406"), said("slow", "took a minute")], 0);
    whole(&[said("feed-refused", "the week of the 11th: 406")], 2);
    issues.failed(Report { ..of_problem("other", "2.0", "changed", "") });
    issues.failed(Report { ..of_problem("shifts", "1.4", "changed", "the page moved") });
    assert!(issues.close());
    let list = List::load(&path).unwrap();
    let of = |code: &str| list.listed().find(|i| i.code == code).unwrap_or_else(|| panic!("{code}: {list:?}"));
    let refused = of("shifts:feed-refused");
    assert_eq!((refused.count, refused.version.as_str(), refused.touches_count), (2, "1.4", 1));
    assert_eq!(of_said("shifts", "1.4", &[said("slow", "")], 0)[0].touches, ["shifts:shift-4"], "under its own id, never an address of Sioul's");
    assert_eq!(of("shifts:slow").state, State::Closed);
    assert_eq!(of("shifts:too-many").touches_count, 2);
    let known = carried(&list, "shifts");
    let codes: Vec<(&str, &str)> = known.iter().map(|k| (k.code.as_str(), k.by)).collect();
    assert_eq!(codes.len(), 3, "{codes:?}");
    assert!(codes.contains(&("feed-refused", "extension")) && codes.contains(&("extension-problem-changed", "sioul")), "{codes:?}");
    assert!(carried(&list, "nobody").is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}
