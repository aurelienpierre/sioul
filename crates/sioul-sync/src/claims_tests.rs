// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The logbook of claims on objects (`claims`): two devices with a fake
//! shared folder, a claim taken and respected, a lapse at half an hour, a
//! device that stops answering, a tie, a stop between the claim and the act.

use super::*;

const KEY: [u8; 32] = [11u8; 32];
/// Two devices' ids, the desk's the smaller.
const DESK: &str = "0a000000-0000-4000-8000-000000000001";
const PHONE: &str = "0b000000-0000-4000-8000-000000000002";
const SENDER: &str = "sender:0123456789abcdef0123456789abcdef";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-claims-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A device's view of the logbook at a pass: its folder, its id, how often it
/// looks again, when its last exchange ran.
fn device(folder: &Path, id: &str, every: i64, exchanged: i64) -> Logbook {
    let name = if id == DESK { "desk" } else { "phone" };
    Logbook { folder: folder.to_path_buf(), key: KEY, device: id.to_string(), name: name.to_string(), every, exchanged }
}

fn wanted() -> Vec<String> {
    vec![SENDER.to_string()]
}

fn stand(logbook: &Logbook, now: i64) -> Standing {
    logbook.pass(&wanted(), now).unwrap().standing.get(SENDER).cloned().unwrap()
}

/// A claim taken by the desk is respected by the phone; the desk acts only
/// once an exchange carried its claim and `SETTLE` went by; once done, the
/// phone never acts, and a later pass of the desk does not act again.
#[test]
fn a_claim_taken_is_respected() {
    let dir = folder("respected");
    let t = 1_800_000_000;
    // The desk claims: nobody held it, it waits for its claim to go out.
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t - 30), t), Standing::Settling);
    // The phone sees the desk's claim: it waits and claims nothing.
    assert_eq!(stand(&device(&dir, PHONE, 900, t), t + 10), Standing::Elsewhere("desk".into()));
    let pages = read(&dir, &KEY);
    assert!(pages.iter().all(|b| b.device == DESK), "the phone wrote no claim: {pages:?}");
    // The desk's exchange carried it at t + 60; it acts SETTLE later, not before.
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t + 60), t + 60 + SETTLE - 1), Standing::Settling);
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t + 60), t + 60 + SETTLE), Standing::Act);
    // Done: said before the act itself; nobody acts again.
    device(&dir, DESK, COMPUTER_EVERY, t + 60).done(&wanted(), t + 400).unwrap();
    assert_eq!(stand(&device(&dir, PHONE, 900, t + 400), t + 500), Standing::Done("desk".into()));
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t + 400), t + 500), Standing::Done("desk".into()));
    // Not wanted any more: the "done" stays its time, then goes.
    device(&dir, DESK, COMPUTER_EVERY, t + 400).pass(&[], t + 600).unwrap();
    assert_eq!(standing(&read(&dir, &KEY), PHONE, SENDER, t + 400 + DONE_KEPT), Standing::Done("desk".into()));
    assert_eq!(standing(&read(&dir, &KEY), PHONE, SENDER, t + 401 + DONE_KEPT), Standing::Free);
    // Another key reads nothing: a stranger's pages do not count.
    assert!(read(&dir, &[1u8; 32]).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The half hour asked for: a claim whose device said nothing since lapses thirty
/// minutes after its last word (a phone, whose looks are fifteen minutes
/// apart, still responding by its own pace until then), and the next device
/// takes the object.
#[test]
fn a_claim_lapses_at_thirty_minutes() {
    let dir = folder("lapse");
    let t = 1_800_000_000;
    assert_eq!(stand(&device(&dir, PHONE, 900, t - 1), t), Standing::Settling);
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t), t + LAPSE), Standing::Elsewhere("phone".into()));
    // Lapsed: the desk claims it and settles.
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t), t + LAPSE + 1), Standing::Settling);
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t + LAPSE + 30), t + LAPSE + 30 + SETTLE), Standing::Act);
    // The phone, back, comes from a silence: it claims anew, later than the desk, and waits.
    assert_eq!(stand(&device(&dir, PHONE, 900, t + LAPSE + 60), t + LAPSE + 90), Standing::Elsewhere("desk".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A device that stops answering: a computer looks every five minutes
/// while it holds a claim; silent for two of its looks and the clocks'
/// skew, the others stop waiting for it, well before the half hour. A claim
/// renewed by its looks holds as long as it keeps looking.
#[test]
fn a_device_that_stops_answering_gives_its_objects_up() {
    let dir = folder("silent");
    let t = 1_800_000_000;
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, t - 1), t), Standing::Settling);
    // Looking every five minutes, its claim holds past the half hour.
    for k in 1..=8 {
        stand(&device(&dir, DESK, COMPUTER_EVERY, t + k * 300 - 10), t + k * 300);
    }
    assert_eq!(stand(&device(&dir, PHONE, 900, t), t + 8 * 300 + 60), Standing::Elsewhere("desk".into()), "renewed: still held after forty minutes");
    // Then the desk goes quiet.
    let last = t + 8 * 300;
    assert_eq!(stand(&device(&dir, PHONE, 900, t), last + silent(COMPUTER_EVERY)), Standing::Elsewhere("desk".into()));
    assert_eq!(stand(&device(&dir, PHONE, 900, t), last + silent(COMPUTER_EVERY) + 1), Standing::Settling, "the phone takes it over");
    // The desk wakes: it comes back from a silence, claims anew and waits for the phone.
    assert!(returning(last, COMPUTER_EVERY, last + silent(COMPUTER_EVERY) + 60));
    assert_eq!(stand(&device(&dir, DESK, COMPUTER_EVERY, last + 30), last + silent(COMPUTER_EVERY) + 60), Standing::Elsewhere("phone".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Copies a device's page from one folder to another, as a sync app does.
fn carry(from: &Path, to: &Path, id: &str) {
    let (src, dst) = (folder_of(from).join(format!("{id}.lease")), folder_of(to).join(format!("{id}.lease")));
    if let Ok(bytes) = std::fs::read(&src) {
        std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
        std::fs::write(&dst, bytes).unwrap();
    }
}

/// Two devices claim one object before either sees the other's claim, each
/// in its own copy of the folder: once the pages crossed, one acts, the
/// other waits. At the same second, the smaller id; else the earliest
/// claim, whatever the ids.
#[test]
fn a_tie_goes_to_one_device() {
    let base = folder("tie");
    let (desk_dir, phone_dir) = (base.join("desk"), base.join("phone"));
    let t = 1_800_000_000;
    for (desk_at, phone_at, winner) in [(t, t, DESK), (t + 20, t, PHONE), (t, t + 20, DESK)] {
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(stand(&device(&desk_dir, DESK, COMPUTER_EVERY, 0), desk_at), Standing::Settling);
        assert_eq!(stand(&device(&phone_dir, PHONE, 900, 0), phone_at), Standing::Settling);
        carry(&desk_dir, &phone_dir, DESK);
        carry(&phone_dir, &desk_dir, PHONE);
        let later = t + 60 + SETTLE;
        let desk = stand(&device(&desk_dir, DESK, COMPUTER_EVERY, t + 60), later);
        let phone = stand(&device(&phone_dir, PHONE, 900, t + 60), later);
        let (won, lost) = if winner == DESK { (&desk, &phone) } else { (&phone, &desk) };
        assert_eq!(*won, Standing::Act, "{desk_at} {phone_at}");
        assert!(matches!(lost, Standing::Elsewhere(_)), "{desk_at} {phone_at}: {lost:?}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A device that stops between its claim and its act (a crash, the window
/// closed): started again within its pace, it acts once, as planned; after
/// a silence the others may have taken over, it claims anew, settles again
/// and acts once. Never twice, never lost while it wants it.
#[test]
fn a_stop_between_the_claim_and_the_act_acts_once() {
    let dir = folder("crash");
    let t = 1_800_000_000;
    let mut acted = 0;
    let mut act = |logbook: &Logbook, now: i64| {
        if stand(logbook, now) == Standing::Act {
            logbook.done(&wanted(), now).unwrap();
            acted += 1;
        }
    };
    act(&device(&dir, DESK, COMPUTER_EVERY, t - 30), t);
    act(&device(&dir, DESK, COMPUTER_EVERY, t + 60), t + 60);
    // Stopped for ten minutes, past what the others wait for: back, it claims anew.
    let back = t + 60 + 600;
    act(&device(&dir, DESK, COMPUTER_EVERY, t + 60), back);
    let claim = read(&dir, &KEY).into_iter().find(|b| b.device == DESK).unwrap().claims.into_iter().find(|c| c.object == SENDER).unwrap();
    assert_eq!((claim.at, claim.published), (back, 0), "claimed anew after the silence");
    for m in 1..=12 {
        act(&device(&dir, DESK, COMPUTER_EVERY, back + m * 60 - 5), back + m * 60);
    }
    assert_eq!(acted, 1);
    // Started again within its pace: it acts once too.
    let dir2 = folder("crash-short");
    let mut acted = 0;
    let mut act = |logbook: &Logbook, now: i64| {
        if stand(logbook, now) == Standing::Act {
            logbook.done(&wanted(), now).unwrap();
            acted += 1;
        }
    };
    act(&device(&dir2, DESK, COMPUTER_EVERY, t - 30), t);
    act(&device(&dir2, DESK, COMPUTER_EVERY, t + 60), t + 60);
    for m in 0..10 {
        act(&device(&dir2, DESK, COMPUTER_EVERY, t + 60), t + 60 + SETTLE + m * 60);
    }
    assert_eq!(acted, 1);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// Two devices, each with its own copy of the folder, a sync carrying each
/// page a minute late, both looking each minute and exchanging each minute:
/// twelve objects wanted by both at odd times, a few minutes apart or in
/// the same minute. Each object is acted on exactly once.
#[test]
fn two_devices_act_once_on_each_object() {
    let base = folder("walk");
    let (desk_dir, phone_dir) = (base.join("desk"), base.join("phone"));
    let t = 1_800_000_000;
    let objects: Vec<String> = (0..12).map(|n| format!("sender:{n:032x}")).collect();
    // When each device first wants each object, minutes from the start.
    let wants = |n: usize, phone: bool| -> i64 { if phone { ((n * 7) % 5) as i64 } else { ((n * 3) % 4) as i64 } };
    let mut done_by: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for m in 0..40_i64 {
        let now = t + m * 60;
        // What the sync brought: the other's page as it was a minute ago.
        carry(&desk_dir, &phone_dir, DESK);
        carry(&phone_dir, &desk_dir, PHONE);
        for (dir, id) in [(&desk_dir, DESK), (&phone_dir, PHONE)] {
            let logbook = device(dir, id, if id == DESK { COMPUTER_EVERY } else { 60 }, now - 5);
            let wanted: Vec<String> = objects.iter().enumerate().filter(|(n, o)| wants(*n, id == PHONE) <= m && !done_by.get(*o).is_some_and(|by| by.contains(&id))).map(|(_, o)| o.clone()).collect();
            let passed = logbook.pass(&wanted, now).unwrap();
            let acting: Vec<String> = passed.standing.iter().filter(|(_, s)| **s == Standing::Act).map(|(o, _)| o.clone()).collect();
            if !acting.is_empty() {
                logbook.done(&acting, now).unwrap();
                for o in acting {
                    done_by.entry(o).or_default().push(id);
                }
            }
        }
    }
    for object in &objects {
        assert_eq!(done_by.get(object).map_or(0, Vec::len), 1, "{object}: {:?}", done_by.get(object));
    }
    let _ = std::fs::remove_dir_all(&base);
}
