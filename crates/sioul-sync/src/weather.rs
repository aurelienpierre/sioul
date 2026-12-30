// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The weather, the air and the weather's places, asked of Open-Meteo: a
//! place's coordinates (two decimals, about a kilometre) and nothing else.
//! No key, no account. The air comes from another of its services, on
//! another host (`air-quality-api.open-meteo.com`): one more request, made
//! with the forecast's, never one alone.

use crate::http::{Policy, Said};
use crate::SyncError;
use sioul_core::air::{self, AirForecast};
use sioul_core::weather::{self, Forecast, Place};
use std::time::Duration;

/// The agent of every request to Open-Meteo: HTTPS only, at a redirect
/// too, and one redirect at most (until 28 December 2026, ureq's ten, plain
/// HTTP included); 20 s.
pub(crate) fn agent() -> ureq::Agent {
    crate::http::agent(Said::new("weather").asking(), Policy::new().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).https_only(true).max_redirects(1))
}

fn get(url: &str) -> Result<String, SyncError> {
    let mut response = agent()
        .get(url)
        .header("User-Agent", concat!("Sioul/", env!("CARGO_PKG_VERSION"), " (desktop mail and contacts client)"))
        .call()
        .map_err(|e| SyncError::Network(e.to_string()))?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        return Err(SyncError::Server(format!("Open-Meteo: {status}")));
    }
    Ok(text)
}

/// The forecast at a place, from this hour on.
pub fn forecast(latitude: f64, longitude: f64, now: i64) -> Result<Forecast, SyncError> {
    weather::parse(&get(&weather::query(latitude, longitude))?, now).map_err(SyncError::Server)
}

/// The air at a place, from this hour on (the European Air Quality Index
/// and its pollutants, hour by hour).
pub fn air(latitude: f64, longitude: f64, now: i64) -> Result<AirForecast, SyncError> {
    air::parse(&get(&air::query(latitude, longitude))?, now).map_err(SyncError::Server)
}

/// Places by name, in your language.
pub fn places(name: &str, language: &str) -> Result<Vec<Place>, SyncError> {
    weather::parse_places(&get(&weather::place_query(name, language))?).map_err(SyncError::Server)
}
