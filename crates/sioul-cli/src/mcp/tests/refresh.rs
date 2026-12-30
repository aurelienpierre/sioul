// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `refresh` (docs/mcp.md, "Refreshing"): the extensions listed as they
//! stand, one or everything asked of the window, once a minute at most.

use super::{call, home, home_lock, server, text};
use serde_json::json;
use sioul_core::agentmail::{self, Ask};
use sioul_core::extensions::state;

#[test]
fn a_refresh_is_asked_of_the_window_once_a_minute() {
    let _home = home_lock();
    let _ = home();
    let offer = |id: &str, name: &str| -> sioul_core::extensions::manifest::Offer { serde_json::from_value(json!({ "id": id, "version": "1.2", "interface": 1, "name": { "en": name, "fr": name }, "about": { "en": "Made up.", "fr": "Inventée." }, "brings": ["agendas"], "file": format!("{id}.wasm"), "sha256": "0".repeat(64), "size": 1 })).unwrap() };
    state::change(&state::path(), |kept| {
        let mut on = state::Installed::new(offer("zz-school", "Zz School"));
        on.note_problem(Some("sign-in".into()), "HTTP 401");
        let mut off = state::Installed::new(offer("zz-shop", "Zz Shop"));
        off.enabled = false;
        kept.extensions.extend([on, off]);
    })
    .unwrap();
    let mut agent = server();
    let listed = call(&mut agent, "refresh", json!({ "action": "list" }));
    let all = listed["structuredContent"]["extensions"].as_array().unwrap().clone();
    let one = |id: &str| all.iter().find(|e| e["id"] == id).unwrap().clone();
    assert_eq!((one("zz-school")["enabled"].as_bool(), one("zz-school")["problem"].as_str(), one("zz-school")["detail"].as_str(), one("zz-shop")["enabled"].as_bool()), (Some(true), Some("sign-in"), Some("HTTP 401"), Some(false)), "{listed}");
    let began = sioul_core::zone::now().timestamp().as_millisecond() - 1;
    for (arguments, said) in [(json!({ "action": "extension", "extension": "Zz Shop" }), "is off on this device"), (json!({ "action": "extension", "extension": "nobody" }), "No extension"), (json!({ "action": "everything", "extension": "zz-school" }), "action is extension")] {
        let refused = call(&mut agent, "refresh", arguments);
        assert!(refused["isError"] == true && text(&refused).contains(said), "{refused}");
    }
    assert!(agentmail::unseen(&agentmail::path(), began).iter().all(|a| !matches!(a.ask, Ask::Refresh { .. })), "a refusal asks nothing");
    let first = call(&mut agent, "refresh", json!({ "action": "extension", "extension": "zz school" }));
    assert_eq!((first["isError"].as_bool(), first["structuredContent"]["extension"].as_str()), (Some(false), Some("zz-school")), "{first}");
    let again = call(&mut agent, "refresh", json!({ "action": "extension", "extension": "zz-school" }));
    assert!(text(&again).contains("less than a minute ago"), "{again}");
    let asked: Vec<Ask> = agentmail::unseen(&agentmail::path(), began).into_iter().map(|a| a.ask).filter(|a| matches!(a, Ask::Refresh { .. })).collect();
    assert_eq!(asked, [Ask::Refresh { extension: "zz-school".into() }]);
    state::change(&state::path(), |kept| kept.extensions.retain(|e| !e.offer.id.starts_with("zz-"))).unwrap();
}
