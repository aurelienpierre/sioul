// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Who sorts each account's new mail (`sorting`): the lease handed between
//! a phone and a computer, and one act per message across two devices, each
//! with its own copy of the sharing folder and a sync app between them.
//! Devices, accounts and messages are invented.

use super::*;
use crate::lease::{ALIVE, PHONE_ALIVE, RENEWED_EVERY};

const PHONE: &str = "7c41d09e-0000-4000-8000-0000000000a1";
const DESK: &str = "0b5e11a2-0000-4000-8000-0000000000b2";
const LAPTOP: &str = "5d0c7e93-0000-4000-8000-0000000000c3";
const KEY: [u8; 32] = [11u8; 32];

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
    let fetched = syncing.iter().map(|a| (a.clone(), true)).collect();
    Renewing { now, active, phone, syncing, fetched }
}

/// The phone keeps the sorting of the accounts it fetches as soon as its
/// claim is read; the desk keeps what the phone cannot fetch. The phone's
/// steps stop: the desk sorts once the phone's claim lapsed (an hour after
/// its last renewal), not a minute before. The phone back: it sorts again
/// at once. Its background steps turned off: the desk sorts at once.
#[test]
fn the_phone_sorts_and_a_computer_takes_over_when_it_stops_renewing() {
    let dir = folder("hand-over");
    let t = 1_800_000_000;
    // The desk alone: it sorts both of its accounts.
    let claims = renew(&dir, &KEY, DESK, &renewing(t, t, false, &["home", "work"])).unwrap();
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
        let claims = renew(&dir, &KEY, DESK, &renewing(at + 30, at + 30, false, &["home", "work"])).unwrap();
        assert!(!sorts_here(&claims, "home", DESK, at + 30), "step {step}");
    }
    let last = t + 60 + 8 * 15 * 60;
    // The phone stops (off, out of battery): its claim holds an hour after its last renewal.
    let claims = renew(&dir, &KEY, DESK, &renewing(last + PHONE_ALIVE - 1, last + PHONE_ALIVE - 1, false, &["home", "work"])).unwrap();
    assert!(!sorts_here(&claims, "home", DESK, last + PHONE_ALIVE - 1), "a phone between two stretched steps is not a phone gone");
    let claims = renew(&dir, &KEY, DESK, &renewing(last + PHONE_ALIVE, last + PHONE_ALIVE, false, &["home", "work"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, last + PHONE_ALIVE), "lapsed: the desk sorts");
    // Back: its first step's claim gives it the sorting again.
    let back = last + PHONE_ALIVE + 600;
    let claims = renew(&dir, &KEY, PHONE, &renewing(back, 0, true, &["home"])).unwrap();
    assert!(sorts_here(&claims, "home", PHONE, back) && !sorts_here(&claims, "home", DESK, back));
    // Its background steps turned off: closed, the desk sorts at once.
    close(&dir, &KEY, PHONE, back + 60).unwrap();
    let claims = renew(&dir, &KEY, DESK, &renewing(back + 61, back + 61, false, &["home", "work"])).unwrap();
    assert!(sorts_here(&claims, "home", DESK, back + 61));
    // A computer's claim lives half an hour, a phone's an hour.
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
    renew(&dir, &KEY, DESK, &renewing(t, t, false, &["home", "work"])).unwrap();
    let phone = Renewing { now: t + 10, active: 0, phone: true, syncing: set(&["home", "work"]), fetched: BTreeMap::from([("home".to_string(), true), ("work".to_string(), false)]) };
    let claims = renew(&dir, &KEY, PHONE, &phone).unwrap();
    assert!(!sorts_here(&claims, "home", DESK, t + 10) && sorts_here(&claims, "work", DESK, t + 10));
    // The network down for the phone's next round: nothing listed, the desk sorts everything.
    let down = Renewing { now: t + 900, fetched: BTreeMap::from([("home".to_string(), false), ("work".to_string(), false)]), ..phone.clone() };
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

/// A claim is written only when it says something the others must hear: a
/// phone at its quarter-hour steps writes at each (every ten minutes at the
/// least), at two-minute steps every ten minutes; an account dropped or back
/// at once; nothing new, nothing written.
#[test]
fn a_claim_is_written_when_the_sorting_changes_and_else_every_ten_minutes() {
    let dir = folder("writes");
    let file = dir.join("leases").join(PART).join(format!("{PHONE}.lease"));
    let t = 1_800_000_000;
    let mut writes = 0;
    let mut last = Vec::new();
    // Two hours of two-minute steps (a computer in use beside it).
    for n in 0..60 {
        renew(&dir, &KEY, PHONE, &renewing(t + n * 120, 0, true, &["home", "work"])).unwrap();
        let now = std::fs::read(&file).unwrap();
        writes += usize::from(now != last);
        last = now;
    }
    assert_eq!(writes, 12, "every ten minutes, not every two");
    // "work" fails: written at once; fetched again: at once.
    let failing = Renewing { now: t + 7_201, fetched: BTreeMap::from([("home".to_string(), true), ("work".to_string(), false)]), ..renewing(0, 0, true, &["home", "work"]) };
    renew(&dir, &KEY, PHONE, &failing).unwrap();
    assert_eq!(lease::claims(&dir, &KEY, PART)[0].accounts, set(&["home"]));
    renew(&dir, &KEY, PHONE, &renewing(t + 7_202, 0, true, &["home", "work"])).unwrap();
    assert_eq!(lease::claims(&dir, &KEY, PART)[0].accounts, set(&["home", "work"]));
    let _ = std::fs::remove_dir_all(&dir);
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
    let claims = [Claim { until: 100, ..older }];
    assert!(sorter(&claims, "home", now).is_none() && sorts_here(&claims, "home", PHONE, now));
    let written = serde_json::to_string(&Claim { phone: true, accounts: set(&["home"]), ..Claim::default() }).unwrap();
    assert!(written.contains("\"phone\":true") && written.contains("\"accounts\":[\"home\"]"));
    let plain = serde_json::to_string(&Claim::default()).unwrap();
    assert!(!plain.contains("phone") && !plain.contains("accounts"), "nothing new in the other parts' claims: {plain}");
}

/// What a device fetched while another sorted it is kept three hours, the
/// newest 500 at most, and taken once: the device taking the sorting over
/// sorts it with what it fetches then.
#[test]
fn what_was_left_is_kept_for_a_takeover() {
    let mut left = Left::default();
    let t = 1_800_000_000;
    let file = |n: usize| PathBuf::from(format!("/m/{n}"));
    left.keep("home", &[file(1), file(2)], t);
    left.keep("home", &[file(2), file(3)], t + 600);
    left.keep("work", &[file(9)], t);
    assert!(left.holds("home") && left.holds("work") && !left.holds("club"));
    assert_eq!(left.take("home", t + 700), vec![file(1), file(2), file(3)], "each once");
    assert!(!left.holds("home"), "taken: nothing held");
    assert!(left.take("home", t + 701).is_empty(), "taken");
    assert!(left.take("work", t + LEFT_FOR).is_empty(), "too old: the phone's to have sorted");
    let many: Vec<PathBuf> = (0..LEFT_AT_MOST + 20).map(file).collect();
    left.keep("home", &many, t);
    let kept = left.take("home", t);
    assert_eq!((kept.len(), kept.first()), (LEFT_AT_MOST, Some(&file(20))), "the newest kept");
}

/// One device's copy of the sharing folder, with what its sync app brings of
/// the other's claim: the other's file as it was `delay` minutes ago.
struct Side {
    dir: PathBuf,
    /// The other's claim file, as written at each minute.
    history: Vec<(i64, Option<Vec<u8>>)>,
}

/// A day of a phone and a desk fetching one account (`home`), each with its
/// own folder, a sync app carrying each one's claim to the other `delay`
/// minutes late. Mail comes every seven minutes. The phone steps every
/// quarter of an hour and fetches at `every` minutes (15 by day, 60 at
/// night), renewing its claim at each step; the desk reports every five
/// minutes. The phone stops from minute 600 to 720, and comes back as a new
/// process: its first step fetches. A message is acted on by
/// a device that sorts it, once the server's mark (`$SioulFiltered`) is its
/// own: the first to mark it. Returns, per message, the devices that marked
/// it and when; the minutes both devices sorted at once; the longest wait of
/// a message before its sorting.
fn a_day(delay: i64, every: i64, name: &str) -> (BTreeMap<usize, Vec<(&'static str, i64)>>, Vec<i64>, i64) {
    let base = folder(name);
    let t0 = 1_800_000_000;
    let (off, back) = (600, 720);
    let mut copies = [Side { dir: base.join("phone"), history: Vec::new() }, Side { dir: base.join("desk"), history: Vec::new() }];
    let ids = [PHONE, DESK];
    let claim_file = |dir: &Path, id: &str| dir.join("leases").join(PART).join(format!("{id}.lease"));
    // The server: each message's arrival minute, and who marked it.
    let mut arrived: Vec<i64> = Vec::new();
    let mut marked: BTreeMap<usize, Vec<(&'static str, i64)>> = BTreeMap::new();
    let mut lefts = [Left::default(), Left::default()];
    let mut fetched_to = [0usize, 0usize];
    let mut sorting = [false, false];
    let mut both = Vec::new();
    let mut phone_mailed = -1_000;
    // Two hours before the day, both running: each has read the other's claim by its start.
    for m in -120..24 * 60 {
        let now = t0 + m * 60;
        if m >= 0 && m % 7 == 0 {
            arrived.push(m);
        }
        // Each sync app brings the other's claim as it was `delay` minutes ago.
        for (i, j) in [(0usize, 1usize), (1, 0)] {
            let seen = copies[j].history.iter().rev().find(|(at, _)| *at <= m - delay).and_then(|(_, b)| b.clone());
            let dst = claim_file(&copies[i].dir, ids[j]);
            if let Some(bytes) = seen {
                std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
                std::fs::write(&dst, bytes).unwrap();
            }
        }
        let phone_runs = !(off..back).contains(&m);
        // The phone's step: every fifteen minutes while it runs; its round at its rhythm.
        if phone_runs && m % 15 == 0 {
            let claims = renew(&copies[0].dir, &KEY, PHONE, &renewing(now, 0, true, &["home"])).unwrap();
            if m - phone_mailed >= every || m == back {
                phone_mailed = m;
                sorting[0] = sorts_here(&claims, "home", PHONE, now);
                let new: Vec<usize> = (fetched_to[0]..arrived.len()).collect();
                fetched_to[0] = arrived.len();
                act(0, &new, sorting[0], &mut lefts[0], &mut marked, m, now);
            }
        }
        if !phone_runs {
            sorting[0] = false;
        }
        // The desk's report, every five minutes.
        if m % 5 == 0 {
            let claims = renew(&copies[1].dir, &KEY, DESK, &renewing(now, now, false, &["home"])).unwrap();
            sorting[1] = sorts_here(&claims, "home", DESK, now);
            let new: Vec<usize> = (fetched_to[1]..arrived.len()).collect();
            fetched_to[1] = arrived.len();
            act(1, &new, sorting[1], &mut lefts[1], &mut marked, m, now);
        }
        if m >= 0 && sorting[0] && sorting[1] {
            both.push(m);
        }
        for (i, copy) in copies.iter_mut().enumerate() {
            copy.history.push((m, std::fs::read(claim_file(&copy.dir, ids[i])).ok()));
        }
    }
    // The longest wait of a message before it was marked, among those marked.
    let longest = marked.iter().map(|(n, by)| by[0].1 - arrived[*n]).max().unwrap_or(0);
    // Each message arrived before the last hour is marked.
    for (n, at) in arrived.iter().enumerate().filter(|(_, at)| **at < 23 * 60) {
        assert!(marked.contains_key(&n), "delay {delay}, every {every}: message {n} of minute {at} never sorted");
    }
    let _ = std::fs::remove_dir_all(&base);
    (marked, both, longest)
}

/// A device's sort of what it fetched (`new`, messages by number): when it
/// sorts, what it left before too, each marked first, the mark the
/// server's: a message marked already is left alone; when it does not, kept.
fn act(device: usize, new: &[usize], sorts: bool, left: &mut Left, marked: &mut BTreeMap<usize, Vec<(&'static str, i64)>>, m: i64, now: i64) {
    let files: Vec<PathBuf> = new.iter().map(|n| PathBuf::from(n.to_string())).collect();
    if !sorts {
        left.keep("home", &files, now);
        return;
    }
    let mut all = left.take("home", now);
    all.extend(files);
    for file in all {
        let n: usize = file.to_string_lossy().parse().unwrap();
        let by = marked.entry(n).or_default();
        // The mark: set only by the first; another device finds it and leaves the message.
        if by.is_empty() {
            by.push((["phone", "desk"][device], m));
        }
    }
}

/// A day of a phone and a desk, sync apps 1, 10 and 25 minutes late, the
/// phone fetching every quarter of an hour by day and every hour at night:
/// every message is sorted, by one device; both sort at once only while the
/// phone comes back and its claim has not reached the desk yet, never
/// longer than the sync's delay and the desk's report; the desk sorts the
/// phone's mail only once the phone stopped renewing; a message waits for
/// its sorting at most a round of the phone, or, the phone gone, the hour
/// its claim lives, the sync's delay and the desk's report, what came since
/// the phone's last round included (`Left`).
#[test]
fn two_devices_never_sort_one_message_twice() {
    for delay in [1, 10, 25] {
        for every in [15, 60] {
            let (marked, both, longest) = a_day(delay, every, &format!("day-{delay}-{every}"));
            for (n, by) in &marked {
                assert_eq!(by.len(), 1, "message {n}: {by:?}");
            }
            // Both sorting: only from the phone's return until its claim reached the desk.
            assert!(both.iter().all(|m| (720..=720 + delay + 5).contains(m)), "delay {delay}, every {every}: both sorted at {both:?}");
            // The desk sorted the phone's mail only around the phone's absence.
            let by_desk: Vec<i64> = marked.values().filter(|by| by[0].0 == "desk").map(|by| by[0].1).collect();
            assert!(!by_desk.is_empty(), "the desk took over while the phone was off");
            assert!(by_desk.iter().all(|m| (600..=720 + delay + 5).contains(m)), "delay {delay}, every {every}: desk sorted at {by_desk:?}");
            let bound = (PHONE_ALIVE / 60) + every + delay + 5;
            assert!(longest <= bound, "delay {delay}, every {every}: a message waited {longest} minutes (bound {bound})");
            eprintln!("sync {delay} min late, the phone's rounds every {every} min: {} messages, each sorted once; both sorting {} minute(s); the longest wait {longest} min", marked.len(), both.len());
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
