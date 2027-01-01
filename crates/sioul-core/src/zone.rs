// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The time zone Sioul shows and enters times in, and decides "today" by
//! (Settings ▸ Hours ▸ Time zone, `agenda.time_zone`, this device's own):
//! this device's zone, followed as it changes ("Follow this device", the
//! default), else one chosen by hand from the time zone database, for a
//! computer whose clock stays at home while you travel. Every view, the plan,
//! the reminders, the home card, the agents and the command line read it
//! here (`current`, `now`). Times are instants; only how they are said, and
//! which day is today, follow it.
//!
//! On the system's clock still (`Zoned::now()`, `TimeZone::system()`): the
//! dose path and the Health page (`health`, the window's and the core's),
//! their alarms and the zone said with them (the window's `alarms`), the
//! waking alarm (`wake`), an event's reminder that Android hands at a change
//! of zone unless one is chosen (`eventalarms`, `chosen_or`), the home
//! card's doses line, KDE Plasma's own "Until" (`dnd`), and a conflict
//! copy's file name (sioul-sync's `share`).
//!
//! This device's zone is found here from what names it: `TZ` when set, else
//! the link `/etc/localtime` (Linux, macOS), else the zone Android said at
//! its change while that word is fresh (six minutes, as the doses trust it:
//! `Recorded::fresh`), else jiff's own detection, else the zone Android said
//! last however old. jiff keeps the system's zone for five minutes and cannot
//! be asked again sooner. A record left from before a change Sioul did not
//! hear (stopped, or not started since an update) gives way to the system's
//! after its six minutes. On Windows, jiff's own detection alone.
//!
//! **Read once, kept, never read by a reader** (docs/architecture.md,
//! "Threads and I/O"). The window owns a keeper (`Zone`), given to its own
//! thread and to every thread it starts (`install`, `thread_names::spawn_named`).
//! A thread of the keeper's own ("zone") reads what names the zone, under no
//! lock, and shows the result; every reader (`current`, `now`, the window's
//! `zoneOffset` per cell of the agenda, the plan) copies the zone shown, with
//! no file read and no lock held across one. The keeper's thread looks again
//! once a minute (the configuration's stamp, `/etc/localtime`'s link, and on
//! a phone `zone.toml`'s stamp: read again only when it changed), sooner when
//! Android's word goes stale, and at once when asked: the window back in
//! front (`Zone::look`), the setting written here (`written`, which shows the
//! zone chosen at once). A thread no keeper was given (the command line,
//! Java's threads on a phone, a test's) reads it itself, at most once a
//! second, on its own thread, as before the keeper; so does a thread of the
//! window before the keeper's first look.

use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock, Weak, mpsc};
use std::time::{Duration, Instant, SystemTime};

/// The zone Android said last, and when: the dose path's record
/// (`$XDG_STATE_HOME/sioul/zone.toml`, the window's `alarms::ZoneSaid`),
/// read only here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recorded {
    /// "Asia/Tokyo".
    pub zone: String,
    /// When Android said it (Unix seconds); 0 for a record seeded from the
    /// system's zone, never said.
    pub said: i64,
}

impl Recorded {
    /// The record's file, beside the doses' record.
    pub fn path() -> PathBuf {
        crate::config::state_dir().join("zone.toml")
    }

    /// The record as the dose path keeps it; none without one, or without a zone in it.
    pub fn read() -> Option<Recorded> {
        Recorded::read_at(&Recorded::path())
    }

    /// The record kept at `path`; none without one, or without a zone in it.
    fn read_at(path: &Path) -> Option<Recorded> {
        let text = crate::files::read_to_string(path).ok()?;
        let table: toml::Table = toml::from_str(&text).ok()?;
        let zone = table.get("zone").and_then(toml::Value::as_str).map(str::trim).filter(|zone| !zone.is_empty())?.to_string();
        let said = table.get("said").and_then(toml::Value::as_integer).unwrap_or(0);
        Some(Recorded { zone, said })
    }

    /// Whether it still names this device's zone at `now` (Unix seconds):
    /// said within the last six minutes, as the doses trust it
    /// (`alarms::now_in`; jiff keeps the system's zone five); a seeded
    /// record, never said, never.
    pub fn fresh(&self, now: i64) -> bool {
        self.said > 0 && (0..6 * 60).contains(&(now - self.said))
    }
}

/// `zone.toml` as the keeper's thread last read it, by its stamp: read
/// again only when the stamp changed (when it was written, its length).
#[derive(Debug, Default)]
struct RecordSeen {
    stamp: Option<(SystemTime, u64)>,
    recorded: Option<Recorded>,
}

impl RecordSeen {
    /// The record at `path`, read by `read` only when its stamp changed
    /// since the last time; none without the file.
    fn at(&mut self, path: &Path, read: &dyn Fn(&Path) -> Option<Recorded>) -> Option<Recorded> {
        let stamp = crate::files::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp.is_none() || stamp != self.stamp {
            self.recorded = if stamp.is_some() { read(path) } else { None };
            self.stamp = stamp;
        }
        self.recorded.clone()
    }
}

/// What names this device's zone, as read now: a change of any is a change of zone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sources {
    /// `TZ`, when set.
    pub tz: Option<String>,
    /// Where `/etc/localtime` links to ("/usr/share/zoneinfo/Europe/Paris").
    pub localtime: Option<String>,
    /// The zone Android said last, and when (`Recorded`), on a phone.
    pub recorded: Option<Recorded>,
}

impl Sources {
    /// What names this device's zone now.
    pub fn read() -> Sources {
        Sources::named_by(|| if cfg!(target_os = "android") { Recorded::read() } else { None })
    }

    /// What names this device's zone now, Android's record given by `recorded`.
    fn named_by(recorded: impl FnOnce() -> Option<Recorded>) -> Sources {
        let localtime = if cfg!(all(unix, not(target_os = "android"))) { crate::files::read_link("/etc/localtime").ok().map(|p| p.display().to_string()) } else { None };
        Sources { tz: std::env::var("TZ").ok(), localtime, recorded: recorded() }
    }
}

/// This device's zone, as `sources` name it at `now` (Unix seconds): `TZ`,
/// the link, the zone Android said while it is fresh (`Recorded::fresh`),
/// else what `detect` finds (jiff's own detection), else the zone Android
/// said last however old, else UTC.
pub fn system_of(sources: &Sources, now: i64, detect: &dyn Fn() -> Option<TimeZone>) -> TimeZone {
    found(sources, now, detect).0
}

/// `system_of`'s zone, and whether what names it was read here (`TZ`, the
/// link, a fresh record) rather than detected: a zone detected, or a record
/// gone stale, is found again at each look, never kept for good.
fn found(sources: &Sources, now: i64, detect: &dyn Fn() -> Option<TimeZone>) -> (TimeZone, bool) {
    if let Some(tz) = sources.tz.as_deref() {
        // As Unix tools read it: empty is UTC; a name, else a POSIX rule ("DEMO-11").
        let name = tz.trim().trim_start_matches(':');
        if name.is_empty() {
            return (TimeZone::UTC, true);
        }
        if let Ok(zone) = TimeZone::get(name).or_else(|_| TimeZone::posix(name)) {
            return (zone, true);
        }
    }
    if let Some(name) = sources.localtime.as_deref().and_then(|link| link.split_once("zoneinfo/").map(|(_, name)| name))
        && let Ok(zone) = TimeZone::get(name)
    {
        return (zone, true);
    }
    let recorded = sources.recorded.as_ref().and_then(|r| TimeZone::get(&r.zone).ok().map(|zone| (r.fresh(now), zone)));
    if let Some((true, zone)) = &recorded {
        return (zone.clone(), true);
    }
    if let Some(zone) = detect() {
        return (zone, false);
    }
    (recorded.map_or(TimeZone::UTC, |(_, zone)| zone), false)
}

/// jiff's own detection of the system's zone; none when it finds none.
fn detected() -> Option<TimeZone> {
    TimeZone::try_system().ok()
}

/// This device's zone (Settings' "Follow this device"), as last found: the
/// keeper's, else this thread's own look.
pub fn device() -> TimeZone {
    with_shown(|shown| shown.device.clone()).unwrap_or_else(|| in_line(|kept| kept.device.clone()))
}

/// The zone chosen by hand, by its name, when it reads; none for "Follow this device".
pub fn chosen_of(setting: Option<&str>) -> Option<TimeZone> {
    setting.map(str::trim).filter(|name| !name.is_empty()).and_then(|name| TimeZone::get(name).ok())
}

/// What a look found: what it was found from, and when it was last looked at.
#[derive(Debug, Clone)]
pub struct Kept {
    sources: Sources,
    setting: Option<String>,
    config_changed: Option<SystemTime>,
    /// The zone shown: the one chosen, else this device's.
    zone: TimeZone,
    /// This device's own.
    device: TimeZone,
    /// Whether the setting names a zone that reads (`chosen_of`).
    chosen: bool,
    looked: Instant,
    /// Named by what was read (`found`), the record fresh or not then.
    named: bool,
    fresh: bool,
}

impl Kept {
    /// The zone for these sources and this setting at `now` (Unix seconds),
    /// found again only when one of them changed, when the record turned
    /// stale, or when it was detected rather than named (`found`).
    pub fn resolve(kept: &mut Option<Kept>, sources: Sources, setting: Option<String>, config_changed: Option<SystemTime>, looked: Instant, now: i64, detect: &dyn Fn() -> Option<TimeZone>) -> TimeZone {
        let again = Kept::again(kept.take(), sources, setting, config_changed, looked, now, detect);
        let zone = again.zone.clone();
        *kept = Some(again);
        zone
    }

    /// `resolve`'s look, giving what it found.
    fn again(kept: Option<Kept>, sources: Sources, setting: Option<String>, config_changed: Option<SystemTime>, looked: Instant, now: i64, detect: &dyn Fn() -> Option<TimeZone>) -> Kept {
        let fresh = sources.recorded.as_ref().is_some_and(|r| r.fresh(now));
        if let Some(mut k) = kept.filter(|k| k.sources == sources && k.setting == setting && k.named && k.fresh == fresh) {
            k.looked = looked;
            k.config_changed = config_changed;
            return k;
        }
        let (device, named) = found(&sources, now, detect);
        let chosen = chosen_of(setting.as_deref());
        Kept { sources, setting, config_changed, zone: chosen.clone().unwrap_or_else(|| device.clone()), device, chosen: chosen.is_some(), looked, named, fresh }
    }

    /// How long the keeper's thread waits before it looks again at `now`
    /// (Unix seconds): `every`, or until Android's word goes stale when
    /// that comes sooner (at least a second).
    fn next_look(&self, now: i64, every: Duration) -> Duration {
        match self.sources.recorded.as_ref().filter(|r| r.fresh(now)) {
            Some(r) => every.min(Duration::from_secs(u64::try_from(r.said + 6 * 60 - now).unwrap_or(0).max(1))),
            None => every,
        }
    }
}

/// How long a thread that reads the zone itself (`in_line`) trusts what names it.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// How often the keeper's thread looks by itself.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// The setting as the configuration says it, and when the file last changed.
fn setting_read(kept: Option<&Kept>) -> (Option<String>, Option<SystemTime>) {
    let path = crate::config::default_path();
    let changed = crate::files::metadata(&path).and_then(|m| m.modified()).ok();
    // The file unchanged since it was last read: the setting it held.
    if let Some(k) = kept.filter(|k| changed.is_some() && k.config_changed == changed) {
        return (k.setting.clone(), changed);
    }
    let setting = crate::config::Config::load(&path).ok().and_then(|c| c.agenda.time_zone).filter(|z| !z.trim().is_empty());
    (setting, changed)
}

/// What a keeper shows: copied by every reader, under a lock held for that copy alone.
#[derive(Debug, Clone)]
struct Shown {
    zone: TimeZone,
    device: TimeZone,
    chosen: bool,
}

/// What the keeper's thread is asked.
enum Ask {
    /// Look now, the stamps deciding what is read again.
    Look,
    /// Read everything again (the setting written here).
    Forget,
}

/// What a look reads: the files (`Disk`), or a test's own.
trait Look: Send + 'static {
    /// The setting, and when the configuration last changed (`setting_read`).
    fn setting(&mut self, kept: Option<&Kept>) -> (Option<String>, Option<SystemTime>);
    /// What names this device's zone.
    fn sources(&mut self) -> Sources;
    /// jiff's own detection.
    fn detect(&self) -> Option<TimeZone>;
    /// Everything read again at the next look.
    fn forget(&mut self) {}
}

/// The files: the configuration, `/etc/localtime`'s link, `zone.toml` by its stamp.
#[derive(Default)]
struct Disk {
    record: RecordSeen,
}

impl Look for Disk {
    fn setting(&mut self, kept: Option<&Kept>) -> (Option<String>, Option<SystemTime>) {
        setting_read(kept)
    }

    fn sources(&mut self) -> Sources {
        let record = &mut self.record;
        Sources::named_by(|| if cfg!(target_os = "android") { record.at(&Recorded::path(), &Recorded::read_at) } else { None })
    }

    fn detect(&self) -> Option<TimeZone> {
        detected()
    }

    fn forget(&mut self) {
        self.record = RecordSeen::default();
    }
}

/// The time zone kept for a program and the threads it starts: made by
/// the window as it starts, given to its threads (`install`), followed by a
/// thread of its own (`follow`). A handle: its clones share one zone.
#[derive(Clone, Default)]
pub struct Zone(Arc<Keeper>);

#[derive(Default)]
struct Keeper {
    /// None before the first look.
    shown: RwLock<Option<Shown>>,
    /// Settings written here, counted: a look begun before one is not shown.
    told: AtomicU64,
    /// The way to the keeper's thread, once it follows.
    asks: OnceLock<mpsc::Sender<Ask>>,
}

impl Zone {
    /// A keeper that shows nothing yet: its threads read the zone
    /// themselves until it follows and has looked once.
    pub fn new() -> Zone {
        Zone::default()
    }

    /// Followed from now on by a thread of its own ("zone"), which reads
    /// the files that name the zone, once a minute and when asked, and ends
    /// with the last handle. Once: a second call changes nothing.
    pub fn follow(&self) {
        let _ = self.follow_with(Disk::default(), LOOK_EVERY);
    }

    /// `follow`, by `look`, looking by itself every `every`; its thread, the first time.
    fn follow_with(&self, look: impl Look, every: Duration) -> Option<std::thread::JoinHandle<()>> {
        let (asks, asked) = mpsc::channel();
        self.0.asks.set(asks).ok()?;
        let keeper = Arc::downgrade(&self.0);
        Some(crate::thread_names::spawn_named("zone", move || follow(&keeper, &asked, look, every)))
    }

    /// A look asked now (the window back in front: a phone may have landed
    /// elsewhere meanwhile); what it finds is shown once read.
    pub fn look(&self) {
        self.ask(Ask::Look);
    }

    /// The setting `name` written here ("" to follow this device): shown at
    /// once, the zone chosen by its name, else this device's as last found;
    /// then everything read again on the keeper's thread.
    fn written(&self, name: &str) {
        // jiff's database may read a file: before the lock, never under it.
        let chosen = chosen_of(Some(name));
        {
            let mut shown = self.0.shown.write().unwrap_or_else(PoisonError::into_inner);
            self.0.told.fetch_add(1, Ordering::SeqCst);
            if let Some(shown) = shown.as_mut() {
                shown.zone = chosen.clone().unwrap_or_else(|| shown.device.clone());
                shown.chosen = chosen.is_some();
            }
        }
        self.ask(Ask::Forget);
    }

    fn ask(&self, ask: Ask) {
        if let Some(asks) = self.0.asks.get() {
            let _ = asks.send(ask);
        }
    }
}

/// The keeper's thread: a look, shown, then a wait for an ask or the next
/// look; until the keeper is gone. It holds no lock while it reads.
fn follow(keeper: &Weak<Keeper>, asked: &mpsc::Receiver<Ask>, mut look: impl Look, every: Duration) {
    // Its own handle would keep the keeper, and so this thread, for good.
    install(None);
    let mut kept: Option<Kept> = None;
    loop {
        let Some(told) = keeper.upgrade().map(|k| k.told.load(Ordering::SeqCst)) else { return };
        let (setting, changed) = look.setting(kept.as_ref());
        let sources = look.sources();
        let now = Timestamp::now().as_second();
        let seen = Kept::again(kept.take(), sources, setting, changed, Instant::now(), now, &|| look.detect());
        let shown = Shown { zone: seen.zone.clone(), device: seen.device.clone(), chosen: seen.chosen };
        let wait = seen.next_look(now, every);
        kept = Some(seen);
        {
            let Some(keeper) = keeper.upgrade() else { return };
            let mut showing = keeper.shown.write().unwrap_or_else(PoisonError::into_inner);
            // A setting written here while this look read: what it showed stays,
            // and the look it asked comes next.
            if keeper.told.load(Ordering::SeqCst) == told {
                *showing = Some(shown);
            }
        }
        let first = match asked.recv_timeout(wait) {
            Ok(ask) => Some(ask),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        // Asks come together into one look.
        for ask in first.into_iter().chain(asked.try_iter()) {
            if let Ask::Forget = ask {
                kept = None;
                look.forget();
            }
        }
    }
}

thread_local! {
    /// This thread's keeper (`install`).
    static HERE: RefCell<Option<Zone>> = const { RefCell::new(None) };
    /// This thread's own look, without a keeper or before its first look.
    static IN_LINE: RefCell<Option<Kept>> = const { RefCell::new(None) };
    /// The zone's name `turned` last said on this thread.
    static SAID: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// `zone` is this thread's keeper from now on (None: none), and the keeper
/// of the threads it starts (`thread_names::spawn_named`).
pub fn install(zone: Option<Zone>) {
    let _ = HERE.try_with(|here| *here.borrow_mut() = zone);
}

/// This thread's keeper, when it has one.
pub fn here() -> Option<Zone> {
    HERE.try_with(|here| here.borrow().clone()).ok().flatten()
}

/// `f` of what this thread's keeper shows; none without a keeper, or before its first look.
fn with_shown<T>(f: impl FnOnce(&Shown) -> T) -> Option<T> {
    HERE.try_with(|here| here.borrow().as_ref().and_then(|zone| zone.0.shown.read().unwrap_or_else(PoisonError::into_inner).as_ref().map(f))).ok().flatten()
}

/// `f` of this thread's own look, made again when older than a second: a
/// thread without a keeper reads what names the zone itself, on its own
/// thread, holding nothing another thread waits on.
fn in_line<T>(f: impl FnOnce(&Kept) -> T) -> T {
    let kept = IN_LINE.try_with(RefCell::take).ok().flatten();
    let now = Instant::now();
    let kept = match kept {
        Some(k) if now.duration_since(k.looked) < LOOK_AGAIN => k,
        kept => {
            let (setting, changed) = setting_read(kept.as_ref());
            Kept::again(kept, Sources::read(), setting, changed, now, Timestamp::now().as_second(), &detected)
        }
    };
    let result = f(&kept);
    let _ = IN_LINE.try_with(|cell| *cell.borrow_mut() = Some(kept));
    result
}

/// The zone Sioul shows and enters times in, and decides today by.
pub fn current() -> TimeZone {
    with_shown(|shown| shown.zone.clone()).unwrap_or_else(|| in_line(|kept| kept.zone.clone()))
}

/// The zone chosen by hand when one is; else `device`, the zone this device
/// just said (Android's own word at its change, before anything here names it).
pub fn chosen_or(device: TimeZone) -> TimeZone {
    let (zone, chosen) = with_shown(|shown| (shown.zone.clone(), shown.chosen)).unwrap_or_else(|| in_line(|kept| (kept.zone.clone(), kept.chosen)));
    if chosen { zone } else { device }
}

/// An hour as a person's form gives it: "9:05", "09:05". None for what is none ("25:00", "0905", a
/// colon alone) and for one still being typed: "20:" and "20:4" may become any of its minutes, and
/// are never completed. What a file holds is read by its own reader, as it always was.
pub fn hour_typed(text: &str) -> Option<jiff::civil::Time> {
    let (hour, minute) = text.trim().split_once(':').map(|(h, m)| (h.trim(), m.trim()))?;
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if !(1..=2).contains(&hour.len()) || minute.len() != 2 || !digits(hour) || !digits(minute) {
        return None;
    }
    jiff::civil::Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

/// The hour of a form's "2026-10-05T20:4" when it does not read (`hour_typed`), as typed: jiff alone
/// would take "T20" for eight in the evening. None for a day alone, and for one written with its seconds.
pub fn hour_unread(at: &str) -> Option<&str> {
    let (_, hour) = at.trim().split_once('T')?;
    (hour.matches(':').count() < 2 && hour_typed(hour).is_none()).then(|| hour.trim())
}

/// Now, on the current zone's clock.
pub fn now() -> Zoned {
    #[cfg(any(test, feature = "test-hooks"))]
    if let Some(at) = CLOCK_HERE.with(std::cell::Cell::get) {
        return at.to_zoned(current());
    }
    Timestamp::now().to_zoned(current())
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    /// The clock of one test's thread (`clock_here`): what `now` says there.
    static CLOCK_HERE: std::cell::Cell<Option<Timestamp>> = const { std::cell::Cell::new(None) };
}

/// The clock of this test's thread alone: `now` says `at` there until it is
/// given back (None). For a test that plays days through what reads `now`
/// (MCP's tools: the scenarios of a life, `crates/sioul-cli/src/mcp/tests/life.rs`);
/// code that takes its moment as an argument needs none. Never in Sioul's
/// builds (`test-hooks`).
#[cfg(any(test, feature = "test-hooks"))]
pub fn clock_here(at: Option<Timestamp>) {
    CLOCK_HERE.with(|clock| clock.set(at));
}

/// This thread's own look forgotten: what names the zone is read again at
/// its next ask (a test that wrote the configuration itself).
pub fn forget() {
    let _ = IN_LINE.try_with(RefCell::take);
}

/// The setting written here (Settings ▸ Hours, `settings::change`): `name`,
/// or "" to follow this device. This thread's keeper shows it at once and
/// reads the configuration again on its own thread; this thread's own look
/// is read again at its next ask.
pub fn written(name: &str) {
    forget();
    if let Some(zone) = here() {
        zone.written(name);
    }
}

/// Whether the zone shown changed since this thread last asked (the
/// window's minute, which then says every time again); never at the first ask.
pub fn turned() -> bool {
    let name = name_of(&current(), Timestamp::now());
    SAID.try_with(|said| {
        let mut said = said.borrow_mut();
        let changed = said.as_ref().is_some_and(|s| *s != name);
        *said = Some(name);
        changed
    })
    .unwrap_or(false)
}

/// A zone's name as Sioul says it: "Europe/Paris"; one without a name, by its
/// offset at `at` ("UTC+01:00"); UTC, "UTC".
pub fn name_of(zone: &TimeZone, at: Timestamp) -> String {
    match zone.iana_name() {
        Some("UTC" | "Etc/UTC" | "Etc/GMT" | "Etc/Zulu" | "Zulu" | "GMT") => "UTC".to_string(),
        Some(name) => name.to_string(),
        None => {
            let seconds = zone.to_offset(at).seconds();
            if seconds == 0 {
                return "UTC".to_string();
            }
            let sign = if seconds < 0 { '-' } else { '+' };
            format!("UTC{sign}{:02}:{:02}", seconds.abs() / 3600, (seconds.abs() % 3600) / 60)
        }
    }
}

/// The zone's city, as a time beside another says it: "Paris" for
/// "Europe/Paris", "New York" for "America/New_York"; "UTC" for UTC.
pub fn place_of(name: &str) -> String {
    if name == "UTC" || name.starts_with("UTC+") || name.starts_with("UTC-") {
        return name.to_string();
    }
    name.rsplit('/').next().unwrap_or(name).replace('_', " ")
}

/// Every zone of the time zone database, by name, sorted (Settings, the event's clock).
pub fn all_names() -> Vec<String> {
    let mut names: Vec<String> = jiff::tz::db().available().map(|n| n.as_str().to_string()).filter(|n| n.contains('/') && !n.starts_with("Etc/") && !n.starts_with("posix/") && !n.starts_with("right/")).collect();
    names.sort();
    names.dedup();
    names
}

/// The zones whose name holds `query` (a city, a region, a part of either:
/// "new y", "paris", "utc"), those whose city starts with it first; at most `most`.
pub fn matching(query: &str, most: usize) -> Vec<String> {
    let simple = |text: &str| text.to_lowercase().replace('_', " ");
    let query = simple(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = std::iter::once("UTC".to_string()).chain(all_names()).filter(|n| simple(n).contains(&query)).collect();
    let (first, then): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| simple(&place_of(n)).starts_with(&query));
    first.into_iter().chain(then).take(most).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An hour half typed is never one of the hours it may become.
    #[test]
    fn an_hour_typed_reads_whole_or_not_at_all() {
        for (text, is) in [("09:05", "09:05:00"), ("9:05", "09:05:00"), (" 13:45 ", "13:45:00"), ("00:00", "00:00:00"), ("9 :30", "09:30:00")] {
            assert_eq!(hour_typed(text).map(|t| t.to_string()).as_deref(), Some(is), "{text}");
        }
        for text in ["20:4", "20:", "20", "2", "", ":", ":30", "24:00", "25:00", "12:60", "0905", "143", "+1:30", "9:5", "009:30", "noon"] {
            assert_eq!(hour_typed(text), None, "{text}");
        }
        for (at, hour) in [("2026-10-05T20:4", Some("20:4")), ("2026-10-05T20", Some("20")), ("2026-10-05T", Some("")), ("2026-10-05T20:45", None), ("2026-10-05T20:45:00", None), ("2026-10-05", None)] {
            assert_eq!(hour_unread(at), hour, "{at}");
        }
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    /// No zone detected: what the sources name alone.
    fn none() -> Option<TimeZone> {
        None
    }

    /// The zone follows what names it: `TZ` first, then the link, then what
    /// Android said; a change of any is seen at the next look, without a
    /// restart, and nothing is found again while they hold.
    #[test]
    fn a_change_of_the_system_s_zone_is_seen_while_running() {
        let paris = Sources { localtime: Some("/usr/share/zoneinfo/Europe/Paris".into()), ..Sources::default() };
        let new_york = Sources { localtime: Some("../usr/share/zoneinfo/America/New_York".into()), ..Sources::default() };
        let mut kept = None;
        let start = Instant::now();
        let now = at("2026-10-30T12:00:00Z").as_second();
        assert_eq!(Kept::resolve(&mut kept, paris.clone(), None, None, start, now, &none).iana_name(), Some("Europe/Paris"));
        assert_eq!(Kept::resolve(&mut kept, new_york, None, None, start, now, &none).iana_name(), Some("America/New_York"), "the link changed: seen at once");
        let tz = Sources { tz: Some("Asia/Tokyo".into()), ..paris };
        assert_eq!(Kept::resolve(&mut kept, tz, None, None, start, now, &none).iana_name(), Some("Asia/Tokyo"), "TZ first");
        let phone = Sources { recorded: Some(Recorded { zone: "Pacific/Auckland".into(), said: now - 60 }), ..Sources::default() };
        assert_eq!(system_of(&phone, now, &none).iana_name(), Some("Pacific/Auckland"), "what Android said");
        assert_eq!(system_of(&Sources { tz: Some("DEMO-11".into()), ..Sources::default() }, now, &none).to_offset(at("2026-10-30T00:00:00Z")).seconds(), 11 * 3600, "a POSIX rule");
    }

    /// On a phone, the zone Android said wins while it is fresh (six minutes,
    /// as the doses trust it); said seven minutes ago, or seeded (`said` 0),
    /// the system's as jiff detects it; that record however old only when
    /// nothing is detected; and a record kept while fresh gives way once stale.
    #[test]
    fn a_stale_record_gives_way_to_the_system_s_zone() {
        let now = at("2026-10-30T12:00:00Z").as_second();
        let phone = |said: i64| Sources { recorded: Some(Recorded { zone: "Asia/Tokyo".into(), said }), ..Sources::default() };
        let system = || TimeZone::get("Europe/Paris").ok();
        let name = |zone: TimeZone| zone.iana_name().unwrap_or_default().to_string();
        let said = |at: i64| name(system_of(&phone(at), now, &system));
        assert_eq!([said(now - 60), said(now - 7 * 60), said(0)], ["Asia/Tokyo", "Europe/Paris", "Europe/Paris"], "fresh: Android's word; said seven minutes ago, or seeded (never said): the system's");
        assert_eq!(name(system_of(&phone(now - 7 * 60), now, &none)), "Asia/Tokyo", "nothing detected: the record however old");
        let mut kept = None;
        let start = Instant::now();
        assert_eq!(name(Kept::resolve(&mut kept, phone(now - 5 * 60), None, None, start, now, &system)), "Asia/Tokyo");
        assert_eq!(name(Kept::resolve(&mut kept, phone(now - 5 * 60), None, None, start, now + 2 * 60, &system)), "Europe/Paris", "the same record, gone stale: the system's");
    }

    /// A test's clock (`clock_here`) is its thread's alone: `now` says it
    /// there, another thread keeps the system's, and given back, the
    /// system's again.
    #[test]
    fn a_test_s_clock_is_its_thread_s_alone() {
        let given = at("2026-03-02T08:00:00Z");
        clock_here(Some(given));
        assert_eq!(now().timestamp(), given);
        let elsewhere = std::thread::spawn(now).join().unwrap();
        assert_ne!(elsewhere.timestamp(), given, "another thread keeps the system's clock");
        clock_here(None);
        assert!(now().timestamp() > given, "given back: the system's clock");
    }

    /// A trip: the setting changed, the instants unchanged, the times said
    /// shifted; a name that does not read follows this device.
    #[test]
    fn a_trip_shifts_the_times_said_never_the_instants() {
        let sources = Sources { localtime: Some("/usr/share/zoneinfo/Europe/Paris".into()), ..Sources::default() };
        let mut kept = None;
        let start = Instant::now();
        let meeting = at("2026-11-04T14:00:00Z");
        let now = meeting.as_second();
        let home = Kept::resolve(&mut kept, sources.clone(), None, None, start, now, &none);
        assert_eq!(meeting.to_zoned(home).strftime("%H:%M").to_string(), "15:00");
        let away = Kept::resolve(&mut kept, sources.clone(), Some("America/New_York".into()), None, start, now, &none);
        assert_eq!(meeting.to_zoned(away.clone()).strftime("%H:%M").to_string(), "09:00", "the same instant, said in New York");
        assert_eq!(meeting.to_zoned(away).timestamp(), meeting);
        assert_eq!(Kept::resolve(&mut kept, sources, Some("Nowhere/Atlantis".into()), None, start, now, &none).iana_name(), Some("Europe/Paris"), "a name that does not read: this device's");
    }

    #[test]
    fn a_zone_is_named_and_placed() {
        assert_eq!(name_of(&TimeZone::UTC, at("2026-10-30T00:00:00Z")), "UTC");
        assert_eq!(name_of(&TimeZone::fixed(jiff::tz::offset(-5)), at("2026-10-30T00:00:00Z")), "UTC-05:00");
        assert_eq!(place_of("America/New_York"), "New York");
        assert_eq!(place_of("UTC"), "UTC");
        assert!(all_names().iter().any(|n| n == "Europe/Paris") && !all_names().iter().any(|n| n.starts_with("Etc/")));
        assert_eq!(matching("new y", 3), ["America/New_York"]);
        assert_eq!(matching("utc", 1), ["UTC"]);
        assert_eq!(matching("PARIS", 5), ["Europe/Paris"]);
        assert!(matching("america/", 10).len() == 10 && matching("  ", 10).is_empty());
    }

    /// What a test's keeper reads: the setting and the sources it is told,
    /// each read counted; a look held at a gate when one is set.
    #[derive(Clone, Default)]
    struct Told {
        setting: Arc<std::sync::Mutex<Option<String>>>,
        sources: Arc<std::sync::Mutex<Sources>>,
        looks: Arc<std::sync::atomic::AtomicUsize>,
        gate: Arc<std::sync::Mutex<Option<mpsc::Receiver<()>>>>,
    }

    impl Look for Told {
        fn setting(&mut self, _: Option<&Kept>) -> (Option<String>, Option<SystemTime>) {
            self.looks.fetch_add(1, Ordering::SeqCst);
            // Read before the gate: a look held there ends with what it read then.
            let setting = self.setting.lock().unwrap().clone();
            let gate = self.gate.lock().unwrap().take();
            if let Some(gate) = gate {
                let _ = gate.recv();
            }
            (setting, None)
        }

        fn sources(&mut self) -> Sources {
            self.sources.lock().unwrap().clone()
        }

        fn detect(&self) -> Option<TimeZone> {
            None
        }
    }

    impl Told {
        fn looks(&self) -> usize {
            self.looks.load(Ordering::SeqCst)
        }

        fn link(&self, name: &str) {
            *self.sources.lock().unwrap() = Sources { localtime: Some(format!("/usr/share/zoneinfo/{name}")), ..Sources::default() };
        }
    }

    /// A keeper followed by `told`, looking by itself every `every`, given
    /// to this thread, its first look shown: its thread too, to be joined.
    fn kept_by(told: &Told, every: Duration) -> (Zone, std::thread::JoinHandle<()>) {
        let zone = Zone::new();
        let thread = zone.follow_with(told.clone(), every).unwrap();
        install(Some(zone.clone()));
        until("the first look", || with_shown(|_| ()).is_some());
        (zone, thread)
    }

    /// Waits for `holds`, however slow the machine: a test never fails for its speed.
    fn until(what: &str, holds: impl Fn() -> bool) {
        let start = Instant::now();
        while !holds() {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}: not within a minute");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn name() -> String {
        current().iana_name().unwrap_or_default().to_string()
    }

    /// The keeper given back, its thread ended with the last handle.
    fn ended(zone: Zone, thread: std::thread::JoinHandle<()>) {
        install(None);
        drop(zone);
        thread.join().unwrap();
    }

    /// A thread given a keeper reads the zone it shows and nothing else:
    /// `now`, `current`, `device` and `chosen_or` read no file (no look of
    /// the keeper's, and this thread never looks itself), however often the
    /// agenda asks.
    #[test]
    fn a_reader_reads_no_file() {
        let told = Told::default();
        told.link("Europe/Paris");
        let (zone, thread) = kept_by(&told, Duration::from_secs(3600));
        let looks = told.looks();
        for _ in 0..10_000 {
            assert_eq!(now().time_zone().iana_name(), Some("Europe/Paris"));
            assert_eq!(device().iana_name(), Some("Europe/Paris"));
            assert_eq!(chosen_or(TimeZone::UTC), TimeZone::UTC, "none chosen: the zone given");
        }
        assert_eq!(told.looks(), looks, "the keeper read nothing more");
        assert!(IN_LINE.with(|kept| kept.borrow().is_none()), "this thread read nothing itself");
        ended(zone, thread);
    }

    /// A thread started by one that has a keeper has it too
    /// (`thread_names::spawn_named`), and reads nothing itself; a thread
    /// with none reads the zone itself, as before the keeper.
    #[test]
    fn the_threads_started_share_the_keeper() {
        let told = Told::default();
        told.link("Asia/Tokyo");
        let (zone, thread) = kept_by(&told, Duration::from_secs(3600));
        let (said, read) = crate::thread_names::spawn_named("zone-test", || (name(), IN_LINE.with(|kept| kept.borrow().is_some()))).join().unwrap();
        assert_eq!((said.as_str(), read), ("Asia/Tokyo", false));
        assert!(here().is_some() && std::thread::spawn(|| here().is_none()).join().unwrap(), "a thread Sioul did not start has none");
        ended(zone, thread);
    }

    /// A look that takes long holds no lock a reader waits on: another
    /// thread reads the zone shown while the keeper's thread is held in
    /// its reading.
    #[test]
    fn a_slow_look_never_holds_a_reader() {
        let told = Told::default();
        told.link("Europe/Paris");
        let (zone, thread) = kept_by(&told, Duration::from_secs(3600));
        let (open, gate) = mpsc::channel();
        *told.gate.lock().unwrap() = Some(gate);
        let looks = told.looks();
        zone.look();
        until("the look begun", || told.looks() > looks);
        let reader = crate::thread_names::spawn_named("zone-test", name);
        let (said_tx, said) = mpsc::channel();
        std::thread::spawn(move || said_tx.send(reader.join().unwrap()));
        assert_eq!(said.recv_timeout(Duration::from_secs(60)).as_deref(), Ok("Europe/Paris"), "read while the look is held");
        open.send(()).unwrap();
        ended(zone, thread);
    }

    /// The setting written here (Settings ▸ Hours) is shown at once, before
    /// the keeper's thread reads the configuration again; a look begun
    /// before it, with the older setting, never shows the older zone; back
    /// to "Follow this device", this device's zone at once.
    #[test]
    fn a_setting_written_here_is_shown_at_once() {
        let told = Told::default();
        told.link("Europe/Paris");
        let (zone, thread) = kept_by(&told, Duration::from_secs(3600));
        // A look under way, held while it reads the older setting.
        let (open, gate) = mpsc::channel();
        *told.gate.lock().unwrap() = Some(gate);
        let looks = told.looks();
        zone.look();
        until("the look begun", || told.looks() > looks);
        *told.setting.lock().unwrap() = Some("America/New_York".into());
        written("America/New_York");
        assert_eq!(name(), "America/New_York", "at once");
        assert_eq!(chosen_or(TimeZone::UTC).iana_name(), Some("America/New_York"), "chosen by hand");
        assert_eq!(device().iana_name(), Some("Europe/Paris"), "this device's own stays");
        open.send(()).unwrap();
        // The held look ends (and decides what it shows) before the one the setting asked begins.
        until("the setting's look", || told.looks() >= looks + 2);
        assert_eq!(name(), "America/New_York", "the older setting, read by the held look, never shown");
        *told.setting.lock().unwrap() = None;
        written("");
        assert_eq!(name(), "Europe/Paris", "following this device again, at once");
        assert_eq!(chosen_or(TimeZone::UTC), TimeZone::UTC);
        ended(zone, thread);
    }

    /// The keeper's thread looks by itself: a record Android wrote
    /// (`zone.toml`) is seen without anything asked, and a change of the
    /// system's zone asked for (the window back in front, `Zone::look`) at
    /// once.
    #[test]
    fn the_keeper_follows_the_record_and_the_system() {
        let told = Told::default();
        told.link("Europe/Paris");
        let (zone, thread) = kept_by(&told, Duration::from_millis(20));
        let now = Timestamp::now().as_second();
        *told.sources.lock().unwrap() = Sources { recorded: Some(Recorded { zone: "Pacific/Auckland".into(), said: now }), ..Sources::default() };
        until("the record seen by itself", || name() == "Pacific/Auckland");
        ended(zone, thread);
        let told = Told::default();
        told.link("Europe/Paris");
        let (zone, thread) = kept_by(&told, Duration::from_secs(3600));
        told.link("Asia/Tokyo");
        zone.look();
        until("the system's change seen when asked", || name() == "Asia/Tokyo");
        ended(zone, thread);
    }

    /// `zone.toml` is read again only when its stamp changed: unchanged,
    /// the record kept; written again, read again; gone, none.
    #[test]
    fn the_record_is_read_again_only_when_its_stamp_changed() {
        let folder = std::env::temp_dir().join(format!("sioul-zone-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("zone.toml");
        std::fs::write(&path, "zone = \"Asia/Tokyo\"\nsaid = 1\n").unwrap();
        let reads = std::cell::Cell::new(0);
        let read = |path: &Path| {
            reads.set(reads.get() + 1);
            Recorded::read_at(path)
        };
        let mut seen = RecordSeen::default();
        let tokyo = Some(Recorded { zone: "Asia/Tokyo".into(), said: 1 });
        assert_eq!(seen.at(&path, &read), tokyo);
        assert_eq!(seen.at(&path, &read), tokyo);
        assert_eq!(reads.get(), 1, "unchanged: read once");
        std::fs::write(&path, "zone = \"Pacific/Auckland\"\nsaid = 22\n").unwrap();
        assert_eq!(seen.at(&path, &read), Some(Recorded { zone: "Pacific/Auckland".into(), said: 22 }));
        assert_eq!(reads.get(), 2, "written again: read again");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(seen.at(&path, &read), None);
        assert_eq!(reads.get(), 2, "gone: nothing to read");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The keeper's thread looks once a minute, and sooner when Android's
    /// word goes stale (six minutes after it was said).
    #[test]
    fn the_next_look_comes_when_the_record_goes_stale() {
        let now = at("2026-10-30T12:00:00Z").as_second();
        let phone = |said: i64| Sources { recorded: Some(Recorded { zone: "Asia/Tokyo".into(), said }), ..Sources::default() };
        let kept = |sources: Sources| Kept::again(None, sources, None, None, Instant::now(), now, &none);
        let minute = Duration::from_secs(60);
        assert_eq!(kept(phone(now - 330)).next_look(now, minute), Duration::from_secs(30), "stale in half a minute");
        assert_eq!(kept(phone(now - 60)).next_look(now, minute), minute);
        assert_eq!(kept(phone(now - 400)).next_look(now, minute), minute, "stale already");
        assert_eq!(kept(Sources::default()).next_look(now, minute), minute);
    }
}
