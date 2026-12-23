// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What did not reach its server, for the window (docs/client.md, "What did
//! not reach its server"; 10 December 2026): this device's one log, item by
//! item (`sioul_core::refused`), read as JSON for its list (RefusedLog.qml)
//! and each line's card (RefusedCard.qml): what happened, in plain words
//! with the status in small print; the likely cause; the ways out that
//! apply, each in one sentence. A way taken is said on the status line,
//! with Undo where one exists; none deletes anything on a server
//! (`sioul_sync::unsent`). The log is calm: no count in a menu, no badge;
//! a resolved line leaves by itself.

use crate::backend::{QtThread, Shared, json, load_config, say, tell, tr};
use sioul_core::agendamoves::{self, Held};
use sioul_core::config::Config;
use sioul_core::refused::{self, Cause, Entry, Place, Tried, Way};
use sioul_core::vdir::{self, Collection, Kind};
use sioul_sync::unsent::{self, Refused};
use std::path::PathBuf;
use std::sync::Arc;

fn now() -> i64 {
    sioul_core::zone::now().timestamp().as_second()
}

/// The lines of the log, the last tried first: all (`""`), an account's
/// (`"<account>"`), or one calendar's, list's or address book's (`"<account>/<id>"`).
pub(crate) fn log_json(filter: &str) -> String {
    let log = refused::Log::load(&unsent::log_path());
    let config = load_config();
    let now = now();
    let mut entries = log.of(filter);
    entries.sort_by_key(|e| std::cmp::Reverse(e.last));
    json(&entries.into_iter().map(|e| view(e, &config, now)).collect::<Vec<_>>())
}

/// How many lines each account holds, by its id (`{"<account>": n}`): what
/// Accounts asks to show its quiet line on a card, off the window's thread
/// (`ask`, "refused-counts"). Until 16 December 2026 each card asked the
/// whole log on the window's thread (`log_json`), each line made whole, its
/// targets read from every calendar: some 10 000 `stat`s as the page showed.
pub(crate) fn counts_json() -> String {
    let log = refused::Log::load(&unsent::log_path());
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for entry in &log.entries {
        *counts.entry(entry.account.as_str()).or_default() += 1;
    }
    json(&counts)
}

/// One line, by its key; "{}" once it left the log.
pub(crate) fn entry_json(key: &str) -> String {
    let log = refused::Log::load(&unsent::log_path());
    log.get(key).map_or_else(|| "{}".to_string(), |e| json(&view(e, &load_config(), now())))
}

/// The line of one item, for its card's "Not on its server yet · Why": by
/// its file here, or by its address (`"sioul:task/<UID>"`, `"sioul:event/<UID>"`,
/// `"sioul:contact/<UID>"`); `""` when it has none.
pub(crate) fn of_item(item: &str) -> String {
    let log = refused::Log::load(&unsent::log_path());
    let uid = ["sioul:task/", "sioul:event/", "sioul:contact/"].iter().find_map(|p| item.strip_prefix(p)).map(|u| percent_decoded(u));
    let found = log.entries.iter().find(|e| match &uid {
        Some(uid) => !uid.is_empty() && e.uid == *uid,
        None => !item.is_empty() && unsent::file_of(e).is_some_and(|f| f == PathBuf::from(item)),
    });
    found.map_or_else(String::new, |e| json(&view(e, &load_config(), now())))
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Its title as said; none, its type's words.
fn title_of(entry: &Entry) -> String {
    if !entry.title.is_empty() {
        return entry.title.clone();
    }
    let what = say(&format!("refused-what-{}", what_word(entry)), &[]);
    if entry.file.is_empty() { what } else { format!("{what} ({})", entry.file) }
}

/// Its type's word, one of the log's; an unknown one, "item".
fn what_word(entry: &Entry) -> &'static str {
    match entry.what.as_str() {
        "event" => "event",
        "task" => "task",
        "contact" => "contact",
        "note" => "note",
        "paper" => "paper",
        "letter" => "letter",
        _ => "item",
    }
}

/// Its calendar, list or address book here, when it is one.
fn collection_of(entry: &Entry) -> Option<Collection> {
    let kind = match entry.place {
        Place::Calendars => Kind::Calendars,
        Place::Contacts => Kind::Contacts,
        Place::Files => return None,
    };
    vdir::every_collection(kind).into_iter().find(|c| c.account == entry.account && c.id == entry.collection)
}

/// Where it lives, in words: its calendar's, list's or book's name and
/// account; for plain files, the folder kept on its server.
fn place_of(entry: &Entry, config: &Config) -> String {
    if entry.place == Place::Files {
        let folder = match entry.collection.as_str() {
            "papers" => "papers",
            "letters" => "letters",
            _ => "notes",
        };
        return say(&format!("refused-place-files-{folder}"), &[]);
    }
    collection_of(entry).map_or_else(|| format!("{} · {}", entry.collection, entry.account), |c| c.label(config, tr()))
}

/// The cause's word (for the card's tests) and its sentence.
fn cause_of(entry: &Entry) -> (&'static str, String) {
    let word = match refused::cause(entry) {
        Cause::ReadOnly => "read-only",
        Cause::OtherVersion => "other-version",
        Cause::UidHeld => "uid-held",
        Cause::TooLarge => "too-large",
        Cause::Full => "full",
        Cause::Gone => "gone",
        Cause::ServerErrorNew => "server-error-new",
        Cause::ServerError => "server-error",
        Cause::Busy => "busy",
        Cause::Network => "network",
        Cause::Refused => "refused",
    };
    (word, say(&format!("refused-cause-{word}"), &[]))
}

/// One line as the window shows it.
fn view(entry: &Entry, config: &Config, now: i64) -> serde_json::Value {
    let title = title_of(entry);
    let tried = match entry.tried {
        Tried::Send => "refused-tried-send",
        Tried::Change => "refused-tried-change",
        Tried::Remove => "refused-tried-remove",
    };
    let (cause, cause_line) = cause_of(entry);
    let small = if entry.status == 0 {
        entry.request.clone()
    } else if entry.words.is_empty() {
        format!("{}: {}", entry.request, entry.status)
    } else {
        format!("{}: {} · {}", entry.request, entry.status, entry.words)
    };
    let when = say("refused-when", &[("first", crate::mirrors::when(entry.first, now)), ("last", crate::mirrors::when(entry.last, now)), ("tries", entry.tries.to_string())]);
    let wait = if !entry.held && entry.next > now { say("refused-wait", &[("same", entry.same.to_string()), ("next", crate::mirrors::when(entry.next, now))]) } else { String::new() };
    let ways = refused::ways(entry);
    let into: Vec<serde_json::Value> = if ways.contains(&Way::Move) { targets(entry, config).iter().map(|c| serde_json::json!({ "id": sioul_core::agendas::place(c), "label": c.label(config, tr()) })).collect() } else { Vec::new() };
    let open = open_of(entry);
    let ways: Vec<serde_json::Value> = ways
        .into_iter()
        .filter(|w| match w {
            Way::Move => !into.is_empty(),
            Way::Open => !open.is_null(),
            _ => true,
        })
        .map(|w| {
            let about = if w == Way::AsNew && refused::renews_uid(entry) { "refused-way-as-new-uid-about".to_string() } else { format!("refused-way-{}-about", w.word()) };
            serde_json::json!({ "way": w.word(), "label": say(&format!("refused-way-{}", w.word()), &[]), "about": say(&about, &[]) })
        })
        .collect();
    serde_json::json!({
        "key": entry.key(),
        "title": title,
        "what": say(&format!("refused-what-{}", what_word(entry)), &[]),
        "place": place_of(entry, config),
        "account": entry.account,
        "collection": entry.collection,
        "tried": say(tried, &[]),
        "cause": cause,
        "cause_line": cause_line,
        "small": small,
        "when": when,
        "wait": wait,
        "held": entry.held,
        "held_line": if entry.held { say("refused-held", &[]) } else { String::new() },
        "ways": ways,
        "into": into,
        "open": open,
    })
}

/// Where it may move: the calendars and lists of yours that take it, the default first.
fn targets(entry: &Entry, config: &Config) -> Vec<Collection> {
    let Some(from) = collection_of(entry) else { return Vec::new() };
    let held = if entry.what == "task" { Held { tasks: 1, ..Held::default() } } else { Held { events: 1, ..Held::default() } };
    agendamoves::targets(&from, &held, config)
}

/// What "Open it" opens (the window's `openThing`): its card; null when it is not here.
fn open_of(entry: &Entry) -> serde_json::Value {
    if entry.tried == Tried::Remove {
        return serde_json::Value::Null;
    }
    let title = title_of(entry);
    if entry.place == Place::Files {
        let encoded = entry.file.replace('%', "%25").replace('#', "%23");
        return if what_word(entry) == "note" { serde_json::json!({ "kind": "note", "uri": format!("sioul:note/{encoded}"), "key": "", "title": title }) } else { serde_json::Value::Null };
    }
    let Some(path) = unsent::file_of(entry).filter(|p| crate::files::metadata(p).is_ok()) else { return serde_json::Value::Null };
    let key = path.display().to_string();
    match what_word(entry) {
        "task" if !entry.uid.is_empty() => serde_json::json!({ "kind": "task", "uri": format!("sioul:task/{}", entry.uid), "key": key, "title": title }),
        "event" => serde_json::json!({ "kind": "event", "uri": format!("sioul:event/{}", entry.uid), "key": key, "title": title }),
        "contact" => serde_json::json!({ "kind": "contact", "uri": "", "key": key, "title": title }),
        _ => serde_json::Value::Null,
    }
}

/// A way out refused, in words.
fn refused_line(refused: &Refused) -> String {
    match refused {
        Refused::Gone => say("refused-gone", &[]),
        Refused::Busy => say("refused-busy", &[]),
        Refused::NotHere => say("refused-not-here", &[]),
        Refused::Late => say("refused-late", &[]),
        Refused::Disk(e) => e.clone(),
        Refused::RenamedLeft(n) => say("refused-renamed-left", &[("n", n.to_string())]),
    }
}

/// Its account's sync asked now: a server's at once (`pim::nudge`), plain files at the sharing's next exchange.
fn sync_soon(qt: &QtThread, shared: &Arc<Shared>, entry: &Entry) {
    if entry.place == Place::Files {
        crate::share::asked_now();
        crate::share::exchange(qt, shared);
    } else {
        crate::pim::nudge(shared, &entry.account);
    }
}

/// A way out taken (`way`: `refused::Way::word`; `arg`: for Move, the place
/// chosen, `"<account>/<id>"`): `""` once done, said on the status line with
/// Undo where one exists; else what went wrong, said in the card.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, key: &str, way: &str, arg: &str) -> String {
    let Some(entry) = refused::Log::load(&unsent::log_path()).get(key).cloned() else { return say("refused-gone", &[]) };
    let Some(way) = Way::of(way) else { return say("refused-not-here", &[]) };
    if !refused::ways(&entry).contains(&way) {
        return say("refused-not-here", &[]);
    }
    let title = title_of(&entry);
    let said = |id: &str| say(id, &[("title", title.clone())]);
    match way {
        Way::Retry => match unsent::retry(key) {
            Ok(_) => {
                sync_soon(qt, shared, &entry);
                tell(qt, shared, said("refused-done-retry"));
                String::new()
            }
            Err(e) => refused_line(&e),
        },
        Way::KeepMine => match unsent::keep_mine(key) {
            Ok(_) => {
                sync_soon(qt, shared, &entry);
                tell(qt, shared, said("refused-done-keep-mine"));
                String::new()
            }
            Err(e) => refused_line(&e),
        },
        Way::TakeTheirs => match unsent::take_theirs(key) {
            Ok(_) => {
                sync_soon(qt, shared, &entry);
                tell(qt, shared, said("refused-done-take-theirs"));
                String::new()
            }
            Err(e) => refused_line(&e),
        },
        Way::KeepHere => match unsent::keep_here(key, true) {
            Ok(_) => {
                let key = key.to_string();
                crate::mail::offer_back(qt, shared, said("refused-done-keep-here"), move |_, _| unsent::keep_here(&key, false).err().map(|e| refused_line(&e)).unwrap_or_default());
                String::new()
            }
            Err(e) => refused_line(&e),
        },
        // On a thread of its own (review 25 R25-10): a fresh UID reads every task and event file
        // to rename what named the old one, and its Undo writes them back.
        Way::AsNew => {
            let (qt, shared, key, line) = (qt.clone(), Arc::clone(shared), key.to_string(), said("refused-done-as-new"));
            crate::spawn_named("refused-as-new", move || match unsent::renew(&key) {
                Ok(renewed) => {
                    sync_soon(&qt, &shared, &entry);
                    crate::mail::offer_back(&qt, &shared, line, move |qt, shared| {
                        let (qt, shared, renewed) = (qt.clone(), Arc::clone(shared), renewed.clone());
                        crate::spawn_named("refused-as-new-undo", move || {
                            if let Err(e) = unsent::unrenew(&renewed) {
                                tell(&qt, &shared, refused_line(&e));
                            }
                            crate::pim::show_pim(&qt, &shared);
                        });
                        String::new()
                    });
                    crate::pim::show_pim(&qt, &shared);
                }
                Err(e) => tell(&qt, &shared, refused_line(&e)),
            });
            String::new()
        }
        Way::RemoveHere => match unsent::remove_here(key) {
            Ok((path, text)) => {
                crate::mail::offer_back(qt, shared, said("refused-done-remove-here"), move |qt, shared| {
                    let problem = unsent::put_back(&path, &text).err().map(|e| refused_line(&e)).unwrap_or_default();
                    crate::pim::show_pim(qt, shared);
                    crate::work::show_work(qt, shared);
                    problem
                });
                crate::pim::show_pim(qt, shared);
                crate::work::show_work(qt, shared);
                String::new()
            }
            Err(e) => refused_line(&e),
        },
        Way::Move => {
            let Some(to) = targets(&entry, &load_config()).into_iter().find(|c| sioul_core::agendas::place(c) == arg) else { return say("refused-not-here", &[]) };
            let Some(from) = unsent::file_of(&entry) else { return say("refused-not-here", &[]) };
            // A task into a list others see: its mail and card ties stay on this device (review 27 R27-4).
            let moved = if entry.what == "task" { moved_task(&from, &to) } else { crate::pim::move_event_file(&from, &to).map(|_| ()) };
            match moved {
                Ok(()) => {
                    sync_soon(qt, shared, &entry);
                    crate::pim::nudge(shared, &to.account);
                    crate::pim::show_pim(qt, shared);
                    crate::work::show_work(qt, shared);
                    tell(qt, shared, say("refused-done-move", &[("title", title.clone()), ("place", to.label(&load_config(), tr()))]));
                    String::new()
                }
                Err(e) => e,
            }
        }
        // Opened by the window itself (`openThing`).
        Way::Open => String::new(),
    }
}

/// A refused task moved into `to` as a change (`composed::Change`): into a
/// list others see, rewritten without its private ties, those kept in this
/// device's own `links.toml` (`pairs::kept_off_text`).
fn moved_task(from: &std::path::Path, to: &vdir::Collection) -> Result<(), String> {
    let text = crate::files::read_to_string(from).map_err(|e| e.to_string())?;
    let (text, ties) = sioul_core::pairs::kept_off_text(&text, to.audience(), &sioul_core::zone::now())?;
    let change = sioul_core::composed::Change { moved: vec![(from.to_path_buf(), sioul_core::tasks::new_path(to), text)], ties, ..sioul_core::composed::Change::default() };
    change.write().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line's view: its title, type, what was tried, the cause and the
    /// ways out that apply, each with its words; Move only where there is a
    /// place to move it to; Open only where the item is here.
    #[test]
    fn a_line_says_what_happened_its_cause_and_its_ways_out() {
        let entry = Entry { account: "nowhere-account".into(), place: Place::Calendars, collection: "plan".into(), file: "a.ics".into(), uid: "u-1".into(), what: "task".into(), title: "Laundry".into(), tried: Tried::Send, status: 500, request: "PUT https://cloud.example.org/cal/plan/a.ics".into(), first: 100, last: 200, tries: 2, same: 2, ..Entry::default() };
        let view = view(&entry, &Config::default(), 300);
        assert_eq!(view["title"], "Laundry");
        assert_eq!(view["cause"], "server-error-new");
        assert_eq!(view["small"], "PUT https://cloud.example.org/cal/plan/a.ics: 500");
        let ways: Vec<&str> = view["ways"].as_array().unwrap().iter().map(|w| w["way"].as_str().unwrap()).collect();
        // No calendar to move it to, the item not on this device: neither Move nor Open.
        assert_eq!(ways, ["retry", "as-new", "keep-here", "remove-here"]);
        for way in view["ways"].as_array().unwrap() {
            assert!(!way["label"].as_str().unwrap().starts_with("refused-") && !way["about"].as_str().unwrap().starts_with("refused-"), "{way}");
        }
        assert_eq!(view["wait"], "");
        let waiting = super::view(&Entry { same: 3, next: 4000, ..entry.clone() }, &Config::default(), 300);
        assert_ne!(waiting["wait"], "");
        let held = super::view(&Entry { held: true, ..entry }, &Config::default(), 300);
        assert_ne!(held["held_line"], "");
        assert!(!held["ways"].as_array().unwrap().iter().any(|w| w["way"] == "keep-here"));
    }
}
