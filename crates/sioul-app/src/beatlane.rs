// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! This process's beat lane (the sync redesign, phases 1 and 2;
//! `sioul_sync::beats` for the files, `sioul_core::beat` for the rules).
//!
//! - **A computer** beats every five minutes while Sioul runs, at one rhythm
//!   whether someone is at it or not, on a thread of its own (`start`), and
//!   reads the others' beats every minute.
//! - **A phone** beats at the background service's step whose next wake
//!   could come past its promise (`phone_step`, `beat::beat_due`), and asks
//!   its next step no later than its next beat.
//! - **An answer** (or a takeback) is beaten at once, in whichever process
//!   recorded it (`recorded`): only answers leave off the rhythm (§3.4).
//! - **Quit**: `closed` only from the window's close, after its final export,
//!   and only when no other process of Sioul runs here (`closing`).
//!
//! Its state lives in the process's handle (`hours::Hours`), never in
//! process-wide state (design §12). Phase 2's knowing runs in shadow (`shadow`): beside
//! today's rule, which still decides what is shown; their disagreements are
//! logged (`sioul-doubt-shadow:`), counts and reasons only.

use sioul_core::beat::{self, Carrier, Giving};
use sioul_sync::beats::{self, Place, Said};
use std::path::PathBuf;
use std::sync::Mutex;

/// The lane's state in this process (`hours::Hours::beats`).
#[derive(Default)]
pub(crate) struct Lane {
    run: Mutex<Run>,
}

#[derive(Default)]
struct Run {
    /// A start or a wake not followed by a beat yet: the next beat is the first since
    /// (`beats::Kept::since_seq`, « cannot reach » until the server acknowledged it).
    restarted: bool,
    /// This process wrote a beat already: its first is the first since its start.
    wrote: bool,
    /// A computer's beat thread started in this process.
    ticking: bool,
}

/// Where this device keeps its private sharing state.
fn share_dir() -> PathBuf {
    sioul_core::config::state_dir().join("share")
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// What this device's beat says now, with `state`; none while sharing is off.
fn said(state: &str) -> Option<(Said, PathBuf, [u8; 32])> {
    let (id, Some((folder, key))) = crate::share::vault()? else { return None };
    let phone = cfg!(target_os = "android");
    let said = Said {
        id,
        name: crate::devices::name(),
        form: crate::devicekind::kind().word().into(),
        state: state.into(),
        next_by: if phone { beat::PHONE_NEXT_BY } else { beat::COMPUTER_NEXT_BY },
        // Its answers travel only while it shares the health part, and that part is not held here.
        doses: crate::share::shares("health") && !crate::share::holds_doses(),
        // Who reminds is phase 3's: until then every device that runs says it can.
        reminds: true,
        active: crate::devices::active_now(),
    };
    Some((said, folder, key))
}

/// This device's beat written now with `state`, then sent where Sioul sends it
/// itself (one carrier per device, §3.3). The doses' record is read as it is
/// (written whole and renamed: never half a file). Never on the window's thread.
/// The `seq` written, and whether the server acknowledged it.
pub(crate) fn beat_now(state: &str, fresh: bool) -> Option<(i64, bool)> {
    let (said, folder, key) = said(state)?;
    let share = share_dir();
    let server = crate::share::beat_by_server(&folder);
    let place = if server { Place::Server } else { Place::Folder };
    let records = sioul_core::doses::DoseRecords::read(&sioul_core::doses::DoseRecords::default_path()).ok();
    let written = match beats::write(&share, &folder, &key, &said, records.as_ref(), place, fresh, now_ms()) {
        Ok(written) => written,
        Err(e) => {
            eprintln!("sioul: beat: {e}");
            return None;
        }
    };
    let acknowledged = server && send(&share, &key, &said.id);
    eprintln!("sioul-beat: seq={} state={} answers={} removed={} carrier={} sent={}", written.seq, said.state, written.answers, written.removed, if server { "server" } else { "folder" }, acknowledged);
    Some((written.seq, acknowledged))
}

/// The beat as it is now sent to the server: whether it acknowledged it.
fn send(share: &std::path::Path, key: &[u8; 32], id: &str) -> bool {
    let Some((login, base)) = crate::share::beat_login() else { return false };
    let sent = beats::send(share, key, &login, &base, id, jiff::Timestamp::now().as_second());
    if let Some(problem) = &sent.problem {
        eprintln!("sioul-beat: send seq={} stopped: {problem}", sent.seq);
    }
    sent.acknowledged
}

impl Lane {
    /// Beaten now, on this thread (never the window's): the first beat since
    /// this process started, or since a wake, says so (`beats::Kept::since_seq`).
    pub(crate) fn beat(&self, state: &str) {
        let fresh = {
            let run = self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            run.restarted || !run.wrote
        };
        if beat_now(state, fresh).is_some() {
            let mut run = self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            run.wrote = true;
            if fresh {
                run.restarted = false;
            }
        }
    }

    /// A start or a wake: the next beat is the first since, and goes at once.
    pub(crate) fn restarted(&self) {
        self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner).restarted = true;
    }

    /// Whether a beat is owed at once (a start or a wake not beaten yet).
    fn owed(&self) -> bool {
        let run = self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        run.restarted || !run.wrote
    }
}

/// The window started: this process said running, and its beat thread
/// begun. A computer beats at once, then every five minutes, and reads the
/// others every minute; a phone's window reads them every minute while in
/// front, its background service's steps beating.
pub(crate) fn start(hours: &crate::hours::Hours) {
    let share = share_dir();
    if let Err(e) = beats::enter(&share) {
        eprintln!("sioul: beat: {e}");
    }
    hours.beats().restarted();
    {
        let mut run = hours.beats().run.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if run.ticking {
            return;
        }
        run.ticking = true;
    }
    let hours = hours.clone();
    let phone = cfg!(target_os = "android");
    crate::spawn_named("beat", move || {
        let mut last: Option<i64> = None;
        loop {
            let now = jiff::Timestamp::now().as_second();
            // A computer beats; a phone's background steps do, its window reads while in front (§2.2).
            if !phone {
                // Asleep or frozen past a beat: a wake, which counts anew.
                if last.is_some_and(|at| now - at > beat::COMPUTER_NEXT_BY) {
                    hours.beats().restarted();
                }
                let due = beats::kept(&share_dir()).at;
                // The next look comes a minute on: a beat now when that one would be past the five minutes.
                if beat::beat_due((due > 0).then_some(due), now, beat::COMPUTER_EVERY, 60) || hours.beats().owed() {
                    hours.beats().beat(beat::ON);
                }
            }
            if !phone || crate::share::window_shown() {
                read_others();
            }
            last = Some(now);
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

/// A phone's background step: its beat when its next wake could come past its
/// promise, then the others read. The seconds until its beat is due, for its
/// next step's alarm (the earlier of its next step and its next beat, §2.2).
pub(crate) fn phone_step(hours: &crate::hours::Hours) -> i64 {
    let share = share_dir();
    let _ = beats::enter(&share);
    let now = jiff::Timestamp::now().as_second();
    let last = beats::kept(&share).at;
    if beat::beat_due((last > 0).then_some(last), now, beat::PHONE_EVERY, beat::DOZE_FLOOR) || hours.beats().owed() {
        hours.beats().beat(beat::ON);
    }
    read_others();
    let last = beats::kept(&share).at;
    (last + beat::PHONE_EVERY - now).max(60)
}

/// Something of the doses recorded here (an answer, a takeback, a choice):
/// beaten at once, on a thread of its own, in whichever process recorded it
/// (§3.4). A process ended before it goes: the next beat, in any process,
/// is built from the record (§3.2).
pub(crate) fn recorded() {
    crate::spawn_named("beat", || {
        beat_now(beat::ON, false);
    });
}

/// The window's close, after its final export (`share::closing`): `closed`
/// only when no other process of Sioul runs here (the phone's background
/// service, `sioul mcp`, the command line), which go on beating `on`. A phone
/// never says `closed` (§2.2): its silence is the honest signal.
pub(crate) fn closing() {
    let share = share_dir();
    if !cfg!(target_os = "android") && !beats::others_running(&share) {
        beat_now(beat::CLOSED, false);
    }
    beats::leave(&share);
}

/// The others' beats read now: the folder, and the server's listing where
/// Sioul reads the server itself, each with its age there (§4.2). A read
/// completes when the server's listing came, or, where a sync app alone
/// carries the folder, when the folder was read; where the server's listing
/// failed, the desktop client bringing a newer beat proves the read (R-9).
fn read_others() {
    let Some((id, Some((folder, key)))) = crate::share::vault() else { return };
    let share = share_dir();
    let held = beats::heard_now(&share);
    let seen = beats::clock_now().now;
    let folder_copies = beats::read_folder(&folder, &key);
    let server = crate::share::beat_by_server(&folder);
    let mut proof = (!server).then_some(beat::Proof::Read);
    let mut listed = Vec::new();
    if server && let Some((login, base)) = crate::share::beat_login() {
        match beats::list(&login, &base, &key, &held.peers, &seen) {
            Ok(beats) => {
                listed = beats;
                proof = Some(beat::Proof::Read);
            }
            Err(e) => eprintln!("sioul-beat: listing stopped: {e}"),
        }
    }
    if proof.is_none() {
        // The client brought a beat newer than the one held: this computer's own, or another's.
        let newer = folder_copies.iter().any(|b| held.peers.get(&b.id).is_some_and(|h| b.seq > h.beat.seq) || (b.id == id && b.seq > beats::kept(&share).read_back));
        proof = newer.then_some(beat::Proof::Client);
    }
    // Reading the server, a folder's copy older than the one held is the desktop client
    // behind it, never the device going back: left out. Then one beat per device, the newest,
    // the server's on a tie (its age known there).
    let folder_copies = folder_copies.into_iter().filter(|b| !server || held.peers.get(&b.id).is_none_or(|h| !matches!(beat::take(Some(&h.beat), b), beat::Take::Ignored { .. })));
    let mut newest: std::collections::BTreeMap<String, (sioul_core::beat::Beat, Option<sioul_core::beat::ServerAge>)> = std::collections::BTreeMap::new();
    for (b, age) in listed.into_iter().chain(folder_copies.map(|b| (b, None))) {
        if newest.get(&b.id).is_none_or(|(h, _)| (b.seq, b.at) > (h.seq, h.at)) {
            newest.insert(b.id.clone(), (b, age));
        }
    }
    let read: Vec<(sioul_core::beat::Beat, Option<sioul_core::beat::ServerAge>)> = newest.into_values().collect();
    let stamps: Vec<sioul_core::beat::Beat> = read.iter().map(|(b, _)| b.clone()).collect();
    if let Err(e) = beats::note_read(&share, &id, read, &seen, proof) {
        eprintln!("sioul: beat: {e}");
    }
    let _ = beats::learn_stamps(&share, &stamps);
}

/// What this device says on its dose lines (§4.5), read once for a list:
/// how its beat travels, what the server acknowledged, and whether this run
/// still waits for its first acknowledgement (« cannot reach »).
pub(crate) struct GivingNow {
    carrier: Carrier,
    kept: beats::Kept,
    unacknowledged: bool,
    now: i64,
}

/// What this device says on its dose lines now; none while sharing is off.
pub(crate) fn giving_now() -> Option<GivingNow> {
    let (_, Some((folder, _))) = crate::share::vault()? else { return None };
    let kept = beats::kept(&share_dir());
    let carrier = if crate::share::beat_by_server(&folder) { Carrier::Server } else { Carrier::Folder(String::new()) };
    let unacknowledged = kept.since_seq > 0 && kept.sent_seq < kept.since_seq;
    Some(GivingNow { carrier, kept, unacknowledged, now: jiff::Timestamp::now().as_second() })
}

impl GivingNow {
    /// The words on a dose's line: of an answer given here, captured at
    /// `noted` (« not sent yet », « handed to the sync app »); with none, « cannot reach »
    /// while it holds. "" for none.
    pub(crate) fn words(&self, key: &str, noted: Option<i64>) -> String {
        let next_by = if cfg!(target_os = "android") { beat::PHONE_NEXT_BY } else { beat::COMPUTER_NEXT_BY };
        let answer = noted.map(|noted| (noted, self.kept.first_seq.get(&beats::answer_mark(key, noted)).copied()));
        let tr = crate::backend::tr();
        match beat::giving(&self.carrier, self.now, self.unacknowledged && noted.is_none(), answer, self.kept.sent_seq, next_by) {
            Some(Giving::NotSent) => tr.text("dose-not-sent", None),
            Some(Giving::HandedTo(_)) => tr.text("dose-handed-to", None),
            Some(Giving::CannotReach) if cfg!(target_os = "android") => tr.text("dose-cannot-reach-phone", None),
            Some(Giving::CannotReach) => tr.text("dose-cannot-reach-computer", None),
            None => String::new(),
        }
    }
}

/// What the beats tell of the others, read once with what is known today
/// (`health::know`), for the shadow (phase 2).
#[derive(Default)]
pub(crate) struct Shadow {
    file: beats::HeardFile,
    clock: beat::Clock,
    looking: bool,
    next_by: i64,
}

/// The beats as heard now; none while sharing is off.
pub(crate) fn shadow_now() -> Option<Shadow> {
    crate::share::vault()?.1?;
    let phone = cfg!(target_os = "android");
    Some(Shadow { file: beats::heard_now(&share_dir()), clock: beats::clock_now(), looking: !phone || crate::share::window_shown(), next_by: if phone { beat::PHONE_NEXT_BY } else { beat::COMPUTER_NEXT_BY } })
}

/// The new rule (`beat::knowing`), worked out beside today's (`old`) for a
/// dose due at `due` (waiting for `waking`): the devices with beats by their
/// beats, the others (`peers` without a beat) by today's rule. Logged when
/// the two disagree on whether the dose is known not taken, a line per
/// reason of the new rule (`beat::reason_lines`: no dose, no name), once a
/// reading per surface (`logged`). What is shown stays today's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn shadow(surface: &str, shadow: Option<&Shadow>, old: &[sioul_core::health::Doubt], peers: &[sioul_core::health::Peer], record_lost: Option<i64>, due: i64, waking: i64, at: i64, logged: &Mutex<std::collections::BTreeSet<String>>) {
    let Some(shadow) = shadow else { return };
    let now = shadow.clock.now.wall;
    // Only what is said now, as the beats were read: never a moment laid out ahead.
    if (now - jiff::Timestamp::now().as_second()).abs() > 180 || (at - now).abs() > 180 {
        return;
    }
    let reasons = knowing_of(shadow, peers, record_lost, due, waking);
    if reasons.is_empty() == old.is_empty() {
        return;
    }
    let mut logged = logged.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let old_words: Vec<String> = sioul_core::health::doubt_lines(old, peers, now);
    let new_words = beat::reason_lines(&reasons, now);
    let line = format!("{surface} old=[{}] new=[{}]", old_words.join("; "), new_words.join("; "));
    if logged.insert(format!("shadow {line}")) {
        eprintln!("sioul-doubt-shadow: {line}");
    }
}

/// The new rule's reasons for a dose, from the beats held and today's peers.
pub(crate) fn knowing_of(shadow: &Shadow, peers: &[sioul_core::health::Peer], record_lost: Option<i64>, due: i64, waking: i64) -> Vec<beat::Reason> {
    let mut heard: Vec<beat::Heard> = Vec::new();
    for h in shadow.file.peers.values() {
        let mut h = h.clone();
        // Your marks, as today's rule keeps them: off, forgotten (a beat with a higher seq clears « off » there too).
        if let Some(peer) = peers.iter().find(|p| p.id == h.id) {
            h.off = peer.off;
            h.forgotten = peer.forgotten;
            h.left = peer.said.as_ref().is_some_and(|s| s.left);
        }
        heard.push(h);
    }
    let legacy: Vec<sioul_core::health::Peer> = peers.iter().filter(|p| !shadow.file.peers.contains_key(&p.id)).cloned().collect();
    let own = beat::OwnReading { read_at: shadow.file.read_at.clone(), proof: shadow.file.proof, looking_since: None, looking: shadow.looking, next_by: shadow.next_by };
    beat::knowing(&shadow.clock, &own, record_lost, due, waking, &heard, &legacy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A start or a wake makes the next beat the first since (« cannot reach » counts from it), once.
    #[test]
    fn a_start_owes_a_first_beat_once() {
        let lane = Lane::default();
        assert!(lane.owed(), "a process just started");
        lane.run.lock().unwrap().wrote = true;
        assert!(!lane.owed());
        lane.restarted();
        assert!(lane.owed(), "a wake counts anew");
    }

    /// « Cannot reach » from the first beat since a start until the server acknowledged it; never where a sync app
    /// alone carries the folder (« sent » cannot be known there).
    #[test]
    fn cannot_reach_holds_until_the_first_beat_since_is_acknowledged() {
        let kept = |since_seq, sent_seq| beats::Kept { since_seq, sent_seq, ..beats::Kept::default() };
        let giving = |carrier: Carrier, kept: beats::Kept| GivingNow { unacknowledged: kept.since_seq > 0 && kept.sent_seq < kept.since_seq, carrier, kept, now: 1_800_000_000 };
        assert!(!giving(Carrier::Server, kept(41, 40)).words("", None).is_empty());
        assert!(giving(Carrier::Server, kept(41, 41)).words("", None).is_empty());
        assert!(giving(Carrier::Folder(String::new()), kept(41, 0)).words("", None).is_empty());
        // An answer given here more than a minute ago, its first beat not acknowledged: « not sent yet ».
        let mut held = kept(10, 11);
        held.first_seq.insert(beats::answer_mark("levo@1", 1_800_000_000 - 120), 12);
        assert!(!giving(Carrier::Server, held.clone()).words("levo@1", Some(1_800_000_000 - 120)).is_empty());
        held.sent_seq = 12;
        assert!(giving(Carrier::Server, held).words("levo@1", Some(1_800_000_000 - 120)).is_empty());
    }

    /// No new static in the lane (design §12, the rule of 6 December): its state is a field of the handle.
    #[test]
    fn the_lane_keeps_no_static() {
        let source = include_str!("beatlane.rs").split("#[cfg(test)]").next().unwrap();
        let code: Vec<&str> = source.lines().map(str::trim_start).filter(|l| !l.starts_with("//")).collect();
        assert!(!code.iter().any(|l| l.starts_with("static ") || l.contains(" static ")), "a field of the handle, never a static");
        let hours = include_str!("hours.rs");
        assert!(hours.contains("beats: crate::beatlane::Lane"), "kept in the process's handle");
    }

    /// Only an answer, a takeback or a choice is beaten off the rhythm (§3.4, P7): the doses' records' writer
    /// asks it, nothing else does.
    #[test]
    fn only_answers_beat_off_the_rhythm() {
        let health = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let change = health.split("fn change_records(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(change.contains("crate::beatlane::recorded()"), "{change}");
        assert_eq!(health.matches("beatlane::recorded()").count(), 1, "one caller: the doses' records' writer");
        for other in [include_str!("share.rs"), include_str!("steps.rs"), include_str!("devices.rs"), include_str!("lib.rs")] {
            assert!(!other.contains("beatlane::recorded()"));
        }
    }
}
