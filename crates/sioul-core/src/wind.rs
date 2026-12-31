// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The wind beside the weather (`weather`; docs/weather.md, "The wind"): its
//! speed at 10 m and where it comes from, for whoever plans a ride by whether
//! it is in the face or in the back. Said in words always ("22 km/h, from
//! the west"); an arrow beside them shows where it goes (`Wind::to`), never
//! alone: half the readers would take it the other way. Under `FELT`, a calm
//! wind, which has no direction. The gusts only when they matter
//! (`GUSTS_MATTER`). An hour with no wind known (a forecast kept before the
//! wind was asked for) says nothing, never 0.

use crate::i18n::Translator;
use crate::weather::Hour;
use serde::Serialize;

/// The speed from which a wind is said with its direction, km/h: Beaufort 2,
/// felt on the face, weather vanes turn. Under it, calm.
pub const FELT: i32 = 6;

/// The gusts worth saying, km/h: the least that a dry-weather task waits out
/// by default (`conditions::DryLimits`), and `GUSTS_ABOVE` over the wind.
pub const GUSTS_MATTER: i32 = 40;
/// How far over the wind itself the gusts are news, km/h.
pub const GUSTS_ABOVE: i32 = 10;

/// How steady the direction is over a part of a day for one to be said: the
/// length of the mean of its winds over the mean of their lengths. Two halves
/// at right angles make 0.71.
const STEADY: f32 = 0.75;
/// How far from the mean direction one hour's felt wind may come and the part
/// still have one direction, degrees: an eighth of a turn. A slow turn keeps
/// a long mean and is caught here.
const OFF_MEAN: f32 = 45.0;

/// The eight directions a wind comes from, clockwise from the north, in the
/// words' keys (`wind-from-<id>`).
const FROM: [&str; 8] = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];

/// The wind over an hour or a part of a day, in words.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wind {
    /// "22 km/h, from the west"; "15 – 30 km/h, from the west" over a part of
    /// a day; "Calm wind".
    pub text: String,
    /// "gusts 55 km/h", when they matter; "" otherwise.
    pub gusts: String,
    /// "Wind: 22 km/h, from the west, gusts 55 km/h", for screen readers and tips.
    pub said: String,
    /// Where it goes, for the arrow: degrees clockwise from up (the north), by
    /// 45; none when calm, when no direction is known, or when it turns.
    pub to: Option<u16>,
    /// Under `FELT`, with no gusts that matter: the status line then keeps quiet.
    pub calm: bool,
}

/// The gusts from `at` to the hour after: Open-Meteo stamps them with the
/// hour's end (`Hour::at`), the wind with its instant.
fn gusts_from(kept: &[Hour], at: i64) -> Option<f32> {
    kept.iter().find(|h| h.at == at + 3600)?.gusts.filter(|g| g.is_finite())
}

/// Which of the eight directions a wind comes from: its place in `FROM`.
fn eighth(degrees: f32) -> usize {
    (degrees.rem_euclid(360.0) / 45.0).round() as usize % 8
}

/// The wind over these hours of the forecast kept: one hour's, or a part of
/// a day's, its lowest and highest speeds with the direction it keeps. None
/// when no hour says its wind.
pub fn over(kept: &[Hour], hours: &[&Hour], tr: &Translator) -> Option<Wind> {
    let blown: Vec<(f32, Option<f32>)> = hours.iter().filter_map(|h| Some((h.wind.filter(|w| w.is_finite() && *w >= 0.0)?, h.wind_from.filter(|d| d.is_finite())))).collect();
    let low = blown.iter().map(|(speed, _)| speed.round() as i32).min()?;
    let high = blown.iter().map(|(speed, _)| speed.round() as i32).max()?;
    let gust = hours.iter().filter_map(|h| gusts_from(kept, h.at)).map(|g| g.round() as i32).max().filter(|g| *g >= GUSTS_MATTER && *g >= high + GUSTS_ABOVE);
    let said = |key: &str, name: &str, value: String| {
        let mut args = crate::i18n::args();
        args.set(name, value);
        tr.text(key, Some(&args))
    };
    let gusts = gust.map(|g| said("wind-gusts", "speed", g.to_string())).unwrap_or_default();
    // Calm, unless gusts say otherwise: then the speed alone, still with no direction.
    if high < FELT && gust.is_none() {
        let text = tr.text("wind-calm", None);
        return Some(Wind { said: text.clone(), text, gusts, to: None, calm: true });
    }
    let speed = said("wind-speed", "speed", if low == high { high.to_string() } else { format!("{low} – {high}") });
    let (mut east, mut north, mut whole) = (0.0_f32, 0.0_f32, 0.0_f32);
    for (speed, from) in blown.iter().filter_map(|(s, d)| Some((*s, (*d)?))) {
        east += speed * from.to_radians().sin();
        north += speed * from.to_radians().cos();
        whole += speed;
    }
    let mean = east.atan2(north).to_degrees();
    let off = |from: f32| {
        let turned = (from - mean).rem_euclid(360.0);
        turned.min(360.0 - turned).round()
    };
    let turns = blown.iter().any(|(speed, from)| speed.round() as i32 >= FELT && from.is_some_and(|d| off(d) >= OFF_MEAN));
    let steady = whole > 0.0 && east.hypot(north) / whole >= STEADY && !turns;
    let from = (high >= FELT && steady).then(|| eighth(mean));
    let direction = match from {
        Some(at) => tr.text(&format!("wind-from-{}", FROM[at]), None),
        None if high >= FELT && whole > 0.0 => tr.text("wind-turning", None),
        None => String::new(),
    };
    let text = [speed, direction].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ");
    let all = if gusts.is_empty() { text.clone() } else { format!("{text}, {gusts}") };
    Some(Wind { text, gusts, said: said("wind-said", "wind", all), to: from.map(|at| ((at * 45 + 180) % 360) as u16), calm: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(at: i64, wind: Option<f32>, from: Option<f32>, gusts: Option<f32>) -> Hour {
        Hour { at, temperature: 8.0, rain: None, code: 3, day: true, precipitation: None, gusts, wind, wind_from: from }
    }

    fn one(wind: Option<f32>, from: Option<f32>, gusts_after: Option<f32>, language: &str) -> Option<Wind> {
        // The hour's own stamp carries the gusts of the hour before it: never said for it.
        let kept = [hour(0, wind, from, Some(120.0)), hour(3600, None, None, gusts_after)];
        over(&kept, &[&kept[0]], &Translator::new(language))
    }

    #[test]
    fn a_wind_says_where_it_comes_from_and_shows_where_it_goes() {
        let west = one(Some(22.4), Some(270.0), Some(30.0), "en").unwrap();
        assert_eq!((west.text.as_str(), west.gusts.as_str(), west.said.as_str(), west.to), ("22\u{a0}km/h, from the west", "", "Wind: 22\u{a0}km/h, from the west", Some(90)));
        assert_eq!(one(Some(22.4), Some(270.0), None, "fr").unwrap().text, "22\u{a0}km/h, d’ouest");
        // Each of the eight, at its middle and at both its edges, the north across 360 too.
        for (from, words, to) in [(0.0, "du nord", 180), (359.0, "du nord", 180), (360.0, "du nord", 180), (22.0, "du nord", 180), (23.0, "du nord-est", 225), (90.0, "d’est", 270), (135.0, "du sud-est", 315), (180.0, "du sud", 0), (225.0, "du sud-ouest", 45), (315.0, "du nord-ouest", 135), (338.0, "du nord", 180)] {
            let wind = one(Some(20.0), Some(from), None, "fr").unwrap();
            assert_eq!((wind.text, wind.to), (format!("20\u{a0}km/h, {words}"), Some(to)), "{from}");
        }
    }

    #[test]
    fn a_calm_or_unknown_wind_has_no_direction() {
        let calm = one(Some(5.4), Some(270.0), Some(12.0), "en").unwrap();
        assert_eq!((calm.text.as_str(), calm.said.as_str(), calm.to), ("Calm wind", "Calm wind", None));
        assert_eq!(one(Some(0.0), None, None, "fr").unwrap().text, "Vent calme");
        assert_eq!(one(Some(5.5), Some(270.0), None, "en").unwrap().to, Some(90), "felt from 6");
        // Its direction unknown: the speed alone.
        let bare = one(Some(22.0), None, None, "en").unwrap();
        assert_eq!((bare.text.as_str(), bare.to), ("22\u{a0}km/h", None));
        // Unknown: nothing, never 0, whatever the gusts and the direction.
        assert_eq!(one(None, Some(270.0), Some(80.0), "en"), None);
        assert_eq!(one(Some(f32::NAN), Some(270.0), None, "en"), None);
        assert_eq!(over(&[], &[], &Translator::new("en")), None);
    }

    /// The gusts of the hour that begins, from 40 km/h and 10 over the wind.
    #[test]
    fn gusts_only_when_they_matter() {
        let gusts = |wind: f32, after: f32| one(Some(wind), Some(270.0), Some(after), "en").unwrap();
        assert_eq!(gusts(22.0, 39.0).gusts, "");
        assert_eq!(gusts(35.0, 44.0).gusts, "");
        let strong = gusts(22.0, 55.0);
        assert_eq!((strong.gusts.as_str(), strong.said.as_str()), ("gusts 55\u{a0}km/h", "Wind: 22\u{a0}km/h, from the west, gusts 55\u{a0}km/h"));
        // Gusts over a calm wind (a storm near): said, with no direction.
        let storm = gusts(4.0, 50.0);
        assert_eq!((storm.text.as_str(), storm.gusts.as_str(), storm.to), ("4\u{a0}km/h", "gusts 50\u{a0}km/h", None));
    }

    #[test]
    fn a_part_of_a_day_has_its_range_and_the_direction_it_keeps() {
        let part = |winds: &[(f32, f32)]| {
            let kept: Vec<Hour> = winds.iter().enumerate().map(|(i, (s, d))| hour(i as i64 * 3600, Some(*s), Some(*d), None)).collect();
            over(&kept, &kept.iter().collect::<Vec<_>>(), &Translator::new("en")).unwrap()
        };
        // Either side of the north: the north, not the south their plain mean would make.
        let north = part(&[(10.0, 350.0), (20.0, 10.0), (15.0, 355.0)]);
        assert_eq!((north.text.as_str(), north.to), ("10 – 20\u{a0}km/h, from the north", Some(180)));
        // From the west, then from the east: no one direction.
        let turned = part(&[(20.0, 270.0), (20.0, 270.0), (20.0, 90.0), (18.0, 90.0)]);
        assert_eq!((turned.text.as_str(), turned.to), ("18 – 20\u{a0}km/h, changing direction", None));
        assert_eq!(part(&[(20.0, 180.0), (20.0, 270.0)]).to, None, "a quarter turn");
        assert_eq!(part(&[(2.0, 0.0), (5.0, 180.0)]).text, "Calm wind");
        // A slow turn, a front passing, whose mean stays long.
        let front = part(&[(20.0, 200.0), (20.0, 220.0), (20.0, 240.0), (20.0, 260.0), (20.0, 280.0), (20.0, 300.0)]);
        assert_eq!((front.text.as_str(), front.to), ("20\u{a0}km/h, changing direction", None));
        // Its last hour alone a quarter off.
        assert_eq!(part(&[(20.0, 270.0), (20.0, 270.0), (20.0, 270.0), (20.0, 270.0), (20.0, 270.0), (20.0, 0.0)]).to, None);
        // Within an eighth, or an hour too light to be felt: one direction.
        assert_eq!(part(&[(20.0, 230.0), (20.0, 270.0), (20.0, 305.0)]).to, Some(90));
        assert_eq!(part(&[(20.0, 270.0), (20.0, 270.0), (5.0, 90.0)]).to, Some(90));
    }
}
