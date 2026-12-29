// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! This phone's own card in Settings ▸ Devices (design of 18 November 2026:
//! the tab "This phone" merges into it): "What Android must allow", one
//! line per access, in the order the design gives (the role for calls,
//! contacts, the call log, notification access, the texts' permissions,
//! do-not-disturb access, exact alarms, no battery restriction, the camera
//! (for "Read a code" on a supply); and, while
//! starred people both ways is on, the permission to modify contacts), each
//! with what it is for in a few words, its state (given, not given, cannot
//! tell) and one button that asks Android or opens its page; Android's
//! restricted settings' card (`access::restricted`); and its switch for
//! Sioul's files read over USB, for a diagnosis (`files_row`). On a computer,
//! another phone's card shows what that phone says of itself, read only.

use crate::backend::tr;
use serde_json::{Value, json};
use sioul_core::i18n::Translator;

/// What Android allows Sioul on this phone, as each access is read; none: cannot tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Allowed {
    /// The role "Caller ID & spam app": none where Android has no such role (Android 9).
    pub role: Option<bool>,
    pub contacts: bool,
    pub history: bool,
    pub notifications: Option<bool>,
    /// The three texts' permissions; none on a phone with no SMS app.
    pub texts: Option<bool>,
    /// Do Not Disturb access; none on an Android too old for Sioul's modes.
    pub dnd: Option<bool>,
    pub alarms: bool,
    pub battery: bool,
    /// The camera, for "Read a code" (docs/supplies.md, "Codes").
    pub camera: bool,
    /// Starred people both ways is on: the permission to modify contacts, and whether given.
    pub stars: Option<bool>,
}

/// The checklist's lines: {what, label, for, state ("given", "not-given",
/// "unknown"), said, button}. Pure: tested below.
pub(crate) fn checklist(a: &Allowed, tr: &Translator) -> Vec<Value> {
    let state = |given: Option<bool>| match given {
        Some(true) => "given",
        Some(false) => "not-given",
        None => "unknown",
    };
    let mut lines: Vec<(&str, Option<bool>)> = vec![
        ("role", a.role),
        ("contacts", Some(a.contacts)),
        ("history", Some(a.history)),
        ("notifications", a.notifications),
        ("texts", a.texts),
        ("dnd", a.dnd),
        ("alarms", Some(a.alarms)),
        ("battery", Some(a.battery)),
        ("camera", Some(a.camera)),
    ];
    if let Some(stars) = a.stars {
        lines.push(("stars", Some(stars)));
    }
    lines
        .into_iter()
        .map(|(what, given)| {
            let state = state(given);
            json!({
                "what": what,
                "label": tr.text(&format!("phone-allow-{what}"), None),
                "for": tr.text(&format!("phone-allow-{what}-for"), None),
                "state": state,
                "said": tr.text(&format!("phone-allow-{state}"), None),
                "button": tr.text(if given == Some(true) { "phone-allow-open" } else { "phone-allow-ask" }, None),
            })
        })
        .collect()
}

/// Sioul's files read from a computer over USB, for a diagnosis
/// (UsbFiles.java; docs/android.md, "Sioul's files over USB"): this phone's
/// switch, as a setting's row (`SettingRow.qml`, kind "bool"), off unless
/// turned on. Its state is Android's own (the provider's component on or
/// off): this phone's alone, never in a file of Sioul's nor in the sharing.
/// Pure: tested below.
pub(crate) fn files_row(on: bool, tr: &Translator) -> Value {
    json!({
        "key": "files-usb",
        "kind": "bool",
        "label": tr.text("phone-files-usb", None),
        "help": tr.text("phone-files-usb-help", None),
        "line": tr.text("phone-files-usb-printed", None),
        "value": on,
        "choices": [],
    })
}

/// Whether a computer can read Sioul's files over USB now, on this phone;
/// off in the demo's pictures, which have no Android to ask.
fn files_here() -> bool {
    crate::steps::java("files-usb", "{}") == true
}

/// The demo profile's pictures of a phone (`SIOUL_DEMO` with
/// `SIOUL_GRAB_PHONE`, tools/demo/run.sh): a phone's card stood in on a
/// computer, which has no Android to ask.
pub(crate) fn demo() -> bool {
    !cfg!(target_os = "android") && std::env::var_os("SIOUL_DEMO").is_some() && std::env::var_os("SIOUL_GRAB_PHONE").is_some()
}

/// What Android allows now on this phone; none elsewhere (the demo's pictures stand one in).
fn allowed_here() -> Option<Allowed> {
    if demo() {
        let stars = crate::backend::load_config().dnd.stars;
        return Some(Allowed { role: Some(true), contacts: true, history: false, notifications: Some(false), texts: Some(false), dnd: Some(true), alarms: true, battery: false, camera: false, stars: stars.then_some(false) });
    }
    if !cfg!(target_os = "android") {
        return None;
    }
    let calls = crate::steps::java("calls-state", "{}");
    let texts = crate::steps::java("texts-state", "{}");
    let dnd = crate::dnd::can();
    let config = crate::backend::load_config();
    Some(Allowed {
        role: (calls["available"] == true).then_some(calls["held"] == true),
        contacts: calls["contacts"] == true,
        history: calls["history"] == true,
        notifications: crate::appnotes::access_here(),
        texts: texts["sms_app"].as_str().is_some_and(|app| !app.is_empty()).then(|| texts["read"] == true && texts["receive"] == true && texts["send"] == true),
        dnd: (!dnd.offers.is_empty() || dnd.on).then_some(dnd.on),
        alarms: crate::wake::allowed_bits() & 1 != 0,
        battery: crate::steps::java("battery", "{}") == true,
        camera: calls["camera"] == true,
        stars: config.dnd.stars.then(crate::stars::writable_here),
    })
}

/// This phone's own card, as JSON: {phone, allow: \[lines\], restricted
/// (`access::restricted_card`), webview (this device's web view in one
/// line: `siteview::card_line`), files (the switch for Sioul's files over
/// USB: `files_row`)}; {phone: false} elsewhere. Read when the
/// window comes back too: back from Sioul's page in Android, the accesses
/// still held are asked again by themselves (`back`, `access::restricted_back`).
pub(crate) fn view() -> String {
    match allowed_here() {
        Some(allowed) => json!({ "phone": true, "allow": checklist(&allowed, tr()), "restricted": crate::access::restricted_card(), "webview": crate::siteview::card_line_here(), "files": files_row(files_here(), tr()) }).to_string(),
        None => json!({ "phone": false }).to_string(),
    }
}

/// The card when the window comes back (Android's page left): the accesses
/// still held asked again by themselves first, once for each opening of
/// Sioul's page (`access::restricted_back`); only then (M10).
pub(crate) fn back() -> String {
    crate::access::restricted_back();
    view()
}

/// A line's button: Android's question, or its page for that access; "sims":
/// Android's page of the SIMs; "files-usb-on" and "files-usb-off": Sioul's
/// files read over USB, allowed or not (`files_row`). The card again.
pub(crate) fn ask(what: &str) -> String {
    // Given already (the camera, the call history, the stars): Android asks nothing again and
    // its question closes at once, so "Open" opens Sioul's page in Android, where the access
    // is seen and taken back (review of `supplies`, M1, 5 December 2026).
    if given_here(what) {
        crate::appnotes::change("open-info", "{}");
        return view();
    }
    match what {
        "role" => {
            crate::steps::java("calls-ask-role", "{}");
        }
        "contacts" => crate::steps::ask_contacts(),
        "history" => {
            crate::steps::java("calls-ask-history", "{}");
        }
        "notifications" => {
            crate::appnotes::change("open-access", "{}");
        }
        "texts" => {
            crate::steps::java("texts-ask", "{}");
        }
        "dnd" => crate::dnd::open_access(),
        "alarms" => crate::wake::open_settings("exact"),
        "battery" => {
            crate::steps::java("ask-battery", "{}");
        }
        "stars" => {
            crate::steps::java("calls-ask-stars", "{}");
        }
        "camera" => {
            crate::steps::java("calls-ask-camera", "{}");
        }
        // Android's page of the SIMs, from the section Calls (Sioul cannot screen by SIM).
        "sims" => {
            crate::steps::java("calls-open-sims", "{}");
        }
        // "Android greys the switch?": the restricted settings' card, shown from now on (M13).
        "restricted" => crate::access::restricted_open(),
        // Sioul's files read over USB, for a diagnosis: Android's state of the provider (UsbFiles.java).
        "files-usb-on" | "files-usb-off" => {
            crate::steps::java("files-usb-set", &json!({ "on": what == "files-usb-on" }).to_string());
        }
        _ => {}
    }
    view()
}

/// Whether an access asked by Android's own question is given here already: the camera,
/// the call history, the stars.
fn given_here(what: &str) -> bool {
    allowed_here().is_some_and(|a| given(&a, what))
}

fn given(allowed: &Allowed, what: &str) -> bool {
    match what {
        "camera" => allowed.camera,
        "history" => allowed.history,
        "stars" => allowed.stars == Some(true),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Open" on a line already given opens Sioul's page in Android (where it is taken
    /// back), never Android's question again, which closes at once with nothing shown.
    #[test]
    fn a_given_access_opens_android_s_page() {
        let none = Allowed { role: Some(true), contacts: true, history: false, notifications: Some(false), texts: Some(false), dnd: Some(true), alarms: true, battery: false, camera: false, stars: Some(false) };
        let all = Allowed { history: true, camera: true, stars: Some(true), ..none.clone() };
        for what in ["camera", "history", "stars"] {
            assert!(!given(&none, what), "{what}: asked");
            assert!(given(&all, what), "{what}: its page");
        }
        assert!(!given(&all, "contacts") && !given(&all, "role"), "the others keep their own way");
    }

    /// The checklist in the design's order, each line with what it is for,
    /// its state in words and one button; the stars' line only while
    /// starred people both ways is on; a role Android does not have, and a
    /// phone with no texts, "cannot tell"; both languages.
    #[test]
    fn what_android_must_allow_is_one_checklist() {
        let tr = Translator::new("en");
        let all = Allowed { role: Some(true), contacts: true, history: true, notifications: Some(true), texts: Some(true), dnd: Some(true), alarms: true, battery: true, camera: true, stars: None };
        let whats = |a: &Allowed| checklist(a, &tr).iter().map(|l| (l["what"].as_str().unwrap().to_string(), l["state"].as_str().unwrap().to_string())).collect::<Vec<_>>();
        assert_eq!(whats(&all).iter().map(|(w, _)| w.as_str()).collect::<Vec<_>>(), ["role", "contacts", "history", "notifications", "texts", "dnd", "alarms", "battery", "camera"]);
        assert!(whats(&all).iter().all(|(_, s)| s == "given"));
        let some = Allowed { role: None, notifications: Some(false), texts: None, stars: Some(false), ..all.clone() };
        let said = whats(&some);
        assert_eq!(said[0].1, "unknown");
        assert_eq!(said[3].1, "not-given");
        assert_eq!(said[4].1, "unknown");
        assert_eq!(said.last().unwrap(), &("stars".to_string(), "not-given".to_string()));
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            for line in checklist(&some, &tr) {
                for key in ["label", "for", "said", "button"] {
                    let words = line[key].as_str().unwrap();
                    assert!(!words.is_empty() && !words.starts_with("phone-allow-"), "{language}: {key}: {words}");
                    if language == "fr" {
                        assert!(![" :", " ;", " ?", " !", "'"].iter().any(|bad| words.contains(bad)), "{words}");
                    }
                }
            }
        }
    }

    /// The switch for Sioul's files over USB: a setting's row of kind "bool",
    /// its value as Android says it, its name and the line saying what it
    /// opens, in the running language (`tr()`), never a key.
    #[test]
    fn files_over_usb_is_one_switch() {
        for on in [false, true] {
            let row = files_row(on, tr());
            assert_eq!(row["key"], "files-usb");
            assert_eq!(row["kind"], "bool");
            assert_eq!(row["value"], on);
            assert_eq!(row["label"], tr().text("phone-files-usb", None));
            assert_eq!(row["help"], tr().text("phone-files-usb-help", None));
            assert_eq!(row["line"], tr().text("phone-files-usb-printed", None), "what it opens, printed under it");
            for key in ["label", "help", "line"] {
                let words = row[key].as_str().unwrap();
                assert!(!words.is_empty() && !words.starts_with("phone-files-usb"), "{key}: {words}");
            }
        }
    }
}
