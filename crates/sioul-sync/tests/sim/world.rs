// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The simulated world of the beats' simulation (the sync redesign §10.1):
//! devices with clocks of their own, a folder that carries each beat to each
//! other device after a delay (or never, cut), the records' lane carrying
//! answers and takebacks entry by entry, and what each device shows. Time is
//! simulated, in seconds; every beat is written, sealed and read by the real
//! code (`sioul_sync::beats`), and judged by the real rule (`beat::knowing`).

use sioul_core::beat::{self, Beat, Clock, Heard, Moment, OwnReading, Reason, Removal};
use sioul_core::doses::{self, Answer, Answered, DoseRecords, TAKEN};
use sioul_core::health::HealthState;
use sioul_sync::beats::{self, Place, Said};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const KEY: [u8; 32] = [3; 32];
/// Midnight of the simulated day, true time.
pub const DAY: i64 = 1_800_000_000 - 1_800_000_000 % 86_400;
/// Doze's floor: a still phone with its screen off wakes at most about seven times an hour.
pub const DOZE: i64 = 9 * 60;
/// A phone's steps while awake (today's rhythm).
pub const STEP: i64 = 5 * 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Phone,
    Computer,
}

pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub dir: PathBuf,
    /// Its wall clock less true time (seconds).
    pub offset: i64,
    pub boot: String,
    /// True time of its boot: its clock that counts sleep reads `t - boot_at`.
    pub boot_at: i64,
    pub synced: bool,
    pub records: DoseRecords,
    pub doses: bool,
    pub last_beat: Option<i64>,
    /// A phone's next wake, true time.
    pub next_wake: i64,
    pub last_wake: i64,
    /// A phone still with its screen off (Doze), or someone looking at it.
    pub dozing: bool,
    pub looking_since: Option<i64>,
    /// Off: writes and reads nothing (a crash, a dead battery).
    pub down: bool,
}

impl Device {
    pub fn share(&self) -> PathBuf {
        self.dir.join("share")
    }
    pub fn folder(&self) -> PathBuf {
        self.dir.join("folder")
    }
    pub fn moment(&self, t: i64) -> Moment {
        Moment { boot: self.boot.clone(), mono: t - self.boot_at, wall: t + self.offset }
    }
    pub fn clock(&self, t: i64) -> Clock {
        Clock { now: self.moment(t), synced: self.synced }
    }
    pub fn next_by(&self) -> i64 {
        match self.kind {
            Kind::Phone => beat::PHONE_NEXT_BY,
            Kind::Computer => beat::COMPUTER_NEXT_BY,
        }
    }
    pub fn form(&self) -> &'static str {
        match self.kind {
            Kind::Phone => "phone",
            Kind::Computer => "computer",
        }
    }
    /// A computer's window is a screen in use; a phone's screen when someone looks.
    pub fn looking(&self) -> bool {
        self.kind == Kind::Computer || self.looking_since.is_some()
    }
}

/// A beat on its way to a device's folder.
pub struct Flight {
    pub at: i64,
    pub to: usize,
    pub id: String,
    pub seq: i64,
    pub text: String,
}

/// An answer or a takeback on its way by the records' lane.
pub struct Entry {
    pub at: i64,
    pub to: usize,
    pub key: String,
    pub device: String,
    pub answer: Option<Answer>,
}

pub type Delay = Box<dyn Fn(usize, usize, i64) -> Option<i64>>;

pub struct World {
    pub t: i64,
    pub devices: Vec<Device>,
    pub flights: Vec<Flight>,
    pub entries: Vec<Entry>,
    /// How long a beat written by one device at `t` takes to reach another's folder; none: never (cut).
    pub delay: Delay,
    /// The same for the records' lane.
    pub records_delay: Delay,
    /// When each beat was written, true time, by device and seq.
    pub written: BTreeMap<(String, i64), i64>,
    /// When each beat reached each device, true time.
    pub arrived: BTreeMap<(usize, String, i64), i64>,
    /// Each answer given: by which device, to which dose, when (true time).
    pub answers: Vec<(usize, String, i64)>,
    /// Beats written, by device, true times.
    pub beats_at: BTreeMap<usize, Vec<i64>>,
    _root: Root,
}

/// The world's folder, taken out at the end.
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn id_of(n: usize) -> String {
    format!("5e5e5e5e-0000-4000-8000-{n:012}")
}

impl World {
    pub fn new(name: &str, kinds: &[Kind]) -> World {
        let root = std::env::temp_dir().join(format!("sioul-sim-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let devices = kinds
            .iter()
            .enumerate()
            .map(|(n, kind)| {
                let dir = root.join(format!("d{n}"));
                std::fs::create_dir_all(dir.join("share")).unwrap();
                std::fs::create_dir_all(dir.join("folder").join(beats::DIR)).unwrap();
                Device {
                    id: id_of(n + 1),
                    name: format!("{kind:?}{n}"),
                    kind: *kind,
                    dir,
                    offset: 0,
                    boot: format!("boot-{n}-1"),
                    boot_at: DAY - 86_400,
                    synced: true,
                    records: DoseRecords::default(),
                    doses: true,
                    last_beat: None,
                    next_wake: DAY,
                    last_wake: DAY - DOZE,
                    dozing: true,
                    looking_since: None,
                    down: false,
                }
            })
            .collect();
        World {
            t: DAY,
            devices,
            flights: Vec::new(),
            entries: Vec::new(),
            delay: Box::new(|_, _, _| Some(20)),
            records_delay: Box::new(|_, _, _| Some(40)),
            written: BTreeMap::new(),
            arrived: BTreeMap::new(),
            answers: Vec::new(),
            beats_at: BTreeMap::new(),
            _root: Root(root),
        }
    }

    /// Device `i` beats now, `state` (`beat::ON` unless its quit or suspend handler says otherwise).
    pub fn beat(&mut self, i: usize, state: &str) {
        let t = self.t;
        let d = &self.devices[i];
        if d.down {
            return;
        }
        let said = Said { id: d.id.clone(), name: d.name.clone(), form: d.form().into(), state: state.into(), next_by: d.next_by(), doses: d.doses, reminds: true, active: None };
        let wall_ms = (t + d.offset) * 1000;
        let written = beats::write(&d.share(), &d.folder(), &KEY, &said, Some(&d.records), Place::Folder, false, wall_ms).unwrap();
        let text = std::fs::read_to_string(beats::file_of(&d.folder(), &d.id)).unwrap();
        self.written.insert((d.id.clone(), written.seq), t);
        self.beats_at.entry(i).or_default().push(t);
        let id = d.id.clone();
        self.devices[i].last_beat = Some(t);
        for to in 0..self.devices.len() {
            if to != i
                && let Some(delay) = (self.delay)(i, to, t)
            {
                self.flights.push(Flight { at: t + delay, to, id: id.clone(), seq: written.seq, text: text.clone() });
            }
        }
    }

    /// Device `i` answers `key` now: its own answer in its record, then a beat at once; the records' lane carries it too.
    pub fn answer(&mut self, i: usize, key: &str) {
        let t = self.t;
        let d = &mut self.devices[i];
        let wall = t + d.offset;
        let answer = Answer { state: TAKEN.into(), at: wall, noted: wall, name: d.name.clone(), kind: d.form().into(), ..Answer::default() };
        d.records.answer(key, &d.id.clone(), answer.clone());
        let device = d.id.clone();
        self.answers.push((i, key.to_string(), t));
        self.send_entry(i, key, &device, Some(answer));
        self.beat(i, beat::ON);
    }

    /// Device `i` takes `key` back: every « taken » it shows goes, its records' and those its
    /// beats brought, each named in its next beat, written at once; the records' lane carries
    /// each records' entry out.
    pub fn take_back(&mut self, i: usize, key: &str) {
        let gone: Vec<String> = self.devices[i].records.dose.get(key).map(|r| r.answer.iter().filter(|(_, a)| a.state == TAKEN).map(|(d, _)| d.clone()).collect()).unwrap_or_default();
        let shown = beat::merged(key, &self.devices[i].records, &self.heard(i).iter().map(|h| &h.beat).collect::<Vec<_>>());
        let named: Vec<Removal> = shown.dose.get(key).map(|r| r.answer.iter().filter(|(_, a)| a.state == TAKEN).map(|(device, a)| Removal { key: key.into(), device: device.clone(), stamp: a.rest.get("stamp").and_then(|v| v.as_integer()).unwrap_or(0), noted: a.noted }).collect()).unwrap_or_default();
        let d = &self.devices[i];
        beats::name_removed(&d.share(), &named, self.t + d.offset).unwrap();
        self.devices[i].records.take_back(key);
        for device in gone {
            self.send_entry(i, key, &device, None);
        }
        self.beat(i, beat::ON);
    }

    fn send_entry(&mut self, from: usize, key: &str, device: &str, answer: Option<Answer>) {
        for to in 0..self.devices.len() {
            if to != from
                && let Some(delay) = (self.records_delay)(from, to, self.t)
            {
                self.entries.push(Entry { at: self.t + delay, to, key: key.into(), device: device.into(), answer: answer.clone() });
            }
        }
    }

    /// Everything due by now lands: beats into each folder (an older one landing later is an older copy put back), records' entries.
    pub fn deliver(&mut self) {
        let t = self.t;
        let (due, kept): (Vec<Flight>, Vec<Flight>) = std::mem::take(&mut self.flights).into_iter().partition(|f| f.at <= t);
        self.flights = kept;
        for f in due {
            let d = &self.devices[f.to];
            std::fs::write(beats::file_of(&d.folder(), &f.id), &f.text).unwrap();
            self.arrived.insert((f.to, f.id.clone(), f.seq), f.at);
        }
        let (due, kept): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.entries).into_iter().partition(|e| e.at <= t);
        self.entries = kept;
        for e in due {
            let records = &mut self.devices[e.to].records;
            match e.answer {
                Some(answer) => records.answer(&e.key, &e.device, answer),
                None => {
                    if let Some(record) = records.dose.get_mut(&e.key) {
                        record.answer.remove(&e.device);
                    }
                }
            }
        }
    }

    /// Device `i` reads the others' beats in its folder: a completed read.
    pub fn read(&mut self, i: usize) {
        let d = &self.devices[i];
        if d.down {
            return;
        }
        let read: Vec<(Beat, Option<beat::ServerAge>)> = beats::read_folder(&d.folder(), &KEY).into_iter().map(|b| (b, None)).collect();
        beats::note_read(&d.share(), &d.id, read, &d.moment(self.t), Some(beat::Proof::Read)).unwrap();
    }

    /// What device `i` holds of the others.
    pub fn heard(&self, i: usize) -> Vec<Heard> {
        beats::heard_now(&self.devices[i].share()).peers.into_values().collect()
    }

    /// Why device `i` doubts dose `key` now (`beat::knowing`), as its window, card and notifications show it.
    pub fn knowing(&self, i: usize, key: &str) -> Vec<Reason> {
        let d = &self.devices[i];
        let file = beats::heard_now(&d.share());
        let own = OwnReading { read_at: file.read_at.clone(), proof: file.proof, looking_since: d.looking_since.map(|at| d.moment(at)), looking: d.looking(), next_by: d.next_by() };
        let due = due_of(key);
        let peers: Vec<Heard> = file.peers.into_values().collect();
        beat::knowing(&d.clock(self.t), &own, None, due, due, &peers, &[])
    }

    /// Dose `key`'s answers as device `i` reads them: its records and the beats it holds (its
    /// own too, for the removals it named), merged.
    pub fn answered(&self, i: usize, key: &str) -> Answered {
        let d = &self.devices[i];
        let mut heard: Vec<Beat> = self.heard(i).into_iter().map(|h| h.beat).collect();
        heard.extend(beats::read_one(&beats::file_of(&d.folder(), &d.id), &KEY, &d.id));
        let beats: Vec<&Beat> = heard.iter().collect();
        let merged = beat::merged(key, &self.devices[i].records, &beats);
        doses::answered(key, &HealthState::default(), &merged)
    }

    /// Whether device `i` shows dose `key` plainly « not taken »: no answer read, and no doubt.
    pub fn says_not_taken(&self, i: usize, key: &str) -> bool {
        self.answered(i, key) == Answered::Open && self.knowing(i, key).is_empty()
    }

    /// A phone's step, as Android lets it come: at the earlier of its next step and its beat's
    /// time, no sooner than Doze's floor after its last wake while it dozes.
    pub fn phone_wakes(&self, i: usize) -> bool {
        self.devices[i].next_wake <= self.t
    }

    /// A phone's step: it beats when its next wake could come past its promise
    /// (`beat::beat_due`), reads, and asks for its next wake.
    pub fn phone_step(&mut self, i: usize) {
        let t = self.t;
        if self.devices[i].down {
            return;
        }
        if beat::beat_due(self.devices[i].last_beat, t, beat::PHONE_EVERY, DOZE) {
            self.beat(i, beat::ON);
        }
        self.read(i);
        let d = &mut self.devices[i];
        d.last_wake = t;
        let asked = (t + STEP).min(d.last_beat.map_or(t, |b| b + beat::PHONE_EVERY));
        d.next_wake = if d.dozing { asked.max(t + DOZE) } else { asked.max(t + 1) };
    }

    /// One second of the world: what is due lands; computers beat every five minutes and read every minute; phones step.
    pub fn tick(&mut self) {
        self.deliver();
        for i in 0..self.devices.len() {
            match self.devices[i].kind {
                Kind::Computer => {
                    if self.devices[i].down {
                        continue;
                    }
                    if self.devices[i].last_beat.is_none_or(|b| self.t >= b + beat::COMPUTER_EVERY) {
                        self.beat(i, beat::ON);
                    }
                    if (self.t - DAY) % 60 == 0 {
                        self.read(i);
                    }
                }
                Kind::Phone => {
                    if self.phone_wakes(i) {
                        self.phone_step(i);
                    }
                    // Someone looking: Sioul in front reads every minute.
                    if self.devices[i].looking_since.is_some() && (self.t - DAY) % 60 == 0 {
                        self.read(i);
                    }
                }
            }
        }
        self.t += 1;
    }

    pub fn run_until(&mut self, until: i64, mut each: impl FnMut(&World)) {
        while self.t < until {
            self.tick();
            each(self);
        }
    }

    /// The bound of §4.5 for an answer of device `d` unseen on device `r`: `d`'s promise and the
    /// allowance, from the arrival of `d`'s last beat read on `r`, plus `r`'s own currency and a
    /// read's period.
    pub fn bound(&self, d: usize, r: usize) -> i64 {
        let reader = &self.devices[r];
        let currency = if reader.looking() { beat::CURRENT } else { reader.next_by() + beat::ALLOWANCE };
        self.devices[d].next_by() + beat::ALLOWANCE + currency + 60
    }

    /// P1 at this second, for every dose answered somewhere: a device showing it plainly « not
    /// taken » while an answer is missing there holds a beat of the giver that arrived within the bound.
    pub fn check_bound(&self) -> Result<(), String> {
        for (d, key, given) in &self.answers {
            for r in 0..self.devices.len() {
                if r == *d || self.devices[r].down || !self.says_not_taken(r, key) {
                    continue;
                }
                // Taken back since everywhere it was: nothing missing.
                if !self.devices[*d].records.dose.get(key).is_some_and(|rec| rec.answer.values().any(|a| a.state == TAKEN)) {
                    continue;
                }
                let giver = &self.devices[*d].id;
                let held = self.heard(r).into_iter().find(|h| h.id == *giver);
                let Some(held) = held else { return Err(format!("t={} device {r} says {key} not taken, never having heard device {d}", self.t - DAY)) };
                let arrival = self.arrived.get(&(r, giver.clone(), held.beat.seq)).copied().unwrap_or(i64::MIN);
                let since = self.t - arrival.max(*given);
                if since > self.bound(*d, r) {
                    return Err(format!("t={} device {r} says {key} not taken {since} s after device {d}'s last beat read there arrived (bound {})", self.t - DAY, self.bound(*d, r)));
                }
            }
        }
        Ok(())
    }
}

/// A dose's time, from its key.
pub fn due_of(key: &str) -> i64 {
    key.rsplit_once('@').and_then(|(_, due)| due.parse().ok()).unwrap_or(0)
}

pub fn dose(at: i64) -> String {
    format!("demo@{at}")
}
