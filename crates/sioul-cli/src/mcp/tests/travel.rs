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
