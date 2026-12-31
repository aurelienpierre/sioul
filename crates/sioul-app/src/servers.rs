// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Agendas on their servers (several agendas, part 5; docs/client.md,
//! "Agendas on their servers"), from Agenda ⚙ ▸ Your agendas: made with
//! their role, renamed, recoloured, removed (a dated copy first) or left;
//! their sharing read and changed; your availability shared with one person.
//! What is made, renamed, recoloured, removed or left is written here and
//! sent by the next sync (`dav::sync`); sharing is asked of the server at
//! once, in a thread of its own, its answer the `agenda_shared` signal. Only
//! the window does any of this: agents never make, remove or share an agenda.

use crate::backend::{QtThread, Shared, json, load_config, say, tell, tr};
use serde::Deserialize;
use sioul_core::agendamoves;
use sioul_core::agendas::{self, Agenda, Whose};
use sioul_core::availability::{Audience, Availability, Mirror, ServerKind, Share, Way};
use sioul_core::config::{Account, Config};
use sioul_core::vdir::{self, Collection, Kind, State};
use sioul_sync::calendars::{self, Access, GoogleApi, Sharer, Sharing};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// How each account's server shared when last asked: what a removal says of
/// its trash bin (Nextcloud's), by account.
static SHARERS: Mutex<BTreeMap<String, Sharer>> = Mutex::new(BTreeMap::new());

/// Where an agenda lives: "local" (this computer), "google", "caldav".
fn server_of(config: &Config, collection: &Collection) -> &'static str {
    if collection.account == vdir::LOCAL {
        "local"
    } else if config.every_account().find(|a| a.id == collection.account).is_some_and(|a| a.auth.as_deref() == Some("google")) {
        "google"
    } else {
        "caldav"
    }
}

/// The server's name as a person reads it: "Google", "this computer", its host.
fn server_name(config: &Config, collection: &Collection) -> String {
    match server_of(config, collection) {
        "local" => tr().text(if collection.alone() { "collection-alone" } else { "agenda-server-here" }, None),
        "google" => "Google".into(),
        _ => {
            let url = State::load(&collection.state_path()).url;
            let host = url.split("://").nth(1).and_then(|r| r.split(['/', ':']).next()).unwrap_or_default().to_string();
            if host.is_empty() { collection.account.clone() } else { host }
        }
    }
}

/// A Google account's main calendar (its id the account's address), which
/// Google never deletes: `calendars.delete` takes secondary calendars only
/// (Calendar API v3, calendars, read 4 November 2026).
fn google_primary(config: &Config, collection: &Collection) -> bool {
    let Some(account) = config.every_account().find(|a| a.id == collection.account && a.auth.as_deref() == Some("google")) else { return false };
    let address = account.address.as_deref().unwrap_or_default();
    !address.is_empty() && calendars::google_id(&State::load(&collection.state_path()).url).is_some_and(|id| id.eq_ignore_ascii_case(address))
}

/// An agenda and its collection, by place.
fn find(id: &str) -> Option<(Collection, Agenda, Config)> {
    let config = load_config();
    let collection = vdir::collections(Kind::Calendars).into_iter().find(|c| agendas::place(c) == id)?;
    let agenda = agendas::agenda_of(&collection, &config);
    Some((collection, agenda, config))
}

/// Whether an agenda is yours to remove: yours, and one its server lets you write.
/// Whether an agenda is yours to rename, recolour, share and remove: its
/// server says you own it (`State::owned`, read at each listing), or you made
/// it here and it is not sent yet, or it is on this computer; and you may
/// write it. Its role never says it: a child's agenda on your own server is
/// yours, a calendar shared with you is not, whatever you call it.
fn own(agenda: &Agenda, collection: &Collection) -> bool {
    let state = State::load(&collection.state_path());
    let yours = collection.account == vdir::LOCAL || state.pending || state.owned == Some(true);
    yours && !agenda.server_read_only && !collection.read_only
}

/// Whether its server says the calendar is someone else's: the only one a
/// Stop showing leaves on the server; any other is hidden on this device alone.
fn someone_elses(collection: &Collection) -> bool {
    State::load(&collection.state_path()).owned == Some(false)
}

/// What Agenda ⚙ shows of an agenda's server: where it lives, whether it is
/// yours to rename and remove, or someone else's to stop showing;
/// `orphan`: its account is no longer set up (removed from this device
/// alone); `refused`: its server refused its last removal, in words.
pub(crate) fn line_of(config: &Config, collection: &Collection, agenda: &Agenda) -> serde_json::Value {
    let kept = State::load(&collection.state_path()).kept;
    let refused = if kept == "meetings" {
        tr().text("agenda-remove-found-meetings", None)
    } else {
        kept.strip_prefix("refused:").map(|status| say("agenda-remove-refused", &[("status", status.to_string())])).unwrap_or_default()
    };
    serde_json::json!({
        "server": server_of(config, collection),
        "server_name": server_name(config, collection),
        "own": own(agenda, collection),
        "orphan": vdir::is_orphan(collection, config),
        "refused": refused,
    })
}

/// Where an agenda or a list comes from, in sentences (Agenda ⚙'s card,
/// Tasks ⚙ ▸ Task lists; 10 December 2026: a test's leftover list read as a
/// real one, a list made for an extension tied to what the window never said): made
/// in Sioul and kept on your devices; on your account, its server named;
/// someone else's, shared with your account; left here by an account no
/// longer set up, which no removal tells; then each extension that puts its
/// sets into it (`extensions::filling`). A calendar read by its address says
/// its own address in its own section: nothing here.
pub(crate) fn origin(config: &Config, collection: &Collection) -> Vec<String> {
    let mut said = Vec::new();
    if collection.account == vdir::SUBSCRIBED {
        return said;
    }
    if collection.account == vdir::LOCAL {
        said.push(tr().text("agenda-origin-here", None));
    } else if vdir::is_orphan(collection, config) {
        said.push(say("agenda-origin-gone", &[("account", collection.account.clone()), ("server", server_name(config, collection))]));
    } else {
        let account = config.every_account().find(|a| a.id == collection.account).and_then(|a| a.address.clone()).unwrap_or_else(|| collection.account.clone());
        let key = if someone_elses(collection) { "agenda-origin-shared" } else { "agenda-origin-account" };
        said.push(say(key, &[("account", account), ("server", server_name(config, collection))]));
    }
    said.extend(crate::extensions::filling_here(config, &agendas::place(collection)));
    said
}

/// The accounts a new agenda can go into: calendars-and-contacts accounts, and this computer.
pub(crate) fn accounts(config: &Config) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = config
        .accounts
        .iter()
        .filter(|a| a.is_dav())
        .map(|a| serde_json::json!({ "id": a.id, "name": a.address.clone().unwrap_or_else(|| a.id.clone()), "google": a.auth.as_deref() == Some("google"), "kept": vdir::kept_on_account(config, &a.id, tr()) }))
        .collect();
    // In Sioul alone, on no server, last: made by hand only (decided 27 November 2026); then on this
    // device only, which the sharing between devices never carries (`vdir::ALONE`).
    out.push(serde_json::json!({ "id": vdir::LOCAL, "name": tr().text("agenda-server-here", None), "google": false, "kept": vdir::kept_on_account(config, vdir::LOCAL, tr()) }));
    out.push(serde_json::json!({ "id": vdir::ALONE, "name": tr().text("collection-alone", None), "google": false, "kept": vdir::kept_on_account(config, vdir::ALONE, tr()) }));
    out
}

// ---------------------------------------------------------------- made, renamed, recoloured, removed

#[derive(Deserialize)]
struct NewAgenda {
    account: String,
    name: String,
    #[serde(default)]
    colour: String,
    #[serde(default = "yes")]
    events: bool,
    #[serde(default)]
    tasks: bool,
    /// Whose it is, as its menu says it (`together::choose_owner`); "" or « me »: yours.
    #[serde(default)]
    owner: String,
    #[serde(default)]
    area: String,
    #[serde(default)]
    reaches: String,
}

fn yes() -> bool {
    true
}

/// A new agenda (`text`, JSON: account, name, colour, events, tasks, owner,
/// area, reaches), made here with its owner, and on its server by the
/// next sync (MKCALENDAR, RFC 4791 §5.3.1; Google's `calendars.insert`, its
/// events only). Returns its place, or what went wrong.
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, text: &str) -> Result<String, String> {
    let asked: NewAgenda = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let config = load_config();
    let name = asked.name.trim();
    if name.is_empty() {
        return Err(tr().text("agenda-new-needs-name", None));
    }
    let google = config.every_account().find(|a| a.id == asked.account).is_some_and(|a| a.auth.as_deref() == Some("google"));
    if ![vdir::LOCAL, vdir::ALONE].contains(&asked.account.as_str()) && !config.accounts.iter().any(|a| a.id == asked.account && a.is_dav()) {
        return Err(tr().text("agenda-new-no-account", None));
    }
    // Google's calendars hold events; its task lists are Google Tasks'.
    let components: Vec<&str> = match (asked.events, asked.tasks) {
        (true, true) if google => vec!["VEVENT"],
        (true, true) => vec!["VEVENT", "VTODO"],
        (false, true) => vec!["VTODO"],
        _ => vec!["VEVENT"],
    };
    let colour = Some(asked.colour.trim()).filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())).map(str::to_ascii_lowercase);
    let made = vdir::create(Kind::Calendars, &asked.account, name, colour.as_deref(), &components)?;
    let place = agendas::place(&made);
    let path = crate::backend::config_path();
    for (field, value) in [("area", asked.area.as_str()), ("reaches", asked.reaches.as_str())] {
        if !value.trim().is_empty() {
            agendas::set_field(&path, &place, field, value)?;
        }
    }
    if !matches!(asked.owner.trim(), "" | "me")
        && let Err(problem) = crate::together::choose_owner(&place, &asked.owner, &crate::work::loaded(shared).contacts)
    {
        tell(qt, shared, problem);
    }
    crate::pim::nudge(shared, &asked.account);
    crate::agenda::show_agenda(qt, shared);
    crate::work::show_work(qt, shared);
    Ok(place)
}

/// An agenda renamed here, sent by the next sync; with Undo.
pub(crate) fn rename(qt: &QtThread, shared: &Arc<Shared>, id: &str, name: &str) -> String {
    let (collection, was) = match renamed(id, name) {
        Ok(done) => done,
        Err(e) => return e,
    };
    crate::pim::nudge(shared, &collection.account);
    crate::agenda::show_agenda(qt, shared);
    let id = id.to_string();
    crate::mail::offer_back(qt, shared, say("agenda-renamed", &[("name", name.trim().to_string())]), move |qt, shared| match named_back(&id, &was) {
        Ok(collection) => {
            crate::pim::nudge(shared, &collection.account);
            crate::agenda::show_agenda(qt, shared);
            String::new()
        }
        Err(e) => e,
    });
    String::new()
}

/// `rename`'s change itself: yours only; the collection and the name it had,
/// for its Undo.
fn renamed(id: &str, name: &str) -> Result<(Collection, String), String> {
    let Some((collection, agenda, _)) = find(id) else { return Err(tr().text("agenda-gone", None)) };
    if !own(&agenda, &collection) {
        return Err(tr().text("agenda-not-yours-to-change", None));
    }
    let was = collection.name.clone();
    vdir::rename_collection(&collection, name)?;
    Ok((collection, was))
}

/// `rename`'s Undo: the name it had, given back (sent by the next sync too).
fn named_back(id: &str, was: &str) -> Result<Collection, String> {
    let Some((collection, _, _)) = find(id) else { return Err(tr().text("undo-too-late", None)) };
    vdir::rename_collection(&collection, was)?;
    Ok(collection)
}

/// An agenda's colour changed here ("#rrggbb"), sent by the next sync; with Undo.
pub(crate) fn recolour(qt: &QtThread, shared: &Arc<Shared>, id: &str, colour: &str) -> String {
    let Some((collection, agenda, _)) = find(id) else { return tr().text("agenda-gone", None) };
    if !own(&agenda, &collection) {
        return tr().text("agenda-not-yours-to-change", None);
    }
    let was = collection.color.clone().unwrap_or_default();
    if let Err(e) = vdir::recolour_collection(&collection, colour) {
        return e;
    }
    crate::pim::nudge(shared, &collection.account);
    crate::agenda::show_agenda(qt, shared);
    crate::work::show_work(qt, shared);
    let id = id.to_string();
    crate::mail::offer_back(qt, shared, tr().text("agenda-recoloured", None), move |qt, shared| match find(&id) {
        Some((collection, _, _)) => {
            let back = vdir::recolour_collection(&collection, &was).err().unwrap_or_default();
            crate::pim::nudge(shared, &collection.account);
            crate::agenda::show_agenda(qt, shared);
            back
        }
        None => tr().text("undo-too-late", None),
    });
    String::new()
}

/// What removing an agenda or a task list would do, asked before (JSON,
/// read off the window's thread: it reads every item; `ask`'s
/// "agenda-removal"): `act` says the door, "remove" (yours: on its server,
/// or this device's own), "forget" (an account no longer set up: from this
/// device alone), "leave" (someone else's), "hide" (whose it is not known,
/// or read only: hidden here), "unsubscribe" (a calendar read by its
/// address), "mirror" (a calendar of busy blocks Sioul keeps), "none"; its
/// `sentence` and `note`; `held` (events, tasks, meetings with others);
/// `into`, where its items may move first ({id, label}); `blocked`, why it
/// cannot go now (meetings with others on a server); `copy`, where the copy
/// set aside goes; `devices`, for one of this device's own.
pub(crate) fn removal(id: &str) -> String {
    let none = |sentence: String| json(&serde_json::json!({ "act": "none", "sentence": sentence, "note": "", "held": agendamoves::Held::default(), "into": [], "blocked": "", "copy": "", "devices": "" }));
    let Some((collection, agenda, config)) = find(id) else { return none(tr().text("agenda-gone", None)) };
    let answer = |act: &str, sentence: String, note: String| json(&serde_json::json!({ "act": act, "sentence": sentence, "note": note, "held": agendamoves::Held::default(), "into": [], "blocked": "", "copy": "", "devices": "" }));
    // A calendar of busy blocks Sioul keeps, shared: removing it stops sharing, asked first.
    let carried = mirror_shares(&config, &collection);
    if !carried.is_empty() {
        return answer("mirror", say("agenda-remove-mirror-question", &[("who", audiences(&carried))]), String::new());
    }
    if collection.account == vdir::SUBSCRIBED {
        return answer("unsubscribe", say("agenda-unsubscribe-question", &[("name", collection.name.clone())]), tr().text("agenda-unsubscribe-note", None));
    }
    let orphan = vdir::is_orphan(&collection, &config);
    let server = server_of(&config, &collection);
    if !orphan && !own(&agenda, &collection) {
        if server == "local" {
            return none(tr().text("agenda-not-yours-to-change", None));
        }
        if someone_elses(&collection) {
            return answer("leave", say("agenda-leave-question", &[("name", collection.name.clone())]), tr().text("agenda-leave-note", None));
        }
        // Yours but read only, or whose it is unknown: hidden on this device, nothing sent.
        return answer("hide", say("agenda-hide-question", &[("name", collection.name.clone())]), tr().text("agenda-hide-note", None));
    }
    if !orphan && google_primary(&config, &collection) {
        return none(tr().text("agenda-remove-google-primary", None));
    }
    let own_addresses = sioul_core::agenda::own_addresses();
    let held = agendamoves::held(&collection, &own_addresses);
    let mut args = sioul_core::i18n::args();
    args.set("name", collection.name.clone());
    args.set("events", held.events as i64);
    args.set("tasks", held.tasks as i64);
    args.set("server", if orphan { tr().text("agenda-server-gone", None) } else { server_name(&config, &collection) });
    let sentence = tr().text(if held.any() { "agenda-remove-holds" } else { "agenda-remove-empty" }, Some(&args));
    let known = SHARERS.lock().ok().and_then(|s| s.get(&collection.account).copied());
    let note = match (orphan, server, known) {
        (true, _, _) => tr().text("agenda-forget-note", None),
        (_, "local", _) => String::new(),
        (_, "google", _) => tr().text("agenda-remove-google-final", None),
        (_, _, Some(Sharer::Nextcloud)) => tr().text("agenda-remove-nextcloud-trash", None),
        _ => tr().text("agenda-remove-server-may-keep", None),
    };
    // Meetings with others on a server: its DELETE would tell every guest (RFC 6638 §3.2.3.2).
    let on_server = !orphan && server != "local";
    let blocked = if on_server && held.meetings > 0 { say("agenda-remove-meetings", &[("count", held.meetings.to_string())]) } else { String::new() };
    let into: Vec<serde_json::Value> = if held.any() { agendamoves::targets(&collection, &held, &config).iter().map(|c| serde_json::json!({ "id": agendas::place(c), "label": c.label(&config, tr()) })).collect() } else { Vec::new() };
    let devices = if server == "local" && !collection.alone() { tr().text("agenda-remove-devices", None) } else { String::new() };
    let copy = if held.any() { tr().text("agenda-remove-copy", None) } else { String::new() };
    // An extension's sets go into it: said, with what becomes of them (10 December 2026).
    let filled = crate::extensions::filling_here(&config, &agendas::place(&collection));
    let fed = if filled.is_empty() { String::new() } else { format!("{} {}", filled.join(" "), tr().text("agenda-remove-fed", None)) };
    json(&serde_json::json!({ "act": if orphan { "forget" } else { "remove" }, "sentence": sentence, "note": note, "held": held, "into": into, "blocked": blocked, "copy": copy, "devices": devices, "fed": fed }))
}

/// An agenda or a task list removed as `how` says, in a thread of its own
/// (it may move or copy thousands of items), what was done said on the
/// status line: "" or "delete", with what it holds (a copy set aside first;
/// yours deleted on its server by the next sync, this device's own at once
/// and on your other devices through the sharing; one of an account no
/// longer set up, from this device alone), or left (someone else's), hidden
/// (whose it is not known), unsubscribed (read by its address);
/// `"move:<place>"`, its items moved there first (`agendamoves::move_all`),
/// then removed when nothing stayed (on a server) or with what stayed (this
/// device's own: the copy keeps it). No Undo: the copy is the way back
/// (Agenda ⚙ ▸ Copies of removed agendas). Returns what went wrong before
/// it started, else "".
pub(crate) fn remove(qt: &QtThread, shared: &Arc<Shared>, id: &str, how: &str) -> String {
    let Some((collection, agenda, config)) = find(id) else { return tr().text("agenda-gone", None) };
    if sioul_core::agendas::is_mirror(&config, &collection.account, &collection.id) {
        return remove_mirror(qt, shared, &collection);
    }
    if collection.account == vdir::SUBSCRIBED {
        let problem = crate::subscriptions::stop(qt, shared, &collection.id);
        if problem.is_empty() {
            crate::agenda::show_agenda(qt, shared);
            tell(qt, shared, say("agenda-unsubscribed", &[("name", collection.name.clone())]));
        }
        return problem;
    }
    let orphan = vdir::is_orphan(&collection, &config);
    if !orphan && !own(&agenda, &collection) {
        let said = if server_of(&config, &collection) == "local" {
            return tr().text("agenda-not-yours-to-change", None);
        } else if someone_elses(&collection) {
            match vdir::stop_showing(&collection) {
                Ok(()) => say("agenda-left", &[("name", collection.name.clone())]),
                Err(e) => return e,
            }
        } else {
            // Its server does not say it is someone else's: kept hidden here, as "Keep hidden" does.
            let problem = crate::agenda::keep_hidden(&agendas::place(&collection), true);
            if !problem.is_empty() {
                return problem;
            }
            say("agenda-hidden-here", &[("name", collection.name.clone())])
        };
        crate::pim::nudge(shared, &collection.account);
        crate::agenda::show_agenda(qt, shared);
        crate::work::show_work(qt, shared);
        tell(qt, shared, said);
        return String::new();
    }
    if !orphan && google_primary(&config, &collection) {
        return tr().text("agenda-remove-google-primary", None);
    }
    let on_server = !orphan && server_of(&config, &collection) != "local";
    let own_addresses = sioul_core::agenda::own_addresses();
    if on_server && agendamoves::held(&collection, &own_addresses).meetings > 0 {
        return say("agenda-remove-meetings", &[("count", agendamoves::held(&collection, &own_addresses).meetings.to_string())]);
    }
    let into = match how.strip_prefix("move:") {
        Some(place) => {
            let held = agendamoves::held(&collection, &own_addresses);
            match agendamoves::targets(&collection, &held, &config).into_iter().find(|c| agendas::place(c) == place) {
                Some(target) => Some(target),
                None => return tr().text("agenda-move-target-gone", None),
            }
        }
        None => None,
    };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("servers", move || {
        let name = collection.name.clone();
        let mut said = Vec::new();
        if let Some(target) = &into {
            let moved = agendamoves::move_all(&collection, target, &own_addresses);
            said.push(say("agenda-moved-into", &[("count", moved.moved.to_string()), ("into", target.name.clone())]));
            if !moved.stayed.is_empty() && on_server {
                // On a server, what stayed keeps the calendar: never deleted with it unasked.
                said.push(say("agenda-move-stayed", &[("count", moved.stayed.len().to_string()), ("name", name.clone())]));
                crate::pim::nudge(&shared, &target.account);
                crate::agenda::show_agenda(&qt, &shared);
                crate::work::show_work(&qt, &shared);
                tell(&qt, &shared, said.join(" "));
                return;
            }
            if !moved.stayed.is_empty() {
                // This device's own, or of an account no longer set up: what stayed goes into its copy, said (review S2).
                said.push(say("agenda-move-stayed-copy", &[("count", moved.stayed.len().to_string())]));
            }
        }
        // Read again: what it holds now (its moved items gone), for the copy.
        let Some((now, _, config)) = find(&agendas::place(&collection)) else {
            tell(&qt, &shared, tr().text("agenda-gone", None));
            return;
        };
        let done = if orphan { vdir::forget_collection(&now, &config) } else { vdir::remove_collection(&now) };
        match done {
            Ok(_) => said.push(say(if on_server { "agenda-removed-server" } else { "agenda-removed-here" }, &[("name", name.clone())])),
            Err(e) => said.push(e),
        }
        // The sync nudged once the removal is written, never between the moves and it (review S5):
        // a sync in between would send the moved items one by one and could write back the
        // calendar's state as it was before its removal.
        if let Some(target) = into.as_ref().filter(|t| t.account != collection.account) {
            crate::pim::nudge(&shared, &target.account);
        }
        crate::pim::nudge(&shared, &collection.account);
        crate::agenda::show_agenda(&qt, &shared);
        crate::work::show_work(&qt, &shared);
        tell(&qt, &shared, said.join(" "));
    });
    String::new()
}

/// The copies set aside by removals (Agenda ⚙ ▸ Copies of removed agendas),
/// JSON [{file, name, when, line}], read off the window's thread (`ask`'s
/// "removed-copies"), and where each may be put back ({id, label}).
pub(crate) fn copies() -> String {
    let config = load_config();
    let copies: Vec<serde_json::Value> = agendamoves::copies()
        .into_iter()
        .map(|c| {
            let when = jiff::Timestamp::from_second(c.written).ok().map(|t| t.to_zoned(sioul_core::zone::now().time_zone().clone()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            let line = say("agenda-copy-line", &[("events", c.events.to_string()), ("tasks", c.tasks.to_string()), ("when", when.clone())]);
            serde_json::json!({ "file": c.file, "name": c.name, "when": when, "line": line, "events": c.events, "tasks": c.tasks })
        })
        .collect();
    let into: Vec<serde_json::Value> = copy_targets(&config).iter().map(|c| serde_json::json!({ "id": agendas::place(c), "label": c.label(&config, tr()), "events": c.takes("VEVENT"), "tasks": c.takes("VTODO") })).collect();
    json(&serde_json::json!({ "copies": copies, "into": into }))
}

/// Where a copy's items may go back: every calendar and list that may take
/// them, from no calendar of its own.
fn copy_targets(config: &Config) -> Vec<Collection> {
    let any = agendamoves::Held { events: 0, tasks: 0, meetings: 0 };
    let nowhere = vdir::Collection { kind: Kind::Calendars, account: String::new(), id: String::new(), dir: std::path::PathBuf::new(), name: String::new(), color: None, read_only: true, components: Vec::new() };
    agendamoves::targets(&nowhere, &any, config)
}

/// A copy's items put back into a calendar or a list (`agendamoves::put_back`),
/// in a thread of its own, what was done said. "" once started, else why not.
pub(crate) fn put_back(qt: &QtThread, shared: &Arc<Shared>, file: &str, into: &str) -> String {
    let Some(copy) = agendamoves::copy_path(file) else { return tr().text("agenda-copy-gone", None) };
    // Only into a place that may take them (review M4): never a mirror, a calendar read by its
    // address, Google Tasks, one you only read, nor one of an account no longer set up.
    let Some(target) = copy_targets(&load_config()).into_iter().find(|c| agendas::place(c) == into) else { return tr().text("agenda-move-target-gone", None) };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("servers", move || {
        let said = match agendamoves::put_back(&copy, &target, &sioul_core::agenda::own_addresses()) {
            Ok(done) if done.stayed.is_empty() => say("agenda-copy-put-back", &[("count", done.moved.to_string()), ("into", target.name.clone())]),
            Ok(done) => [say("agenda-copy-put-back", &[("count", done.moved.to_string()), ("into", target.name.clone())]), say("agenda-copy-stayed", &[("count", done.stayed.len().to_string())])].join(" "),
            Err(e) => e,
        };
        crate::pim::nudge(&shared, &target.account);
        crate::agenda::show_agenda(&qt, &shared);
        crate::work::show_work(&qt, &shared);
        tell(&qt, &shared, said);
    });
    String::new()
}

/// A copy written as a calendar file where you chose (a "Save" dialog's
/// answer, `chosen::save`), in clear: for another program, or to keep.
/// Never into Sioul's own calendars, where it would be read as an event.
/// "" done, else why not.
pub(crate) fn save_copy(qt: &QtThread, shared: &Arc<Shared>, file: &str, url: &str) -> String {
    let Some(copy) = agendamoves::copy_path(file) else { return tr().text("agenda-copy-gone", None) };
    let Ok(bytes) = crate::files::read(&copy) else { return tr().text("agenda-copy-gone", None) };
    let written = crate::chosen::save(url, file, &bytes, |path| {
        if path.as_os_str().is_empty() || path.starts_with(Kind::Calendars.root()) {
            return Err(tr().text("agenda-copy-save-failed", None));
        }
        sioul_core::filelock::replace(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    });
    match written {
        Ok(place) => {
            tell(qt, shared, say("agenda-copy-saved", &[("path", place)]));
            String::new()
        }
        Err(e) => e,
    }
}

/// A copy taken away, at your word: one generation, never a pile.
pub(crate) fn forget_copy(file: &str) -> String {
    agendamoves::forget_copy(file).err().map(|_| tr().text("agenda-copy-gone", None)).unwrap_or_default()
}

/// The shares a calendar of busy blocks carries: of each availability whose
/// mirror it is, its shares in that account a mirror carries.
fn mirror_shares(config: &Config, collection: &Collection) -> Vec<(Availability, Share)> {
    let mut out = Vec::new();
    for availability in config.agenda.availabilities.iter().filter(|a| a.mirrors.iter().any(|m| m.account == collection.account && m.calendar == collection.id)) {
        for share in availability.shares.iter().filter(|s| s.account == collection.account && s.way().is_some_and(Way::mirrored)) {
            out.push((availability.clone(), share.clone()));
        }
    }
    out
}

/// Whom shares are for, in words: "Sam, anyone with its link".
fn audiences(shares: &[(Availability, Share)]) -> String {
    let mut names: Vec<String> = shares.iter().map(|(_, s)| if s.who.trim().is_empty() { tr().text("availability-by-link", None) } else { s.who.trim().trim_start_matches("group:").to_string() }).collect();
    names.dedup();
    names.join(", ")
}

/// A calendar of busy blocks removed, after "This calendar shows your busy
/// times to Sam. Remove it and stop sharing?" (`removal`), in a thread: each
/// share it carries taken back on its server, then here, as × on that share
/// does (`mirrors::stop_share`, `drop_share`: the last share of an
/// availability takes it with it), then the mirror's entry out of each
/// availability that still names it, and the calendar removed (a dated copy
/// first) when it is still here. With Undo, which shares again, its calendar
/// made again. Returns "" (the status line says what was done).
fn remove_mirror(qt: &QtThread, shared: &Arc<Shared>, collection: &Collection) -> String {
    let (qt, shared, collection) = (qt.clone(), Arc::clone(shared), collection.clone());
    crate::spawn_named("servers", move || {
        let carried = mirror_shares(&load_config(), &collection);
        let mut dropped: Vec<(Availability, Share)> = Vec::new();
        let mut problem = String::new();
        for (availability, share) in &carried {
            let config = load_config();
            let Some(current) = config.agenda.availabilities.iter().find(|a| a.id == availability.id).cloned() else { continue };
            match crate::mirrors::stop_share(&config, &current, share).and_then(|()| crate::mirrors::drop_share(&current, share)) {
                Ok(before) => dropped.push((before, share.clone())),
                Err(e) => {
                    problem = e;
                    break;
                }
            }
        }
        if problem.is_empty() {
            let path = crate::backend::config_path();
            for availability in load_config().agenda.availabilities.iter().filter(|a| a.mirrors.iter().any(|m| m.account == collection.account && m.calendar == collection.id)) {
                if let Err(e) = agendas::remove_mirror(&path, &availability.id, &collection.account) {
                    problem = e;
                }
            }
            if let Some(here) = vdir::collections(Kind::Calendars).into_iter().find(|c| c.account == collection.account && c.id == collection.id)
                && let Err(e) = vdir::remove_collection(&here)
            {
                problem = e;
            }
        }
        crate::pim::nudge(&shared, &collection.account);
        if !dropped.is_empty() {
            let line = say("agenda-mirror-removed", &[("who", audiences(&dropped))]);
            crate::mail::offer_back(&qt, &shared, line, move |qt, shared| {
                // Each share again, the last dropped first: its availability as it now is, else as it was.
                for (before, share) in dropped.iter().rev() {
                    if let Err(e) = share_again(before, share) {
                        return e;
                    }
                }
                crate::pim::nudge(shared, &collection.account);
                ask_servers(qt, shared);
                String::new()
            });
        }
        if !problem.is_empty() {
            tell(&qt, &shared, problem);
        }
        crate::agenda::show_agenda(&qt, &shared);
        let answer = availability_json();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().agenda_shared(cxx_qt_lib::QString::from("availability"), cxx_qt_lib::QString::from(&answer)));
    });
    String::new()
}

/// A share stopped here shared again (its Undo): on its availability as the
/// settings now hold it, else as it was before, without the share and with
/// the mirrors still here; its mirror made again where it is gone
/// (`mirrors::add_share`).
fn share_again(before: &Availability, share: &Share) -> Result<(), String> {
    let config = load_config();
    let again = config.agenda.availabilities.iter().find(|a| a.id == before.id).cloned().unwrap_or_else(|| {
        let kept: Vec<Mirror> = before.mirrors.iter().filter(|m| vdir::collections(Kind::Calendars).iter().any(|c| c.account == m.account && c.id == m.calendar)).cloned().collect();
        Availability { mirrors: kept, shares: before.shares.iter().filter(|s| !s.same(share)).cloned().collect(), ..before.clone() }
    });
    let choice = sioul_core::availability::Choice { way: share.way().unwrap_or(Way::MirrorLink), account: share.account.clone(), who: share.who.clone(), why: "" };
    // Its calendar gone meanwhile: never made again by Sioul (3 December 2026); said.
    crate::mirrors::add_share(&config, &again, &choice, share.audience().unwrap_or(Audience::Person), &share.link, &crate::mirrors::MirrorPlace::Unsaid).map(|_| ())
}

// ---------------------------------------------------------------- sharing

/// A change of an agenda's sharing.
pub(crate) enum Change {
    Read,
    /// With a user of the same Nextcloud (`group:<name>` a group of it), or an address (Google).
    /// `role`: Google's role to give back as it was read (Undo of a take-back), never widened;
    /// "" for the one `access` names.
    Share { who: String, access: Access, role: String },
    /// A share taken back, by its id (`Sharee::id`).
    Unshare(String),
    /// The public link on or off.
    Link(bool),
}

/// Google's role a share is made with: the one read before (`Sharee::role`)
/// when it is one of Google's and gives `access`, so that Undo of a take-back
/// never makes a writer who never saw private details a full `writer`; else
/// the one `access` names.
fn google_role_again(access: Access, role: &str) -> &str {
    let kept = match role {
        "writerWithoutPrivateAccess" | "writer" | "owner" => access == Access::Write,
        "reader" => access == Access::Read,
        "freeBusyReader" => access == Access::Busy,
        _ => false,
    };
    if kept { role } else { calendars::google_role(access) }
}

/// Whom a share on Google is made with: a group's address as Undo of its
/// take-back gives it (`group:<address>`), or a person's.
fn google_scope(who: &str) -> (&'static str, &str) {
    who.trim().strip_prefix("group:").map_or(("user", who.trim()), |address| ("group", address.trim()))
}

/// The account and the address of an agenda's calendar, for its server.
fn reach(id: &str) -> Result<(Collection, Agenda, Account, String), String> {
    let (collection, agenda, config) = find(id).ok_or_else(|| tr().text("agenda-gone", None))?;
    let account = config.every_account().find(|a| a.id == collection.account).cloned().ok_or_else(|| tr().text("agenda-sharing-here", None))?;
    let url = State::load(&collection.state_path()).url;
    if url.is_empty() {
        return Err(tr().text("agenda-sharing-not-yet", None));
    }
    Ok((collection, agenda, account, url))
}

/// A server's refusal, said; Google's Calendar API off in the key's project
/// said with what to turn on.
pub(crate) fn server_said(error: &sioul_sync::SyncError, account: &str) -> String {
    if calendars::api_off(error) { tr().text("agenda-google-api-off", None) } else { error.sentence(tr(), account) }
}

/// One change of sharing asked of the server, then the sharing read again.
fn ask(id: &str, change: &Change) -> Result<(Agenda, Sharing), String> {
    if crate::backend::offline() {
        return demo_sharing(id).ok_or_else(|| tr().text("agenda-gone", None));
    }
    let (_, agenda, account, url) = reach(id)?;
    let e = |e: sioul_sync::SyncError| server_said(&e, &account.id);
    let sharing = if account.auth.as_deref() == Some("google") {
        let address = account.address.clone().unwrap_or_default();
        let api = GoogleApi::new(&address).map_err(e)?;
        let calendar = calendars::google_id(&url).ok_or_else(|| tr().text("agenda-sharing-not-yet", None))?;
        match change {
            Change::Read => {}
            Change::Share { who, access, role } => {
                if !who.contains('@') {
                    return Err(tr().text("agenda-share-google-address", None));
                }
                let (scope, address) = google_scope(who);
                api.grant(&calendar, scope, address, google_role_again(*access, role)).map_err(e)?;
            }
            Change::Unshare(rule) => api.revoke(&calendar, rule).map_err(e)?,
            Change::Link(true) => api.grant(&calendar, "default", "", "reader").map_err(e)?,
            Change::Link(false) => api.revoke(&calendar, "default").map_err(e)?,
        }
        calendars::google_sharing(&api, &calendar, &address).map_err(e)?
    } else {
        let client = sioul_sync::dav::client_for(&account).map_err(e)?;
        match change {
            Change::Read => {}
            Change::Share { who, access, .. } => {
                let (name, group) = who.strip_prefix("group:").map_or((who.as_str(), false), |name| (name, true));
                let Some(principal) = calendars::principal(name, group) else { return Err(tr().text("agenda-share-elsewhere", None)) };
                calendars::dav_share(&client, &url, &principal, *access == Access::Write).map_err(e)?;
            }
            Change::Unshare(who) => calendars::dav_unshare(&client, &url, who).map_err(e)?,
            Change::Link(on) => calendars::dav_publish(&client, &url, *on).map_err(e)?,
        }
        calendars::dav_sharing(&client, &url).map_err(e)?
    };
    if let Ok(mut known) = SHARERS.lock() {
        known.insert(account.id.clone(), sharing.sharer);
    }
    Ok((agenda, sharing))
}

/// Those an agenda is shared with, named as you know them: by the one
/// contact card that has an address their server keeps for them; the server's
/// own name where none has, or several do. Nothing is written anywhere.
fn name_by_cards(sharing: &mut Sharing, contacts: &[sioul_core::contacts::Contact]) {
    for person in &mut sharing.people {
        let mut cards = contacts.iter().filter(|c| !c.name.trim().is_empty() && c.emails.iter().any(|e| person.addresses.iter().any(|a| e.value.trim().eq_ignore_ascii_case(a))));
        if let (Some(card), None) = (cards.next(), cards.next()) {
            person.name = card.name.trim().to_string();
        }
    }
}

/// Who sees an agenda and how, in one line: "Only you.", "Sam can read
/// it.", "Sam, the other parent, can change it.", "Anyone with the link can
/// read it."; "This server does not share from Sioul."
pub(crate) fn sharing_line(agenda: &Agenda, sharing: &Sharing) -> String {
    if sharing.sharer == Sharer::None {
        return tr().text("agenda-sharing-none", None);
    }
    let parent = |name: &str| matches!(agenda.whose, Whose::Child | Whose::Parent) && ((!agenda.parent.is_empty() && name.eq_ignore_ascii_case(&agenda.parent)) || (!agenda.parent_address.is_empty() && name.eq_ignore_ascii_case(&agenda.parent_address)) || (!agenda.person.is_empty() && agenda.whose == Whose::Parent && name.eq_ignore_ascii_case(&agenda.person)));
    let mut out: Vec<String> = sharing
        .people
        .iter()
        .map(|p| {
            let who = if parent(&p.name) { say("agenda-sharing-the-other-parent", &[("who", p.name.clone())]) } else { p.name.clone() };
            say(
                match p.access {
                    Access::Write => "agenda-sharing-write",
                    Access::Read => "agenda-sharing-read",
                    Access::Busy => "agenda-sharing-busy",
                },
                &[("who", who)],
            )
        })
        .collect();
    if sharing.link.is_some() {
        out.push(tr().text("agenda-sharing-link", None));
    }
    if out.is_empty() {
        return tr().text("agenda-sharing-only-you", None);
    }
    out.join(" ")
}

/// The demo profile (`SIOUL_DEMO`) asks no server: a Nextcloud's answer stood
/// in, nothing shared but a child's agenda, with its other parent, and your
/// busy times' calendar by its link when they are shared so.
fn demo_sharing(id: &str) -> Option<(Agenda, Sharing)> {
    let (collection, agenda, config) = find(id)?;
    let people = if agenda.whose == Whose::Child && !agenda.parent.is_empty() {
        vec![calendars::Sharee { id: format!("principal:principals/users/{}", agenda.parent.to_lowercase()), name: agenda.parent.clone(), access: Access::Write, group: false, role: String::new(), addresses: Vec::new() }]
    } else {
        Vec::new()
    };
    let busy = config.agenda.availabilities.iter().any(|a| a.mirror(&collection.account).is_some_and(|m| m.calendar == collection.id) && a.shares.iter().any(|s| s.account == collection.account && s.way() == Some(Way::MirrorLink)));
    let link = busy.then(|| calendars::subscription(&format!("https://cloud.example.org/remote.php/dav/public-calendars/{}", collection.id)));
    Some((agenda, Sharing { sharer: Sharer::Nextcloud, people, link, links: true }))
}

/// An agenda's sharing as JSON for its line: the sentence, the people, the
/// link, what its server lets Sioul do, and what those who read it see of
/// confidential or private events.
fn sharing_json(agenda: &Agenda, sharing: &Sharing, said: &str) -> String {
    let note = match sharing.sharer {
        Sharer::Nextcloud => tr().text("agenda-sharing-nextcloud-note", None),
        Sharer::Google => tr().text("agenda-sharing-google-note", None),
        Sharer::None => String::new(),
    };
    json(&serde_json::json!({ "line": sharing_line(agenda, sharing), "sharer": sharing.sharer, "people": sharing.people, "link": sharing.link, "links": sharing.links, "note": note, "said": said, "problem": "" }))
}

/// Who a share is with, by the last part of its address, as Undo and its line name them.
fn named(who: &str) -> String {
    who.rsplit(['/', ':']).next().unwrap_or(who).to_string()
}

/// Reads or changes an agenda's sharing in a thread of its own; its answer
/// comes as `agenda_shared(id, JSON)`. Taking a share back is said with Undo
/// (it shares again); a public link turned on says once what anyone with it sees.
pub(crate) fn sharing(qt: &QtThread, shared: &Arc<Shared>, id: &str, change: Change) {
    let (qt, shared, id) = (qt.clone(), Arc::clone(shared), id.to_string());
    crate::spawn_named("servers", move || {
        // Who it was shared with, and how, read first, to share it again on Undo. Not read (the
        // network): the share is taken back all the same, said with no Undo, which would guess
        // the access and could give more than was there.
        let undo = match &change {
            Change::Unshare(who) => ask(&id, &Change::Read).ok().and_then(|(_, s)| s.people.into_iter().find(|p| p.id == *who)).map(|p| {
                let name = named(who);
                (if p.group { format!("group:{name}") } else { name }, p.access, p.role)
            }),
            _ => None,
        };
        let answer = match ask(&id, &change) {
            Ok((agenda, mut now)) => {
                name_by_cards(&mut now, &crate::work::loaded_known(&shared).unwrap_or_default().contacts);
                let said = match &change {
                    Change::Unshare(who) if undo.is_none() => say("agenda-unshared", &[("who", named(who))]),
                    Change::Link(true) => tr().text(if now.sharer == Sharer::Google { "agenda-link-google-sees" } else { "agenda-link-nextcloud-sees" }, None),
                    _ => String::new(),
                };
                if let Some((who, access, role)) = undo {
                    let back_id = id.clone();
                    let name = who.strip_prefix("group:").unwrap_or(&who).to_string();
                    crate::mail::offer_back(&qt, &shared, say("agenda-unshared", &[("who", name)]), move |qt, shared| {
                        sharing(qt, shared, &back_id, Change::Share { who: who.clone(), access, role: role.clone() });
                        String::new()
                    });
                }
                sharing_json(&agenda, &now, &said)
            }
            Err(problem) => json(&serde_json::json!({ "problem": problem })),
        };
        if let Ok(mut last) = LAST_SHARING.lock() {
            last.insert(id.clone(), answer.clone());
        }
        let _ = qt.queue(move |mut sioul| sioul.as_mut().agenda_shared(cxx_qt_lib::QString::from(&id), cxx_qt_lib::QString::from(&answer)));
    });
}

/// Each agenda's sharing as its server last answered in this process, by
/// place: shown at once when Your agendas opens again, while it is asked anew.
static LAST_SHARING: std::sync::Mutex<std::collections::BTreeMap<String, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The agenda's sharing as its server last answered here (`sharing`), as its row reads it; null none yet.
pub(crate) fn last_sharing(id: &str) -> serde_json::Value {
    LAST_SHARING.lock().ok().and_then(|last| last.get(id).and_then(|text| serde_json::from_str(text).ok())).unwrap_or(serde_json::Value::Null)
}

// ---------------------------------------------------------------- your availabilities

/// Whether now is an admin window: admin's hours open (docs/areas.md).
fn admin_now(hours: &crate::hours::Hours) -> bool {
    use sioul_core::areas::Time;
    match crate::hours::mode_now(hours).time {
        Time::Admin | Time::Any => true,
        Time::Several(open) => open.admin,
        _ => false,
    }
}

/// One share's line in Agenda ⚙ ▸ Your availability (design §4): to whom,
/// where, what they see; its server's yes awaited, said so.
fn share_line(config: &Config, availability: &Availability, share: &Share) -> String {
    let server = crate::mirrors::server_name(config, &share.account);
    let who = share.who.trim_start_matches("group:").to_string();
    // Its calendar being made again, or why it cannot be.
    if let Some(line) = crate::mirrors::mirror_line(config, availability, share) {
        return line;
    }
    if share.made.is_empty() && share.way().is_some_and(Way::mirrored) {
        return say("availability-share-waiting", &[("who", if who.is_empty() { tr().text("availability-by-link", None) } else { who }), ("server", server)]);
    }
    match share.way() {
        Some(Way::GoogleFreeBusy) => say("availability-share-google", &[("who", who)]),
        Some(Way::GooglePublic) => tr().text("availability-share-google-public", None),
        Some(Way::MirrorShare | Way::MirrorFederated) if share.who.starts_with("group:") => say("availability-share-group", &[("who", who), ("server", server)]),
        Some(Way::MirrorShare | Way::MirrorFederated) => say("availability-share-person", &[("who", who), ("server", server)]),
        Some(Way::MirrorLink) if share.audience() == Some(Audience::Booking) => tr().text("availability-share-booking-tool", None),
        Some(Way::MirrorLink) => say("availability-share-link", &[("days", availability.days_ahead().to_string())]),
        Some(Way::FastmailLink) => tr().text("availability-share-fastmail", None),
        Some(Way::Appointments) => say("availability-share-appointments", &[("server", server)]),
        Some(Way::GoogleSchedule) => tr().text("availability-share-google-schedule", None),
        None => tr().text("availability-share-newer", None),
    }
}

/// What Agenda ⚙ ▸ Your availability shows, as JSON:
/// - `head`, one line per Nextcloud account (what its users see without
///   being asked) with its working hours' switch (`hours`), proposed on
///   (`propose`) for an account whose agendas are for work;
/// - `items`, each availability: its id, name, agendas (with their names),
///   words, and shares, each with its line, who keeps it (`keeper`), its link;
/// - `agendas`, your own to pick; `accounts`, those it can be shared from.
pub(crate) fn availability_json() -> String {
    let config = load_config();
    let now = sioul_core::zone::now().timestamp().as_second();
    let all = agendas::all(&config);
    let entries = crate::devices::entries();
    let name_of = |place: &str| all.iter().find(|a| a.id == place).map_or_else(|| place.to_string(), |a| a.name.clone());
    let head: Vec<serde_json::Value> = crate::mirrors::servers(&config)
        .into_iter()
        .filter(|s| s.kind == ServerKind::Nextcloud)
        .map(|s| {
            let work = all.iter().any(|a| a.account == s.account && a.whose == Whose::Yours && a.for_work());
            serde_json::json!({ "account": s.account, "server": s.host, "line": say("availability-server-sees", &[("server", s.host.clone())]), "hours": config.agenda.send_hours.contains(&s.account), "propose": work })
        })
        .collect();
    let items: Vec<serde_json::Value> = config
        .agenda
        .availabilities
        .iter()
        .map(|a| {
            let shares: Vec<serde_json::Value> = a
                .shares
                .iter()
                .map(|s| serde_json::json!({ "audience": s.audience, "who": s.who, "way": s.way, "account": s.account, "link": s.link, "made": s.made, "line": share_line(&config, a, s), "keeper": crate::mirrors::keeper_line(a, s, entries.as_ref(), now) }))
                .collect();
            let agendas: Vec<serde_json::Value> = a.agendas.iter().map(|p| serde_json::json!({ "id": p, "name": name_of(p) })).collect();
            let mirrors: Vec<String> = a.mirrors.iter().map(|m| format!("{}/{}", m.account, m.calendar)).collect();
            // The placeholders' words of each agenda, as one field shows them ("Indisponible, Fermé").
            let not_busy: BTreeMap<&String, String> = a.not_busy.iter().filter(|(place, _)| a.agendas.contains(*place)).map(|(place, words)| (place, words.join(", "))).filter(|(_, said)| !said.is_empty()).collect();
            serde_json::json!({ "id": a.id, "name": a.name, "agendas": agendas, "words": a.words, "not_busy": not_busy, "rounding": a.rounding, "horizon": a.days_ahead(), "closing": a.closing, "shares": shares, "mirrors": mirrors, "for_you": a.counts_for_you() })
        })
        .collect();
    let agendas: Vec<serde_json::Value> = all.iter().filter(|a| a.whose == Whose::Yours && a.events && !a.busy() && !a.mirror).map(|a| serde_json::json!({ "id": a.id, "name": a.name, "account": a.account })).collect();
    let accounts: Vec<serde_json::Value> = config.accounts.iter().filter(|a| a.is_dav()).map(|a| serde_json::json!({ "id": a.id, "name": a.address.clone().unwrap_or_else(|| a.id.clone()), "google": a.auth.as_deref() == Some("google") })).collect();
    // Times for you set (docs/areas.md, "Time for you"): each availability's switch for them shows;
    // the horizons each card offers, in days (`availability::HORIZONS`).
    json(&serde_json::json!({ "head": head, "items": items, "agendas": agendas, "accounts": accounts, "for_you_set": !config.for_you.is_empty(), "horizons": sioul_core::availability::HORIZONS }))
}

#[derive(Deserialize, Default)]
struct Asked {
    /// The availability's id; "" for a new one.
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    agendas: Vec<String>,
    #[serde(default)]
    words: BTreeMap<String, String>,
    /// Whether your times for you count as busy in it; unsaid, unchanged.
    #[serde(default)]
    for_you: Option<bool>,
    /// The placeholders' words of an agenda, as typed in its field (`availability::words_of`), by
    /// place; an agenda not named keeps its own, an empty text takes them out.
    #[serde(default)]
    not_busy: BTreeMap<String, String>,
    /// How far ahead, in days, chosen on its card (`availability::HORIZONS`); none, as it was.
    #[serde(default)]
    horizon: Option<u32>,
    #[serde(default)]
    audience: String,
    #[serde(default)]
    who: String,
    #[serde(default)]
    way: String,
    #[serde(default)]
    account: String,
    #[serde(default)]
    link: String,
    /// For a way that writes busy times into a calendar of their own, where
    /// the availability has none: the folder of an empty calendar chosen
    /// there (`mirrors::mirror_candidates`)…
    #[serde(default)]
    calendar: String,
    /// …or the name typed for a new one (`mirrors::MirrorPlace`).
    #[serde(default)]
    calendar_name: String,
}

/// The availability asked: the one of its id, its agendas and words as
/// asked when given; a new one (`Availability::new`) when no id.
fn asked_availability(config: &Config, asked: &Asked, audience: Audience) -> Result<Availability, String> {
    let words: BTreeMap<String, String> = asked.words.iter().filter(|(_, w)| !w.trim().is_empty()).map(|(p, w)| (p.clone(), w.trim().to_string())).collect();
    let mut availability = if asked.id.is_empty() {
        let name = if asked.name.trim().is_empty() { say("availability-name-for", &[("who", asked.who.trim().trim_start_matches("group:").to_string())]) } else { asked.name.trim().to_string() };
        Availability::new(&name, asked.agendas.clone(), audience)
    } else {
        config.agenda.availabilities.iter().find(|a| a.id == asked.id).cloned().ok_or_else(|| tr().text("agenda-gone", None))?
    };
    if !asked.agendas.is_empty() {
        availability.agendas = asked.agendas.clone();
        availability.words = words;
    }
    if availability.agendas.is_empty() {
        return Err(tr().text("availability-pick", None));
    }
    for (place, text) in &asked.not_busy {
        let typed = sioul_core::availability::words_of(text);
        if typed.is_empty() {
            availability.not_busy.remove(place);
        } else {
            availability.not_busy.insert(place.clone(), typed);
        }
    }
    // Words only for the agendas it reads.
    let agendas = availability.agendas.clone();
    availability.not_busy.retain(|place, _| agendas.contains(place));
    if let Some(days) = asked.horizon {
        availability.horizon = days.clamp(1, sioul_core::availability::HORIZON_MAX);
    }
    Ok(availability)
}

/// The ways Sioul would use for an audience (`text`, JSON: id or agendas and
/// words, audience, who), best first, each in one sentence: what the window
/// offers before Share (`availability::choose`). JSON {choices, problem}.
pub(crate) fn availability_ways(text: &str) -> String {
    let config = load_config();
    let result = (|| -> Result<Vec<serde_json::Value>, String> {
        let asked: Asked = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let audience = Audience::parse(&asked.audience).ok_or_else(|| tr().text("availability-way-none", None))?;
        let availability = asked_availability(&config, &asked, audience)?;
        let choices = sioul_core::availability::choose(&availability, audience, &asked.who, &crate::mirrors::servers(&config)).map_err(|id| tr().text(id, None))?;
        Ok(choices
            .into_iter()
            .map(|c| {
                let sentence = say(c.why, &[("who", c.who.trim_start_matches("group:").to_string()), ("server", crate::mirrors::server_name(&config, &c.account))]);
                // A way that needs a calendar of busy times the availability has not there: the
                // person chooses an empty one, or types the name of a new one (3 December 2026).
                let needs = c.way.mirrored() && crate::mirrors::needs_calendar(&config, &availability, &c.account);
                let calendars: Vec<serde_json::Value> = if needs { crate::mirrors::mirror_candidates(&config, &c.account).iter().map(|k| serde_json::json!({ "id": k.id, "name": k.name })).collect() } else { Vec::new() };
                let asks = if needs { say("availability-mirror-ask", &[("server", crate::mirrors::server_name(&config, &c.account))]) } else { String::new() };
                serde_json::json!({ "way": c.way.id(), "account": c.account, "who": c.who, "sentence": sentence, "needs_calendar": needs, "calendars": calendars, "asks": asks, "suggested": crate::mirrors::mirror_name(&config, &c.account) })
            })
            .collect())
    })();
    match result {
        Ok(choices) => json(&serde_json::json!({ "choices": choices, "problem": "" })),
        Err(problem) => json(&serde_json::json!({ "choices": [], "problem": problem })),
    }
}

/// What waits on the servers asked in a thread, one at a time
/// (`mirrors::marks`); what it made said, and Agenda ⚙ told again.
fn ask_servers(qt: &QtThread, shared: &Arc<Shared>) {
    static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ASKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("servers", move || {
        let lines = crate::mirrors::marks(&load_config());
        ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
        for line in lines {
            tell(&qt, &shared, line);
        }
        let answer = availability_json();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().agenda_shared(cxx_qt_lib::QString::from("availability"), cxx_qt_lib::QString::from(&answer)));
    });
}

/// An availability shared once more (`text`, JSON: id, or for a new one its
/// name, agendas and words; audience, who, the way chosen and its account; a
/// link you pasted for a way of your server's page). Its mirror made where
/// its way needs one (`mirrors::add_share`), sent by the next sync; the share
/// asked of its server once it can be. Returns what went wrong, else "".
pub(crate) fn share_availability(qt: &QtThread, shared: &Arc<Shared>, text: &str) -> String {
    let config = load_config();
    let result = (|| -> Result<Availability, String> {
        let asked: Asked = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let audience = Audience::parse(&asked.audience).ok_or_else(|| tr().text("availability-way-none", None))?;
        let way = Way::parse(&asked.way).ok_or_else(|| tr().text("availability-way-none", None))?;
        let availability = asked_availability(&config, &asked, audience)?;
        // An audience that needs another view (a link's quarter hours, a booking tool's closing
        // block) than the one this availability already gives: an availability of its own, the
        // same agendas, words, placeholders' words and horizon (design §2: one mirror per view keeps
        // its bytes the same everywhere). The horizon is the person's choice, never another view.
        let availability = if !availability.shares.is_empty() && !sioul_core::availability::same_view(&availability, audience) {
            let name = format!("{} · {}", availability.name, tr().text(&format!("availability-audience-{}", audience.id()), None));
            Availability { words: availability.words.clone(), not_busy: availability.not_busy.clone(), horizon: availability.days_ahead(), ..Availability::new(&name, availability.agendas.clone(), audience) }
        } else {
            availability
        };
        let who = if audience == Audience::Group && !asked.who.trim().starts_with("group:") { format!("group:{}", asked.who.trim()) } else { asked.who.trim().to_string() };
        let choice = sioul_core::availability::Choice { way, account: asked.account.clone(), who, why: "" };
        crate::mirrors::add_share(&config, &availability, &choice, audience, &asked.link, &crate::mirrors::MirrorPlace::of(&asked.calendar, &asked.calendar_name))
    })();
    match result {
        Ok(availability) => {
            for mirror in &availability.mirrors {
                crate::pim::nudge(shared, &mirror.account);
            }
            ask_servers(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// `save_availability` run to its answer (review 18 R18-8): when it breaks
/// (a panic on bad data), a problem said instead, so that the card is always
/// told and its « Enregistrer » never stays greyed, as a project's form
/// (`projects::answered`).
pub(crate) fn save_availability_answered(text: &str) -> String {
    answered(|| save_availability(text))
}

fn answered(save: impl FnOnce() -> String) -> String {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(save)).unwrap_or_else(|_| json(&serde_json::json!({ "id": "", "problem": tr().text("task-save-failed-unknown", None) })))
}

/// An availability's name, agendas and words written (`text`, JSON: id, or
/// none for a new one; name, agendas, words; the placeholders' words of an
/// agenda, `not_busy`; how far ahead, `horizon`). JSON {id, problem}.
pub(crate) fn save_availability(text: &str) -> String {
    let config = load_config();
    let result = (|| -> Result<String, String> {
        let asked: Asked = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut availability = asked_availability(&config, &asked, Audience::Person)?;
        if !asked.name.trim().is_empty() {
            availability.name = asked.name.trim().to_string();
        }
        if availability.name.is_empty() {
            return Err(tr().text("availability-needs-name", None));
        }
        // "Time for you counts as busy": on is unsaid, off written.
        if let Some(on) = asked.for_you {
            availability.for_you = (!on).then_some(false);
        }
        agendas::put_availability(&crate::backend::config_path(), &availability)?;
        Ok(availability.id)
    })();
    match result {
        Ok(id) => json(&serde_json::json!({ "id": id, "problem": "" })),
        Err(problem) => json(&serde_json::json!({ "id": "", "problem": problem })),
    }
}

#[derive(Deserialize)]
struct Stopped {
    id: String,
    way: String,
    account: String,
    #[serde(default)]
    who: String,
}

/// One share stopped (`text`, JSON: id, way, account, who), in a thread:
/// taken back on its server, then here; the last one takes its availability
/// and mirrors with it (dated copies kept). With Undo, which shares again.
pub(crate) fn stop_availability(qt: &QtThread, shared: &Arc<Shared>, text: &str) -> String {
    let Ok(asked) = serde_json::from_str::<Stopped>(text) else { return tr().text("agenda-gone", None) };
    let config = load_config();
    let Some(availability) = config.agenda.availabilities.iter().find(|a| a.id == asked.id).cloned() else { return tr().text("agenda-gone", None) };
    let probe = Share { way: asked.way.clone(), account: asked.account.clone(), who: asked.who.clone(), ..Share::default() };
    let Some(share) = availability.shares.iter().find(|s| s.same(&probe)).cloned() else { return tr().text("agenda-gone", None) };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("servers", move || {
        let config = load_config();
        let result = crate::mirrors::stop_share(&config, &availability, &share).and_then(|()| crate::mirrors::drop_share(&availability, &share));
        match result {
            Ok(before) => {
                for mirror in &before.mirrors {
                    crate::pim::nudge(&shared, &mirror.account);
                }
                let line = say("availability-stopped-for", &[("who", if share.who.is_empty() { tr().text("availability-by-link", None) } else { share.who.trim_start_matches("group:").to_string() })]);
                crate::mail::offer_back(&qt, &shared, line, move |qt, shared| {
                    // As it was, but for the mirrors gone with it: made again by the share.
                    match share_again(&before, &share) {
                        Ok(()) => {
                            crate::pim::nudge(shared, &share.account);
                            ask_servers(qt, shared);
                            String::new()
                        }
                        Err(e) => e,
                    }
                });
            }
            Err(problem) => tell(&qt, &shared, problem),
        }
        let answer = availability_json();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().agenda_shared(cxx_qt_lib::QString::from("availability"), cxx_qt_lib::QString::from(&answer)));
    });
    String::new()
}

/// Your working hours told to an account's server, or no longer (`[agenda] send_hours`).
pub(crate) fn availability_hours(qt: &QtThread, shared: &Arc<Shared>, account: &str, on: bool) -> String {
    if let Err(e) = agendas::set_send_hours(&crate::backend::config_path(), account, on) {
        return e;
    }
    ask_servers(qt, shared);
    String::new()
}

/// Your availabilities kept, from the plan's run and after each calendar
/// sync that brought a change (design §3): the mirrors from the freshest
/// view (`mirrors::keep`), their accounts' syncs nudged to send them; what is
/// said once at an admin window; what waits on the servers asked.
pub(crate) fn availability_upkeep(qt: &QtThread, shared: &Arc<Shared>) {
    let config = load_config();
    if config.agenda.availabilities.is_empty() && config.agenda.send_hours.is_empty() {
        return;
    }
    let now = sioul_core::zone::now().timestamp().as_second();
    for account in crate::mirrors::keep(&config, now) {
        crate::pim::nudge(shared, &account);
    }
    for line in crate::mirrors::notices(&config, admin_now(&shared.hours)) {
        tell(qt, shared, line);
    }
    ask_servers(qt, shared);
}

#[cfg(test)]
mod tests {
    /// Review 18 R18-8: a save that breaks still answers the card, with a
    /// problem said, so that its « Enregistrer » is enabled again.
    #[test]
    fn an_availability_save_that_breaks_still_answers_the_card() {
        let answer: serde_json::Value = serde_json::from_str(&answered(|| panic!("bad data"))).unwrap();
        assert!(!answer["problem"].as_str().unwrap_or_default().is_empty(), "{answer}");
        assert_eq!(answered(|| "{\"id\":\"a\"}".to_string()), "{\"id\":\"a\"}", "an answer as it is");
    }

    use super::*;

    /// Whose an agenda is comes from its server, never its role: a child's
    /// agenda you own offers Remove (its copy, its question), never a leave;
    /// a calendar shared with you, whatever its role, Stop showing, which
    /// leaves it on its server; one whose owner its server does not say is
    /// hidden on this device alone.
    #[test]
    fn ownership_is_the_servers_word_never_the_role() {
        sioul_core::config::stand_ins_only();
        // Its account set up (review B3): a calendar of an account no longer set up is removed from this device alone.
        let dir = sioul_core::config::data_dir().join(format!("p5-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "[[account]]\nid = \"p5-own\"\nkind = \"dav\"\naddress = \"jane@example.invalid\"\nhost = \"cloud.example.invalid\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let make = |name: &str, owned: Option<bool>| {
            let made = vdir::create(Kind::Calendars, "p5-own", name, None, &["VEVENT"]).unwrap();
            let mut state = State::load(&made.state_path());
            state.pending = false;
            state.url = format!("https://cloud.example.invalid/remote.php/dav/calendars/jane/{}/", made.id);
            state.owned = owned;
            state.save(&made.state_path()).unwrap();
            agendas::place(&made)
        };
        let tom = make("Tom, owned", Some(true));
        agendas::set_field(&config, &tom, "whose", "child").unwrap();
        let sams = make("Sam's, shared with you", Some(false));
        let unknown = make("Somewhere", None);
        let act = |id: &str| serde_json::from_str::<serde_json::Value>(&removal(id)).unwrap()["act"].as_str().unwrap_or_default().to_string();
        assert_eq!(act(&tom), "remove", "a child's agenda you own");
        assert_eq!(act(&sams), "leave", "shared with you: left on its server");
        assert_eq!(act(&unknown), "hide", "whose it is unknown: hidden here only");
        let (tom_c, tom_a, _) = find(&tom).unwrap();
        assert!(own(&tom_a, &tom_c) && vdir::stop_showing(&tom_c).is_err(), "yours: never a leave");
        let (unknown_c, unknown_a, _) = find(&unknown).unwrap();
        assert!(!own(&unknown_a, &unknown_c) && vdir::stop_showing(&unknown_c).is_err() && vdir::remove_collection(&unknown_c).is_err(), "unknown: neither left nor removed on its server");
        let (sams_c, _, _) = find(&sams).unwrap();
        vdir::stop_showing(&sams_c).unwrap();
        assert!(State::load(&sams_c.state_path()).leave, "someone else's: its leave goes to the server");
        for c in vdir::every_collection(Kind::Calendars).into_iter().filter(|c| c.account == "p5-own") {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A list that holds only tasks, renamed and removed in Tasks ⚙ ▸ Task
    /// lists since 24 November 2026 (TaskListsSetup.qml), goes through the same
    /// calls as an agenda in Your agendas did: yours renamed, and its name back
    /// by Undo; removed after it is asked first with its tasks counted
    /// ("Remove “Chores”, one task, from …?"), whatever it holds, a dated copy
    /// of it written first; someone else's neither renamed nor removed, left
    /// on its server.
    #[test]
    fn a_list_of_tasks_alone_is_removed_as_an_agenda_is() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("p5-tasks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "[[account]]\nid = \"p5-tasks\"\nkind = \"dav\"\naddress = \"jane@example.invalid\"\nhost = \"cloud.example.invalid\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let make_in = |name: &str, owned: Option<bool>, components: &[&str]| {
            let made = vdir::create(Kind::Calendars, "p5-tasks", name, None, components).unwrap();
            let mut state = State::load(&made.state_path());
            state.pending = false;
            state.url = format!("https://cloud.example.invalid/remote.php/dav/calendars/jane/{}/", made.id);
            state.owned = owned;
            state.save(&made.state_path()).unwrap();
            made
        };
        let make = |name: &str, owned: Option<bool>| make_in(name, owned, &["VTODO"]);
        let chores = make("Chores", Some(true));
        let other = make("Other chores", Some(true));
        let shared_events = make_in("Swimming", Some(true), &["VEVENT"]);
        std::fs::write(chores.dir.join("chore-1.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:chore-1\r\nDTSTAMP:20261124T090000Z\r\nSUMMARY:Water the plants\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = make("Shared chores", Some(false));
        // Renamed as `rename` does it, then its Undo: the name it had comes back; someone else's never.
        let place = agendas::place(&chores);
        let (_, was) = renamed(&place, "House chores").unwrap();
        assert_eq!((was.as_str(), find(&place).unwrap().0.name.as_str()), ("Chores", "House chores"));
        named_back(&place, &was).unwrap();
        assert_eq!(find(&place).unwrap().0.name, "Chores", "Undo gives its name back");
        assert_eq!(renamed(&agendas::place(&shared), "Mine now").err(), Some(tr().text("agenda-not-yours-to-change", None)));
        let asked: serde_json::Value = serde_json::from_str(&removal(&agendas::place(&chores))).unwrap();
        assert_eq!(asked["act"], "remove", "{asked}");
        let mut args = sioul_core::i18n::args();
        args.set("name", "Chores");
        args.set("events", 0);
        args.set("tasks", 1);
        args.set("server", "cloud.example.invalid");
        assert_eq!(asked["sentence"].as_str().unwrap_or_default(), tr().text("agenda-remove-holds", Some(&args)), "its tasks counted, its server named");
        assert_eq!((asked["held"]["events"].as_u64(), asked["held"]["tasks"].as_u64()), (Some(0), Some(1)), "{asked}");
        assert!(asked["copy"].as_str().is_some_and(|c| !c.is_empty()) && asked["devices"] == "", "the copy said; not one of your devices' own: {asked}");
        let into: Vec<String> = asked["into"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect();
        assert!(into.contains(&agendas::place(&other)) && !into.contains(&place) && !into.contains(&agendas::place(&shared_events)), "a list of yours that takes tasks, never itself nor one of events alone: {into:?}");
        // An account no longer set up: removed from this device alone, at once, its copy first.
        let orphan = vdir::create(Kind::Calendars, "p5-tasks-gone", "Synced tasks", None, &["VTODO"]).unwrap();
        let mut state = State::load(&orphan.state_path());
        state.pending = false;
        state.url = "https://dav.example.invalid/calendars/tasks/".into();
        state.save(&orphan.state_path()).unwrap();
        std::fs::write(orphan.dir.join("prep.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:prep\r\nSUMMARY:Prepare\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let forgotten: serde_json::Value = serde_json::from_str(&removal(&agendas::place(&orphan))).unwrap();
        assert_eq!(forgotten["act"], "forget", "{forgotten}");
        let (orphan, _, config) = find(&agendas::place(&orphan)).unwrap();
        // Where each comes from, said (10 December 2026): its account and server; someone else's;
        // an account no longer set up, by its id and its server, no server told.
        assert_eq!(origin(&config, &chores), [say("agenda-origin-account", &[("account", "jane@example.invalid".into()), ("server", "cloud.example.invalid".into())])]);
        assert_eq!(origin(&config, &shared), [say("agenda-origin-shared", &[("account", "jane@example.invalid".into()), ("server", "cloud.example.invalid".into())])]);
        assert_eq!(origin(&config, &orphan), [say("agenda-origin-gone", &[("account", "p5-tasks-gone".into()), ("server", "dav.example.invalid".into())])]);
        let copy = vdir::forget_collection(&orphan, &config).unwrap();
        assert!(std::fs::read_to_string(&copy).unwrap().contains("UID:prep") && !orphan.dir.exists() && !orphan.state_path().exists(), "its copy first, then gone here");
        assert!(vdir::forget_collection(&find(&agendas::place(&other)).unwrap().0, &config).is_err(), "never one of an account set up");
        let _ = std::fs::remove_file(&copy);
        let left: serde_json::Value = serde_json::from_str(&removal(&agendas::place(&shared))).unwrap();
        assert_eq!(left["act"], "leave", "someone else's: left on its server");
        // `remove` removes it with `vdir::remove_collection`: a list holding tasks passes, its copy first.
        let (collection, agenda, _) = find(&agendas::place(&chores)).unwrap();
        assert!(own(&agenda, &collection));
        let copy = vdir::remove_collection(&collection).unwrap();
        assert!(std::fs::read_to_string(&copy).unwrap().contains("Water the plants"), "the copy holds its tasks");
        assert!(State::load(&collection.state_path()).removed, "gone from its server at the next sync");
        let _ = std::fs::remove_file(&copy);
        for c in vdir::every_collection(Kind::Calendars).into_iter().filter(|c| c.account == "p5-tasks") {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An availability shared by a link names its mirror (Agenda ⚙ opens
    /// its line, the demo stands in for its link, the feed), every view of it
    /// told; a share's line and who keeps it said; the way chosen for a link
    /// in one sentence.
    #[test]
    fn availability_by_link_names_its_mirror() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("p5-busy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let busy = vdir::create(Kind::Calendars, "p5-busy", "Busy times", None, &["VEVENT"]).unwrap();
        let home = vdir::create(Kind::Calendars, "p5-busy", "Home", None, &["VEVENT"]).unwrap();
        let share = Share { audience: "link".into(), way: "mirror-link".into(), account: "p5-busy".into(), made: "2026-11-05".into(), ..Share::default() };
        let shared = Availability { mirrors: vec![Mirror { account: "p5-busy".into(), calendar: busy.id.clone(), transparent: true }], shares: vec![share], ..Availability::new("By link", vec![agendas::place(&home)], Audience::Link) };
        let ((), said) = sioul_core::changes::heard(|| agendas::put_availability(&config, &shared).unwrap());
        assert_eq!(said, [sioul_core::changes::Kind::Agendas], "Agenda ⚙ hears it");
        let shown: serde_json::Value = serde_json::from_str(&availability_json()).unwrap();
        let item = &shown["items"][0];
        assert_eq!(item["mirrors"][0].as_str(), Some(agendas::place(&busy).as_str()));
        assert_eq!(item["shares"][0]["line"].as_str().map(str::to_string), Some(say("availability-share-link", &[("days", "365".into())])));
        assert!(!item["shares"][0]["keeper"].as_str().unwrap_or_default().is_empty());
        let link = demo_sharing(&agendas::place(&busy)).unwrap().1.link.unwrap_or_default();
        assert!(link.starts_with("https://cloud.example.org/") && link.ends_with("?export"), "{link}");
        assert_eq!(demo_sharing(&agendas::place(&home)).unwrap().1.link, None, "no other calendar's");
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        for c in vdir::every_collection(Kind::Calendars).into_iter().filter(|c| c.account == "p5-busy") {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The placeholders' words of an agenda (`Availability::not_busy`), typed
    /// in its field on the availability's card: saved by agenda, as typed,
    /// shown back in one field; an empty field takes them out; an agenda the
    /// availability does not read gets none.
    #[test]
    fn the_placeholders_words_are_saved_by_agenda_and_shown_back() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("not-busy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let own = Availability::new("For Sam", vec!["cloud/bookings".into(), "cloud/personal".into()], Audience::Person);
        agendas::put_availability(&config, &own).unwrap();
        let saved = |asked: serde_json::Value| -> serde_json::Value { serde_json::from_str(&save_availability(&asked.to_string())).unwrap() };
        let answer = saved(serde_json::json!({ "id": own.id, "not_busy": { "cloud/bookings": " Indisponible, fermé ;Fermé", "cloud/elsewhere": "Away" } }));
        assert_eq!(answer["problem"].as_str(), Some(""), "{answer}");
        let read = || load_config().agenda.availabilities[0].clone();
        assert_eq!(read().not_busy, [("cloud/bookings".to_string(), vec!["Indisponible".to_string(), "fermé".to_string()])].into(), "as typed, once each; none for an agenda it does not read");
        assert_eq!((read().agendas, read().name), (own.agendas.clone(), own.name.clone()), "nothing else changed");
        let shown: serde_json::Value = serde_json::from_str(&availability_json()).unwrap();
        assert_eq!(shown["items"][0]["not_busy"], serde_json::json!({ "cloud/bookings": "Indisponible, fermé" }));
        // Another agenda's words leave the bookings' as they are; an empty field takes them out.
        saved(serde_json::json!({ "id": own.id, "not_busy": { "cloud/personal": "Off" } }));
        assert_eq!(read().not_busy.len(), 2);
        saved(serde_json::json!({ "id": own.id, "not_busy": { "cloud/bookings": "  " } }));
        assert_eq!(read().not_busy.keys().collect::<Vec<_>>(), ["cloud/personal"]);
        // How far ahead: a year at first, shortened on the card, shown back; never past a year and a day.
        assert_eq!(shown["items"][0]["horizon"].as_u64(), Some(365));
        saved(serde_json::json!({ "id": own.id, "horizon": 90 }));
        assert_eq!((read().horizon, read().not_busy.len()), (90, 1), "the words as they were");
        saved(serde_json::json!({ "id": own.id, "horizon": 9_000 }));
        assert_eq!(read().horizon, sioul_core::availability::HORIZON_MAX);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Undo of a share taken back on Google gives the role read before, so
    /// a writer who never saw private events' details is never made a full
    /// writer; an access asked anew, or a role this Sioul does not know, gives
    /// the access's own role.
    #[test]
    fn google_s_role_is_given_back_as_it_was() {
        assert_eq!(google_role_again(Access::Write, "writerWithoutPrivateAccess"), "writerWithoutPrivateAccess");
        assert_eq!(google_role_again(Access::Write, "owner"), "owner", "a co-owner back as one");
        assert_eq!(google_role_again(Access::Busy, "freeBusyReader"), "freeBusyReader");
        assert_eq!(google_role_again(Access::Write, ""), "writer", "a share asked in the window");
        assert_eq!(google_role_again(Access::Read, "writerWithoutPrivateAccess"), "reader", "an access asked differs: its own role");
        assert_eq!(google_role_again(Access::Write, "anything"), "writer");
        // Undo of a group's take-back shares with the group again, not with a person of that address.
        assert_eq!(google_scope("group:team@example.org"), ("group", "team@example.org"));
        assert_eq!(google_scope(" sam@example.org "), ("user", "sam@example.org"));
    }

    /// The line of an agenda's sharing: only you; each person by what they
    /// may do, the other parent named so on a child's agenda; the link; a
    /// server that does not share says so.
    #[test]
    fn the_sharing_line_says_who_sees_it() {
        let collection = Collection { kind: Kind::Calendars, account: "cloud".into(), id: "tom".into(), dir: std::path::PathBuf::from("/nowhere"), name: "Tom".into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let said = agendas::Said { whose: Some("child".into()), name: Some("Tom".into()), parent: Some("Sam".into()), parent_address: Some("sam@example.org".into()), ..Default::default() };
        let tom = agendas::Agenda::of(&collection, &said, &Config::default(), false, &|| true);
        let person = |name: &str, access| calendars::Sharee { id: format!("principal:principals/users/{name}"), name: name.into(), access, group: false, role: String::new(), addresses: Vec::new() };
        let none = Sharing { sharer: Sharer::Nextcloud, people: Vec::new(), link: None, links: true };
        assert_eq!(sharing_line(&tom, &none), tr().text("agenda-sharing-only-you", None));
        let some = Sharing { people: vec![person("Sam", Access::Write), person("lea", Access::Read)], link: Some("https://cloud.example.org/p/x".into()), ..none.clone() };
        let line = sharing_line(&tom, &some);
        let parent = say("agenda-sharing-the-other-parent", &[("who", "Sam".into())]);
        for part in [say("agenda-sharing-write", &[("who", parent)]), say("agenda-sharing-read", &[("who", "lea".into())]), tr().text("agenda-sharing-link", None)] {
            assert!(line.contains(&part), "{part}: {line}");
        }
        assert_eq!(sharing_line(&tom, &Sharing { sharer: Sharer::None, ..none }), tr().text("agenda-sharing-none", None));
    }

    /// Those who see an agenda are named by the one card that has an address
    /// their server keeps for them; two cards with it, or none: the server's name.
    #[test]
    fn those_who_see_an_agenda_are_named_by_their_card() {
        let card = |name: &str, address: &str| sioul_core::contacts::Contact { name: name.into(), emails: vec![sioul_core::contacts::Labeled { value: address.into(), ..Default::default() }], ..Default::default() };
        let person = |name: &str, address: &str| calendars::Sharee { id: format!("principal:principals/users/{name}"), name: name.into(), access: Access::Read, group: false, role: String::new(), addresses: vec![address.into()] };
        let mut sharing = Sharing { sharer: Sharer::Nextcloud, people: vec![person("sr42", "sam@example.org"), person("lea", "lea@example.org"), person("kim", "kim@example.org")], link: None, links: true };
        name_by_cards(&mut sharing, &[card("Sam R.", "Sam@Example.org"), card("Léa", "lea@example.org"), card("Léa B.", "lea@example.org")]);
        assert_eq!(sharing.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Sam R.", "lea", "kim"]);
    }
}
