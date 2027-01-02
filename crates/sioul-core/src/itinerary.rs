// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Errands and places (docs/tasks.md, "Errands and places"): what a step done
//! elsewhere is, which steps share a place, and where a stop may stand in a
//! day. Places are compared; those whose point Sioul holds already (a card's,
//! an event's, an address located before, a commune's centre) are also a
//! rough time apart, once the person says how they usually go: the straight
//! line, lengthened, at their speed (`Pace`). Every other way is the flat leg
//! (`[travel] unknown`). No map, no road, nothing sent. Pure functions, read
//! by the plan (`plan`), the day's layout (`dayview`), Now (`taskview`) and
//! the agents.

use crate::anchors::Way;
use crate::demands::Margins;
use crate::location::Place;
use crate::tasks::Task;
use std::collections::{BTreeMap, BTreeSet};

/// The flat leg, minutes, when `[travel] unknown` says nothing.
pub const FLAT_LEG: u32 = 20;
/// The longest flat leg taken, minutes.
pub const LONGEST_LEG: u32 = 120;
/// For so long after a step of a stop was ticked, the person is supposed to be there still, seconds.
pub const STILL_THERE: i64 = 15 * 60;
/// How much longer the way is than the straight line, unless `[travel] detour` says.
pub const DETOUR: f64 = 1.5;
/// A stop joins a trip when it adds less than this share of its own way there and back
/// (`[travel] join`), and at most so many minutes (`[travel] join_most`).
pub const JOIN: f64 = 0.5;
pub const JOIN_MOST: u32 = 15;
/// The longest way Sioul works out, minutes: beyond, one goes another way, which a journey says.
pub const LONGEST_WAY: u32 = 120;
/// A town's centre tells nothing of what is nearer to it than this, metres.
const COARSE_REACH: f64 = 3000.0;
/// The most stops of one trip whose every order is tried; beyond, the order they joined in.
const EVERY_ORDER: usize = 6;

/// A point, in millionths of a degree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub lat: i32,
    pub lon: i32,
    /// A town's centre, for a place somewhere in it.
    pub coarse: bool,
    /// Which place of the plan's it is (`Known::located`): what the person's own times go by; 0 none.
    pub id: u32,
}

impl Point {
    /// The point at these degrees; None outside the Earth's.
    pub fn at(lat: f64, lon: f64, coarse: bool) -> Option<Point> {
        let whole = |degrees: f64| (degrees * 1e6).round() as i32;
        (lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0).then(|| Point { lat: whole(lat), lon: whole(lon), coarse, id: 0 })
    }

    /// Metres to `other` in a straight line, over the round Earth.
    pub fn metres(self, other: Point) -> f64 {
        let angle = |millionths: i32| (f64::from(millionths) / 1e6).to_radians();
        let (a, b) = (angle(self.lat), angle(other.lat));
        let (dlat, dlon) = (b - a, angle(other.lon) - angle(self.lon));
        let h = (dlat / 2.0).sin().powi(2) + a.cos() * b.cos() * (dlon / 2.0).sin().powi(2);
        2.0 * 6_371_000.0 * h.sqrt().min(1.0).asin()
    }

    /// The straight way to `other`, by how much of it goes east and north (one long); None to itself.
    pub fn towards(self, other: Point) -> Option<(f64, f64)> {
        let middle = (f64::from(self.lat) + f64::from(other.lat)) / 2e6;
        // The short way around the Earth.
        let apart = (f64::from(other.lon) - f64::from(self.lon)) / 1e6;
        let east = ((apart + 540.0).rem_euclid(360.0) - 180.0) * middle.to_radians().cos();
        let north = (f64::from(other.lat) - f64::from(self.lat)) / 1e6;
        let length = east.hypot(north);
        (length > 0.0).then(|| (east / length, north / length))
    }
}

/// Which hour a ride's wind is read at (`Known::minutes_at`), Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ride {
    /// It arrives then.
    By(i64),
    /// It leaves then, for something else elsewhere.
    From(i64),
    /// It leaves then, for home: the one that a wind in the back makes shorter.
    Home(i64),
}

/// How the person usually goes, said once (`[travel] way`), and what a way costs then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    pub way: Way,
    /// Metres of straight line gone in an hour, the detour counted.
    pub straight: u32,
    /// Percent of a stop's own way there and back that joining a trip stays under.
    pub join: u32,
    /// Minutes that joining a trip adds at most.
    pub join_most: u32,
}

impl Pace {
    /// The pace the settings say; None while no way is said, or by a bus, a train or another way,
    /// whose hours are the person's to say.
    pub fn of(travel: &crate::config::TravelSettings) -> Option<Pace> {
        Pace::by(travel.way.as_deref().and_then(Way::parse)?, travel)
    }

    /// The same, going there by `way`.
    pub fn by(way: Way, travel: &crate::config::TravelSettings) -> Option<Pace> {
        if !way.when_wanted() {
            return None;
        }
        let speed = travel.speed.of(way);
        let join = travel.join.filter(|j| j.is_finite()).unwrap_or(JOIN).clamp(0.0, 1.0);
        let straight = (f64::from(speed.clamp(1, 150)) * 1000.0 / travel.detour()).round() as u32;
        Some(Pace { way, straight, join: (join * 100.0).round() as u32, join_most: travel.join_most.unwrap_or(JOIN_MOST).min(LONGEST_LEG) })
    }
}

/// The minutes of a rough way, in words: "about 40 min by bike".
pub fn about(minutes: u32, way: Way, tr: &crate::i18n::Translator) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("minutes", minutes);
    tr.text(&format!("travel-about-{}", if way.when_wanted() { way.id() } else { "other" }), Some(&args))
}

/// The same, with what the wind of that ride changes in it (`wind`, minutes; 0: nothing):
/// "about 45 min by bike (head wind, 5 min more)".
pub fn about_in_wind(minutes: u32, way: Way, wind: i32, tr: &crate::i18n::Translator) -> String {
    let about = about(minutes, way, tr);
    if wind == 0 {
        return about;
    }
    let mut args = crate::i18n::args();
    args.set("about", about);
    args.set("wind", crate::ridewind::words(wind, tr));
    tr.text("travel-in-wind", Some(&args))
}

/// What is the person's own among places: how words may name them, where home is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mine {
    /// What words may call their places (`own_names`).
    pub names: BTreeSet<String>,
    /// Home's point, when its place holds one.
    pub home: Option<Point>,
    /// Home's address on one line: found among the addresses located before; its postal code says
    /// the département that a town's name in words is looked for in.
    pub address: String,
    /// The places tasks name, and by which devices recognise them (`whereabouts`).
    pub places: crate::whereabouts::Book,
    /// Where they are now is not read: the plan made for an agent they keep it from.
    pub unseen: bool,
}

impl Mine {
    pub fn of(me: &crate::persons::Person, tr: &crate::i18n::Translator) -> Mine {
        let home = me.places_by_id().into_iter().map(|(_, p)| p).find(|p| p.label == "home");
        let point = home.as_ref().and_then(|p| Point::at(p.latitude?, p.longitude?, false));
        Mine { names: own_names(me, tr), home: point, address: home.map(|p| p.address().text(&p.country, "en").lines().collect::<Vec<_>>().join(", ")).unwrap_or_default(), places: crate::whereabouts::Book::of(me), unseen: false }
    }
}

/// One place met by the plan, to be located: its pointer, its words, and the point its event holds.
#[derive(Debug, Clone, Copy)]
pub struct Met<'a> {
    pub place: &'a Place,
    pub words: &'a str,
    pub point: Option<Point>,
}

/// Where points are read from, nothing asked of anyone: the cards' own, the addresses located
/// before (`places`, shared between the person's devices), the shipped table of communes.
pub struct Sources<'a> {
    pub cards: &'a crate::opening::Cards,
    pub located: &'a crate::places::Places,
    /// The person's own times between two places.
    pub ways: &'a crate::ways::Ways,
    /// The weather's place, home's point until home has its own.
    pub weather: Option<(f64, f64)>,
}

/// What Sioul knows before it compares places, made once per plan (`plan::settings_from`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// The person's own places, as words may name them (`own_names`), folded (`communes::key`).
    pub own: BTreeSet<String>,
    /// The words met that are only a town's name, folded: elsewhere, equal to nothing.
    pub towns: BTreeSet<String>,
    /// The flat leg, minutes; 0 keeps none.
    pub leg: u32,
    /// How the person usually goes; None: nothing is measured, every leg is flat.
    pub pace: Option<Pace>,
    /// The pace of each way one goes when one wants, for an errand that says its own (`Task::way`).
    pub paces: Vec<Pace>,
    /// Home's point: where a trip starts and ends.
    pub base: Option<Point>,
    /// The points of the places met, by key (`Spot::At`'s; a town's name alone: `words:` and itself).
    pub points: BTreeMap<String, Point>,
    /// The person's own times (`ways::Ways`), by way and the ids of both points, the lesser first.
    pub own_times: BTreeMap<(&'static str, u32, u32), u32>,
    /// The wind of the coming hours, for the rides by bicycle (`minutes_at`).
    pub winds: crate::ridewind::Winds,
}

/// Where a step or an event happens, as places are compared.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Spot {
    /// One of the person's own places.
    Base,
    /// Elsewhere, at this key.
    At(String),
    /// Elsewhere, nobody can say where: equal to nothing, itself included.
    #[default]
    Somewhere,
}

impl Spot {
    /// Whether both are one place elsewhere.
    pub fn same(&self, other: &Spot) -> bool {
        matches!((self, other), (Spot::At(a), Spot::At(b)) if a == b)
    }

    /// Its key as text; "" for a place that has none.
    pub fn key(&self) -> &str {
        match self {
            Spot::At(key) => key,
            Spot::Base | Spot::Somewhere => "",
        }
    }
}

/// Why a step is an errand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errand {
    /// Its place is a card's address.
    Card,
    /// It is of the type « Going out ».
    Out,
    /// Its place is words that name none of the person's own places.
    Words,
}

impl Errand {
    /// Its word, as agents read it.
    pub fn id(self) -> &'static str {
        match self {
            Errand::Card => "card",
            Errand::Out => "out",
            Errand::Words => "words",
        }
    }
}

/// What words may call the person's own places (`persons::Persons::me`): each
/// one's label as stored and as `tr` says it, its name, its address on one
/// line, with its name and without. An address that is a town alone names no
/// place: a dinner in that town is not at home.
pub fn own_names(me: &crate::persons::Person, tr: &crate::i18n::Translator) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut keep = |words: &str| {
        let key = crate::communes::key(words);
        if !key.is_empty() {
            out.insert(key);
        }
    };
    for label in crate::location::LABELS {
        keep(label);
        keep(&tr.text(&format!("person-label-place-{label}"), None));
    }
    for (_, place) in me.places_by_id() {
        keep(&place.label);
        if crate::persons::PLACE_LABELS.contains(&place.label.as_str()) {
            keep(&tr.text(&format!("person-label-place-{}", place.label), None));
        }
        keep(&place.name);
        let address = place.address();
        if !address.lines.is_empty() {
            keep(&place.one_line());
            keep(&address.text(&place.country, "en").lines().collect::<Vec<_>>().join(", "));
        }
    }
    out
}

/// The words a town's name may be, folded, its postal code aside; None for words that name no town
/// alone (a number that is no postal code, too many words).
fn town_words(words: &str) -> Option<String> {
    let key = crate::communes::key(words);
    let postcode = |w: &&str| w.len() == 5 && w.chars().all(|c| c.is_ascii_digit());
    let rest: Vec<&str> = key.split_whitespace().filter(|w| !postcode(w)).collect();
    (!rest.is_empty() && rest.len() <= 8 && !rest.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()))).then(|| rest.join(" "))
}

/// Words that name a place, not a link to a call.
fn names_a_place(words: &str) -> bool {
    !words.contains("://") && !crate::communes::key(words).is_empty()
}

impl Known {
    /// What is known for these words of places (tasks' and events' without a pointer): the towns
    /// among them, from the shipped table, unpacked only when some words may be a town's name.
    pub fn of<'a>(own: BTreeSet<String>, leg: Option<u32>, words: impl IntoIterator<Item = &'a str>) -> Known {
        let leg = leg.unwrap_or(FLAT_LEG).min(LONGEST_LEG);
        let wanted: BTreeSet<(String, String)> = words.into_iter().filter(|w| names_a_place(w)).filter_map(|w| Some((town_words(w)?, crate::communes::key(w)))).filter(|(_, key)| !own.contains(key)).collect();
        if wanted.is_empty() {
            return Known { own, leg, ..Known::default() };
        }
        let names: BTreeSet<&str> = wanted.iter().map(|(name, _)| name.as_str()).collect();
        let found: BTreeSet<String> = crate::communes::all().iter().map(|c| crate::communes::key(&c.name)).filter(|name| names.contains(name.as_str())).collect();
        let towns = wanted.iter().filter(|(name, _)| found.contains(name)).map(|(_, key)| key.clone()).collect();
        Known { own, towns, leg, ..Known::default() }
    }

    /// The same, with the points of the places met and home's: nothing while no way is said, neither
    /// as usual nor by an errand (`own_way`). The table of communes is unpacked only for words that no other source places.
    pub fn located(mut self, travel: &crate::config::TravelSettings, own_way: bool, mine: &Mine, met: &[Met], sources: &Sources) -> Known {
        self.pace = Pace::of(travel);
        self.paces = Way::ALL.into_iter().filter_map(|way| Pace::by(way, travel)).collect();
        if self.pace.is_none() && !own_way {
            return self;
        }
        let point = |at: crate::places::Place| Point::at(at.lat, at.lon, false);
        self.base = mine.home.or_else(|| sources.weather.and_then(|(lat, lon)| Point::at(lat, lon, false))).or_else(|| sources.located.get(&mine.address).and_then(point));
        let mut unplaced: Vec<(String, &str)> = Vec::new();
        for one in met {
            let Some(key) = point_key(one.place, one.words, &self) else { continue };
            if self.points.contains_key(&key) {
                continue;
            }
            let card = || sources.cards.point(one.place, |address| sources.located.get(address).map(|p| (p.lat, p.lon))).and_then(|(lat, lon)| Point::at(lat, lon, false));
            match card().or(one.point).or_else(|| sources.located.get(one.words).and_then(point)) {
                Some(at) => {
                    self.points.insert(key, at);
                }
                None => unplaced.push((key, one.words)),
            }
        }
        if !unplaced.is_empty() {
            let communes = crate::communes::all();
            let home = crate::communes::postcode_in(&mine.address).and_then(|(code, town)| crate::communes::of_postcode(&communes, &code, Some(town.as_str()).filter(|t| !t.trim().is_empty())).first().map(|c| c.department().to_string()));
            for (key, words) in unplaced {
                if let Some(at) = crate::communes::town_in(&communes, words, home.as_deref()).and_then(|c| c.centre) {
                    self.points.entry(key).or_insert(at);
                }
            }
        }
        self.timed(sources.ways)
    }

    /// The points numbered, home the first, and the person's own times between them.
    fn timed(mut self, ways: &crate::ways::Ways) -> Known {
        self.base = self.base.map(|p| Point { id: 1, ..p });
        for (id, point) in (2..).zip(self.points.values_mut()) {
            point.id = id;
        }
        for (pair, times) in &ways.pairs {
            let id = |key: &str| if key == crate::ways::HOME { self.base.map(|p| p.id) } else { self.points.get(key).map(|p| p.id) };
            let Some((a, b)) = crate::ways::places(pair).and_then(|(a, b)| Some((id(a)?, id(b)?))) else { continue };
            for way in Way::ALL {
                if let Some(minutes) = times.get(way.id()).and_then(crate::ways::Times::minutes) {
                    self.own_times.insert((way.id(), a.min(b), a.max(b)), minutes);
                }
            }
        }
        self
    }

    /// The person's own minutes between two points, as they usually go.
    fn own_time(&self, from: Point, to: Point) -> Option<u32> {
        self.own_times.get(&(self.pace?.way.id(), from.id.min(to.id), from.id.max(to.id))).copied()
    }

    /// Two places met as the person's own times name them (`ways::pair`); None for one with no point.
    pub fn pair(&self, from: Option<Point>, to: Option<Point>) -> Option<String> {
        let key = |p: Point| match p.id {
            0 => None,
            1 => Some(crate::ways::HOME),
            id => self.points.iter().find(|(_, q)| q.id == id).map(|(key, _)| key.as_str()),
        };
        crate::ways::pair(key(from?)?, key(to?)?)
    }

    /// How many metres apart the two places of a pair are (`ways::pair`), when both are located.
    pub fn apart(&self, pair: &str) -> Option<u32> {
        let at = |key: &str| if key == crate::ways::HOME { self.base } else { self.points.get(key).copied() };
        let (a, b) = crate::ways::places(pair)?;
        let (a, b) = (at(a)?, at(b)?);
        (!a.coarse && !b.coarse).then(|| a.metres(b).round() as u32)
    }

    /// The same, going by `way`; None: as usual.
    pub fn by(&self, way: Option<Way>) -> std::borrow::Cow<'_, Known> {
        use std::borrow::Cow;
        match way {
            Some(way) if self.pace.map(|p| p.way) != Some(way) => Cow::Owned(Known { pace: self.paces.iter().copied().find(|p| p.way == way), ..self.clone() }),
            _ => Cow::Borrowed(self),
        }
    }

    /// The minutes a stop at `new` adds to going from home to `at` and back, and its place among
    /// them: None when it does not join that trip (`joins`).
    pub fn passes(&self, at: Option<Point>, new: Option<Point>) -> Option<f64> {
        self.joins(self.base, self.base, &[at?], new?).map(|(_, added)| added)
    }

    /// The point of a place met: home's for each of the person's own places; None unknown.
    pub fn point_of(&self, place: &Place, words: &str) -> Option<Point> {
        match key_of(place, words, self)? {
            Spot::Base => self.base,
            _ => self.points.get(&point_key(place, words, self)?).copied(),
        }
    }

    /// The point where a step is done; None for a call, or unknown.
    pub fn point_of_task(&self, task: &Task) -> Option<Point> {
        if task.kind == "call" { None } else { self.point_of(&task.place, &task.location) }
    }

    /// The rough minutes from one point to another, not rounded; None when it cannot be told: no
    /// way said, a point unknown, both somewhere in one town, or farther than one goes that way.
    /// The person's own time, when it is known, is never rough.
    fn rough(&self, from: Option<Point>, to: Option<Point>) -> Option<f64> {
        let (pace, from, to) = (self.pace?, from?, to?);
        if let Some(own) = self.own_time(from, to) {
            return Some(f64::from(own));
        }
        let metres = from.metres(to);
        let least = match (from.coarse, to.coarse) {
            (true, true) => 1.0,
            (false, false) => 0.0,
            _ => COARSE_REACH,
        };
        let minutes = metres * 60.0 / f64::from(pace.straight.max(1));
        (metres >= least && minutes <= f64::from(LONGEST_WAY)).then_some(minutes)
    }

    /// The rough minutes from one point to another, up to the next five (`rough`).
    pub fn minutes(&self, from: Option<Point>, to: Option<Point>) -> Option<u32> {
        if let Some(own) = from.zip(to).and_then(|(a, b)| self.own_time(a, b)) {
            return Some(own);
        }
        self.rough(from, to).map(up_to_five)
    }

    /// The same at the hour of that ride: by bicycle, with the wind it meets (`ridewind`), up to the
    /// next five too. The person's own time, a short ride and every other way: `minutes`.
    pub fn minutes_at(&self, from: Option<Point>, to: Option<Point>, ride: Ride) -> Option<u32> {
        let still = self.minutes(from, to)?;
        let (one, other) = (from?, to?);
        if self.pace?.way != Way::Bike || still < crate::ridewind::SHORTEST_RIDE || self.own_time(one, other).is_some() {
            return Some(still);
        }
        let half = i64::from(still) * 30;
        let (at, gains) = match ride {
            Ride::By(at) => (at - half, false),
            Ride::From(at) => (at + half, false),
            Ride::Home(at) => (at + half, true),
        };
        let blown = self.winds.minutes(self.rough(from, to)?, one, other, at, gains);
        Some(blown.map_or(still, up_to_five))
    }

    /// Whether a forecast says the wind.
    pub fn windy(&self) -> bool {
        self.winds != crate::ridewind::Winds::default()
    }

    /// The same places with no wind: what a ride takes any day.
    pub fn still(&self) -> Known {
        Known { winds: crate::ridewind::Winds::default(), ..self.clone() }
    }

    /// The same, from home.
    pub fn from_home(&self, to: Option<Point>) -> Option<u32> {
        self.minutes(self.base, to)
    }

    /// Whether the person goes straight from `a` to the next thing `b`, both elsewhere: the time
    /// between them does not hold the way home and back; a way kept on a facing side is a way home.
    pub fn straight(&self, a: &Held, b: &Held) -> bool {
        if a.after || b.before || a.spot == Spot::Base || b.spot == Spot::Base {
            return false;
        }
        // Each with the wind of its hour, as `bands` keeps them.
        let away = self.minutes_at(a.point, self.base, Ride::Home(a.end)).unwrap_or(self.leg);
        let back = self.minutes_at(self.base, b.point, Ride::By(b.start)).unwrap_or(self.leg);
        (b.start - a.end).max(0) < i64::from(away + back) * 60
    }

    /// The rough time to keep before and after each thing of `held` (in the order of their hours),
    /// seconds: from home and back, or straight from the thing before when no time holds going home
    /// between them; none on a side whose way is said, at the person's own places, or where it
    /// cannot be told. Each with the wind of its hour, when it is ridden (`minutes_at`).
    pub fn bands(&self, held: &[Held]) -> Vec<(i64, i64)> {
        let mut out = vec![(0, 0); held.len()];
        if self.pace.is_none() {
            return out;
        }
        for (i, one) in held.iter().enumerate() {
            if one.spot == Spot::Base {
                continue;
            }
            let way = |from: Option<Point>, to: Option<Point>, ride: Ride| i64::from(self.minutes_at(from, to, ride).unwrap_or(0)) * 60;
            let before = before_it(held, i);
            let after = held.get(i + 1);
            if !one.before {
                out[i].0 = match before {
                    Some(h) if self.straight(h, one) => way(h.point, one.point, Ride::By(one.start)).min((one.start - h.end).max(0)),
                    _ => way(self.base, one.point, Ride::By(one.start)),
                };
            }
            if !one.after {
                out[i].1 = if after.is_some_and(|h| self.straight(one, h)) { 0 } else { way(one.point, self.base, Ride::Home(one.end)) };
            }
        }
        out
    }

    /// Where the way before `held[i]` comes from, as `bands` keeps it: the thing before, else home.
    pub fn comes_from(&self, held: &[Held], i: usize) -> Option<Point> {
        before_it(held, i).filter(|h| self.straight(h, &held[i])).map_or(self.base, |h| h.point)
    }

    /// Where a stop at `new` joins `trip`, the stops between `from` and `to` in their order: the
    /// place among them that adds least, when that is under its share of the stop's own way there
    /// and back and at most so many minutes (`Pace`); with it, the minutes added.
    pub fn joins(&self, from: Option<Point>, to: Option<Point>, trip: &[Point], new: Point) -> Option<(usize, f64)> {
        let pace = self.pace?;
        let alone = 2.0 * self.rough(self.base, Some(new))?;
        let at = |i: usize| if i == 0 { from } else { trip.get(i - 1).copied() };
        let next = |i: usize| trip.get(i).copied().or(to);
        let (place, added) = (0..=trip.len()).filter_map(|i| Some((i, self.rough(at(i), Some(new))? + self.rough(Some(new), next(i))? - self.rough(at(i), next(i))?))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (added * 100.0 < alone * f64::from(pace.join) && added <= f64::from(pace.join_most)).then_some((place, added))
    }

    /// The orders to try the stops of a trip in, the shortest way first, ties in the order given;
    /// past `EVERY_ORDER` stops, that order alone.
    pub fn orders(&self, from: Option<Point>, to: Option<Point>, trip: &[Point]) -> Vec<Vec<usize>> {
        let given: Vec<usize> = (0..trip.len()).collect();
        if trip.len() < 2 || trip.len() > EVERY_ORDER {
            return vec![given];
        }
        let mut all: Vec<Vec<usize>> = vec![Vec::new()];
        for _ in 0..trip.len() {
            all = all.into_iter().flat_map(|begun| given.iter().filter(|i| !begun.contains(i)).map(|&i| [begun.as_slice(), &[i]].concat()).collect::<Vec<_>>()).collect();
        }
        let length = |order: &[usize]| -> f64 {
            let points: Vec<Option<Point>> = std::iter::once(from).chain(order.iter().map(|&i| Some(trip[i]))).chain([to]).collect();
            points.windows(2).map(|w| self.rough(w[0], w[1]).unwrap_or(f64::from(LONGEST_WAY))).sum()
        };
        // Kept as made on a tie: the order given first.
        let mut measured: Vec<(i64, Vec<usize>)> = all.into_iter().map(|order| ((length(&order) * 100.0).round() as i64, order)).collect();
        measured.sort_by_key(|(length, _)| *length);
        measured.into_iter().map(|(_, order)| order).collect()
    }
}

/// Rough minutes up to the next five; a hair over five is five: the points are rounded themselves.
fn up_to_five(minutes: f64) -> u32 {
    ((minutes - 0.05).max(0.0) / 5.0).ceil() as u32 * 5
}

/// What comes before `held[i]`: what overlaps it counts as right beside it.
fn before_it(held: &[Held], i: usize) -> Option<&Held> {
    held[..i].iter().max_by_key(|h| h.end)
}

/// The key a place's point is kept by: the card's or the words' (a town's name alone too); None at
/// one of the person's own places, and for what says nothing.
pub fn point_key(place: &Place, words: &str, known: &Known) -> Option<String> {
    match key_of(place, words, known)? {
        Spot::Base => None,
        Spot::At(key) => Some(key),
        Spot::Somewhere => Some(format!("words:{}", crate::communes::key(words))),
    }
}

/// Where a pointer and words say something is; None when they say nothing.
pub fn key_of(place: &Place, words: &str, known: &Known) -> Option<Spot> {
    let key = crate::communes::key(words);
    if place.at_mine() || (!key.is_empty() && known.own.contains(&key)) {
        return Some(Spot::Base);
    }
    if !place.contact.trim().is_empty() {
        let card = place.card_key().unwrap_or_else(|| place.contact.trim().to_string());
        return Some(Spot::At(format!("card:{card}:{}", crate::communes::key(&place.address))));
    }
    if !names_a_place(words) {
        return None;
    }
    Some(if known.towns.contains(&key) { Spot::Somewhere } else { Spot::At(format!("words:{key}")) })
}

/// Why `task` is done elsewhere, by its own fields alone (never its bigger task's); None when it is
/// not: a call (its place is whom it calls), one of the person's places, no place and another type.
pub fn errand_of(task: &Task, known: &Known) -> Option<Errand> {
    if task.kind == "call" {
        return None;
    }
    match key_of(&task.place, &task.location, known) {
        Some(Spot::Base) => None,
        Some(_) if !task.place.contact.trim().is_empty() => Some(Errand::Card),
        _ if task.kind == "out" => Some(Errand::Out),
        Some(_) => Some(Errand::Words),
        None => None,
    }
}

/// Where a step is done: `key_of`, never for a call; going out with no place is somewhere.
pub fn spot_of(task: &Task, known: &Known) -> Option<Spot> {
    if task.kind == "call" {
        return None;
    }
    key_of(&task.place, &task.location, known).or_else(|| (task.kind == "out").then_some(Spot::Somewhere))
}

/// The places where the person is supposed to be at `now` (Unix seconds): those of an errand under
/// way, or ticked less than `STILL_THERE` ago. `stop`: an errand's place (`plan::Planned::stop`),
/// "" for none.
pub fn supposed_at<'a>(tasks: &[Task], now: i64, stop: impl Fn(&Task) -> &'a str) -> BTreeSet<&'a str> {
    use crate::tasks::Status;
    let there = |t: &&Task| match t.status {
        Status::InProcess => true,
        Status::Completed => t.completed.is_some_and(|at| at <= now && now - at < STILL_THERE),
        _ => false,
    };
    tasks.iter().filter(there).map(stop).filter(|key| !key.is_empty()).collect()
}

/// Each errand after the last one of its key already in the list, everything else in its place;
/// `key`: "" for what is not gathered; `waits(a, b)`: a waits for b. A step is never moved before
/// one it waits for: it stays where it was.
pub fn gather<T>(list: Vec<T>, key: impl Fn(&T) -> String, waits: impl Fn(&T, &T) -> bool) -> Vec<T> {
    let mut out: Vec<(String, T)> = Vec::with_capacity(list.len());
    for item in list {
        let own = key(&item);
        let after = if own.is_empty() { None } else { out.iter().rposition(|(k, _)| *k == own) };
        match after {
            Some(at) if !out[at + 1..].iter().any(|(_, crossed)| waits(&item, crossed)) => out.insert(at + 1, (own, item)),
            _ => out.push((own, item)),
        }
    }
    out.into_iter().map(|(_, item)| item).collect()
}

/// The minutes to add before a stop's first step and after its last: the rough way from home and
/// back when it can be told (`at`: their places' points), else the flat leg; none on a side whose
/// time is typed (`Task::margins`), which the step's own minutes hold already.
pub fn legs(first: Margins, last: Margins, at: (Option<Point>, Option<Point>), known: &Known) -> (u32, u32) {
    let way = |point: Option<Point>| known.from_home(point).unwrap_or(known.leg);
    (if first.before > 0 { 0 } else { way(at.0) }, if last.after > 0 { 0 } else { way(at.1) })
}

/// A thing of a day that has a place: when, where, and whether it keeps a way (a journey, a typed
/// margin, a leg) before and after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Held {
    pub start: i64,
    pub end: i64,
    pub spot: Spot,
    /// Its point; None unknown.
    pub point: Option<Point>,
    pub before: bool,
    pub after: bool,
    /// The rough way kept before and after it (`Known::bands`), seconds; it gives way to a stop on it.
    pub band: (i64, i64),
}

/// Whether a stop at `spot`, from `start` to `end`, would stand between two other places: the
/// nearest thing with a place on each side is elsewhere, at another key, and keeps no way, rough
/// or said, on the side that faces the stop. Nothing on a side, or one of the person's places: the base.
pub fn between_others(held: &[Held], start: i64, end: i64, spot: &Spot) -> bool {
    let other = |h: &Held, way: bool| !way && h.spot != Spot::Base && !h.spot.same(spot);
    let before = held.iter().filter(|h| h.end <= start).max_by_key(|h| h.end);
    let after = held.iter().filter(|h| h.start >= end).min_by_key(|h| h.start);
    before.is_some_and(|h| other(h, h.after || h.band.1 > 0)) && after.is_some_and(|h| other(h, h.before || h.band.0 > 0))
}

/// The stretches both lists hold, their bounds included.
pub fn both(a: &[(i64, i64)], b: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = a.iter().flat_map(|&(from, to)| b.iter().map(move |&(f, t)| (from.max(f), to.min(t)))).filter(|(from, to)| from <= to).collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(own: &[&str], towns: &[&str]) -> Known {
        Known { own: own.iter().map(|w| crate::communes::key(w)).collect(), towns: towns.iter().map(|w| crate::communes::key(w)).collect(), leg: FLAT_LEG, ..Known::default() }
    }

    fn at_card(uid: &str) -> Place {
        Place { contact: uid.into(), ..Place::default() }
    }

    /// Rule 1: a card's address, the type « Going out », words that name none of the person's
    /// places; never a call, one of their places by pointer or by words, nor a step with no place.
    #[test]
    fn what_an_errand_is() {
        let known = known(&["home", "Maison", "3 rue des Essais, 99999 Exempleville"], &[]);
        let of = |task: Task| errand_of(&task, &known);
        assert_eq!(of(Task { place: at_card("sioul:contact/shop"), location: "2 rue du Test".into(), ..Task::default() }), Some(Errand::Card));
        assert_eq!(of(Task { kind: "out".into(), ..Task::default() }), Some(Errand::Out));
        assert_eq!(of(Task { location: "Exemple Market".into(), ..Task::default() }), Some(Errand::Words));
        assert_eq!(of(Task { kind: "call".into(), place: at_card("sioul:contact/shop"), ..Task::default() }), None);
        assert_eq!(of(Task { kind: "out".into(), place: Place { mine: vec!["home".into()], ..Place::default() }, ..Task::default() }), None);
        assert_eq!(of(Task { location: "maison".into(), ..Task::default() }), None);
        assert_eq!(of(Task { location: "3, Rue des Essais 99999 EXEMPLEVILLE".into(), ..Task::default() }), None);
        assert_eq!(of(Task { kind: "make".into(), ..Task::default() }), None);
        assert_eq!(of(Task { location: "https://visio.example.org/r/a".into(), ..Task::default() }), None, "a link is no place");
    }

    /// The person's own time for a pair replaces the rough one, both ways round, by that way alone;
    /// not rounded, and said even where the rough one is not; each two points name their pair.
    #[test]
    fn the_person_s_own_times_replace_the_rough_ones() {
        let travel = crate::config::TravelSettings { way: Some("bike".into()), ..Default::default() };
        let paces = Way::ALL.into_iter().filter_map(|w| Pace::by(w, &travel)).collect();
        let north = |km: f64| Point::at(45.0 + km * 0.008_993_2, 6.0, false).unwrap();
        let points: BTreeMap<String, Point> = [("words:shop".to_string(), north(4.0)), ("words:pool".into(), north(9.0)), ("words:far".into(), north(80.0))].into();
        let mut ways = crate::ways::Ways::default();
        let pair = |a: &str, b: &str| crate::ways::pair(a, b).unwrap();
        ways.say(&pair(crate::ways::HOME, "words:shop"), Way::Bike, Some(33), None);
        ways.say(&pair("words:pool", "words:shop"), Way::Car, Some(7), None);
        ways.say(&pair(crate::ways::HOME, "words:far"), Way::Bike, Some(170), None);
        let known = Known { pace: Pace::of(&travel), paces, base: Some(north(0.0)), points, ..Known::default() }.timed(&ways);
        let at = |key: &str| known.points.get(key).copied();
        assert_eq!((known.minutes(known.base, at("words:shop")), known.minutes(at("words:shop"), known.base)), (Some(33), Some(33)));
        assert_eq!(known.minutes(at("words:shop"), at("words:pool")), Some(30), "said by car: by bicycle, the rough one");
        assert_eq!(known.by(Some(Way::Car)).minutes(at("words:pool"), at("words:shop")), Some(7));
        assert_eq!(known.minutes(known.base, at("words:far")), Some(170));
        let named = known.pair(at("words:shop"), known.base).unwrap();
        assert_eq!(named, "home | words:shop");
        assert_eq!(known.apart(&named).map(|m| (m + 50) / 100), Some(40));
        assert_eq!(known.apart("home | words:nowhere"), None);
    }

    /// Rule 2: the same words folded are one place; a card by either form of its pointer is one;
    /// a town's name alone is elsewhere and equal to nothing.
    #[test]
    fn places_are_one_or_not() {
        let known = known(&[], &["Exempleville"]);
        let words = |w: &str| key_of(&Place::default(), w, &known).unwrap();
        assert!(words("Exemple Market").same(&words("  exemple-MARKET ")));
        assert!(!words("Exemple Market").same(&words("Another market")));
        assert_eq!(words("Exempleville"), Spot::Somewhere);
        assert!(!words("Exempleville").same(&words("Exempleville")));
        let card = |c: &str| key_of(&at_card(c), "", &known).unwrap();
        assert!(card("sioul:contact/shop").same(&card("urn:uuid:shop")), "{:?} {:?}", card("sioul:contact/shop"), card("urn:uuid:shop"));
        assert_eq!(key_of(&Place::default(), " ", &known), None);
    }

    /// The shipped table says which words are a town's name alone, with its postal code or not.
    #[test]
    fn a_town_is_found_among_the_words() {
        let known = Known::of(BTreeSet::new(), Some(500), ["Grenoble", "38000 Grenoble", "Exemple Market, Grenoble", "12 rue des Essais"]);
        assert_eq!(known.towns, [crate::communes::key("Grenoble"), crate::communes::key("38000 Grenoble")].into());
        assert_eq!(known.leg, LONGEST_LEG);
        let own = Known::of(["grenoble".to_string()].into(), None, ["Grenoble"]);
        assert!(own.towns.is_empty() && own.leg == FLAT_LEG);
    }

    /// Rule 3: each errand joins the first of its key, the rest keeps its order; none moves before
    /// what it waits for.
    #[test]
    fn errands_of_one_place_are_gathered() {
        let key = |s: &&str| s.split_once(':').map(|(k, _)| k.to_string()).unwrap_or_default();
        let list = vec!["m:one", "home", "p:post", "m:two", "desk", "p:parcel", "m:three"];
        assert_eq!(gather(list.clone(), key, |_, _| false), ["m:one", "m:two", "m:three", "home", "p:post", "p:parcel", "desk"]);
        let held = gather(list, key, |a, b| *a == "m:two" && *b == "home");
        assert_eq!(held, ["m:one", "home", "p:post", "p:parcel", "m:two", "m:three", "desk"]);
    }

    /// Rule 5: between two other places, whatever the room; never beside the base, a way kept on
    /// the facing side, or the same place.
    #[test]
    fn a_stop_between_two_other_places() {
        let spot = |s: &str| Spot::At(s.into());
        let held = |start: i64, end: i64, spot: Spot, before: bool, after: bool| Held { start, end, spot, before, after, ..Held::default() };
        let day = [held(0, 10, spot("a"), false, false), held(100, 110, Spot::Somewhere, false, false)];
        assert!(between_others(&day, 20, 30, &spot("b")));
        assert!(!between_others(&day, 20, 30, &spot("a")), "the same place on a side");
        assert!(!between_others(&day, 120, 130, &spot("b")), "nothing after: the base");
        assert!(!between_others(&[held(0, 10, spot("a"), false, true), day[1].clone()], 20, 30, &spot("b")), "a way back is kept");
        assert!(!between_others(&[day[0].clone(), held(100, 110, spot("c"), true, false)], 20, 30, &spot("b")), "a way there is kept");
        assert!(!between_others(&[day[0].clone(), held(50, 60, Spot::Base, false, false), day[1].clone()], 20, 30, &spot("b")), "home comes next");
    }

    /// Rule 4: typed time wins on its side.
    #[test]
    fn a_typed_side_has_no_flat_leg() {
        let known = known(&[], &[]);
        assert_eq!(legs(Margins::default(), Margins::default(), (None, None), &known), (20, 20));
        assert_eq!(legs(Margins { before: 10, after: 0 }, Margins { before: 10, after: 0 }, (None, None), &known), (0, 20));
        assert_eq!(both(&[(0, 10), (20, 30)], &[(5, 25)]), [(5, 10), (20, 25)]);
    }

    /// Kilometres north of home, exact or a town's centre.
    fn at_km(km: f64, coarse: bool) -> Option<Point> {
        Point::at(45.0 + km * 0.008_993_2, 6.0, coarse)
    }

    fn by_bike() -> Known {
        let travel = crate::config::TravelSettings { way: Some("bike".into()), ..Default::default() };
        Known { leg: FLAT_LEG, pace: Pace::of(&travel), base: at_km(0.0, false), ..Known::default() }
    }

    /// The straight line, half as long again, at the way's speed, up to the next five minutes; two
    /// points in one town, one unknown, or too far: nobody can tell.
    #[test]
    fn the_minutes_between_two_places() {
        let known = by_bike();
        let ways = |km: f64| known.from_home(at_km(km, false));
        assert_eq!((ways(0.0), ways(0.3), ways(2.5), ways(6.0), ways(-6.0)), (Some(0), Some(5), Some(15), Some(40), Some(40)));
        assert_eq!(ways(30.0), None, "three hours of bicycle: another way, which a journey says");
        assert_eq!(known.from_home(None), None);
        assert_eq!(known.from_home(at_km(2.0, true)), None, "a town's centre so near says nothing");
        assert_eq!(known.from_home(at_km(8.0, true)), Some(50));
        assert_eq!(known.minutes(at_km(8.0, true), at_km(8.0, true)), None, "inside one town: unknown, never zero");
        assert_eq!(Known { pace: None, ..by_bike() }.from_home(at_km(6.0, false)), None);
        // No way said, or one whose hours are the person's to say; a speed of one's own.
        let pace = |way: &str, bike: Option<u32>| Pace::of(&crate::config::TravelSettings { way: Some(way.into()), speed: crate::config::SpeedSettings { bike, ..Default::default() }, ..Default::default() });
        assert_eq!((Pace::of(&crate::config::TravelSettings::default()), pace("train", None), pace("boat", None)), (None, None, None));
        assert_eq!(Known { pace: pace("bike", Some(30)), ..by_bike() }.from_home(at_km(6.0, false)), Some(20));
    }

    /// The wind is counted by bicycle alone, on a ride long enough, and never in the person's own time.
    #[test]
    fn the_wind_leaves_the_person_s_own_time() {
        let blow = crate::weather::Hour { at: 0, temperature: 8.0, rain: None, code: 3, day: true, precipitation: None, gusts: None, wind: Some(30.0), wind_from: Some(0.0) };
        let forecast = crate::weather::Forecast { hours: vec![blow], ..Default::default() };
        let windy = |known: Known| Known { winds: crate::ridewind::Winds::of(Some(&forecast), Some((45.0, 6.0)), 0), ..known };
        let known = windy(by_bike());
        let (home, far, near) = (known.base, at_km(5.0, false), at_km(0.5, false));
        let ride = |known: &Known, to| (known.minutes(home, to), known.minutes_at(home, to, Ride::From(0)));
        assert_eq!(ride(&known, far), (Some(30), Some(50)));
        assert_eq!(known.minutes_at(far, home, Ride::Home(0)), Some(30), "26 minutes, up to the next five");
        assert_eq!(ride(&known, near), (Some(5), Some(5)));
        assert_eq!(ride(&known.still(), far), (Some(30), Some(30)));
        assert_eq!(known.minutes_at(home, None, Ride::From(0)), None);
        let pace = |way: &str| Pace::of(&crate::config::TravelSettings { way: Some(way.into()), ..Default::default() });
        for way in ["walk", "car"] {
            let (rough, blown) = ride(&Known { pace: pace(way), ..known.clone() }, far);
            assert!(rough.is_some() && rough == blown, "{way}");
        }
        // Said by the person, or learnt from the journeys they planned.
        let (one, other) = (Point { id: 1, ..home.unwrap() }, Point { id: 2, ..far.unwrap() });
        let own = Known { own_times: [(("bike", 1, 2), 33)].into(), ..known };
        assert_eq!(own.minutes_at(Some(one), Some(other), Ride::From(0)), Some(33));
    }

    /// A stop joins a trip where it adds least, under half of its own way there and back and a
    /// quarter of an hour; the other way, never.
    #[test]
    fn what_joins_a_trip() {
        let known = by_bike();
        let (home, dinner) = (at_km(0.0, false), at_km(-8.0, false));
        let joins = |km: f64| known.joins(home, dinner, &[], at_km(km, false).unwrap()).map(|(at, _)| at);
        assert_eq!((joins(-6.0), joins(-9.0), joins(1.5), joins(-12.0)), (Some(0), Some(0), None, None));
        let trip = [at_km(2.0, false).unwrap(), at_km(6.0, false).unwrap()];
        assert_eq!(known.joins(home, home, &trip, at_km(4.0, false).unwrap()).map(|(at, _)| at), Some(1));
        let mixed = [trip[1], at_km(2.0, false).unwrap(), at_km(4.0, false).unwrap()];
        assert_eq!(known.orders(home, at_km(8.0, false), &mixed)[0], [1, 2, 0]);
        assert_eq!(known.orders(home, home, &mixed).len(), 6);
    }
}
