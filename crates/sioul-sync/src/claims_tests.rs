// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The logbook of claims on objects (`claims`), with devices as they run: a
//! computer whose sync app sends its page within a minute and that pulls
//! each minute, a laptop at rest pulling every ten minutes, a phone that
//! pulls, passes and sends at its quarter-hour step (or every 35 minutes,
//! stretched by the system), clocks minutes or an hour apart, a sync app that lags, a device asleep overnight, one that stops
//! for good, one that hears nothing. Each device has its own copy of the
//! folder; the server's copy is a folder of its own; a page reaches the
//! server and the others' copies only as each device's pace carries it.

use super::*;

const KEY: [u8; 32] = [11u8; 32];
const X: &str = "sender:0123456789abcdef0123456789abcdef";
const Y: &str = "sender:fedcba9876543210fedcba9876543210";
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
/// The simulated time's start on the devices' clocks.
const T0: i64 = 1_800_000_000;

fn base(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-claims-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn page(folder: &Path, id: &str) -> PathBuf {
    folder.join("leases").join(PART).join(format!("{id}.lease"))
}

fn copy(from: &Path, to: &Path) {
    if let Ok(bytes) = std::fs::read(from) {
        let _ = std::fs::create_dir_all(to.parent().unwrap());
        std::fs::write(to, bytes).unwrap();
    }
}

/// One device as it runs.
struct Dev {
    id: &'static str,
    name: &'static str,
    /// Its pass's pace (seconds), and when its first pass comes.
    every: i64,
    first: i64,
    /// Its clock's error (seconds).
    offset: i64,
    /// It pulls the others' pages from the server this often; 0: at each pass, just before it.
    pull: i64,
    /// Its page reaches the server this long after it wrote it.
    push: i64,
    /// It never pulls (its sync broken that way).
    deaf: bool,
    /// It runs nothing within these times (asleep, gone: `i64::MAX`).
    away: (i64, i64),
    /// And within these (closed again).
    away_again: (i64, i64),
    /// What it wants now.
    wants: Vec<&'static str>,
    /// It takes over another's work left behind.
    takes_over: bool,
    /// What it did, and when (simulated seconds).
    acted: Vec<(&'static str, i64)>,
    queue: Vec<(i64, Vec<u8>)>,
    pulled: i64,
}

impl Dev {
    fn new(id: &'static str, name: &'static str, every: i64, pull: i64, push: i64) -> Dev {
        Dev { id, name, every, first: 0, offset: 0, pull, push, deaf: false, away: (0, 0), away_again: (0, 0), wants: Vec::new(), takes_over: false, acted: Vec::new(), queue: Vec::new(), pulled: i64::MIN / 2 }
    }

    fn desk() -> Dev {
        Dev::new("0a000000-0000-4000-8000-000000000001", "desk", COMPUTER_EVERY, MINUTE, MINUTE)
    }

    fn laptop() -> Dev {
        Dev::new("0c000000-0000-4000-8000-000000000003", "laptop", COMPUTER_EVERY, 10 * MINUTE, 2 * MINUTE)
    }

    fn phone() -> Dev {
        Dev::new("0b000000-0000-4000-8000-000000000002", "phone", 15 * MINUTE, 0, 0)
    }

    fn with(mut self, f: impl FnOnce(&mut Dev)) -> Dev {
        f(&mut self);
        self
    }
}

struct World {
    root: PathBuf,
    devs: Vec<Dev>,
    /// The pace a device asks for (`Logbook::every`), when its steps come at
    /// another (`Dev::every`); else its steps' own.
    paces: BTreeMap<&'static str, i64>,
}

impl World {
    fn new(name: &str, devs: Vec<Dev>) -> World {
        World { root: base(name), devs, paces: BTreeMap::new() }
    }

    fn server(&self) -> PathBuf {
        self.root.join("server")
    }

    fn folder(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn logbook(&self, dev: &Dev) -> Logbook {
        let every = self.paces.get(dev.id).copied().unwrap_or(dev.every);
        Logbook { folder: self.folder(dev.id), key: KEY, device: dev.id.to_string(), name: dev.name.to_string(), every, kept: self.root.join(format!("{}.kept.json", dev.id)) }
    }

    fn pull(&self, dev: &Dev) {
        for other in self.devs.iter().filter(|o| o.id != dev.id) {
            copy(&page(&self.server(), other.id), &page(&self.folder(dev.id), other.id));
        }
    }

    /// Every device run from `from` to `until` (simulated seconds), every thirty seconds.
    fn run(&mut self, from: i64, until: i64) {
        let mut t = from;
        while t < until {
            for i in 0..self.devs.len() {
                let (away, again, deaf, pull, every, first) = { let d = &self.devs[i]; (d.away, d.away_again, d.deaf, d.pull, d.every, d.first) };
                if (away.0..away.1).contains(&t) || (again.0..again.1).contains(&t) {
                    continue;
                }
                let server = self.server();
                let id = self.devs[i].id;
                // What it wrote reaches the server at its pace.
                let due: Vec<Vec<u8>> = { let d = &mut self.devs[i]; let (now, later): (Vec<_>, Vec<_>) = d.queue.drain(..).partition(|(at, _)| *at <= t); d.queue = later; now.into_iter().map(|(_, b)| b).collect() };
                for bytes in due {
                    let _ = std::fs::create_dir_all(page(&server, id).parent().unwrap());
                    std::fs::write(page(&server, id), bytes).unwrap();
                }
                if !deaf && pull > 0 && t - self.devs[i].pulled >= pull {
                    self.pull(&self.devs[i]);
                    self.devs[i].pulled = t;
                }
                if t < first || (t - first) % every != 0 {
                    continue;
                }
                if !deaf && pull == 0 {
                    self.pull(&self.devs[i]);
                }
                self.pass(i, t);
            }
            t += 30;
        }
    }

    fn pass(&mut self, i: usize, t: i64) {
        let logbook = self.logbook(&self.devs[i]);
        let now = T0 + t + self.devs[i].offset;
        let wanted: Vec<Want> = self.devs[i].wants.iter().map(|o| Want { object: o.to_string(), work: Some(serde_json::json!({"for": o})), after: 0 }).collect();
        let passed = logbook.pass(&wanted, now).unwrap();
        let mut wrote = passed.wrote;
        let dev = &mut self.devs[i];
        for (object, standing) in &passed.standing {
            let object: &'static str = if object == X { X } else { Y };
            match standing {
                Standing::Act => {
                    logbook.done(&[object.to_string()], now).unwrap();
                    wrote = true;
                    dev.acted.push((object, t));
                    dev.wants.retain(|o| *o != object);
                }
                Standing::Done(_) => dev.wants.retain(|o| *o != object),
                _ => {}
            }
        }
        if dev.takes_over {
            for (object, work, _) in passed.orphans {
                assert_eq!(work, serde_json::json!({"for": object}), "the work comes with the claim");
                let object: &'static str = if object == X { X } else { Y };
                if !dev.wants.contains(&object) {
                    dev.wants.push(object);
                }
            }
        }
        if wrote && let Ok(bytes) = std::fs::read(page(&logbook.folder, dev.id)) {
            dev.queue.push((t + dev.push, bytes));
        }
    }

    fn acts(&self, object: &str) -> Vec<(&'static str, i64)> {
        self.devs.iter().flat_map(|d| d.acted.iter().filter(|(o, _)| *o == object).map(move |(_, at)| (d.name, *at))).collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The desk claims first and acts once its claim was acknowledged by the
/// phone, which answers; the phone, wanting the same a few minutes later,
/// waits and then finds it done. Within the hour.
#[test]
fn a_claim_taken_is_respected() {
    let mut world = World::new("respected", vec![Dev::desk().with(|d| d.wants = vec![X]), Dev::phone().with(|d| {
        d.first = 4 * MINUTE;
        d.wants = vec![X];
    })]);
    world.run(0, 4 * HOUR);
    let acts = world.acts(X);
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert_eq!(acts[0].0, "desk");
    assert!(acts[0].1 <= HOUR, "{acts:?}");
    assert!(world.devs[1].acted.is_empty() && world.devs[1].wants.is_empty(), "the phone found it done");
}

/// Desk, laptop and phone all want one object at once, their first looks
/// apart in every way tried, their clocks up to an hour apart either way,
/// their pages carried at their own paces (a sync app within a minute or
/// two, pulls each minute or every ten, a phone at its step): one act,
/// always, within two hours.
#[test]
fn devices_as_they_run_act_once() {
    let firsts = [0, MINUTE, 5 * MINUTE, 7 * MINUTE + 30, 14 * MINUTE + 30];
    let mut tried = 0;
    for (a, fa) in firsts.iter().enumerate() {
        for fb in firsts.iter().skip(a % 2) {
            for oa in [-HOUR, -5 * MINUTE, 0, 5 * MINUTE, HOUR] {
                for ob in [-5 * MINUTE, SKEW, HOUR] {
                    let fc = (fa + fb) % (15 * MINUTE);
                    let mut world = World::new(&format!("as-they-run-{tried}"), vec![
                        Dev::desk().with(|d| {
                            d.first = *fa;
                            d.wants = vec![X];
                        }),
                        Dev::laptop().with(|d| {
                            d.first = *fb;
                            d.offset = oa;
                            d.wants = vec![X];
                        }),
                        Dev::phone().with(|d| {
                            d.first = fc;
                            d.offset = ob;
                            d.wants = vec![X];
                        }),
                    ]);
                    world.run(0, 4 * HOUR);
                    let acts = world.acts(X);
                    assert_eq!(acts.len(), 1, "firsts {fa} {fb} {fc}, clocks {oa} {ob}: {acts:?}");
                    assert!(acts[0].1 <= 2 * HOUR, "firsts {fa} {fb} {fc}, clocks {oa} {ob}: {acts:?}");
                    tried += 1;
                }
            }
        }
    }
    assert!(tried > 300);
}

/// The review's case of 11 December 2026 (N1): the laptop's clock five
/// minutes ahead of the desk's (or behind it, or an hour either way), the
/// laptop pulling at rest every ten minutes, the desk taking over what is
/// left behind. The laptop owes a reply and claims its sender; the desk,
/// whose fresh pages of the laptop say a time to come, never takes its work
/// over while it answers: one act, the laptop's. Both owing it: one act too.
#[test]
fn clocks_apart_never_act_twice() {
    for offset in [5 * MINUTE, -5 * MINUTE, HOUR, -HOUR] {
        for both in [false, true] {
            let mut world = World::new(&format!("clocks-{offset}-{both}"), vec![
                Dev::desk().with(|d| {
                    d.first = MINUTE;
                    d.takes_over = true;
                    if both {
                        d.wants = vec![X];
                    }
                }),
                Dev::laptop().with(|d| {
                    d.offset = offset;
                    d.wants = vec![X];
                }),
            ]);
            world.run(0, 4 * HOUR);
            let acts = world.acts(X);
            assert_eq!(acts.len(), 1, "offset {offset}, both {both}: {acts:?}");
            assert!(acts[0].1 <= 2 * HOUR, "offset {offset}, both {both}: {acts:?}");
            if !both {
                assert_eq!(acts[0].0, "laptop", "offset {offset}: never taken over while it answers");
            }
        }
    }
}

/// A phone whose steps the system stretches to 35 minutes, alone with an
/// idle desk that passes at its watcher's pace (the review's N4): its pace
/// said in its page follows its steps, so it neither starts over at each
/// step nor holds its work out of reach; it acts, once, within three hours.
#[test]
fn a_phone_stepping_slowly_still_acts() {
    for gap in [31 * MINUTE, 35 * MINUTE, 46 * MINUTE] {
        let mut world = World::new(&format!("slow-phone-{gap}"), vec![Dev::desk().with(|d| d.takes_over = true), Dev::phone().with(|d| {
            d.every = gap;
            d.wants = vec![X];
        })]);
        // The phone still asks for its quarter of an hour: its steps alone come later.
        world.paces.insert(world.devs[1].id, 15 * MINUTE);
        world.run(0, 4 * HOUR);
        let acts = world.acts(X);
        assert_eq!(acts.len(), 1, "steps {gap}: {acts:?}");
        assert!(acts[0].1 <= 3 * HOUR, "steps {gap}: {acts:?}");
    }
}

/// A sync app that sends the laptop's page twenty-five minutes late, and a
/// desk that pulls only every ten minutes: the act comes later, once.
#[test]
fn a_lagging_sync_only_makes_it_later() {
    for first in [0, 3 * MINUTE, 9 * MINUTE] {
        let mut world = World::new(&format!("lagging-{first}"), vec![
            Dev::desk().with(|d| {
                d.pull = 10 * MINUTE;
                d.first = first;
                d.wants = vec![X];
            }),
            Dev::laptop().with(|d| {
                d.push = 25 * MINUTE;
                d.wants = vec![X];
            }),
        ]);
        world.run(0, 6 * HOUR);
        assert_eq!(world.acts(X).len(), 1, "first {first}: {:?}", world.acts(X));
    }
}

/// The phone claims a sender (its work with it) while the desk answers,
/// then goes for good before the desk acknowledged it: the desk waits while
/// the phone's claim holds, then takes its work over and acts, once, within
/// the phone's lapse and a pass or two.
#[test]
fn a_device_that_stops_answering_leaves_its_work() {
    let mut world = World::new("stops", vec![
        Dev::desk().with(|d| {
            d.wants = vec![Y];
            d.takes_over = true;
        }),
        Dev::phone().with(|d| {
            d.first = 30;
            d.wants = vec![X];
            d.away = (2 * MINUTE, i64::MAX);
        }),
    ]);
    world.run(0, 3 * HOUR);
    let acts = world.acts(X);
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert_eq!(acts[0].0, "desk");
    assert!(acts[0].1 >= lapse(15 * MINUTE), "never before the phone's claim lapsed: {acts:?}");
    assert!(acts[0].1 <= lapse(15 * MINUTE) + 30 * MINUTE, "{acts:?}");
}

/// A laptop closed an hour and a half, opened for one pass (its page
/// leaving two minutes later), then closed again (round 3 of the review,
/// R2): that gap is a silence, not its pace, so the phone's claim made just
/// after waits for it at most its usual lapse, not three hours.
#[test]
fn a_laptop_opened_once_holds_nobody_for_hours() {
    let mut world = World::new("opened-once", vec![
        Dev::desk(),
        Dev::laptop().with(|d| {
            d.away = (10 * MINUTE, 95 * MINUTE);
            d.away_again = (98 * MINUTE, i64::MAX);
        }),
        Dev::phone().with(|d| {
            d.first = 96 * MINUTE;
            d.wants = vec![X];
        }),
    ]);
    world.run(0, 6 * HOUR);
    let acts = world.acts(X);
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert!(acts[0].1 <= (96 + 90) * MINUTE, "held back by the laptop's one pass: {acts:?}");
}

/// The laptop yields to the desk, then sleeps thirteen hours, a reply still
/// owed: when it wakes, the desk's "done" is still there, and it never acts.
#[test]
fn a_device_asleep_overnight_never_acts_again() {
    let mut world = World::new("overnight", vec![Dev::desk().with(|d| d.wants = vec![X]), Dev::laptop().with(|d| {
        d.first = MINUTE;
        d.wants = vec![X];
        d.away = (6 * MINUTE, 13 * HOUR);
    })]);
    world.run(0, 16 * HOUR);
    let acts = world.acts(X);
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert!(world.devs[1].wants.is_empty(), "the laptop found it done when it woke");
}

/// The laptop hears nothing (its pulls broken) while its own page still
/// reaches the others; it and the desk want one sender: it acts alone, the
/// desk waits for an acknowledgement that never comes and finds it done.
#[test]
fn a_device_deaf_one_way_never_doubles() {
    for first in [0, MINUTE, 6 * MINUTE] {
        let mut world = World::new(&format!("deaf-{first}"), vec![
            Dev::desk().with(|d| {
                d.first = first;
                d.wants = vec![X];
            }),
            Dev::laptop().with(|d| {
                d.deaf = true;
                d.wants = vec![X];
            }),
        ]);
        world.run(0, 6 * HOUR);
        assert_eq!(world.acts(X).len(), 1, "first {first}: {:?}", world.acts(X));
    }
}

/// Two claims made the same second: the smaller device id first, on both;
/// one made a second earlier wins whatever the ids.
#[test]
fn a_tie_goes_to_one_device() {
    let claim = |at| Claim { object: X.into(), at, done: 0, work: None };
    let book = |id: &str, at, seen: &[(&str, i64)]| Book { format: FORMAT, device: id.into(), name: id.into(), beat: 100, every: COMPUTER_EVERY, up: 100 - CARRY, claims: vec![claim(at)], seen: seen.iter().map(|(d, s)| (d.to_string(), *s)).collect(), pad: String::new(), heard: 100 };
    let books = [book("a", 100, &[("b", 100)]), book("b", 100, &[("a", 100)])];
    assert_eq!(standing(&books, "a", X, 0, 100), Standing::Act);
    assert_eq!(standing(&books, "b", X, 0, 100), Standing::Elsewhere("a".into()));
    let books = [book("a", 100, &[("b", 100)]), book("b", 99, &[("a", 100)])];
    assert_eq!(standing(&books, "a", X, 0, 100), Standing::Elsewhere("b".into()));
    assert_eq!(standing(&books, "b", X, 0, 100), Standing::Act);
    // Not acknowledged by a device that answers: wait.
    let books = [book("a", 100, &[]), book("b", 200, &[])];
    assert_eq!(standing(&books, "a", X, 0, 100), Standing::Waiting);
    // A claim far older than `most` holds nobody back, its device answering or not.
    let books = [book("a", 100 - most(COMPUTER_EVERY) - 1, &[("b", 100)]), book("b", 100, &[("a", 100)])];
    assert_eq!(standing(&books, "b", X, 0, 100), Standing::Act);
}

/// A stop between the "done" and the act itself: the act is lost, never done
/// twice (the device that stopped and the other both find it done).
#[test]
fn a_stop_between_the_claim_and_the_act_acts_once() {
    let mut world = World::new("stop", vec![Dev::desk().with(|d| d.wants = vec![X]), Dev::laptop().with(|d| {
        d.first = 2 * MINUTE;
        d.wants = vec![X];
    })]);
    let desk = world.logbook(&world.devs[0]);
    let x = [Want { object: X.into(), work: None, after: 0 }];
    assert_eq!(desk.pass(&x, T0).unwrap().standing[X], Standing::Waiting, "not before it answered for `CARRY`");
    assert_eq!(desk.pass(&x, T0 + CARRY).unwrap().standing[X], Standing::Act, "nobody else answers");
    desk.done(&[X.to_string()], T0 + CARRY).unwrap();
    world.devs[0].queue.push((CARRY + MINUTE, std::fs::read(page(&desk.folder, desk.device.as_str())).unwrap()));
    // The desk stopped there: what it wanted it still wants after a restart.
    world.devs[0].first = CARRY + 5 * MINUTE;
    world.run(CARRY, 3 * HOUR);
    assert!(world.acts(X).is_empty(), "{:?}", world.acts(X));
    assert!(world.devs.iter().all(|d| d.wants.is_empty()), "both found it done");
}

/// A page with many claims and long works stays under the small files'
/// limit: the oldest claims' works are left out, every claim kept.
#[test]
fn a_long_page_leaves_the_oldest_works_out() {
    let root = base("long");
    let logbook = Logbook { folder: root.clone(), key: KEY, device: "0a".into(), name: "desk".into(), every: COMPUTER_EVERY, kept: root.join("kept.json") };
    let wanted: Vec<Want> = (0..150).map(|n| Want { object: format!("sender:{n:032}"), work: Some(serde_json::json!({"text": "x".repeat(2000)})), after: 0 }).collect();
    logbook.pass(&wanted, T0).unwrap();
    let size = std::fs::metadata(page(&root, "0a")).unwrap().len();
    assert!(size <= crate::share::SMALL_FILE, "{size}");
    let books = read(&root, &KEY);
    assert_eq!(books[0].claims.len(), 150);
    assert!(books[0].claims.iter().any(|c| c.work.is_some()) && books[0].claims.iter().any(|c| c.work.is_none()));
    // Another key reads nothing.
    assert!(read(&root, &[12u8; 32]).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
