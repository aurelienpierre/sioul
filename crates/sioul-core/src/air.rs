// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The air at the weather's place, hour by hour, for someone who rides a
//! bicycle: the European Air Quality Index (the European Environment
//! Agency's, its bands revised on 10 December 2024 after the WHO's 2021
//! guidelines), from Open-Meteo's Air Quality API (Copernicus Atmosphere
//! Monitoring Service forecasts; no key; credited where shown). Its six bands
//! in words (in French, the ATMO index's own: « bon » to « extrêmement
//! mauvais »), and one calm line for the hours to come, whose advice is the
//! health agencies' own: as usual while the air is good or fair; from
//! moderate on, shorter and easier rides (Atmo France), as the EEA's messages
//! ask from that band (docs/weather.md; docs/research.md, finding 98).

use crate::i18n::Translator;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The hourly values asked: the index, each pollutant's own index, and
/// their concentrations (µg/m³).
const HOURLY: &str = "european_aqi,european_aqi_pm2_5,european_aqi_pm10,european_aqi_nitrogen_dioxide,european_aqi_ozone,european_aqi_sulphur_dioxide,pm2_5,pm10,nitrogen_dioxide,ozone,sulphur_dioxide";

/// One hour of the air forecast.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirHour {
    /// Its start, Unix seconds.
    pub at: i64,
    /// The European Air Quality Index: the highest of the pollutants' own.
    pub index: f32,
    /// Fine particles, µg/m³; none when the model does not say.
    #[serde(default)]
    pub pm2_5: Option<f32>,
    #[serde(default)]
    pub pm10: Option<f32>,
    #[serde(default)]
    pub nitrogen_dioxide: Option<f32>,
    #[serde(default)]
    pub ozone: Option<f32>,
    #[serde(default)]
    pub sulphur_dioxide: Option<f32>,
    /// Each pollutant's own index, by the same bands.
    #[serde(default)]
    pub index_pm2_5: Option<f32>,
    #[serde(default)]
    pub index_pm10: Option<f32>,
    #[serde(default)]
    pub index_nitrogen_dioxide: Option<f32>,
    #[serde(default)]
    pub index_ozone: Option<f32>,
    #[serde(default)]
    pub index_sulphur_dioxide: Option<f32>,
}

/// The air forecast kept: its hours from the one it was fetched in, and when.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AirForecast {
    pub fetched: i64,
    pub hours: Vec<AirHour>,
}

/// The six bands of the European Air Quality Index, from the best.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Band {
    Good,
    Fair,
    Moderate,
    Poor,
    VeryPoor,
    ExtremelyPoor,
}

/// What the line says to do, from the health agencies' advice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Advice {
    /// Good or fair: the EEA says "Enjoy your usual outdoor activities", Atmo
    /// France to ride (« Faire une activité physique (marche, vélo…) en extérieur »).
    AsUsual,
    /// Moderate, poor, very poor: Atmo France, « privilégier des trajets courts
    /// et moins intenses pour les déplacements en vélo » and « limiter les
    /// activités physiques intenses »; the EEA, to consider reducing intense
    /// activities outdoors (sensitive people from moderate, everyone from poor).
    Easy,
    /// Extremely poor: the EEA, "Reduce physical activities outdoors"; Atmo
    /// France, that being active outdoors stays possible, shorter and easier.
    Less,
}

impl Band {
    pub const ALL: [Band; 6] = [Band::Good, Band::Fair, Band::Moderate, Band::Poor, Band::VeryPoor, Band::ExtremelyPoor];

    /// The band of an index: 0–20 good, 20–40 fair, 40–60 moderate, 60–80
    /// poor, 80–100 very poor, beyond extremely poor (Open-Meteo interpolates
    /// the index between the bands' limits, so a limit belongs to the band
    /// below it: PM2.5 at 15 µg/m³, the WHO's 24-hour level, is still fair).
    pub fn of(index: f32) -> Band {
        match index {
            i if i <= 20.0 => Band::Good,
            i if i <= 40.0 => Band::Fair,
            i if i <= 60.0 => Band::Moderate,
            i if i <= 80.0 => Band::Poor,
            i if i <= 100.0 => Band::VeryPoor,
            _ => Band::ExtremelyPoor,
        }
    }

    /// "moderate", as data and in the words' keys.
    pub fn id(self) -> &'static str {
        match self {
            Band::Good => "good",
            Band::Fair => "fair",
            Band::Moderate => "moderate",
            Band::Poor => "poor",
            Band::VeryPoor => "very-poor",
            Band::ExtremelyPoor => "extremely-poor",
        }
    }

    /// From moderate on, the agencies' advice for exercise changes: the air is
    /// said in the status line and on the phone's card then, never before.
    pub fn matters(self) -> bool {
        self >= Band::Moderate
    }

    pub fn advice(self) -> Advice {
        match self {
            Band::Good | Band::Fair => Advice::AsUsual,
            Band::Moderate | Band::Poor | Band::VeryPoor => Advice::Easy,
            Band::ExtremelyPoor => Advice::Less,
        }
    }
}

impl Advice {
    pub fn id(self) -> &'static str {
        match self {
            Advice::AsUsual => "as-usual",
            Advice::Easy => "easy",
            Advice::Less => "less",
        }
    }
}

/// The pollutants, as the index names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pollutant {
    Pm2_5,
    Pm10,
    NitrogenDioxide,
    Ozone,
    SulphurDioxide,
}

impl Pollutant {
    /// "nitrogen_dioxide", as Open-Meteo names it.
    pub fn id(self) -> &'static str {
        match self {
            Pollutant::Pm2_5 => "pm2_5",
            Pollutant::Pm10 => "pm10",
            Pollutant::NitrogenDioxide => "nitrogen_dioxide",
            Pollutant::Ozone => "ozone",
            Pollutant::SulphurDioxide => "sulphur_dioxide",
        }
    }

    /// The key of its words: "fine particles (PM2.5)".
    fn key(self) -> &'static str {
        match self {
            Pollutant::Pm2_5 => "air-fine-particles",
            Pollutant::Pm10 => "air-particles",
            Pollutant::NitrogenDioxide => "air-nitrogen-dioxide",
            Pollutant::Ozone => "air-ozone",
            Pollutant::SulphurDioxide => "air-sulphur-dioxide",
        }
    }
}

impl AirHour {
    pub fn band(&self) -> Band {
        Band::of(self.index)
    }

    /// The pollutant whose own index is the highest this hour: the one the
    /// index says. None when the answer gave no pollutant's own index.
    pub fn main(&self) -> Option<Pollutant> {
        [
            (Pollutant::Pm2_5, self.index_pm2_5),
            (Pollutant::Pm10, self.index_pm10),
            (Pollutant::NitrogenDioxide, self.index_nitrogen_dioxide),
            (Pollutant::Ozone, self.index_ozone),
            (Pollutant::SulphurDioxide, self.index_sulphur_dioxide),
        ]
        .into_iter()
        .filter_map(|(p, i)| Some((p, i?)))
        .fold(None, |best: Option<(Pollutant, f32)>, (p, i)| match best {
            Some((_, b)) if b >= i => best,
            _ => Some((p, i)),
        })
        .map(|(p, _)| p)
    }
}

impl AirForecast {
    /// The hour of the forecast nearest to `at`, within an hour and a half
    /// (the global model, outside Europe, has a value every three hours).
    pub fn near(&self, at: i64) -> Option<&AirHour> {
        self.hours.iter().filter(|h| (h.at - at).abs() <= 5400).min_by_key(|h| (h.at - at).abs())
    }

    /// The worst hour among those near the times given, the latest of equals.
    pub fn worst(&self, ats: &[i64]) -> Option<&AirHour> {
        ats.iter().filter_map(|at| self.near(*at)).fold(None, |worst: Option<&AirHour>, h| match worst {
            Some(w) if w.index > h.index => Some(w),
            _ => Some(h),
        })
    }
}

/// Where the air forecast is kept between fetches, in Sioul's state folder.
pub fn cache_in(state: &Path) -> PathBuf {
    state.join("air.json")
}

/// The query for a place, two decimals as the weather's (about a
/// kilometre): three days of hours from this one, times as Unix seconds.
pub fn query(latitude: f64, longitude: f64) -> String {
    format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={latitude:.2}&longitude={longitude:.2}&hourly={HOURLY}&forecast_hours=72&timeformat=unixtime&timezone=auto")
}

#[derive(Deserialize)]
struct Answer {
    hourly: Hourly,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<i64>,
    european_aqi: Vec<Option<f32>>,
    #[serde(default)]
    european_aqi_pm2_5: Vec<Option<f32>>,
    #[serde(default)]
    european_aqi_pm10: Vec<Option<f32>>,
    #[serde(default)]
    european_aqi_nitrogen_dioxide: Vec<Option<f32>>,
    #[serde(default)]
    european_aqi_ozone: Vec<Option<f32>>,
    #[serde(default)]
    european_aqi_sulphur_dioxide: Vec<Option<f32>>,
    #[serde(default)]
    pm2_5: Vec<Option<f32>>,
    #[serde(default)]
    pm10: Vec<Option<f32>>,
    #[serde(default)]
    nitrogen_dioxide: Vec<Option<f32>>,
    #[serde(default)]
    ozone: Vec<Option<f32>>,
    #[serde(default)]
    sulphur_dioxide: Vec<Option<f32>>,
}

/// Reads Open-Meteo's answer: the hours that have an index, a number.
pub fn parse(json: &str, now: i64) -> Result<AirForecast, String> {
    let answer: Answer = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let h = answer.hourly;
    let at = |values: &[Option<f32>], i: usize| values.get(i).copied().flatten().filter(|v| v.is_finite());
    let hours = h
        .time
        .iter()
        .enumerate()
        .filter_map(|(i, time)| {
            Some(AirHour {
                at: *time,
                index: at(&h.european_aqi, i).filter(|v| *v >= 0.0)?,
                pm2_5: at(&h.pm2_5, i),
                pm10: at(&h.pm10, i),
                nitrogen_dioxide: at(&h.nitrogen_dioxide, i),
                ozone: at(&h.ozone, i),
                sulphur_dioxide: at(&h.sulphur_dioxide, i),
                index_pm2_5: at(&h.european_aqi_pm2_5, i),
                index_pm10: at(&h.european_aqi_pm10, i),
                index_nitrogen_dioxide: at(&h.european_aqi_nitrogen_dioxide, i),
                index_ozone: at(&h.european_aqi_ozone, i),
                index_sulphur_dioxide: at(&h.european_aqi_sulphur_dioxide, i),
            })
        })
        .collect();
    Ok(AirForecast { fetched: now, hours })
}

/// A band in a word, beside an hour: "moderate", « dégradé ».
pub fn word(band: Band, tr: &Translator) -> String {
    tr.text(&format!("air-word-{}", band.id()), None)
}

/// A band as the line names it: "Moderate air", « Air dégradé ».
pub fn phrase(band: Band, tr: &Translator) -> String {
    tr.text(&format!("air-{}", band.id()), None)
}

/// A pollutant in words: "fine particles (PM2.5)", « les particules fines (PM2,5) ».
pub fn pollutant(p: Pollutant, tr: &Translator) -> String {
    tr.text(p.key(), None)
}

/// The air over the hours to come, as the window and the phone's card say it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AirLine {
    /// The worst band of the hours looked at.
    pub band: Band,
    /// Its index, rounded.
    pub index: u16,
    pub advice: Advice,
    /// "Moderate air", for the status line.
    pub short: String,
    /// "Moderate air until 13:00: ride easy, on short trips."
    pub line: String,
    /// From moderate on: said in the status line and on the phone's card.
    pub matters: bool,
    /// "Mostly fine particles (PM2.5)."; "" when the answer did not say.
    pub mostly: String,
    /// The pollutant that sets the index at the worst hour, Open-Meteo's name.
    pub main: Option<&'static str>,
    /// "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026".
    pub credit: String,
}

/// The air over the hours `ats` (the hour under way first, then the next
/// ones): the worst of them, and when it holds when it is not all along.
/// While the air is good or fair, the line says it with no hour: riding as
/// usual holds for all of them. From moderate on, it says until when, or
/// from when, the hours that ask for an easy ride last. None when the
/// forecast holds none of these hours.
pub fn line(air: &AirForecast, ats: &[i64], zone: &TimeZone, tr: &Translator) -> Option<AirLine> {
    let hours: Vec<Option<&AirHour>> = ats.iter().map(|at| air.near(*at)).collect();
    let worst = air.worst(ats)?;
    let band = worst.band();
    let advice = band.advice();
    let local = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let mut args = crate::i18n::args();
    args.set("band", phrase(band, tr));
    args.set("advice", tr.text(&format!("air-advice-{}", advice.id()), None));
    let marked: Vec<usize> = hours.iter().enumerate().filter(|(_, h)| h.is_some_and(|h| h.band().matters())).map(|(i, _)| i).collect();
    let key = match (band.matters(), marked.first(), marked.last()) {
        (true, Some(&first), Some(&last)) if first == 0 && last + 1 < ats.len() => {
            args.set("time", local(ats[last + 1]));
            "air-line-until"
        }
        (true, Some(&first), _) if first > 0 => {
            args.set("time", local(ats[first]));
            "air-line-from"
        }
        _ => "air-line",
    };
    let main = worst.main();
    let mostly = main
        .map(|p| {
            let mut args = crate::i18n::args();
            args.set("pollutant", pollutant(p, tr));
            tr.text("air-mostly", Some(&args))
        })
        .unwrap_or_default();
    Some(AirLine {
        band,
        index: worst.index.round().clamp(0.0, f32::from(u16::MAX)) as u16,
        advice,
        short: phrase(band, tr),
        line: tr.text(key, Some(&args)),
        matters: band.matters(),
        mostly,
        main: main.map(Pollutant::id),
        credit: credit(air, zone, tr),
    })
}

/// The credit the data's licences ask for (Open-Meteo, CC BY 4.0; the
/// Copernicus Atmosphere Monitoring Service's, with the year of the data).
pub fn credit(air: &AirForecast, zone: &TimeZone, tr: &Translator) -> String {
    let year = Timestamp::from_second(air.fetched).map(|t| t.to_zoned(zone.clone()).year()).unwrap_or(2026);
    let mut args = crate::i18n::args();
    args.set("year", year.to_string());
    tr.text("air-credit", Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Zoned;

    /// Open-Meteo's answer for Geneva (46.20, 6.15), asked on Monday 14
    /// December 2026 at 10:24 with `query`'s parts: 72 hours from 10:00.
    const SAVED: &str = include_str!("../tests/fixtures/weather/open-meteo-air.json");

    fn at(text: &str) -> i64 {
        text.parse::<Zoned>().unwrap().timestamp().as_second()
    }

    fn hour(at: i64, index: f32) -> AirHour {
        AirHour { at, index, pm2_5: None, pm10: None, nitrogen_dioxide: None, ozone: None, sulphur_dioxide: None, index_pm2_5: None, index_pm10: None, index_nitrogen_dioxide: None, index_ozone: None, index_sulphur_dioxide: None }
    }

    #[test]
    fn a_saved_answer_reads_every_field() {
        let air = parse(SAVED, at("2026-12-14T10:24[Europe/Paris]")).unwrap();
        assert_eq!(air.hours.len(), 72);
        let first = &air.hours[0];
        assert_eq!(first.at, at("2026-12-14T10:00[Europe/Paris]"));
        assert_eq!(
            (first.index, first.pm2_5, first.pm10, first.nitrogen_dioxide, first.ozone, first.index_pm2_5, first.index_ozone),
            (41.0, Some(8.6), Some(11.0), Some(27.5), Some(30.0), Some(27.0), Some(10.0))
        );
        assert!(first.sulphur_dioxide.is_some() && first.index_sulphur_dioxide.is_some() && first.index_pm10.is_some() && first.index_nitrogen_dioxide.is_some());
        // At 10:00 the index is nitrogen dioxide's (41, above fine particles' 27).
        assert_eq!(first.main(), Some(Pollutant::NitrogenDioxide));
        assert_eq!(first.band(), Band::Moderate);
        // Kept and read back the same.
        let kept: AirForecast = serde_json::from_str(&serde_json::to_string(&air).unwrap()).unwrap();
        assert_eq!(kept, air);
        // The query asks for every value read, three days of hours.
        let asked = query(46.2, 6.15);
        assert!(asked.starts_with("https://air-quality-api.open-meteo.com/v1/air-quality?latitude=46.20&longitude=6.15&"), "{asked}");
        for value in ["european_aqi,", "european_aqi_pm2_5", "european_aqi_sulphur_dioxide", ",pm2_5,", ",pm10,", "nitrogen_dioxide", ",ozone,", "sulphur_dioxide&", "forecast_hours=72", "timeformat=unixtime"] {
            assert!(asked.contains(value), "{value}: {asked}");
        }
    }

    #[test]
    fn hours_without_an_index_are_left_out() {
        let json = r#"{"hourly":{"time":[0,3600,7200,10800],"european_aqi":[12,null,-1,30]}}"#;
        let air = parse(json, 5).unwrap();
        assert_eq!(air.hours.iter().map(|h| (h.at, h.index)).collect::<Vec<_>>(), [(0, 12.0), (10800, 30.0)]);
        assert_eq!(air.hours[0].main(), None, "no pollutant's index given: none named");
        assert!(parse("{}", 0).is_err());
    }

    #[test]
    fn the_bands_and_their_limits() {
        let bands: Vec<Band> = [0.0, 20.0, 20.5, 40.0, 41.0, 60.0, 61.0, 80.0, 80.5, 100.0, 101.0, 900.0].into_iter().map(Band::of).collect();
        use Band::*;
        assert_eq!(bands, [Good, Good, Fair, Fair, Moderate, Moderate, Poor, Poor, VeryPoor, VeryPoor, ExtremelyPoor, ExtremelyPoor]);
        assert_eq!(Band::ALL.iter().filter(|b| b.matters()).count(), 4, "from moderate on");
        assert_eq!(Band::ALL.map(Band::advice), [Advice::AsUsual, Advice::AsUsual, Advice::Easy, Advice::Easy, Advice::Easy, Advice::Less]);
        assert_eq!(serde_json::to_value(Band::VeryPoor).unwrap(), "very-poor");
    }

    #[test]
    fn the_nearest_hour_within_an_hour_and_a_half() {
        // The global model gives an hour in three: 0, 3, 6.
        let air = AirForecast { fetched: 0, hours: vec![hour(0, 10.0), hour(3 * 3600, 50.0), hour(6 * 3600, 30.0)] };
        assert_eq!(air.near(3600).map(|h| h.at), Some(0));
        assert_eq!(air.near(2 * 3600).map(|h| h.at), Some(3 * 3600));
        assert_eq!(air.near(8 * 3600).map(|h| h.at), None, "two hours past the last: none");
        assert_eq!(air.worst(&[0, 3600, 4 * 3600]).map(|h| h.index), Some(50.0));
        assert!(air.worst(&[20 * 3600]).is_none());
    }

    /// The words of each band and of each advice, in both languages, with
    /// the hour from or until which the air asks for an easy ride.
    #[test]
    fn the_line_in_words() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let start = at("2026-12-14T10:00[Europe/Paris]");
        let ats: Vec<i64> = (0..5).map(|i| start + i * 3600).collect();
        let air = |indices: [f32; 5]| AirForecast { fetched: start, hours: ats.iter().zip(indices).map(|(at, i)| hour(*at, i)).collect() };
        let en = Translator::new("en");
        let fr = Translator::new("fr");
        let said = |indices: [f32; 5], tr: &Translator| line(&air(indices), &ats, &zone, tr).unwrap();
        // Good, then fair: as usual, with no hour; not said in the status line.
        let calm = said([10.0, 12.0, 25.0, 30.0, 18.0], &en);
        assert_eq!((calm.band, calm.matters, calm.line.as_str(), calm.short.as_str()), (Band::Fair, false, "Fair air: ride as usual.", "Fair air"));
        assert_eq!(said([10.0, 12.0, 25.0, 30.0, 18.0], &fr).line, "Air moyen\u{202f}: roulez comme d’habitude.");
        assert_eq!(said([5.0; 5], &fr).line, "Air bon\u{202f}: roulez comme d’habitude.");
        // Moderate all along.
        let all = said([45.0, 50.0, 41.0, 55.0, 60.0], &en);
        assert_eq!((all.band, all.matters, all.index, all.line.as_str()), (Band::Moderate, true, 60, "Moderate air: ride easy, on short trips."));
        assert_eq!(said([45.0, 50.0, 41.0, 55.0, 60.0], &fr).line, "Air dégradé\u{202f}: roulez tranquille, sur des trajets courts.");
        // Moderate now, fair from 12:00.
        assert_eq!(said([45.0, 42.0, 30.0, 25.0, 20.0], &en).line, "Moderate air until 12:00: ride easy, on short trips.");
        assert_eq!(said([45.0, 42.0, 30.0, 25.0, 20.0], &fr).line, "Air dégradé jusqu’à 12:00\u{202f}: roulez tranquille, sur des trajets courts.");
        // Fair now, poor from 13:00.
        assert_eq!(said([30.0, 35.0, 38.0, 65.0, 70.0], &en).line, "Poor air from 13:00: ride easy, on short trips.");
        assert_eq!(said([30.0, 35.0, 38.0, 65.0, 70.0], &fr).line, "Air mauvais à partir de 13:00\u{202f}: roulez tranquille, sur des trajets courts.");
        // Very poor, extremely poor: the words of each.
        assert_eq!(said([90.0; 5], &fr).short, "Air très mauvais");
        let worst = said([120.0; 5], &en);
        assert_eq!((worst.advice, worst.line.as_str()), (Advice::Less, "Extremely poor air: ride less, short and easy."));
        assert_eq!(said([120.0; 5], &fr).line, "Air extrêmement mauvais\u{202f}: roulez moins, court et tranquille.");
        // Each band's word beside an hour, in both languages.
        assert_eq!(Band::ALL.map(|b| word(b, &en)), ["good", "fair", "moderate", "poor", "very poor", "extremely poor"]);
        assert_eq!(Band::ALL.map(|b| word(b, &fr)), ["bon", "moyen", "dégradé", "mauvais", "très mauvais", "extrêmement mauvais"]);
        // No hour of the forecast among those looked at: nothing said.
        assert!(line(&air([10.0; 5]), &[start + 30 * 3600], &zone, &en).is_none());
    }

    #[test]
    fn what_sets_the_index_and_the_credit() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let air = parse(SAVED, at("2026-12-14T10:24[Europe/Paris]")).unwrap();
        let hours = |day: u8, from: u8| -> Vec<i64> { (from..from + 5).map(|h| at(&format!("2026-12-{day}T{h:02}:00[Europe/Paris]"))).collect() };
        // Monday from 10:00: nitrogen dioxide makes it moderate (41) at 10:00 alone.
        let morning = line(&air, &hours(14, 10), &zone, &Translator::new("en")).unwrap();
        assert_eq!((morning.band, morning.index, morning.main), (Band::Moderate, 41, Some("nitrogen_dioxide")));
        assert_eq!(morning.line, "Moderate air until 11:00: ride easy, on short trips.");
        assert_eq!(morning.mostly, "Mostly nitrogen dioxide (NO₂).");
        // Wednesday from midnight: fine particles set the index (47).
        let said = line(&air, &hours(16, 0), &zone, &Translator::new("en")).unwrap();
        assert_eq!((said.index, said.main, said.mostly.as_str()), (47, Some("pm2_5"), "Mostly fine particles (PM2.5)."));
        assert_eq!(line(&air, &hours(16, 0), &zone, &Translator::new("fr")).unwrap().mostly, "Surtout les particules fines (PM2,5).");
        assert_eq!(said.credit, "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026");
        assert!(credit(&air, &zone, &Translator::new("fr")).contains("Copernicus") && credit(&air, &zone, &Translator::new("fr")).ends_with("2026"));
        assert_eq!(cache_in(Path::new("/state")), Path::new("/state/air.json"));
    }
}
