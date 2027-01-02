// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What does not work and needs fixing (docs/issues.md): what the app files
//! in this device's sealed list (`sioul_core::issues`), and what Settings ▸
//! Problems shows of it.
//!
//! A feeder is given the handle: the window's own (`Shared::issues`), or one
//! begun for the time of a phone's step or of an extension's call (`during`).
//! It says what failed and what went, and waits for nothing.

use sioul_core::config::{self, Account};
use sioul_core::issues::{Issues, List, Part, Report};
use sioul_core::vdir;
use sioul_sync::{SyncError, dav, issues as read};

/// The list of this device, kept by this process under the name `process`.
pub(crate) fn begin(process: &'static str) -> Issues {
    Issues::begin(&List::path(&config::state_dir()), process)
}

/// Files with a handle of its own, written before this returns (two seconds
/// at most): for a phone's step and an extension's call, which run without a
/// window, on a thread that may wait.
pub(crate) fn during(process: &'static str, file: impl FnOnce(&Issues)) {
    let issues = begin(process);
    file(&issues);
    issues.close();
}

pub(crate) use sioul_sync::issues::mail;

/// A calendar and contacts account's round: the account's own failure, else each collection's.
pub(crate) fn calendars(issues: &Issues, account: &Account, result: &Result<dav::Report, SyncError>) {
    match result {
        Ok(report) => {
            issues.went(Part::Calendars, &account.id, "account");
            let names: Vec<vdir::Collection> = if report.failed.is_empty() { Vec::new() } else { [vdir::Kind::Calendars, vdir::Kind::Contacts].into_iter().flat_map(vdir::every_collection).filter(|c| c.account == account.id).collect() };
            let name = |id: &str| names.iter().find(|c| c.id == id).map_or_else(|| id.to_string(), |c| c.name.clone());
            for (part, reports) in read::of_collections(account, &report.failed, name) {
                issues.stated(part, &account.id, "sync", reports);
            }
        }
        Err(e) => {
            if let Some(report) = read::of_error(Part::Calendars, "account", account, e) {
                issues.failed(report);
            }
        }
    }
}

/// An exchange of the sharing: all that does not work in it.
pub(crate) fn exchange(issues: &Issues, problems: &[String]) {
    let mut reports = read::of_exchange(problems);
    let health: Vec<Report> = reports.extract_if(.., |r| r.part == Part::Health).collect();
    issues.stated(Part::Sharing, "", "exchange", reports);
    issues.stated(Part::Health, "", "exchange", health);
}

/// Sioul's own link to the sharing folder's server, as its last steps left it.
pub(crate) fn link(issues: &Issues, memory: &std::path::Path) {
    let said = read::of_link(&sioul_sync::remote::State::load(memory), &sioul_sync::remote::Sending::load(memory));
    link_is(issues, said.first().map_or("", |(_, scope, _)| scope.as_str()));
    for (op, scope, reports) in said {
        issues.stated(Part::Sharing, &scope, op, reports);
    }
}

/// The link goes through `scope` (an account, a server; "" for none): what an earlier one's said closes.
fn link_is(issues: &Issues, scope: &str) {
    static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    if LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner).replace(scope.to_string()).as_deref() == Some(scope) {
        return;
    }
    for old in List::load(&List::path(&config::state_dir())).unwrap_or_default().issues {
        if old.part == Part::Sharing && matches!(old.op.as_str(), "fetch" | "send") && old.state != State::Closed && old.scope() != scope {
            issues.went(Part::Sharing, old.scope(), &old.op);
        }
    }
}

/// The sharing stopped here: nothing of it is wrong any more.
pub(crate) fn sharing_stopped(issues: &Issues) {
    exchange(issues, &[]);
    link_is(issues, "");
}

/// An extension's refresh: its problem, none when it went.
pub(crate) fn extension(issues: &Issues, id: &str, version: &str, problem: Option<&str>, detail: &str) {
    issues.stated(Part::Extension, id, "refresh", problem.map(|p| read::of_problem(id, version, p, detail)).into_iter().collect());
}

/// What an extension says itself in a reply. A refresh that went says all of
/// its open ones (`whole`): what it no longer says closes. Any other only adds.
pub(crate) fn said_by(issues: &Issues, id: &str, version: &str, outcome: &sioul_sync::extensions::engine::Outcome, whole: bool) {
    let reports = read::of_said(id, version, &outcome.issues.0, outcome.issues.1);
    if whole {
        issues.stated(Part::Extension, id, "issues", reports);
    } else {
        reports.into_iter().for_each(|report| issues.failed(report));
    }
}

/// What the next `refresh` call of the extension `id` says of its own open issues.
pub(crate) fn carried(id: &str) -> Vec<sioul_sync::extensions::Known> {
    read::carried(&List::load(&List::path(&config::state_dir())).unwrap_or_default(), id)
}

// ---------------------------------------------------------------- what Settings ▸ Problems shows

use serde_json::json;
use sioul_core::agents::{self, Reach};
use sioul_core::config::Config;
use sioul_core::issues::{Issue, State};
use sioul_sync::issues::Listed;

/// Whether an agent may read the page, as Settings ▸ AI agents says it.
fn agents_read(config: &Config) -> bool {
    agents::general_switch(config).unwrap_or(false) && agents::reach_in(&config.mcp, "settings") != Reach::Off
}

/// What an issue is about, before its times: its account, extension or server, "" when none.
fn whose(issue: &Issue) -> String {
    let place = if issue.home == "devices" { "" } else { issue.scope() };
    if place.is_empty() { String::new() } else { format!("{place}  ·  ") }
}

/// The page, by `asked` ({device, closed}): each device's list, one line for
/// each issue and its every field for its card. Read on a thread of its own (`ask`, "issues").
pub(crate) fn view(asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let config = crate::backend::load_config();
    let now = jiff::Timestamp::now().as_second();
    let all = read::lists(&config::state_dir(), &config, "all", now).unwrap_or_default();
    page(&all, asked["device"].as_str().unwrap_or_default(), asked["closed"].as_bool().unwrap_or(false), agents_read(&config)).to_string()
}

fn page(all: &[Listed], device: &str, closed: bool, agents: bool) -> serde_json::Value {
    let tr = crate::backend::tr();
    // A device by its id; this one, which may never have joined a sharing, as "here".
    let id = |l: &Listed| if l.here { "here".to_string() } else { l.device.clone() };
    let line = |issue: &Issue| {
        let mut args = tr.counted(usize::try_from(issue.count).unwrap_or(usize::MAX));
        args.set("where", whose(issue));
        args.set("when", read::moment(if issue.state == State::Closed { issue.closed } else { issue.since.max(issue.first) }));
        tr.text(if issue.state == State::Closed { "issues-line-closed" } else { "issues-line" }, Some(&args))
    };
    let lists: Vec<serde_json::Value> = all
        .iter()
        .filter(|l| device.is_empty() || device == id(l))
        .map(|l| {
            let issues: Vec<serde_json::Value> = l
                .issues
                .iter()
                .filter(|i| closed || i.state != State::Closed)
                .map(|i| json!({ "id": i.id, "open": i.state != State::Closed, "says": read::says(tr, i), "line": line(i), "text": read::text_of(tr, i) }))
                .collect();
            json!({ "device": id(l), "head": read::head_of(tr, l), "issues": issues, "unsaid": l.silent || !l.unread.is_empty() })
        })
        .collect();
    json!({
        "agents": agents,
        "devices": all.iter().map(|l| json!({ "id": id(l), "name": l.name })).collect::<Vec<_>>(),
        "lists": lists,
    })
}

/// « Copy a report… »: the open issues of every device without what names anyone.
pub(crate) fn report() -> String {
    let config = crate::backend::load_config();
    let all = read::lists(&config::state_dir(), &config, "all", jiff::Timestamp::now().as_second()).unwrap_or_default();
    read::text(crate::backend::tr(), &read::for_others(&all), |i| i.state != State::Closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login() -> Issue {
        let mut issue = Issue::of(Report { part: Part::Mail, code: "sync-error-login".into(), op: "fetch".into(), account: "home".into(), host: "imap.example.org:993".into(), login: "jeanne@example.org".into(), words: "Invalid credentials".into(), ..Report::default() }, 1_800_000_000_000, "window");
        issue.state = State::Open;
        issue
    }

    /// The page says each device's list, a line and every field for each
    /// issue; the settled ones only when asked; one device alone when chosen.
    #[test]
    fn the_page_shows_each_device_s_list() {
        let mut settled = login();
        (settled.id, settled.state, settled.closed) = ("0123456789ab".into(), State::Closed, 1_800_000_100_000);
        let here = Listed { name: "desk".into(), here: true, sioul: "0.8.0".into(), issues: vec![login(), settled], ..Listed::default() };
        let phone = Listed { device: "ph".into(), name: "phone".into(), sioul: "0.8.0".into(), heard: 1_800_000_000, ..Listed::default() };
        let all = [here, phone];
        let view = page(&all, "", false, true);
        assert_eq!((view["lists"].as_array().unwrap().len(), view["lists"][0]["issues"].as_array().unwrap().len()), (2, 1));
        assert_eq!(view["devices"][0]["id"], "here");
        let one = &view["lists"][0]["issues"][0];
        assert!(one["line"].as_str().unwrap().starts_with("home  ·  "), "{one}");
        for said in ["jeanne@example.org", "imap.example.org:993", "Invalid credentials"] {
            assert!(one["text"].as_str().unwrap().contains(said), "{said}: {one}");
        }
        assert_eq!(page(&all, "", true, true)["lists"][0]["issues"].as_array().unwrap().len(), 2);
        let phone = page(&all, "ph", false, false);
        assert_eq!((phone["lists"].as_array().unwrap().len(), phone["agents"].as_bool()), (1, Some(false)));
    }

    /// A list that could not be read, or that an older Sioul does not say, is not said empty.
    #[test]
    fn a_list_not_known_says_so() {
        let all = [Listed { here: true, unread: "unreadable", ..Listed::default() }, Listed { device: "ph".into(), silent: true, ..Listed::default() }, Listed { device: "ok".into(), ..Listed::default() }];
        let view = page(&all, "", false, false);
        assert_eq!([0, 1, 2].map(|i| view["lists"][i]["unsaid"].as_bool()), [Some(true), Some(true), Some(false)]);
    }

    /// The feeders say each result once, and nothing under the person's words.
    #[test]
    fn every_report_is_filed_where_it_is_said() {
        let (backend, pim, share, steps, extensions) = (include_str!("backend.rs"), include_str!("pim.rs"), include_str!("share.rs"), include_str!("steps.rs"), include_str!("extensions.rs"));
        assert!(backend.contains("crate::issues::mail(&shared.issues, account, &result);"));
        assert!(pim.contains("crate::issues::calendars(&shared.issues, account, &result);"));
        assert!(share.contains("crate::issues::exchange(&shared.issues, &said);"));
        assert!(steps.contains("crate::issues::mail(issues, account, &fetched);"));
        assert!(extensions.contains("crate::issues::during(\"extension\""));
        // An account off, or gone: its issues close with what its last sync said.
        assert!(backend.contains("pub(crate) fn forget_said(shared: &Shared, id: &str) {\n    shared.issues.off(id);"));
    }
}
