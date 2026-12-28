// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each device's beat on the disk and on the server (the sync redesign,
//! phases 1 and 2; the beat itself is `sioul_core::beat`).
//!
//! - **Written** under this device's beat lock (`share/beat.toml`, shared by
//!   its processes: the window, a phone's background service, `sioul mcp`,
//!   the command line), in one hold: its `seq` allocated, the doses' answers
//!   stamped, the beat built, sealed and written whole beside its place, then
//!   renamed over it (`write`).
//! - **Sealed** with the folder's key, bound to « beat » and the device's id,
//!   and padded in two steps: its content to a fixed length (a multiple of
//!   `sioul_core::beat::CONTENT`), so that its size says nothing of the
//!   answers, then `share::pad_for`'s climbing suffix, so that its size still
//!   changes at every write (a sync app such as eDrive tells a change by its
//!   size alone).
//! - **One carrier per device** (§3.3): where Sioul talks to the server
//!   itself, the beat is kept privately (`share/beat.out`) and sent by Sioul
//!   (`send`), never written into the synced folder, which the desktop client
//!   only downloads; elsewhere it is written into the folder only
//!   (`beats/<id>.beat`), for the sync app to carry.
//! - **Read** from the folder (`read_folder`) and from the server's listing
//!   (`list`), what each other device last said kept in `share/heard.json`
//!   (`note_read`), with the server's age of the bytes read.
//!
//! An older Sioul never reads `beats/`: its folder code reads only the names
//! it knows (`devices::all`, `share::rounds`, `remote::kind_of`).

use crate::SyncError;
use crate::dav::{self, DAV};
use crate::remote::{Limits, Login, Server};
use serde::{Deserialize, Serialize};
use sioul_core::beat::{self, Beat, Clock, Heard, Mark, Moment, Proof, Removal, ServerAge};
use sioul_core::doses::DoseRecords;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The beats' folder in the sharing folder, and on the server.
pub const DIR: &str = "beats";
/// The beat's name in a device's entry (`devices::Entry::reads`): 1, it writes
/// beats; 2, it knows from them; 3, it reminds by them (design §6.1).
pub const READS: &str = "beat";
/// What this build says there: it writes beats. Its knowing from them runs in
/// shadow, and says 2 only once it decides what is shown.
pub const WRITES: u32 = 1;
/// This device's beat lock and what it keeps between beats (`Kept`), in `<state>/share/`.
const KEPT: &str = "beat.toml";
/// This device's sealed beat, where Sioul sends it to the server itself.
const OUT: &str = "beat.out";
/// Each answer's stamp, private to this device (§4.4).
const STAMPS: &str = "dose-stamps.toml";
/// The device's one clock for stamps, shared by its processes.
const CLOCK: &str = "clock.toml";
/// What this device holds of the others.
const HEARD: &str = "heard.json";
/// One file per running process of Sioul here, by its id (`enter`).
const PIDS: &str = "beat-pids";

/// A beat's file in the folder.
pub fn file_of(folder: &Path, id: &str) -> PathBuf {
    folder.join(DIR).join(format!("{id}.beat"))
}

fn bound(id: &str) -> String {
    format!("beat\u{1f}{id}")
}

/// What this device keeps between its beats, never shared (`share/beat.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The last beat's `seq`, and when it was written (Unix seconds, this device's clock).
    #[serde(default)]
    pub seq: i64,
    #[serde(default)]
    pub at: i64,
    /// The `seq` of the newest bytes the server acknowledged (2xx, or found there newer).
    #[serde(default)]
    pub sent_seq: i64,
    /// The first beat since this device's last start, wake or boot: until the
    /// server acknowledged it, its dose lines say it cannot reach the others.
    #[serde(default)]
    pub since_seq: i64,
    /// When the server last acknowledged one (Unix seconds).
    #[serde(default)]
    pub sent_at: i64,
    /// The last `PUT`'s ETag, for the next one's `If-Match`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub etag: String,
    /// This device's own beat as last read back from the server or the folder (`seq`).
    #[serde(default)]
    pub read_back: i64,
    /// The first `seq` that held each of this device's answers, by `answer_mark`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub first_seq: BTreeMap<String, i64>,
}

/// An answer's mark among this device's own: its dose and when it was captured.
pub fn answer_mark(key: &str, noted: i64) -> String {
    format!("{key}\u{1f}{noted}")
}

/// What this device keeps between beats, as written; a new one when none reads.
pub fn kept(share: &Path) -> Kept {
    crate::files::read_to_string(share.join(KEPT)).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
}

fn save_kept(share: &Path, kept: &Kept) -> Result<(), String> {
    let text = toml::to_string(kept).map_err(|e| e.to_string())?;
    crate::share::write_atomically(&share.join(KEPT), format!("# This device's beat, between beats (docs/database.md, \"Beats\"); never shared.\n{text}").as_bytes())
}

/// What a beat says of the device, as its writer gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub id: String,
    pub name: String,
    pub form: String,
    /// `beat::ON`; `CLOSED` from the quit handler alone, `ASLEEP` from the suspend handler alone.
    pub state: String,
    pub next_by: i64,
    pub doses: bool,
    pub reminds: bool,
    pub active: Option<bool>,
}

/// Where this device's beat goes (§3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Sioul sends it to the server itself (`send`): kept privately, never in the synced folder.
    Server,
    /// A sync app alone carries the folder: written there.
    Folder,
}

/// A beat written: its `seq`, and how many answers it carries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    pub seq: i64,
    pub answers: usize,
    pub removed: usize,
}

/// This device's beat written (§3.2), under its lock, in one hold: `seq`
/// allocated (`beat::next_seq`), the answers of `records` (copied by the
/// caller under the doses' own lock) stamped, the beat built, sealed and
/// written whole beside its place, then renamed over it. No answer while it
/// does not share its doses. `records` none: the doses' record does not read
/// here; the answers last stamped are said again, and nothing is taken out.
/// `fresh`: the first beat since a start, a wake or a boot (`Kept::since_seq`).
pub fn write(share: &Path, folder: &Path, key: &[u8; 32], said: &Said, records: Option<&DoseRecords>, place: Place, fresh: bool, now_ms: i64) -> Result<Written, String> {
    sioul_core::filelock::with_lock(&share.join(KEPT), || {
        let mut kept = kept(share);
        let target = match place {
            Place::Server => share.join(OUT),
            Place::Folder => file_of(folder, &said.id),
        };
        // Its own beat as the folder holds it, past any this device forgot (a restore, a downgrade).
        let there = read_one(&file_of(folder, &said.id), key, &said.id).map(|b| b.seq);
        let read_back = there.into_iter().chain((kept.read_back > 0).then_some(kept.read_back)).max();
        let seq = beat::next_seq(kept.seq, read_back, now_ms);
        let now = now_ms.div_euclid(1000);
        let (answer, removed) = if said.doses { stamped(share, &said.id, records, now, now_ms)? } else { (Vec::new(), Vec::new()) };
        let beat = Beat {
            v: beat::V,
            id: said.id.clone(),
            seq,
            at: now,
            next_by: said.next_by,
            state: said.state.clone(),
            doses: said.doses,
            reminds: said.reminds,
            active: said.active,
            name: said.name.clone(),
            form: said.form.clone(),
            answer,
            removed,
            ..Beat::default()
        };
        let bytes = sealed(key, &beat, &target)?;
        crate::share::write_atomically(&target, &bytes)?;
        for mark in beat.answer.iter().filter(|m| m.device == said.id) {
            kept.first_seq.entry(answer_mark(&mark.key, mark.noted)).or_insert(seq);
        }
        kept.first_seq.retain(|k, _| beat.answer.iter().any(|m| answer_mark(&m.key, m.noted) == *k));
        kept.seq = seq;
        kept.at = now;
        if fresh {
            kept.since_seq = seq;
        }
        save_kept(share, &kept)?;
        Ok(Written { seq, answers: beat.answer.len(), removed: beat.removed.len() })
    })
}

/// A beat sealed for `target`: its content padded to a multiple of
/// `beat::CONTENT`, then a climbing pad that changes its size from the copy
/// there now (`share::pad_for`).
fn sealed(key: &[u8; 32], beat: &Beat, target: &Path) -> Result<Vec<u8>, String> {
    let json = serde_json::to_string(beat).map_err(|e| e.to_string())?;
    let body = json.strip_suffix('}').ok_or("beat: not an object")?;
    let sep = if body.ends_with('{') { "" } else { "," };
    let plain = |fill: usize, pad: usize| format!("{body}{sep}\"fill\":\"{}\",\"pad\":\"{}\"}}", ".".repeat(fill), ".".repeat(pad));
    let base = plain(0, 0).len();
    let fill = base.div_ceil(beat::CONTENT).max(1) * beat::CONTENT - base;
    let seal = |pad: usize| crate::share::seal(key, &bound(&beat.id), plain(fill, pad).as_bytes());
    let pad = crate::share::pad_for(target, |pad| seal(pad).len() as u64);
    Ok(seal(pad).into_bytes())
}

/// A beat read from its sealed text, bound to `id`; none when it does not
/// open (another key, damaged, half there) or names another device. Its
/// padding left out.
pub fn opened(key: &[u8; 32], id: &str, text: &str) -> Option<Beat> {
    let plain = crate::share::open(key, &bound(id), text.trim())?;
    let mut beat: Beat = serde_json::from_slice(&plain).ok()?;
    beat.rest.remove("fill");
    beat.rest.remove("pad");
    (beat.id == id).then_some(beat)
}

/// One beat's file, read.
pub fn read_one(path: &Path, key: &[u8; 32], id: &str) -> Option<Beat> {
    crate::share::read_small(path).and_then(|text| opened(key, id, &text))
}

/// Every beat the folder holds that reads: files of other names (a sync
/// app's conflicted copies, half-written ones) are not read.
pub fn read_folder(folder: &Path, key: &[u8; 32]) -> Vec<Beat> {
    let listing = crate::files::read_dir(folder.join(DIR)).into_iter().flatten().filter_map(Result::ok);
    let ids: Vec<String> = listing.filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".beat")).map(str::to_string)).filter(|id| crate::remote::is_id(id)).collect();
    let mut beats: Vec<Beat> = ids.iter().filter_map(|id| read_one(&file_of(folder, id), key, id)).collect();
    beats.sort_by(|a, b| a.id.cmp(&b.id));
    beats
}

// ---------------------------------------------------------------- stamps

/// An answer seen at the last beat, with its stamp (0: another device's, its stamp not known here).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    key: String,
    device: String,
    state: String,
    #[serde(default)]
    at: i64,
    #[serde(default)]
    noted: i64,
    #[serde(default)]
    stamp: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    kind: String,
}

/// An answer this device saw go, named, and when it went (Unix seconds): kept two days.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Gone {
    key: String,
    device: String,
    #[serde(default)]
    stamp: i64,
    #[serde(default)]
    noted: i64,
    #[serde(default)]
    gone: i64,
}

/// `share/dose-stamps.toml`: never in the shared doses' file until every
/// device reads stamps (`all_read("dose_stamps", 1)`), so that an older
/// Sioul saving that file has nothing to strip (§4.4, R-3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stamps {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    seen: Vec<Seen>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gone: Vec<Gone>,
}

/// The device's one clock for stamps, shared by its processes under its own
/// lock: past the last one given and never below the wall clock (Unix
/// milliseconds), so that two processes never give one device two orders,
/// and two answers never one stamp.
pub fn stamp(share: &Path, now_ms: i64) -> Result<i64, String> {
    let path = share.join(CLOCK);
    sioul_core::filelock::with_lock(&path, || {
        let last: i64 = crate::files::read_to_string(&path).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("last = ")).and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        let next = (last + 1).max(now_ms);
        crate::share::write_atomically(&path, format!("# This device's one clock for the doses' stamps; never shared.\nlast = {next}\n").as_bytes())?;
        Ok(next)
    })
}

/// The answers a beat carries and the removals it names (§4.4), the
/// private stamps brought up to date: each of this device's answers keeps
/// the stamp drawn when it was first seen (at capture: a beat is written at
/// once on an answer), a new answer gets a new one; an answer seen before
/// and gone now, its dose's record still here (taken back, a choice made,
/// here or applied from another device), is named as removed. A record that
/// does not read changes nothing. Both kept two days (`beat::KEPT`).
fn stamped(share: &Path, own: &str, records: Option<&DoseRecords>, now: i64, now_ms: i64) -> Result<(Vec<Mark>, Vec<Removal>), String> {
    let path = share.join(STAMPS);
    let mut stamps: Stamps = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    let oldest = now - beat::KEPT;
    if let Some(records) = records {
        let mut current = Vec::new();
        for (key, record) in &records.dose {
            let due = if record.due > 0 { record.due } else { key.rsplit_once('@').and_then(|(_, d)| d.parse().ok()).unwrap_or(0) };
            if due < oldest {
                continue;
            }
            for (device, answer) in &record.answer {
                let known = stamps.seen.iter().find(|s| s.key == *key && s.device == *device && s.noted == answer.noted && s.state == answer.state).map_or(0, |s| s.stamp);
                let stamp = if known == 0 && device == own { stamp(share, now_ms)? } else { known };
                current.push(Seen { key: key.clone(), device: device.clone(), state: answer.state.clone(), at: answer.at, noted: answer.noted, stamp, name: answer.name.clone(), kind: answer.kind.clone() });
            }
        }
        for seen in &stamps.seen {
            let still = current.iter().any(|c| c.key == seen.key && c.device == seen.device && c.noted == seen.noted && c.state == seen.state);
            let named = stamps.gone.iter().any(|g| g.key == seen.key && g.device == seen.device && g.noted == seen.noted);
            if !still && !named && records.dose.contains_key(&seen.key) {
                stamps.gone.push(Gone { key: seen.key.clone(), device: seen.device.clone(), stamp: seen.stamp, noted: seen.noted, gone: now });
            }
        }
        stamps.seen = current;
    }
    stamps.gone.retain(|g| g.gone >= oldest && g.gone <= now + 3600);
    save_stamps(&path, &stamps)?;
    let marks = stamps.seen.iter().filter(|s| s.device == own).map(|s| Mark { key: s.key.clone(), device: s.device.clone(), state: s.state.clone(), at: s.at, noted: s.noted, stamp: s.stamp, name: s.name.clone(), kind: s.kind.clone() }).collect();
    let removed = stamps.gone.iter().map(|g| Removal { key: g.key.clone(), device: g.device.clone(), stamp: g.stamp, noted: g.noted }).collect();
    Ok((marks, removed))
}

/// The stamps of other devices' answers, learned from their beats, so that
/// this device names them by stamp when it takes them out (§4.4). Under the
/// beat lock, as `write`.
pub fn learn_stamps(share: &Path, beats: &[Beat]) -> Result<(), String> {
    sioul_core::filelock::with_lock(&share.join(KEPT), || {
        let path = share.join(STAMPS);
        let mut stamps: Stamps = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        let mut changed = false;
        for seen in stamps.seen.iter_mut().filter(|s| s.stamp == 0) {
            if let Some(mark) = beats.iter().filter(|b| b.id == seen.device && b.doses).flat_map(|b| b.answer.iter()).find(|m| m.key == seen.key && m.device == seen.device && m.noted == seen.noted && m.state == seen.state) {
                seen.stamp = mark.stamp;
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        save_stamps(&path, &stamps)
    })
}

/// Answers taken out here that the records do not hold (seen in other
/// devices' beats, a takeback or a choice made on what they showed), named
/// in the next beats (§4.4): under the beat lock, as `write`; each once.
pub fn name_removed(share: &Path, removed: &[Removal], now: i64) -> Result<(), String> {
    if removed.is_empty() {
        return Ok(());
    }
    sioul_core::filelock::with_lock(&share.join(KEPT), || {
        let path = share.join(STAMPS);
        let mut stamps: Stamps = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        for r in removed {
            if !stamps.gone.iter().any(|g| g.key == r.key && g.device == r.device && g.noted == r.noted) {
                stamps.gone.push(Gone { key: r.key.clone(), device: r.device.clone(), stamp: r.stamp, noted: r.noted, gone: now });
            }
        }
        save_stamps(&path, &stamps)
    })
}

fn save_stamps(path: &Path, stamps: &Stamps) -> Result<(), String> {
    let text = toml::to_string(stamps).map_err(|e| e.to_string())?;
    crate::share::write_atomically(path, format!("# Each dose answer's stamp, private to this device (docs/database.md, \"Beats\"); never shared.\n{text}").as_bytes())
}

// ---------------------------------------------------------------- the server

/// What a beat's sending came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sent {
    /// The `seq` of the bytes sent; 0 when none were there to send.
    pub seq: i64,
    /// The server acknowledged them, or holds a newer beat of this device.
    pub acknowledged: bool,
    /// Why not, in a code ("network", "412", "PUT: 507"…); none when it went.
    pub problem: Option<String>,
}

/// A beat's requests: each cut at `beat::SEND_WITHIN` seconds, a step's whole
/// at twice that; a `PUT` that takes longer is left for the next beat.
fn limits() -> Limits {
    let within = Duration::from_secs(beat::SEND_WITHIN);
    Limits { wait: within, small: within, large: within, pull: within * 2, ..crate::remote::LIMITS }
}

/// This device's beat as it is now, sent to the server's folder (`base`, an
/// address ending with "/") by Sioul itself (§3.2): over the last copy it
/// sent (`If-Match` its ETag; `If-None-Match: *` when none is known), its
/// `beats/` made there when missing (inside the folder the person chose).
/// A `412` (the copy there is not the one last sent): that copy read, and
/// sent over when it is older. `sent_seq` only from the server's own word:
/// a 2xx for these bytes, or a copy there as new.
pub fn send(share: &Path, key: &[u8; 32], login: &Login, base: &str, id: &str, now: i64) -> Sent {
    let server = match Server::new(login, limits()) {
        Ok(server) => server,
        Err(e) => return Sent { problem: Some(code(&e)), ..Sent::default() },
    };
    send_with(&server, share, key, base, id, now)
}

fn code(e: &SyncError) -> String {
    match e {
        SyncError::NoPassword => "no-password".into(),
        SyncError::Login(_) | SyncError::AppPassword(..) => "login".into(),
        SyncError::Wait { .. } => "waiting".into(),
        SyncError::Server(said) => said.clone(),
        _ => "network".into(),
    }
}

fn send_with(server: &Server, share: &Path, key: &[u8; 32], base: &str, id: &str, now: i64) -> Sent {
    // The bytes as they are at send time, never a copy kept in a queue, and the last ETag: copied out under the lock.
    let copied: Result<(String, String), String> = sioul_core::filelock::with_lock(&share.join(KEPT), || {
        let text = crate::files::read_to_string(share.join(OUT)).map_err(|e| e.to_string())?;
        Ok((text, kept(share).etag))
    });
    let Ok((text, etag)) = copied else { return Sent::default() };
    let Some(seq) = opened(key, id, &text).map(|b| b.seq) else { return Sent { problem: Some("unreadable".into()), ..Sent::default() } };
    let url = format!("{base}{DIR}/{id}.beat");
    let body = text.into_bytes();
    let put = |seen: Option<&str>| server.put(&url, body.clone(), seen);
    let mut answer = put((!etag.is_empty()).then_some(etag.as_str()));
    // Its folder not there yet: made inside the sharing's folder, then sent as new.
    if matches!(answer, Ok((404 | 409, _))) {
        let _ = server.mkcol(&format!("{base}{DIR}/"));
        answer = put(None);
    }
    // The copy there is not the one last sent: read it, and send over it only when it is older.
    let mut newer_there = None;
    if matches!(answer, Ok((412, _))) {
        match server.small(&url) {
            Ok(Some((bytes, there_etag))) => {
                let there = String::from_utf8(bytes).ok().and_then(|t| opened(key, id, &t)).map(|b| b.seq);
                match there {
                    Some(there) if there >= seq => newer_there = Some((there, there_etag.unwrap_or_default())),
                    _ => answer = put(there_etag.as_deref()),
                }
            }
            Ok(None) => answer = put(None),
            Err(e) => answer = Err(e),
        }
    }
    let (acknowledged, problem, new_etag, acked_seq) = match (&answer, newer_there) {
        (_, Some((there, there_etag))) => (true, None, there_etag, there),
        (Ok((status, etag)), None) if (200..300).contains(status) => (true, None, etag.clone().unwrap_or_default(), seq),
        (Ok((status, _)), None) => (false, Some(format!("PUT: {status}")), String::new(), 0),
        (Err(e), None) => (false, Some(code(e)), String::new(), 0),
    };
    if acknowledged {
        let _: Result<(), String> = sioul_core::filelock::with_lock(&share.join(KEPT), || {
            let mut kept = kept(share);
            kept.sent_seq = kept.sent_seq.max(acked_seq);
            kept.read_back = kept.read_back.max(acked_seq);
            kept.sent_at = now;
            kept.etag = new_etag;
            save_kept(share, &kept)
        });
    }
    Sent { seq, acknowledged, problem }
}

const LIST: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getetag/><d:getlastmodified/></d:prop></d:propfind>"#;

/// The beats the server's folder holds (`base`, an address ending with "/"),
/// read with one listing (`PROPFIND Depth 1`): each with its age on the
/// server's clock (its `Date` less the beat's `getlastmodified`), tied to the
/// ETag of the bytes read (§4.2, R-7). A beat whose ETag is the one held
/// here (`held`) is not fetched again; one whose bytes came under another
/// ETag than listed is aged by the folder's rule (no server age). Its folder
/// not there yet: none. This device's own included (its `seq` read back).
pub fn list(login: &Login, base: &str, key: &[u8; 32], held: &BTreeMap<String, Heard>, seen: &Moment) -> Result<Vec<(Beat, Option<ServerAge>)>, String> {
    let server = Server::new(login, limits()).map_err(|e| code(&e))?;
    list_with(&server, base, key, held, seen)
}

fn list_with(server: &Server, base: &str, key: &[u8; 32], held: &BTreeMap<String, Heard>, seen: &Moment) -> Result<Vec<(Beat, Option<ServerAge>)>, String> {
    let url = format!("{base}{DIR}/");
    let mut response = server.request(false, "PROPFIND", &url, &[("Depth", "1"), ("Content-Type", "application/xml; charset=utf-8")], LIST.as_bytes().to_vec()).map_err(|e| code(&e))?;
    match response.status().as_u16() {
        207 => {}
        404 => return Ok(Vec::new()),
        status => return Err(format!("PROPFIND: {status}")),
    }
    let date = response.headers().get("Date").and_then(|v| v.to_str().ok()).and_then(http_date);
    let body = response.body_mut().with_config().limit(1 << 20).read_to_string().map_err(|e| SyncError::Network(e.to_string())).map_err(|e| code(&e))?;
    let (responses, _) = dav::multistatus(&body).map_err(|e| code(&e))?;
    let mut out = Vec::new();
    for r in responses.iter().filter(|r| !r.is(DAV, "collection")) {
        let address = dav::absolute(&url, &r.href);
        let Some(id) = address.rsplit('/').next().and_then(|n| n.strip_suffix(".beat")).filter(|id| crate::remote::is_id(id)).map(str::to_string) else { continue };
        let etag = r.text(DAV, "getetag").unwrap_or_default();
        let modified = r.text(DAV, "getlastmodified").and_then(|t| http_date(&t));
        let age = date.zip(modified).map(|(date, modified)| date - modified);
        let server_age = |etag: &str| age.filter(|_| !etag.is_empty()).map(|age| ServerAge { etag: etag.to_string(), age: age.max(0), read: seen.clone() });
        // The bytes held here came under this ETag: not fetched again, aged anew.
        if let Some(h) = held.get(&id).filter(|h| !etag.is_empty() && h.server.as_ref().is_some_and(|s| s.etag == etag)) {
            out.push((h.beat.clone(), server_age(&etag)));
            continue;
        }
        let Ok(Some((bytes, got))) = server.small(&format!("{url}{id}.beat")) else { continue };
        let Some(beat) = String::from_utf8(bytes).ok().and_then(|t| opened(key, &id, &t)) else { continue };
        let same = got.as_deref().is_some_and(|got| got == etag);
        out.push((beat, if same { server_age(&etag) } else { None }));
    }
    Ok(out)
}

/// An HTTP date ("Sun, 06 Nov 1994 08:49:37 GMT"), in Unix seconds.
fn http_date(text: &str) -> Option<i64> {
    jiff::fmt::rfc2822::DateTimeParser::new().parse_timestamp(text.trim()).ok().map(|t| t.as_second())
}

// ---------------------------------------------------------------- what this device heard

/// `share/heard.json`: what this device holds of each other device's beats,
/// and when its last read of them completed; shared by its processes,
/// changed under its lock (§4.1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HeardFile {
    #[serde(default)]
    pub peers: BTreeMap<String, Heard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Moment>,
    #[serde(default)]
    pub proof: Proof,
}

/// What this device holds of the others, as written; none yet when it does not read.
pub fn heard_now(share: &Path) -> HeardFile {
    crate::files::read_to_string(share.join(HEARD)).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// A read of the others' beats noted (§4.1): each beat taken by the rule of
/// `beat::take` (this device's own aside: its `seq` read back for the next
/// beat); with `read`, the read completed, `read_at` moved to `seen` when
/// later (two processes: the later), by `proof`. Under its lock, read just
/// before: another process's newer word is never written over.
pub fn note_read(share: &Path, own: &str, beats: Vec<(Beat, Option<ServerAge>)>, seen: &Moment, read: Option<Proof>) -> Result<HeardFile, String> {
    let own_seq = beats.iter().filter(|(b, _)| b.id == own).map(|(b, _)| b.seq).max();
    let path = share.join(HEARD);
    let heard = sioul_core::filelock::with_lock(&path, || {
        let mut file = heard_now(share);
        for (beat, server) in beats.into_iter().filter(|(b, _)| b.id != own && !b.id.is_empty()) {
            let id = beat.id.clone();
            let held = file.peers.remove(&id);
            file.peers.insert(id, beat::heard(held, beat, seen, server));
        }
        if let Some(proof) = read {
            let later = file.read_at.as_ref().is_none_or(|at| beat::between(at, seen, true).is_some() || at.boot != seen.boot);
            if later {
                file.read_at = Some(seen.clone());
                file.proof = proof;
            }
        }
        let text = serde_json::to_string(&file).map_err(|e| e.to_string())?;
        crate::share::write_atomically(&path, text.as_bytes())?;
        Ok(file)
    });
    if let Some(seq) = own_seq {
        let _: Result<(), String> = sioul_core::filelock::with_lock(&share.join(KEPT), || {
            let mut kept = kept(share);
            if seq > kept.read_back {
                kept.read_back = seq;
                return save_kept(share, &kept);
            }
            Ok(())
        });
    }
    heard
}

// ---------------------------------------------------------------- clocks

/// Now, as this device reads its clocks (`beat::Clock`): the boot's id and
/// the clock that counts sleep (Linux and Android), the wall clock, and
/// whether the system says the wall clock is synchronised. Elsewhere no
/// boot is told, and the wall clock is taken as synchronised.
pub fn clock_now() -> Clock {
    let wall = jiff::Timestamp::now().as_second();
    Clock { now: Moment { boot: boot_id(), mono: boot_seconds(), wall }, synced: synchronised() }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn boot_id() -> String {
    crate::files::read_to_string("/proc/sys/kernel/random/boot_id").map(|t| t.trim().to_string()).unwrap_or_default()
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn boot_id() -> String {
    String::new()
}

/// Seconds since the system started, its sleep included (`CLOCK_BOOTTIME`).
#[cfg(any(target_os = "linux", target_os = "android"))]
fn boot_seconds() -> i64 {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: i64,
    }
    // SAFETY: the C library's clock_gettime, as time.h declares it; `Timespec` is its struct timespec where Sioul runs (64-bit Linux and Android: two 64-bit fields).
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    const BOOT_TIME: i32 = 7;
    let mut now = Timespec { seconds: 0, nanoseconds: 0 };
    // SAFETY: `now` is a timespec, which clock_gettime fills.
    if unsafe { clock_gettime(BOOT_TIME, &mut now) } != 0 {
        return 0;
    }
    now.seconds
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn boot_seconds() -> i64 {
    0
}

/// Whether the kernel says the wall clock is synchronised (`adjtimex`, read
/// only: its answer is not `TIME_ERROR`), as `timedatectl`'s NTPSynchronized
/// reads it. Android (whose system keeps it from the network) and the other
/// systems: taken as synchronised.
#[cfg(target_os = "linux")]
fn synchronised() -> bool {
    // SAFETY: the C library's adjtimex, as sys/timex.h declares it; a zeroed buffer larger than struct timex, its `modes` 0: a read that changes nothing.
    unsafe extern "C" {
        fn adjtimex(buf: *mut u64) -> i32;
    }
    const TIME_ERROR: i32 = 5;
    let mut buf = [0u64; 64];
    // SAFETY: `buf` is zeroed and larger than struct timex.
    let state = unsafe { adjtimex(buf.as_mut_ptr()) };
    state >= 0 && state != TIME_ERROR
}

#[cfg(not(target_os = "linux"))]
fn synchronised() -> bool {
    true
}

// ---------------------------------------------------------------- processes

/// This process of Sioul said running here (`share/beat-pids/<pid>`): the
/// quit handler writes `closed` only when no other runs (§2.1).
pub fn enter(share: &Path) -> Result<(), String> {
    let id = std::process::id();
    crate::share::write_atomically(&share.join(PIDS).join(id.to_string()), format!("{}\n", jiff::Timestamp::now().as_second()).as_bytes())
}

/// This process said gone.
pub fn leave(share: &Path) {
    let _ = crate::files::remove_file(share.join(PIDS).join(std::process::id().to_string()));
}

/// Whether another process of Sioul runs here, as their files say: on Linux
/// and Android, one whose process is still there under Sioul's name; elsewhere
/// any other file (a stale one keeps `closed` unsaid: silence is honest).
pub fn others_running(share: &Path) -> bool {
    let me = std::process::id().to_string();
    let listing = crate::files::read_dir(share.join(PIDS)).into_iter().flatten().filter_map(Result::ok);
    let others: Vec<String> = listing.filter_map(|e| e.file_name().to_str().map(str::to_string)).filter(|n| *n != me && n.parse::<u32>().is_ok()).collect();
    others.iter().any(|pid| alive(pid))
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn alive(pid: &str) -> bool {
    // The program's name alone (`comm`, the stat's second field), never its arguments.
    crate::files::read_to_string(format!("/proc/{pid}/stat")).ok().and_then(|stat| stat.split_once('(').and_then(|(_, rest)| rest.rsplit_once(')')).map(|(name, _)| name.to_ascii_lowercase().contains("sioul"))).unwrap_or(false)
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn alive(_pid: &str) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::doses::{Answer, TAKEN};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-beats-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("share")).unwrap();
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        dir
    }

    const KEY: [u8; 32] = [7; 32];
    const ID: &str = "0b0b0b0b-0000-4000-8000-000000000001";
    const T: i64 = 1_800_000_000;
    const DOSE: &str = "levo@1800000000";

    fn said(doses: bool) -> Said {
        Said { id: ID.into(), name: "desk".into(), form: "computer".into(), state: beat::ON.into(), next_by: beat::COMPUTER_NEXT_BY, doses, reminds: true, active: Some(true) }
    }

    fn records_with(device: &str, noted: i64) -> DoseRecords {
        let mut records = DoseRecords::default();
        records.answer(DOSE, device, Answer { state: TAKEN.into(), at: noted, noted, name: "desk".into(), kind: "computer".into(), ..Answer::default() });
        records
    }

    #[test]
    fn a_beat_is_sealed_padded_and_read_back() {
        let dir = scratch("seal");
        let (share, folder) = (dir.join("share"), dir.join("folder"));
        let empty = write(&share, &folder, &KEY, &said(true), Some(&DoseRecords::default()), Place::Folder, false, T * 1000).unwrap();
        let path = file_of(&folder, ID);
        let size_empty = std::fs::metadata(&path).unwrap().len();
        let read = read_folder(&folder, &KEY);
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].seq, read[0].state.as_str(), read[0].rest.contains_key("fill")), (empty.seq, beat::ON, false));
        // Its size says nothing of the answers: within the climbing pad's band, whatever it carries.
        let full = write(&share, &folder, &KEY, &said(true), Some(&records_with(ID, T)), Place::Folder, false, T * 1000 + 5).unwrap();
        let size_full = std::fs::metadata(&path).unwrap().len();
        assert_eq!(full.answers, 1);
        assert_ne!(size_full, size_empty, "its size changes at every write, for a sync app that looks at sizes alone");
        assert!(size_full.abs_diff(size_empty) < 64, "{size_empty} {size_full}");
        // Another key reads nothing; a beat never names another device.
        assert!(read_folder(&folder, &[8; 32]).is_empty());
        // Health off: no answer, whatever the record holds.
        let off = write(&share, &folder, &KEY, &said(false), Some(&records_with(ID, T)), Place::Folder, false, T * 1000 + 10).unwrap();
        assert_eq!(off.answers, 0);
        assert!(read_folder(&folder, &KEY)[0].answer.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_beat_for_the_server_never_goes_into_the_synced_folder() {
        let dir = scratch("place");
        let (share, folder) = (dir.join("share"), dir.join("folder"));
        write(&share, &folder, &KEY, &said(true), None, Place::Server, false, T * 1000).unwrap();
        assert!(!file_of(&folder, ID).exists(), "one carrier: Sioul sends it");
        assert!(share.join(OUT).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_processes_beating_at_once_never_share_a_seq() {
        let dir = scratch("seq");
        let (share, folder) = (dir.join("share"), dir.join("folder"));
        let threads: Vec<_> = (0..2)
            .map(|_| {
                let (share, folder) = (share.clone(), folder.clone());
                std::thread::spawn(move || (0..10).map(|_| write(&share, &folder, &KEY, &said(true), None, Place::Folder, false, T * 1000).unwrap().seq).collect::<Vec<_>>())
            })
            .collect();
        let mut all: Vec<i64> = threads.into_iter().flat_map(|t| t.join().unwrap()).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 20, "one hold of the lock per beat");
        // A downgrade lost the private file: the folder's copy keeps the seq ahead.
        std::fs::remove_file(share.join(KEPT)).unwrap();
        let after = write(&share, &folder, &KEY, &said(true), None, Place::Folder, false, T * 1000).unwrap();
        assert!(after.seq > *all.last().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_answer_taken_out_is_named_in_the_next_beat() {
        let dir = scratch("stamps");
        let (share, folder) = (dir.join("share"), dir.join("folder"));
        let phone = "0b0b0b0b-0000-4000-8000-000000000002";
        let mut records = records_with(ID, T + 60);
        records.answer(DOSE, phone, Answer { state: TAKEN.into(), at: T + 30, noted: T + 40, ..Answer::default() });
        write(&share, &folder, &KEY, &said(true), Some(&records), Place::Folder, false, (T + 70) * 1000).unwrap();
        let first = read_folder(&folder, &KEY).remove(0);
        assert_eq!(first.answer.len(), 1, "its own answers only");
        let stamp = first.answer[0].stamp;
        assert!(stamp > 0);
        // The same answer, beat again: the same stamp.
        write(&share, &folder, &KEY, &said(true), Some(&records), Place::Folder, false, (T + 80) * 1000).unwrap();
        assert_eq!(read_folder(&folder, &KEY)[0].answer[0].stamp, stamp);
        // Taken back here: both answers named as removed, its own by its stamp.
        records.take_back(DOSE);
        write(&share, &folder, &KEY, &said(true), Some(&records), Place::Folder, false, (T + 90) * 1000).unwrap();
        let back = read_folder(&folder, &KEY).remove(0);
        assert!(back.answer.is_empty());
        assert_eq!(back.removed.len(), 2);
        assert!(back.removed.iter().any(|r| r.device == ID && r.stamp == stamp));
        assert!(back.removed.iter().any(|r| r.device == phone && r.noted == T + 40));
        // Marked again, then the record lost (set aside, a new one): nothing taken out.
        records.answer(DOSE, ID, Answer { state: TAKEN.into(), at: T + 95, noted: T + 95, ..Answer::default() });
        write(&share, &folder, &KEY, &said(true), Some(&records), Place::Folder, false, (T + 96) * 1000).unwrap();
        assert_eq!(read_folder(&folder, &KEY)[0].answer.len(), 1);
        write(&share, &folder, &KEY, &said(true), Some(&DoseRecords::default()), Place::Folder, false, (T + 100) * 1000).unwrap();
        assert_eq!(read_folder(&folder, &KEY)[0].removed.len(), 2, "no new removal");
        // The record not reading at all: its answers said again, nothing taken out.
        write(&share, &folder, &KEY, &said(true), None, Place::Folder, false, (T + 110) * 1000).unwrap();
        assert_eq!(read_folder(&folder, &KEY)[0].removed.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_heard_takes_newer_beats_and_the_later_read() {
        let dir = scratch("heard");
        let share = dir.join("share");
        let other = "0b0b0b0b-0000-4000-8000-000000000003";
        let seen = Moment { boot: "b".into(), mono: 100, wall: T };
        let b = |seq: i64, at: i64| Beat { v: beat::V, id: other.into(), seq, at, next_by: 900, state: beat::ON.into(), doses: true, ..Beat::default() };
        note_read(&share, ID, vec![(b(5, T), None)], &seen, Some(Proof::Read)).unwrap();
        let later = Moment { boot: "b".into(), mono: 160, wall: T + 60 };
        let file = note_read(&share, ID, vec![(b(4, T - 10), None), (Beat { id: ID.into(), seq: 99, ..b(99, T) }, None)], &later, None).unwrap();
        assert_eq!(file.peers[other].beat.seq, 5);
        assert!(file.peers[other].went_back);
        assert_eq!(file.read_at, Some(seen), "a read not completed moves nothing");
        assert!(!file.peers.contains_key(ID), "its own beat is not a peer");
        assert_eq!(kept(&share).read_back, 99, "its own seq read back");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_beat_is_sent_over_an_older_copy_and_acknowledged() {
        let dir = scratch("send");
        let (share, folder) = (dir.join("share"), dir.join("folder"));
        let files = dir.join("server");
        std::fs::create_dir_all(files.join("Documents/Sioul")).unwrap();
        let fake = crate::remote::fake::Fake::start(&files);
        let base = fake.folder_url("Documents/Sioul");
        let server = Server::new(&fake.login(), limits()).unwrap();
        let first = write(&share, &folder, &KEY, &said(true), None, Place::Server, false, T * 1000).unwrap();
        let sent = send_with(&server, &share, &KEY, &base, ID, T);
        assert!(sent.acknowledged, "{sent:?}");
        assert_eq!(kept(&share).sent_seq, first.seq);
        assert!(files.join(format!("Documents/Sioul/beats/{ID}.beat")).exists(), "its folder made inside the sharing's");
        // Another program put an older copy there: 412, read, sent over it.
        let older = std::fs::read(share.join(OUT)).unwrap();
        let second = write(&share, &folder, &KEY, &said(true), None, Place::Server, false, T * 1000 + 1).unwrap();
        std::fs::write(files.join(format!("Documents/Sioul/beats/{ID}.beat")), &older).unwrap();
        let again = send_with(&server, &share, &KEY, &base, ID, T + 1);
        assert!(again.acknowledged, "{again:?}");
        assert_eq!(kept(&share).sent_seq, second.seq);
        // Listed: read with its age on the server's clock.
        let seen = clock_now().now;
        let listed = list_with(&server, &base, &KEY, &BTreeMap::new(), &seen).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].0.seq, second.seq);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
