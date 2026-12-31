// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The weather and the air at the place chosen for Sioul's weather
//! (`[weather]`), as the window last fetched them: read-only, and nothing is
//! asked of Open-Meteo here. Every field kept is given: the forecast's hours
//! and days (each hour's wind, km/h, and where it comes from, in degrees),
//! the air's hours with each pollutant's concentration and own
//! index, the desert dust and the six pollens, and the window's words (the hours and parts of days, the air's
//! named beside each, the line for effort outdoors). Whether the air, the
//! pollens and the dust are asked for is `[weather] air_quality`, which
//! `edit_config` reads and writes.
//! The weather is no one's thing, as the moment now is not: no project or
//! person's switch keeps it from agents.

use super::read::rows;
use super::tools::{Answer, Args};
use crate::Session;
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};
use sioul_core::air::{self, AirForecast};
use sioul_core::weather::{self, Forecast};

/// Unix seconds as a moment in the person's time zone, for data.
fn instant(seconds: i64) -> String {
    Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()).unwrap_or_default()
}

/// A record as it is kept, every field, with its moment said beside `at`.
fn with_time<T: Serialize>(record: &T, at: i64, more: &[(&str, Value)]) -> Value {
    let mut value = serde_json::to_value(record).unwrap_or(Value::Null);
    if let Value::Object(fields) = &mut value {
        fields.insert("time".into(), json!(instant(at)));
        for (key, said) in more {
            fields.insert((*key).to_string(), said.clone());
        }
    }
    value
}

/// The forecast kept, every field.
fn forecast_data(f: &Forecast) -> Value {
    json!({ "fetched": instant(f.fetched), "hours": f.hours.iter().map(|h| with_time(h, h.at, &[])).collect::<Vec<_>>(), "days": f.days })
}

/// The air kept, every field, each hour with its band and the pollutant that sets its index.
fn air_data(a: &AirForecast) -> Value {
    let hours: Vec<Value> = a.hours.iter().map(|h| with_time(h, h.at, &[("band", json!(h.band().id())), ("main", json!(h.main().map(air::Pollutant::id)))])).collect();
    json!({ "fetched": instant(a.fetched), "hours": hours })
}

pub(super) fn weather(s: &Session, _args: &Args) -> Result<Answer, String> {
    let settings = &s.config.weather;
    let air_on = settings.air();
    let place = settings.place.as_deref().map(str::trim).filter(|p| !p.is_empty() && settings.latitude.is_some() && settings.longitude.is_some());
    let Some(place) = place else {
        let data = json!({ "place": null, "latitude": settings.latitude, "longitude": settings.longitude, "air_quality": air_on, "forecast": null, "air": null, "view": null });
        return Ok(Answer { text: "No place is chosen for the weather: the person chooses one at the weather in Sioul's status line.".into(), data });
    };
    let state = sioul_core::config::state_dir();
    let forecast: Option<Forecast> = crate::files::read_to_string(weather::cache_in(&state)).ok().and_then(|t| serde_json::from_str(&t).ok());
    let air: Option<AirForecast> = air_on.then(|| crate::files::read_to_string(air::cache_in(&state)).ok().and_then(|t| serde_json::from_str(&t).ok())).flatten();
    let view = forecast.as_ref().map(|f| weather::view(f, air.as_ref(), &sioul_core::zone::now(), &s.tr));
    let mut lines = vec![format!("The weather at {place}{}:", forecast.as_ref().map(|f| format!(", fetched {}", instant(f.fetched))).unwrap_or_default())];
    match view.as_ref() {
        Some(v) => {
            for slot in v.now.iter().chain(&v.hours).chain(&v.parts) {
                let rain = if slot.rain.is_empty() { String::new() } else { format!(", rain {}", slot.rain) };
                let wind = slot.wind.as_ref().map(|w| format!(". {}", w.said)).unwrap_or_default();
                let air = if slot.air.is_empty() { String::new() } else { format!(". {}", slot.air) };
                lines.push(format!("  {}: {}, {}{rain}{wind}{air}", slot.label, slot.words, slot.temperature));
            }
        }
        None => lines.push("No forecast kept yet: Sioul's window fetches one every half hour while it runs.".into()),
    }
    match view.as_ref().and_then(|v| v.air.as_ref()) {
        _ if !air_on => lines.push("The air quality is off ([weather] air_quality = false): neither asked for nor shown.".into()),
        Some(said) => {
            let effort = if said.effort.is_empty() { "Nothing high for effort outdoors." } else { said.effort.as_str() };
            let now = if said.short.is_empty() { String::new() } else { format!("{}. ", said.short) };
            lines.push(format!("{now}{effort}{}", if said.mostly.is_empty() { String::new() } else { format!(" {}", said.mostly) }));
        }
        None => lines.push("No air quality forecast kept yet.".into()),
    }
    let data = json!({
        "place": place,
        "latitude": settings.latitude,
        "longitude": settings.longitude,
        "air_quality": air_on,
        "forecast": forecast.as_ref().map(forecast_data),
        "air": air.as_ref().map(air_data),
        "view": view,
    });
    Ok(Answer { text: rows(&lines), data })
}
