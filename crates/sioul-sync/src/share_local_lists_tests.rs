// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A calendar or a task list kept on your devices (the part "lists":
//! `data/calendars/local/`, `state/dav/local/`) through the sharing (9
//! December 2026; docs/database.md, "Sioul's own calendars and lists"):
//! renamed on one device, its name reaches the others; removed on one
//! (`vdir::remove_collection`: its folder gone, its state kept and marked
//! removed), it stays removed on every device, even on one that changed one
//! of its tasks while it was away: the state, which only the removal
//! changed, hides the list wherever it lands. Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;
use sioul_core::vdir::State;

const DIR: &str = "data/calendars/local/chores";
const STATE: &str = "state/dav/local/calendars/chores.toml";

fn task(uid: &str, summary: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261005T120000Z\r\nSUMMARY:{summary}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")
}

fn state_on(c: &Computer) -> State {
    toml::from_str(&c.read(STATE)).unwrap_or_default()
}

#[test]
fn a_local_list_renamed_or_removed_reaches_every_device_and_stays_removed() {
    let base = scratch("local-list-removed");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write(STATE, &toml::to_string(&State { components: vec!["VTODO".into()], ..State::default() }).unwrap());
    desk.write(&format!("{DIR}/displayname"), "Chores");
    desk.write(&format!("{DIR}/a.ics"), &task("chores-a", "Water the plants"));
    desk.write(&format!("{DIR}/b.ics"), &task("chores-b", "Bins out"));
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(phone.read(&format!("{DIR}/displayname")), "Chores", "it travels");
    assert!(phone.read(&format!("{DIR}/b.ics")).contains("chores-b"));

    // Renamed on the desk: the new name on the phone.
    desk.write(&format!("{DIR}/displayname"), "House chores");
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(phone.read(&format!("{DIR}/displayname")), "House chores", "renamed everywhere");

    // The phone, away, changes a task; meanwhile the desk removes the list.
    phone.write(&format!("{DIR}/a.ics"), &task("chores-a", "Water the plants twice"));
    let mut removed = state_on(&desk);
    removed.removed = true;
    desk.write(STATE, &toml::to_string(&removed).unwrap());
    std::fs::remove_dir_all(desk.path(DIR)).unwrap();
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    // The phone comes back, its change among what it sends.
    phone.exchange(&folder, &key, NOW + 5 * MINUTE);
    desk.exchange(&folder, &key, NOW + 6 * MINUTE);
    phone.exchange(&folder, &key, NOW + 7 * MINUTE);
    for (who, c) in [("desk", &desk), ("phone", &phone)] {
        assert!(state_on(c).removed, "{who}: the list stays removed, hidden wherever its tasks land");
        assert_eq!(state_on(c).components, ["VTODO"], "{who}: its state whole, its name taken");
    }
    assert!(!phone.path(&format!("{DIR}/b.ics")).exists(), "what the phone did not change goes there too");
    assert!(!phone.path(&format!("{DIR}/displayname")).exists(), "its name goes with it");
}

/// A task added on a device that was away while another removed the list
/// is never lost: on every device it lands in the removed list's copy set
/// aside, never in a hidden folder (the review of agenda-crud, B2).
#[test]
fn a_task_added_while_away_is_not_lost_to_a_removal() {
    let base = scratch("local-list-review-b2");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write(STATE, &toml::to_string(&State { components: vec!["VTODO".into()], ..State::default() }).unwrap());
    desk.write(&format!("{DIR}/displayname"), "Chores");
    desk.write(&format!("{DIR}/a.ics"), &task("chores-a", "Water the plants"));
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    // The phone, away, adds a task; meanwhile the desk removes the list.
    phone.write(&format!("{DIR}/c.ics"), &task("chores-c", "Buy stamps"));
    let mut removed = state_on(&desk);
    removed.removed = true;
    desk.write(STATE, &toml::to_string(&removed).unwrap());
    std::fs::remove_dir_all(desk.path(DIR)).unwrap();
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    phone.exchange(&folder, &key, NOW + 5 * MINUTE);
    for (who, c) in [("desk", &desk), ("phone", &phone)] {
        let held = c.path(&format!("{DIR}/c.ics")).exists();
        let shown = held && !state_on(c).removed;
        let copies = c.path("state/removed-agendas");
        let copied = std::fs::read_dir(&copies).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).unwrap_or_default().contains("chores-c"));
        assert!(shown || copied, "{who}: “Buy stamps” shows in no list and is in no copy (on disk {held}, list removed {})", state_on(c).removed);
        assert!(!held || shown, "{who}: no item left in a removed list's hidden folder");
    }
}

/// A calendar or an address book kept on this device only
/// (`vdir::ALONE`) never enters the sharing: not its items, not its name,
/// not its state, while one of `LOCAL` beside it travels; each device's own
/// of the same name stays as it is, and what an older Sioul would still
/// send of one is never written.
#[test]
fn what_is_kept_on_one_device_only_never_travels() {
    let base = scratch("alone-list");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let alone = format!("data/calendars/local/{}practice", sioul_core::vdir::STAYS_HERE);
    let state = format!("state/dav/local/calendars/{}practice.toml", sioul_core::vdir::STAYS_HERE);
    let book = format!("data/contacts/local/{}patients/a.vcf", sioul_core::vdir::STAYS_HERE);
    desk.write(&state, "components = [\"VTODO\"]\n");
    desk.write(&format!("{alone}/displayname"), "Practice");
    desk.write(&format!("{alone}/a.ics"), &task("alone-a", "Someone at two"));
    desk.write(&book, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:p\r\nFN:Someone\r\nEND:VCARD\r\n");
    desk.write(STATE, &toml::to_string(&State { components: vec!["VTODO".into()], ..State::default() }).unwrap());
    desk.write(&format!("{DIR}/a.ics"), &task("chores-a", "Water the plants"));
    phone.write(&format!("{alone}/b.ics"), &task("alone-b", "Another one"));
    for round in 0..3 {
        desk.exchange(&folder, &key, NOW + 2 * round * MINUTE);
        phone.exchange(&folder, &key, NOW + (2 * round + 1) * MINUTE);
    }
    assert!(phone.read(&format!("{DIR}/a.ics")).contains("chores-a"), "the one beside it travels");
    assert!(!phone.path(&format!("{alone}/a.ics")).exists() && !phone.path(&format!("{alone}/displayname")).exists() && !phone.path(&state).exists() && !phone.path(&book).exists());
    assert!(!desk.path(&format!("{alone}/b.ics")).exists());
    assert!(desk.read(&format!("{alone}/a.ics")).contains("alone-a") && phone.read(&format!("{alone}/b.ics")).contains("alone-b"), "each device's own stays");
    // Taken away here, nothing says so there.
    std::fs::remove_dir_all(desk.path(&alone)).unwrap();
    assert_eq!(desk.exchange(&folder, &key, NOW + 8 * MINUTE).sent, 0);
    phone.exchange(&folder, &key, NOW + 9 * MINUTE);
    assert!(phone.read(&format!("{alone}/b.ics")).contains("alone-b"));
}
