// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The event card's writes, off the window's thread (the event card's design,
//! step 3; docs/qt-quick.md). Each pill, box and note of the card asks one
//! order, one field (`change`); one worker writes them one after the other,
//! in the order they were asked, each over the file as it is then, through
//! the writers the form, a drag and an agent already use. The card is told
//! when an order ends (`event_written`: the event's file, where it is now
//! when it went to another agenda, and what went wrong, "" for nothing), and
//! reads the event again. Closing the window waits a few seconds for what is
//! left (`Queue::wait_idle`). The queue is `Shared::event_writes`; the
//! forms' saves have their own (`Shared::form_writes`).

use crate::backend::{QtThread, Shared, tr};
use crate::pim;
use cxx_qt_lib::QString;
use jiff::civil::{Date, DateTime};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// Orders run one after the other by one thread, started when one is asked.
/// Kept by `Shared` (`event_writes`, `form_writes`), never a static (the
/// owner's rule of 6 December 2026: no global state); a clone is the same
/// queue.
#[derive(Clone, Default)]
pub(crate) struct Queue {
    state: Arc<Mutex<(VecDeque<Job>, bool)>>,
}

impl Queue {
    /// `job` after every order asked before it, by the queue's thread (`name`).
    pub(crate) fn put(&self, name: &str, job: Job) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.0.push_back(job);
        if !std::mem::replace(&mut state.1, true) {
            let me = self.clone();
            crate::spawn_named(name, move || me.work());
        }
    }

    fn work(&self) {
        loop {
            let job = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(job) = state.0.pop_front() else {
                    state.1 = false;
                    return;
                };
                job
            };
            // One order that breaks never stops those after it.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).is_err() {
                eprintln!("writes: an order broke");
            }
        }
    }

    pub(crate) fn idle(&self) -> bool {
        !self.state.lock().unwrap_or_else(PoisonError::into_inner).1
    }

    /// Waits for what is left to write, `limit` at most (the window closes).
    pub(crate) fn wait_idle(&self, limit: Duration) -> bool {
        let begin = Instant::now();
        while !self.idle() {
            if begin.elapsed() >= limit {
                eprintln!("writes: closing while a change is being written");
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }
}

/// One field of the event `key` changed from its card, `order` as JSON
/// ({field, …}: `written`); the window told once it is written or refused.
pub(crate) fn change(qt: &QtThread, shared: &Arc<Shared>, key: &str, order: &str) {
    let (qt, queue, shared, key, order) = (qt.clone(), shared.event_writes.clone(), Arc::clone(shared), key.to_string(), order.to_string());
    queue.put("eventwrites", Box::new(move || {
        let (at, problem) = match serde_json::from_str::<Value>(&order).map_err(|e| e.to_string()).and_then(|order| written(&qt, &shared, &key, &order)) {
            Ok(at) => (at, String::new()),
            Err(problem) => (key.clone(), problem),
        };
        if !problem.is_empty() {
            crate::backend::set_status(&qt, problem.clone());
        }
        let _ = qt.queue(move |mut sioul| sioul.as_mut().event_written(QString::from(&key), QString::from(&at), QString::from(&problem)));
    }));
}

/// A new event made from its card (creation design §2, step 7): its form's
/// fields in `calendar`, then each order its card held (`orders`, as
/// `change` takes them: its tasks to do before it, its category, its
/// area…); one after the other on the event writes' own thread, after any
/// order asked before. Its « Lier à… » held ties (`ties`) and what the form
/// itself holds (busy, its reminder) go into the one save, as the event
/// form's own `links` and `projects` (`made_edit`). Everything it wrote is
/// one change with one Undo (creation design §8 row 6, review 8 R8-4),
/// the tasks made « à faire avant » it included. The window told by
/// `event_made` with `token`: the event's file, and what went wrong ("" for
/// nothing; the event's file "" when nothing was made).
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, token: String, edit: String, calendar: String, orders: String, ties: String) {
    let (qt, queue, shared) = (qt.clone(), shared.event_writes.clone(), Arc::clone(shared));
    queue.put("eventwrites", Box::new(move || {
        let (key, problem) = made(&qt, &shared, &edit, &calendar, &orders, &ties);
        if !problem.is_empty() {
            crate::backend::set_status(&qt, problem.clone());
        }
        let _ = qt.queue(move |mut sioul| sioul.as_mut().event_made(QString::from(&token), QString::from(&key), QString::from(&problem)));
    }));
}

/// A new event's form with what its card held that the form itself holds: a
/// busy or a reminder said (the last of each), the held ties as its `links`
/// (a project's as its `projects`), and the orders left to write after it,
/// in their order. A client's tie is never written into an event (it goes to
/// the clients' own ties, `work::link`): it is given back apart.
fn made_edit(edit: &str, orders: &[Value], ties: &[String]) -> Result<(Value, Vec<Value>, Vec<String>), String> {
    let mut edit: Value = serde_json::from_str(edit).map_err(|e| e.to_string())?;
    let form = edit.as_object_mut().ok_or("no field")?;
    let mut left = Vec::new();
    for order in orders {
        match order["field"].as_str().unwrap_or_default() {
            "busy" => {
                form.insert("busy".into(), order["value"].as_bool().map_or(Value::Null, Value::Bool));
            }
            "reminder" => {
                form.insert("remind".into(), json!(order["value"].as_str().unwrap_or_default()));
            }
            _ => left.push(order.clone()),
        }
    }
    let mut links: Vec<Value> = form.get("links").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut projects: Vec<Value> = form.get("projects").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut apart = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for tie in ties.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if !seen.insert(tie.to_string()) {
            continue;
        }
        let kind = sioul_core::links::kind_of(tie);
        if kind == sioul_core::links::Kind::Project {
            projects.push(json!(sioul_core::links::id_of(tie)));
        } else if kind == sioul_core::links::Kind::Client {
            apart.push(tie.to_string());
        } else {
            links.push(json!(tie));
        }
    }
    form.insert("links".into(), Value::Array(links));
    form.insert("projects".into(), Value::Array(projects));
    Ok((edit, left, apart))
}

/// `make`'s work: the event's file ("" when not made) and what went wrong.
fn made(qt: &QtThread, shared: &Arc<Shared>, edit: &str, calendar: &str, orders: &str, ties: &str) -> (String, String) {
    let orders = serde_json::from_str::<Vec<Value>>(orders).unwrap_or_default();
    let ties = serde_json::from_str::<Vec<String>>(ties).unwrap_or_default();
    let (edit, orders, apart) = match made_edit(edit, &orders, &ties) {
        Ok(made) => made,
        Err(problem) => return (String::new(), problem),
    };
    // Each write below offers its own Undo: folded into one at the end.
    let mark = crate::mail::pending_mark(shared);
    let mut key = match pim::make_event(qt, shared, &edit.to_string(), calendar) {
        Ok(path) => path.display().to_string(),
        Err(problem) => return (String::new(), problem),
    };
    let mut problems: Vec<String> = Vec::new();
    for order in orders {
        // A task made « à faire avant » it: its file, as made, offered back before its tie is (the
        // tie's Undo puts the file back as made, then this one takes it away), folded into the one
        // Undo (review 9 R9-1: offered after the tie, it was taken away first, and the tie's Undo
        // then refused, leaving the event).
        if order["field"].as_str() == Some("before-new") {
            let offer = |uid: &str| {
                if let Some(file) = task_file(uid) {
                    offer_made(qt, shared, vec![file]);
                }
            };
            if let Err(problem) = crate::work::make_before(qt, shared, order["title"].as_str().unwrap_or_default(), &key, order["rid"].as_str().unwrap_or_default(), offer) {
                problems.push(problem);
            }
            continue;
        }
        match written(qt, shared, &key, &order) {
            Ok(at) => key = at,
            Err(problem) => problems.push(problem),
        }
    }
    let uid = crate::files::read_to_string(&key).ok().and_then(|text| sioul_core::agenda::event_ref(&text, &key, &sioul_core::zone::current())).map(|r| r.uid).unwrap_or_default();
    for tie in apart {
        if uid.is_empty() {
            break;
        }
        if let Err(problem) = crate::work::link_checked(qt, shared, &sioul_core::links::event_uri(&uid), &tie) {
            problems.push(problem);
        }
    }
    crate::mail::fold_backs(qt, shared, &mark, tr().text("event-saved", None));
    (key, problems.join(" "))
}

/// The files a new event's make wrote, offered back as one change: Undo
/// takes them back while they are as made.
fn offer_made(qt: &QtThread, shared: &Arc<Shared>, files: Vec<sioul_core::agentwrites::FileChange>) {
    let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    crate::mail::offer_back(qt, shared, tr().text("event-saved", None), move |qt, shared| {
        if said.put_back() {
            crate::work::show_work(qt, shared);
            String::new()
        } else {
            tr().text("undo-too-late", None)
        }
    });
}

/// A task's file as it is now, by its UID: what one Undo takes away again.
fn task_file(uid: &str) -> Option<sioul_core::agentwrites::FileChange> {
    let task = sioul_core::tasks::all(&sioul_core::zone::current()).into_iter().find(|t| t.uid == uid)?;
    let path = std::path::PathBuf::from(&task.key);
    Some(sioul_core::agentwrites::FileChange::of(&path, None))
}

/// An order written, by its `field`: "status", "reminder", "busy" (with its
/// `rid`), "check" (`line`, `state`), "when" (`start`, `end`, `all_day`,
/// `at`, `only_this`), "notes" (`base`, `cleared`), "area", "meaning" (with
/// its `rid` for a repeating one), "categories",
/// "calendar", "before" (a task to do before it, `task`, tied or untied by
/// `tie`, at the time `rid` of a repeating one: « À faire avant »),
/// "before-new" (a task made from `title`, in the list for new tasks, then
/// tied so), or "edit", fields of the event's form (`value`, merged over the
/// file as it is). Where the event's file is now.
fn written(qt: &QtThread, shared: &Arc<Shared>, key: &str, order: &Value) -> Result<String, String> {
    let word = |name: &str| order[name].as_str().unwrap_or_default();
    let said = |problem: String| if problem.is_empty() { Ok(key.to_string()) } else { Err(problem) };
    match word("field") {
        "status" => said(pim::set_event_status(qt, shared, key, word("value"))),
        "reminder" => crate::remind::set_event(qt, shared, key, word("value")).map(|()| key.to_string()),
        "busy" => said(pim::set_event_busy(qt, shared, key, order["value"].as_bool().unwrap_or(false), word("rid"))),
        "check" => said(pim::check_event_item(qt, shared, key, usize::try_from(order["line"].as_u64().unwrap_or(u64::MAX)).unwrap_or(usize::MAX), word("state"))),
        "area" => pim::set_event_area(qt, shared, key, word("value")).map(|()| key.to_string()),
        // Self-care or chore (card-unity step 7): a repeating event's for its time `rid`.
        "meaning" => pim::set_event_meaning(qt, shared, key, word("value"), word("rid")).map(|()| key.to_string()),
        // What it needs (« Ce qu'il faut »): each as typed, where its categories are kept.
        "needs" => pim::set_event_needs(qt, shared, key, &serde_json::from_value::<Vec<String>>(order["value"].clone()).map_err(|e| e.to_string())?).map(|()| key.to_string()),
        // What there is to pay (« À payer »): each a `pay::Pay`, at the same place.
        "pay" => pim::set_event_pays(qt, shared, key, &serde_json::from_value::<Vec<sioul_core::pay::Pay>>(order["value"].clone()).map_err(|e| e.to_string())?).map(|()| key.to_string()),
        "categories" => pim::set_event_categories(qt, shared, key, &serde_json::from_value::<Vec<String>>(order["value"].clone()).map_err(|e| e.to_string())?).map(|()| key.to_string()),
        "calendar" => pim::patch_event(qt, shared, key, &serde_json::Map::new(), word("value")),
        "notes" => {
            let was = pim::event_notes(key)?;
            let (notes, refused) = crate::work::guarded_notes(&was, order["base"].as_str(), word("value"), order["cleared"].as_bool().unwrap_or(false));
            if let Some(why) = refused {
                return Err(tr().text(why, None));
            }
            pim::keep_event_version(key)?;
            pim::patch_event(qt, shared, key, &fields(json!({ "notes": notes })), "")
        }
        "when" => {
            let (from, to) = (word("start"), word("end"));
            let whole = order["all_day"].as_bool().unwrap_or(false);
            let (was_whole, recurring, first) = pim::event_shape(key)?;
            if whole == was_whole {
                let zone = sioul_core::zone::current();
                let (begin, end) = (instant(from, false, &zone)?, instant(to, whole, &zone)?);
                let at = order["at"].as_i64().unwrap_or(begin);
                return said(pim::move_event(qt, shared, key, at, begin, end, order["only_this"].as_bool().unwrap_or(false)));
            }
            let (from, to) = if recurring { from_first(&first, from, to)? } else { (from.to_string(), to.to_string()) };
            pim::patch_event(qt, shared, key, &fields(json!({ "start": from, "end": to, "all_day": whole })), "")
        }
        "before" if order["tie"].as_bool().unwrap_or(true) => said(crate::appointments::attach_to_event(qt, shared, word("task"), key, word("rid"))),
        "before" => said(crate::appointments::detach_from_event(qt, shared, word("task"))),
        "before-new" => crate::work::make_before(qt, shared, word("title"), key, word("rid"), |_| {}).map(|_| key.to_string()),
        "edit" => pim::patch_event(qt, shared, key, order["value"].as_object().ok_or("no field")?, ""),
        _ => Err(tr().text("agenda-gone", None)),
    }
}

fn fields(value: Value) -> serde_json::Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    }
}

/// "2026-10-05T09:00" or "2026-10-05" on `zone` as Unix seconds; a whole
/// day's `end` is the midnight after its last day.
fn instant(at: &str, end: bool, zone: &jiff::tz::TimeZone) -> Result<i64, String> {
    let at: DateTime = if at.len() > 10 { at.parse().map_err(|e: jiff::Error| e.to_string())? } else { at.parse::<Date>().map_err(|e| e.to_string())?.at(0, 0, 0, 0) };
    let at = if end { at.checked_add(jiff::Span::new().days(1)).map_err(|e| e.to_string())? } else { at };
    Ok(at.to_zoned(zone.clone()).map_err(|e| e.to_string())?.timestamp().as_second())
}

/// The times given for one time of a series, from its first day (`first`):
/// a series made whole days, or given hours, keeps the day it began.
fn from_first(first: &str, from: &str, to: &str) -> Result<(String, String), String> {
    let day = |at: &str| at.get(..10).unwrap_or_default().parse::<Date>().map_err(|e| e.to_string());
    let length = day(from)?.until(day(to)?).map_err(|e| e.to_string())?;
    let begin = day(first)?;
    let end = begin.checked_add(length).map_err(|e| e.to_string())?;
    Ok((format!("{begin}{}", from.get(10..).unwrap_or_default()), format!("{end}{}", to.get(10..).unwrap_or_default())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The make hands `make_before` an offer that offers the task's file back as made (review 10
    /// R10-11: an offer doing nothing passed every other test).
    #[test]
    fn the_make_offers_the_task_made_back() {
        let source = include_str!("eventwrites.rs");
        let made = source.split("\nfn made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let offer = made.split("let offer = ").nth(1).unwrap().split("};").next().unwrap();
        assert!(offer.contains("task_file(uid)") && offer.contains("offer_made("), "{offer}");
        assert!(made.find("let offer = ").unwrap() < made.find("make_before(").unwrap() && made.contains(", offer)"), "handed to make_before");
    }

    /// A task made « à faire avant » a new event (review 9 R9-1, R9-12): its file as made is
    /// offered back before its tie, so that the one Undo (backs run the last first) puts the tie
    /// back, the task's file then as made, then takes the task away: nothing left. Offered after
    /// the tie (the old order), the task went first and the tie's back refused: the event kept
    /// its line.
    #[test]
    fn a_task_made_before_a_new_event_goes_with_its_one_undo() {
        use sioul_core::agentwrites::{FileChange, Said};
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-r9-1-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (task, event) = (dir.join("task.txt"), dir.join("event.txt"));
        let undo = |task_first: bool| {
            std::fs::write(&event, "event").unwrap();
            std::fs::write(&task, "task").unwrap();
            let made_early = Said { at: 0, line: String::new(), files: vec![FileChange::of(&task, None)] };
            // The tie: the task's link line and the event's preparation line, each said with its Undo.
            let tie = Said {
                at: 0,
                line: String::new(),
                files: vec![
                    FileChange { path: task.clone(), before: Some("task".into()), after: Some("task tied".into()) },
                    FileChange { path: event.clone(), before: Some("event".into()), after: Some("event tied".into()) },
                ],
            };
            std::fs::write(&task, "task tied").unwrap();
            std::fs::write(&event, "event tied").unwrap();
            let made_late = Said { at: 0, line: String::new(), files: vec![FileChange::of(&task, None)] };
            let offered = if task_first { vec![made_early, tie] } else { vec![tie, made_late] };
            let all_back = offered.iter().rev().map(Said::put_back).collect::<Vec<_>>().into_iter().all(|ok| ok);
            (all_back, task.exists(), std::fs::read_to_string(&event).unwrap())
        };
        assert_eq!(undo(true), (true, false, "event".to_string()), "task offered first: everything back");
        assert_eq!(undo(false), (false, false, "event tied".to_string()), "the old order: the event kept its line");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Orders run in the order they were asked; one that breaks stops none after it.
    #[test]
    fn orders_keep_their_order_past_one_that_breaks() {
        let one = Queue::default();
        let done = Arc::new(Mutex::new(Vec::new()));
        for n in 0..20 {
            let done = Arc::clone(&done);
            one.put("test-writes", Box::new(move || {
                assert_ne!(n, 7, "this one breaks");
                done.lock().unwrap().push(n);
            }));
        }
        assert!(one.wait_idle(Duration::from_secs(60)));
        assert_eq!(*done.lock().unwrap(), (0..20).filter(|n| *n != 7).collect::<Vec<_>>());
    }

    /// Two queues are two: one's orders never wait for the other's (each `Shared` keeps its
    /// own, no static); a clone is the same queue.
    #[test]
    fn each_queue_is_its_own() {
        let (one, other) = (Queue::default(), Queue::default());
        let (gate, open) = std::sync::mpsc::channel::<()>();
        one.put("test-writes", Box::new(move || {
            let _ = open.recv_timeout(Duration::from_secs(60));
        }));
        let done = Arc::new(Mutex::new(false));
        let mark = Arc::clone(&done);
        other.put("test-writes", Box::new(move || *mark.lock().unwrap() = true));
        assert!(other.wait_idle(Duration::from_secs(60)), "the other queue ran while the first waited");
        assert!(*done.lock().unwrap());
        assert!(!one.clone().idle(), "a clone sees the same order still running");
        gate.send(()).unwrap();
        assert!(one.wait_idle(Duration::from_secs(60)));
    }

    /// No queue of writes kept in a static (the owner's rule of 6 December 2026).
    #[test]
    fn no_static_queue() {
        let source = include_str!("eventwrites.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("static QUEUE") && !code.contains("QUEUE."), "the queue lives in Shared");
        // Any static at all, whatever its name (review 17 R17-8).
        // `pub static`, `pub(crate) static` and `thread_local!` too (review 18 R18-9).
        let global = |l: &str| {
            let t = l.trim_start();
            !t.starts_with("//") && (t.starts_with("static ") || t.contains(" static ") || t.contains("thread_local!"))
        };
        assert!(!code.lines().any(global), "no static nor thread-local in the queue's code");
        assert!(global("pub(crate) static X: u8 = 0;") && global("pub static X: u8 = 0;") && global("thread_local! {") && !global("fn f(_: &'static str) {}"), "the guard sees every form");
    }

    /// A new event's held busy and reminder go into its one save; its held ties become the
    /// form's own links (a project's its projects, a client's apart, never in the event);
    /// every other order is left to write after it, in its order (review 8 R8-4, R8-5).
    #[test]
    fn a_new_event_s_held_fields_and_ties_go_into_its_one_save() {
        let orders = [json!({ "field": "categories", "value": ["Santé"] }), json!({ "field": "busy", "value": false, "rid": "" }), json!({ "field": "before", "task": "t1", "tie": true }), json!({ "field": "reminder", "value": "15" }), json!({ "field": "before-new", "title": "Pain" })];
        let ties = ["mid:a@example.org", "sioul:project/jardin%20partag%C3%A9", "sioul:client/c1", "mid:a@example.org", " ", "sioul:note/menu.md"].map(str::to_string);
        let (edit, left, apart) = made_edit(r#"{"title":"Repas","links":["sioul:task/from"]}"#, &orders, &ties).unwrap();
        assert_eq!(edit["busy"], json!(false));
        assert_eq!(edit["remind"], json!("15"));
        assert_eq!(edit["links"], json!(["sioul:task/from", "mid:a@example.org", "sioul:note/menu.md"]), "once each, after what the form had");
        assert_eq!(edit["projects"], json!(["jardin partagé"]));
        assert_eq!(apart, ["sioul:client/c1"]);
        assert_eq!(left.iter().map(|o| o["field"].as_str().unwrap()).collect::<Vec<_>>(), ["categories", "before", "before-new"]);
        assert!(made_edit("not a form", &[], &[]).is_err());
    }

    /// A whole day ends at the midnight after its last day; a series made
    /// whole days keeps its first day and its length.
    #[test]
    fn the_times_of_the_card_read_as_instants() {
        let zone = jiff::tz::TimeZone::UTC;
        assert_eq!(instant("2026-10-05T09:30", false, &zone).unwrap() - instant("2026-10-05", false, &zone).unwrap(), 34_200);
        assert_eq!(instant("2026-10-05", true, &zone).unwrap() - instant("2026-10-05", false, &zone).unwrap(), 86_400);
        assert!(instant("2026-1_-05", false, &zone).is_err(), "half typed: nothing written");
        assert_eq!(from_first("2026-01-05T09:00", "2026-03-09", "2026-03-10").unwrap(), ("2026-01-05".into(), "2026-01-06".into()));
        assert_eq!(from_first("2026-01-05", "2026-03-09T10:00", "2026-03-09T11:00").unwrap(), ("2026-01-05T10:00".into(), "2026-01-05T11:00".into()));
    }
}
