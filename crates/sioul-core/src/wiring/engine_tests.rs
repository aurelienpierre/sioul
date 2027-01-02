// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The engine: once on every device (two stand-in devices, one task, the
//! same bytes; an act undone on one taken back on the other, even before the
//! record travelled), the guards (a first fetch, what came before the rule,
//! mail more than a week old, mail set aside, held in the screener or
//! unproven, your own mail), the chain, the preview that writes nothing,
//! each of the five actions, what a rule makes kept with its message's
//! project and never given a code, the ties arriving mail takes to its
//! project, pending refusals tried again, and
//! attachments kept as papers (once across two devices, two files of one
//! name, hostile names, a phone keeping unchecked and a computer refusing,
//! types read from the bytes, Undo). Invented names only: a shop at
//! shop.example.org.

use super::acts::{Act, Acts};
use super::declare;
use super::engine::*;
use super::store::{Condition, Join, Model, Param, Rule, Rules, Then, When};
use crate::config::{Config, Priority, Source};
use crate::i18n::Translator;
use crate::links::{self, LocalLinks};
use crate::porch::{SenderList, Senders};
use crate::projects::{Project, ProjectStore, Route};
use crate::vdir::{Collection, Kind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const GENUINE: &str = "spf=pass smtp.mailfrom=shop.example.org; dkim=pass header.d=shop.example.org; dmarc=pass header.from=shop.example.org";
const FORGED: &str = "spf=fail smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=shop.example.org";
const FAILED: &str = "spf=fail smtp.mailfrom=shop.example.org; dkim=fail header.d=shop.example.org";
const STRANGER: &str = "spf=pass smtp.mailfrom=other.example; dkim=pass header.d=other.example; dmarc=pass header.from=other.example";

/// "%PDF-1.4\n% a bill of the shop\n", and another PDF.
const PDF: &str = "JVBERi0xLjQKJSBhIGJpbGwgb2YgdGhlIHNob3AK";
const OTHER_PDF: &str = "JVBERi0xLjQKJSBhbm90aGVyIGJpbGwK";
/// "<html><body>a page</body></html>"
const HTML: &str = "PGh0bWw+PGJvZHk+YSBwYWdlPC9ib2R5PjwvaHRtbD4=";

/// A shop's mail folder, a task list, a project, the papers' folder: what a
/// stand-in device holds. Two devices share the mail they fetch (each its
/// own copy) and, once it travelled, the record of acts.
struct Device {
    dir: PathBuf,
    name: &'static str,
    mail: PathBuf,
    list: Collection,
    /// The record of acts every device reads: this device's, or one shared.
    acts: PathBuf,
    /// The closed project's routes: none, or the shop's mail into it.
    routes: Vec<Route>,
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-wiring-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 23 November 2026, noon UTC: the devices' now.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

impl Device {
    fn new(base: &Path, name: &'static str) -> Device {
        let dir = base.join(name);
        let mail = dir.join("mail");
        std::fs::create_dir_all(mail.join("cur")).unwrap();
        std::fs::create_dir_all(dir.join("work")).unwrap();
        let list = Collection { kind: Kind::Calendars, account: "local".into(), id: "work".into(), dir: dir.join("work"), name: "Work".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        Device { acts: dir.join("acts"), dir, name, mail, list, routes: Vec::new() }
    }

    /// A message stored in its mail folder, come on `on` at 10:00 UTC (its
    /// file's time and its Date), with its attachments (name, type, base64).
    fn store(&self, n: u32, from: &str, results: &str, subject: &str, on: &str, attachments: &[(&str, &str, &str)]) -> PathBuf {
        self.store_in("", n, from, results, subject, on, attachments)
    }

    /// The same in one of the account's folders (Maildir++: ".Junk"; "" the inbox).
    #[allow(clippy::too_many_arguments)]
    fn store_in(&self, folder: &str, n: u32, from: &str, results: &str, subject: &str, on: &str, attachments: &[(&str, &str, &str)]) -> PathBuf {
        let cur = self.mail.join(folder).join("cur");
        std::fs::create_dir_all(&cur).unwrap();
        let path = cur.join(format!("{n}.U1-{n}.sioul{}2,S", crate::maildir::INFO));
        let results = if results.is_empty() { String::new() } else { format!("Authentication-Results: mx.provider.example; {results}\r\n") };
        let at = format!("{on}T10:00").parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        let head = format!("{results}Message-ID: <sale-{n}@shop.example.org>\r\nFrom: {from}\r\nTo: you@you.example.org\r\nDate: {}\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\n", at.strftime("%a, %d %b %Y %H:%M:%S %z"));
        let body = if attachments.is_empty() {
            "Content-Type: text/plain\r\n\r\nPrint: To Ann, 50 EUR.\r\n".to_string()
        } else {
            let mut body = "Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nYour bill is attached.\r\n".to_string();
            for (name, mime, data) in attachments {
                body.push_str(&format!("--b\r\nContent-Type: {mime}; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{data}\r\n"));
            }
            body + "--b--\r\n"
        };
        std::fs::write(&path, format!("{head}{body}")).unwrap();
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(u64::try_from(at.timestamp().as_second()).unwrap());
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        path
    }

    fn place(&self) -> Place {
        Place { device: self.name.into(), acts: self.acts.clone(), ties: self.dir.join("links.toml"), topics: self.dir.join("topics") }
    }

    fn places(&self) -> crate::storage::Places {
        crate::storage::Places::under(&self.dir)
    }

    /// This device's engine with `rules`, its antivirus saying `scan`; the
    /// shop let in (its mail in People); one project, "secret", closed.
    fn engine(&self, rules: &[Rule], scan: Scanned) -> Engine<'static> {
        let mut list = Rules::default();
        list.rules = rules.to_vec();
        list.models = vec![Model { id: "send".into(), name: "Send a gift card".into(), prefix: "Send:".into(), business_days: Some(3), estimate: Some(15), ..Model::default() }];
        let projects = vec![Project { id: "gift-cards".into(), title: "Gift cards".into(), ai: true, ..Project::default() }, Project { id: "secret".into(), title: "Secret".into(), ai: false, routes: self.routes.clone(), ..Project::default() }];
        let store = ProjectStore { root: self.dir.clone(), notes: self.dir.clone(), projects, ties: Default::default(), people: Default::default() };
        let config = Config { topics: vec![crate::topics::Topic { id: "shop".into(), name: "Shop".into(), ..crate::topics::Topic::default() }], ..Config::default() };
        let senders = Senders { known: SenderList::parse("*@shop.example.org"), ..Senders::default() };
        let mut engine = Engine::of(&config, self.name, &noon(), list, Some(store), senders, Vec::new());
        engine.sources = vec![Source { account: Some("home".into()), address: Some("you@you.example.org".into()), folder: self.mail.clone(), trusted_ids: vec!["mx.provider.example".into()], priority: Priority::Average, shielded: false, words: crate::words::Words::builtin(), spam: None }];
        engine.own = vec!["you@you.example.org".into()];
        engine.place = self.place();
        engine.acts = Acts::read(&self.acts);
        engine.places = Some(self.places());
        engine.scratch = self.dir.join("scratch");
        // The presets act from the stand-in's first run, before every message
        // of these tests: said to this engine alone, never through the shared
        // state folder, which tests running at the same time read and write.
        engine.presets_since = 0;
        // The marks of what a message asks (16 December 2026) off here: these tests count the acts of
        // other rules; `a_message_s_mark_is_made_once_and_undone` turns one on.
        for id in ["invitation-asks", "bill-asks", "payment-refused-asks", "code-asks"] {
            engine.config.presets.insert(id.into(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        engine.moved = crate::wiring::engine::Moved::at(0);
        engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
        // Nobody dealt with but the senders let in: never this process's own gathering.
        engine.dealings = std::cell::OnceCell::from(std::sync::Arc::new(crate::spam::vouched::Dealings::default()));
        let list = self.list.clone();
        engine.lists = Box::new(move |_: &Model| Some(list.clone()));
        let list = self.list.clone();
        engine.find_list = Box::new(move |_: &str| Some(list.clone()));
        let list = self.list.clone();
        engine.all_lists = Box::new(move || vec![list.clone()]);
        engine.topic_of = Box::new(|_| None);
        let mail = self.mail.clone();
        engine.find_mail = Box::new(move |address: &str| {
            let n = address.strip_prefix("mid:sale-")?.split('@').next()?.to_string();
            std::fs::read_dir(mail.join("cur")).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.file_name().is_some_and(|f| f.to_string_lossy().starts_with(&format!("{n}."))))
        });
        // A device that can ask none (a phone) is told so; the others have one.
        engine.can_scan = scan != Scanned::NoAntivirus;
        engine.scan = Box::new(move |_: &Path| scan.clone());
        engine
    }

    fn arrive(&self, rules: &[Rule], files: &[PathBuf], first: bool) -> Outcome {
        self.arrive_scanned(rules, files, first, Scanned::Clean)
    }

    fn arrive_scanned(&self, rules: &[Rule], files: &[PathBuf], first: bool, scan: Scanned) -> Outcome {
        let engine = self.engine(rules, scan);
        let judged = engine.judge(files);
        engine.on_arrival(&judged, first, &Translator::new("en"))
    }

    fn ties(&self) -> LocalLinks {
        LocalLinks::load(&self.dir.join("links.toml"))
    }

    fn tasks(&self) -> Vec<PathBuf> {
        std::fs::read_dir(&self.list.dir).unwrap().map(|e| e.unwrap().path()).collect()
    }

    fn wallet(&self) -> crate::papers::Wallet {
        crate::papers::Wallet::load_at(&self.places()).unwrap()
    }

    /// Another device's record of acts copied here, as the sharing brings it.
    fn receive_acts(&self, from: &Device) {
        std::fs::create_dir_all(&self.acts).unwrap();
        for entry in std::fs::read_dir(&from.acts).unwrap().filter_map(Result::ok) {
            if entry.file_name().to_string_lossy() != format!("{}.jsonl", self.name) {
                std::fs::copy(entry.path(), self.acts.join(entry.file_name())).unwrap();
            }
        }
    }
}

fn condition(field: &str, test: &str, value: &str) -> Condition {
    Condition { field: field.into(), test: test.into(), value: vec![value.into()], until: String::new() }
}

fn rule(id: &str, conditions: Vec<Condition>, kind: &str, action: &str, with: &[(&str, Param)]) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: 0,
        when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions },
        then: Then { kind: kind.into(), action: action.into(), with: with.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect::<BTreeMap<_, _>>() },
        ..Rule::default()
    }
}

fn sale_task() -> Rule {
    rule("r-task", vec![condition("sender-domain", "is", "example.org"), condition("subject", "has-words", "New sale")], "task", "make", &[("model", Param::Text("send".into()))])
}

fn keep_papers(with: &[(&str, Param)]) -> Rule {
    rule("r-paper", vec![condition("sender-domain", "is", "example.org")], "message", "keep-attachments", with)
}

/// Two stand-in devices run the same rule on the same message: before
/// either read the other's acts, both write the same bytes under the same
/// UID (stamped from the message's arrival, never their clocks), so that
/// their servers see one task and each one's Undo knows it; where the file
/// is there already, none written; once the record travelled, the second
/// does nothing. The task: its title from the subject, the rule's words
/// off, the model's prefix in front; asked three business days after the
/// mail; tied to its message; the rule's id on it; nothing of the mail's text.
#[test]
fn two_devices_running_one_rule_make_one_task() {
    crate::config::stand_ins_only();
    let base = scratch("once");
    let (desk, phone) = (Device::new(&base, "desk"), Device::new(&base, "phone"));
    let at_desk = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card 50 €", "2026-11-20", &[]);
    let at_phone = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card 50 €", "2026-11-20", &[]);
    let first = desk.arrive(&[sale_task()], std::slice::from_ref(&at_desk), false);
    assert!(first.problems.is_empty() && first.refused.is_empty(), "{first:?}");
    assert_eq!(first.done.len(), 1);
    let uid = task_uid("r-task", "mid:sale-1@shop.example.org");
    assert_eq!(first.done[0].act.result, crate::links::task_uri(&uid));
    let text = std::fs::read_to_string(desk.list.dir.join(format!("{uid}.ics"))).unwrap();
    let task = crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC).unwrap();
    assert_eq!((task.title.as_str(), task.due.as_str(), task.estimate), ("Send: Gift card 50 €", "2026-11-25", 15));
    assert!(text.contains("X-SIOUL-RULE:r-task") && text.contains("X-SIOUL-ORIGIN:mid:sale-1@shop.example.org") && !text.contains("To Ann"), "{text}");
    assert!(text.contains("CREATED:20261120T100000Z"), "stamped from the message's arrival: {text}");
    assert_eq!(first.done[0].said.files.len(), 1, "its Undo knows the file");
    assert!(desk.ties().links.iter().any(|e| e.how == "made" && e.from == crate::links::task_uri(&uid)));
    // The phone, the desk's acts not here yet: the same UID, the same bytes.
    let second = phone.arrive(&[sale_task()], std::slice::from_ref(&at_phone), false);
    assert_eq!(second.done.iter().map(|d| d.act.result.clone()).collect::<Vec<_>>(), [crate::links::task_uri(&uid)]);
    assert_eq!(std::fs::read_to_string(phone.list.dir.join(format!("{uid}.ics"))).unwrap(), text, "the same bytes on both devices");
    assert_eq!(second.done[0].act.digest, first.done[0].act.digest);
    // The same list (the server's copy came): found there, nothing written.
    std::fs::remove_dir_all(&phone.acts).unwrap();
    let found = phone.arrive(&[sale_task()], std::slice::from_ref(&at_phone), false);
    assert_eq!(found.done.iter().map(|d| d.act.wrote).collect::<Vec<_>>(), [false]);
    assert_eq!(phone.tasks().len(), 1);
    // The desk's record travelled to a third device: nothing at all.
    let tablet = Device { acts: desk.acts.clone(), ..Device::new(&base, "tablet") };
    let at_tablet = tablet.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card 50 €", "2026-11-20", &[]);
    let none = tablet.arrive(&[sale_task()], &[at_tablet], false);
    assert!(none.done.is_empty() && tablet.tasks().is_empty(), "{none:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A log of the record of acts that is there and does not read at all (its
/// sealed file gone from the disk) is never taken for one that holds nothing:
/// no rule acts, at an arrival, over the messages here nor on what waits, and
/// each says why and names the log. Mended, the rules act again.
#[test]
fn no_rule_acts_while_the_record_of_acts_does_not_read() {
    use crate::sealed::{Folders, Options, RootKey, Store, files};
    crate::config::stand_ins_only();
    let base = scratch("acts-unread");
    let profile = base.join("profile");
    std::fs::create_dir_all(&profile).unwrap();
    let mounted = files::mount(std::sync::Arc::new(Store::create(&Folders::under(&profile), &RootKey::test(), Options::default()).unwrap()));
    let desk = Device { acts: profile.join("state/rules/acts"), ..Device::new(&base, "desk") };
    assert!(Acts::read(&desk.acts).whole(), "no record yet: nothing to read");
    let first = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    assert_eq!(desk.arrive(&[sale_task()], std::slice::from_ref(&first), false).done.len(), 1);
    let log = desk.acts.join("desk.jsonl");
    // Its blob: the one file of lines there, whatever its opaque name.
    let mut folders = vec![profile.clone()];
    let mut grown = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().filter_map(Result::ok).map(|e| e.path()) {
            if entry.is_dir() {
                folders.push(entry);
            } else if std::fs::read(&entry).is_ok_and(|bytes| bytes.starts_with(b"sioul-lines ")) {
                let kept = std::fs::read(&entry).unwrap();
                std::fs::remove_file(&entry).unwrap();
                if files::read_to_string(&log).is_ok() {
                    std::fs::write(&entry, kept).unwrap();
                } else {
                    grown.push(entry);
                    break;
                }
            }
        }
        if !grown.is_empty() {
            break;
        }
    }
    assert_eq!(grown.len(), 1, "the log's own blob, gone");
    let record = Acts::read(&desk.acts);
    assert!(!record.whole() && record.unread.len() == 1 && record.all.is_empty(), "{record:?}");
    for task in desk.tasks() {
        std::fs::remove_file(task).unwrap();
    }
    let names_it = |out: &Outcome| out.problems.iter().any(|p| p.contains("desk.jsonl") && p.contains("no rule acts"));
    let second = desk.store(2, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-21", &[]);
    let out = desk.arrive(&[sale_task()], &[first.clone(), second.clone()], false);
    assert!(out.done.is_empty() && names_it(&out), "{out:?}");
    let engine = desk.engine(&[sale_task()], Scanned::Clean);
    let asked = engine.for_already_here("r-task", &engine.judge(&[first, second.clone()]), &Translator::new("en"));
    assert!(asked.done.is_empty() && names_it(&asked), "{asked:?}");
    assert!(desk.tasks().is_empty(), "nothing made a second time");
    // Mended (`sioul store check --repair`): it reads, and the rules act.
    assert_eq!(crate::calls::mend_log(&log), Ok(Some(0)));
    assert_eq!(crate::calls::mend_log(&log), Ok(None), "it reads: left as it is");
    let out = desk.arrive(&[sale_task()], &[second], false);
    assert!(out.done.len() == 1 && out.problems.is_empty(), "{out:?}");
    assert_eq!(Acts::read(&desk.acts).all.len(), 1);
    drop(mounted);
    let _ = std::fs::remove_dir_all(&base);
}

/// A log of the record of acts that lost some of its lines is no whole
/// record: one line that does not open, its last lines cut off, or its head
/// alone left. No rule acts, and it is said; the lines left are still read.
#[test]
fn no_rule_acts_while_the_record_of_acts_lost_lines() {
    use crate::sealed::{Folders, Options, RootKey, Store, files};
    crate::config::stand_ins_only();
    let base = scratch("acts-lost-lines");
    let profile = base.join("profile");
    std::fs::create_dir_all(&profile).unwrap();
    let mounted = files::mount(std::sync::Arc::new(Store::create(&Folders::under(&profile), &RootKey::test(), Options::default()).unwrap()));
    let desk = Device { acts: profile.join("state/rules/acts"), ..Device::new(&base, "desk") };
    let sales = [1, 2].map(|n| desk.store(n, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]));
    for sale in &sales {
        assert_eq!(desk.arrive(&[sale_task()], std::slice::from_ref(sale), false).done.len(), 1);
    }
    let log = desk.acts.join("desk.jsonl");
    // Its blob, the one file of lines that is no folder's journal: the clear line, the head, then a line an act.
    let mut folders = vec![profile.clone()];
    let mut blobs = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
            if entry.is_dir() {
                folders.push(entry);
            } else if let Ok(text) = std::fs::read_to_string(&entry)
                && text.starts_with("sioul-lines 1 4 ")
            {
                blobs.push((entry, text));
            }
        }
    }
    assert_eq!(blobs.len(), 1, "the log's own blob");
    let (blob, whole) = blobs.remove(0);
    let lines: Vec<&str> = whole.split_inclusive('\n').collect();
    let flipped = {
        let mut chars: Vec<char> = lines[2].chars().collect();
        let at = chars.len() - 3;
        chars[at] = if chars[at] == 'A' { 'B' } else { 'A' };
        chars.into_iter().collect::<String>()
    };
    for task in desk.tasks() {
        std::fs::remove_file(task).unwrap();
    }
    for (how, text, left) in [("a line that does not open", [lines[0], lines[1], &flipped, lines[3]].concat(), 1), ("its last line cut off", lines[..3].concat(), 1), ("its head alone", lines[..2].concat(), 0)] {
        std::fs::write(&blob, text).unwrap();
        let record = Acts::read(&desk.acts);
        assert!(!record.whole() && record.all.len() == left, "{how}: {record:?}");
        let out = desk.arrive(&[sale_task()], &sales, false);
        assert!(out.done.is_empty() && desk.tasks().is_empty(), "{how}: nothing made a second time: {out:?}");
        assert!(out.problems.iter().any(|p| p.contains("desk.jsonl") && p.contains("no rule acts")), "{how}: said: {out:?}");
    }
    // Mended alone, with no other device: what is lost stays lost, and the rules act.
    assert_eq!(crate::calls::mend_log(&log), Ok(Some(0)));
    assert!(Acts::read(&desk.acts).whole());
    assert_eq!(desk.arrive(&[sale_task()], &sales, false).done.len(), 2);
    drop(mounted);
    let _ = std::fs::remove_dir_all(&base);
}

/// While lines of the record are lost or awaited, nothing is taken back: that
/// it was already, and given again by hand since, may be what was lost.
#[test]
fn nothing_is_taken_back_while_lines_are_awaited() {
    crate::config::stand_ins_only();
    let base = scratch("awaited-take-back");
    let phone = Device::new(&base, "phone");
    let mail = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    let act = phone.arrive(&[sale_task()], &[mail], false).done[0].act.clone();
    // Undone on the desk; the phone's own line "taken" is the one lost.
    super::acts::append(&super::acts::own_log(&phone.acts, "desk"), &[Act { at: 9, rule: act.rule.clone(), object: act.object.clone(), result: act.result.clone(), undone: true, back: true, ..Act::default() }]).unwrap();
    super::acts::await_lines(&phone.acts, true).unwrap();
    phone.engine(&[], Scanned::Clean).settle(&Translator::new("en"));
    assert_eq!(phone.tasks().len(), 1, "left while the record is not whole");
    super::acts::await_lines(&phone.acts, false).unwrap();
    phone.engine(&[], Scanned::Clean).settle(&Translator::new("en"));
    assert!(phone.tasks().is_empty(), "taken back once it is");
    let _ = std::fs::remove_dir_all(&base);
}

/// Undo is a state: undone on the desk before its record reached the
/// phone, which made the same task meanwhile; when the record comes, the
/// phone takes its own copy back (the same bytes: its Undo matches), even
/// with the only rule removed meanwhile, once; the same message fetched
/// again makes nothing on either device. "Not for this one" takes nothing
/// back anywhere. A task changed since stays, and is still never made
/// again; one moved to another list is found there.
#[test]
fn an_act_undone_is_taken_back_on_every_device() {
    crate::config::stand_ins_only();
    let base = scratch("undone");
    let (desk, phone) = (Device::new(&base, "desk"), Device::new(&base, "phone"));
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    let at_phone = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    let act = desk.arrive(&[sale_task()], std::slice::from_ref(&mail), false).done[0].act.clone();
    assert_eq!(phone.arrive(&[sale_task()], std::slice::from_ref(&at_phone), false).done.len(), 1, "the phone, before the record travelled");
    let list = desk.list.clone();
    let undone = undo(&act, &desk.place(), Some(&desk.places()), &move |_| Some(list.clone()), 1_796_000_000_000).unwrap();
    assert!(undone.put_back);
    assert!(desk.tasks().is_empty() && !desk.ties().links.iter().any(|e| e.how == "made"), "the task and its tie gone");
    // The desk's record comes to the phone, whose only rule was removed meanwhile:
    // its own copy taken back all the same, at its next pass, once.
    phone.receive_acts(&desk);
    assert_eq!(Acts::read(&phone.acts).to_take_back("phone").len(), 1, "what makes a device settle without rules");
    let settled = phone.engine(&[], Scanned::Clean).settle(&Translator::new("en"));
    assert!(settled.problems.is_empty(), "{settled:?}");
    assert!(phone.tasks().is_empty(), "taken back on the phone");
    assert!(!phone.ties().links.iter().any(|e| e.how == "made"));
    assert!(Acts::read(&phone.acts).to_take_back("phone").is_empty(), "taken back once");
    assert!(phone.arrive(&[sale_task()], &[at_phone], false).done.is_empty());
    assert!(desk.arrive(&[sale_task()], &[mail], false).done.is_empty());
    // "Not for this one" on the desk: never again, but the task stays on both devices.
    let (kept_desk, kept_phone) = (Device::new(&base, "kept-desk"), Device::new(&base, "kept-phone"));
    let at_desk = kept_desk.store(4, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Kept", "2026-11-20", &[]);
    let at_kept_phone = kept_phone.store(4, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Kept", "2026-11-20", &[]);
    let act = kept_desk.arrive(&[sale_task()], std::slice::from_ref(&at_desk), false).done[0].act.clone();
    assert_eq!(kept_phone.arrive(&[sale_task()], std::slice::from_ref(&at_kept_phone), false).done.len(), 1);
    not_for_this_one(&act.rule, &act.object, &kept_desk.place(), 1_796_000_000_000).unwrap();
    kept_phone.receive_acts(&kept_desk);
    kept_phone.engine(&[sale_task()], Scanned::Clean).settle(&Translator::new("en"));
    kept_desk.engine(&[sale_task()], Scanned::Clean).settle(&Translator::new("en"));
    assert_eq!((kept_desk.tasks().len(), kept_phone.tasks().len()), (1, 1), "kept where it is");
    assert!(kept_phone.arrive(&[sale_task()], &[at_kept_phone], false).done.is_empty(), "never again");
    // Changed since: it stays.
    let other = Device::new(&base, "other");
    let mail = other.store(2, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Card", "2026-11-20", &[]);
    let act = other.arrive(&[sale_task()], &[mail], false).done[0].act.clone();
    let path = other.tasks()[0].clone();
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("SUMMARY:", "SUMMARY:Mine ")).unwrap();
    let list = other.list.clone();
    let undone = undo(&act, &other.place(), Some(&other.places()), &move |_| Some(list.clone()), 1).unwrap();
    assert!(!undone.put_back && path.exists());
    // Moved to another list: found there and taken out.
    let moved = Device::new(&base, "moved");
    let mail = moved.store(3, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Moved", "2026-11-20", &[]);
    let act = moved.arrive(&[sale_task()], &[mail], false).done[0].act.clone();
    let home = moved.dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let file = moved.tasks()[0].clone();
    let elsewhere = home.join(file.file_name().unwrap());
    std::fs::rename(&file, &elsewhere).unwrap();
    super::acts::append(&moved.place().log(), &[Act { at: 9, rule: act.rule.clone(), object: act.object.clone(), result: act.result.clone(), undone: true, back: true, ..Act::default() }]).unwrap();
    let mut engine = moved.engine(&[sale_task()], Scanned::Clean);
    let gone = Collection { dir: home.clone(), id: "home".into(), ..moved.list.clone() };
    engine.all_lists = Box::new(move || vec![gone.clone()]);
    engine.find_list = Box::new(|_| None);
    assert_eq!(engine.take_back().unwrap().len(), 1);
    assert!(!elsewhere.exists(), "found in the list it moved to");
    let _ = std::fs::remove_dir_all(&base);
}

/// The guards: nothing at an address's first fetch; nothing on what came
/// before the rule, nor on mail more than a week old; nothing on mail the
/// Porch sets aside (forged), holds (a stranger in the screener), cannot
/// prove (SPF and DKIM failing: not even by its subject), nor on your own;
/// nothing on mail lying in a junk or a trash folder, whatever the provider
/// calls it: by the role the folders saved at the last sync give it (a
/// "Spamverdacht", a "Papierkorb"), by its name when none is saved.
#[test]
fn a_rule_never_acts_where_the_guards_say_no() {
    crate::config::stand_ins_only();
    let base = scratch("guards");
    let desk = Device::new(&base, "desk");
    let genuine = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] One", "2026-11-20", &[]);
    assert!(desk.arrive(&[sale_task()], std::slice::from_ref(&genuine), true).done.is_empty(), "a first fetch");
    let later = Rule { since: 1_900_000_000, ..sale_task() };
    assert!(desk.arrive(&[later], std::slice::from_ref(&genuine), false).done.is_empty(), "before the rule");
    let old = desk.store(5, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Old", "2026-10-01", &[]);
    assert!(desk.arrive(&[sale_task()], &[old], false).done.is_empty(), "more than a week old");
    let forged = desk.store(2, "Shop <shop@shop.example.org>", FORGED, "[New sale] Two", "2026-11-20", &[]);
    let unproven = desk.store(3, "Shop <shop@shop.example.org>", FAILED, "[New sale] Three", "2026-11-20", &[]);
    let own = desk.store(4, "Me <you@you.example.org>", "", "[New sale] Four", "2026-11-20", &[]);
    let stranger = desk.store(6, "Someone <news@other.example>", STRANGER, "[New sale] Six", "2026-11-20", &[]);
    let by_subject = rule("r-subject", vec![condition("subject", "has-words", "New sale")], "task", "make", &[("model", Param::Text("send".into()))]);
    let done = desk.arrive(&[sale_task(), by_subject.clone()], &[forged, unproven, own, stranger], false);
    assert!(done.done.is_empty() && desk.tasks().is_empty(), "set aside, unproven, your own, a stranger held: {done:?}");
    // Junk and trash: an account whose folders were saved at its last sync, under names no words know.
    let account = format!("wiring-guards-{}", std::process::id());
    let saved = crate::folders::saved_path(&account);
    std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
    let folder = |name: &str, role: &str| format!("[[folder]]\nname = \"{name}\"\ndisplay = \"{name}\"\nrole = \"{role}\"\nlocal = \".{name}\"\nspecial = true\n\n");
    std::fs::write(&saved, format!("[[folder]]\nname = \"INBOX\"\ndisplay = \"Inbox\"\nrole = \"inbox\"\nlocal = \"\"\n\n{}{}{}", folder("Spamverdacht", "junk"), folder("Papierkorb", "trash"), folder("Rechnungen", "other"))).unwrap();
    let held_files = [desk.store_in(".Spamverdacht", 7, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Seven", "2026-11-22", &[]), desk.store_in(".Papierkorb", 8, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Eight", "2026-11-22", &[])];
    let kept = desk.store_in(".Rechnungen", 9, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Nine", "2026-11-22", &[]);
    let mut engine = desk.engine(&[sale_task()], Scanned::Clean);
    engine.sources[0].account = Some(account.clone());
    let judged = engine.judge(&[held_files[0].clone(), held_files[1].clone(), kept]);
    assert!(judged.iter().all(|t| t.card.account.as_deref() == Some(account.as_str())), "read as the account's");
    let out = engine.on_arrival(&judged, false, &Translator::new("en"));
    assert_eq!(out.done.iter().map(|d| d.act.object.as_str()).collect::<Vec<_>>(), ["mid:sale-9@shop.example.org"], "junk and trash by their saved role, another folder acted on: {out:?}");
    // No folder saved: by the name alone, as the words know it.
    let named = desk.store_in(".Junk", 10, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Ten", "2026-11-22", &[]);
    assert!(desk.arrive(&[sale_task()], &[named], false).done.is_empty(), "a folder named Junk");
    let _ = std::fs::remove_file(&saved);
    let _ = std::fs::remove_dir_all(&base);
}

/// A task is found by its UID whatever its file is called: one made in the
/// window or by an agent (`tasks::new_path`), moved to another list or
/// brought by a server has a name of its own. The engine looked for
/// `<UID>.ics` alone, so a rule's act on such a task did nothing and said
/// nothing (the mail you send that closes its task, for one).
#[test]
fn a_task_is_found_by_its_uid_whatever_its_file_is_called() {
    let dir = scratch("found-by-uid");
    let list = |id: &str| {
        let folder = dir.join(id);
        std::fs::create_dir_all(&folder).unwrap();
        Collection { kind: Kind::Calendars, account: "local".into(), id: id.into(), dir: folder, name: id.into(), color: None, read_only: false, components: vec!["VTODO".into()] }
    };
    let (home, work) = (list("home"), list("work"));
    let write = |list: &Collection, uid: &str, file: &str| {
        let edit = crate::tasks::TaskEdit { title: uid.replace('-', " "), ..Default::default() };
        let path = list.dir.join(file);
        crate::vdir::write_item(&path, &crate::tasks::new_task(&edit, uid, &jiff::tz::TimeZone::UTC, &noon()).unwrap()).unwrap();
        path
    };
    let named = write(&home, "water-the-plants", "water-the-plants.ics");
    let otherwise = write(&work, "answer-the-school", "1765960000-4be1a2.ics");
    let both = || vec![home.clone(), work.clone()];
    let found = |uid: &str| task_in(both(), uid).map(|(list, path)| (list.id, path));
    assert_eq!(found("water-the-plants"), Some(("home".to_string(), named)));
    assert_eq!(found("answer-the-school"), Some(("work".to_string(), otherwise.clone())), "its file named otherwise");
    assert_eq!(found("never-written"), None);
    // Undo's way to it: the list the act names, else any list (moved since).
    let find_list = |id: &str| both().into_iter().find(|l| format!("local/{}", l.id) == id);
    assert_eq!(task_file("answer-the-school", "local/work", &find_list, &both), Some(otherwise.clone()));
    assert_eq!(task_file("answer-the-school", "local/home", &find_list, &both), Some(otherwise), "moved since");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The engine is built whenever this device has something to do: a rule
/// that runs; with no rule left, what an Undo elsewhere took back and this
/// device has not taken back yet; a paper to read where an antivirus can
/// be asked. Nothing else builds it (`has_work`, which `arrival::arrived`
/// and the window's and the phone's settling ask).
#[test]
fn a_device_settles_when_something_waits_for_it() {
    let none = Rules::default();
    let mut one = Rules::default();
    one.rules = vec![sale_task()];
    let line = |at: i64, device: &str| Act { at, rule: "r-task".into(), object: "mid:sale-1@shop.example.org".into(), result: "sioul:task/t1".into(), device: device.into(), ..Act::default() };
    let made = Act { act: "task".into(), wrote: true, ..line(1, "phone") };
    let back = Act { undone: true, back: true, ..line(2, "desk") };
    let left = Act { undone: true, ..line(2, "desk") };
    let taken = Act { taken: true, ..line(3, "phone") };
    assert!(!has_work(&none, &Acts::default(), "phone", || false), "nothing at all");
    assert!(has_work(&one, &Acts::default(), "phone", || false), "a rule runs");
    assert!(has_work(&none, &Acts::of(vec![made.clone(), back.clone()]), "phone", || false), "no rule left, a task to take back");
    assert!(!has_work(&none, &Acts::of(vec![made.clone(), back.clone()]), "desk", || false), "the desk wrote nothing");
    assert!(!has_work(&none, &Acts::of(vec![made.clone(), left]), "phone", || false), "not for this one: nothing to take back");
    assert!(!has_work(&none, &Acts::of(vec![made, back, taken]), "phone", || false), "taken back already");
    assert!(has_work(&none, &Acts::default(), "phone", || true), "a paper to read");
}

/// A chain stops: a rule never acts on what it made itself, nor past three
/// steps from the first object.
#[test]
fn the_chain_stops() {
    crate::config::stand_ins_only();
    let base = scratch("chain");
    let desk = Device::new(&base, "desk");
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] One", "2026-11-20", &[]);
    let object = "mid:sale-1@shop.example.org";
    let made = |rule: &str, depth: u8| Act { at: 1, rule: rule.into(), object: "sioul:task/x".into(), act: "task".into(), result: object.into(), wrote: true, depth, ..Act::default() };
    super::acts::append(&super::acts::own_log(&desk.acts, "desk"), &[made("r-task", 1)]).unwrap();
    let own = desk.arrive(&[sale_task()], std::slice::from_ref(&mail), false);
    assert_eq!(own.refused.iter().map(|r| r.why).collect::<Vec<_>>(), ["rules-refused-own"]);
    std::fs::remove_dir_all(&desk.acts).unwrap();
    super::acts::append(&super::acts::own_log(&desk.acts, "desk"), &[made("r-other", 3)]).unwrap();
    let chained = desk.arrive(&[sale_task()], std::slice::from_ref(&mail), false);
    assert_eq!(chained.refused.iter().map(|r| r.why).collect::<Vec<_>>(), ["rules-refused-chain"]);
    assert!(chained.done.is_empty());
    std::fs::remove_dir_all(&desk.acts).unwrap();
    super::acts::append(&super::acts::own_log(&desk.acts, "desk"), &[made("r-other", 2)]).unwrap();
    let third = desk.arrive(&[sale_task()], &[mail], false);
    assert_eq!(third.done.iter().map(|d| d.act.depth).collect::<Vec<_>>(), [3], "the third step, the last");
    let _ = std::fs::remove_dir_all(&base);
}

/// The preview says what a rule would do over the mail handed, and writes
/// nothing: no task, no tie, no act, no topic's word, no paper, no scan.
#[test]
fn the_preview_does_nothing() {
    crate::config::stand_ins_only();
    let base = scratch("preview");
    let desk = Device::new(&base, "desk");
    let files = [desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] One", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]), desk.store(2, "Shop <shop@shop.example.org>", GENUINE, "Weekly news", "2026-11-21", &[])];
    let tr = Translator::new("en");
    for then in [
        sale_task(),
        rule("r-tie", vec![condition("sender-domain", "is", "example.org")], "message", "tie-to-project", &[("project", Param::Text("gift-cards".into()))]),
        rule("r-topic", vec![condition("sender-domain", "is", "example.org")], "message", "give-topic", &[("topic", Param::Text("shop".into()))]),
        keep_papers(&[]),
    ] {
        let engine = desk.engine(&[], Scanned::Infected("never asked".into()));
        let would = engine.preview(&then, &engine.judge(&files), &tr);
        assert!(!would.is_empty(), "{}", then.id);
        assert!(would.iter().all(|w| !w.done_already && w.refused.is_none()), "{would:?}");
    }
    assert!(desk.tasks().is_empty() && !desk.dir.join("links.toml").exists() && !desk.acts.exists() && !desk.dir.join("topics").exists() && !desk.dir.join("papers").exists() && !desk.dir.join(crate::papers::MANIFEST).exists() && !desk.dir.join("scratch").exists());
    let _ = std::fs::remove_dir_all(&base);
}

/// Tie it to a project, give it a topic, tell: each once; the tie the
/// routes write; your own word on a topic stands, and so does one given
/// again after an Undo; a notice only from the device that keeps the
/// notices (another leaves a pending line, told once the lease moves
/// there), only when the moment lets it come (else it waits), never beside
/// a code's own notice.
#[test]
fn a_tie_a_topic_and_a_notice() {
    crate::config::stand_ins_only();
    let base = scratch("acts");
    let desk = Device::new(&base, "desk");
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your order 4 is ready", "2026-11-20", &[]);
    let code = desk.store(2, "Shop <shop@shop.example.org>", GENUINE, "Your code is 482913", "2026-11-20", &[]);
    let tie = rule("r-tie", vec![condition("sender-domain", "is", "example.org")], "message", "tie-to-project", &[("project", Param::Text("gift-cards".into()))]);
    let topic = rule("r-topic", vec![condition("sender-domain", "is", "example.org")], "message", "give-topic", &[("topic", Param::Text("shop".into()))]);
    let tell = rule("r-tell", vec![condition("sender-domain", "is", "example.org")], "none", "tell", &[("level", Param::Text("now".into()))]);
    let mut engine = desk.engine(&[tie.clone(), topic.clone(), tell.clone()], Scanned::Clean);
    engine.tells_here = true;
    let out = engine.on_arrival(&engine.judge(&[mail.clone(), code]), false, &Translator::new("en"));
    let acts: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.object.as_str(), d.act.act.as_str())).collect();
    assert!(acts.contains(&("mid:sale-1@shop.example.org", "tell")) && !acts.contains(&("mid:sale-2@shop.example.org", "tell")), "{acts:?}");
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-code-told" && !r.waits), "a code has its own notice: {:?}", out.refused);
    assert!(desk.ties().links.iter().any(|e| e.how == "project" && e.from == "mid:sale-1@shop.example.org" && e.to == "sioul:project/gift-cards"));
    let said = crate::topics::labels::Said::of(&crate::topics::labels::read_all_in(&desk.dir.join("topics")));
    assert_eq!(said.message("sale-1@shop.example.org"), Some(Some("shop")));
    assert_eq!(out.notices.len(), 1);
    assert!(out.notices[0].body.contains("Your order 4 is ready"), "{}", out.notices[0].body);
    // Undo of the topic: your word taken back.
    let act = out.done.iter().find(|d| d.act.act == "topic" && d.act.object == "mid:sale-1@shop.example.org").unwrap().act.clone();
    undo(&act, &desk.place(), None, &|_| None, 1_796_000_000_000).unwrap();
    let topics = || crate::topics::labels::Said::of(&crate::topics::labels::read_all_in(&desk.dir.join("topics")));
    assert_eq!(topics().message("sale-1@shop.example.org"), None);
    // The same topic given again by hand afterwards stays: a take-back is done once.
    crate::topics::labels::append(&crate::topics::labels::own_log(&desk.dir.join("topics"), "desk"), &crate::topics::labels::tagging(&["sale-1@shop.example.org".to_string()], Some("shop"), 1_796_000_100)).unwrap();
    desk.engine(&[topic.clone()], Scanned::Clean).settle(&Translator::new("en"));
    desk.engine(&[topic.clone()], Scanned::Clean).settle(&Translator::new("en"));
    assert_eq!(topics().message("sale-1@shop.example.org"), Some(Some("shop")), "your word given again stays");
    // Another device that does not keep the notices tells nothing: a pending line, told where the lease moves.
    let phone = Device::new(&base, "phone");
    let at_phone = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your order 4 is ready", "2026-11-20", &[]);
    let quiet = phone.arrive(std::slice::from_ref(&tell), std::slice::from_ref(&at_phone), false);
    assert!(quiet.notices.is_empty() && quiet.done.is_empty() && quiet.refused.iter().all(|r| r.why == "rules-refused-elsewhere" && r.waits), "{quiet:?}");
    assert!(Acts::read(&phone.acts).is_pending("r-tell", "mid:sale-1@shop.example.org"));
    // The lease moved here, in a do-not-disturb: never recorded as told, it still waits.
    let mut keeper = phone.engine(std::slice::from_ref(&tell), Scanned::Clean);
    keeper.tells_here = true;
    keeper.moment = Box::new(|_: &crate::notice::Notice| false);
    let held = keeper.settle(&Translator::new("en"));
    assert!(held.notices.is_empty() && held.done.is_empty() && held.refused.iter().all(|r| r.why == "rules-refused-moment" && r.waits), "{held:?}");
    assert!(!Acts::read(&phone.acts).touched("r-tell", "mid:sale-1@shop.example.org"), "not told");
    let mut keeper = phone.engine(std::slice::from_ref(&tell), Scanned::Clean);
    keeper.tells_here = true;
    let told = keeper.settle(&Translator::new("en"));
    assert_eq!(told.notices.len(), 1, "the moment came: told now");
    // Your own word on the topic stands.
    crate::topics::labels::append(&crate::topics::labels::own_log(&phone.dir.join("topics"), "phone"), &crate::topics::labels::tagging(&["sale-1@shop.example.org".to_string()], None, 1)).unwrap();
    let yours = phone.arrive(&[topic], &[at_phone], false);
    assert_eq!(yours.refused.iter().map(|r| r.why).collect::<Vec<_>>(), ["rules-refused-your-word"]);
    let _ = std::fs::remove_dir_all(&base);
}

/// What a rule makes is kept from agents as its message is: a task from a
/// general model goes in the message's project (closed here) unless the
/// rule names one; a message holding a code gives its title nothing of its
/// subject.
#[test]
fn what_a_rule_makes_stays_in_its_message_s_project() {
    crate::config::stand_ins_only();
    let base = scratch("closed");
    let mut desk = Device::new(&base, "desk");
    desk.routes = vec![Route { from_domains: vec!["shop.example.org".into()], ..Route::default() }];
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    let code = desk.store(2, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Your code is 482913", "2026-11-20", &[]);
    let by_subject = rule("r-task", vec![condition("subject", "has-words", "New sale")], "task", "make", &[("model", Param::Text("send".into()))]);
    let out = desk.arrive(&[by_subject], &[mail, code], false);
    assert_eq!(out.done.len(), 2, "{out:?}");
    for path in desk.tasks() {
        let task = crate::tasks::task_of_text(&std::fs::read_to_string(&path).unwrap(), &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!(task.projects, ["secret"], "in its message's project, closed to agents");
        assert!(!task.title.contains("482913"), "{}", task.title);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A closed or archived project takes nothing new (12 December 2026): a
/// rule that ties mail to it is refused, said why, and nothing is tied;
/// its routes bring no mail in; reopened, the rule ties again. The rules'
/// editor offers the current projects alone.
#[test]
fn a_closed_project_takes_no_new_mail_by_its_rules() {
    crate::config::stand_ins_only();
    let base = scratch("closed-project");
    let mut desk = Device::new(&base, "desk");
    desk.routes = vec![Route { from_domains: vec!["shop.example.org".into()], ..Route::default() }];
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your order 4 is ready", "2026-11-20", &[]);
    let tie = rule("r-tie", vec![condition("sender-domain", "is", "example.org")], "message", "tie-to-project", &[("project", Param::Text("gift-cards".into()))]);
    let mut engine = desk.engine(std::slice::from_ref(&tie), Scanned::Clean);
    for project in &mut engine.store.as_mut().unwrap().projects {
        project.status = Some("closed".into());
        project.archived = project.id == "secret";
    }
    let choices = crate::wiring::declare::choices(&Config::default(), engine.store.as_ref(), &Rules::default(), &Translator::new("en"));
    assert!(choices.projects.is_empty(), "no closed nor archived project offered: {:?}", choices.projects.iter().map(|p| &p.id).collect::<Vec<_>>());
    let judged = engine.judge(std::slice::from_ref(&mail));
    assert!(crate::wiring::arrival::project_ties(&judged, &LocalLinks::default()).is_empty(), "its routes bring nothing in");
    let out = engine.on_arrival(&judged, false, &Translator::new("en"));
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-project-closed"), "{:?}", out.refused);
    assert!(!desk.ties().links.iter().any(|e| e.how == "project"), "nothing tied");
    let engine = desk.engine(std::slice::from_ref(&tie), Scanned::Clean);
    assert_eq!(crate::wiring::declare::choices(&Config::default(), engine.store.as_ref(), &Rules::default(), &Translator::new("en")).projects.len(), 2, "open: offered");
    let out = engine.on_arrival(&engine.judge(std::slice::from_ref(&mail)), false, &Translator::new("en"));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    assert!(desk.ties().links.iter().any(|e| e.how == "project" && e.to == "sioul:project/gift-cards"), "reopened: tied");
    let _ = std::fs::remove_dir_all(&base);
}

/// Mail arriving is tied to the project whose lane the Porch places it in
/// (`arrival::project_ties`, the first of `arrival::arrived`'s three steps),
/// once: a tie held already is not added again; a stranger's mail, held in
/// the screener, is tied to none.
#[test]
fn arriving_mail_is_tied_to_its_project_once() {
    crate::config::stand_ins_only();
    let base = scratch("arrival-ties");
    let mut desk = Device::new(&base, "desk");
    desk.routes = vec![Route { from_domains: vec!["shop.example.org".into()], ..Route::default() }];
    let routed = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[]);
    let stranger = desk.store(2, "Someone <news@other.example>", STRANGER, "News", "2026-11-20", &[]);
    let judged = desk.engine(&[], Scanned::Clean).judge(&[routed, stranger]);
    let ties = crate::wiring::arrival::project_ties(&judged, &LocalLinks::default());
    let said: Vec<(&str, &str, &str)> = ties.iter().map(|e| (e.from.as_str(), e.to.as_str(), e.how.as_str())).collect();
    assert_eq!(said, [(crate::links::mail_uri("sale-1@shop.example.org").as_str(), crate::links::project_uri("secret").as_str(), "project")]);
    assert!(crate::wiring::arrival::project_ties(&judged, &LocalLinks { links: ties }).is_empty(), "held already");
    let _ = std::fs::remove_dir_all(&base);
}

/// A refusal that may pass waits: no list to write in, a pending line, said
/// once; once a list is there, the next pass makes the task.
#[test]
fn a_refusal_waits_and_is_tried_again() {
    crate::config::stand_ins_only();
    let base = scratch("pending");
    let desk = Device::new(&base, "desk");
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "[New sale] Gift card", "2026-11-20", &[]);
    let mut engine = desk.engine(&[sale_task()], Scanned::Clean);
    engine.lists = Box::new(|_| None);
    let out = engine.on_arrival(&engine.judge(std::slice::from_ref(&mail)), false, &Translator::new("en"));
    assert_eq!(out.refused.iter().map(|r| (r.why, r.waits)).collect::<Vec<_>>(), [("rules-refused-no-list", true)]);
    assert!(Acts::read(&desk.acts).is_pending("r-task", "mid:sale-1@shop.example.org"));
    let again = desk.engine(&[sale_task()], Scanned::Clean).settle(&Translator::new("en"));
    assert_eq!(again.done.len(), 1, "{again:?}");
    assert_eq!(desk.tasks().len(), 1);
    let _ = std::fs::remove_dir_all(&base);
}

/// Attachments kept as papers: the PDF, named by the rule's pattern, its
/// file named with its digest, tied to its message; once across two devices
/// (the second finds the paper the wallet brought, and ties it); a file kept
/// by hand already gets the tie; two files of one name are two papers with
/// their own bytes; a page under a PDF's name, or any page, is not kept;
/// Undo takes the paper and its file out, unless the paper was filled in
/// since; the message is never changed.
#[test]
fn attachments_are_kept_as_papers_once() {
    crate::config::stand_ins_only();
    let base = scratch("papers");
    let desk = Device::new(&base, "desk");
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill_november.pdf", "application/pdf", PDF), ("fake.pdf", "application/pdf", HTML), ("page.html", "text/html", HTML)]);
    let message = std::fs::read(&mail).unwrap();
    let keep = keep_papers(&[("title", Param::Text("{sender} bill, {month}".into())), ("kind", Param::Text("invoice".into())), ("type", Param::Text("any".into()))]);
    let out = desk.arrive(std::slice::from_ref(&keep), std::slice::from_ref(&mail), false);
    assert_eq!(out.done.len(), 1, "the PDF alone: {out:?}");
    let act = out.done[0].act.clone();
    assert!(act.wrote);
    let wallet = desk.wallet();
    assert_eq!(wallet.papers.len(), 1);
    let paper = &wallet.papers[0];
    assert_eq!((paper.title.as_str(), paper.unchecked), ("Shop bill, November 2026", false));
    let file = wallet.file_path(paper).unwrap();
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("bill_november-") && name.ends_with(".pdf") && name.len() == "bill_november-".len() + 8 + 4, "{name}");
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF-1.4"));
    assert!(desk.ties().links.iter().any(|e| e.how == "made" && e.from == crate::links::paper_uri(&paper.id) && e.to == "mid:sale-1@shop.example.org"));
    assert_eq!(std::fs::read(&mail).unwrap(), message, "the message never changes");
    // A second device, the wallet and its folder come with the sharing, its acts not yet.
    let phone = Device::new(&base, "phone");
    std::fs::create_dir_all(phone.dir.join("papers")).unwrap();
    std::fs::copy(desk.dir.join(crate::papers::MANIFEST), phone.dir.join(crate::papers::MANIFEST)).unwrap();
    std::fs::copy(&file, phone.dir.join("papers").join(&name)).unwrap();
    let at_phone = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill_november.pdf", "application/pdf", PDF)]);
    let again = phone.arrive(std::slice::from_ref(&keep), std::slice::from_ref(&at_phone), false);
    assert_eq!(again.done.iter().map(|d| d.act.wrote).collect::<Vec<_>>(), [false], "{again:?}");
    assert_eq!((phone.wallet().papers.len(), std::fs::read_dir(phone.dir.join("papers")).unwrap().count()), (1, 1));
    // A file kept by hand already: the rule ties it, keeps nothing more.
    let tablet = Device::new(&base, "tablet");
    std::fs::create_dir_all(tablet.dir.join("papers")).unwrap();
    std::fs::copy(&file, tablet.dir.join("papers").join("mine.pdf")).unwrap();
    crate::papers::Wallet::change_at(&tablet.places(), |w| w.put(crate::papers::Paper { id: "mine".into(), title: "Mine".into(), file: "papers/mine.pdf".into(), ..crate::papers::Paper::default() })).unwrap();
    let at_tablet = tablet.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill_november.pdf", "application/pdf", PDF)]);
    let by_hand = tablet.arrive(std::slice::from_ref(&keep), &[at_tablet], false);
    assert_eq!(by_hand.done.iter().map(|d| (d.act.result.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("sioul:paper/mine", false)]);
    // Two files of one name: two papers, each its own bytes.
    let twice = Device::new(&base, "twice");
    let both = twice.store(1, "Shop <shop@shop.example.org>", GENUINE, "Two bills", "2026-11-20", &[("bill.pdf", "application/pdf", PDF), ("bill.pdf", "application/pdf", OTHER_PDF)]);
    let two = twice.arrive(&[keep_papers(&[])], &[both], false);
    assert_eq!(two.done.len(), 2);
    let wallet = twice.wallet();
    let bytes: Vec<Vec<u8>> = wallet.papers.iter().map(|p| std::fs::read(wallet.file_path(p).unwrap()).unwrap()).collect();
    assert_eq!(bytes.len(), 2);
    assert_ne!(bytes[0], bytes[1], "each paper its own file");
    // Filled in since (an end date): yours now, Undo leaves it and its file.
    let filled = two.done[0].act.clone();
    let id = crate::links::id_of(&filled.result);
    crate::papers::Wallet::change_at(&twice.places(), |w| {
        let mut paper = w.get(&id).cloned().unwrap();
        paper.until = Some(jiff::civil::date(2027, 11, 20));
        w.put(paper);
    })
    .unwrap();
    assert!(!undo(&filled, &twice.place(), Some(&twice.places()), &|_| None, 3).unwrap().put_back);
    assert_eq!((twice.wallet().papers.len(), std::fs::read_dir(twice.dir.join("papers")).unwrap().count()), (2, 2));
    // Undo: the paper and its file go back out.
    let undone = undo(&act, &desk.place(), Some(&desk.places()), &|_| None, 3).unwrap();
    assert!(undone.put_back);
    assert!(desk.wallet().papers.is_empty() && !file.exists());
    let _ = std::fs::remove_dir_all(&base);
}

/// The antivirus: a phone, which can ask none, keeps the file marked
/// unchecked; a computer with one reads it when the wallet comes, and takes
/// it out on every device when it refuses it (said once), or takes the mark
/// off when clean; a refusal at arrival keeps nothing and says "not for
/// this one" for good, and takes out the paper a phone kept of those bytes.
#[test]
fn a_phone_keeps_unchecked_and_a_computer_refuses() {
    crate::config::stand_ins_only();
    let base = scratch("antivirus");
    let phone = Device::new(&base, "phone");
    let mail = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]);
    let out = phone.arrive_scanned(&[keep_papers(&[])], std::slice::from_ref(&mail), false, Scanned::NoAntivirus);
    assert_eq!(out.done.len(), 1);
    let wallet = phone.wallet();
    assert!(wallet.papers[0].unchecked, "kept, marked unchecked");
    let file = wallet.file_path(&wallet.papers[0]).unwrap();
    // A computer, the wallet and the file come: its antivirus refuses it.
    let desk = Device::new(&base, "desk");
    std::fs::create_dir_all(desk.dir.join("papers")).unwrap();
    std::fs::copy(phone.dir.join(crate::papers::MANIFEST), desk.dir.join(crate::papers::MANIFEST)).unwrap();
    std::fs::copy(&file, desk.dir.join("papers").join(file.file_name().unwrap())).unwrap();
    let refused = desk.engine(&[], Scanned::Infected("Eicar".into())).settle(&Translator::new("en"));
    assert_eq!(refused.taken_out, ["bill"], "said once, by its title");
    assert!(desk.wallet().papers.is_empty() && std::fs::read_dir(desk.dir.join("papers")).unwrap().count() == 0, "taken out with its file");
    // Clean on another computer: the mark taken off.
    let laptop = Device::new(&base, "laptop");
    std::fs::create_dir_all(laptop.dir.join("papers")).unwrap();
    std::fs::copy(phone.dir.join(crate::papers::MANIFEST), laptop.dir.join(crate::papers::MANIFEST)).unwrap();
    std::fs::copy(&file, laptop.dir.join("papers").join(file.file_name().unwrap())).unwrap();
    laptop.engine(&[], Scanned::Clean).settle(&Translator::new("en"));
    assert!(!laptop.wallet().papers[0].unchecked);
    // At arrival, refused: nothing kept, the paper kept unchecked of those bytes taken out, never again.
    let at_phone = phone.store(2, "Shop <shop@shop.example.org>", GENUINE, "Your bill again", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]);
    let out = phone.arrive_scanned(&[keep_papers(&[])], std::slice::from_ref(&at_phone), false, Scanned::Infected("Eicar".into()));
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-infected" && !r.waits), "{out:?}");
    assert!(phone.wallet().papers.is_empty(), "the unchecked paper of those bytes taken out");
    assert!(Acts::read(&phone.acts).undone("r-paper", "mid:sale-2@shop.example.org"));
    assert!(phone.arrive_scanned(&[keep_papers(&[])], &[at_phone], false, Scanned::NoAntivirus).done.is_empty(), "never kept after");
    let _ = std::fs::remove_dir_all(&base);
}

/// Where no antivirus can be asked, none is: a file a rule keeps is marked
/// at once (the antivirus, which would refuse it, never asked) and the
/// unchecked papers are not read; where one can be, each paper is asked
/// once a run, known by its file's size and time, and asked again once its
/// file changed.
#[test]
fn an_antivirus_is_asked_only_where_one_can_be() {
    crate::config::stand_ins_only();
    let base = scratch("can-scan");
    let tr = Translator::new("en");
    let phone = Device::new(&base, "phone");
    let mail = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]);
    let none_here = |device: &Device, rules: &[Rule]| {
        let mut engine = device.engine(rules, Scanned::Infected("never asked".into()));
        engine.can_scan = false;
        engine
    };
    let engine = none_here(&phone, &[keep_papers(&[])]);
    let out = engine.on_arrival(&engine.judge(&[mail]), false, &tr);
    assert_eq!(out.done.len(), 1, "{out:?}");
    assert!(out.done[0].act.unchecked && phone.wallet().papers[0].unchecked, "kept, marked, the antivirus never asked");
    let settled = none_here(&phone, &[]).settle(&tr);
    assert!(settled.taken_out.is_empty() && phone.wallet().papers[0].unchecked, "no paper read");
    // A computer with one: asked once a run, again once the file changed.
    let desk = Device::new(&base, "desk");
    let wallet = phone.wallet();
    let file = wallet.file_path(&wallet.papers[0]).unwrap();
    std::fs::create_dir_all(desk.dir.join("papers")).unwrap();
    std::fs::copy(phone.dir.join(crate::papers::MANIFEST), desk.dir.join(crate::papers::MANIFEST)).unwrap();
    let there = desk.dir.join("papers").join(file.file_name().unwrap());
    std::fs::copy(&file, &there).unwrap();
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let settle = || {
        let mut engine = desk.engine(&[], Scanned::Clean);
        let asked = std::sync::Arc::clone(&asked);
        engine.scan = Box::new(move |_: &Path| {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Scanned::Unanswered("busy".into())
        });
        engine.settle(&tr);
    };
    settle();
    settle();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1, "once a run");
    let later = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
    std::fs::File::options().write(true).open(&there).unwrap().set_modified(later).unwrap();
    settle();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2, "its file changed: asked again");
    assert!(desk.wallet().papers[0].unchecked, "unanswered: still marked");
    let _ = std::fs::remove_dir_all(&base);
}

/// A device still on 0.1.0 that rewrites the wallet drops the mark "not
/// checked by an antivirus": a newer device puts it back from the record at
/// its next settle while the file is the one the rule kept; never once an
/// antivirus read it clean, nor once its file was replaced.
#[test]
fn a_mark_an_older_sioul_dropped_is_put_back() {
    crate::config::stand_ins_only();
    let base = scratch("mark-back");
    let tr = Translator::new("en");
    let drop_marks = |device: &Device| {
        crate::papers::Wallet::change_at(&device.places(), |w| {
            for mut paper in w.papers.clone() {
                paper.unchecked = false;
                w.put(paper);
            }
        })
        .unwrap();
    };
    let phone = Device::new(&base, "phone");
    let mail = phone.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]);
    assert_eq!(phone.arrive_scanned(&[keep_papers(&[])], &[mail], false, Scanned::NoAntivirus).done.len(), 1);
    drop_marks(&phone);
    phone.engine(&[keep_papers(&[])], Scanned::NoAntivirus).settle(&tr);
    assert!(phone.wallet().papers[0].unchecked, "put back");
    // Read clean where an antivirus can be asked: the mark goes for good.
    phone.engine(&[], Scanned::Clean).settle(&tr);
    assert!(!phone.wallet().papers[0].unchecked);
    phone.engine(&[keep_papers(&[])], Scanned::NoAntivirus).settle(&tr);
    assert!(!phone.wallet().papers[0].unchecked, "never put back after a clean read");
    // Its file replaced by yours: never put back either, and said so once in the record.
    let tablet = Device::new(&base, "tablet");
    let mail = tablet.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill", "2026-11-20", &[("bill.pdf", "application/pdf", PDF)]);
    assert_eq!(tablet.arrive_scanned(&[keep_papers(&[])], &[mail], false, Scanned::NoAntivirus).done.len(), 1);
    let wallet = tablet.wallet();
    std::fs::write(wallet.file_path(&wallet.papers[0]).unwrap(), b"%PDF-1.4\n% mine\n").unwrap();
    drop_marks(&tablet);
    tablet.engine(&[keep_papers(&[])], Scanned::NoAntivirus).settle(&tr);
    assert!(!tablet.wallet().papers[0].unchecked, "another file: left as it is");
    assert!(Acts::read(&tablet.acts).all.iter().any(|a| a.act == super::acts::MARK_OFF));
    let _ = std::fs::remove_dir_all(&base);
}

/// Names from mail made safe and unique by their content: no path, no
/// device's name, no leading dot, no character Windows refuses, a stem of
/// 60 characters at most, the extension in lower case, the digest's first
/// eight characters after the stem; types read from the bytes.
#[test]
fn names_from_mail_are_made_safe() {
    let sum = "9e1c03ab77";
    assert_eq!(kept_name("bill.PDF", sum), "bill-9e1c03ab.pdf");
    assert_eq!(kept_name("../../etc/passwd.pdf", sum), "passwd-9e1c03ab.pdf");
    assert_eq!(kept_name("..\\..\\boot.ini", sum), "boot-9e1c03ab.ini");
    assert_eq!(kept_name("CON.pdf", sum), "CON-9e1c03ab.pdf");
    assert_eq!(kept_name(".hidden.pdf", sum), "hidden-9e1c03ab.pdf");
    assert_eq!(kept_name("a:b*c?.pdf", sum), "a-b-c--9e1c03ab.pdf");
    assert_eq!(kept_name("", sum), "paper-9e1c03ab");
    let long = kept_name(&format!("{}.pdf", "x".repeat(300)), sum);
    assert_eq!(long.len(), 60 + 1 + 8 + 4, "{long}");
    assert!(content_agrees("pdf", b"%PDF-1.7\n") && !content_agrees("pdf", b"<html>"));
    assert!(!content_agrees("image", b"<svg xmlns=\"\"/>") && content_agrees("image", b"\x89PNG\r\n"));
}

/// A message as a delivery report, a code or a notice is: its raw text
/// written under the account's folder (`folder`: "" the inbox), come at
/// `hhmm` UTC on 22 November 2026.
fn raw_in(device: &Device, folder: &str, n: u32, hhmm: &str, raw: &str) -> PathBuf {
    let cur = device.mail.join(folder).join("cur");
    std::fs::create_dir_all(&cur).unwrap();
    let path = cur.join(format!("{n}.U1-{n}.sioul{}2,S", crate::maildir::INFO));
    std::fs::write(&path, raw).unwrap();
    let at = format!("2026-11-22T{hhmm}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(u64::try_from(at.timestamp().as_second()).unwrap());
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
    path
}

/// What Sioul recognises in a message, on real-shaped mail with invented
/// names: a refused payment, a sign-in notice, something waiting on a site,
/// a parcel, a renewal, a delivery report (by its shape), in English and
/// French; a newsletter's words never make a refused payment.
#[test]
fn the_kinds_of_phase_two_are_recognised() {
    crate::config::stand_ins_only();
    let base = scratch("kinds");
    let desk = Device::new(&base, "desk");
    let engine = desk.engine(&[], Scanned::Clean);
    let words = crate::words::Words::builtin();
    let kinds = |path: PathBuf| super::message::kinds_of(&engine.judge(&[path])[0], &words);
    let shop = "Shop <shop@shop.example.org>";
    assert!(kinds(desk.store(1, shop, GENUINE, "Your direct debit was rejected: direct debit rejected", "2026-11-22", &[])).contains(&"payment-refused"));
    assert!(kinds(desk.store(2, shop, GENUINE, "Prélèvement rejeté sur votre contrat", "2026-11-22", &[])).contains(&"payment-refused"));
    assert!(kinds(desk.store(3, shop, GENUINE, "New sign-in to your account", "2026-11-22", &[])).contains(&"sign-in-notice"));
    assert!(kinds(desk.store(4, shop, GENUINE, "Un nouveau document est disponible", "2026-11-22", &[])).contains(&"site-waits"));
    assert!(kinds(desk.store(5, shop, GENUINE, "Your parcel is out for delivery", "2026-11-22", &[])).contains(&"parcel"));
    assert!(kinds(desk.store(6, shop, GENUINE, "Your subscription will renew on 1 December", "2026-11-22", &[])).contains(&"renewal"));
    let report = "From: Mail Delivery System <MAILER-DAEMON@mx.you.example.org>\r\nTo: you@you.example.org\r\nSubject: Undelivered Mail Returned to Sender\r\nMessage-ID: <dsn-1@mx.you.example.org>\r\nDate: Sun, 22 Nov 2026 10:05:00 +0000\r\nMIME-Version: 1.0\r\nContent-Type: multipart/report; report-type=delivery-status; boundary=\"r\"\r\n\r\n--r\r\nContent-Type: text/plain\r\n\r\nYour message could not be delivered.\r\n--r\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns; mx.you.example.org\r\n\r\nFinal-Recipient: rfc822; friend@elsewhere.example\r\nAction: failed\r\nStatus: 5.1.1\r\n--r\r\nContent-Type: text/rfc822-headers\r\n\r\nMessage-ID: <sale-7@shop.example.org>\r\nSubject: Hello\r\n--r--\r\n";
    let path = raw_in(&desk, "", 8, "10:05", report);
    assert!(kinds(path.clone()).contains(&"bounce"));
    let card = crate::maildir::read_one(&path).unwrap();
    assert_eq!(reported_ids(&std::fs::read(&path).unwrap(), &card), ["sale-7@shop.example.org"]);
    // A list's mail that nothing proves, speaking of refused payments, is no refused payment of yours.
    let list = raw_in(&desk, "", 9, "10:06", &(format!("Authentication-Results: mx.provider.example; {FAILED}\r\n") + "From: News <news@shop.example.org>\r\nList-Id: <news.shop.example.org>\r\nList-Unsubscribe: <mailto:leave@shop.example.org>\r\nSubject: How to avoid a payment refused\r\nMessage-ID: <news-9@shop.example.org>\r\nDate: Sun, 22 Nov 2026 10:06:00 +0000\r\nContent-Type: text/plain\r\n\r\nTips.\r\n"));
    assert!(!kinds(list).contains(&"payment-refused"));
    let _ = std::fs::remove_dir_all(&base);
}

/// On a blank profile (no rule of yours, every preset as Sioul ships it):
/// a refused payment becomes a task, due the next business day, and a
/// message sent from a task's draft marks that task done, Undo opening it
/// again; a delivery report is said on the message sent; a sign-in notice is
/// filed with the code before it; a site's notice is tied to its site.
/// Switched off, a preset does nothing.
#[test]
fn the_suggested_presets_run_on_a_blank_profile() {
    crate::config::stand_ins_only();
    let base = scratch("presets");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let refused = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Direct debit rejected for your order", "2026-11-22", &[]);
    let out = desk.arrive(&[], std::slice::from_ref(&refused), false);
    let made: Vec<&Done> = out.done.iter().filter(|d| d.act.rule == "preset:payment-refused-task").collect();
    assert_eq!(made.len(), 1, "{out:?}");
    let uid = task_uid("preset:payment-refused-task", "mid:sale-1@shop.example.org");
    let text = std::fs::read_to_string(desk.list.dir.join(format!("{uid}.ics"))).unwrap();
    assert!(text.contains("SUMMARY:Payment refused: Direct debit rejected for your order") && text.contains("DUE;VALUE=DATE:20261123"), "{text}");
    // Switched off: nothing.
    std::fs::remove_dir_all(&desk.acts).ok();
    std::fs::remove_file(desk.list.dir.join(format!("{uid}.ics"))).unwrap();
    let mut off = desk.engine(&[], Scanned::Clean);
    off.config.presets.insert("payment-refused-task".into(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    let judged = off.judge(std::slice::from_ref(&refused));
    assert!(off.on_arrival(&judged, false, &tr).done.is_empty() && desk.tasks().is_empty());
    // Send marks the task done: a task with a draft, the message sent from it in Sent.
    let task_text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VTODO\r\nUID:t-write\r\nDTSTAMP:20261121T090000Z\r\nCREATED:20261121T090000Z\r\nSUMMARY:Write to the shop\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    std::fs::write(desk.list.dir.join("t-write.ics"), task_text).unwrap();
    LocalLinks::add_all(&desk.dir.join("links.toml"), &[crate::links::Edge { from: "mid:sale-5@shop.example.org".into(), to: "sioul:task/t-write".into(), how: SENT_FOR.into() }]).unwrap();
    let sent = desk.store_in(".Sent", 5, "You <you@you.example.org>", "", "About my order", "2026-11-22", &[]);
    // The same message in the inbox, as a forged copy would be: never yours.
    let out = desk.arrive(&[], std::slice::from_ref(&sent), false);
    let closed: Vec<&Done> = out.done.iter().filter(|d| d.act.act == "closed").collect();
    assert_eq!(closed.len(), 1, "{out:?}");
    let now_text = std::fs::read_to_string(desk.list.dir.join("t-write.ics")).unwrap();
    assert!(now_text.contains("STATUS:COMPLETED"), "{now_text}");
    assert_eq!(closed[0].line, "“About my order”: sent, its task done.");
    let find = |_: &str| Some(desk.list.clone());
    undo(&closed[0].act, &desk.place(), Some(&desk.places()), &find, 0).unwrap();
    assert!(std::fs::read_to_string(desk.list.dir.join("t-write.ics")).unwrap().contains("STATUS:NEEDS-ACTION"), "Undo opens it again");
    let inbox_copy = desk.store(6, "You <you@you.example.org>", "", "About my order", "2026-11-22", &[]);
    assert!(desk.arrive(&[], &[inbox_copy], false).done.iter().all(|d| d.act.act != "closed"), "your address in the inbox is not mail you sent");
    // A delivery report said on the message you sent.
    let report = "From: Mail Delivery System <MAILER-DAEMON@mx.you.example.org>\r\nTo: you@you.example.org\r\nSubject: Undelivered Mail Returned to Sender\r\nMessage-ID: <dsn-1@mx.you.example.org>\r\nIn-Reply-To: <sale-5@shop.example.org>\r\nAuthentication-Results: mx.provider.example; spf=pass smtp.mailfrom=mx.you.example.org; dkim=pass header.d=you.example.org\r\nDate: Sun, 22 Nov 2026 10:05:00 +0000\r\nMIME-Version: 1.0\r\nContent-Type: multipart/report; report-type=delivery-status; boundary=\"r\"\r\n\r\n--r\r\nContent-Type: text/plain\r\n\r\nYour message could not be delivered.\r\n--r\r\nContent-Type: message/delivery-status\r\n\r\nAction: failed\r\n--r--\r\n";
    let bounce = raw_in(&desk, "", 8, "10:05", report);
    let mut engine = desk.engine(&[], Scanned::Clean);
    engine.mail_roots = vec![crate::mailindex::Root { account: "home".into(), path: desk.mail.clone(), folders: Vec::new() }];
    let judged = engine.judge(std::slice::from_ref(&bounce));
    let out = engine.on_arrival(&judged, false, &tr);
    // From a server's daemon: filed with the automatic senders (a stranger's report would wait in the screener, which lets it be said all the same).
    assert!(matches!(judged[0].lane, crate::porch::Lane::Filed | crate::porch::Lane::Screener), "{:?}", judged[0].lane);
    let said: Vec<&Done> = out.done.iter().filter(|d| d.act.act == "sent").collect();
    assert_eq!(said.len(), 1, "{out:?}");
    assert!(desk.ties().links.iter().any(|e| e.how == BOUNCE_TIE && e.from == "mid:dsn-1@mx.you.example.org" && e.to == "mid:sale-5@shop.example.org"));
    assert!(out.done.iter().all(|d| d.act.act == "sent"), "nothing else acts on held mail: {out:?}");
    // A forged report is held for good.
    let forged = raw_in(&desk, "", 9, "10:06", &report.replace("dsn-1@", "dsn-2@").replace("spf=pass smtp.mailfrom=mx.you.example.org; dkim=pass header.d=you.example.org", "spf=fail smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=mx.you.example.org"));
    let judged = engine.judge(&[forged]);
    assert!(engine.on_arrival(&judged, false, &tr).done.iter().all(|d| d.act.act != "sent"), "a report nothing proves is never said");
    // A sign-in notice filed with the code its sender sent ten minutes before.
    let head = |n: u32, subject: &str, hhmm: &str, text: &str| format!("Authentication-Results: mx.provider.example; {GENUINE}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <sale-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 {hhmm}:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain\r\n\r\n{text}\r\n");
    raw_in(&desk, "", 20, "09:50", &head(20, "Your verification code", "09:50", "Your verification code is 482913. It expires in 10 minutes."));
    let notice = raw_in(&desk, "", 21, "10:00", &head(21, "New sign-in to your account", "10:00", "Someone signed in to your account from a new device."));
    let judged = engine.judge(std::slice::from_ref(&notice));
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(out.done.iter().any(|d| d.act.act == "code" && d.act.result == "mid:sale-20@shop.example.org"), "{out:?}");
    assert!(desk.ties().links.iter().any(|e| e.how == CODE_TIE && e.from == "mid:sale-21@shop.example.org"));
    // A site's notice tied to its site, whose mail it is.
    let site: Config = toml::from_str("[[account]]\nid = \"shop-space\"\nkind = \"portal\"\nname = \"Shop space\"\nurl = \"https://space.shop.example.org\"\nannounced_by = [\"shop.example.org\"]\n").unwrap();
    engine.config.accounts = site.accounts;
    let waits = raw_in(&desk, "", 22, "10:10", &head(22, "A new document is available", "10:10", "Log in to read it."));
    let judged = engine.judge(std::slice::from_ref(&waits));
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(out.done.iter().any(|d| d.act.act == "site" && d.act.result == "sioul:site/shop-space"), "{out:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A refused payment makes its task and its mark only from a sender you
/// deal with (29 December 2026): a bulk message saying so, proven as its
/// own unknown domain and filed with the newsletters, makes neither, nor
/// does it from a domain whose mail you only read; the same from the domain
/// of one of your sites, verified, makes both; from a sender let in through
/// the screener, the task.
#[test]
fn a_refused_payment_makes_a_task_only_from_a_sender_you_deal_with() {
    crate::config::stand_ins_only();
    let base = scratch("refused-dealt");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let bulk = |n: u32| format!("Authentication-Results: mx.provider.example; {STRANGER}\r\nFrom: Billing <billing@other.example>\r\nTo: you@you.example.org\r\nMessage-ID: <sale-{n}@other.example>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\nPrecedence: bulk\r\nList-Unsubscribe: <mailto:leave@other.example>\r\nSubject: Votre paiement a été rejeté\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nMettez à jour votre carte.\r\n");
    let engine_with = |dealings: crate::spam::vouched::Dealings| {
        let mut engine = desk.engine(&[], Scanned::Clean);
        // The French and English packs on every machine (its message is French): never the
        // machine's languages, which read English alone on an English one.
        engine.words = crate::words::Words::builtin();
        engine.senders = Senders::default();
        engine.config.presets.insert("payment-refused-asks".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
        engine.dealings = std::cell::OnceCell::from(std::sync::Arc::new(dealings));
        engine
    };
    let refused = |out: &Outcome| out.done.iter().filter(|d| d.act.rule.starts_with("preset:payment-refused")).map(|d| d.act.rule.clone()).collect::<Vec<String>>();
    // Nobody you deal with: filed with the newsletters, recognised, and nothing made.
    let engine = engine_with(crate::spam::vouched::Dealings::default());
    let judged = engine.judge(&[raw_in(&desk, "", 31, "10:00", &bulk(31))]);
    assert_eq!(judged[0].lane, crate::porch::Lane::Filed, "{:?}", judged[0].reasons);
    assert!(super::message::kinds_of(&judged[0], &engine.words).contains(&"payment-refused"));
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(refused(&out).is_empty(), "{out:?}");
    assert!(desk.tasks().is_empty());
    // Its mail merely read before (kept in the inbox, Seen): still nobody you deal with.
    let mut kept = crate::spam::vouched::Dealings::default();
    kept.with("other.example", crate::spam::vouched::Dealing::Kept);
    let engine = engine_with(kept);
    let judged = engine.judge(&[raw_in(&desk, "", 34, "10:02", &bulk(34))]);
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(refused(&out).is_empty(), "read once is no dealing: {out:?}");
    assert!(desk.tasks().is_empty());
    // The domain of one of your sites, verified: the task and the mark.
    let mut site = crate::spam::vouched::Dealings::default();
    site.with("other.example", crate::spam::vouched::Dealing::Site);
    let engine = engine_with(site);
    let judged = engine.judge(&[raw_in(&desk, "", 32, "10:01", &bulk(32))]);
    let out = engine.on_arrival(&judged, false, &tr);
    let made = refused(&out);
    assert!(made.contains(&"preset:payment-refused-task".to_string()) && made.contains(&"preset:payment-refused-asks".to_string()), "{out:?}");
    // A sender let in through the screener (the shop, in these tests' engine): the task.
    let shop = desk.store(33, "Shop <shop@shop.example.org>", GENUINE, "Direct debit rejected for your order", "2026-11-22", &[]);
    assert!(desk.arrive(&[], &[shop], false).done.iter().any(|d| d.act.rule == "preset:payment-refused-task"));
    let _ = std::fs::remove_dir_all(&base);
}

/// A refused payment from a biller who has a card of yours and whom you deal
/// with makes its task: the preset no longer passes over a sender with a card.
/// Billers' other wordings read as a refused payment, in French and English;
/// « Résiliation » alone does not (it also announces an ordinary end). The
/// same notice held by the Porch (each held lane, the junk folder), an answer
/// in a conversation and a sender nothing proves never make it (hardening).
#[test]
fn a_biller_with_a_card_gets_its_task_and_held_mail_never_does() {
    crate::config::stand_ins_only();
    let base = scratch("refused-card");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let card = crate::contacts::Contact {
        uid: "biller-card".into(),
        key: "/books/biller-card.vcf".into(),
        name: "Zz Energy".into(),
        emails: vec![crate::contacts::Labeled { label: String::new(), value: "billing@other.example".into() }],
        ..crate::contacts::Contact::default()
    };
    let engine = {
        let mut engine = desk.engine(&[], Scanned::Clean);
        engine.words = crate::words::Words::builtin();
        engine.senders = Senders { contacts: std::sync::Arc::new(crate::porch::Book::of(&[card], None)), ..Senders::default() };
        let mut dealt = crate::spam::vouched::Dealings::default();
        dealt.with("other.example", crate::spam::vouched::Dealing::Book);
        engine.dealings = std::cell::OnceCell::from(std::sync::Arc::new(dealt));
        engine
    };
    let notice = |n: u32, extra: &str, results: &str, subject: &str| format!("Authentication-Results: mx.provider.example; {results}\r\nFrom: Zz Energy <billing@other.example>\r\nTo: you@you.example.org\r\nMessage-ID: <sale-{n}@other.example>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\n{extra}Subject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nBonjour.\r\n");
    let made = |out: &Outcome| out.done.iter().filter(|d| d.act.rule == "preset:payment-refused-task").count();
    for (n, subject) in [(41, "Échec d'approvisionnement de votre compte"), (42, "Your payment was unsuccessful"), (43, "Please update your payment information")] {
        let judged = engine.judge(&[raw_in(&desk, "", n, "10:00", &notice(n, "", STRANGER, subject))]);
        assert!(super::message::kinds_of(&judged[0], &engine.words).contains(&"payment-refused"), "{subject}");
    }
    let ending = engine.judge(&[raw_in(&desk, "", 44, "10:00", &notice(44, "", STRANGER, "Résiliation de votre contrat"))]);
    assert!(!super::message::kinds_of(&ending[0], &engine.words).contains(&"payment-refused"), "an ordinary end");
    // The biller with a card you deal with: its task.
    let judged = engine.judge(&[raw_in(&desk, "", 45, "10:01", &notice(45, "", STRANGER, "Your payment was unsuccessful"))]);
    let seen = super::message::seen(&judged[0], &engine.senders, None, &engine.words, None);
    assert_eq!(seen.cards, ["biller-card"], "the sender has a card");
    assert!(!held(&judged[0]), "{:?} {:?}", judged[0].lane, judged[0].reasons);
    assert_eq!(made(&engine.on_arrival(&judged, false, &tr)), 1, "its task");
    // The same notice as the Porch holds it, lane by lane: never a task.
    let lanes = [crate::porch::Lane::SetAside, crate::porch::Lane::Forged, crate::porch::Lane::Hostile, crate::porch::Lane::Review, crate::porch::Lane::Screener, crate::porch::Lane::Public("press".into())];
    for (n, lane) in (50..).zip(lanes) {
        let mut kept = engine.judge(&[raw_in(&desk, "", n, "10:02", &notice(n, "", STRANGER, "Your payment was unsuccessful"))]);
        kept[0].lane = lane.clone();
        assert!(held(&kept[0]), "{lane:?}");
        assert_eq!(made(&engine.on_arrival(&kept, false, &tr)), 0, "{lane:?}");
    }
    // In the junk folder; an answer in a conversation; a sender nothing proves.
    let junk = engine.judge(&[raw_in(&desk, ".Junk", 60, "10:03", &notice(60, "", STRANGER, "Your payment was unsuccessful"))]);
    assert_eq!(made(&engine.on_arrival(&junk, false, &tr)), 0, "in the junk folder");
    let answer = engine.judge(&[raw_in(&desk, "", 61, "10:04", &notice(61, "In-Reply-To: <sale-45@other.example>\r\n", STRANGER, "Re: Your payment was unsuccessful"))]);
    assert_eq!(made(&engine.on_arrival(&answer, false, &tr)), 0, "an answer in a conversation");
    let forged = engine.judge(&[raw_in(&desk, "", 62, "10:05", &notice(62, "", "spf=fail smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=other.example", "Your payment was unsuccessful"))]);
    assert_eq!(made(&engine.on_arrival(&forged, false, &tr)), 0, "a sender nothing proves");
    let _ = std::fs::remove_dir_all(&base);
}

/// A refused payment as billers send it (shaped on real mail, invented
/// names): bulk headers and an unsubscribe link, the words a few words
/// apart and agreed ("a été rejeté", "a malheureusement été rejetée");
/// recognised from a proven sender, never from an unproven one nor in an
/// answer of a conversation. A bank's sign-in notice with words in between.
#[test]
fn a_refused_payment_is_recognised_as_billers_write_it() {
    crate::config::stand_ins_only();
    let base = scratch("refused");
    let desk = Device::new(&base, "desk");
    let engine = desk.engine(&[], Scanned::Clean);
    let words = crate::words::Words::builtin();
    let kinds = |path: PathBuf| super::message::kinds_of(&engine.judge(&[path])[0], &words);
    let bulk = |n: u32, results: &str, extra: &str, subject: &str, text: &str| format!("Authentication-Results: mx.provider.example; {results}\r\nFrom: Energy <factures@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <bill-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\nPrecedence: bulk\r\nList-Unsubscribe: <mailto:leave@shop.example.org>\r\n{extra}Subject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{text}\r\n");
    let first = raw_in(&desk, "", 1, "10:00", &bulk(1, GENUINE, "", "Votre paiement a été rejeté : choisissez une autre solution de paiement", "Bonjour, votre paiement est rejeté."));
    assert!(kinds(first).contains(&"payment-refused"));
    let second = raw_in(&desk, "", 2, "10:01", &bulk(2, GENUINE, "", "Information sur votre contrat", "Notre dernière tentative de prélèvement a malheureusement été rejetée."));
    assert!(kinds(second).contains(&"payment-refused"));
    let english = raw_in(&desk, "", 3, "10:02", &bulk(3, GENUINE, "", "Your payment was declined", "We could not take the amount due."));
    assert!(kinds(english).contains(&"payment-refused"));
    let forged = raw_in(&desk, "", 4, "10:03", &bulk(4, FORGED, "", "Votre paiement a été rejeté", "Cliquez ici."));
    assert!(!kinds(forged).contains(&"payment-refused"), "never from a sender nothing proves");
    let answer = raw_in(&desk, "", 5, "10:04", &bulk(5, GENUINE, "In-Reply-To: <bill-1@shop.example.org>\r\n", "Re: Votre paiement a été rejeté", "Je vous rappelle demain."));
    assert!(!kinds(answer).contains(&"payment-refused"), "an answer in a conversation is a person writing about it");
    let bank = raw_in(&desk, "", 6, "10:05", &bulk(6, GENUINE, "", "Connexion à votre Espace Client depuis un nouvel appareil", "Si ce n'est pas vous, contactez-nous.").replace("Precedence: bulk\r\nList-Unsubscribe: <mailto:leave@shop.example.org>\r\n", ""));
    assert!(kinds(bank).contains(&"sign-in-notice"));
    // Under a newsletter's headers, from a proven sender (the owner's rule of 16 December 2026): a sign-in
    // notice, a site's notice and a receipt are recognised; the same receipt from a sender nothing proves is not.
    let alert = raw_in(&desk, "", 7, "10:06", &bulk(7, GENUINE, "", "New sign-in to your account", "Was it you?"));
    assert!(kinds(alert).contains(&"sign-in-notice"));
    let receipt = raw_in(&desk, "", 8, "10:07", &bulk(8, GENUINE, "", "Your receipt for your payment", "Thank you."));
    assert!(kinds(receipt).contains(&"payment-made"));
    let bait = raw_in(&desk, "", 9, "10:08", &bulk(9, FORGED, "", "Your receipt for your payment", "Click."));
    assert!(!kinds(bait).contains(&"payment-made"), "never from a sender nothing proves");
    let _ = std::fs::remove_dir_all(&base);
}

/// A sign-in notice is a security warning: joined to the code before it
/// only when the code's message is proven and from the same domain, and
/// shown on the Porch with its code, each said on the other's row; a forged
/// "code" never absorbs it.
#[test]
fn a_sign_in_notice_joined_to_its_code_stays_on_the_porch() {
    crate::config::stand_ins_only();
    let base = scratch("joined");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let mut engine = desk.engine(&[], Scanned::Clean);
    engine.mail_roots = vec![crate::mailindex::Root { account: "home".into(), path: desk.mail.clone(), folders: Vec::new() }];
    let head = |n: u32, results: &str, subject: &str, hhmm: &str, text: &str| format!("Authentication-Results: mx.provider.example; {results}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <sale-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 {hhmm}:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain\r\n\r\n{text}\r\n");
    // A forged code alone: nothing joined.
    let forged = raw_in(&desk, "", 30, "09:55", &head(30, FORGED, "Your verification code", "09:55", "Your verification code is 482913."));
    let notice = raw_in(&desk, "", 31, "10:00", &head(31, GENUINE, "New sign-in to your account", "10:00", "Someone signed in to your account from a new device."));
    let judged = engine.judge(std::slice::from_ref(&notice));
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(out.done.iter().all(|d| d.act.act != "code"), "a forged code never takes the notice: {out:?}");
    // A proven code before it: joined, and both shown.
    let code = raw_in(&desk, "", 32, "09:52", &head(32, GENUINE, "Your verification code", "09:52", "Your verification code is 715204."));
    let notice2 = raw_in(&desk, "", 33, "10:01", &head(33, GENUINE, "New sign-in to your account", "10:01", "Someone signed in again."));
    let judged = engine.judge(std::slice::from_ref(&notice2));
    let out = engine.on_arrival(&judged, false, &tr);
    let joined: Vec<&Done> = out.done.iter().filter(|d| d.act.act == "code").collect();
    assert_eq!(joined.iter().map(|d| d.act.result.as_str()).collect::<Vec<_>>(), ["mid:sale-32@shop.example.org"], "{out:?}");
    let items = engine.judge(&[forged, notice, code, notice2]);
    let folds = crate::view::Folds::of(&items, &desk.ties(), &engine.config);
    let shown = crate::view::fold(items.iter().collect(), &folds);
    assert_eq!(shown.len(), 4, "nothing hidden");
    assert_eq!(folds.joined.get("mid:sale-33@shop.example.org"), Some(&"porch-joined-notice"));
    assert_eq!(folds.joined.get("mid:sale-32@shop.example.org"), Some(&"porch-joined-code"));
    let _ = std::fs::remove_dir_all(&base);
}

/// A project handed over (phase 36): the message that carried its page marks
/// it sent, on the message's day (G.5); the project then waits for the
/// answer, to look at again a week later, what it says already kept (G.6);
/// each has its Undo. A letter only tied to the message, or whose PDF
/// changed since, did not leave with it; the presets off do nothing.
#[test]
fn a_page_that_left_by_mail_is_marked_sent_and_its_project_waits() {
    use crate::letters::{Letters, State};
    crate::config::stand_ins_only();
    let base = scratch("handed-over");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let places = desk.places();
    std::fs::create_dir_all(&places.records).unwrap();
    let projects = crate::projects::file_in(&places.records);
    std::fs::write(&projects, "[[project]]\nid = \"gift-cards\"\ntitle = \"Gift cards\"\n").unwrap();
    let nobody = crate::letter::NoProfile;
    let context = crate::letter::Context::new(jiff::civil::date(2026, 11, 20), &nobody);
    let header = crate::letter::Header { shape: crate::letter::PAGE.into(), subject: "Gift cards".into(), ..crate::letter::Header::default() };
    let (page, other) = Letters::try_change_at(&places, |all| {
        let (mut page, _) = crate::letter::written::create(all, header.clone(), "Can you do the next step?", "", &context)?;
        page.project = "gift-cards".into();
        page.extra.push((crate::dossier::KEY.into(), "\"gift-cards\"".into()));
        all.put(page.clone());
        let (other, _) = crate::letter::written::create(all, crate::letter::Header { subject: "Another".into(), ..header.clone() }, "Not sent.", "", &context)?;
        Ok((page, other))
    })
    .unwrap();
    let (uri, other_uri) = (crate::links::letter_uri(&page.id), crate::links::letter_uri(&other.id));
    // What Send finds: the letter whose PDF is attached, never one only tied.
    let letters = Letters::load_at(&places).unwrap();
    let attached = desk.dir.join("attached.pdf");
    std::fs::copy(letters.file_path(&page), &attached).unwrap();
    let tied = [uri.clone(), other_uri.clone(), "sioul:project/gift-cards".to_string()];
    assert_eq!(crate::wiring::handed::carried(&letters, &tied, std::slice::from_ref(&attached)), std::slice::from_ref(&uri));
    std::fs::write(&attached, b"%PDF changed since").unwrap();
    assert!(crate::wiring::handed::carried(&letters, &tied, &[attached]).is_empty());
    LocalLinks::add_all(&desk.dir.join("links.toml"), &[crate::links::Edge { from: "mid:sale-7@shop.example.org".into(), to: uri.clone(), how: SENT_FOR.into() }, crate::links::Edge { from: "mid:sale-7@shop.example.org".into(), to: other_uri, how: "link".into() }]).unwrap();
    let state = |id: &str| Letters::load_at(&places).unwrap().get(id).unwrap().state;
    let items = || Letters::load_at(&places).unwrap().list.iter().map(|l| crate::wiring::filed::of_letter(l, &[], &jiff::tz::TimeZone::UTC)).collect::<Vec<_>>();
    let kinds: std::collections::BTreeSet<&'static str> = ["letter"].into();
    let with_file = || {
        let mut engine = desk.engine(&[], Scanned::Clean);
        engine.store = ProjectStore::open(&places).ok();
        engine
    };
    // This device saw the page a draft.
    let mut memory = crate::wiring::objects::Memory::load(&desk.dir.join("memory.json"));
    with_file().on_items(&items(), &kinds, &mut memory, &tr);
    let sent = desk.store_in(".Sent", 7, "You <you@you.example.org>", "", "Gift cards", "2026-11-22", &[]);
    let mut off = desk.engine(&[], Scanned::Clean);
    off.config.presets.insert(crate::wiring::declare::LETTER_LEFT.into(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    let judged = off.judge(std::slice::from_ref(&sent));
    assert!(off.on_arrival(&judged, false, &tr).done.is_empty() && state(&page.id) == State::Draft);
    let out = desk.arrive(&[], std::slice::from_ref(&sent), false);
    let left: Vec<&Done> = out.done.iter().filter(|d| d.act.act == "letter-sent").collect();
    assert_eq!(left.iter().map(|d| (d.act.result.as_str(), d.act.wrote)).collect::<Vec<_>>(), [(uri.as_str(), true)], "{out:?}");
    assert_eq!((state(&page.id), state(&other.id)), (State::Sent, State::Draft));
    assert_eq!(left[0].line, "“Gift cards”: the letter it carried is marked sent.");
    // Its project, at the next look: nobody named as the helper.
    let waits = with_file().on_items(&items(), &kinds, &mut memory, &tr);
    assert_eq!(waits.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("project-waits", "sioul:project/gift-cards", true)], "{waits:?}");
    let project = || ProjectStore::open(&places).unwrap().get("gift-cards").cloned().unwrap();
    assert_eq!((project().waiting_for.as_deref(), project().look_again.as_deref()), (Some("The answer"), Some("2026-11-29")));
    assert!(with_file().on_items(&items(), &kinds, &mut memory, &tr).done.is_empty(), "once");
    // Undo, each while it is as the rule left it.
    let here = desk.place();
    let (find, lists) = (|_: &str| None, Vec::new);
    let u = crate::wiring::dispatch::Undoing { place: &here, places: Some(&places), find_list: &find, all_lists: &lists, now_ms: 0 };
    assert!(crate::wiring::dispatch::put_back(&waits.done[0].act, &u).unwrap());
    assert_eq!((project().waiting_for, project().look_again), (None, None));
    crate::projects::set_waiting(&projects, "gift-cards", "The shop's list", "").unwrap();
    assert!(!crate::wiring::dispatch::put_back(&waits.done[0].act, &u).unwrap(), "said by hand since");
    assert!(crate::wiring::dispatch::put_back(&left[0].act, &u).unwrap());
    assert_eq!(state(&page.id), State::Draft);
    let _ = std::fs::remove_dir_all(&base);
}

/// A task is done by Send only when it has no step still open; a delivery
/// report's returned headers name the message that failed before its
/// References, which name the thread; a site's notices fold only while a
/// rule folds them; a preset's parameters changed in the editor are the
/// ones it runs with.
#[test]
fn send_reports_folds_and_a_preset_s_parameters() {
    crate::config::stand_ins_only();
    let base = scratch("review");
    let desk = Device::new(&base, "desk");
    // A task with a step still open: Send leaves it to you.
    let task = |uid: &str, parent: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261121T090000Z\r\nSUMMARY:{uid}\r\n{parent}STATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
    std::fs::write(desk.list.dir.join("t-big.ics"), task("t-big", "")).unwrap();
    std::fs::write(desk.list.dir.join("t-step.ics"), task("t-step", "RELATED-TO;RELTYPE=PARENT:t-big\r\n")).unwrap();
    LocalLinks::add_all(&desk.dir.join("links.toml"), &[crate::links::Edge { from: "mid:sale-5@shop.example.org".into(), to: "sioul:task/t-big".into(), how: SENT_FOR.into() }]).unwrap();
    let sent = desk.store_in(".Sent", 5, "You <you@you.example.org>", "", "About the leak", "2026-11-22", &[]);
    let out = desk.arrive(&[], &[sent], false);
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-open-steps"), "{out:?}");
    assert!(std::fs::read_to_string(desk.list.dir.join("t-big.ics")).unwrap().contains("STATUS:NEEDS-ACTION"));
    // The returned headers first.
    let report = "From: MAILER-DAEMON@mx.you.example.org\r\nMessage-ID: <dsn-9@mx.you.example.org>\r\nReferences: <thread-1@shop.example.org>\r\nContent-Type: multipart/report; boundary=\"r\"\r\n\r\n--r\r\nContent-Type: text/rfc822-headers\r\n\r\nMessage-ID: <mine-2@you.example.org>\r\n--r--\r\n";
    let card = crate::card::Card::from_bytes(report.as_bytes()).unwrap();
    assert_eq!(reported_ids(report.as_bytes(), &card), ["mine-2@you.example.org", "thread-1@shop.example.org"]);
    // An accented letter across the eleventh byte of a line, before the name is known: read past, no panic.
    let accented = report.replace("Message-ID: <mine-2", "0123456789é refusé\r\nMessage-ID: <mine-2");
    assert_eq!(reported_ids(accented.as_bytes(), &card), ["mine-2@you.example.org", "thread-1@shop.example.org"]);
    // Folds: only while a rule folds.
    let mut engine = desk.engine(&[], Scanned::Clean);
    let notice = desk.store(40, "Shop <shop@shop.example.org>", GENUINE, "A new document is available", "2026-11-22", &[]);
    let items = engine.judge(&[notice]);
    let ties = LocalLinks { links: vec![crate::links::Edge { from: "mid:sale-40@shop.example.org".into(), to: "sioul:site/shop-space".into(), how: SITE_TIE.into() }] };
    assert_eq!(crate::view::Folds::of(&items, &ties, &engine.config).sites.len(), 1);
    engine.config.presets.insert("site-notice-folds".into(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    assert!(crate::view::Folds::of(&items, &ties, &engine.config).sites.is_empty(), "switched off: nothing folded");
    // A preset's parameters: the days and the list as you changed them.
    let mut config = Config::default();
    config.presets.insert("payment-refused-task".into(), crate::config::PresetSettings { params: [("days".to_string(), "3".to_string()), ("list".to_string(), "local/work".to_string())].into_iter().collect(), ..Default::default() });
    let preset = super::declare::presets().into_iter().find(|p| p.id == "payment-refused-task").unwrap();
    let rule = preset_with_params(&config, &preset);
    assert_eq!((rule.then.with.get("days"), rule.then.with.get("list")), (Some(&Param::Number(3)), Some(&Param::Text("local/work".into()))));
    assert_eq!(rule.then.with.get("title"), preset.rule.then.with.get("title"), "what you did not change, as shipped");
    let _ = std::fs::remove_dir_all(&base);
}

/// Each converter, on the same message as its older setting: a route's tie
/// is the tie the route makes; a route's task keeps the route's identifier,
/// so that the route and the rule make one task; a topic's "Always" gives
/// the same topic. The converted rules run in the engine; the older
/// settings stay written for an older device, and nothing is made twice.
#[test]
fn converted_settings_do_what_they_did() {
    crate::config::stand_ins_only();
    let base = scratch("converted");
    let mut desk = Device::new(&base, "desk");
    desk.routes = vec![crate::projects::Route { id: "r1".into(), from_domains: vec!["shop.example.org".into()], makes: "pay".into(), ..Default::default() }];
    let tr = Translator::new("en");
    let file = desk.store(50, "Shop <shop@shop.example.org>", GENUINE, "Order 42 confirmed", "2026-11-22", &[]);
    let mut engine = desk.engine(&[], Scanned::Clean);
    if let Some(store) = engine.store.as_mut() {
        store.projects[1].models.push(crate::projects::Model { id: "pay".into(), name: "Pay".into(), prefix: "Pay:".into(), ..Default::default() });
    }
    let judged = engine.judge(std::slice::from_ref(&file));
    // Before: the route's tie, as arriving mail takes it.
    let before = super::arrival::project_ties(&judged, &LocalLinks::default());
    assert_eq!(before.len(), 1, "{:?}", judged[0].lane);
    // The conversion of what the readers show.
    let mut said = crate::topics::labels::Said::default();
    said.senders.entry("shop@shop.example.org".into()).or_default().push(("shop".into(), crate::topics::labels::Rule::Always));
    let read = super::readers::read_all(engine.store.as_ref(), None, &[], &said);
    let plan = super::migrate::plan(&read, &Rules::default(), &super::words::Names::default(), &tr);
    assert_eq!(plan.becomes.iter().map(|c| c.kind).collect::<Vec<_>>(), ["project-route", "route-task", "topic-sender"]);
    engine.rules.rules = plan.rules.iter().map(|r| Rule { since: 0, ..r.clone() }).collect();
    engine.models = super::store::models(&engine.rules, engine.store.as_ref());
    // A device on 6f139e2a runs the route itself (its routes never retired): its task first, as `routetasks::make` writes it.
    let now = noon();
    let gate = crate::porch::Gate::new(engine.sources.clone(), engine.store.clone(), SenderList::parse("*@shop.example.org"), engine.senders.clone(), now.timestamp().as_second());
    let list = desk.list.clone();
    let lists = move |_: &crate::projects::Model| Some(list.clone());
    let workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    let older_ties = LocalLinks::default();
    let zone = jiff::tz::TimeZone::UTC;
    let making = crate::routetasks::Making { config: &engine.config, own: &engine.own, lists: &lists, workdays: &workdays, known: &|_| false, ties: &older_ties, zone: &zone, now: &now };
    let routed = crate::routetasks::on_arrival(&gate, engine.store.as_ref().unwrap(), std::slice::from_ref(&file), &making, &desk.dir.join("older-links.toml"));
    assert_eq!(desk.tasks().len(), 1, "the route's task: {routed:?}");
    let uid = desk.tasks()[0].file_stem().unwrap().to_string_lossy().to_string();
    // This device runs the rule on the same message: the same task, never a second.
    let out = engine.on_arrival(&judged, false, &tr);
    let acts: Vec<(&str, &str, bool)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str(), d.act.wrote)).collect();
    assert!(acts.contains(&("tie", "sioul:project/secret", true)), "{acts:?}");
    assert!(desk.ties().links.iter().any(|e| *e == before[0]), "the route's very tie");
    assert!(acts.contains(&("task", crate::links::task_uri(&uid).as_str(), false)), "the route's task, found: never a second: {acts:?}");
    assert_eq!(desk.tasks().len(), 1);
    assert!(acts.contains(&("topic", "shop", true)), "{acts:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// One pass, two accounts: the index a code is looked for in is the
/// notice's own account's, whichever message of the pass came first; a
/// route's words in a long message's text are read in its first lines, as
/// the route read them, once converted.
#[test]
fn each_account_its_index_and_a_route_reads_its_first_lines() {
    crate::config::stand_ins_only();
    let base = scratch("accounts");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let work = base.join("work-mail");
    std::fs::create_dir_all(work.join("cur")).unwrap();
    let mut engine = desk.engine(&[], Scanned::Clean);
    let mut second = engine.sources[0].clone();
    second.account = Some("work".into());
    second.folder = work.clone();
    engine.sources.push(second);
    engine.mail_roots = vec![crate::mailindex::Root { account: "home".into(), path: desk.mail.clone(), folders: Vec::new() }, crate::mailindex::Root { account: "work".into(), path: work.clone(), folders: Vec::new() }];
    let head = |n: u32, subject: &str, hhmm: &str, text: &str| format!("Authentication-Results: mx.provider.example; {GENUINE}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <sale-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 {hhmm}:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain\r\n\r\n{text}\r\n");
    let write = |dir: &Path, n: u32, hhmm: &str, raw: &str| {
        let path = dir.join("cur").join(format!("{n}.U1-{n}.sioul{}2,S", crate::maildir::INFO));
        std::fs::write(&path, raw).unwrap();
        let at = format!("2026-11-22T{hhmm}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(u64::try_from(at.timestamp().as_second()).unwrap())).unwrap();
        path
    };
    let first = raw_in(&desk, "", 60, "10:00", &head(60, "Hello", "10:00", "Nothing."));
    write(&work, 61, "09:55", &head(61, "Your verification code", "09:55", "Your verification code is 715204."));
    let notice = write(&work, 62, "10:01", &head(62, "New sign-in to your account", "10:01", "Someone signed in."));
    let judged = engine.judge(&[first, notice]);
    let out = engine.on_arrival(&judged, false, &tr);
    assert!(out.done.iter().any(|d| d.act.act == "code" && d.act.result == "mid:sale-61@shop.example.org"), "{out:?}");
    // A route's text words: its first lines alone, before and after conversion.
    let long = format!("{}\r\nRenewal of your lease.", "word ".repeat(1500));
    let path = raw_in(&desk, "", 63, "10:02", &head(63, "News", "10:02", &long));
    let card = crate::maildir::read_one(&path).unwrap();
    let route = crate::projects::Route { id: "r9".into(), text_contains: vec!["lease".into()], ..Default::default() };
    let before = route.explain(&card).is_some();
    let store = crate::projects::ProjectStore { root: base.clone(), notes: base.clone(), projects: vec![crate::projects::Project { id: "home".into(), title: "Home".into(), routes: vec![route], ..Default::default() }], ties: Default::default(), people: Default::default() };
    let rule = &super::readers::of_projects(&store)[0].rule;
    let judged = engine.judge(&[path]);
    let seen = super::message::seen(&judged[0], &engine.senders, None, &engine.words, None);
    assert_eq!(super::message::holds(&rule.when, &seen), before, "the rule reads what the route read");
    assert!(!before, "past the first lines");
    let _ = std::fs::remove_dir_all(&base);
}

/// A delivery report of one kind, arrived after the message it reports
/// (`sale-5@shop.example.org`, in Sent), on a blank profile: what Sioul
/// recognises in it, and the report the sent message's "Not delivered"
/// opens (`view::undelivered`: the tie "bounce-said" made), none unmarked.
/// The words read: `languages`' packs, else the first ones.
fn report_on_sent(name: &str, languages: &[&str], report: &str) -> (Vec<&'static str>, Option<String>) {
    crate::config::stand_ins_only();
    let base = scratch(name);
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    desk.store_in(".Sent", 5, "You <you@you.example.org>", "", "About my order", "2026-11-22", &[]);
    let bounce = raw_in(&desk, "", 8, "10:05", report);
    let mut engine = desk.engine(&[], Scanned::Clean);
    engine.mail_roots = vec![crate::mailindex::Root { account: "home".into(), path: desk.mail.clone(), folders: Vec::new() }];
    if !languages.is_empty() {
        let mut config = Config::default();
        config.words.insert("languages".into(), toml::Value::Array(languages.iter().map(|l| toml::Value::String((*l).to_string())).collect()));
        engine.words = crate::words::Words::of(&config);
    }
    let judged = engine.judge(std::slice::from_ref(&bounce));
    let kinds = super::message::kinds_of(&judged[0], &engine.words);
    engine.on_arrival(&judged, false, &tr);
    let marked = crate::view::undelivered(&desk.ties()).get("mid:sale-5@shop.example.org").cloned();
    let _ = std::fs::remove_dir_all(&base);
    (kinds, marked)
}

/// A report's head, from `from` at `domain`, proven by its domain's signature.
fn report_head(from: &str, domain: &str, subject: &str, content_type: &str) -> String {
    format!("From: {from}\r\nTo: you@you.example.org\r\nSubject: {subject}\r\nMessage-ID: <dsn-1@{domain}>\r\nAuthentication-Results: mx.provider.example; spf=pass smtp.mailfrom={domain}; dkim=pass header.d={domain}\r\nDate: Sun, 22 Nov 2026 10:05:00 +0000\r\nMIME-Version: 1.0\r\nContent-Type: {content_type}\r\n\r\n")
}

/// The message sent, as a report returns it: its headers, its text.
const RETURNED: &str = "Message-ID: <sale-5@shop.example.org>\r\nFrom: You <you@you.example.org>\r\nTo: friend@elsewhere.example\r\nSubject: About my order\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\n\r\nPrint: To Ann, 50 EUR.\r\n";

/// A standard report (RFC 3464: multipart/report, its message/delivery-status
/// saying "failed"), the whole message returned as message/rfc822 and no
/// In-Reply-To: the Message-ID inside the returned message finds it.
#[test]
fn a_standard_report_marks_the_message_it_returns() {
    let report = report_head("Mail Delivery System <MAILER-DAEMON@mx.example.net>", "mx.example.net", "Undelivered Mail Returned to Sender", "multipart/report; report-type=delivery-status; boundary=\"r\"")
        + "--r\r\nContent-Type: text/plain\r\n\r\nYour message could not be delivered to one or more recipients.\r\n--r\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns; mx.example.net\r\n\r\nFinal-Recipient: rfc822; friend@elsewhere.example\r\nAction: failed\r\nStatus: 5.1.1\r\n--r\r\nContent-Type: message/rfc822\r\n\r\n"
        + RETURNED
        + "--r--\r\n";
    let (kinds, marked) = report_on_sent("dsn-standard", &[], &report);
    assert!(kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked.as_deref(), Some("mid:dsn-1@mx.example.net"));
}

/// A server's own wording, no standard part (Exim's): its daemon and its
/// subject, the message returned in the text.
#[test]
fn a_daemon_s_plain_notice_marks_the_message_it_returns() {
    let report = report_head("Mail Delivery System <Mailer-Daemon@mx.example.net>", "mx.example.net", "Mail delivery failed: returning message to sender", "text/plain; charset=us-ascii")
        + "This message was created automatically by mail delivery software.\r\n\r\nA message that you sent could not be delivered to one or more of its recipients.\r\n\r\n  friend@elsewhere.example\r\n    mailbox unavailable\r\n\r\n------ This is a copy of the message, including all the headers. ------\r\n\r\n"
        + RETURNED;
    let (kinds, marked) = report_on_sent("dsn-plain", &[], &report);
    assert!(kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked.as_deref(), Some("mid:dsn-1@mx.example.net"));
}

/// A postmaster's notice in each language of the words' packs: its subject
/// as servers write it in that language.
#[test]
fn a_postmaster_s_notice_in_each_language_marks_the_message() {
    for (language, subject) in [("fr", "Non remis : About my order"), ("de", "Unzustellbar: About my order"), ("es", "No se puede entregar: About my order"), ("it", "Non recapitabile: About my order"), ("en", "Returned mail: see transcript for details")] {
        let report = report_head("postmaster@mx.example.net", "mx.example.net", subject, "text/plain; charset=utf-8") + "Delivery has failed.\r\n\r\n" + RETURNED;
        let (kinds, marked) = report_on_sent(&format!("dsn-{language}"), &[language, "en"], &report);
        assert!(kinds.contains(&"bounce"), "{language}: {kinds:?}");
        assert_eq!(marked.as_deref(), Some("mid:dsn-1@mx.example.net"), "{language}");
    }
    // The same subject from anyone but a server's daemon is no report.
    let shop = report_head("Shop <news@mx.example.net>", "mx.example.net", "Unzustellbar: About my order", "text/plain; charset=utf-8") + "Hello.\r\n" + RETURNED;
    let (kinds, marked) = report_on_sent("dsn-not-daemon", &["de", "en"], &shop);
    assert!(!kinds.contains(&"bounce") && marked.is_none(), "{kinds:?}");
}

/// Gmail's report: "Mail Delivery Subsystem", "Delivery Status Notification (Failure)".
#[test]
fn gmail_s_report_marks_the_message_it_returns() {
    let report = report_head("Mail Delivery Subsystem <mailer-daemon@googlemail.com>", "googlemail.com", "Delivery Status Notification (Failure)", "multipart/report; report-type=delivery-status; boundary=\"g\"")
        + "--g\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\nAddress not found\r\nYour message wasn't delivered to friend@elsewhere.example because the address couldn't be found.\r\n--g\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns; googlemail.com\r\n\r\nFinal-Recipient: rfc822; friend@elsewhere.example\r\nAction: failed\r\nStatus: 5.1.1\r\nDiagnostic-Code: smtp; 550 5.1.1 The email account that you tried to reach does not exist.\r\n--g\r\nContent-Type: message/rfc822\r\n\r\n"
        + RETURNED
        + "--g--\r\n";
    let (kinds, marked) = report_on_sent("dsn-gmail", &[], &report);
    assert!(kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked.as_deref(), Some("mid:dsn-1@googlemail.com"));
}

/// Exchange's report: "Undeliverable:", signed "Microsoft Outlook" from your
/// own server's system mailbox or postmaster (set aside for that borrowed
/// name, said all the same), the returned headers alone (text/rfc822-headers);
/// and the same notice without its standard part, known by its sender and its
/// subject. The same name from another domain's postmaster, someone you wrote
/// to who knows your Message-ID, is the non-delivery lure: never said, nor
/// from any address but a daemon's (review of 10 December, F6).
#[test]
fn exchange_s_report_marks_the_message_it_returns() {
    let ours = "you.example.org";
    let from = |local: &str, domain: &str| format!("Microsoft Outlook <{local}@{domain}>");
    let headers = RETURNED.split("\r\n\r\n").next().unwrap().to_string() + "\r\n";
    let report = |from: &str, domain: &str| {
        report_head(from, domain, "Undeliverable: About my order", "multipart/report; report-type=delivery-status; boundary=\"x\"")
            + "--x\r\nContent-Type: text/plain; charset=us-ascii\r\n\r\nYour message to friend@elsewhere.example couldn't be delivered.\r\n--x\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns;mail.example\r\n\r\nFinal-recipient: RFC822; friend@elsewhere.example\r\nAction: failed\r\nStatus: 5.4.1\r\n--x\r\nContent-Type: text/rfc822-headers\r\n\r\n"
            + &headers
            + "--x--\r\n"
    };
    let system = from("MicrosoftExchange329e71ec88ae4615bbc36ab6ce41109e", ours);
    let (kinds, marked) = report_on_sent("dsn-exchange", &[], &report(&system, ours));
    assert!(kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked.as_deref(), Some("mid:dsn-1@you.example.org"));
    let plain = report_head(&system, ours, "Undeliverable: About my order", "text/plain; charset=us-ascii") + "Your message couldn't be delivered.\r\n\r\n" + &headers;
    let (kinds, marked) = report_on_sent("dsn-exchange-plain", &[], &plain);
    assert!(kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked.as_deref(), Some("mid:dsn-1@you.example.org"));
    assert_eq!(report_on_sent("dsn-exchange-o365", &[], &report(&from("postmaster", ours), ours)).1.as_deref(), Some("mid:dsn-1@you.example.org"), "Microsoft 365's: from your domain's postmaster");
    let lure = report(&from("postmaster", "their.example.net"), "their.example.net");
    let (kinds, marked) = report_on_sent("dsn-exchange-lure", &[], &lure);
    assert!(kinds.contains(&"bounce"), "a report all the same: {kinds:?}");
    assert_eq!(marked, None, "another domain's postmaster under a borrowed name: never said");
    assert_eq!(report_on_sent("dsn-exchange-posing", &[], &report(&from("support", ours), ours)).1, None, "a borrowed name from no daemon: never said");
}

/// A report that says delivery is only delayed (`Action: delayed`) is no
/// failure, whatever its subject: the message may still arrive, and stays unmarked.
#[test]
fn a_delayed_report_leaves_the_message_unmarked() {
    let report = report_head("Mail Delivery Subsystem <mailer-daemon@googlemail.com>", "googlemail.com", "Delivery Status Notification (Delay)", "multipart/report; report-type=delivery-status; boundary=\"d\"")
        + "--d\r\nContent-Type: text/plain\r\n\r\nYour message to friend@elsewhere.example has been delayed. We'll retry for 46 more hours.\r\n--d\r\nContent-Type: message/delivery-status\r\n\r\nFinal-Recipient: rfc822; friend@elsewhere.example\r\nAction: delayed\r\nStatus: 4.4.1\r\n--d\r\nContent-Type: message/rfc822\r\n\r\n"
        + RETURNED
        + "--d--\r\n";
    let (kinds, marked) = report_on_sent("dsn-delayed", &[], &report);
    assert!(!kinds.contains(&"bounce"), "{kinds:?}");
    assert_eq!(marked, None);
}

/// What a rule did on the server at a fetch is never "put back" from the
/// rules' history: a reply sent cannot be taken back, and a message moved
/// is put back from the fetch's own Undo. An act no declaration records is
/// refused too, never said done.
#[test]
fn an_act_on_the_server_or_unknown_is_never_said_put_back() {
    crate::config::stand_ins_only();
    let base = scratch("no-undo");
    let desk = Device::new(&base, "desk");
    for name in ["reply", "mail-trash", "mail-move-to-folder", "mail-archive", "a-name-no-rule-knows"] {
        let act = Act { at: 1, rule: "r".into(), object: "mid:m1@friend.example".into(), act: name.into(), result: "x".into(), wrote: true, ..Act::default() };
        assert_eq!(undo(&act, &desk.place(), Some(&desk.places()), &|_| None, 2).err().as_deref(), Some("rules-act-no-undo"), "{name}");
    }
    // A failed reply, written down but not done, has no Undo either.
    let failed = Act { at: 1, rule: "r".into(), object: "mid:m1@friend.example".into(), act: "reply".into(), result: "k".into(), ..Act::default() };
    assert!(undo(&failed, &desk.place(), Some(&desk.places()), &|_| None, 2).is_err());
}

/// A notice told (a "tell" act, which no declaration records) undone on
/// another device: taken here once, nothing to put back, never a problem at
/// each pass.
#[test]
fn a_notice_undone_elsewhere_is_taken_once_without_a_problem() {
    crate::config::stand_ins_only();
    let base = scratch("tell-taken");
    let (desk, phone) = (Device::new(&base, "desk"), Device::new(&base, "phone"));
    let told = Act { at: 1, rule: "r".into(), object: "mid:m1@friend.example".into(), act: "tell".into(), result: "notice:m1".into(), wrote: true, depth: 1, ..Act::default() };
    super::acts::append(&phone.place().log(), std::slice::from_ref(&told)).unwrap();
    super::acts::append(&desk.place().log(), &[Act { at: 2, undone: true, back: true, act: String::new(), wrote: false, depth: 0, ..told.clone() }]).unwrap();
    phone.receive_acts(&desk);
    assert_eq!(Acts::read(&phone.acts).to_take_back("phone").len(), 1);
    let engine = phone.engine(&[], Scanned::Clean);
    assert_eq!(engine.take_back(), Ok(Vec::new()), "nothing put back, no problem");
    assert!(Acts::read(&phone.acts).to_take_back("phone").is_empty(), "taken: never asked again");
}

/// A wait with a delay (« two days after the shelf is painted », written in
/// the task waited for by `tasks::set_gap`, RFC 9253 §4) is a wait too: a
/// rule never closes a task that still waits so, as the plan and the
/// reminders already read it (TODO 15s): `open_steps_or_waits` asks
/// `composed::waits_open`, which reads both forms, per turn, and a delay still
/// running after the shelf is done.
#[test]
fn a_wait_with_a_delay_keeps_a_rule_from_closing_the_task() {
    crate::config::stand_ins_only();
    let base = scratch("wait-delay");
    let desk = Device::new(&base, "desk");
    let now = noon();
    let zone = now.time_zone().clone();
    let edit = |title: &str| crate::tasks::TaskEdit { title: title.into(), ..crate::tasks::TaskEdit::default() };
    let paint = crate::tasks::new_task(&edit("Paint the shelf"), "t-paint", &zone, &now).unwrap();
    let paint = crate::tasks::set_gap(&paint, "t-books", crate::tasks::Gap::minutes(2 * 1440), &now).unwrap();
    std::fs::write(desk.list.dir.join("t-paint.ics"), &paint).unwrap();
    let books = crate::tasks::new_task(&edit("Put the books back"), "t-books", &zone, &now).unwrap();
    std::fs::write(desk.list.dir.join("t-books.ics"), &books).unwrap();
    let engine = desk.engine(&[], Scanned::Clean);
    let waiting = crate::tasks::task_of_text(&books, &zone).unwrap();
    assert!(engine.open_steps_or_waits("t-books", &waiting), "the books wait for the shelf, two days after it is painted");
    // Painted now: the two days still run.
    let painted = crate::tasks::set_status(&paint, crate::tasks::Status::Completed, &zone, &now).unwrap();
    std::fs::write(desk.list.dir.join("t-paint.ics"), &painted).unwrap();
    let engine = desk.engine(&[], Scanned::Clean);
    assert!(engine.open_steps_or_waits("t-books", &waiting), "painted today: two days to wait still");
    // An hour and a half to dry: it waits for its time of day, then no more.
    let quick = crate::tasks::set_gap(&paint, "t-books", crate::tasks::Gap::minutes(90), &now).unwrap();
    let just = crate::tasks::set_status(&quick, crate::tasks::Status::Completed, &zone, &now).unwrap();
    std::fs::write(desk.list.dir.join("t-paint.ics"), &just).unwrap();
    assert!(desk.engine(&[], Scanned::Clean).open_steps_or_waits("t-books", &waiting), "painted now: an hour and a half to wait still");
    let early = crate::tasks::set_status(&quick, crate::tasks::Status::Completed, &zone, &(&now - jiff::Span::new().hours(2))).unwrap();
    std::fs::write(desk.list.dir.join("t-paint.ics"), &early).unwrap();
    assert!(!desk.engine(&[], Scanned::Clean).open_steps_or_waits("t-books", &waiting), "painted two hours ago: dry");
    let _ = std::fs::remove_dir_all(&base);
}

/// What a message asks of you (the mail rows' design, 16 December 2026): a
/// bill's preset marks it "check", once on every device, as the act itself;
/// Undo takes the mark away for good; switched off, the preset marks nothing.
#[test]
fn a_message_s_mark_is_made_once_and_undone() {
    crate::config::stand_ins_only();
    let base = scratch("asks");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let mut engine = desk.engine(&[], Scanned::Clean);
    engine.config.presets.insert("bill-asks".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
    let bill = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your bill for November", "2026-11-22", &[]);
    let judged = engine.judge(std::slice::from_ref(&bill));
    let out = engine.on_arrival(&judged, false, &tr);
    let marked: Vec<&Done> = out.done.iter().filter(|d| d.act.act == super::asks::ACT).collect();
    assert_eq!(marked.len(), 1, "{out:?}");
    assert_eq!((marked[0].act.rule.as_str(), marked[0].act.result.as_str()), ("preset:bill-asks", "check"));
    let acts = Acts::read(&desk.acts);
    assert_eq!(super::asks::of(&acts, |_| true).get("mid:sale-1@shop.example.org").map(String::as_str), Some("check"));
    // Once: a second pass marks nothing more.
    let mut again = desk.engine(&[], Scanned::Clean);
    again.config.presets.insert("bill-asks".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
    assert!(again.on_arrival(&again.judge(std::slice::from_ref(&bill)), false, &tr).done.iter().all(|d| d.act.act != super::asks::ACT));
    // Undo: the mark goes.
    let find = |_: &str| Some(desk.list.clone());
    undo(&marked[0].act, &desk.place(), Some(&desk.places()), &find, 0).unwrap();
    assert!(super::asks::of(&Acts::read(&desk.acts), |_| true).is_empty());
    let _ = std::fs::remove_dir_all(&base);
}


/// A project's mail card's block saved, its rule run over the mail already
/// here (« Also for what is already here », `for_already_here`): a message
/// that came before the rule is tied to its project, once; asked again,
/// nothing more; a rule turned off runs nothing.
#[test]
fn a_block_saved_ties_the_mail_already_here() {
    crate::config::stand_ins_only();
    let base = scratch("block-past");
    let desk = Device::new(&base, "desk");
    let tr = Translator::new("en");
    let mail = desk.store(1, "Shop <shop@shop.example.org>", GENUINE, "Your order 4 is ready", "2026-11-20", &[]);
    let tie = Rule { since: 1_796_000_000, ..rule("r-tie", vec![condition("sender-domain", "is", "example.org")], "message", "tie-to-project", &[("project", Param::Text("gift-cards".into()))]) };
    let tied = || desk.ties().links.iter().filter(|e| e.how == "project" && e.from == "mid:sale-1@shop.example.org" && e.to == "sioul:project/gift-cards").count();
    let engine = desk.engine(std::slice::from_ref(&tie), Scanned::Clean);
    let judged = engine.judge(std::slice::from_ref(&mail));
    assert_eq!(tied(), 0);
    let out = engine.for_already_here("r-tie", &judged, &tr);
    assert_eq!(out.done.len(), 1, "{out:?}");
    assert_eq!(tied(), 1, "tied to its project");
    let engine = desk.engine(std::slice::from_ref(&tie), Scanned::Clean);
    assert!(engine.for_already_here("r-tie", &engine.judge(std::slice::from_ref(&mail)), &tr).done.is_empty(), "once");
    assert_eq!(tied(), 1);
    let off = Rule { on: false, ..tie.clone() };
    let engine = desk.engine(std::slice::from_ref(&off), Scanned::Clean);
    assert!(engine.for_already_here("r-tie", &engine.judge(std::slice::from_ref(&mail)), &tr).done.is_empty(), "off: nothing");
    let _ = std::fs::remove_dir_all(&base);
}

/// A payment refused is one task per sender (preset F.8, phase 37): the next
/// notice while it is open is tied to it. The payment that goes through
/// marks it done (F.14), once: put back to do, a later receipt leaves it to
/// you. Another sender's receipt, and one that came before, close nothing;
/// a notice after the task is done makes a new one.
#[test]
fn a_payment_that_goes_through_closes_the_task_its_refusal_made() {
    crate::config::stand_ins_only();
    let base = scratch("paid-after");
    let desk = Device::new(&base, "desk");
    let says = |n: u32, at: &str, subject: &str| raw_in(&desk, "", n, at, &format!("Authentication-Results: mx.provider.example; {GENUINE}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <paid-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nPayment of 620.00 EUR.\r\n"));
    let acts = |out: &Outcome| out.done.iter().filter(|d| ["preset:payment-refused-task", "preset:payment-through-closes-task"].contains(&d.act.rule.as_str())).map(|d| d.act.clone()).collect::<Vec<Act>>();
    let names = |out: &Outcome| acts(out).iter().map(|a| a.act.clone()).collect::<Vec<String>>();
    let status = |uid: &str| crate::tasks::task_of_text(&std::fs::read_to_string(desk.list.dir.join(format!("{uid}.ics"))).unwrap(), &jiff::tz::TimeZone::UTC).unwrap().status;
    let (refused, paid) = ("Your payment was declined", "Your receipt for your payment");
    // A receipt with nothing refused before: nothing.
    assert!(names(&desk.arrive(&[], &[says(1, "08:00", paid)], false)).is_empty());
    // Refused, refused again in the same fetch, read in any order: one task, both messages tied to it.
    let out = desk.arrive(&[], &[says(3, "09:30", refused), says(2, "09:00", refused)], false);
    assert_eq!(names(&out), ["task", "task-joined"], "{:?} {:?}", out.done, out.problems);
    assert_eq!(desk.tasks().len(), 1);
    let first = links::id_of(&acts(&out)[0].result);
    assert_eq!(acts(&out)[1].result, links::task_uri(&first));
    assert_eq!(desk.ties().links.iter().filter(|e| e.from == links::task_uri(&first) && e.how == "made").count(), 2, "{:?}", desk.ties().links);
    assert!(!acts(&out)[0].sender.is_empty() && !acts(&out)[0].sender.contains("shop"), "a digest, never the address");
    // The receipt that came before the notice, fetched late, closes nothing; another sender's neither.
    assert!(names(&desk.arrive(&[], &[says(4, "08:30", paid)], false)).is_empty());
    let other = desk.store(5, "Other <hello@other.example>", STRANGER, paid, "2026-11-22", &[]);
    assert!(names(&desk.arrive(&[], &[other], false)).is_empty());
    assert_eq!(status(&first), crate::tasks::Status::NeedsAction);
    // The payment goes through: the task is done.
    let out = desk.arrive(&[], &[says(6, "10:00", paid)], false);
    assert_eq!(names(&out), ["paid-closed"], "{:?}", out.problems);
    assert_eq!(status(&first), crate::tasks::Status::Completed);
    // Undone: to do again, and a later receipt leaves it to you.
    let list = desk.list.clone();
    assert!(undo(&acts(&out)[0], &desk.place(), Some(&desk.places()), &move |_| Some(list.clone()), 1_796_000_000_000).unwrap().put_back);
    assert_eq!(status(&first), crate::tasks::Status::NeedsAction);
    assert!(names(&desk.arrive(&[], &[says(7, "10:30", paid)], false)).is_empty());
    assert_eq!(status(&first), crate::tasks::Status::NeedsAction);
    // Done by you: the next notice is another task, which the next receipt of the same fetch closes.
    let file = desk.list.dir.join(format!("{first}.ics"));
    let done = crate::tasks::set_status(&std::fs::read_to_string(&file).unwrap(), crate::tasks::Status::Completed, &jiff::tz::TimeZone::UTC, &noon()).unwrap();
    std::fs::write(&file, done).unwrap();
    let out = desk.arrive(&[], &[says(9, "11:30", paid), says(8, "11:00", refused)], false);
    assert_eq!(names(&out), ["task", "paid-closed"], "{:?}", out.problems);
    assert_eq!(desk.tasks().len(), 2);
    let _ = std::fs::remove_dir_all(&base);
}

/// A receipt closes the task of a refused payment for that amount alone:
/// another amount, or none said, by the receipt or by a notice, leaves the
/// task open.
#[test]
fn a_receipt_for_another_amount_leaves_the_refused_payment_s_task_open() {
    crate::config::stand_ins_only();
    let base = scratch("paid-other");
    let (refused, paid) = ("Your payment was declined", "Your receipt for your payment");
    for (case, notices, receipt, closes) in [
        ("same", &["Payment of 620.00 EUR."][..], "Payment of 620.00 EUR.", true),
        ("other", &["Payment of 620.00 EUR."], "Payment of 9.99 EUR.", false),
        ("currency", &["Payment of 620.00 EUR."], "Payment of 620.00 USD.", false),
        ("unsaid", &["Payment of 620.00 EUR."], "Hello.", false),
        ("unsaid-notice", &["Hello."], "Payment of 620.00 EUR.", false),
        ("neither", &["Hello."], "Hello.", false),
        ("two-payments", &["Payment of 620.00 EUR.", "Payment of 9.99 EUR."], "Payment of 9.99 EUR.", false),
    ] {
        let desk = Device::new(&base, case);
        let says = |n: usize, subject: &str, body: &str| raw_in(&desk, "", n as u32, &format!("{:02}:00", 8 + n), &format!("Authentication-Results: mx.provider.example; {GENUINE}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <other-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"));
        for (n, body) in notices.iter().enumerate() {
            desk.arrive(&[], &[says(n, refused, body)], false);
        }
        assert_eq!(desk.tasks().len(), 1, "{case}");
        let out = desk.arrive(&[], &[says(notices.len(), paid, receipt)], false);
        assert_eq!(out.done.iter().any(|d| d.act.act == "paid-closed"), closes, "{case}: {:?}", out.problems);
        let task = crate::tasks::task_of_text(&std::fs::read_to_string(&desk.tasks()[0]).unwrap(), &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!(task.status == crate::tasks::Status::NeedsAction, !closes, "{case}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices that fetched a sender's two notices in opposite orders made a
/// task each: the receipt closes both, once their lists and records met.
#[test]
fn a_receipt_closes_the_task_of_each_device() {
    crate::config::stand_ins_only();
    let base = scratch("paid-after-two");
    let (desk, phone) = (Device::new(&base, "desk"), Device::new(&base, "phone"));
    let says = |device: &Device, n: u32, at: &str, subject: &str| raw_in(device, "", n, at, &format!("Authentication-Results: mx.provider.example; {GENUINE}\r\nFrom: Shop <shop@shop.example.org>\r\nTo: you@you.example.org\r\nMessage-ID: <paid-{n}@shop.example.org>\r\nDate: Sun, 22 Nov 2026 10:00:00 +0000\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nPayment of 620.00 EUR.\r\n"));
    let (refused, paid) = ("Your payment was declined", "Your receipt for your payment");
    desk.arrive(&[], &[says(&desk, 1, "09:00", refused)], false);
    desk.arrive(&[], &[says(&desk, 2, "09:30", refused)], false);
    phone.arrive(&[], &[says(&phone, 2, "09:30", refused)], false);
    phone.arrive(&[], &[says(&phone, 1, "09:00", refused)], false);
    assert_eq!((desk.tasks().len(), phone.tasks().len()), (1, 1));
    // The lists travel; the phone's record has not come yet.
    for file in phone.tasks() {
        std::fs::copy(&file, desk.list.dir.join(file.file_name().unwrap())).unwrap();
    }
    assert_eq!(desk.tasks().len(), 2, "a task each");
    let out = desk.arrive(&[], &[says(&desk, 3, "10:00", paid)], false);
    assert_eq!(out.done.iter().filter(|d| d.act.act == "paid-closed").count(), 2, "{:?} {:?}", out.done, out.problems);
    let _ = std::fs::remove_dir_all(&base);
}

/// Only the arrival pass knows the task of a refused payment: a rule of the
/// fetch (the trash, a flag) or on another object that asks for it is said
/// not to fit; an older Sioul keeps these rules and never runs them.
#[test]
fn the_task_of_a_refused_payment_is_a_message_s_as_it_arrives() {
    let asks = || Condition { field: "refused-payment".into(), test: "missing".into(), value: Vec::new(), until: String::new() };
    assert_eq!(rule("r1", vec![asks()], "message", "trash", &[]).problem(), Some("rules-problem-pair"));
    let closes = rule("r2", vec![asks()], "task", "mark-done", &[("refused-payment", Param::Flag(true))]);
    assert_eq!(closes.problem(), None);
    assert_eq!(closes.needed(), declare::PAID_AFTER);
}

/// A moment of the rules' state later than now by more than a day (a clock set ahead then) is
/// written again as now: what waits for it waits no longer than from today.
#[test]
fn a_moment_still_to_come_is_written_again_as_now() {
    let folder = std::env::temp_dir().join(format!("sioul-since-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("presets-since");
    let now = crate::zone::now().timestamp().as_second();
    std::fs::write(&path, (now + 3 * 86_400).to_string()).unwrap();
    let read = since_in(&path);
    assert!((now..now + 60).contains(&read), "{read}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), read.to_string());
    std::fs::write(&path, (now - 86_400).to_string()).unwrap();
    assert_eq!(since_in(&path), now - 86_400, "one of the past stays");
    std::fs::write(&path, (now + 3_600).to_string()).unwrap();
    assert_eq!(since_in(&path), now + 3_600, "nor does a small difference move it");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A clock gone back for a moment (years, or months) moves no moment for good: what was written
/// is there again once the clock is right, whatever was asked meanwhile.
#[test]
fn a_clock_gone_back_for_a_moment_moves_nothing() {
    let folder = std::env::temp_dir().join(format!("sioul-since-back-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("dates-back");
    let (written, day) = (1_798_000_000, 86_400);
    for back in [7 * 365 * day, 60 * day, 2 * day] {
        std::fs::write(&path, written.to_string()).unwrap();
        let gone = written - back;
        assert_eq!(since_at(&path, gone), gone);
        assert_eq!(since_at(&path, gone + 60), gone, "one moment while it lasts");
        assert_eq!(since_at(&path, written + 5 * day), written, "{back}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written.to_string());
    }
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "nothing is left beside");
    // Ahead at first, put right, gone back, put right, ahead and back again: the first good moment each time.
    std::fs::remove_file(&path).unwrap();
    let (ahead, gone) = (written + 13 * 365 * day, written - 7 * 365 * day);
    let asked = [(ahead, ahead), (written, written), (gone, gone), (written + day, written), (gone, gone), (written + 5 * day, written)];
    for (n, (now, is)) in asked.into_iter().enumerate() {
        assert_eq!(since_at(&path, now), is, "{n}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
