// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Where the person is now (docs/tasks.md, "Where a task can be done"): one
//! of their own places, « elsewhere » (`AWAY`), or unknown; and whether a task
//! that names places can be done there.
//!
//! - **How it is known** (`How`), the first that holds: what the person said
//!   (until the end of the hours it was said in, or until a device sees them
//!   arrive elsewhere), what this device sees, what their other devices saw
//!   less than ten minutes ago when they agree, what their hours suppose,
//!   unknown.
//! - **What is said or seen filters, what is supposed orders.** A task that
//!   names other places waits only when the person was seen or said
//!   elsewhere; unknown changes nothing.
//! - **Recognising a place** (`Book::by_network`, `Book::by_position`): a
//!   wireless network's name, else a position inside a place's circle. Both
//!   are compared in memory, then dropped.
//! - **What is kept** (`File`, `where.toml` in the state folder): a place's
//!   id, how it was known and since when; what each device last saw. Never a
//!   position, a network's name, nor where the person was before. It goes to
//!   the person's own devices with the sharing, sealed, and to no one else;
//!   nothing of it is ever written in a log.
//!
//! The place only holds back: it never opens a domain's tasks outside its hours.

use crate::config::{Config, state_dir};
use crate::files::Probe as _;
use crate::itinerary::Point;
use crate::location::{COMPUTER, Place};
use crate::persons::Person;
use crate::vacations::DaysOff;
use crate::window::{self, AdminWindow};
use jiff::Zoned;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file's name.
pub const FILE: &str = "where.toml";

/// Elsewhere: at none of the person's places. An answer, not « unknown ».
pub const AWAY: &str = "away";

/// How far around its point a place reaches, in metres, when its radius is unsaid.
pub const RADIUS: u32 = 150;

/// The least and the most a place's radius counts for, in metres.
pub const RADII: (u32, u32) = (25, 5_000);

/// How long what a device saw holds, in seconds; older says nothing. A position too.
pub const FRESH: i64 = 10 * 60;

/// A device that sees the same place says so again once its word is this old, in seconds: the file
/// is not written at each look.
pub const AGAIN: i64 = 5 * 60;

/// The hour at which what was said outside any hours ends, at the latest.
const DAY_ENDS: i8 = 4;

/// How long a device that looks no more stays in the file, in seconds.
const KEPT: i64 = 24 * 3600;

/// The device's table before this device shares anything (`everywhere::own_id` is empty then).
const ALONE: &str = "here";

/// One of the person's own places, as devices recognise it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// `me/<id>`.
    pub id: String,
    /// Its label as written ("home", "Atelier").
    pub label: String,
    pub networks: Vec<String>,
    pub point: Option<Point>,
    /// Metres.
    pub radius: u32,
}

/// The person's own places (`Person::places_by_id`), as tasks name them and devices recognise them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    places: Vec<Declared>,
    /// Which one "home" and "work" name, by `me/<id>`.
    labels: BTreeMap<String, String>,
}

/// A position a device read: compared, then dropped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub latitude: f64,
    pub longitude: f64,
    /// Metres around it where the device may be.
    pub accuracy: f64,
    /// Seconds since it was read.
    pub age: i64,
}

impl Book {
    pub fn of(me: &Person) -> Book {
        let places = me
            .places_by_id()
            .into_iter()
            .map(|(id, p)| Declared {
                id: crate::location::mine_by_id(id),
                label: if p.label.trim().is_empty() { p.name.trim().to_string() } else { p.label.trim().to_string() },
                networks: p.networks.clone(),
                point: p.latitude.zip(p.longitude).and_then(|(lat, lon)| Point::at(lat, lon, false)),
                radius: p.radius.filter(|r| r.is_finite()).map_or(RADIUS, |r| (r.round() as u32).clamp(RADII.0, RADII.1)),
            })
            .collect();
        let labels = crate::location::LABELS.iter().filter_map(|label| me.place_of(label).map(|(id, _)| ((*label).to_string(), crate::location::mine_by_id(id)))).collect();
        Book { places, labels }
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub fn places(&self) -> &[Declared] {
        &self.places
    }

    /// Whether a device can recognise one of them by a network: the name is not read otherwise.
    pub fn has_networks(&self) -> bool {
        self.places.iter().any(|p| !p.networks.is_empty())
    }

    /// Whether a device can recognise one of them by anything: a network, or a point.
    pub fn has_signs(&self) -> bool {
        self.has_networks() || self.has_points()
    }

    /// Whether a position can say one of them: none is read otherwise.
    pub fn has_points(&self) -> bool {
        self.places.iter().any(|p| p.point.is_some())
    }

    /// The place a token names ("home", "work", `me/<id>`), by its id; None for one not declared, or no longer.
    pub fn resolve(&self, token: &str) -> Option<&str> {
        let id = self.labels.get(token.trim()).map_or(token.trim(), String::as_str);
        self.places.iter().find(|p| p.id == id).map(|p| p.id.as_str())
    }

    /// `resolve`, « elsewhere » too.
    pub fn resolve_or_away(&self, token: &str) -> Option<&str> {
        if token.trim() == AWAY { Some(AWAY) } else { self.resolve(token) }
    }

    /// What a rule may name a task's or the person's place by: its token, its id, its label, and "home"
    /// or "work" when one of them means it.
    pub fn names(&self, token: &str) -> Vec<String> {
        let mut names = vec![token.trim().to_string()];
        if let Some(id) = self.resolve(token) {
            names.push(id.to_string());
            names.push(self.label(id).to_string());
            names.extend(self.labels.iter().filter(|(_, to)| *to == id).map(|(label, _)| label.clone()));
        }
        names.retain(|n| !n.is_empty());
        names.sort();
        names.dedup();
        names
    }

    /// A place as the person reads it, by its token or its id: « Home » for theirs labelled so, its
    /// own label else, « with a computer », « none of your places »; "" for one not declared.
    pub fn said(&self, token: &str, tr: &crate::i18n::Translator) -> String {
        match token.trim() {
            AWAY => tr.text("where-away", None),
            COMPUTER => tr.text("person-label-place-computer", None),
            token => self.resolve(token).map(|id| label_said(self.label(id), tr)).unwrap_or_default(),
        }
    }

    /// A place's label; "" for none.
    pub fn label(&self, id: &str) -> &str {
        self.places.iter().find(|p| p.id == id).map_or("", |p| p.label.as_str())
    }

    /// Where a device is whose wireless network has this name: the place that has it. None for a
    /// network of no place, which proves nothing (a neighbour's, the same home's second one), and
    /// for one two places have.
    pub fn by_network(&self, name: &str) -> Option<&str> {
        let mut found = self.places.iter().filter(|p| p.networks.iter().any(|n| n == name));
        let first = found.next()?;
        (!name.is_empty() && found.next().is_none()).then_some(first.id.as_str())
    }

    /// Where a position is: the nearest place whose circle holds it; `AWAY` outside them all, once
    /// every place has a point (else it may be at the one that has none). None for a position too
    /// old, rougher than the place's radius, or too near a circle to say.
    pub fn by_position(&self, at: Position) -> Option<&str> {
        if !(0..=FRESH).contains(&at.age) || !at.accuracy.is_finite() || at.accuracy < 0.0 {
            return None;
        }
        let point = Point::at(at.latitude, at.longitude, false)?;
        let apart: Vec<(&Declared, f64)> = self.places.iter().filter_map(|p| Some((p, p.point?.metres(point)))).collect();
        let inside = apart.iter().filter(|(p, metres)| at.accuracy <= f64::from(p.radius) && *metres <= f64::from(p.radius));
        if let Some((place, _)) = inside.min_by(|a, b| a.1.total_cmp(&b.1)) {
            return Some(&place.id);
        }
        let outside = !apart.is_empty() && apart.len() == self.places.len() && apart.iter().all(|(p, metres)| at.accuracy <= f64::from(p.radius) && *metres > f64::from(p.radius) + at.accuracy);
        outside.then_some(AWAY)
    }

    /// Where this device is, by what it reads: its network's name first, a position else.
    pub fn sees(&self, network: Option<&str>, position: Option<Position>) -> Option<&str> {
        network.and_then(|name| self.by_network(name)).or_else(|| position.and_then(|at| self.by_position(at)))
    }
}

/// A place's label as shown: « Home », « School » for Sioul's own, else the person's words.
pub fn label_said(label: &str, tr: &crate::i18n::Translator) -> String {
    let id = crate::persons::label_key(label);
    if crate::persons::PLACE_LABELS.contains(&id.as_str()) { tr.text(&format!("person-label-place-{id}"), None) } else { label.trim().to_string() }
}

/// How it is known where the person is, the surest first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    Said,
    Seen,
    Supposed,
    #[default]
    Unknown,
}

impl How {
    /// Its word, as agents read it.
    pub fn id(self) -> &'static str {
        match self {
            How::Said => "said",
            How::Seen => "seen",
            How::Supposed => "supposed",
            How::Unknown => "unknown",
        }
    }

    /// Whether it may hold a task back: said or seen, never supposed.
    pub fn sure(self) -> bool {
        matches!(self, How::Said | How::Seen)
    }
}

/// What the person said (`File::said`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// `me/<id>` or `AWAY`.
    pub place: String,
    /// Unix seconds.
    pub since: i64,
    pub until: i64,
}

/// What one device last saw (`File::seen`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// `me/<id>` or `AWAY`.
    pub place: String,
    /// When it began to see it, Unix seconds.
    pub since: i64,
    /// When it last said so.
    pub at: i64,
    /// Since when it sees nothing it knows; 0: it still sees the place.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lost: i64,
}

/// The stay under way: when the person came where they are, one moment for every device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stay {
    pub place: String,
    pub since: i64,
    /// When a device last ceased to see it; 0: it did not.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub left: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// The file: now alone, never what was before.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct File {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stay: Option<Stay>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seen: BTreeMap<String, Seen>,
    /// What a later version writes here, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// This device's table in the file, by its id in the sharing.
fn device(id: &str) -> &str {
    if id.is_empty() { ALONE } else { id }
}

impl File {
    /// `$XDG_STATE_HOME/sioul/where.toml`.
    pub fn default_path() -> PathBuf {
        state_dir().join(FILE)
    }

    pub fn load(path: &Path) -> File {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// `change` made to the file at `path` and written, under its lock, which the sharing takes
    /// too; nothing changed, nothing written. Whether it was.
    pub fn change_in(path: &Path, change: impl FnOnce(&mut File)) -> Result<bool, String> {
        crate::filelock::with_lock(path, || {
            let mut file = File::load(path);
            let before = file.clone();
            change(&mut file);
            if file == before {
                return Ok(false);
            }
            crate::filelock::set_aside_if_unreadable::<File>(path, crate::filelock::Form::Toml)?;
            let fail = |e: std::io::Error| format!("{}: {e}", path.display());
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(fail)?;
            }
            crate::filelock::replace(path, toml::to_string(&file).map_err(|e| e.to_string())?.as_bytes()).map_err(fail)?;
            Ok(true)
        })
    }

    /// What the person says of where they are, until `until` (`Hours::until`): a place by its id or
    /// `AWAY`; None gives it back to Sioul.
    pub fn say(&mut self, place: Option<&str>, until: i64, now: i64) {
        self.forget(now);
        self.said = place.map(|place| Said { place: place.to_string(), since: now, until });
        if let Some(place) = place {
            self.stays(place, now, now);
        }
    }

    /// What no longer says where the person is goes: a word past its end, a sight of another day.
    fn forget(&mut self, now: i64) {
        self.said.take_if(|s| now >= s.until);
        self.seen.retain(|_, s| now - s.at <= KEPT);
    }

    /// What the device `id` sees now (`Book::sees`): a place by its id, `AWAY`, or nothing it
    /// knows. The same place again is written once in `AGAIN`; nothing new, nothing changes.
    pub fn see(&mut self, id: &str, place: Option<&str>, now: i64) {
        self.forget(now);
        let id = device(id);
        if id != ALONE {
            self.seen.remove(ALONE);
        }
        let Some(place) = place else {
            // The stay that no sight nor word of now tells ends as any other, ten minutes later
            // (a computer that wakes looks before its network is back), then it goes.
            let told = |place: &str| self.seen.values().any(|s| s.place == place) || self.said.as_ref().is_some_and(|s| s.place == place);
            if let Some(stay) = self.stay.as_mut().filter(|stay| !told(&stay.place)) {
                if stay.left == 0 {
                    stay.left = now;
                } else if now - stay.left >= FRESH {
                    self.stay = None;
                }
            }
            let Some(seen) = self.seen.get_mut(id).filter(|s| s.lost == 0) else { return };
            seen.lost = now;
            let gone = seen.place.clone();
            let another = self.seen.values().any(|s| s.place == gone && s.holds(now));
            if let Some(stay) = self.stay.as_mut().filter(|s| s.place == gone && s.left == 0 && !another) {
                stay.left = now;
            }
            return;
        };
        // Since when they are there, should the stay begin: a sight that never stopped, since it began.
        let (mut begins, mut since) = (true, now);
        match self.seen.get_mut(id) {
            // Seen again within ten minutes of losing it: the same stay (a walk to the letterbox).
            Some(seen) if seen.place == place && (seen.lost == 0 || now - seen.lost < FRESH) => {
                // A computer locked or asleep does not look, nor says that it lost the place, and a
                // phone looks only while Sioul shows: the same place after a while is no arrival,
                // and a place said holds. « None of your places » ends: they are back at one.
                let woke = (now - seen.at).abs() > FRESH;
                let back = woke && self.said.as_ref().is_some_and(|s| s.place == AWAY && s.since >= seen.since);
                if back {
                    seen.since = now;
                }
                begins = back || seen.lost != 0;
                if !begins && !woke {
                    since = seen.since;
                }
                if seen.lost != 0 || !(0..AGAIN).contains(&(now - seen.at)) {
                    (seen.at, seen.lost) = (now, 0);
                }
            }
            _ => {
                self.seen.insert(id.to_string(), Seen { place: place.to_string(), since: now, at: now, lost: 0 });
            }
        }
        // A sight that goes on takes no stay that another device or the person's word holds: of two
        // computers in use in two places, each arrives once.
        if begins || !self.held_by_another(id, place, now) {
            self.stays(place, now, since);
        }
    }

    /// Whether the stay under way is at another place than `place`, where the person's word or a
    /// device other than `id` says them now.
    fn held_by_another(&self, id: &str, place: &str, now: i64) -> bool {
        let Some(stay) = self.stay.as_ref().filter(|s| s.place != place) else { return false };
        self.said.as_ref().is_some_and(|s| s.place == stay.place) || self.seen.iter().any(|(other, s)| other != id && s.place == stay.place && s.holds(now))
    }

    /// The stay at `place`: the one under way at `now`, else a new one from `since`.
    fn stays(&mut self, place: &str, now: i64, since: i64) {
        match self.stay.as_mut().filter(|s| s.place == place && (s.left == 0 || now - s.left < FRESH)) {
            Some(stay) => stay.left = 0,
            None => self.stay = Some(Stay { place: place.to_string(), since, left: 0 }),
        }
    }

    /// What the person said, while it holds at `now`: until its end, or until a device saw them
    /// arrive elsewhere after it. One said while the clock was ahead says nothing.
    fn said_at(&self, book: &Book, now: i64) -> Option<&Said> {
        let said = self.said.as_ref().filter(|s| now < s.until && s.since <= now + FRESH)?;
        book.resolve_or_away(&said.place)?;
        let moved = self.seen.values().any(|s| s.since > said.since && s.place != said.place && book.resolve_or_away(&s.place).is_some());
        (!moved).then_some(said)
    }

    /// Where the person is by what was said or seen: this device's (`id`) sight before the others',
    /// which say nothing when they disagree (a computer someone else uses at home).
    fn sure_at(&self, book: &Book, id: &str, now: i64) -> Option<Where> {
        let came = |place: &str, since: i64| self.stay.as_ref().filter(|s| s.place == place).map_or(since, |s| s.since);
        if let Some(said) = self.said_at(book, now) {
            return Some(Where { place: said.place.clone(), how: How::Said, since: said.since, until: said.until });
        }
        let holds = |s: &&Seen| s.holds(now) && book.resolve_or_away(&s.place).is_some();
        let mine = self.seen.get(device(id)).filter(holds);
        // Since the first of them that agree, whichever spoke last.
        let seen = mine.or_else(|| self.seen.values().filter(holds).min_by_key(|s| s.since))?;
        if mine.is_none() && self.seen.values().filter(holds).any(|s| book.resolve_or_away(&s.place) != book.resolve_or_away(&seen.place)) {
            return None;
        }
        Some(Where { place: seen.place.clone(), how: How::Seen, since: came(&seen.place, seen.since), until: 0 })
    }
}

impl Seen {
    /// Whether it still says where the person is.
    fn holds(&self, now: i64) -> bool {
        self.lost == 0 && (now - self.at).abs() <= FRESH
    }
}

/// Where the person is now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Where {
    /// `me/<id>`, `AWAY`, or "" when unknown.
    pub place: String,
    pub how: How,
    /// Since when, Unix seconds; 0 for what is supposed or unknown.
    pub since: i64,
    /// Until when what was said holds; 0 else.
    pub until: i64,
}

/// Where the person usually is by their hours: each range's `place`, and the one value for every
/// other time (`[planning] outside_place`). Unsaid everywhere until they say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hours {
    windows: Vec<AdminWindow>,
    outside: String,
    off: DaysOff,
}

impl Hours {
    pub fn of(config: &Config) -> Hours {
        Hours { windows: config.day_hours(), outside: config.planning.outside_place.clone().unwrap_or_default(), off: DaysOff::of(config) }
    }

    /// The ranges that hold at `now`; none on a day off.
    fn current<'a>(&'a self, now: &'a Zoned) -> impl Iterator<Item = &'a AdminWindow> {
        let on = self.off.on(now.date()).is_none();
        self.windows.iter().filter(move |w| on && window::current(std::slice::from_ref(*w), now).is_some())
    }

    /// Where the person usually is at `now`, as written: the first range that says so among those
    /// that hold; outside them all, the value for outside. None when unsaid.
    pub fn usual<'a>(&'a self, now: &'a Zoned) -> Option<&'a str> {
        let mut ranges = self.current(now).peekable();
        let said = if ranges.peek().is_none() { Some(self.outside.as_str()) } else { ranges.find_map(AdminWindow::usual_place) };
        said.map(str::trim).filter(|p| !p.is_empty())
    }

    /// When the hours under way at `now` end, the last of them when several are; None outside them.
    pub fn under_way(&self, now: &Zoned) -> Option<i64> {
        self.current(now).filter_map(|w| window::current(std::slice::from_ref(w), now)).map(|(_, end)| end.timestamp().as_second()).max()
    }

    /// Until when what the person says at `now` holds: the end of the hours they are in; outside
    /// them, the next to begin, before the next early morning at the latest.
    pub fn until(&self, now: &Zoned) -> i64 {
        if let Some(end) = self.under_way(now) {
            return end;
        }
        let soon = now.timestamp().as_second() + 2 * 3600;
        let early = |day: Date| day.at(DAY_ENDS, 0, 0, 0).to_zoned(now.time_zone().clone()).ok().map(|z| z.timestamp().as_second());
        let days = std::iter::successors(Some(now.date()), |d| d.tomorrow().ok()).take(3);
        let morning = days.filter_map(early).find(|at| *at >= soon).unwrap_or(soon);
        crate::quiet::next_work(&self.windows, &self.off, now).map_or(morning, |next| next.timestamp().as_second().min(morning))
    }
}

/// What it takes to say where the person is at any moment (`here`), read once.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stand {
    pub book: Book,
    pub file: File,
    pub hours: Hours,
    /// This device's id in the sharing.
    pub device: String,
    /// This device is a computer.
    pub computer: bool,
}

impl Stand {
    /// From the person's places and the configuration; the file is read only once a place is
    /// declared, and where the person is may be read (`seen`: not for an agent they keep it from).
    pub fn read(book: Book, config: &Config, seen: bool) -> Stand {
        let computer = crate::device_kind::DeviceKind::of(config.device_kind.as_deref(), cfg!(target_os = "android"), None) == crate::device_kind::DeviceKind::Computer;
        if book.is_empty() {
            return Stand { computer, ..Stand::default() };
        }
        Stand { file: if seen { File::load(&File::default_path()) } else { File::default() }, hours: Hours::of(config), device: crate::everywhere::own_id(), book, computer }
    }

    /// Where the person is at `now`.
    pub fn at(&self, now: &Zoned) -> Where {
        let supposed = || self.hours.usual(now).and_then(|p| self.book.resolve_or_away(p)).map(|place| Where { place: place.to_string(), how: How::Supposed, ..Where::default() });
        self.file.sure_at(&self.book, &self.device, now.timestamp().as_second()).or_else(supposed).unwrap_or_default()
    }

    /// The same person at a moment to come: what was said or seen now says nothing of it, their
    /// hours alone suppose.
    pub fn later(&self) -> Stand {
        Stand { file: File::default(), ..self.clone() }
    }

    /// Until when what `at` says at `now` is sure, with nothing new said or seen (Unix seconds);
    /// None when it is not.
    pub fn sure_until(&self, now: &Zoned) -> Option<i64> {
        let at = self.at(now);
        match at.how {
            How::Said => Some(at.until),
            How::Seen => Some(now.timestamp().as_second() + FRESH),
            _ => None,
        }
    }

    /// `at`, with what a task's places are compared to.
    pub fn here(&self, now: &Zoned) -> Here {
        Here { at: self.at(now), book: self.book.clone(), computer: Some(self.computer) }
    }
}

/// Whether what a task needs is met somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// One of its places is this one, or it needs a computer and this is one.
    Met,
    /// It names no place that is known, or it is not known where the person is.
    Free,
    /// It names others.
    Unmet,
}

/// Where the person is, and what tasks' places are compared to. The default holds nothing back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    pub at: Where,
    pub book: Book,
    /// Whether this device is a computer; None: it is not asked (the plan reads no device).
    pub computer: Option<bool>,
}

impl Here {
    /// Whether a task with this place can be done here. A card's address is gone to: never
    /// compared. A place no longer declared names nothing; none left, anywhere will do.
    pub fn fit(&self, place: &Place) -> Fit {
        fit(&self.book, place, Some(self.at.place.as_str()).filter(|p| !p.is_empty()), self.computer)
    }

    /// Whether the place holds the task back now: it names others, and the person was seen or said
    /// to be here; or it needs a computer alone, and this device is none.
    pub fn holds_back(&self, place: &Place) -> bool {
        self.fit(place) == Fit::Unmet && (self.at.how.sure() || !place.mine.iter().any(|t| self.book.resolve(t).is_some()))
    }
}

/// Whether a task's place is met at `at` (`me/<id>`, `AWAY`; None unknown), on a computer or not.
pub fn fit(book: &Book, place: &Place, at: Option<&str>, computer: Option<bool>) -> Fit {
    if !place.contact.trim().is_empty() {
        return Fit::Free;
    }
    let on_computer = place.mine.iter().any(|t| t == COMPUTER);
    if on_computer && computer != Some(false) {
        return if computer.is_some() { Fit::Met } else { Fit::Free };
    }
    let wanted: Vec<&str> = place.mine.iter().filter_map(|t| book.resolve(t)).collect();
    if wanted.is_empty() {
        return if on_computer { Fit::Unmet } else { Fit::Free };
    }
    match at {
        None => Fit::Free,
        Some(at) if wanted.contains(&at) => Fit::Met,
        Some(_) => Fit::Unmet,
    }
}

/// What this device sees, written in the file at `path`: its network's name, asked of `network`
/// only once a place has one, and a position when it read one. Whether the file changed.
pub fn look(path: &Path, book: &Book, id: &str, network: impl FnOnce() -> Option<String>, position: Option<Position>, now: i64) -> Result<bool, String> {
    let name = if book.has_networks() { network() } else { None };
    if name.is_none() && position.is_none() && !path.present() {
        return Ok(false);
    }
    let seen = book.sees(name.as_deref(), position).map(str::to_string);
    File::change_in(path, |file| file.see(id, seen.as_deref(), now))
}

#[cfg(test)]
#[path = "whereabouts_tests.rs"]
mod tests;
