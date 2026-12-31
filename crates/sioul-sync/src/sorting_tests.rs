// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Who sorts each account's new mail (`sorting`): the lease handed between
//! a phone and a computer, and one act per message across two devices, each
//! with its own copy of the sharing folder and a sync app between them.
//! Devices, accounts and messages are invented.

use super::*;
use crate::lease::{ALIVE, PHONE_ALIVE, PHONE_RENEWED_EVERY, RENEWED_EVERY};

const PHONE: &str = "7c41d09e-0000-4000-8000-0000000000a1";
const DESK: &str = "0b5e11a2-0000-4000-8000-0000000000b2";
const LAPTOP: &str = "5d0c7e93-0000-4000-8000-0000000000c3";
const KEY: [u8; 32] = [11u8; 32];
/// A phone's step at night (seconds).
const STEP: i64 = 15 * 60;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-sorting-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// A device that fetched every account it syncs, each fetch through.
fn renewing(now: i64, active: i64, phone: bool, accounts: &[&str]) -> Renewing {
    let syncing = set(accounts);
    let able = syncing.iter().map(|a| (a.clone(), true)).collect();
    Renewing { now, active, phone, syncing, able, sorted: BTreeMap::new() }
}

/// Nobody at the desk: the phone keeps the sorting of the accounts it
/// fetches as soon as its claim is read; the desk keeps what the phone
/// cannot fetch. The phone's
/// steps stop: the desk sorts once the phone's claim lapsed (an hour and a half after
/// its last renewal), not a minute before. The phone back: it sorts again
/// at once. Its background steps turned off: the desk sorts at once.
#[test]
fn the_phone_sorts_and_a_computer_takes_over_when_it_stops_renewing() {
    let dir = folder("hand-over");
    let t = 1_800_000_000;
    // The desk alone: it sorts both of its accounts.
    let claims = renew(&dir, &KEY, DESK, &renewing(t, 0, false, &["home", "work"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, t) && sorts_here(&claims, "work", DESK, t));
    // The phone starts its background steps; it fetches "home" alone (no password for "work" there).
    let claims = renew(&dir, &KEY, PHONE, &renewing(t + 60, 0, true, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", PHONE, t + 60), "a phone first");
    assert!(!sorts_here(&claims, "home", DESK, t + 60), "the desk leaves it");
    assert!(sorts_here(&claims, "work", DESK, t + 60), "what the phone does not fetch stays with the desk");
    assert!(!sorts_here(&claims, "work", PHONE, t + 60), "the desk sorts it");
    // The phone renews at each of its steps, every quarter of an hour; the desk at each of its reports.
    for step in 1..=8 {
        let at = t + 60 + step * 15 * 60;
        renew(&dir, &KEY, PHONE, &renewing(at, 0, true, &["home"])).unwrap();
        let claims = renew(&dir, &KEY, DESK, &renewing(at + 30, 0, false, &["home", "work"])).unwrap();
        assert!(!sorts_here(&claims, "home", DESK, at + 30), "step {step}");
    }
    let last = t + 60 + 8 * 15 * 60;
    // The phone stops (off, out of battery): its claim holds an hour and a half after its last renewal.
    let claims = renew(&dir, &KEY, DESK, &renewing(last + PHONE_ALIVE - 1, 0, false, &["home", "work"])).unwrap();
    assert!(!sorts_here(&claims, "home", DESK, last + PHONE_ALIVE - 1), "a phone between two stretched steps is not a phone gone");
    let claims = renew(&dir, &KEY, DESK, &renewing(last + PHONE_ALIVE, 0, false, &["home", "work"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, last + PHONE_ALIVE), "lapsed: the desk sorts");
    // Back: its first step's claim gives it the sorting again.
    let back = last + PHONE_ALIVE + 600;
    let claims = renew(&dir, &KEY, PHONE, &renewing(back, 0, true, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", PHONE, back) && !sorts_here(&claims, "home", DESK, back));
    // Its background steps turned off: closed, the desk sorts at once.
    close(&dir, &KEY, PHONE, back + 60).unwrap();
    let claims = renew(&dir, &KEY, DESK, &renewing(back + 61, 0, false, &["home", "work"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, back + 61));
    // A computer's claim lives half an hour, a phone's an hour and a half.
    let phone = lease::claims(&dir, &KEY, PART).into_iter().find(|c| c.computer == PHONE).unwrap();
    assert!(phone.closed && phone.accounts.is_empty());
    let desk = lease::claims(&dir, &KEY, PART).into_iter().find(|c| c.computer == DESK).unwrap();
    assert_eq!(desk.until - desk.renewed, ALIVE);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The accounts a claim lists: those whose last fetch went through; one not
/// fetched yet in this process keeps what the claim said (a phone's service
/// started again by Android hands nothing away before its first round); one
/// whose fetch failed (no password on this device, the network down) or
/// that no longer syncs is listed no more, and the computers sort it.
#[test]
fn an_account_a_phone_cannot_fetch_stays_with_the_computers() {
    let syncing = set(&["home", "work", "club"]);
    let fetched = BTreeMap::from([("home".to_string(), true), ("work".to_string(), false)]);
    assert_eq!(listed(&syncing, &fetched, None), set(&["home"]), "nothing said before: only what went through");
    assert_eq!(listed(&syncing, &fetched, Some(&set(&["work", "club", "gone"]))), set(&["home", "club"]), "club not fetched yet: kept; work failed; gone no longer synced");
    assert_eq!(listed(&syncing, &BTreeMap::new(), Some(&set(&["home"]))), set(&["home"]), "a process just begun keeps its claim");
    // Through the lease: the phone's fetch of "work" fails; the desk sorts it.
    let dir = folder("cannot");
    let t = 1_800_000_000;
    renew(&dir, &KEY, DESK, &renewing(t, 0, false, &["home", "work"])).unwrap();
    let phone = Renewing { now: t + 10, active: 0, phone: true, syncing: set(&["home", "work"]), able: BTreeMap::from([("home".to_string(), true), ("work".to_string(), false)]), sorted: BTreeMap::new() };
    let claims = renew(&dir, &KEY, PHONE, &phone).unwrap();
    assert!(!sorts_here(&claims, "home", DESK, t + 10) && sorts_here(&claims, "work", DESK, t + 10));
    // The network down for the phone's next round: nothing listed, the desk sorts everything.
    let down = Renewing { now: t + 900, able: BTreeMap::from([("home".to_string(), false), ("work".to_string(), false)]), ..phone.clone() };
    let claims = renew(&dir, &KEY, PHONE, &down).unwrap();
    assert!(sorts_here(&claims, "home", DESK, t + 900), "said at once, not a lapse later");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two phones: the one claiming longest keeps the sorting, never handed to
/// and fro while both run. Two computers and no phone: the one used most
/// recently, which follows you. Ties to the smaller id.
#[test]
fn one_phone_keeps_it_and_among_computers_the_one_in_use() {
    let dir = folder("among");
    let t = 1_800_000_000;
    const TABLET: &str = "1f00aa00-0000-4000-8000-0000000000d4";
    renew(&dir, &KEY, PHONE, &renewing(t, 0, true, &["home"])).unwrap();
    let claims = renew(&dir, &KEY, TABLET, &renewing(t + 60, t + 60, true, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", PHONE, t + 60) && !sorts_here(&claims, "home", TABLET, t + 60), "the first phone keeps it");
    // An hour of both renewing: still the first.
    for n in 1..=4 {
        let now = t + n * RENEWED_EVERY;
        renew(&dir, &KEY, TABLET, &renewing(now, now, true, &["home"])).unwrap();
        let claims = renew(&dir, &KEY, PHONE, &renewing(now, 0, true, &["home"])).unwrap();
        assert_eq!(sorter(&claims, "home", now).map(|c| c.computer.as_str()), Some(PHONE), "{n}");
    }
    // Computers alone.
    let dir2 = folder("computers");
    renew(&dir2, &KEY, DESK, &renewing(t, t, false, &["home"])).unwrap();
    let claims = renew(&dir2, &KEY, LAPTOP, &renewing(t + 30, t + 30, false, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", LAPTOP, t + 30), "the laptop, used last");
    let claims = renew(&dir2, &KEY, DESK, &renewing(t + 90, t + 90, false, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, t + 90) && !sorts_here(&claims, "home", LAPTOP, t + 90), "back at the desk");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// The computer you are using sorts at once, the phone the rest of the time
/// (M3 of the second review of phone-sorts, the owner's word of 15 December
/// 2026). The phone holds the sorting while nobody is at the desk; you
/// touch the desk: its claim is written at once and it sorts the next mail,
/// on its own view and, its claim come, on the phone's; a quarter of an hour
/// after your last touch, the phone takes it back with nothing written by
/// the desk. Two computers in use: the one touched last.
#[test]
fn the_computer_in_use_sorts_at_once_and_the_phone_the_rest_of_the_time() {
    use crate::lease::IN_USE;
    let dir = folder("in-use");
    let file = dir.join("leases").join(PART).join(format!("{DESK}.lease"));
    let t = 1_800_000_000;
    renew(&dir, &KEY, PHONE, &renewing(t, 0, true, &["home"])).unwrap();
    let claims = renew(&dir, &KEY, DESK, &renewing(t + 60, t - IN_USE, false, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", PHONE, t + 60) && !sorts_here(&claims, "home", DESK, t + 60), "nobody at the desk: the phone");
    // You come to the desk: written at once, not ten minutes on, and the desk sorts the next mail.
    let before = std::fs::read(&file).unwrap();
    let claims = renew(&dir, &KEY, DESK, &renewing(t + 120, t + 120, false, &["home"])).unwrap();
    assert_ne!(std::fs::read(&file).unwrap(), before, "said at once");
    assert!(sorts_here(&claims, "home", DESK, t + 120) && !sorts_here(&claims, "home", PHONE, t + 120));
    let next = mail(9, false);
    let inbox = kept(std::slice::from_ref(&next));
    let looked = |device: &'static str, claims: &[Claim], now: i64| decide(&Looked { claims, account: "home", device, now, own: Some((7, 8)), inbox: &inbox, new: std::slice::from_ref(&next) }, |_| now - 60);
    assert_eq!(looked(DESK, &claims, t + 180).files, vec![next.clone()], "the desk sorts the next mail");
    // The phone's next step reads the desk's claim: it leaves the next mail to the desk.
    let claims = renew(&dir, &KEY, PHONE, &renewing(t + 900, 0, true, &["home"])).unwrap();
    let d = looked(PHONE, &claims, t + 900);
    assert!(!d.sorts && d.files.is_empty() && d.elsewhere.is_some(), "{d:?}");
    // Your last touch a quarter of an hour old: the phone again, from the desk's claim as it was written.
    let idle = t + 120 + IN_USE;
    let claims = renew(&dir, &KEY, PHONE, &renewing(idle, 0, true, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, idle - 1), "still in use a second before");
    assert!(sorts_here(&claims, "home", PHONE, idle) && !sorts_here(&claims, "home", DESK, idle));
    let claims = renew(&dir, &KEY, DESK, &renewing(idle + 60, t + 120, false, &["home"])).unwrap();
    assert!(!sorts_here(&claims, "home", DESK, idle + 60), "the desk sees it too");
    // Two computers in use: the one touched last; both idle: the one used last, after the phone.
    let both = [claim_of(DESK, false, &["home"], &[], idle), claim_of(LAPTOP, false, &["home"], &[], idle), claim_of(PHONE, true, &["home"], &[], idle)];
    let at = |desk: i64, laptop: i64| {
        let mut claims = both.clone();
        claims[0].active = desk;
        claims[1].active = laptop;
        sorter(&claims, "home", idle).map(|c| c.computer.clone())
    };
    assert_eq!(at(idle - 60, idle - 30).as_deref(), Some(LAPTOP));
    assert_eq!(at(idle - 30, idle - 60).as_deref(), Some(DESK));
    assert_eq!(at(idle - IN_USE, idle - IN_USE - 1).as_deref(), Some(PHONE));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A claim is written only when it says something the others must hear: a
/// phone's every fourteen minutes, so at every step of the night (it lives
/// an hour and a half: M2 of the second review, a stretched step and a late
/// sync no longer outlive it), a computer's every ten; an account dropped or
/// back at once; its marks with each write, never forcing one; nothing new,
/// nothing written.
#[test]
fn a_claim_is_written_when_the_sorting_changes_and_else_at_each_night_step() {
    let dir = folder("writes");
    let file = dir.join("leases").join(PART).join(format!("{PHONE}.lease"));
    let t = 1_800_000_000;
    let writes = |step: i64, count: i64, start: i64, marks: bool| {
        let mut last = std::fs::read(&file).unwrap_or_default();
        let mut writes = 0;
        for n in 0..count {
            let mut r = renewing(start + n * step, 0, true, &["home", "work"]);
            if marks {
                r.sorted = BTreeMap::from([("home".to_string(), (7, n as u32))]);
            }
            renew(&dir, &KEY, PHONE, &r).unwrap();
            let now = std::fs::read(&file).unwrap();
            writes += usize::from(now != last);
            last = now;
        }
        writes
    };
    // Two hours of two-minute steps (a code awaited): every fourteen minutes, not every two.
    assert_eq!(writes(120, 60, t, false), 9);
    // A night of quarter-hour steps, eight hours: at every step.
    assert_eq!(writes(STEP, 32, t + 7_200 + PHONE_RENEWED_EVERY, false), 32);
    // A mark raised at each two-minute step: written no more often.
    assert_eq!(writes(120, 60, t + 7_200 + PHONE_RENEWED_EVERY + 32 * STEP, true), 9);
    assert!(lease::claims(&dir, &KEY, PART)[0].sorted.get("home").is_some(), "the marks go with the writes");
    // "work" can no longer be sorted here: written at once; back: at once.
    let at = t + 100_000;
    let failing = Renewing { now: at, able: BTreeMap::from([("home".to_string(), true), ("work".to_string(), false)]), ..renewing(0, 0, true, &["home", "work"]) };
    renew(&dir, &KEY, PHONE, &failing).unwrap();
    assert_eq!(lease::claims(&dir, &KEY, PART)[0].accounts, set(&["home"]));
    renew(&dir, &KEY, PHONE, &renewing(at + 1, 0, true, &["home", "work"])).unwrap();
    assert_eq!(lease::claims(&dir, &KEY, PART)[0].accounts, set(&["home", "work"]));
    // A computer's: every ten minutes.
    let dir2 = folder("writes-desk");
    let desk = dir2.join("leases").join(PART).join(format!("{DESK}.lease"));
    let (mut last, mut count) = (Vec::new(), 0);
    for n in 0..60 {
        renew(&dir2, &KEY, DESK, &renewing(t + n * 120, t, false, &["home"])).unwrap();
        let now = std::fs::read(&desk).unwrap();
        count += usize::from(now != last);
        last = now;
    }
    assert_eq!(count, 12);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// A claim of a Sioul before the sorting (no `phone`, no `accounts`) reads
/// as a computer's that sorts no account; a claim of this one reads alike
/// in an older Sioul, which passes the new fields over (serde, no
/// `deny_unknown_fields`), and never reads the part `sorting` at all.
#[test]
fn an_older_claim_lists_no_account() {
    let older: Claim = serde_json::from_str(r#"{"computer":"d","name":"desk","since":1,"renewed":2,"until":3,"active":2,"taken":0}"#).unwrap();
    assert!(!older.phone && older.accounts.is_empty());
    let now = 2;
    let claims = [Claim { until: 100, ..older.clone() }];
    assert!(sorter(&claims, "home", now).is_none() && sorts_here(&claims, "home", PHONE, now));
    let written = serde_json::to_string(&Claim { phone: true, accounts: set(&["home"]), ..Claim::default() }).unwrap();
    assert!(written.contains("\"phone\":true") && written.contains("\"accounts\":[\"home\"]"));
    let plain = serde_json::to_string(&Claim::default()).unwrap();
    assert!(!plain.contains("phone") && !plain.contains("accounts") && !plain.contains("sorted"), "nothing new in the other parts' claims: {plain}");
    assert!(older.sorted.is_empty(), "an older claim says no mark: the next sort takes what the fetch brought");
}


/// A message of the inbox, as a fetch writes its file: UIDVALIDITY 7, its UID, read or not.
fn mail(uid: u32, read: bool) -> PathBuf {
    PathBuf::from(format!("/inbox/cur/1800000000.U7-{uid}.sioul:2,{}", if read { "S" } else { "" }))
}

fn kept(files: &[PathBuf]) -> Vec<Kept> {
    files.iter().filter_map(|f| Kept::of(f)).collect()
}

/// A claim on the sorting as another device wrote it, live.
fn claim_of(device: &str, phone: bool, accounts: &[&str], sorted: &[(&str, (u32, u32))], now: i64) -> Claim {
    Claim { computer: device.into(), name: device.into(), since: now - 600, renewed: now - 60, until: now + 600, phone, accounts: set(accounts), sorted: sorted.iter().map(|(a, m)| (a.to_string(), *m)).collect(), ..Claim::default() }
}

/// What a device decides, the files all stored a minute ago.
fn decided(claims: &[Claim], device: &str, own: Option<(u32, u32)>, inbox: &[PathBuf], new: &[PathBuf]) -> Decision {
    let now = 1_800_000_000;
    let inbox = kept(inbox);
    decide(&Looked { claims, account: "home", device, now, own, inbox: &inbox, new }, |_| now - 60)
}

/// The first sort of an account (no mark known, as after an update from a
/// Sioul without marks, or with an older Sioul's claims): what the fetch
/// brought, as before; the mark then the inbox's highest UID.
#[test]
fn a_first_sort_takes_what_the_fetch_brought() {
    let inbox = [mail(1, false), mail(2, false), mail(3, false)];
    let d = decided(&[], PHONE, None, &inbox, &[mail(3, false)]);
    assert_eq!((d.sorts, d.files.clone(), d.mark), (true, vec![mail(3, false)], Some((7, 3))));
    // An empty inbox, nothing brought: nothing, the mark as it was.
    let d = decided(&[], PHONE, Some((7, 9)), &[], &[]);
    assert_eq!((d.sorts, d.files.is_empty(), d.mark), (true, true, Some((7, 9))));
}

/// The sorter sorts what lies above the highest mark said: what the fetch
/// brought, and what a round stopped before sorting (the process killed
/// between its fetch and its sort: the review's S1 b), oldest first; never
/// a read message of that backlog, nor one older than two days, though the
/// mark passes over them.
#[test]
fn the_sorter_sorts_what_lies_above_its_mark() {
    let now = 1_800_000_000;
    let inbox = [mail(4, false), mail(5, false), mail(6, true), mail(7, false), mail(8, false), mail(9, false)];
    let looked = |new: &'static [u32]| {
        let new: Vec<PathBuf> = new.iter().map(|uid| mail(*uid, false)).collect();
        let inbox = kept(&inbox);
        // UID 7 came three days ago (an old message left unread, the phone off since).
        decide(&Looked { claims: &[], account: "home", device: PHONE, now, own: Some((7, 4)), inbox: &inbox, new: &new }, |f| if f == mail(7, false).as_path() { now - 3 * 86_400 } else { now - 60 })
    };
    let d = looked(&[9]);
    assert_eq!(d.files, vec![mail(5, false), mail(8, false), mail(9, false)], "the backlog, then what came; never 6 (read) nor 7 (three days)");
    assert_eq!(d.mark, Some((7, 9)), "past them all");
    // Nothing new: the backlog alone (a round killed before its sort, at the next round).
    assert_eq!(looked(&[]).files, vec![mail(5, false), mail(8, false), mail(9, false)]);
}

/// A message the server gave late, under this device's own mark: sorted all the same, once it
/// comes; not when another device's mark says that one was judged there.
#[test]
fn a_message_given_late_is_sorted_all_the_same() {
    let now = 1_800_000_000;
    let inbox = [mail(101, false), mail(102, false), mail(103, false)];
    let d = decided(&[], PHONE, Some((7, 103)), &inbox, &[mail(102, false)]);
    assert_eq!((d.files, d.mark), (vec![mail(102, false)], Some((7, 103))));
    // The device that follows this one switched off: its mark was only this one's, repeated.
    let gone = Claim { until: now - 1, follows: set(&["home"]), ..claim_of(PHONE, true, &["home"], &[("home", (7, 103))], now) };
    assert_eq!(decided(std::slice::from_ref(&gone), DESK, Some((7, 103)), &inbox, &[mail(102, false)]).files.len(), 1);
    let lapsed = Claim { until: now - 1, ..claim_of(PHONE, true, &["home"], &[("home", (7, 103))], now) };
    let d = decided(std::slice::from_ref(&lapsed), DESK, Some((7, 103)), &inbox, &[mail(102, false)]);
    assert!(d.sorts && d.files.is_empty());
    // Another device, live, that does not sort: its mark only repeats this one's.
    let sorts = claim_of(PHONE, true, &["home"], &[("home", (7, 103))], now);
    let follows = claim_of(DESK, false, &["home"], &[("home", (7, 103))], now);
    let d = decided(&[sorts, follows], PHONE, Some((7, 103)), &inbox, &[mail(102, false)]);
    assert_eq!((d.sorts, d.files), (true, vec![mail(102, false)]));
}

/// A takeover starts where the last sorter stopped (the review's S2): the
/// phone said it sorted up to 6; the desk, taking over, sorts 7 and 8, never
/// what the phone judged. Its own older mark does not pull it back. Not
/// sorting, the desk's mark follows the phone's, never lowered.
#[test]
fn a_takeover_starts_where_the_last_sorter_stopped() {
    let now = 1_800_000_000;
    let inbox: Vec<PathBuf> = (1..=8).map(|uid| mail(uid, false)).collect();
    // The phone's claim lapsed (it stopped); its mark stays said.
    let lapsed = Claim { until: now - 1, ..claim_of(PHONE, true, &["home"], &[("home", (7, 6))], now) };
    let d = decided(std::slice::from_ref(&lapsed), DESK, Some((7, 2)), &inbox, &[mail(8, false)]);
    assert!(d.sorts && d.elsewhere.is_none());
    assert_eq!(d.files, vec![mail(7, false), mail(8, false)]);
    assert_eq!(d.mark, Some((7, 8)));
    // The phone live: the desk sorts nothing, its mark the phone's.
    let live = claim_of(PHONE, true, &["home"], &[("home", (7, 6))], now);
    let d = decided(std::slice::from_ref(&live), DESK, Some((7, 2)), &inbox, &[mail(8, false)]);
    assert_eq!((d.sorts, d.files.is_empty(), d.mark, d.elsewhere.as_deref()), (false, true, Some((7, 6)), Some(PHONE)));
    assert_eq!(decided(std::slice::from_ref(&live), DESK, Some((7, 7)), &inbox, &[]).mark, Some((7, 7)), "never lowered");
    // The phone back, the desk's mark ahead of its own: the phone sorts above the desk's, not again.
    let desk = claim_of(DESK, false, &["home"], &[("home", (7, 8))], now);
    let d = decided(&[live, desk], PHONE, Some((7, 6)), &inbox, &[mail(8, false)]);
    assert!(d.sorts && d.files.is_empty(), "what the desk sorted, the phone leaves: {:?}", d.files);
}

/// The server renumbered the inbox (another UIDVALIDITY): the marks of the
/// old numbering mean nothing; what the fetch brought is sorted, as a
/// first sort, and the mark starts again in the new numbering.
#[test]
fn a_renumbered_inbox_starts_again_from_what_came() {
    let renumbered = |uid: u32| PathBuf::from(format!("/inbox/new/1800000000.U9-{uid}.sioul"));
    let inbox = [renumbered(1), renumbered(2), renumbered(3)];
    let d = decided(&[claim_of(DESK, false, &[], &[("home", (7, 500))], 1_800_000_000)], PHONE, Some((7, 500)), &inbox, &[renumbered(3)]);
    assert_eq!((d.files, d.mark), (vec![renumbered(3)], Some((9, 3))));
}

/// Marks are raised, never lowered, under their lock; another UIDVALIDITY
/// replaces them; read back as written.
#[test]
fn marks_are_raised_never_lowered() {
    let dir = folder("marks");
    let path = Marks::path(&dir);
    Marks::raise(&path, "home", (7, 10)).unwrap();
    Marks::raise(&path, "home", (7, 4)).unwrap();
    Marks::raise(&path, "work", (3, 2)).unwrap();
    assert_eq!(Marks::load(&path).marks, BTreeMap::from([("home".to_string(), (7, 10)), ("work".to_string(), (3, 2))]));
    Marks::raise(&path, "home", (8, 1)).unwrap();
    assert_eq!(Marks::load(&path).marks.get("home"), Some(&(8, 1)), "renumbered: replaced");
    assert_eq!(Marks::load(&dir.join("none.toml")), Marks::default());
    let _ = std::fs::remove_dir_all(&dir);
}

/// On one device, one process or thread at a time sorts an account (L1 of
/// the second review of phone-sorts): a second hold while the first is held
/// is refused, another account's is not; the first dropped, it is free.
#[test]
fn one_process_of_a_device_sorts_an_account_at_a_time() {
    let state = folder("hold");
    let first = hold(&state, "home");
    assert!(matches!(first, Hold::Here(Some(_))), "{first:?}");
    assert!(matches!(hold(&state, "home"), Hold::Busy), "the window and `sioul watch` at once: one sorts");
    assert!(matches!(hold(&state, "work"), Hold::Here(Some(_))), "each account its own");
    assert!(matches!(hold(&state, "jane@home/../x"), Hold::Here(Some(_))), "an odd id stays in its folder");
    assert!(state.join("sorting").join("jane_home____x.lock").exists());
    drop(first);
    assert!(matches!(hold(&state, "home"), Hold::Here(Some(_))), "free once the first is done");
    let _ = std::fs::remove_dir_all(&state);
}

/// One device's side of the day below: its copy of the sharing folder, the
/// other's claim file as written at each minute, its own mark, the messages
/// it fetched so far.
struct Side {
    dir: PathBuf,
    history: Vec<(i64, Option<Vec<u8>>)>,
    mark: Option<(u32, u32)>,
    fetched: usize,
}

/// What the day's devices did to each message (by UID): who acted under the
/// server's mark (a filter: the first to mark it, the other finding it
/// marked), who tried it (every device that sorted it), and who judged it
/// unmarked (the spam filter), with the minute.
#[derive(Default)]
struct Acts {
    marked: BTreeMap<u32, (&'static str, i64)>,
    tried: BTreeMap<u32, Vec<(&'static str, i64)>>,
    unmarked: BTreeMap<u32, Vec<(&'static str, i64)>>,
}

/// A day of a phone and a desk fetching one account, each with its own copy
/// of the sharing folder, a sync app carrying each one's claim `delay`
/// minutes late. A message comes every seven minutes (UID 1, 2, …). The
/// phone steps every quarter of an hour and fetches every `every` minutes,
/// its claim renewed at each step (written every fourteen minutes: at each
/// step); the desk reports every five minutes. At minute 300 the phone's
/// round is killed between its fetch and its sort; Android stretches the
/// step due at 450 to 481, 46 minutes after the one before (M2 of the second
/// review); from 600 to 720 the phone is off, and comes back as a new process. Each device decides as Sioul does
/// (`decide`), raises its mark after its sort, and says it in its claim.
fn a_day(delay: i64, every: i64, name: &str) -> (Acts, Vec<i64>, Vec<i64>) {
    let base = folder(name);
    let t0 = 1_800_000_000;
    let (off, back, killed) = (600, 720, 300);
    // The step Android stretched: due at 450, come at 481.
    let (stretched, came) = (450, 481);
    let mut sides = [Side { dir: base.join("phone"), history: Vec::new(), mark: None, fetched: 0 }, Side { dir: base.join("desk"), history: Vec::new(), mark: None, fetched: 0 }];
    let ids = [PHONE, DESK];
    let names = ["phone", "desk"];
    let claim_file = |dir: &Path, id: &str| dir.join("leases").join(PART).join(format!("{id}.lease"));
    let mut arrived: Vec<i64> = Vec::new();
    let mut acts = Acts::default();
    let mut sorting = [false, false];
    let (mut both, mut gaps) = (Vec::new(), Vec::new());
    let mut phone_mailed = -1_000;
    // Two hours before the day, both running: each has read the other's claim by its start.
    for m in -120..24 * 60 {
        let now = t0 + m * 60;
        if m >= 0 && m % 7 == 0 {
            arrived.push(m);
        }
        // Each sync app brings the other's claim as it was `delay` minutes ago.
        for (i, j) in [(0usize, 1usize), (1, 0)] {
            let seen = sides[j].history.iter().rev().find(|(at, _)| *at <= m - delay).and_then(|(_, b)| b.clone());
            if let Some(bytes) = seen {
                let dst = claim_file(&sides[i].dir, ids[j]);
                std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
                std::fs::write(&dst, bytes).unwrap();
            }
        }
        let phone_runs = !(off..back).contains(&m);
        let turn = |i: usize, sides: &mut [Side; 2], acts: &mut Acts, sort: bool| -> bool {
            let side = &mut sides[i];
            let marks = side.mark.map(|mark| BTreeMap::from([("home".to_string(), mark)])).unwrap_or_default();
            // Nobody at the desk: the phone keeps the sorting (the computer in use comes first: its own test).
            let renewing = Renewing { sorted: marks, ..renewing(now, 0, i == 0, &["home"]) };
            let claims = renew(&side.dir, &KEY, ids[i], &renewing).unwrap();
            // A step without a round fetches nothing.
            if !sort {
                return sorts_here(&claims, "home", ids[i], now);
            }
            let new: Vec<PathBuf> = (side.fetched..arrived.len()).map(|n| mail(n as u32 + 1, false)).collect();
            side.fetched = arrived.len();
            let inbox = kept(&(0..arrived.len()).map(|n| mail(n as u32 + 1, false)).collect::<Vec<_>>());
            let d = decide(&Looked { claims: &claims, account: "home", device: ids[i], now, own: side.mark, inbox: &inbox, new: &new }, |f| t0 + arrived[Kept::of(f).unwrap().uid as usize - 1] * 60);
            for file in &d.files {
                let uid = Kept::of(file).unwrap().uid;
                acts.tried.entry(uid).or_default().push((names[i], m));
                acts.unmarked.entry(uid).or_default().push((names[i], m));
                acts.marked.entry(uid).or_insert((names[i], m));
            }
            if let Some(mark) = d.mark {
                side.mark = Some(side.mark.map_or(mark, |own| if own.0 == mark.0 { (own.0, own.1.max(mark.1)) } else { mark }));
            }
            d.sorts
        };
        // The phone's step: every fifteen minutes while it runs; its round at its rhythm.
        if phone_runs && ((m % 15 == 0 && m != stretched) || m == came) {
            let round = m - phone_mailed >= every || m == back;
            if round {
                phone_mailed = m;
            }
            // Killed between its fetch and its sort: its claim renewed first, as every step renews it
            // before its exchange and its round (`steps::step`, `sorting::renew`); fetched, nothing
            // sorted, no mark raised. (CI run 49358700048: a killed round that skipped the renewal too
            // left the desk a claim lapsed for ten minutes, sync 25 minutes late: both sorted then.)
            let sorts = if round && m == killed {
                let sorts = turn(0, &mut sides, &mut acts, false);
                sides[0].fetched = arrived.len();
                sorts
            } else {
                turn(0, &mut sides, &mut acts, round)
            };
            sorting[0] = sorts;
        }
        if !phone_runs {
            sorting[0] = false;
        }
        // The desk's report, every five minutes.
        if m % 5 == 0 {
            sorting[1] = turn(1, &mut sides, &mut acts, true);
        }
        if m >= 0 && sorting[0] && sorting[1] {
            both.push(m);
        }
        if m >= 0 && !sorting[0] && !sorting[1] {
            gaps.push(m);
        }
        for (i, side) in sides.iter_mut().enumerate() {
            side.history.push((m, std::fs::read(claim_file(&side.dir, ids[i])).ok()));
        }
    }
    for (n, at) in arrived.iter().enumerate().filter(|(_, at)| **at < 23 * 60) {
        assert!(acts.marked.contains_key(&(n as u32 + 1)), "delay {delay}, every {every}: message {} of minute {at} never sorted", n + 1);
    }
    let _ = std::fs::remove_dir_all(&base);
    (acts, both, gaps)
}

/// A day of a phone and a desk, sync apps 1, 10, 25 and 40 minutes late,
/// the phone fetching every quarter of an hour by day and every hour at
/// night, a round killed between its fetch and its sort, a step Android
/// stretched to 46 minutes (M2: with the claim written every other step and
/// living an hour, the desk sorted beside the phone there), the phone off
/// two hours:
/// - every message is sorted, its marked act by one device;
/// - both devices sort at once only while the phone comes back and its claim
///   has not reached the desk yet (the sync's delay and the desk's report);
/// - a message is tried by two devices (the filters' mark deciding, the spam
///   filter judging twice) only in that window, or when the phone sorted it
///   after its last claim's write before it stopped (its mark said up to a
///   step and a round late): never what the phone's said mark
///   covers, the review's S2;
/// - the desk sorts only around the phone's absence;
/// - what the killed round fetched is sorted at the phone's next round.
#[test]
fn two_devices_never_sort_one_message_twice() {
    for delay in [1, 10, 25, 40] {
        for every in [15, 60] {
            let (acts, both, _) = a_day(delay, every, &format!("day-{delay}-{every}"));
            let hand_over = |m: i64| (720..=720 + delay + 5).contains(&m);
            assert!(both.iter().all(|m| hand_over(*m)), "delay {delay}, every {every}: both sorted at {both:?}");
            for (uid, tries) in &acts.tried {
                if tries.len() > 1 {
                    let (first, second) = (tries[0], tries[1]);
                    let late_mark = first.0 == "phone" && second.0 == "desk" && first.1 >= 600 - (PHONE_RENEWED_EVERY / 60) - 15 - every;
                    assert!(tries.len() == 2 && (tries.iter().any(|(_, m)| hand_over(*m)) || late_mark), "delay {delay}, every {every}: message {uid} tried {tries:?}");
                }
            }
            let twice = acts.unmarked.values().filter(|v| v.len() > 1).count();
            let by_desk: Vec<i64> = acts.marked.values().filter(|(who, _)| *who == "desk").map(|(_, m)| *m).collect();
            assert!(!by_desk.is_empty(), "the desk took over while the phone was off");
            assert!(by_desk.iter().all(|m| (600..=720 + delay + 5).contains(m)), "delay {delay}, every {every}: desk sorted at {by_desk:?}");
            // What the killed round fetched (minute 300) is sorted by the phone at its next round.
            let killed: Vec<&(&str, i64)> = acts.marked.iter().filter(|(uid, _)| (**uid as i64 - 1) * 7 <= 300 && (**uid as i64 - 1) * 7 > 300 - every).map(|(_, by)| by).collect();
            assert!(!killed.is_empty() && killed.iter().all(|(who, m)| *who == "phone" && *m > 300 && *m <= 300 + every), "delay {delay}, every {every}: {killed:?}");
            eprintln!("sync {delay} min late, rounds every {every} min: {} messages, each acted on once under the mark; {twice} judged twice by the spam filter; both sorting {} minute(s)", acts.marked.len(), both.len());
        }
    }
}

/// At the hand-over itself (the phone just back, its claim not yet at the
/// desk), both devices sort and fetch the same message: the server's mark,
/// set with CONDSTORE before a filter acts (`filters::claimed`), gives it to
/// one of them; the other leaves it. Against a stand-in of a mail server, in
/// memory, the two connections reading the flags in the same instant.
#[test]
fn at_a_hand_over_the_mark_gives_a_message_to_one_device() {
    use crate::imap::{self, COMMAND};
    use crate::replymark::tests::{Server, StandIn, kept};
    // The leases at that instant: the desk's copy still holds the phone's lapsed claim, the phone's its fresh one.
    let (phone_dir, desk_dir) = (folder("instant-phone"), folder("instant-desk"));
    let t = 1_800_000_000;
    renew(&phone_dir, &KEY, PHONE, &renewing(t - PHONE_ALIVE - 600, 0, true, &["home"])).unwrap();
    std::fs::create_dir_all(desk_dir.join("leases").join(PART)).unwrap();
    std::fs::copy(phone_dir.join("leases").join(PART).join(format!("{PHONE}.lease")), desk_dir.join("leases").join(PART).join(format!("{PHONE}.lease"))).unwrap();
    let phone_view = renew(&phone_dir, &KEY, PHONE, &renewing(t, 0, true, &["home"])).unwrap();
    let desk_view = renew(&desk_dir, &KEY, DESK, &renewing(t, t, false, &["home"])).unwrap();
    assert!(sorts_here(&phone_view, "home", PHONE, t) && sorts_here(&desk_view, "home", DESK, t), "both sort, for the sync's delay");
    // Both act on the same new message.
    let stand_in = StandIn::start(Server::inbox(true, true, vec![kept(7, "<m7@shop.example>")]));
    stand_in.race(2);
    let stand_in = &stand_in;
    let device = move || async move {
        let mut session = stand_in.session().await;
        imap::within(COMMAND, session.select_condstore("INBOX")).await.unwrap().unwrap();
        let job = crate::filters::Job { file: PathBuf::from("m7"), plan: sioul_core::rules::Plan::default(), again: false, claimed_since: None };
        let mut done = crate::filters::Done::default();
        let mine = crate::filters::claimed(&mut session, vec![(7, job)], true, true, &mut done).await.unwrap();
        let _ = session.logout().await;
        (mine.len(), done.elsewhere.len())
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let (phone, desk) = runtime.block_on(async { tokio::join!(device(), device()) });
    stand_in.calm();
    let mut both = [phone, desk];
    both.sort_unstable();
    assert_eq!(both, [(0, 1), (1, 0)], "one device acts, the other leaves it");
    assert!(stand_in.server.lock().unwrap().flags("INBOX", 7).contains(sioul_core::rules::FILTERED));
    let _ = std::fs::remove_dir_all(&phone_dir);
    let _ = std::fs::remove_dir_all(&desk_dir);
}
