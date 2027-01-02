// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `travel` and `update_travel` through the agents' server (docs/tasks.md, "Trips").

use super::super::protocol::Server;
use super::{ask, call, home, home_lock, server, write_config_with};
use serde_json::json;

/// The times of ways as they were, put back at the end.
struct Before(std::path::PathBuf, Option<Vec<u8>>);

impl Drop for Before {
    fn drop(&mut self) {
        let _ = match &self.1 {
            Some(bytes) => std::fs::write(&self.0, bytes),
            None => std::fs::remove_file(&self.0),
        };
    }
}

#[test]
fn a_way_s_time_is_said_read_and_taken_off() {
    let _home = home_lock();
    let _ = home();
    let path = sioul_core::ways::Ways::default_path();
    let _before = Before(path.clone(), std::fs::read(&path).ok());
    let mut agent = server();
    let way = |minutes: Option<u32>| {
        let mut asked = json!({ "place": "3 rue des Essais, 99999 Exampleville", "way": "bike" });
        if let Some(minutes) = minutes {
            asked["minutes"] = json!(minutes);
        }
        asked
    };
    let unsaid = call(&mut agent, "travel", way(None));
    assert_eq!((unsaid["isError"].as_bool(), unsaid["structuredContent"]["said"].is_null()), (Some(false), true), "{unsaid}");
    let said = call(&mut agent, "update_travel", way(Some(25)));
    assert_eq!((said["structuredContent"]["changed"].as_bool(), said["structuredContent"]["minutes"].as_u64()), (Some(true), Some(25)), "{said}");
    assert_eq!(call(&mut agent, "travel", way(None))["structuredContent"]["said"], 25);
    // The same word again changes nothing; another way of going is another time.
    assert_eq!(call(&mut agent, "update_travel", way(Some(25)))["structuredContent"]["changed"], false);
    assert!(call(&mut agent, "travel", json!({ "place": "3 rue des Essais, 99999 Exampleville", "way": "car" }))["structuredContent"]["said"].is_null());
    assert_eq!(call(&mut agent, "update_travel", way(Some(0)))["structuredContent"]["changed"], true);
    assert!(call(&mut agent, "travel", way(None))["structuredContent"]["said"].is_null());
    assert_eq!(call(&mut agent, "update_travel", way(None))["isError"], true, "no minutes");
}

#[test]
fn tasks_closed_close_the_ways() {
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/travel-closed.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "mcp.reach.tasks", "\"off\"");
    let listed = ask(&mut Server::new(&path, "en"), "tools/list", json!({})).to_string();
    assert!(!listed.contains("\"name\":\"travel\"") && !listed.contains("\"name\":\"update_travel\""), "not listed");
}

/// The clock given back and the files taken out, whatever the test says.
struct Played(Vec<std::path::PathBuf>);

impl Drop for Played {
    fn drop(&mut self) {
        sioul_core::zone::clock_here(None);
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The day's ways with the wind of their hour (docs/tasks.md, "The wind on a ride"): an appointment
/// eight kilometres south, a wind from the south, and the forecast as the window keeps it.
#[test]
fn the_wind_of_a_ride_is_read_with_the_day() {
    use sioul_core::weather::{self, Forecast, Hour};
    let _home = home_lock();
    let home = home();
    let now = "2099-11-10T14:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(sioul_core::zone::current()).unwrap();
    let stamp = now.timestamp().as_second();
    let config = home.root.join("config/sioul/travel-wind.toml");
    write_config_with(&config, &std::fs::read_to_string(&home.config).unwrap(), "travel.way", "\"bike\"");
    for (key, value) in [("weather.place", "\"Exampleville\""), ("weather.latitude", "45.0"), ("weather.longitude", "6.0")] {
        sioul_core::config::set_toml_literal(&config, key, value).unwrap();
    }
    let state = sioul_core::config::state_dir();
    std::fs::create_dir_all(&state).unwrap();
    let calendar = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.name == "Agenda").unwrap();
    let event = calendar.dir.join("windy-dinner.ics");
    let _played = Played(vec![config.clone(), weather::cache_in(&state), event.clone()]);
    let utc = |hours: i64| jiff::Timestamp::from_second(stamp + hours * 3600).unwrap().strftime("%Y%m%dT%H%M%SZ").to_string();
    let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:windy-dinner\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Dinner\r\nLOCATION:Exemple Hall\r\nGEO:44.9280544;6.0\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(5), utc(7));
    sioul_core::vdir::write_item(&event, &text).unwrap();
    sioul_core::zone::clock_here(Some(now.timestamp()));
    let ways = |fetched: i64| -> Vec<(i64, String)> {
        let hours = (0..30).map(|i| Hour { at: stamp + i * 3600, temperature: 6.0, rain: None, code: 3, day: true, precipitation: None, gusts: None, wind: Some(20.0), wind_from: Some(180.0) }).collect();
        std::fs::write(weather::cache_in(&state), serde_json::to_string(&Forecast { fetched, hours, ..Forecast::default() }).unwrap()).unwrap();
        let today = call(&mut Server::new(&config, "en"), "list_tasks", json!({ "view": "today" }));
        let blocks = today["structuredContent"]["blocks"].as_array().cloned().unwrap_or_else(|| panic!("{today}"));
        blocks.iter().filter(|b| b["kind"] == "travel").map(|b| (b["wind"].as_i64().unwrap(), b["wind_said"].as_str().unwrap().to_string())).collect()
    };
    assert_eq!(ways(stamp - 60), [(15, "head wind, 15 min more".to_string()), (-5, "wind in your back, 5 min less".to_string())]);
    assert_eq!(ways(stamp - 13 * 3600), [(0, String::new()), (0, String::new())], "an old forecast counts for nothing");
}
