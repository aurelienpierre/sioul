// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A calendar or a task list emptied before it goes (Agenda ⚙ and Tasks ⚙,
//! Remove…, 9 December 2026; docs/client.md, "Agendas on their servers"):
//! what it holds, counted by kind; where its items may go (`targets`); every
//! item moved there, its UID and its text kept (`move_all`); and the copy a
//! removal sets aside first (`vdir::removed_copy`), listed, put back into a
//! calendar or a list (`put_back`), or taken away.
//!
//! A meeting with others (it names a guest who is not you, or someone else
//! organizes it) never moves nor goes with a removal: its server would tell
//! every guest (RFC 6638 §3.2.3.2 and §3.2.3.4; docs/research.md, "Removing
//! a calendar that holds meetings"). Every item moves through the moves'
//! journal (`vdir::move_item`): never in both places, never in none, and its
//! old copy on its server is deleted only once the new one is there.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::Config;
use crate::vdir::{self, Collection, Kind};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What a calendar or a list holds, by kind: one file one item (a series
/// and its changed times are one event).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Held {
    pub events: usize,
    pub tasks: usize,
    /// Events or tasks that name someone else as guest or organizer
    /// (`agenda::meeting_with_others`): they stay where they are.
    pub meetings: usize,
}

impl Held {
    /// Whether it holds anything at all.
    pub fn any(&self) -> bool {
        self.events + self.tasks > 0
    }
}

/// What `collection` holds, `own` being your addresses (`agenda::own_addresses`).
pub fn held(collection: &Collection, own: &[String]) -> Held {
    let mut held = Held::default();
    for path in collection.items() {
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        let (event, task) = kinds_of(&text);
        if event {
            held.events += 1;
        } else if task {
            held.tasks += 1;
        }
        if (event || task) && crate::agenda::meeting_with_others(&text, own) {
            held.meetings += 1;
        }
    }
    held
}

/// Whether a calendar's text holds an event, a task.
fn kinds_of(text: &str) -> (bool, bool) {
    let has = |what: &str| text.lines().any(|line| line.trim().eq_ignore_ascii_case(what));
    (has("BEGIN:VEVENT"), has("BEGIN:VTODO"))
}

/// The calendars and lists the items of `from` may move into: written by
/// you (never one you only read, a calendar read by its address, a
/// calendar of busy blocks Sioul keeps, nor one of an account no longer
/// set up), taking every kind it holds, and never a Google Tasks list,
/// which keeps no step, tie nor Sioul's own lines. The default calendar
/// and the default list come first, then the others as listed.
pub fn targets(from: &Collection, held: &Held, config: &Config) -> Vec<Collection> {
    let known = |account: &str| account == vdir::LOCAL || config.every_account().any(|a| a.id == account);
    let mut out: Vec<Collection> = vdir::collections(Kind::Calendars)
        .into_iter()
        .filter(|c| c.dir != from.dir && c.account != vdir::SUBSCRIBED && known(&c.account))
        .filter(|c| !c.read_only && !vdir::server_read_only(&c.account, &c.id) && !crate::agendas::is_mirror(config, &c.account, &c.id))
        .filter(|c| (held.events == 0 || c.takes("VEVENT")) && (held.tasks == 0 || c.takes("VTODO")))
        .filter(|c| crate::capabilities::provider_of_collection(config.account(&c.account), c) != crate::capabilities::Provider::GoogleTasks)
        .collect();
    let first: Vec<String> = [config.agenda.calendar.as_deref(), config.tasks.list.as_deref()].into_iter().flatten().map(str::to_string).collect();
    out.sort_by_key(|c| first.iter().position(|f| *f == crate::agendas::place(c)).unwrap_or(first.len()));
    out
}

/// Why an item stayed where it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// A meeting with others: its server would tell every guest.
    WithOthers,
    /// The other place holds an item of the same UID already: never twice.
    AlreadyThere,
    /// Its writer refused it, in words (a calendar you only read, a kind it does not take).
    Refused(String),
}

/// One item that stayed, by its file's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stayed {
    pub file: String,
    pub why: Why,
}

/// What a move or a putting back did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub moved: usize,
    pub stayed: Vec<Stayed>,
}

/// The UID of a calendar's text, its first.
fn uid_of(text: &str) -> Option<String> {
    crate::lines::unfold(text).iter().find(|l| crate::lines::name(l) == "UID").map(|l| crate::lines::value(l).trim().to_string()).filter(|u| !u.is_empty())
}

/// The UIDs a calendar or a list holds.
fn uids_in(collection: &Collection) -> BTreeSet<String> {
    collection.items().iter().filter_map(|p| crate::files::read_to_string(p).ok()).filter_map(|t| uid_of(&t)).collect()
}

/// Where an item goes in `to`: under its own name, else a new one.
fn place_in(to: &Collection, name: &str) -> PathBuf {
    let same = to.dir.join(name);
    if same.present() { to.dir.join(format!("{}.{}", vdir::new_name(), Kind::Calendars.extension())) } else { same }
}

/// Every item of `from` moved into `to`, one after the other through the
/// moves' journal (`vdir::move_item`): its text and UID as they are, so that
/// every link, tie, time block and address still names it. A meeting with
/// others stays (`own`: your addresses); an item whose UID `to` holds
/// already stays, never twice; one its writer refuses stays, said.
pub fn move_all(from: &Collection, to: &Collection, own: &[String]) -> Moved {
    let mut done = Moved::default();
    let mut there = uids_in(to);
    for path in from.items() {
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let text = match crate::files::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                done.stayed.push(Stayed { file, why: Why::Refused(e.to_string()) });
                continue;
            }
        };
        if crate::agenda::meeting_with_others(&text, own) {
            done.stayed.push(Stayed { file, why: Why::WithOthers });
            continue;
        }
        let uid = uid_of(&text);
        if uid.as_ref().is_some_and(|u| there.contains(u)) {
            done.stayed.push(Stayed { file, why: Why::AlreadyThere });
            continue;
        }
        match vdir::move_item(&path, &place_in(to, &file)) {
            Ok(()) => {
                done.moved += 1;
                there.extend(uid);
            }
            Err(e) => done.stayed.push(Stayed { file, why: Why::Refused(e) }),
        }
    }
    done
}

// ---------------------------------------------------------------- the copies set aside

/// One copy a removal set aside (`vdir::removed_copy`): its file, the name
/// the calendar or list had, when it was written (Unix seconds), what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetAside {
    pub file: String,
    pub name: String,
    pub written: i64,
    pub events: usize,
    pub tasks: usize,
}

/// Every copy set aside by a removal that holds anything, the newest first.
pub fn copies() -> Vec<SetAside> {
    let folder = vdir::removed_copies();
    let Ok(entries) = crate::files::read_dir(&folder) else { return Vec::new() };
    let mut out: Vec<SetAside> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ics"))
        .filter_map(|path| {
            let text = crate::files::read_to_string(&path).ok()?;
            let file = path.file_name()?.to_string_lossy().to_string();
            let name = crate::lines::unfold(&text).iter().find(|l| crate::lines::name(l) == "X-WR-CALNAME").map(|l| crate::lines::unescape(crate::lines::value(l).trim())).unwrap_or_else(|| file.trim_end_matches(".ics").to_string());
            let written = crate::files::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
            let parts = items_of(&text);
            let events = parts.iter().filter(|p| kinds_of(p).0).count();
            // A journal entry is neither (review M2): never counted as a task.
            let tasks = parts.iter().filter(|p| matches!(kinds_of(p), (false, true))).count();
            Some(SetAside { file, name, written, events, tasks })
        })
        // An empty list's copy holds nothing to put back.
        .filter(|c| c.events + c.tasks > 0)
        .collect();
    out.sort_by(|a, b| b.written.cmp(&a.written).then_with(|| a.file.cmp(&b.file)));
    out
}

/// A copy's path by its file's name: one of the copies' folder alone, never a path.
pub fn copy_path(file: &str) -> Option<PathBuf> {
    let ok = !file.is_empty() && file.ends_with(".ics") && !file.starts_with('.') && !file.contains(['/', '\\', '\0', ':']);
    let path = vdir::removed_copies().join(file);
    (ok && path.present()).then_some(path)
}

/// A copy taken away for good (one generation, removed once it is not needed).
pub fn forget_copy(file: &str) -> Result<(), String> {
    let path = copy_path(file).ok_or_else(|| format!("{file}: no such copy"))?;
    crate::files::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Each item of a calendar file, as a calendar file of its own: the parts
/// of one UID together (a series and its changed times), with the zones
/// they name; a part without a UID alone.
pub fn items_of(text: &str) -> Vec<String> {
    let mut zones: Vec<(String, Vec<String>)> = Vec::new();
    let mut parts: Vec<(Option<String>, Vec<String>)> = Vec::new();
    let mut block: Vec<String> = Vec::new();
    let mut depth = 0usize;
    for line in crate::lines::unfold(text) {
        let name = crate::lines::name(&line);
        let value = crate::lines::value(&line).trim().to_ascii_uppercase();
        if name == "BEGIN" && value == "VCALENDAR" {
            continue;
        }
        if name == "END" && value == "VCALENDAR" {
            continue;
        }
        if name == "BEGIN" {
            if depth == 0 {
                block.clear();
            }
            depth += 1;
        }
        if depth > 0 {
            block.push(line.clone());
        }
        if name == "END" && depth > 0 {
            depth -= 1;
            if depth == 0 {
                let first = block.first().map(|l| crate::lines::value(l).trim().to_ascii_uppercase()).unwrap_or_default();
                let top = |key: &str| top_value(&block, key);
                match first.as_str() {
                    "VTIMEZONE" => zones.push((top("TZID").unwrap_or_default(), block.clone())),
                    "VEVENT" | "VTODO" | "VJOURNAL" => {
                        let uid = top("UID");
                        match parts.iter_mut().find(|(u, _)| uid.is_some() && *u == uid) {
                            Some((_, lines)) => lines.extend(block.iter().cloned()),
                            None => parts.push((uid, block.clone())),
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    parts
        .into_iter()
        .map(|(_, lines)| {
            let body = crate::lines::fold(&lines);
            let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\n");
            for (tzid, zone) in &zones {
                if !tzid.is_empty() && body.contains(&format!("TZID={tzid}")) {
                    out.push_str(&crate::lines::fold(zone));
                }
            }
            out.push_str(&body);
            out.push_str("END:VCALENDAR\r\n");
            out
        })
        .collect()
}

/// A property's value at the top of a component's lines (never one of a nested alarm).
fn top_value(block: &[String], key: &str) -> Option<String> {
    let mut depth = 0usize;
    for line in block {
        let name = crate::lines::name(line);
        match name.as_str() {
            "BEGIN" => depth += 1,
            "END" => depth = depth.saturating_sub(1),
            _ if depth == 1 && name == key => return Some(crate::lines::value(line).trim().to_string()),
            _ => {}
        }
    }
    None
}

/// A copy's items put back into `into`, each as a file of its own through
/// the one rule of every writer (`vdir::write_item`): its UID and text as
/// the copy holds them. A meeting with others stays out (its server would
/// invite or tell its guests again); a UID `into` holds already stays out,
/// never twice; a kind `into` does not take is refused by its writer, said.
pub fn put_back(copy: &Path, into: &Collection, own: &[String]) -> Result<Moved, String> {
    let text = crate::files::read_to_string(copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    let mut done = Moved::default();
    let mut there = uids_in(into);
    for (n, item) in items_of(&text).into_iter().enumerate() {
        let uid = uid_of(&item);
        let file = uid.clone().unwrap_or_else(|| format!("item {}", n + 1));
        if crate::agenda::meeting_with_others(&item, own) {
            done.stayed.push(Stayed { file, why: Why::WithOthers });
            continue;
        }
        if uid.as_ref().is_some_and(|u| there.contains(u)) {
            done.stayed.push(Stayed { file, why: Why::AlreadyThere });
            continue;
        }
        let path = into.dir.join(format!("{}.{}", vdir::new_name(), Kind::Calendars.extension()));
        match vdir::write_item(&path, &item) {
            Ok(()) => {
                done.moved += 1;
                there.extend(uid);
            }
            Err(e) => done.stayed.push(Stayed { file, why: Why::Refused(e) }),
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(account: &str, name: &str, components: &[&str]) -> Collection {
        vdir::create_fresh(Kind::Calendars, account, name, None, components).unwrap()
    }

    fn event(uid: &str, extra: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20991101T090000Z\r\nDTSTART:20991110T090000Z\r\nSUMMARY:Lesson {uid}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    fn task(uid: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20991101T090000Z\r\nSUMMARY:Chore {uid}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")
    }

    const OWN: &str = "jane@example.org";

    fn own() -> Vec<String> {
        vec![OWN.to_string()]
    }

    fn uids(c: &Collection) -> BTreeSet<String> {
        uids_in(c)
    }

    /// Counted by kind; a meeting with others counted apart; the targets take
    /// every kind it holds, written by you, never itself nor one you only read.
    #[test]
    fn what_a_list_holds_and_where_it_may_go() {
        crate::agenda::own_addresses_here(Some(&[OWN]));
        let mixed = fresh(vdir::LOCAL, "Moves mixed", &["VEVENT", "VTODO"]);
        let tasks = fresh(vdir::LOCAL, "Moves tasks only", &["VTODO"]);
        let events = fresh(vdir::LOCAL, "Moves events only", &["VEVENT"]);
        vdir::write_item(&mixed.dir.join("a.ics"), &event("mv-a", "")).unwrap();
        vdir::write_item(&mixed.dir.join("t.ics"), &task("mv-t")).unwrap();
        // Someone else's meeting naming you a guest (an invitation's copy), written as a sync does.
        vdir::store_item(&mixed.dir.join("m.ics"), &event("mv-m", "ORGANIZER:mailto:sam@example.org\r\nATTENDEE:mailto:jane@example.org\r\n")).unwrap();
        let held = held(&mixed, &own());
        assert_eq!(held, Held { events: 2, tasks: 1, meetings: 1 });
        let config = Config::default();
        let places: Vec<String> = targets(&mixed, &held, &config).iter().map(crate::agendas::place).collect();
        assert!(!places.contains(&crate::agendas::place(&mixed)), "never itself");
        assert!(!places.contains(&crate::agendas::place(&tasks)) && !places.contains(&crate::agendas::place(&events)), "never one that takes one kind of the two: {places:?}");
        let only_tasks = Held { events: 0, tasks: 3, meetings: 0 };
        let places: Vec<String> = targets(&events, &only_tasks, &config).iter().map(crate::agendas::place).collect();
        assert!(places.contains(&crate::agendas::place(&tasks)) && places.contains(&crate::agendas::place(&mixed)), "{places:?}");
        // An account no longer set up: never a place to go.
        let orphan = fresh("moves-gone-account", "Moves orphan", &["VTODO"]);
        let places: Vec<String> = targets(&events, &only_tasks, &config).iter().map(crate::agendas::place).collect();
        assert!(!places.contains(&crate::agendas::place(&orphan)), "{places:?}");
        crate::agenda::own_addresses_here(None);
    }

    /// Every item moved with its UID and text; a meeting with others stays; a
    /// UID already there stays, never twice; moved again, nothing doubles.
    #[test]
    fn items_move_with_their_uid_and_never_twice() {
        crate::agenda::own_addresses_here(Some(&[OWN]));
        let from = fresh(vdir::LOCAL, "Moves from", &["VEVENT", "VTODO"]);
        let to = fresh(vdir::LOCAL, "Moves to", &["VEVENT", "VTODO"]);
        vdir::write_item(&from.dir.join("one.ics"), &event("mv-one", "")).unwrap();
        vdir::write_item(&from.dir.join("two.ics"), &task("mv-two")).unwrap();
        vdir::store_item(&from.dir.join("meet.ics"), &event("mv-meet", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:sam@example.org\r\n")).unwrap();
        vdir::write_item(&from.dir.join("dup.ics"), &task("mv-dup")).unwrap();
        vdir::write_item(&to.dir.join("dup.ics"), &task("mv-dup")).unwrap();
        // A name the target holds already, another UID: a new name, the UID kept.
        vdir::write_item(&to.dir.join("one.ics"), &task("mv-other")).unwrap();
        let moved = move_all(&from, &to, &own());
        assert_eq!(moved.moved, 2, "{moved:?}");
        assert!(moved.stayed.contains(&Stayed { file: "meet.ics".into(), why: Why::WithOthers }), "{moved:?}");
        assert!(moved.stayed.contains(&Stayed { file: "dup.ics".into(), why: Why::AlreadyThere }), "{moved:?}");
        assert_eq!(uids(&to), ["mv-dup", "mv-one", "mv-other", "mv-two"].into_iter().map(String::from).collect());
        assert_eq!(uids(&from), ["mv-dup", "mv-meet"].into_iter().map(String::from).collect());
        let again = move_all(&from, &to, &own());
        assert_eq!(again.moved, 0, "nothing twice");
        assert_eq!(to.items().len(), 4);
        crate::agenda::own_addresses_here(None);
    }

    /// A journal entry in a copy counts as neither an event nor a task
    /// (the review of agenda-crud, M2).
    #[test]
    fn a_journal_entry_is_no_task() {
        crate::config::stand_ins_only();
        let copy = vdir::removed_copies().join("journal@test.ics");
        std::fs::create_dir_all(vdir::removed_copies()).unwrap();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Journal\r\nBEGIN:VJOURNAL\r\nUID:j-1\r\nSUMMARY:Note\r\nEND:VJOURNAL\r\nBEGIN:VTODO\r\nUID:j-2\r\nSUMMARY:Chore\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(&copy, text).unwrap();
        let listed = copies().into_iter().find(|c| c.file == "journal@test.ics").expect("listed");
        let _ = std::fs::remove_file(&copy);
        assert_eq!((listed.events, listed.tasks), (0, 1));
    }

    /// A copy set aside by a removal: listed with its name and counts, each
    /// item put back with its UID, a meeting with others left out, a UID
    /// already there never twice; taken away by its name alone.
    #[test]
    fn a_copy_is_listed_put_back_and_taken_away() {
        crate::agenda::own_addresses_here(Some(&[OWN]));
        let gone = fresh(vdir::LOCAL, "Copies gone", &["VEVENT", "VTODO"]);
        let zone = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:cp-zoned\r\nDTSTAMP:20991101T090000Z\r\nDTSTART;TZID=Europe/Paris:20991110T090000\r\nSUMMARY:Zoned\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        vdir::write_item(&gone.dir.join("z.ics"), zone).unwrap();
        vdir::write_item(&gone.dir.join("t.ics"), &task("cp-task")).unwrap();
        vdir::store_item(&gone.dir.join("m.ics"), &event("cp-meet", "ORGANIZER:mailto:sam@example.org\r\nATTENDEE:mailto:jane@example.org\r\n")).unwrap();
        let copy = vdir::remove_collection(&gone).unwrap();
        let file = copy.file_name().unwrap().to_string_lossy().to_string();
        let listed = copies().into_iter().find(|c| c.file == file).expect("listed");
        assert_eq!((listed.name.as_str(), listed.events, listed.tasks), ("Copies gone", 2, 1));
        let into = fresh(vdir::LOCAL, "Copies back", &["VEVENT", "VTODO"]);
        vdir::write_item(&into.dir.join("t.ics"), &task("cp-task")).unwrap();
        let back = put_back(&copy, &into, &own()).unwrap();
        assert_eq!(back.moved, 1, "{back:?}");
        assert!(back.stayed.iter().any(|s| s.why == Why::WithOthers) && back.stayed.iter().any(|s| s.why == Why::AlreadyThere), "{back:?}");
        let zoned = into.items().into_iter().map(|p| std::fs::read_to_string(p).unwrap()).find(|t| t.contains("cp-zoned")).unwrap();
        assert!(zoned.contains("TZID:Europe/Paris") && zoned.contains("BEGIN:VTIMEZONE"), "its zone goes with it: {zoned}");
        assert!(copy_path("../x.ics").is_none() && copy_path("a/b.ics").is_none(), "a copy's name, never a path");
        forget_copy(&file).unwrap();
        assert!(!copy.exists());
        crate::agenda::own_addresses_here(None);
    }
}
