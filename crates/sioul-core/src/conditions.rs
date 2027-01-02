// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A task's conditions beside its place (docs/tasks.md, "When: in daylight,
//! in dry weather"): « De jour » (in daylight) and « Par temps sec » (in
//! dry weather), with « sec encore N h après » (still dry so long after it,
//! for windows or laundry that must dry). They hold together (AND) with the
//! task's place.
//!
//! - **Written** as concept lines (RFC 9253, `tasks::concept_line`),
//!   `…/sioul/needs/daylight` and `…/sioul/needs/dry`, and the time after
//!   as `X-SIOUL-DRY-AFTER:PT4H`. An older device keeps them and ignores
//!   them: the task may be laid in the rain there, nothing is lost.
//! - **Daylight** is computed on the device from the place's point
//!   (`sun_times`, the sunrise equation; no request), less a margin of 30
//!   minutes at each end.
//! - **Dry** reads the forecast Sioul already asks every 30 minutes
//!   (`weather::Forecast`): hour by hour within its 72 hours, by the day for
//!   the six days after, nothing beyond. Its thresholds (`DryLimits`): a
//!   chance of rain under 30 %, no rain falling, 3 °C or more, gusts under 40
//!   km/h. No forecast, or one older than 12 hours: nothing is held back
//!   (`Fit::Unknown`).

use crate::weather::Forecast;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// The concept of a task done in daylight.
pub const DAYLIGHT_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/daylight";

/// The concept of a task done in dry weather.
pub const DRY_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/dry";

/// How long it must stay dry after the task (`PT4H`).
pub const DRY_AFTER: &str = "X-SIOUL-DRY-AFTER";

/// The margin kept inside daylight at each end, in minutes.
pub const DAYLIGHT_MARGIN: i64 = 30;

/// A forecast older than this says nothing (seconds).
pub const FORECAST_STALE: i64 = 12 * 3600;

/// What « dry » means, set once (Tasks ⚙ ▸ « Par temps sec »).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DryLimits {
    /// The chance of rain must be under it, percent.
    pub rain_chance: u8,
    /// The rain falling must be at most this, mm in the hour.
    pub rain_mm: f32,
    /// The temperature must be at least this, °C.
    pub min_temperature: f32,
    /// The gusts must be under this, km/h.
    pub gusts: f32,
}

impl Default for DryLimits {
    fn default() -> DryLimits {
        DryLimits { rain_chance: 30, rain_mm: 0.0, min_temperature: 3.0, gusts: 40.0 }
    }
}

/// Whether an hour of forecast is dry by these limits: its rain and gusts
/// (`sky_is_dry`) and its temperature.
pub fn hour_is_dry(hour: &crate::weather::Hour, limits: &DryLimits) -> bool {
    sky_is_dry(hour, limits) && hour.temperature >= limits.min_temperature
}

/// Whether the hour that ends at a stamp is dry by its rain, its chance of
/// rain and its gusts. Open-Meteo gives these three for the hour before
/// the stamp (« Preceding hour sum / probability / max », its forecast
/// documentation, read 23 December 2026); the temperature is the instant's.
fn sky_is_dry(hour: &crate::weather::Hour, limits: &DryLimits) -> bool {
    hour.rain.unwrap_or(0) < limits.rain_chance && hour.precipitation.unwrap_or(0.0) <= limits.rain_mm && hour.gusts.unwrap_or(0.0) < limits.gusts
}

/// An hour whose model says neither a chance of rain nor rain falling
/// tells nothing of the rain (review 19, R19-8.3).
pub fn rain_unsaid(hour: &crate::weather::Hour) -> bool {
    hour.rain.is_none() && hour.precipitation.is_none()
}

/// Whether a day of forecast is dry by these limits (days 4 to 9): its
/// highest chance of rain under the threshold, no rain summed, its gusts under.
pub fn day_is_dry(day: &crate::weather::Day, limits: &DryLimits) -> bool {
    day.rain.unwrap_or(0) < limits.rain_chance && day.rain_sum.unwrap_or(0.0) <= limits.rain_mm && day.gusts.unwrap_or(0.0) < limits.gusts
}

/// Whether a time can take a task, by one condition or all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    Yes,
    /// It rains, or will, then (by the hour or the day).
    Wet,
    /// Out of daylight.
    Dark,
    /// Nothing known (no forecast, too far, no point): nothing held back.
    Unknown,
}

/// Dry from `start` to `end` and `after` seconds beyond (Unix seconds),
/// in `forecast` read at `now`: hour by hour where the hours reach, else by
/// the day for each day it covers, else unknown.
pub fn dry_between(forecast: Option<&Forecast>, start: i64, end: i64, after: i64, now: i64, limits: &DryLimits, zone: &jiff::tz::TimeZone) -> Fit {
    let Some(forecast) = forecast.filter(|f| now.saturating_sub(f.fetched) <= FORECAST_STALE) else { return Fit::Unknown };
    let until = end.saturating_add(after.max(0)).max(start + 1);
    // A stamp covers the hour that ends at it (Open-Meteo's rain, chance and gusts are the
    // preceding hour's: review 19, R19-3): the forecast reaches `until` when its last stamp does.
    let last_stamp = forecast.hours.last().map(|h| h.at);
    if last_stamp.is_some_and(|last| until <= last) {
        let covering: Vec<&crate::weather::Hour> = forecast.hours.iter().filter(|h| h.at > start && h.at - 3600 < until).collect();
        if covering.is_empty() {
            return Fit::Unknown;
        }
        if covering.iter().any(|h| !sky_is_dry(h, limits)) {
            return Fit::Wet;
        }
        // The temperature is an instant's: those inside the time, else the covering hours' own.
        let inside: Vec<&&crate::weather::Hour> = covering.iter().filter(|h| h.at >= start && h.at <= until).collect();
        let cold = if inside.is_empty() { covering.iter().any(|h| h.temperature < limits.min_temperature) } else { inside.iter().any(|h| h.temperature < limits.min_temperature) };
        if cold {
            return Fit::Wet;
        }
        return if covering.iter().any(|h| rain_unsaid(h)) { Fit::Unknown } else { Fit::Yes };
    }
    let day = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let (Some(first), Some(last)) = (day(start), day(until - 1)) else { return Fit::Unknown };
    let mut date = first;
    let mut all_known = true;
    loop {
        match forecast.days.iter().find(|d| d.date == date) {
            Some(d) if !day_is_dry(d, limits) => return Fit::Wet,
            Some(d) if d.rain.is_none() && d.rain_sum.is_none() => all_known = false,
            Some(_) => {}
            None => all_known = false,
        }
        if date >= last {
            break;
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    if all_known { Fit::Yes } else { Fit::Unknown }
}

/// Sunrise and sunset on `date` at a point (latitude, longitude in
/// degrees), Unix seconds, by the sunrise equation (the Sun's centre 0.833°
/// under the horizon: refraction and its radius). None in a polar night;
/// the whole day (midnight to midnight UTC around the transit) under the
/// midnight sun.
pub fn sun_times(date: Date, latitude: f64, longitude: f64) -> Option<(i64, i64)> {
    let noon = date.to_datetime(jiff::civil::time(12, 0, 0, 0)).to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp().as_second();
    let julian = noon as f64 / 86_400.0 + 2_440_587.5;
    let n = (julian - 2_451_545.0 + 0.0008).round();
    let mean_noon = n - longitude / 360.0;
    let anomaly = (357.5291 + 0.985_600_28 * mean_noon).rem_euclid(360.0).to_radians();
    let centre = 1.9148 * anomaly.sin() + 0.0200 * (2.0 * anomaly).sin() + 0.0003 * (3.0 * anomaly).sin();
    let ecliptic = (anomaly.to_degrees() + centre + 180.0 + 102.9372).rem_euclid(360.0).to_radians();
    let transit = 2_451_545.0 + mean_noon + 0.0053 * anomaly.sin() - 0.0069 * (2.0 * ecliptic).sin();
    let declination = (ecliptic.sin() * 23.4397_f64.to_radians().sin()).asin();
    let phi = latitude.to_radians();
    let cos_hour = ((-0.833_f64).to_radians().sin() - phi.sin() * declination.sin()) / (phi.cos() * declination.cos());
    let unix = |j: f64| ((j - 2_440_587.5) * 86_400.0).round() as i64;
    if cos_hour > 1.0 {
        return None;
    }
    if cos_hour < -1.0 {
        return Some((unix(transit - 0.5), unix(transit + 0.5)));
    }
    let half = cos_hour.acos().to_degrees() / 360.0;
    Some((unix(transit - half), unix(transit + half)))
}

/// Daylight on `date` at a point, less `DAYLIGHT_MARGIN` at each end: when
/// a task « De jour » may be laid. None when it leaves no time.
pub fn daylight(date: Date, latitude: f64, longitude: f64) -> Option<(i64, i64)> {
    let (rise, set) = sun_times(date, latitude, longitude)?;
    let (from, to) = (rise + DAYLIGHT_MARGIN * 60, set - DAYLIGHT_MARGIN * 60);
    (from < to).then_some((from, to))
}

/// Whether `start`..`end` lies in daylight at a point (`daylight`), the day
/// read in `zone`; unknown without a point.
pub fn in_daylight(start: i64, end: i64, point: Option<(f64, f64)>, zone: &jiff::tz::TimeZone) -> Fit {
    let Some((lat, lon)) = point else { return Fit::Unknown };
    let Ok(at) = jiff::Timestamp::from_second(start) else { return Fit::Unknown };
    let date = at.to_zoned(zone.clone()).date();
    match daylight(date, lat, lon) {
        Some((from, to)) if start >= from && end <= to => Fit::Yes,
        _ => Fit::Dark,
    }
}

/// What a time holds for a task with its conditions: the forecast and the
/// point of the place, the limits, the moment the plan reads them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sky {
    pub forecast: Option<Forecast>,
    /// The point the forecast and the light are for (the home's).
    pub point: Option<(f64, f64)>,
    pub limits: DryLimits,
    pub now: i64,
}

/// Whether `start`..`end` can take `task` by its conditions (daylight, dry
/// with its time after), all together: the first that fails; `Yes` when
/// every one holds or it asks none; `Unknown` when one cannot be told and
/// none fails (nothing held back).
pub fn fits(task: &crate::tasks::Task, start: i64, end: i64, sky: &Sky, zone: &jiff::tz::TimeZone) -> Fit {
    let mut unknown = false;
    if task.daylight {
        match in_daylight(start, end, sky.point, zone) {
            Fit::Unknown => unknown = true,
            Fit::Yes => {}
            other => return other,
        }
    }
    if task.dry {
        match dry_between(sky.forecast.as_ref(), start, end, i64::from(task.dry_after) * 60, sky.now, &sky.limits, zone) {
            Fit::Unknown => unknown = true,
            Fit::Yes => {}
            other => return other,
        }
    }
    if unknown { Fit::Unknown } else { Fit::Yes }
}

/// The step between two looks ahead at the sky, seconds.
const LOOK_STEP: i64 = 15 * 60;

/// How far ahead the sky is looked at for Now's words: the hourly forecast's reach.
const LOOK_AHEAD: i64 = 72 * 3600;

/// Until when a task's conditions hold from `from` on, each it asks
/// (conditions §3, Now's line « Sec jusqu'à 15:00 · jour jusqu'à 16:25 »):
/// dry until (None when not asked, unknown, or beyond the forecast's
/// hours), daylight until (None when not asked or unknown).
pub fn holds_until(task: &crate::tasks::Task, from: i64, sky: &Sky, zone: &jiff::tz::TimeZone) -> (Option<i64>, Option<i64>) {
    let light = task.daylight.then_some(sky.point).flatten().and_then(|(lat, lon)| {
        let date = jiff::Timestamp::from_second(from).ok()?.to_zoned(zone.clone()).date();
        daylight(date, lat, lon).filter(|(start, end)| *start <= from && from < *end).map(|(_, end)| end)
    });
    let dry = if task.dry {
        // Until the first wet quarter: an hour that cannot be told holds nothing back and never
        // ends the run (review 20, R20-7); no wet quarter within the forecast's hours, nothing said.
        let mut at = from;
        let mut wet = None;
        while at < from + LOOK_AHEAD {
            if dry_between(sky.forecast.as_ref(), at, at + LOOK_STEP, 0, sky.now, &sky.limits, zone) == Fit::Wet {
                wet = Some(at);
                break;
            }
            at += LOOK_STEP;
        }
        wet.filter(|w| *w > from)
    } else {
        None
    };
    (dry, light)
}

/// The first moment from `from` on, within the forecast's hours, when a
/// task of `minutes` fits by its conditions (`fits` not Wet nor Dark); None
/// when none comes so soon.
pub fn next_fit(task: &crate::tasks::Task, from: i64, minutes: u32, sky: &Sky, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let length = i64::from(minutes.max(1)) * 60;
    let mut at = from;
    while at < from + LOOK_AHEAD {
        if !matches!(fits(task, at, at + length, sky, zone), Fit::Wet | Fit::Dark) {
            return Some(at);
        }
        at = (at.div_euclid(LOOK_STEP) + 1) * LOOK_STEP;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Day, Hour};

    fn utc(date: &str, h: i8, m: i8) -> i64 {
        date.parse::<Date>().unwrap().to_datetime(jiff::civil::time(h, m, 0, 0)).to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
    }

    /// The sunrise equation against published times for Paris (48.8566 N,
    /// 2.3522 E), within six minutes: 21 June 2026 about 03:47 and 19:58 UTC,
    /// 21 December 2026 about 07:42 and 15:56 UTC; a polar night and the
    /// midnight sun at 78° N; daylight less its margins.
    #[test]
    fn sunrise_and_sunset_are_computed_on_the_device() {
        let near = |got: i64, want: i64| (got - want).abs() <= 6 * 60;
        let (rise, set) = sun_times("2026-06-21".parse().unwrap(), 48.8566, 2.3522).unwrap();
        assert!(near(rise, utc("2026-06-21", 3, 47)) && near(set, utc("2026-06-21", 19, 58)), "{rise} {set}");
        let (rise, set) = sun_times("2026-12-21".parse().unwrap(), 48.8566, 2.3522).unwrap();
        assert!(near(rise, utc("2026-12-21", 7, 42)) && near(set, utc("2026-12-21", 15, 56)), "{rise} {set}");
        assert_eq!(sun_times("2026-12-21".parse().unwrap(), 78.2, 15.6), None, "a polar night");
        let (rise, set) = sun_times("2026-06-21".parse().unwrap(), 78.2, 15.6).unwrap();
        assert!(set - rise >= 86_000, "the midnight sun");
        let (from, to) = daylight("2026-12-21".parse().unwrap(), 48.8566, 2.3522).unwrap();
        let (rise, set) = sun_times("2026-12-21".parse().unwrap(), 48.8566, 2.3522).unwrap();
        assert_eq!((from - rise, set - to), (1800, 1800));
        let paris = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        assert_eq!(in_daylight(utc("2026-12-21", 10, 0), utc("2026-12-21", 11, 0), Some((48.8566, 2.3522)), &paris), Fit::Yes);
        assert_eq!(in_daylight(utc("2026-12-21", 16, 0), utc("2026-12-21", 17, 0), Some((48.8566, 2.3522)), &paris), Fit::Dark);
        assert_eq!(in_daylight(utc("2026-12-21", 10, 0), utc("2026-12-21", 11, 0), None, &paris), Fit::Unknown, "no point: nothing held back");
    }

    fn hour(at: i64, rain: u8, mm: f32, temperature: f32, gusts: f32) -> Hour {
        Hour { at, temperature, rain: Some(rain), code: 3, day: true, precipitation: Some(mm), gusts: Some(gusts), wind: None, wind_from: None }
    }

    /// Conditions §1.2 and §6 (the window-cleaning week): hour by hour within
    /// the forecast's hours, the time after included; by the day beyond; no
    /// forecast or a stale one holds nothing back; each threshold counts.
    #[test]
    fn dry_weather_is_read_hour_by_hour_then_by_the_day() {
        let zone = jiff::tz::TimeZone::UTC;
        let first = utc("2026-12-23", 0, 0);
        let mut hours: Vec<Hour> = (0..72).map(|i| hour(first + i * 3600, 10, 0.0, 8.0, 15.0)).collect();
        // Rain on the 23rd from 15:00 to 17:00: the stamps 16:00 and 17:00 (each its hour before).
        for h in hours.iter_mut().filter(|h| h.at > first + 15 * 3600 && h.at <= first + 17 * 3600) {
            (h.rain, h.precipitation) = (Some(80), Some(1.2));
        }
        let days = vec![
            Day { date: "2026-12-27".parse().unwrap(), code: 3, low: 2.0, high: 7.0, rain: Some(10), rain_sum: Some(0.0), gusts: Some(20.0) },
            Day { date: "2026-12-28".parse().unwrap(), code: 61, low: 2.0, high: 7.0, rain: Some(70), rain_sum: Some(4.0), gusts: Some(20.0) },
        ];
        let forecast = Forecast { fetched: first, hours, days, rides: Vec::new() };
        let limits = DryLimits::default();
        let at = |h: i64| first + h * 3600;
        let dry = |start: i64, end: i64, after: i64| dry_between(Some(&forecast), start, end, after, first + 600, &limits, &zone);
        assert_eq!(dry(at(10), at(11), 0), Fit::Yes, "a dry morning");
        assert_eq!(dry(at(13), at(14), 0), Fit::Yes, "dry, nothing after");
        assert_eq!(dry(at(13), at(14), 2 * 3600), Fit::Wet, "it must stay dry two hours after: the rain at 15:00 comes");
        assert_eq!(dry(at(15), at(16), 0), Fit::Wet);
        assert_eq!(dry(at(14), at(15), 0), Fit::Yes, "the stamp 15:00 is the hour from 14:00, dry");
        assert_eq!(dry(at(13), at(14), 3600), Fit::Yes, "dry an hour after: until 15:00");
        assert_eq!(dry(at(17), at(18), 0), Fit::Yes, "the rain ends at 17:00");
        assert_eq!(dry(utc("2026-12-27", 10, 0), utc("2026-12-27", 11, 0), 0), Fit::Yes, "a dry day beyond the hours");
        assert_eq!(dry(utc("2026-12-28", 10, 0), utc("2026-12-28", 11, 0), 0), Fit::Wet, "a wet day");
        assert_eq!(dry(utc("2027-01-20", 10, 0), utc("2027-01-20", 11, 0), 0), Fit::Unknown, "beyond the days: nothing known");
        assert_eq!(dry_between(None, at(10), at(11), 0, first, &limits, &zone), Fit::Unknown, "no forecast");
        assert_eq!(dry_between(Some(&forecast), at(10), at(11), 0, first + 13 * 3600, &limits, &zone), Fit::Unknown, "a forecast 13 hours old");
        for (wet, why) in [(hour(0, 40, 0.0, 8.0, 15.0), "a chance of rain of 40 %"), (hour(0, 10, 0.3, 8.0, 15.0), "rain falling"), (hour(0, 10, 0.0, 2.0, 15.0), "2 °C"), (hour(0, 10, 0.0, 8.0, 45.0), "gusts of 45 km/h")] {
            assert!(!hour_is_dry(&wet, &limits), "{why}");
        }
        // A task asks for both: the first that fails; none asked: yes.
        let sky = Sky { forecast: Some(forecast.clone()), point: Some((48.8566, 2.3522)), limits, now: first + 600 };
        let windows = crate::tasks::Task { daylight: true, dry: true, dry_after: 120, ..crate::tasks::Task::default() };
        assert_eq!(fits(&windows, at(10), at(11), &sky, &zone), Fit::Yes);
        assert_eq!(fits(&windows, at(13), at(14), &sky, &zone), Fit::Wet);
        assert_eq!(fits(&windows, at(18), at(19), &sky, &zone), Fit::Dark);
        assert_eq!(fits(&crate::tasks::Task::default(), at(15), at(16), &sky, &zone), Fit::Yes, "no condition asked");
        assert_eq!(fits(&windows, at(10), at(11), &Sky::default(), &zone), Fit::Unknown, "nothing known: nothing held back");
    }

    /// Conditions §3: Now's words. From 10:00 the windows stay dry until the rain stamped
    /// 16:00 (from 15:00) and in daylight until its end less the margin; asked at 15:00, the
    /// next moment that fits 45 minutes with two hours dry after is after the rain.
    #[test]
    fn now_reads_until_when_the_sky_holds() {
        let zone = jiff::tz::TimeZone::UTC;
        let first = utc("2026-12-23", 0, 0);
        let at = |h: i64| first + h * 3600;
        let hours: Vec<Hour> = (0..72).map(|i| if i == 16 || i == 17 { hour(at(i), 80, 1.0, 8.0, 10.0) } else { hour(at(i), 10, 0.0, 8.0, 10.0) }).collect();
        let sky = Sky { forecast: Some(Forecast { fetched: first, hours, days: Vec::new(), rides: Vec::new() }), point: Some((48.8566, 2.3522)), limits: DryLimits::default(), now: first };
        let windows = crate::tasks::Task { daylight: true, dry: true, dry_after: 120, ..crate::tasks::Task::default() };
        let (dry, light) = holds_until(&windows, at(10), &sky, &zone);
        assert_eq!(dry, Some(at(15)), "dry until the rain from 15:00");
        let (_, end) = daylight("2026-12-23".parse().unwrap(), 48.8566, 2.3522).unwrap();
        assert_eq!(light, Some(end));
        assert_eq!(holds_until(&windows, at(20), &sky, &zone).1, None, "dark: no daylight to say");
        // From 13:00, 45 minutes and two hours after reach the rain; once it ends it is dark: the
        // next fit is the next morning's light.
        let next = next_fit(&windows, at(13), 45, &sky, &zone).unwrap();
        assert!(next > at(24) && next < at(36), "{next}");
        assert_eq!(next_fit(&windows, at(10), 45, &sky, &zone), Some(at(10)));
        assert_eq!(holds_until(&crate::tasks::Task::default(), at(10), &sky, &zone), (None, None), "none asked");
        // Review 20, R20-7: the forecast's hours end at 20:00 with no rain: what comes after cannot be
        // told, holds nothing back, and no time is said; wet now, nothing either.
        let short = Sky { forecast: Some(Forecast { fetched: first, hours: (0..21).map(|i| hour(at(i), 10, 0.0, 8.0, 10.0)).collect(), days: Vec::new(), rides: Vec::new() }), ..sky.clone() };
        assert_eq!(holds_until(&windows, at(10), &short, &zone).0, None, "unknown is no end of the dry run");
        assert_eq!(holds_until(&windows, at(15), &sky, &zone).0, None, "wet now: no « dry until »");
    }

    /// Review 19, R19-3: a stamp holds the rain of the hour that ends at it. Rain stamped
    /// exactly at a task's end makes the task wet; rain stamped at the end of its drying time
    /// does too; the hour stamped at its start is the hour before it, and does not. R19-8.3: an
    /// hour whose model says nothing of the rain is unknown, never dry.
    #[test]
    fn a_forecast_hour_is_the_hour_that_ends_at_its_stamp() {
        let zone = jiff::tz::TimeZone::UTC;
        let first = utc("2026-12-23", 0, 0);
        let at = |h: i64| first + h * 3600;
        let wet_at = |stamp: i64| {
            let hours: Vec<Hour> = (0..72).map(|i| if first + i * 3600 == stamp { hour(first + i * 3600, 90, 2.0, 8.0, 10.0) } else { hour(first + i * 3600, 10, 0.0, 8.0, 10.0) }).collect();
            Forecast { fetched: first, hours, days: Vec::new(), rides: Vec::new() }
        };
        let limits = DryLimits::default();
        let rain_at_end = wet_at(at(15));
        assert_eq!(dry_between(Some(&rain_at_end), at(14), at(15), 0, first, &limits, &zone), Fit::Wet, "rain from 14:00 to 15:00, stamped 15:00");
        assert_eq!(dry_between(Some(&rain_at_end), at(15), at(16), 0, first, &limits, &zone), Fit::Yes, "the stamp 15:00 is the hour before the task");
        let rain_at_dry_end = wet_at(at(17));
        assert_eq!(dry_between(Some(&rain_at_dry_end), at(13), at(14), 3 * 3600, first, &limits, &zone), Fit::Wet, "the last hour of its drying time, 16:00 to 17:00");
        assert_eq!(dry_between(Some(&rain_at_dry_end), at(13), at(14), 2 * 3600, first, &limits, &zone), Fit::Yes);
        // Past the last stamp: by the day, none here: unknown.
        assert_eq!(dry_between(Some(&rain_at_end), at(70), at(72), 0, first, &limits, &zone), Fit::Unknown);
        // Nothing said of the rain.
        let mut unsaid = wet_at(0);
        for h in &mut unsaid.hours {
            (h.rain, h.precipitation) = (None, None);
        }
        assert_eq!(dry_between(Some(&unsaid), at(10), at(11), 0, first, &limits, &zone), Fit::Unknown);
        // Cold at an instant inside the time.
        let mut cold = wet_at(0);
        cold.hours[11].temperature = 1.0;
        assert_eq!(dry_between(Some(&cold), at(10), at(12), 0, first, &limits, &zone), Fit::Wet, "1 °C at 11:00");
    }
}
