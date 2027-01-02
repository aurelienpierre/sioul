// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2027 Aurélien Pierre

//! The wind on a ride by bicycle (docs/tasks.md, "The wind on a ride"): what
//! a head wind adds to its rough minutes, what a wind in the back takes off,
//! at the hour of that ride, from the forecast kept for the weather
//! (`weather`), nothing more asked of anyone. Every number of the model is
//! here. Pure functions, read by `itinerary::Known::minutes_at`.

use crate::itinerary::Point;
use crate::weather::Forecast;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The power that moves an ordinary rider, watts at the wheel: 20 km/h on the flat with no wind.
pub const WATTS: f64 = 95.0;
/// Half the air's density (1.2 kg/m³) times the drag area of someone sitting upright (0.6 m²): newtons for 1 m/s squared.
pub const DRAG: f64 = 0.36;
/// The tyres' resistance, newtons: 0.6 % of the weight of 90 kg, bicycle and bags with the rider.
pub const ROLLING: f64 = 5.3;
/// The share of a door-to-door time spent riding; lights, crossings and the lock do not feel the wind.
/// 20 km/h on the flat is the 15 km/h door to door of `[travel.speed] bike`.
pub const RIDING: f64 = 0.75;
/// The wind at a rider's height over the forecast's, at 10 m.
pub const AT_RIDER: f64 = 0.6;
/// The share counted of the time a wind in the back takes off a way home; none of it before.
pub const GAIN: f64 = 0.5;
/// A ride never takes less than this times its minutes with no wind, nor more than that.
pub const FLOOR: f64 = 0.85;
pub const CEILING: f64 = 1.75;
/// A ride shorter than this, in minutes, is left as it is.
pub const SHORTEST_RIDE: u32 = 10;
/// Less than so many minutes more or less is nothing.
pub const LEAST: f64 = 2.0;
/// A forecast read again moves the wind of an hour only from so much, km/h at 10 m (`steady`).
pub const STEADY: f64 = 5.0;
/// How far from the forecast's place it still tells a ride's wind, metres.
pub const REACH: f64 = 50_000.0;
/// How long the wind of an hour gone by is kept, seconds: the day drawn keeps its rides as they were.
const KEPT: i64 = 24 * 3600;

/// The wind of one hour as rides are timed by it: the way it comes from, tenths of km/h at 10 m.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blow {
    /// The forecast's stamp, Unix seconds.
    pub at: i64,
    /// How much of it comes from the east, and from the north.
    pub east: i32,
    pub north: i32,
}

/// The hours of a forecast that say their wind and where it comes from.
fn blown(forecast: &Forecast) -> Vec<Blow> {
    let sound = |x: Option<f32>| x.filter(|x| x.is_finite()).map(f64::from);
    forecast
        .hours
        .iter()
        .filter_map(|h| {
            let (speed, from) = (sound(h.wind).filter(|w| *w >= 0.0)? * 10.0, sound(h.wind_from)?.to_radians());
            Some(Blow { at: h.at, east: (speed * from.sin()).round() as i32, north: (speed * from.cos()).round() as i32 })
        })
        .collect()
}

/// The hours a forecast times rides by: as kept beside it, else its own.
fn timing(forecast: &Forecast) -> Vec<Blow> {
    if forecast.rides.is_empty() { blown(forecast) } else { forecast.rides.clone() }
}

/// What a forecast just fetched times rides by, kept beside it (`Forecast::rides`): the wind of each
/// hour as the forecast before had it while the new one is within `STEADY` of it, so that the plan
/// does not move each time; and the hours of the last day that it says no more.
pub fn steady(before: Option<&Forecast>, new: &Forecast) -> Vec<Blow> {
    let was: BTreeMap<i64, Blow> = before.map(timing).unwrap_or_default().into_iter().map(|b| (b.at, b)).collect();
    let near = |a: &Blow, b: &Blow| f64::from(a.east - b.east).hypot(f64::from(a.north - b.north)) < STEADY * 10.0;
    let now = blown(new);
    let first = new.hours.first().map_or(new.fetched, |h| h.at);
    let past = was.range(new.fetched.saturating_sub(KEPT)..).map(|(_, b)| *b).take_while(|b| b.at < first);
    past.chain(now.iter().map(|b| was.get(&b.at).copied().filter(|w| near(w, b)).unwrap_or(*b))).collect()
}

/// The winds the plan times rides by, by hour; none without a forecast, or from one too old.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Winds {
    /// Where the forecast is for.
    place: Option<Point>,
    hours: BTreeMap<i64, Blow>,
}

impl Winds {
    /// From the forecast kept for `place`, read at `now` (Unix seconds).
    pub fn of(forecast: Option<&Forecast>, place: Option<(f64, f64)>, now: i64) -> Winds {
        let place = place.and_then(|(lat, lon)| Point::at(lat, lon, false));
        match forecast.filter(|f| place.is_some() && now.saturating_sub(f.fetched) <= crate::conditions::FORECAST_STALE) {
            Some(forecast) => Winds { place, hours: timing(forecast).into_iter().map(|b| (b.at, b)).collect() },
            None => Winds::default(),
        }
    }

    /// The wind in the face going straight from `from` to `to` in the hour that holds `at`, km/h at
    /// 10 m; under zero, in the back. None when nobody says, or too far from the forecast's place.
    fn ahead(&self, from: Point, to: Point, at: i64) -> Option<f64> {
        let (_, blow) = self.hours.range(..=at).next_back().filter(|(hour, _)| at - **hour < 3600)?;
        let place = self.place?;
        if place.metres(from).max(place.metres(to)) > REACH {
            return None;
        }
        let (east, north) = from.towards(to)?;
        Some((f64::from(blow.east) * east + f64::from(blow.north) * north) / 10.0)
    }

    /// The minutes that the wind makes of `rough`, those of a ride from `from` to `to`; `at`: the
    /// middle of it; `gains`: a wind in the back takes some off. None when it changes nothing.
    pub fn minutes(&self, rough: f64, from: Point, to: Point, at: i64, gains: bool) -> Option<f64> {
        let ahead = self.ahead(from, to, at)?;
        let minutes = rough * times(ahead, gains);
        ((minutes - rough).abs() >= LEAST).then_some(minutes)
    }
}

/// What the time of a ride is multiplied by with `ahead` km/h at 10 m in the face (under zero, in the back).
fn times(ahead: f64, gains: bool) -> f64 {
    let still = speed(0.0);
    let longer = RIDING * (still / speed(ahead * AT_RIDER / 3.6) - 1.0);
    let counted = match longer < 0.0 {
        true if gains => longer * GAIN,
        true => 0.0,
        false => longer,
    };
    (1.0 + counted).clamp(FLOOR, CEILING)
}

/// The speed that `WATTS` hold against the tyres and the air, m/s, `ahead` m/s of wind in the face.
fn speed(ahead: f64) -> f64 {
    let asks = |v: f64| ((v + ahead) * (v + ahead).abs() * DRAG + ROLLING) * v - WATTS;
    // Under it too little at a walk's pace, over it too much: one speed between.
    let (mut low, mut high) = (0.1, 40.0);
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        if asks(middle) < 0.0 { low = middle } else { high = middle }
    }
    low
}

/// "head wind, 5 min more", "wind in your back, 5 min less"; "" for none.
pub fn words(minutes: i32, tr: &crate::i18n::Translator) -> String {
    if minutes == 0 {
        return String::new();
    }
    let mut args = crate::i18n::args();
    args.set("minutes", minutes.unsigned_abs());
    tr.text(if minutes > 0 { "travel-wind-head" } else { "travel-wind-back" }, Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Hour;

    fn hour(at: i64, wind: f32, from: f32) -> Hour {
        Hour { at, temperature: 8.0, rain: None, code: 3, day: true, precipitation: None, gusts: None, wind: Some(wind), wind_from: Some(from) }
    }

    fn forecast(fetched: i64, hours: Vec<Hour>) -> Forecast {
        Forecast { fetched, hours, ..Forecast::default() }
    }

    fn at_km(east: f64, north: f64) -> Point {
        Point::at(45.0 + north * 0.008_993_2, 6.0 + east * 0.008_993_2 / 45.0_f64.to_radians().cos(), false).unwrap()
    }

    const HOME: (f64, f64) = (45.0, 6.0);

    /// The model's own numbers, as the docs say them.
    #[test]
    fn the_wind_s_share_of_a_ride() {
        assert!((speed(0.0) * 3.6 - 20.0).abs() < 0.5, "{}", speed(0.0) * 3.6);
        let percent = |ahead: f64, gains: bool| ((times(ahead, gains) - 1.0) * 100.0).round() as i32;
        assert_eq!([10.0, 15.0, 20.0, 30.0].map(|w| percent(w, false)), [15, 23, 33, 57]);
        assert_eq!([-10.0, -20.0, -30.0].map(|w| percent(w, true)), [-6, -10, -14]);
        assert_eq!([-10.0, -60.0].map(|w| percent(w, false)), [0, 0], "before something, a wind in the back takes nothing off");
        assert_eq!((percent(0.0, false), percent(0.0, true)), (0, 0));
        // Bounded, whatever the storm.
        assert_eq!((times(200.0, true), times(-200.0, true)), (CEILING, FLOOR));
    }

    /// The wind counts by where the ride goes: in the face one way, in the back the other, nothing across.
    #[test]
    fn the_way_says_whether_the_wind_is_in_the_face() {
        let west = Winds::of(Some(&forecast(0, vec![hour(0, 20.0, 270.0)])), Some(HOME), 0);
        let (home, out) = (at_km(0.0, 0.0), at_km(-5.0, 0.0));
        assert!((west.ahead(home, out, 60).unwrap() - 20.0).abs() < 0.2);
        assert!((west.ahead(out, home, 60).unwrap() + 20.0).abs() < 0.2);
        assert!(west.ahead(home, at_km(0.0, 5.0), 60).unwrap().abs() < 0.2);
        assert_eq!(west.ahead(home, home, 60), None, "nowhere to go");
        let minutes = |from, to, gains| west.minutes(30.0, from, to, 60, gains).map(f64::round);
        assert_eq!((minutes(home, out, false), minutes(out, home, true), minutes(out, home, false)), (Some(40.0), Some(27.0), None));
        assert_eq!(west.minutes(5.0, home, out, 60, false), None, "under two minutes more: nothing");
    }

    /// No forecast, one too old, no wind said, an hour it does not hold, a place far from its own: nothing.
    #[test]
    fn nothing_counts_when_nobody_says_the_wind() {
        let (home, out) = (at_km(0.0, 0.0), at_km(-5.0, 0.0));
        let kept = forecast(0, vec![hour(0, 20.0, 270.0)]);
        let ahead = |f: Option<&Forecast>, place, now| Winds::of(f, place, now).ahead(home, out, 3599);
        assert!(ahead(Some(&kept), Some(HOME), crate::conditions::FORECAST_STALE).is_some());
        assert_eq!(ahead(Some(&kept), Some(HOME), crate::conditions::FORECAST_STALE + 1), None);
        assert_eq!((ahead(None, Some(HOME), 0), ahead(Some(&kept), None, 0), ahead(Some(&kept), Some((48.0, 2.0)), 0)), (None, None, None));
        assert_eq!(Winds::of(Some(&kept), Some(HOME), 0).ahead(home, out, 3600), None);
        let unsaid = forecast(0, vec![Hour { wind_from: None, ..hour(0, 20.0, 0.0) }, Hour { wind: Some(f32::NAN), ..hour(3600, 0.0, 0.0) }]);
        assert_eq!(Winds::of(Some(&unsaid), Some(HOME), 0), Winds { place: Point::at(HOME.0, HOME.1, false), hours: BTreeMap::new() });
    }

    /// A forecast read again with almost the same wind leaves each hour as it was, however often;
    /// past `STEADY` from what was kept, the new one; the hours gone by stay a day.
    #[test]
    fn a_forecast_read_again_moves_nothing_for_a_little_wind() {
        let fetch = |fetched: i64, wind: f32, before: Option<&Forecast>| {
            let mut new = forecast(fetched, vec![hour(fetched, wind, 270.0), hour(36_000, wind, 270.0)]);
            new.rides = steady(before, &new);
            new
        };
        let first = fetch(0, 20.0, None);
        let same = fetch(3600, 24.0, Some(&first));
        let at = |f: &Forecast, at: i64| f.rides.iter().find(|b| b.at == at).map(|b| b.east);
        assert_eq!((at(&same, 36_000), at(&same, 3600), at(&same, 0)), (Some(-200), Some(-240), Some(-200)), "the hour gone by kept");
        // Little by little: counted from what was kept, not from the forecast before.
        let more = fetch(7200, 26.0, Some(&same));
        assert_eq!(at(&more, 36_000), Some(-260));
        // Turned without changing its speed.
        let mut turned = forecast(7200, vec![hour(36_000, 20.0, 180.0)]);
        turned.rides = steady(Some(&first), &turned);
        assert_eq!(turned.rides.iter().find(|b| b.at == 36_000).map(|b| (b.east, b.north)), Some((0, -200)));
        assert_eq!(at(&fetch(KEPT + 3600, 20.0, Some(&more)), 3600), Some(-240));
        assert_eq!(at(&fetch(KEPT + 7200, 20.0, Some(&more)), 3600), None, "a day on, gone");
        // Kept by a Sioul that did not keep them: its own hours; and read back as written.
        let older = Forecast { rides: Vec::new(), ..first.clone() };
        assert_eq!(at(&fetch(3600, 23.0, Some(&older)), 36_000), Some(-200));
        let text = serde_json::to_string(&first).unwrap();
        assert_eq!(serde_json::from_str::<Forecast>(&text).unwrap(), first);
        assert!(!serde_json::to_string(&older).unwrap().contains("rides"));
    }

    #[test]
    fn the_wind_of_a_ride_in_words() {
        let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
        assert_eq!((words(5, &en), words(-5, &en), words(0, &en)), ("head wind, 5 min more".into(), "wind in your back, 5 min less".into(), String::new()));
        assert_eq!((words(5, &fr), words(-5, &fr)), ("vent de face, 5 min de plus".into(), "vent dans le dos, 5 min de moins".into()));
    }
}
