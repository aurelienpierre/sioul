// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What does not work and needs fixing, read whole (docs/issues.md): the
//! list this device keeps (`sioul_core::issues`), and what already has its
//! own place, read there and never copied:
//!
//! - what did not reach its server (`sioul_core::refused`), one issue for
//!   all that the same server answers the same;
//! - the logins a server refused (`hostclock`);
//! - the extensions' problems (`sioul_core::extensions::state`);
//! - the crash reports (`sioul_core::crashlog`);
//! - a device of the sharing not heard for a day (`peers`).
//!
//! And, from the entry each device seals in the sharing (`devices::Entry`),
//! the other devices' own lists. The command line, the agents' tool, the
//! page in Settings and a phone's door over USB all say the same list, through
//! `text` and `json`.

use crate::SyncError;
use crate::peers::Peers;
use sioul_core::config::{Account, AccountKind, Config};
use sioul_core::extensions::state as extensions;
use sioul_core::i18n::{self, Translator};
use sioul_core::issues::{From, Issue, List, Part, Patience, Report, Severity, State, words};
use sioul_core::refused::{self, Cause, Log, Place, Tried};
use std::collections::BTreeMap;
use std::path::Path;

/// The open issues a device says in its entry at most, and the addresses of each.
pub const SAID_MOST: usize = 16;
pub const SAID_TOUCHES: usize = 4;
/// The words of one said there.
const SAID_WORDS: usize = 200;
/// A set that changed is said again after this long at the earliest, its counts after `RECOUNTED` (seconds).
pub const SAID_AGAIN: i64 = 3600;
pub const RECOUNTED: i64 = 6 * 3600;
/// A crash is among the open ones this long (seconds).
const CRASH_OPEN: i64 = 14 * 86_400;
/// A device not heard for this long is an issue (seconds).
const SILENT: i64 = 86_400;

/// One device's list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    /// The device's id in the sharing; "" when this one never joined any.
    pub device: String,
    pub name: String,
    pub here: bool,
    /// Its Sioul, as it says it.
    pub sioul: String,
    /// When it was last heard (Unix seconds); 0 for this one.
    pub heard: i64,
    /// Its Sioul does not say its issues: an older one.
    pub silent: bool,
    pub issues: Vec<Issue>,
    /// Failures counted without an entry of their own, and those lost.
    pub more: u64,
    pub dropped: u64,
    /// Why this device's own list could not be read; "" when it was.
    pub unread: &'static str,
    /// Whether its details are left out, its profile not being sealed.
    pub private: bool,
}

/// What a failed sync of `account` files; none for what has its own place (an
/// item refused by its server: its entry of the refusals' log, without its
/// title) and for what sending says of a message.
pub fn of_error(part: Part, op: &str, account: &Account, error: &SyncError) -> Option<Report> {
    let detail = error.detail().trim();
    let mut report = Report { part, code: error.code().to_string(), op: op.to_string(), ..of_account(account) };
    report.severity = Severity::Error;
    match error {
        SyncError::Said(id, _) if ["sync-said-refused", "sync-said-not-taken", "sync-said-waiting", "sync-said-too-large", "sync-said-unsure"].iter().any(|own| id.starts_with(own)) => return None,
        SyncError::Refused(_) | SyncError::NotFiled(_) | SyncError::PartlySent { .. } | SyncError::Message(_) => return None,
        // What it names: a folder, a server.
        SyncError::Said(..) => report.place = detail.to_string(),
        SyncError::Network(_) | SyncError::NotFound(_) | SyncError::Keyring(_) => {
            (report.severity, report.patience, report.retries) = (Severity::Warning, Patience::Network, true);
            report.words = detail.to_string();
        }
        SyncError::Wait { host, until, status } => {
            (report.severity, report.patience, report.retries) = (Severity::Warning, Patience::Day, true);
            (report.host, report.next, report.status) = (host.clone(), *until, *status);
        }
        SyncError::TlsName { asked, presented } => {
            report.host = asked.clone();
            report.words = presented.clone();
        }
        SyncError::Server(_) => {
            report.from = From::Server;
            report.retries = true;
            (report.request, report.status, report.words) = answer(detail);
        }
        SyncError::Login(_) | SyncError::AppPassword(..) => {
            report.from = From::Server;
            // Sioul's own words for a sign-in it must ask again are its code.
            if !report.code.ends_with("-again") && !report.code.ends_with("-testing") {
                report.words = detail.to_string();
            }
        }
        _ => {
            report.words = detail.to_string();
            report.retries = !error.is_lasting();
        }
    }
    Some(report)
}

/// What a round of a calendar and contacts account says of each of its
/// collections: the operation, and all that fails in it, one report for
/// those that fail the same way.
pub fn of_collections(account: &Account, failed: &[(sioul_core::vdir::Kind, String, SyncError)], name: impl Fn(&str) -> String) -> [(Part, Vec<Report>); 2] {
    let of = |kind: sioul_core::vdir::Kind, part: Part| {
        let mut all: Vec<Report> = Vec::new();
        for (_, id, error) in failed.iter().filter(|(k, _, _)| *k == kind) {
            let Some(mut report) = of_error(part, "sync", account, error) else { continue };
            match all.iter_mut().find(|r| r.code == report.code && r.status == report.status) {
                Some(known) => {
                    known.touches_count += 1;
                    known.touches.push(name(id));
                }
                None => {
                    report.place = name(id);
                    (report.touches, report.touches_count) = (vec![name(id)], 1);
                    all.push(report);
                }
            }
        }
        (part, all)
    };
    [of(sioul_core::vdir::Kind::Calendars, Part::Calendars), of(sioul_core::vdir::Kind::Contacts, Part::Contacts)]
}

/// The codes of an exchange that are no failure: a file being written, what
/// was brought back, a deletion that waits for a word.
const NO_ISSUE: [&str; 6] = ["share-busy", "share-device-counts", "share-list-back", "share-settings-born", "share-vanished", "share-never-held"];

/// What an exchange said does not work (`share::Outcome::problems`, a code
/// and what it names): one report for each code, with what it touches. What
/// is in the health's files keeps its code and its count alone.
pub fn of_exchange(problems: &[String]) -> Vec<Report> {
    let mut all: BTreeMap<(Part, String), Report> = BTreeMap::new();
    for problem in problems {
        let (code, named) = problem.split_once(':').unwrap_or((problem, ""));
        if NO_ISSUE.contains(&code) {
            continue;
        }
        if !code.starts_with("share-") || code.contains(' ') {
            // An exchange that stopped says why in its own words.
            all.insert((Part::Sharing, "issue-exchange-stopped".into()), Report { part: Part::Sharing, code: "issue-exchange-stopped".into(), severity: Severity::Error, words: problem.clone(), retries: true, ..Report::default() });
            continue;
        }
        let health = named.contains("health") || code.contains("medicines") || code.starts_with("share-days-");
        let part = if health { Part::Health } else { Part::Sharing };
        let report = all.entry((part, code.to_string())).or_insert_with(|| Report {
            part,
            code: code.to_string(),
            severity: if matches!(code, "share-no-seal" | "share-sealed-otherwise" | "share-twin" | "share-other-seal" | "share-unreadable" | "share-behind" | "share-host-full" | "share-refused") { Severity::Error } else { Severity::Warning },
            patience: if matches!(code, "share-missing" | "share-missing-server" | "share-other-gap" | "share-other-cut" | "share-other-line" | "share-damaged") { Patience::Network } else { Patience::None },
            retries: true,
            ..Report::default()
        });
        match code {
            // Two numbers of bytes.
            "share-host-full" | "share-host-behind" => report.words = named.to_string(),
            // A part, and the Sioul that wrote it.
            "share-newer" => report.place = named.to_string(),
            // Another device, by its id.
            "share-other-seal" | "share-other-gap" | "share-other-cut" | "share-other-line" => report.place = named.to_string(),
            _ if !named.is_empty() && !health => {
                report.touches_count += 1;
                report.touches.push(named.strip_prefix("files/notes/").map_or_else(|| named.to_string(), |note| format!("sioul:note/{note}")));
            }
            _ => report.touches_count += 1,
        }
    }
    all.into_values().collect()
}

/// What Sioul's own link to the sharing folder's server says does not work,
/// for each side of it: what it tried, its server, what fails.
pub fn of_link(state: &crate::remote::State, sending: &crate::remote::Sending) -> Vec<(&'static str, String, Vec<Report>)> {
    let host = state.host();
    if host.is_empty() {
        return Vec::new();
    }
    let report = |op: &'static str, said: &str, words: &str| {
        let why = said.split(':').next().unwrap_or_default();
        let mut all = Vec::new();
        if !why.is_empty() {
            let passing = matches!(why, "network" | "waiting" | "server");
            all.push(Report {
                part: Part::Sharing,
                code: format!("issue-link-{why}"),
                op: op.to_string(),
                account: state.account.clone(),
                host: host.clone(),
                place: state.place.clone(),
                severity: if passing { Severity::Warning } else { Severity::Error },
                patience: if why == "waiting" { Patience::Day } else if passing { Patience::Network } else { Patience::None },
                words: words.to_string(),
                retries: why != "login",
                ..Report::default()
            });
        }
        (op, if state.account.is_empty() { host.clone() } else { state.account.clone() }, all)
    };
    vec![report("fetch", &state.said, ""), report("send", &sending.said, sending.failure.as_ref().map_or("", |f| f.words.as_str()))]
}

/// What an account's settings say of its connection.
pub fn of_account(account: &Account) -> Report {
    let host = if account.kind == AccountKind::Dav { account.url.as_deref().map(crate::hostclock::of_url) } else { account.host.as_deref().map(|host| crate::hostclock::of_server(host, account.port_or_default())) };
    Report {
        account: account.id.clone(),
        host: host.unwrap_or_default(),
        login: account.login().unwrap_or_default().to_string(),
        sign_in: account.auth.clone().unwrap_or_else(|| "password".to_string()),
        security: if account.kind == AccountKind::Dav { "tls" } else { account.security.as_str() }.to_string(),
        ..Report::default()
    }
}

/// A refusal as the syncs write it, `PUT <address>: 500: its words`: its
/// request, its status and the server's words.
fn answer(said: &str) -> (String, u16, String) {
    let parts: Vec<&str> = said.splitn(2, ' ').collect();
    if let [method, rest] = parts[..]
        && method.len() >= 3
        && method.bytes().all(|b| b.is_ascii_uppercase())
        && let Some((address, rest)) = rest.split_once(": ")
    {
        let (status, words) = rest.split_once(": ").unwrap_or((rest, ""));
        if let Ok(status) = status.trim().parse::<u16>() {
            return (format!("{method} {address}"), status, words.to_string());
        }
    }
    (String::new(), 0, said.to_string())
}

/// This device's own list: what it keeps, and what is read where it is.
pub fn here(state: &Path, config: &Config, now: i64) -> Listed {
    let entry = crate::devices::own(&crate::devices::own_path(state));
    let share = crate::share::Here::load(state);
    let mut listed = Listed {
        device: share.id.clone(),
        name: if entry.name.is_empty() { crate::lease::host_name() } else { entry.name },
        here: true,
        sioul: sioul_core::build::DESCRIBED.to_string(),
        private: !crate::files::is_sealed(&List::path(state)),
        ..Listed::default()
    };
    match List::load(&List::path(state)) {
        Ok(list) => {
            (listed.more, listed.dropped) = (list.more, list.dropped);
            listed.issues = list.listed().cloned().collect();
        }
        Err(_) => listed.unread = "unreadable",
    }
    let mut views = of_refusals(&Log::load(&Log::path(state)), config);
    views.extend(of_logins(&crate::hostclock::refusals(), config));
    views.extend(of_extensions(&extensions::load(&state.join("extensions.toml"))));
    views.extend(of_crashes(&state.join(sioul_core::crashlog::FOLDER), now));
    if share.folder_path().is_some() {
        views.extend(of_silent(&Peers::load(&Peers::path(state)), now));
    }
    for view in views {
        // The same fact said by the sync that met it: that one has more to say.
        let kept = listed.issues.iter().any(|i| i.id == view.id || (view.home != "refused" && i.state == State::Open && !i.scope().is_empty() && i.part == view.part && i.scope() == view.scope() && i.code == view.code));
        if !kept {
            listed.issues.push(view);
        }
    }
    sort(&mut listed.issues);
    listed
}

/// The other devices' lists, as their sealed entries said them when this one
/// last read them.
pub fn others(state: &Path, config: &Config) -> Vec<Listed> {
    if crate::share::Here::load(state).folder_path().is_none() {
        return Vec::new();
    }
    let mut all = Vec::new();
    for (id, seen) in Peers::load(&Peers::path(state)).peers {
        let Some(entry) = seen.entry.filter(|e| !e.left && seen.forgotten.is_none()) else { continue };
        let name = config.devices.get(&id).and_then(|said| said.name().map(str::to_string)).unwrap_or_else(|| entry.name.clone());
        let mut issues = entry.issues.clone().unwrap_or_default();
        sort(&mut issues);
        all.push(Listed {
            device: id,
            name,
            sioul: if entry.commit.is_empty() { entry.version.clone() } else { sioul_core::build::described(&entry.version, &entry.commit) },
            heard: seen.peer.heard,
            silent: entry.issues.is_none(),
            private: issues.iter().any(|i| i.private),
            issues,
            ..Listed::default()
        });
    }
    all.sort_by(|a, b| (&a.name, &a.device).cmp(&(&b.name, &b.device)));
    all
}

/// The devices' lists `device` names: `all` or "", `here`, a device's id or
/// its name, capitals aside; `Err` when none or several are named so.
///
/// # Errors
/// The word, when it names no device, or several.
pub fn lists(state: &Path, config: &Config, device: &str, now: i64) -> Result<Vec<Listed>, String> {
    let device = device.trim();
    let mut all = vec![here(state, config, now)];
    if device.eq_ignore_ascii_case("here") {
        return Ok(all);
    }
    all.extend(others(state, config));
    if device.is_empty() || device.eq_ignore_ascii_case("all") {
        return Ok(all);
    }
    let by_id = all.iter().any(|l| l.device == device);
    all.retain(|l| if by_id { l.device == device } else { l.name.to_lowercase() == device.to_lowercase() });
    if all.len() == 1 { Ok(all) } else { Err(device.to_string()) }
}

/// The open ones first, the errors before the warnings, the newest first.
fn sort(issues: &mut [Issue]) {
    issues.sort_by_key(|i| (i.state != State::Open, std::cmp::Reverse(i.severity), std::cmp::Reverse(i.last)));
}

/// What a device says of its issues in its entry: the open ones, short.
pub fn said(listed: &Listed) -> Vec<Issue> {
    let shorter = |issue: &Issue| {
        let mut issue = issue.clone();
        issue.words = words::one_line(&issue.words, SAID_WORDS);
        issue.request = words::one_line(&issue.request, SAID_WORDS);
        issue.touches.truncate(SAID_TOUCHES);
        issue.samples.clear();
        if listed.private { issue.private() } else { issue }
    };
    listed.issues.iter().filter(|i| i.state == State::Open).take(SAID_MOST).map(shorter).collect()
}

/// Whether an entry may say its issues again (`say_in_entry`): asked before they are read.
pub fn due_in_entry(entry: &crate::devices::Entry, now: i64) -> bool {
    entry.issues.is_none() || !(0..SAID_AGAIN).contains(&(now - entry.issues_at))
}

/// The others' issues as this device keeps them where its files are not
/// sealed: without what names an account, a server or a file.
pub fn keep_private(peers: &mut Peers) {
    for entry in peers.peers.values_mut().filter_map(|seen| seen.entry.as_mut()) {
        for issue in entry.issues.iter_mut().flatten().filter(|i| !i.private) {
            *issue = std::mem::take(issue).private();
        }
    }
}

/// `now_said` in the place of what an entry says (`Entry::issues`,
/// `Entry::issues_at`) when it is time to: at once the first time, then once
/// an hour at most when the set changed, and every six hours for its counts.
pub fn say_in_entry(entry: &mut crate::devices::Entry, now_said: Vec<Issue>, now: i64) {
    let set = |issues: &[Issue]| -> std::collections::BTreeSet<(String, Severity)> { issues.iter().map(|i| (i.id.clone(), i.severity)).collect() };
    let since = now - entry.issues_at;
    let due = match &entry.issues {
        None => true,
        Some(before) if *before == now_said => false,
        Some(before) => !(0..RECOUNTED).contains(&since) || (since >= SAID_AGAIN && set(before) != set(&now_said)),
    };
    if due {
        entry.issues = Some(now_said);
        entry.issues_at = now;
    }
}

// ---------------------------------------------------------------- what has its own place

/// One issue for all that one server answers the same.
fn of_refusals(log: &Log, config: &Config) -> Vec<Issue> {
    let mut all: BTreeMap<String, Issue> = BTreeMap::new();
    for entry in &log.entries {
        let cause = refused::cause(entry);
        // A passing failure is an issue once it lasts, as everywhere else.
        let lasts = match cause {
            Cause::Network => entry.tries >= 3 && entry.last - entry.first >= 30 * 60,
            Cause::Busy => entry.last - entry.first >= 86_400,
            _ => true,
        };
        if !lasts {
            continue;
        }
        let account = config.accounts.iter().find(|a| a.id == entry.account);
        let part = match entry.place {
            Place::Calendars => Part::Calendars,
            Place::Contacts => Part::Contacts,
            Place::Files => Part::Files,
        };
        let address = entry.request.split_once(' ').map_or("", |(_, address)| address);
        let report = Report {
            part,
            code: format!("refused-cause-{}", cause.word()),
            op: tried_word(entry.tried).to_string(),
            account: entry.account.clone(),
            host: if address.is_empty() { String::new() } else { crate::hostclock::of_url(address) },
            severity: if matches!(cause, Cause::Network | Cause::Busy) { Severity::Warning } else { Severity::Error },
            status: entry.status,
            from: From::Server,
            words: entry.words.clone(),
            request: entry.request.clone(),
            touches: vec![touched(entry)],
            retries: !entry.held,
            next: entry.next,
            ..account.map(|a| Report { host: String::new(), ..of_account(a) }).unwrap_or_default()
        };
        let mut issue = Issue::of(report, entry.last * 1000, "");
        issue.state = State::Open;
        issue.home = "refused".to_string();
        issue.first = entry.first * 1000;
        issue.since = issue.first;
        issue.count = u64::from(entry.tries.max(1));
        issue.held = u64::from(entry.held);
        match all.entry(issue.id.clone()) {
            std::collections::btree_map::Entry::Vacant(place) => {
                place.insert(issue);
            }
            std::collections::btree_map::Entry::Occupied(mut place) => {
                let known = place.get_mut();
                known.first = known.first.min(issue.first);
                known.since = known.first;
                known.count += issue.count;
                known.held += issue.held;
                known.touches_count += 1;
                known.touches.extend(issue.touches);
                known.retries |= issue.retries;
                known.next = if known.next == 0 || issue.next == 0 { 0 } else { known.next.min(issue.next) };
                if issue.last > known.last {
                    (known.last, known.words, known.request) = (issue.last, issue.words, issue.request);
                }
            }
        }
    }
    all.into_values().collect()
}

fn tried_word(tried: Tried) -> &'static str {
    match tried {
        Tried::Send => "send",
        Tried::Change => "change",
        Tried::Remove => "remove",
    }
}

/// An item that did not reach its server, by its address in Sioul.
fn touched(entry: &refused::Entry) -> String {
    let id = if entry.uid.is_empty() { &entry.file } else { &entry.uid };
    format!("sioul:{}/{id}", entry.what)
}

/// The logins a server refused, not sent again until they are given again.
fn of_logins(refusals: &[crate::hostclock::LoginRefused], config: &Config) -> Vec<Issue> {
    let mut all = Vec::new();
    for refusal in refusals {
        let known = [(refusal.host.clone(), refusal.login.clone())];
        let account = config.accounts.iter().find(|a| crate::hostclock::refuses(a, &known));
        let part = if account.is_some_and(|a| a.kind == AccountKind::Dav) { Part::Calendars } else { Part::Mail };
        let error = crate::password_refused(&refusal.host, &refusal.said);
        let report = Report {
            part,
            code: error.code().to_string(),
            op: "sign-in".to_string(),
            host: refusal.host.clone(),
            login: refusal.login.clone(),
            severity: Severity::Error,
            from: From::Server,
            words: error.detail().to_string(),
            ..account.map(of_account).unwrap_or_default()
        };
        let mut issue = Issue::of(report, refusal.at * 1000, "");
        issue.state = State::Open;
        issue.home = "hosts".to_string();
        all.push(issue);
    }
    all
}

/// The sentence that says an extension's problem (`Installed::problem`), and
/// whose doing it is most likely.
const EXTENSION_PROBLEMS: [(&str, &str); 18] = [
    ("sign-in", "extension-problem-sign-in"),
    ("unreachable", "extension-problem-unreachable"),
    ("refused", "extension-problem-refused"),
    ("changed", "extension-problem-changed"),
    ("stopped-time", "extension-stopped-time"),
    ("stopped-memory", "extension-stopped-memory"),
    ("stopped-error", "extension-stopped-error"),
    ("stopped-nonsense", "extension-stopped-nonsense"),
    ("stopped-asks-more", "extension-stopped-asks-more"),
    ("stopped-interface", "extension-stopped-interface"),
    ("stopped-unread", "extension-stopped-unread"),
    ("stopped-removed", "extension-stopped-removed"),
    ("stopped-panicked", "extension-stopped-panicked"),
    ("settings", "extension-problem-settings"),
    ("keyring", "extension-problem-keyring"),
    ("record", "extension-problem-record"),
    ("withdrawn", "extension-problem-withdrawn"),
    ("form-wait", "extension-problem-form-wait"),
];

/// The message that says an extension's problem.
pub fn extension_code(problem: &str) -> &'static str {
    EXTENSION_PROBLEMS.iter().find(|(word, _)| *word == problem).map_or("extension-problem-other", |(_, id)| id)
}

/// What an extension's problem files: the same from the window that met it
/// and from the record that keeps it.
pub fn of_problem(id: &str, version: &str, problem: &str, detail: &str) -> Report {
    Report {
        part: Part::Extension,
        code: extension_code(problem).to_string(),
        op: "refresh".to_string(),
        extension: id.to_string(),
        version: version.to_string(),
        severity: if problem == "unreachable" { Severity::Warning } else { Severity::Error },
        patience: if problem == "unreachable" { Patience::Network } else { Patience::None },
        from: From::Extension,
        words: detail.to_string(),
        retries: matches!(problem, "unreachable" | "changed" | "record" | "keyring") || problem.starts_with("stopped-"),
        ..Report::default()
    }
}

/// A mail account's round: what it says when it failed, all closed when it went.
pub fn mail(issues: &sioul_core::issues::Issues, account: &Account, result: &Result<crate::Report, SyncError>) {
    match result {
        Ok(report) => {
            issues.went(Part::Mail, &account.id, "fetch");
            let refused = report.drafts_refused.iter().map(|words| Report { part: Part::Mail, code: "sync-drafts-refused".into(), words: words.clone(), from: From::Server, retries: true, ..of_account(account) });
            issues.stated(Part::Mail, &account.id, "drafts", refused.collect());
        }
        Err(e) => {
            if let Some(report) = of_error(Part::Mail, "fetch", account, e) {
                issues.failed(report);
            }
        }
    }
}

/// What an extension files itself, in any reply: its own code under its id
/// (`<id>:<code>`), its version from this device's record, never from the
/// reply; how many it said beyond those taken, as one of its own.
pub fn of_said(id: &str, version: &str, said: &[sioul_core::extensions::reply::IssueReply], more: usize) -> Vec<Report> {
    let of = |code: &str| Report { part: Part::Extension, code: format!("{id}:{code}"), op: "issues".into(), extension: id.into(), version: version.into(), from: From::Extension, severity: Severity::Warning, ..Report::default() };
    let mut reports: Vec<Report> = said
        .iter()
        .map(|issue| Report {
            severity: if issue.error { Severity::Error } else { Severity::Warning },
            words: issue.words.clone(),
            // The service's ids, under the extension's: never an address of Sioul's.
            touches: issue.touches.iter().map(|thing| format!("{id}:{thing}")).collect(),
            touches_count: issue.touches.len() as u64,
            retries: issue.retries,
            ..of(&issue.code)
        })
        .collect();
    if more > 0 {
        reports.push(Report { touches_count: more as u64, ..of("too-many") });
    }
    reports
}

/// The open issues of the extension `id` in `list`, as its next `refresh`
/// call carries them: its own alone, the newest first, without their words.
pub fn carried(list: &List, id: &str) -> Vec<crate::extensions::Known> {
    let mut own: Vec<&Issue> = list.listed().filter(|i| i.part == Part::Extension && i.extension == id && i.state == State::Open).collect();
    own.sort_by_key(|i| std::cmp::Reverse(i.last));
    own.iter()
        .take(crate::extensions::MOST_KNOWN)
        .map(|i| {
            let its = i.code.split_once(':').map(|(_, code)| code.to_string());
            let by = if its.is_some() { "extension" } else { "sioul" };
            let since = jiff::Timestamp::from_millisecond(i.since).unwrap_or_default().round(jiff::Unit::Second).unwrap_or_default().to_string();
            crate::extensions::Known { code: its.unwrap_or_else(|| i.code.clone()), since, count: i.count, by }
        })
        .collect()
}

fn of_extensions(state: &extensions::State) -> Vec<Issue> {
    let mut all = Vec::new();
    for installed in &state.extensions {
        let Some(problem) = installed.problem.as_deref().filter(|_| installed.enabled && !installed.leaving) else { continue };
        let mut issue = Issue::of(of_problem(&installed.offer.id, &installed.offer.version, problem, &installed.detail), installed.last_run * 1000, "");
        issue.state = State::Open;
        issue.home = "extension".to_string();
        all.push(issue);
    }
    all
}

/// The crash reports, those of one cause together: open two weeks.
fn of_crashes(folder: &Path, now: i64) -> Vec<Issue> {
    let mut all: Vec<Issue> = Vec::new();
    for path in sioul_core::crashlog::reports(folder) {
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(at) = crash_time(&name) else { continue };
        let words = crash_words(&text);
        let report = Report { code: if text.starts_with("Sioul stopped") { "issue-crash" } else { "issue-error-met" }.to_string(), op: "run".to_string(), severity: Severity::Error, words, touches: vec![format!("log/{name}")], ..Report::default() };
        let mut issue = Issue::of(report, at * 1000, "");
        (issue.state, issue.closed) = if now - at < CRASH_OPEN { (State::Open, 0) } else { (State::Closed, (at + CRASH_OPEN) * 1000) };
        issue.home = "crash".to_string();
        issue.sioul = text.lines().find_map(|l| l.strip_prefix("Sioul ")?.split_once(" on ").map(|(v, _)| v.to_string())).unwrap_or_default();
        match all.iter_mut().find(|i| i.id == issue.id) {
            Some(known) => {
                // The reports come the oldest first.
                let (first, count) = (known.first, known.count + 1);
                let mut touches = std::mem::take(&mut known.touches);
                touches.extend(issue.touches);
                *known = Issue { first, since: first, count, touches_count: count, touches, ..issue };
            }
            None => all.push(issue),
        }
    }
    all
}

/// When a report was written, from its name (`crash-YYYYMMDD-HHMMSS.txt`, UTC).
fn crash_time(name: &str) -> Option<i64> {
    let stamp = name.strip_prefix("crash-")?.get(..15)?;
    let at = jiff::civil::DateTime::strptime("%Y%m%d-%H%M%S", stamp).ok()?;
    Some(at.to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp().as_second())
}

/// The line of a report that says what stopped Sioul.
fn crash_words(text: &str) -> String {
    let lines = || text.lines().map(str::trim);
    lines().find(|l| l.starts_with("Rust panic") || l.starts_with("signal ")).or_else(|| lines().find(|l| l.contains("TypeError") || l.contains("ReferenceError"))).unwrap_or_default().to_string()
}

/// The sharing's devices not heard for a day, those that still count.
fn of_silent(peers: &Peers, now: i64) -> Vec<Issue> {
    let mut all = Vec::new();
    for (id, seen) in &peers.peers {
        let heard = seen.peer.heard;
        let counts = seen.off.is_none() && seen.forgotten.is_none() && !seen.entry.as_ref().is_some_and(|e| e.left);
        if !counts || heard == 0 || now - heard < SILENT || now - heard >= sioul_core::health::SILENT_DAYS * 86_400 {
            continue;
        }
        let name = seen.entry.as_ref().map(|e| e.name.clone()).unwrap_or_default();
        let report = Report { part: Part::Sharing, code: "issue-device-silent".to_string(), op: "hear".to_string(), host: id.clone(), place: name, retries: true, ..Report::default() };
        let mut issue = Issue::of(report, heard * 1000, "");
        issue.state = State::Open;
        issue.home = "devices".to_string();
        all.push(issue);
    }
    all
}

// ---------------------------------------------------------------- what it says

/// A sentence with what it names.
fn with(tr: &Translator, id: &str, said: &[(&'static str, String)]) -> String {
    let mut args = i18n::args();
    for (name, value) in said {
        // A number goes as one, so that "one" and "other" choose by it.
        match value.parse::<i64>() {
            Ok(n) if n.to_string() == *value => args.set(*name, n),
            _ => args.set(*name, value.clone()),
        }
    }
    tr.text(id, Some(&args))
}

/// The sentence that says an issue: its code's, else the one of its part.
pub fn says(tr: &Translator, issue: &Issue) -> String {
    let mut args = i18n::args();
    let first = issue.touches.first().map(|t| t.rsplit_once(':').map_or(t.as_str(), |(_, name)| name)).unwrap_or_default();
    let file = match issue.touches_count {
        0 | 1 if !first.is_empty() => first.to_string(),
        _ => with(tr, "issue-files", &[("n", issue.touches_count.max(1).to_string())]),
    };
    let detail = if issue.words.is_empty() { &issue.place } else { &issue.words };
    let name = [&issue.extension, &issue.place].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default();
    args.set("account", if issue.account.is_empty() { issue.host.clone() } else { issue.account.clone() });
    args.set("detail", detail.clone());
    args.set("said", if detail.trim().is_empty() { "none" } else { "some" });
    args.set("host", issue.host.clone());
    args.set("names", issue.words.clone());
    args.set("time", if issue.next > 0 { moment(issue.next * 1000) } else { String::new() });
    args.set("name", name);
    args.set("minutes", "10");
    args.set("file", file.clone());
    args.set("copy", file);
    args.set("count", i64::try_from(issue.touches_count).unwrap_or(i64::MAX));
    let known = |id: &str| tr.text(id, None) != id;
    if issue.part == Part::Extension && issue.code.contains(':') {
        return tr.text("issue-extension", Some(&args));
    }
    if issue.code == "share-newer" {
        let part = format!("share-part-{}", issue.place);
        args.set("part", if known(&part) { tr.text(&part, None) } else { issue.place.clone() });
        return tr.text("issue-newer", Some(&args));
    }
    if let Some(why) = issue.code.strip_prefix("issue-link-") {
        let why = format!("share-backup-why-{}", if why == "waiting" { "wait" } else { why });
        args.set("why", tr.text(if known(&why) { &why } else { "share-backup-why-server" }, None));
        return tr.text("issue-link", Some(&args));
    }
    if matches!(issue.code.as_str(), "share-host-full" | "share-host-behind") {
        let (left, other) = issue.words.split_once(':').unwrap_or((&issue.words, "0"));
        let size = |n: &str| format!("{} MB", n.parse::<u64>().unwrap_or(0).div_ceil(1_000_000));
        args.set("left", size(left));
        args.set("need", size(other));
        args.set("behind", size(other));
    }
    if known(&issue.code) {
        return tr.text(&issue.code, Some(&args));
    }
    args.set("code", issue.code.clone());
    tr.text("issue-other", Some(&args))
}

/// Whose doing an issue most likely is, a word, and why, in English: a hint
/// for whoever looks into it, read from a table and never sure.
pub fn likely(issue: &Issue) -> (String, &'static str) {
    let code = issue.code.as_str();
    let is = |words: &[&str]| words.iter().any(|w| code.contains(w));
    let said = |who: &str, why: &'static str| (who.to_string(), why);
    if issue.words.contains("X-SIOUL-") {
        return said("sioul", "the server's words name a property that Sioul writes");
    }
    if issue.part == Part::Extension {
        return match code {
            "extension-problem-sign-in" | "extension-problem-form-wait" => said("yours", "its sign-in must be given again"),
            "extension-problem-keyring" | "extension-problem-record" | "extension-problem-settings" => said("yours", "this device's keyring, disk or settings file refused"),
            "extension-problem-unreachable" | "extension-problem-refused" => said("server", "its service did not answer, or refused"),
            "extension-problem-withdrawn" => said("none", "it is no longer in the list of extensions"),
            "extension-stopped-panicked" => said("sioul", "Sioul's own side of the call stopped"),
            _ => (format!("extension:{}", issue.extension), "the extension's own code or its service's form"),
        };
    }
    match code {
        "issue-link-login" => return said("yours", "the password of the sharing folder's server must be given again"),
        "issue-link-network" | "issue-link-server" | "issue-link-waiting" => return said("server", "the sharing folder's server did not answer, or refused"),
        "issue-link-quota" | "issue-link-disk" => return said("yours", "no room left, on the server or on this device"),
        "share-too-big" => return said("none", "works as designed: a file over the limit stays on its device"),
        "share-name-clash" => return said("yours", "two names that this device's storage takes for one"),
        "issue-device-silent" => return said("yours", "that device is off, away or without a network"),
        "issue-crash" | "issue-error-met" => return said("sioul", "a stop or an error of Sioul's own"),
        _ => {}
    }
    if is(&["app-password", "sync-error-login", "no-password", "-again", "-testing", "unconfirmed", "too-many"]) {
        return said("yours", "only you can give a password or sign in again");
    }
    if is(&["cause-full", "no-room", "host-full", "host-behind", "error-disk", "no-room-to-make"]) {
        return said("yours", "no room left, on the server or on this device");
    }
    if is(&["tls-name", "no-server", "error-address", "other-host", "read-only", "cause-gone", "no-right", "no-folder"]) {
        return said("settings", "the account's settings, or the rights its server gives it");
    }
    if is(&["network", "not-found", "error-wait", "cause-busy", "missing-server"]) {
        return said("server", "no answer, or a busy one: the network or the server");
    }
    if (500..600).contains(&issue.status) {
        return if issue.touches_count >= 5 { said("sioul", "one same answer for many items of one server: most likely what Sioul sends") } else { said("server", "an error of the server's own") };
    }
    if issue.status >= 400 {
        return said("sioul", "the server refuses the form of what Sioul sends");
    }
    said("sioul", "not told apart: look into Sioul first")
}

/// The ways out that apply, as words an agent or a person can follow, in English.
pub fn ways(issue: &Issue) -> Vec<String> {
    if issue.home == "refused" || issue.code.starts_with("refused-cause-") {
        let entry = refused::Entry {
            place: match issue.part {
                Part::Contacts => Place::Contacts,
                Part::Files => Place::Files,
                _ => Place::Calendars,
            },
            tried: match issue.op.as_str() {
                "change" => Tried::Change,
                "remove" => Tried::Remove,
                _ => Tried::Send,
            },
            status: issue.status,
            words: issue.words.clone(),
            held: issue.touches_count > 0 && issue.held == issue.touches_count,
            ..refused::Entry::default()
        };
        return refused::ways(&entry).into_iter().map(|w| w.word().to_string()).collect();
    }
    let way = match likely(issue).0.as_str() {
        "yours" if issue.code == "share-name-clash" => "rename one of the two",
        "yours" if issue.part == Part::Extension => "sign in again on the extension's card (Settings, Extensions)",
        "yours" if issue.code == "issue-device-silent" => "open Sioul on that device, or say on its card that it is off",
        "yours" if issue.code.contains("full") || issue.code.contains("room") || issue.code.contains("disk") => "make room",
        "yours" => "give the password again, or sign in again, on the account's card",
        "settings" => "check the account's settings",
        _ => return Vec::new(),
    };
    vec![way.to_string()]
}

/// A moment (Unix milliseconds) as the list says it: `2026-12-30 07:05`, in the zone shown.
pub fn moment(at: i64) -> String {
    jiff::Timestamp::from_millisecond(at).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

/// Every field an issue has, by its name in the language shown, in order;
/// those it has nothing for left out.
pub fn fields(tr: &Translator, issue: &Issue) -> Vec<(String, String)> {
    let word = |id: &str| tr.text(id, None);
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut add = |name: &str, value: String| {
        if !value.trim().is_empty() {
            fields.push((word(&format!("issue-field-{name}")), value));
        }
    };
    add("state", if issue.state == State::Closed { with(tr, "issue-closed-at", &[("when", moment(issue.closed))]) } else { word("issue-open") });
    add("severity", word(&format!("issue-severity-{}", issue.severity.word())));
    add("part", word(&format!("issue-part-{}", issue.part.word())));
    add("tried", issue.op.clone());
    add("account", issue.account.clone());
    add("login", issue.login.clone());
    add("sign-in", issue.sign_in.clone());
    add("extension", [issue.extension.as_str(), issue.version.as_str()].join(" ").trim().to_string());
    add("server", issue.host.clone());
    add("security", issue.security.clone());
    add("place", issue.place.clone());
    add("request", issue.request.clone());
    add("status", if issue.status > 0 { issue.status.to_string() } else { String::new() });
    add(if issue.from == From::Sioul { "detail" } else { "words" }, issue.words.clone());
    add("samples", issue.samples.join("\n"));
    add("first", moment(issue.first));
    add("last", moment(issue.last));
    add("count", issue.count.to_string());
    let left = issue.touches_count.saturating_sub(issue.touches.len() as u64);
    let mut touches = issue.touches.join("\n");
    if left > 0 {
        touches = format!("{touches}{}{}", if touches.is_empty() { "" } else { "\n" }, with(tr, "issue-touches-more", &[("n", left.to_string())]));
    }
    add("touches", touches);
    add("held", if issue.held > 0 { issue.held.to_string() } else { String::new() });
    add("retry", match (issue.state, issue.retries, issue.next) {
        (State::Closed, ..) => String::new(),
        (_, true, next) if next * 1000 > issue.last => with(tr, "issue-retry-at", &[("when", moment(next * 1000))]),
        (_, true, _) => word("issue-retry-yes"),
        _ => word("issue-retry-no"),
    });
    let (who, why) = likely(issue);
    add("likely", format!("{who}: {why}"));
    add("sioul", issue.sioul.clone());
    add("process", issue.process.clone());
    add("code", issue.code.clone());
    add("id", issue.id.clone());
    if issue.private {
        add("private", word("issue-private"));
    }
    fields
}

/// One issue in plain text: its sentence, then each of its fields on a line.
pub fn text_of(tr: &Translator, issue: &Issue) -> String {
    let mut text = says(tr, issue);
    for (name, value) in fields(tr, issue) {
        text.push_str(&format!("\n  {name}: {}", value.replace('\n', "\n    ")));
    }
    text
}

/// A device's line above its list: its name, its Sioul, and what its list lacks.
pub fn head_of(tr: &Translator, listed: &Listed) -> String {
    let mut head = with(tr, "issue-device", &[("name", words::one_line(&listed.name, 100)), ("sioul", words::one_line(&listed.sioul, 60))]);
    if listed.heard > 0 {
        head.push_str(&format!(" {}", with(tr, "issue-device-heard", &[("when", moment(listed.heard * 1000))])));
    }
    let notes = [
        (listed.silent, with(tr, "issue-device-older", &[("sioul", listed.sioul.clone())])),
        (!listed.unread.is_empty(), tr.text("issue-unread", None)),
        (listed.private, tr.text("issue-private", None)),
        (listed.more + listed.dropped > 0, with(tr, "issue-at-least", &[("n", (listed.more + listed.dropped).to_string())])),
    ];
    for (_, note) in notes.into_iter().filter(|(holds, _)| *holds) {
        head.push_str(&format!("\n  {note}"));
    }
    head
}

/// Lists in plain text, `keep` choosing the issues said.
pub fn text(tr: &Translator, lists: &[Listed], keep: impl Fn(&Issue) -> bool) -> String {
    let mut text = String::new();
    for listed in lists {
        text.push_str(&head_of(tr, listed));
        text.push('\n');
        let shown: Vec<&Issue> = listed.issues.iter().filter(|i| keep(i)).collect();
        if shown.is_empty() && !listed.silent && listed.unread.is_empty() {
            text.push_str(&format!("  {}\n", tr.text("issue-none", None)));
        }
        for issue in shown {
            text.push_str(&format!("\n{}\n", text_of(tr, issue)));
        }
        text.push('\n');
    }
    text.trim_end().to_string() + "\n"
}

/// Lists as the agents' tool gives them: the same issue on several devices
/// once, each device's own count in `seen`.
pub fn json(tr: &Translator, lists: &[Listed], keep: impl Fn(&Issue) -> bool) -> serde_json::Value {
    use serde_json::{Value, json};
    let or_null = |text: &str| if text.is_empty() { Value::Null } else { json!(text) };
    let time = |at: i64| if at > 0 { json!(moment(at).replacen(' ', "T", 1)) } else { Value::Null };
    let mut order: Vec<&Issue> = Vec::new();
    let mut seen: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for listed in lists {
        for issue in listed.issues.iter().filter(|i| keep(i)) {
            let place = seen.entry(issue.id.as_str()).or_default();
            if place.is_empty() {
                order.push(issue);
            }
            place.push(json!({
                "device": or_null(&listed.device),
                "name": listed.name,
                "open": issue.state != State::Closed,
                "sioul": or_null(&issue.sioul),
                "process": or_null(&issue.process),
                "first": time(issue.first),
                "last": time(issue.last),
                "count": issue.count,
                "touches_count": issue.touches_count,
            }));
        }
    }
    let issues: Vec<Value> = order
        .into_iter()
        .map(|issue| {
            let (who, why) = likely(issue);
            json!({
                "id": issue.id,
                "severity": issue.severity.word(),
                "open": issue.state != State::Closed,
                "closed": time(issue.closed),
                "part": issue.part.word(),
                "code": issue.code,
                "says": says(tr, issue),
                "op": or_null(&issue.op),
                "scope": {
                    "account": or_null(&issue.account),
                    "login": or_null(&issue.login),
                    "sign_in": or_null(&issue.sign_in),
                    "host": or_null(&issue.host),
                    "security": or_null(&issue.security),
                    "place": or_null(&issue.place),
                    "extension": or_null(&issue.extension),
                    "version": or_null(&issue.version),
                },
                "request": or_null(&issue.request),
                "status": if issue.status > 0 { json!(issue.status) } else { Value::Null },
                "words": if issue.words.is_empty() { Value::Null } else { json!({ "from": issue.from.word(), "text": issue.words }) },
                "samples": issue.samples,
                "seen": seen.remove(issue.id.as_str()).unwrap_or_default(),
                "touches": issue.touches,
                "retry": { "by_itself": issue.retries, "next": time(issue.next * 1000), "held": issue.held },
                "likely": who,
                "why": why,
                "ways": ways(issue),
                "home": if issue.home.is_empty() { "issues" } else { &issue.home },
                "details_left_out": issue.private,
            })
        })
        .collect();
    json!({
        "devices": lists.iter().map(|l| json!({
            "device": or_null(&l.device),
            "name": l.name,
            "here": l.here,
            "sioul": or_null(&l.sioul),
            "heard": time(l.heard * 1000),
            "says": if l.silent { Value::Null } else { json!(l.issues.iter().filter(|i| keep(i)).count()) },
            "at_least": l.more + l.dropped > 0,
            "unread": or_null(l.unread),
        })).collect::<Vec<_>>(),
        "issues": issues,
        "log": { "more": lists.iter().map(|l| l.more).sum::<u64>(), "dropped": lists.iter().map(|l| l.dropped).sum::<u64>() },
    })
}

/// Lists as others may read them, to be copied: no name of a server, of an
/// account, of a person, of a file nor of a device; the same account and the
/// same server keep one number.
pub fn for_others(lists: &[Listed]) -> Vec<Listed> {
    let mut accounts: Vec<String> = Vec::new();
    let mut hosts: Vec<String> = Vec::new();
    let number = |known: &mut Vec<String>, name: &str, what: &str| -> String {
        if name.is_empty() {
            return String::new();
        }
        let at = known.iter().position(|k| k == name).unwrap_or_else(|| {
            known.push(name.to_string());
            known.len() - 1
        });
        format!("<{what} {}>", at + 1)
    };
    let mut out = Vec::new();
    for (n, listed) in lists.iter().enumerate() {
        let mut shown = Listed { device: String::new(), name: format!("<device {}>", n + 1), private: false, ..listed.clone() };
        for issue in &mut shown.issues {
            let bare = issue.host.split(':').next().unwrap_or_default().to_string();
            let account = issue.account.clone();
            let mut said = issue.clone().private();
            let hide: Vec<&str> = [bare.as_str(), account.as_str()].into_iter().filter(|w| w.chars().count() >= 3).collect();
            said.words = words::for_others(&said.words, &hide);
            said.samples = said.samples.iter().map(|s| words::for_others(s, &hide)).collect();
            said.account = number(&mut accounts, &account, "account");
            said.host = number(&mut hosts, &issue.host, "server");
            said.touches.clear();
            said.private = false;
            *issue = said;
        }
        out.push(shown);
    }
    out
}

#[cfg(test)]
#[path = "issues_tests.rs"]
mod tests;
