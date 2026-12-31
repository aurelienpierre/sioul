// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The air at the weather's place, hour by hour: the European Air Quality
//! Index (the European Environment Agency's, its bands revised on 10
//! December 2024 after the WHO's 2021 guidelines), the pollens and the
//! desert dust, from Open-Meteo's Air Quality API (Copernicus Atmosphere
//! Monitoring Service forecasts; no key; credited where shown), in one
//! request. Each band as a word beside each hour, and one line for effort
//! outdoors, said only when something is high: the air from moderate on, a
//! pollen from its "high" class on, desert dust from 45 µg/m³ on, each with
//! when it starts. It names what is high, never what to do: people map it to
//! themselves (docs/weather.md; docs/research.md, finding 98).

use crate::i18n::Translator;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The hourly values asked: the index, each pollutant's own index, and
/// their concentrations (µg/m³); the desert dust near the ground (µg/m³)
/// and the six pollens (grains/m³; CAMS's European model alone, in season:
/// none elsewhere).
const HOURLY: &str = "european_aqi,european_aqi_pm2_5,european_aqi_pm10,european_aqi_nitrogen_dioxide,european_aqi_ozone,european_aqi_sulphur_dioxide,pm2_5,pm10,nitrogen_dioxide,ozone,sulphur_dioxide,dust,alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen";

/// One hour of the air forecast.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    /// Saharan dust near the ground, µg/m³ (none in a forecast kept before it was asked for).
    #[serde(default)]
    pub dust: Option<f32>,
    /// Each pollen, grains/m³: none outside CAMS's European model.
    #[serde(default)]
    pub alder_pollen: Option<f32>,
    #[serde(default)]
    pub birch_pollen: Option<f32>,
    #[serde(default)]
    pub grass_pollen: Option<f32>,
    #[serde(default)]
    pub mugwort_pollen: Option<f32>,
    #[serde(default)]
    pub olive_pollen: Option<f32>,
    #[serde(default)]
    pub ragweed_pollen: Option<f32>,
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

    /// From moderate on, the agencies' advice for exercise changes (the EEA:
    /// sensitive people consider reducing intense activities outdoors): the
    /// air is said in the status line and in the line for effort then, never before.
    pub fn matters(self) -> bool {
        self >= Band::Moderate
    }
}

/// The six pollens Open-Meteo gives, from CAMS's European model, in season.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pollen {
    Alder,
    Birch,
    Grass,
    Mugwort,
    Olive,
    Ragweed,
}

impl Pollen {
    pub const ALL: [Pollen; 6] = [Pollen::Alder, Pollen::Birch, Pollen::Grass, Pollen::Mugwort, Pollen::Olive, Pollen::Ragweed];

    /// "grass", as data and in the words' keys (`effort-pollen-grass`).
    pub fn id(self) -> &'static str {
        match self {
            Pollen::Alder => "alder",
            Pollen::Birch => "birch",
            Pollen::Grass => "grass",
            Pollen::Mugwort => "mugwort",
            Pollen::Olive => "olive",
            Pollen::Ragweed => "ragweed",
        }
    }

    /// Grains per m³ from which the load is high: MeteoSwiss's class "high"
    /// (mean daily concentration; "Threshold values for pollen load classes
    /// of allergenic pollen types"): alder and birch 70, grass 50, mugwort
    /// 15, ragweed 11. Olive, which MeteoSwiss does not class: the Spanish
    /// Aerobiology Network's "high", beyond 200 (Galán et al., 2007).
    pub fn high(self) -> f32 {
        match self {
            Pollen::Alder | Pollen::Birch => 70.0,
            Pollen::Grass => 50.0,
            Pollen::Mugwort => 15.0,
            Pollen::Ragweed => 11.0,
            Pollen::Olive => 201.0,
        }
    }
}

/// Desert dust from which the line says it, µg/m³: the WHO's 24-hour level
/// for PM10 (2021), where PM10 alone makes the index moderate.
pub const DUST_HIGH: f32 = 45.0;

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

    /// A pollen's grains per m³ this hour; none where the model does not say.
    pub fn pollen(&self, p: Pollen) -> Option<f32> {
        match p {
            Pollen::Alder => self.alder_pollen,
            Pollen::Birch => self.birch_pollen,
            Pollen::Grass => self.grass_pollen,
            Pollen::Mugwort => self.mugwort_pollen,
            Pollen::Olive => self.olive_pollen,
            Pollen::Ragweed => self.ragweed_pollen,
        }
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
    #[serde(default)]
    dust: Vec<Option<f32>>,
    #[serde(default)]
    alder_pollen: Vec<Option<f32>>,
    #[serde(default)]
    birch_pollen: Vec<Option<f32>>,
    #[serde(default)]
    grass_pollen: Vec<Option<f32>>,
    #[serde(default)]
    mugwort_pollen: Vec<Option<f32>>,
    #[serde(default)]
    olive_pollen: Vec<Option<f32>>,
    #[serde(default)]
    ragweed_pollen: Vec<Option<f32>>,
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
                dust: at(&h.dust, i),
                alder_pollen: at(&h.alder_pollen, i),
                birch_pollen: at(&h.birch_pollen, i),
                grass_pollen: at(&h.grass_pollen, i),
                mugwort_pollen: at(&h.mugwort_pollen, i),
                olive_pollen: at(&h.olive_pollen, i),
                ragweed_pollen: at(&h.ragweed_pollen, i),
            })
        })
        .collect();
    Ok(AirForecast { fetched: now, hours })
}

/// A band in a word: "moderate", « dégradé ».
pub fn word(band: Band, tr: &Translator) -> String {
    tr.text(&format!("air-word-{}", band.id()), None)
}

/// A band as a row and the status line say it: "Air: moderate", « Air : dégradé ».
pub fn phrase(band: Band, tr: &Translator) -> String {
    tr.text(&format!("air-{}", band.id()), None)
}

/// A pollutant in words: "fine particles (PM2.5)", « les particules fines (PM2,5) ».
pub fn pollutant(p: Pollutant, tr: &Translator) -> String {
    tr.text(p.key(), None)
}

/// When a stretch of the forecast lies, as the line for effort says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// The hour under way: "now".
    Now,
    /// An hour, by its start (Unix seconds): "from 15:00".
    From(i64),
    /// A part of a day, by its id: "this-afternoon", "tomorrow-morning"
    /// (`effort-when-<id>`: "this afternoon", « demain matin »).
    Part(&'static str),
}

/// A stretch of the forecast the line looks at: a row of the weather (the
/// hour under way, an hour, a part of a day) and the hours it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub when: When,
    pub ats: Vec<i64>,
}

/// What the line for effort can say is high.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum High {
    /// The air, from moderate on: its worst band.
    Air(Band),
    Dust,
    Pollen(Pollen),
}

/// What is high over a period: the air from moderate on (its worst hour),
/// desert dust from `DUST_HIGH` (its worst hour), each pollen whose mean over
/// the period reaches its "high" class (the classes are daily means: an
/// hour's mean is the hour). In that order.
fn highs(air: &AirForecast, ats: &[i64]) -> Vec<High> {
    let hours: Vec<&AirHour> = ats.iter().filter_map(|at| air.near(*at)).collect();
    let mut out = Vec::new();
    if let Some(worst) = air.worst(ats).map(AirHour::band).filter(|b| b.matters()) {
        out.push(High::Air(worst));
    }
    if hours.iter().filter_map(|h| h.dust).any(|d| d >= DUST_HIGH) {
        out.push(High::Dust);
    }
    for p in Pollen::ALL {
        let known: Vec<f32> = hours.iter().filter_map(|h| h.pollen(p)).collect();
        if !known.is_empty() && known.iter().sum::<f32>() / known.len() as f32 >= p.high() {
            out.push(High::Pollen(p));
        }
    }
    out
}

/// "now", "from 15:00", "this afternoon".
fn when_said(when: When, zone: &TimeZone, tr: &Translator) -> String {
    match when {
        When::Now => tr.text("effort-when-now", None),
        When::From(at) => {
            let mut args = crate::i18n::args();
            args.set("time", Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default());
            tr.text("effort-when-from", Some(&args))
        }
        When::Part(id) => tr.text(&format!("effort-when-{id}"), None),
    }
}

/// The air beside now's weather in the status line: now's ("Air: good"), or,
/// when a later hour looked at is worse and matters, the worst with the hour
/// it begins ("Air: moderate from 12:00"). "" when now's is not known and
/// nothing ahead matters.
fn short(air: &AirForecast, ats: &[i64], worst: Band, zone: &TimeZone, tr: &Translator) -> String {
    let band = |at: &i64| air.near(*at).map(AirHour::band);
    let now = ats.first().and_then(band);
    let from = ats.iter().skip(1).find(|at| band(at) == Some(worst));
    match (now, from) {
        (now, Some(at)) if worst.matters() && now.is_none_or(|n| n < worst) => format!("{} {}", phrase(worst, tr), when_said(When::From(*at), zone, tr)),
        (Some(now), _) => phrase(now, tr),
        (None, _) => String::new(),
    }
}

/// The line for effort outdoors over these periods, in their order: each
/// thing high, said once, with the first period it is high in; "" when
/// nothing is ("Outdoor effort: high grass pollen this afternoon."). The air
/// once more for each worse band it reaches later ("moderate air now, poor
/// air from 13:00"). Dust high from the same period as the air stands for it:
/// it is what makes the air bad then.
pub fn effort(air: &AirForecast, periods: &[Period], zone: &TimeZone, tr: &Translator) -> String {
    let mut found: Vec<(High, When)> = Vec::new();
    for period in periods {
        for high in highs(air, &period.ats) {
            let said = |h: &High| match (h, high) {
                (High::Air(said), High::Air(band)) => band <= *said,
                _ => *h == high,
            };
            if !found.iter().any(|(h, _)| said(h)) {
                found.push((high, period.when));
            }
        }
    }
    let dust_at = found.iter().find(|(h, _)| *h == High::Dust).map(|(_, w)| *w);
    found.retain(|(h, w)| !(matches!(h, High::Air(_)) && Some(*w) == dust_at));
    if found.is_empty() {
        return String::new();
    }
    let items: Vec<String> = found
        .iter()
        .map(|(high, w)| {
            let mut args = crate::i18n::args();
            args.set("when", when_said(*w, zone, tr));
            match high {
                High::Air(band) => {
                    args.set("band", word(*band, tr));
                    tr.text("effort-air", Some(&args))
                }
                High::Dust => tr.text("effort-dust", Some(&args)),
                High::Pollen(p) => {
                    args.set("pollen", tr.text(&format!("effort-pollen-{}", p.id()), None));
                    tr.text("effort-pollen", Some(&args))
                }
            }
        })
        .collect();
    let mut args = crate::i18n::args();
    // A comma between them, in both languages.
    args.set("items", items.join(", "));
    tr.text("effort-line", Some(&args))
}

/// The air over the hours to come, as the window and the phone's card say it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AirLine {
    /// The worst band of the hours looked at (the hour under way and the next four).
    pub band: Band,
    /// Its index, rounded.
    pub index: u16,
    /// For the status line: now's air, "Air: good", or the worst ahead with
    /// its hour when it is worse and matters, "Air: moderate from 12:00".
    pub short: String,
    /// From moderate on: said in the status line whatever its room.
    pub matters: bool,
    /// The line for effort outdoors over the rows shown: "Outdoor effort:
    /// moderate air from 15:00, high grass pollen this afternoon."; "" when
    /// nothing is high.
    pub effort: String,
    /// "Mostly fine particles (PM2.5)."; "" when the answer did not say.
    pub mostly: String,
    /// "What sets the air's level in the next hours: fine particles (PM2.5).",
    /// under the pop-up's rows; "" with `mostly`.
    pub leads: String,
    /// The pollutant that sets the index at the worst hour, Open-Meteo's name.
    pub main: Option<&'static str>,
    /// "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026".
    pub credit: String,
}

/// The air over the hours `ats` (the hour under way first, then the next
/// ones): what the status line says, their worst band, and the line for effort
/// over `periods` (the rows shown). None when the forecast holds none of
/// these hours.
pub fn line(air: &AirForecast, ats: &[i64], periods: &[Period], zone: &TimeZone, tr: &Translator) -> Option<AirLine> {
    let worst = air.worst(ats)?;
    let band = worst.band();
    let main = worst.main();
    let of_main = |key: &str| {
        main.map(|p| {
            let mut args = crate::i18n::args();
            args.set("pollutant", pollutant(p, tr));
            tr.text(key, Some(&args))
        })
        .unwrap_or_default()
    };
    Some(AirLine {
        band,
        index: worst.index.round().clamp(0.0, f32::from(u16::MAX)) as u16,
        short: short(air, ats, band, zone, tr),
        matters: band.matters(),
        effort: effort(air, periods, zone, tr),
        mostly: of_main("air-mostly"),
        leads: of_main("air-leads"),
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
        AirHour { at, index, ..AirHour::default() }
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
        for value in ["european_aqi,", "european_aqi_pm2_5", "european_aqi_sulphur_dioxide", ",pm2_5,", ",pm10,", "nitrogen_dioxide", ",ozone,", ",sulphur_dioxide,", "ragweed_pollen&", "forecast_hours=72", "timeformat=unixtime"] {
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

    /// The pollens and the dust, read where the answer has them; none where
    /// it says null (outside CAMS's European model), none in an air
    /// forecast kept before they were asked for.
    #[test]
    fn pollens_and_dust_are_read() {
        let json = r#"{"hourly":{"time":[0,3600],"european_aqi":[12,30],"dust":[0.0,52.5],"alder_pollen":[null,1.0],"birch_pollen":[null,80.0],"grass_pollen":[null,12.5],"mugwort_pollen":[null,0.0],"olive_pollen":[null,0.0],"ragweed_pollen":[null,3.0]}}"#;
        let air = parse(json, 5).unwrap();
        let (first, second) = (&air.hours[0], &air.hours[1]);
        assert_eq!((first.dust, Pollen::ALL.map(|p| first.pollen(p))), (Some(0.0), [None; 6]));
        assert_eq!((second.dust, Pollen::ALL.map(|p| second.pollen(p))), (Some(52.5), [Some(1.0), Some(80.0), Some(12.5), Some(0.0), Some(0.0), Some(3.0)]));
        // An answer without them: none, and a forecast kept before them reads.
        let older: AirForecast = serde_json::from_str(r#"{"fetched":5,"hours":[{"at":0,"index":12.0}]}"#).unwrap();
        assert_eq!((older.hours[0].dust, older.hours[0].grass_pollen), (None, None));
        // Asked in the same request as the index.
        let asked = query(46.2, 6.15);
        assert!(asked.contains(",dust,alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen&"), "{asked}");
        assert_eq!(asked.matches("https://").count(), 1);
        assert_eq!(Pollen::ALL.map(Pollen::high), [70.0, 70.0, 50.0, 15.0, 201.0, 11.0]);
    }

    /// The line for effort: nothing when nothing is high; what is high and
    /// when, in both languages; the air from moderate on, each pollen from
    /// its high class (a part of a day by its mean), dust standing for the air
    /// it makes bad.
    #[test]
    fn the_line_for_effort() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let start = at("2026-12-14T10:00[Europe/Paris]");
        let en = Translator::new("en");
        let fr = Translator::new("fr");
        // Now, 11:00, 12:00, then this afternoon (13:00–17:00).
        let periods = vec![
            Period { when: When::Now, ats: vec![start] },
            Period { when: When::From(start + 3600), ats: vec![start + 3600] },
            Period { when: When::From(start + 7200), ats: vec![start + 7200] },
            Period { when: When::Part("this-afternoon"), ats: (3..8).map(|i| start + i * 3600).collect() },
        ];
        let air = |each: &dyn Fn(usize, &mut AirHour)| AirForecast {
            fetched: start,
            hours: (0..8)
                .map(|i| {
                    let mut h = hour(start + i as i64 * 3600, 30.0);
                    each(i, &mut h);
                    h
                })
                .collect(),
        };
        // Fair air, a little pollen, a little dust: nothing said.
        let calm = air(&|_, h| {
            h.grass_pollen = Some(20.0);
            h.dust = Some(10.0);
        });
        assert_eq!(effort(&calm, &periods, &zone, &en), "");
        assert_eq!(effort(&calm, &periods, &zone, &fr), "");
        // Grass pollen high in the afternoon's mean (one hour at 90, four at 40: mean 50).
        let grass = air(&|i, h| h.grass_pollen = Some(if i == 4 { 90.0 } else if i >= 3 { 40.0 } else { 5.0 }));
        assert_eq!(effort(&grass, &periods, &zone, &en), "Outdoor effort: high grass pollen this afternoon.");
        assert_eq!(effort(&grass, &periods, &zone, &fr), "Effort dehors\u{202f}: pollens de graminées élevés cet après-midi.");
        // Birch high now, moderate air from 11:00: each with when it starts, in the order they start.
        let both = air(&|i, h| {
            h.index = if i >= 1 { 45.0 } else { 30.0 };
            h.birch_pollen = Some(75.0);
        });
        assert_eq!(effort(&both, &periods, &zone, &en), "Outdoor effort: high birch pollen now, moderate air from 11:00.");
        assert_eq!(effort(&both, &periods, &zone, &fr), "Effort dehors\u{202f}: pollens de bouleau élevés maintenant, air dégradé dès 11:00.");
        // The worst band of the first period that matters.
        let poor = air(&|i, h| h.index = if i == 0 { 65.0 } else { 45.0 });
        assert_eq!(effort(&poor, &periods, &zone, &en), "Outdoor effort: poor air now.");
        // Desert dust from 12:00 makes the air moderate then: said as dust alone.
        let dust = air(&|i, h| {
            h.dust = Some(if i >= 2 { 60.0 } else { 0.0 });
            h.index = if i >= 2 { 45.0 } else { 30.0 };
        });
        assert_eq!(effort(&dust, &periods, &zone, &en), "Outdoor effort: high desert dust from 12:00.");
        assert_eq!(effort(&dust, &periods, &zone, &fr), "Effort dehors\u{202f}: poussières du désert élevées dès 12:00.");
        // Every pollen's words, and every part of a day's.
        for p in Pollen::ALL {
            let high = air(&|_, h| *h = AirHour { at: h.at, index: 30.0, alder_pollen: Some(300.0), birch_pollen: Some(300.0), grass_pollen: Some(300.0), mugwort_pollen: Some(300.0), olive_pollen: Some(300.0), ragweed_pollen: Some(300.0), ..AirHour::default() });
            for tr in [&en, &fr] {
                let said = effort(&high, &periods[..1], &zone, tr);
                assert!(said.contains(&tr.text(&format!("effort-pollen-{}", p.id()), None)), "{said}");
            }
        }
        // A worse air later is said too, a better one is not.
        let worse = air(&|i, h| h.index = if i >= 3 { 70.0 } else { 45.0 });
        assert_eq!(effort(&worse, &periods, &zone, &en), "Outdoor effort: moderate air now, poor air this afternoon.");
        assert_eq!(effort(&worse, &periods, &zone, &fr), "Effort dehors\u{202f}: air dégradé maintenant, air mauvais cet après-midi.");
        for id in ["this-morning", "this-afternoon", "this-evening", "tonight", "tomorrow-morning", "tomorrow-afternoon", "tomorrow-evening", "tomorrow-night"] {
            let part = [Period { when: When::Part(id), ats: vec![start] }];
            let said = effort(&poor, &part, &zone, &fr);
            assert!(said.starts_with("Effort dehors") && !said.contains("effort-when"), "{said}");
        }
    }

    /// The status line's band over the next hours, and the line for effort over the rows.
    #[test]
    fn the_band_and_the_line_together() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let start = at("2026-12-14T10:00[Europe/Paris]");
        let ats: Vec<i64> = (0..5).map(|i| start + i * 3600).collect();
        let air = |indices: [f32; 5]| AirForecast { fetched: start, hours: ats.iter().zip(indices).map(|(at, i)| hour(*at, i)).collect() };
        let periods: Vec<Period> = ats.iter().map(|at| Period { when: When::From(*at), ats: vec![*at] }).collect();
        let en = Translator::new("en");
        let calm = line(&air([10.0, 12.0, 25.0, 30.0, 18.0]), &ats, &periods, &zone, &en).unwrap();
        assert_eq!((calm.band, calm.matters, calm.short.as_str(), calm.effort.as_str()), (Band::Fair, false, "Air: good", ""));
        let bad = line(&air([45.0, 50.0, 41.0, 55.0, 60.0]), &ats, &periods, &zone, &en).unwrap();
        assert_eq!((bad.band, bad.matters, bad.index, bad.effort.as_str()), (Band::Moderate, true, 60, "Outdoor effort: moderate air from 10:00."));
        assert_eq!(line(&air([90.0; 5]), &ats, &periods, &zone, &Translator::new("fr")).unwrap().short, "Air\u{202f}: très mauvais");
        // Now's air, unless a later hour is worse and matters: that one, with its hour.
        let said = |indices: [f32; 5], tr: &Translator| line(&air(indices), &ats, &periods, &zone, tr).unwrap().short;
        assert_eq!(said([15.0, 15.0, 45.0, 45.0, 15.0], &en), "Air: moderate from 12:00");
        assert_eq!(said([15.0, 15.0, 45.0, 45.0, 15.0], &Translator::new("fr")), "Air\u{202f}: dégradé dès 12:00");
        assert_eq!(said([45.0, 15.0, 15.0, 45.0, 15.0], &en), "Air: moderate");
        assert_eq!(said([45.0, 45.0, 45.0, 70.0, 70.0], &en), "Air: poor from 13:00");
        assert_eq!(said([15.0, 45.0, 70.0, 45.0, 15.0], &en), "Air: poor from 12:00");
        assert_eq!(said([70.0, 45.0, 15.0, 15.0, 15.0], &en), "Air: poor");
        assert_eq!(said([15.0, 30.0, 30.0, 30.0, 30.0], &en), "Air: good");
        // Each band's word and phrase, in both languages.
        assert_eq!(Band::ALL.map(|b| word(b, &en)), ["good", "fair", "moderate", "poor", "very poor", "extremely poor"]);
        assert_eq!(Band::ALL.map(|b| phrase(b, &Translator::new("fr"))), ["bon", "moyen", "dégradé", "mauvais", "très mauvais", "extrêmement mauvais"].map(|w| format!("Air\u{202f}: {w}")));
        // No hour of the forecast among those looked at: nothing said.
        assert!(line(&air([10.0; 5]), &[start + 30 * 3600], &[], &zone, &en).is_none());
    }

    #[test]
    fn what_sets_the_index_and_the_credit() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let air = parse(SAVED, at("2026-12-14T10:24[Europe/Paris]")).unwrap();
        let hours = |day: u8, from: u8| -> Vec<i64> { (from..from + 5).map(|h| at(&format!("2026-12-{day}T{h:02}:00[Europe/Paris]"))).collect() };
        // Monday from 10:00: nitrogen dioxide makes it moderate (41) at 10:00 alone.
        let morning = line(&air, &hours(14, 10), &[Period { when: When::Now, ats: hours(14, 10) }], &zone, &Translator::new("en")).unwrap();
        assert_eq!((morning.band, morning.index, morning.main), (Band::Moderate, 41, Some("nitrogen_dioxide")));
        assert_eq!(morning.effort, "Outdoor effort: moderate air now.");
        assert_eq!(morning.mostly, "Mostly nitrogen dioxide (NO₂).");
        // Wednesday from midnight: fine particles set the index (47).
        let said = line(&air, &hours(16, 0), &[], &zone, &Translator::new("en")).unwrap();
        assert_eq!((said.index, said.main, said.mostly.as_str()), (47, Some("pm2_5"), "Mostly fine particles (PM2.5)."));
        assert_eq!(line(&air, &hours(16, 0), &[], &zone, &Translator::new("fr")).unwrap().mostly, "Surtout les particules fines (PM2,5).");
        assert_eq!((said.leads.as_str(), morning.leads.as_str()), ("What sets the air's level in the next hours: fine particles (PM2.5).", "What sets the air's level in the next hours: nitrogen dioxide (NO₂)."));
        assert_eq!(said.credit, "Air quality by Open-Meteo.com, generated using Copernicus Atmosphere Monitoring Service information 2026");
        assert!(credit(&air, &zone, &Translator::new("fr")).contains("Copernicus") && credit(&air, &zone, &Translator::new("fr")).ends_with("2026"));
        assert_eq!(cache_in(Path::new("/state")), Path::new("/state/air.json"));
    }
}
