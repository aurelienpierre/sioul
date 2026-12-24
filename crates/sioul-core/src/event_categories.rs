// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One door for an event's categories (the event card's design, part 8, step
//! 2): written into the event (`CATEGORIES`, one line in its main `VEVENT`,
//! read by other programs) where it may be, else into your own file
//! (`own_time`, by the event's UID): a meeting with others, whoever organizes
//! it (its server would tell every guest, and a category of yours is not
//! theirs), an event of a calendar you only read, and an event of a Google
//! calendar, whose server is not known to keep the line. Read by one rule:
//! your own file's categories when it has some, else the event's own. A
//! series has one category, in its main event.

use crate::own_time::{Own, OwnTime};
use std::path::Path;

/// Where an event's categories are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// The event's own `CATEGORIES` line.
    Event,
    /// Your own file (`own_time`), by the event's UID.
    OwnFile,
}

impl Home {
    /// How MCP's `categories_from` says it: "set" for the event's line, "set:own-file" for yours.
    pub fn word(self) -> &'static str {
        match self {
            Home::Event => "set",
            Home::OwnFile => "set:own-file",
        }
    }
}

/// Where `text`'s categories go: in the event when its calendar is written
/// (`read_only` false), its server keeps the line (`keeps`), and it is no
/// meeting with others (`with_others`, as `agenda::with_others` reads it);
/// else in your own file.
pub fn home(with_others: bool, read_only: bool, keeps: bool) -> Home {
    if with_others || read_only || !keeps { Home::OwnFile } else { Home::Event }
}

/// Whether a calendar kept by `provider` keeps an event's `CATEGORIES`: every
/// CalDAV server and this device; not Google, which is not verified (part 8,
/// "Servers that keep the line").
pub fn keeps(provider: crate::capabilities::Provider) -> bool {
    !matches!(provider, crate::capabilities::Provider::Google | crate::capabilities::Provider::GoogleTasks)
}

/// Each category once, without case, trimmed, in its order.
pub fn once(categories: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in categories.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        if !out.iter().any(|o| o.to_lowercase() == c.to_lowercase()) {
            out.push(c.to_string());
        }
    }
    out
}

/// The categories shown for the event `uid` whose own are `in_event`: yours
/// when your file has some, else its own; and where they come from (None:
/// none at all).
pub fn shown(uid: &str, in_event: &[String], own: &OwnTime) -> (Vec<String>, Option<Home>) {
    match own.events.get(uid).filter(|o| !o.categories.is_empty()) {
        Some(mine) => (mine.categories.clone(), Some(Home::OwnFile)),
        None if !in_event.is_empty() => (in_event.to_vec(), Some(Home::Event)),
        None => (Vec::new(), None),
    }
}

/// The event's file at `path` given `categories` (none: taken away) at its
/// `home`, your own file at `own_path`: the event written through its one
/// door (`vdir::write_item`, the rule of every event's writer), and yours
/// cleared of them; or your file written, and the event's file never
/// touched. Whether anything changed.
pub fn set(path: &Path, home: Home, own_path: &Path, categories: &[String]) -> Result<bool, String> {
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    let uid = crate::meeting_lines::uid_of(&text);
    if uid.is_empty() {
        return Err("This event's file does not read.".into());
    }
    let wanted = once(categories);
    // Each change of your own file is made on its entry as the file holds it under its lock
    // (`own_time::update`), never a whole entry read before: a word an agent said meanwhile
    // stays (review 39 R39-2).
    match home {
        Home::Event => {
            // Yours would hide the event's: taken out. Your file checked first, so that the
            // event is never written when yours would then refuse (review 39 R39-3).
            let clears = crate::own_time::load(own_path).events.get(&uid).is_some_and(|m| !m.categories.is_empty());
            if clears {
                crate::own_time::writable(own_path)?;
            }
            let new = crate::agenda::with_lists(&text, Some(wanted.as_slice()), None).ok_or("This event's file does not read.")?;
            let written = new != text;
            if written {
                crate::vdir::write_item(path, &new)?;
            }
            let cleared = clears && crate::own_time::update(own_path, &uid, |m| m.and_then(|m| kept(Own { categories: Vec::new(), ..m.clone() })))?.1;
            Ok(written || cleared)
        }
        Home::OwnFile => crate::own_time::update(own_path, &uid, |mine| kept(Own { categories: wanted.clone(), ..mine.cloned().unwrap_or_default() })).map(|(_, written)| written),
    }
}

/// An entry kept only while it says something.
fn kept(own: Own) -> Option<Own> {
    if own == Own::default() { None } else { Some(own) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(uid: &str, extra: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T130000Z\r\nDTEND:20991029T133000Z\r\nSUMMARY:Dentist\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    /// Where it goes: the event when it may; else your own file.
    #[test]
    fn the_home_of_an_events_categories() {
        assert_eq!(home(false, false, true), Home::Event);
        assert_eq!(home(true, false, true), Home::OwnFile, "a meeting with others");
        assert_eq!(home(false, true, true), Home::OwnFile, "a calendar you only read");
        assert_eq!(home(false, false, false), Home::OwnFile, "a server not known to keep the line");
        assert!(keeps(crate::capabilities::Provider::Dav) && keeps(crate::capabilities::Provider::Local));
        assert!(!keeps(crate::capabilities::Provider::Google));
        assert_eq!((Home::Event.word(), Home::OwnFile.word()), ("set", "set:own-file"));
    }

    /// Written in the event, one line in its main VEVENT; in your own file for
    /// a meeting, its bytes unchanged; yours wins when read; taken away; an
    /// entry of an older shape still reads.
    #[test]
    fn one_door_writes_the_event_or_your_own_file() {
        crate::config::stand_ins_only();
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "categories-door", None, &["VEVENT"]).unwrap();
        let own_path = calendar.dir.join("own-time-test.toml");
        // An event of yours: its line.
        let dentist = calendar.dir.join("door-dentist.ics");
        crate::vdir::write_item(&dentist, &event("door-dentist", "")).unwrap();
        assert!(set(&dentist, Home::Event, &own_path, &["Santé".into(), "santé".into(), " ".into()]).unwrap());
        let text = std::fs::read_to_string(&dentist).unwrap();
        assert_eq!(crate::agenda::categories_in(&text), ["Santé"], "once, without case");
        assert!(!set(&dentist, Home::Event, &own_path, &["Santé".into()]).unwrap(), "said already: nothing written");
        assert!(crate::own_time::load(&own_path).events.is_empty(), "your own file untouched");
        // A meeting with others: your own file, the meeting's bytes unchanged.
        let meeting = calendar.dir.join("door-meeting.ics");
        let meeting_text = event("door-meeting", "ORGANIZER:mailto:camille@example.org\r\nATTENDEE:mailto:sam@example.org\r\nCATEGORIES:Board\r\n");
        crate::vdir::store_item(&meeting, &meeting_text).unwrap();
        let bytes = std::fs::read(&meeting).unwrap();
        assert!(set(&meeting, Home::OwnFile, &own_path, &["Chorale".into()]).unwrap());
        assert_eq!(std::fs::read(&meeting).unwrap(), bytes, "the meeting's file never changes");
        let own = crate::own_time::load(&own_path);
        assert_eq!(own.events["door-meeting"].categories, ["Chorale"]);
        // Yours wins when read; without yours, the event's.
        assert_eq!(shown("door-meeting", &["Board".into()], &own), (vec!["Chorale".to_string()], Some(Home::OwnFile)));
        assert_eq!(shown("door-dentist", &["Santé".into()], &own), (vec!["Santé".to_string()], Some(Home::Event)));
        assert_eq!(shown("none", &[], &own), (Vec::new(), None));
        // Taken away: the entry goes when it says nothing else.
        assert!(set(&meeting, Home::OwnFile, &own_path, &[]).unwrap());
        assert!(!crate::own_time::load(&own_path).events.contains_key("door-meeting"));
        // Your time kept around it stays when its category goes.
        crate::own_time::set(&own_path, "door-meeting", Some(Own { before: 15, categories: vec!["Chorale".into()], ..Own::default() })).unwrap();
        set(&meeting, Home::OwnFile, &own_path, &[]).unwrap();
        assert_eq!(crate::own_time::load(&own_path).events["door-meeting"], Own { before: 15, ..Own::default() });
        // Written in the event again: yours, which would hide it, taken out.
        crate::own_time::set(&own_path, "door-dentist", Some(Own { categories: vec!["Old".into()], ..Own::default() })).unwrap();
        assert!(set(&dentist, Home::Event, &own_path, &["Santé".into()]).unwrap());
        assert!(!crate::own_time::load(&own_path).events.contains_key("door-dentist"));
        // An older shape of the file, without categories, still reads.
        assert_eq!(toml::from_str::<OwnTime>("[event.old]\nbefore = 10\n").unwrap().events["old"].categories, Vec::<String>::new());
    }

    /// A meeting refused by the event's door: never written there.
    #[test]
    fn a_meeting_is_never_written_by_the_events_door() {
        crate::config::stand_ins_only();
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "categories-door-refused", None, &["VEVENT"]).unwrap();
        let meeting = calendar.dir.join("refused-meeting.ics");
        crate::vdir::store_item(&meeting, &event("refused-meeting", "ORGANIZER:mailto:camille@example.org\r\nATTENDEE:mailto:sam@example.org\r\n")).unwrap();
        let bytes = std::fs::read(&meeting).unwrap();
        assert!(set(&meeting, Home::Event, &calendar.dir.join("own.toml"), &["Chorale".into()]).is_err());
        assert_eq!(std::fs::read(&meeting).unwrap(), bytes);
    }
}
