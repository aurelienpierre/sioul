// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Contacts and calendars behind the window.
//!
//! What you change is written to the folders on disk at once, then the
//! account's sync sends it, right away when the server answers, later when it
//! does not: nothing waits on the network. Each contacts-and-calendars account
//! syncs in the background every fifteen minutes, and at once after a change
//! here. Deleting waits ten seconds with "Undo", as in the mail.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, config_path, json, load_config, say, set_status_background, show, tell, tr};
use crate::mail;
use cxx_qt_lib::QString;
use jiff::tz::TimeZone;
use jiff::Timestamp;
#[cfg(test)]
use jiff::Zoned;
use sioul_core::agenda::{self, EventEdit};
use sioul_core::config::{self, Account};
use sioul_core::contacts::{self, ContactEdit};
use sioul_core::vdir::{self, Collection, Kind};
use sioul_core::{maildir, reading, view};
use sioul_sync::dav::{self, Homes};
use sioul_sync::{Control, SyncError, google, secret};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Between two syncs of an account's contacts and calendars, unless something changed here.
const DAV_PAUSE: Duration = Duration::from_secs(15 * 60);

/// What the contacts and agenda pages show: their filters and their stretch of days.
#[derive(Clone)]
pub(crate) struct PimState {
    /// The Contacts page's filters, the search among them (`contactfilter`),
    /// kept on this device as it changes (`contacts-view.toml`).
    pub filter: sioul_core::contactfilter::Filter,
    pub from: jiff::civil::Date,
    pub days: i64,
    /// What comes only: events over already are left out (the list opened on today).
    pub upcoming: bool,
    /// What comes, the list (`agenda::Mode::Comes`), however many days it holds: it
    /// loads on as the list is scrolled, never cut at two weeks.
    pub comes: bool,
    /// Words searched in the Agenda's Jour, Semaine and Mois (the views' one
    /// head): the grid draws the events that hold them all; "" draws every one.
    pub words: String,
}

impl Default for PimState {
    fn default() -> PimState {
        PimState { filter: sioul_core::contactfilter::Filter::load(&sioul_core::contactfilter::Filter::default_path()), from: sioul_core::zone::now().date(), days: crate::agenda::COMES_FIRST_DAYS, upcoming: true, comes: true, words: String::new() }
    }
}

/// Computes the contacts on a thread and shows them; the agenda follows in
/// its own job (`agenda::show_agenda`), from the same change.
#[track_caller]
pub(crate) fn show_pim(qt: &QtThread, shared: &Arc<Shared>) {
    shared.asked.pim_now();
    crate::agenda::show_agenda(qt, shared);
    let qt = qt.clone();
    crate::backend::coalesced(shared, "contacts", |s| &s.pim_job, move |shared| {
        let generation = shared.pim_generation.fetch_add(1, Ordering::Relaxed) + 1;
        let state = shared.pim.lock().map(|s| s.clone()).unwrap_or_default();
        let (removed, skipped) = mail::hidden_pim(shared);
        // The phone's home-screen card reads its month of events again (homecard.rs).
        crate::homecard::agenda_seen(&shared.hours, &removed, &skipped);
        let everyone: Vec<contacts::Contact> = contacts::all().into_iter().filter(|c| !removed.contains(Path::new(&c.key))).collect();
        let contacts = json(&view::contacts_filtered(&everyone, &state.filter, &load_config(), tr()));
        let _ = qt.queue(move |mut sioul| {
            // Only the newest (see `backend::show`).
            if sioul.shared().pim_generation.load(Ordering::Relaxed) != generation || sioul.shared().pim_shown_generation.fetch_max(generation, Ordering::Relaxed) > generation {
                return;
            }
            sioul.as_mut().set_contacts(QString::from(&contacts));
        });
        shared.asked.pim_now();
    });
}

/// The calendars' events from `from` to `to`, those whose deletion waits
/// aside, before their tasks are known (`agenda::occurrences_between`; the home card marks
/// them with the tasks of its plan).
pub(crate) fn agenda_read(from: i64, to: i64, removed: &std::collections::BTreeSet<PathBuf>, skipped: &std::collections::BTreeSet<(PathBuf, i64)>) -> Vec<agenda::Occurrence> {
    without_waiting(agenda::occurrences(from, to), removed, skipped)
}

/// Occurrences read, those whose deletion waits ("Undo": `mail::hidden_pim`) left out:
/// what every agenda reads (`agenda_read`), Health's week too.
pub(crate) fn without_waiting(occurrences: Vec<agenda::Occurrence>, removed: &std::collections::BTreeSet<PathBuf>, skipped: &std::collections::BTreeSet<(PathBuf, i64)>) -> Vec<agenda::Occurrence> {
    occurrences.into_iter().filter(|o| !removed.contains(Path::new(&o.key)) && !skipped.contains(&(PathBuf::from(&o.key), o.start))).collect()
}

/// The account a contact or event file belongs to, from its folder.
pub(crate) fn account_of(path: &Path) -> Option<String> {
    [Kind::Contacts, Kind::Calendars]
        .into_iter()
        .find_map(|kind| path.strip_prefix(kind.root()).ok().and_then(|rest| rest.components().next()).map(|c| c.as_os_str().to_string_lossy().to_string()))
}

/// Where the categories of the event at `path` (its text `text`) are written
/// (`event_categories::home`): its calendar's mark and who keeps it; a file
/// of no calendar known is taken as one read only.
pub(crate) fn categories_home(path: &Path, text: &str) -> sioul_core::event_categories::Home {
    let calendar = collection_of(path);
    let read_only = calendar.as_ref().is_none_or(|c| c.read_only);
    let provider = calendar.as_ref().map_or(sioul_core::capabilities::Provider::Local, |c| sioul_core::capabilities::provider_of_collection(load_config().account(&c.account), c));
    sioul_core::event_categories::home(agenda::with_others(text), read_only, sioul_core::event_categories::keeps(provider))
}

/// The collection a file is in.
pub(crate) fn collection_of(path: &Path) -> Option<Collection> {
    let dir = path.parent()?;
    [Kind::Contacts, Kind::Calendars].into_iter().flat_map(vdir::collections).find(|c| c.dir == dir)
}

/// Whether a calendar stays on this device alone (21 October 2026): this
/// device's own (`vdir::LOCAL`) while the sharing does not carry them (no
/// sharing set up, or its part "lists" off here), or never does (`vdir::ALONE`).
/// A server's calendar is on every device that has its account.
pub(crate) fn here_only(calendar: &Collection) -> bool {
    calendar.account == vdir::LOCAL && (calendar.alone() || !(crate::share::configured() && crate::share::shares("lists")))
}

/// A file inside Sioul's address books and calendars, never elsewhere: no
/// "..", which `starts_with` would let through ("contacts/../../.bashrc").
pub(crate) fn ours(key: &str) -> Option<PathBuf> {
    let path = PathBuf::from(key);
    let climbs = path.components().any(|c| c == std::path::Component::ParentDir);
    let inside = [Kind::Contacts, Kind::Calendars].iter().any(|k| path.starts_with(k.root()));
    (inside && !climbs && path.present_file()).then_some(path)
}

/// The account's background sync runs now.
pub(crate) fn nudge(shared: &Shared, account: &str) {
    if let Some(control) = shared.dav_watchers.lock().ok().and_then(|w| w.get(account).cloned()) {
        control.nudge();
    }
}

/// Every contacts-and-calendars account synced now, at most once in five
/// minutes: a page of lists shown (Tasks, the Agenda) brings the calendars and
/// task lists made or removed elsewhere while Sioul runs (the test report of 30
/// November 2026) without waiting for the quarter-hour's sync. Returns
/// whether the accounts were asked.
pub(crate) fn refresh_lists(shared: &Shared) -> bool {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if !refresh_due(*last, std::time::Instant::now()) {
        return false;
    }
    *last = Some(std::time::Instant::now());
    drop(last);
    let watchers: Vec<Arc<Control>> = shared.dav_watchers.lock().map(|w| w.values().cloned().collect()).unwrap_or_default();
    for control in &watchers {
        control.nudge();
    }
    !watchers.is_empty()
}

/// Whether the lists may be asked again: never yet, or five minutes since.
fn refresh_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|at| now.duration_since(at) >= Duration::from_secs(5 * 60))
}

/// Stops an account's background sync: it was removed.
pub(crate) fn stop_dav_watcher(shared: &Arc<Shared>, account: &str) {
    if let Some(control) = shared.dav_watchers.lock().ok().and_then(|mut w| w.remove(account)) {
        control.stop();
    }
}

/// Starts a background sync for each contacts-and-calendars account that has none.
pub(crate) fn start_dav_watchers(qt: &QtThread, shared: &Arc<Shared>) -> usize {
    if crate::backend::offline() {
        return 0;
    }
    let config = load_config();
    let accounts: Vec<Account> = config.accounts.iter().filter(|a| a.is_dav()).cloned().collect();
    let count = accounts.len();
    // The switched-off marks, this device's own, made to follow the configuration, which travels.
    let ids = |list: &[Account]| list.iter().filter(|a| a.kind == sioul_core::config::AccountKind::Dav).map(|a| a.id.clone()).collect::<Vec<_>>();
    if vdir::follow_switches(&ids(&config.accounts), &ids(&config.accounts_off)) {
        eprintln!("calendars: an account switched on or off on another device: its calendars follow here");
        show_pim(qt, shared);
    }
    // The phone's log: whether this device has any to sync, never which (21 October 2026).
    let off = config.accounts_off.iter().filter(|a| a.is_dav()).count();
    let unread = config.every_account().filter(|a| a.kind == sioul_core::config::AccountKind::Dav && a.host.is_none()).count();
    eprintln!("{}", watchers_line(count, off, unread));
    for account in accounts {
        start_dav_watcher(qt, shared, account);
    }
    count
}

pub(crate) fn start_dav_watcher(qt: &QtThread, shared: &Arc<Shared>, account: Account) {
    let control = Arc::new(Control::default());
    {
        let Ok(mut watchers) = shared.dav_watchers.lock() else { return };
        if let Some(running) = watchers.get(&account.id) {
            // Asked again ("Sync now", an account changed): a refused password is tried again too.
            running.retry();
            return;
        }
        watchers.insert(account.id.clone(), Arc::clone(&control));
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("dav-watch", move || {
        // What this device has for it, in yes or no: its homes found here, its password kept here.
        let homes = !dav::Homes::load(&account.id).is_empty();
        let password = account.auth.as_deref() == Some("google") || sioul_sync::secret::password(&account).is_ok();
        eprintln!("calendars: an account's sync starts (its homes {} here, its password {} here)", if homes { "known" } else { "not known yet" }, if password { "kept" } else { "not kept" });
        // After a lasting error (a refused password) it waits for a nudge, never ends.
        dav::watch(&account, &control, DAV_PAUSE, |result| reported(&qt, &shared, &account, result));
        if let Ok(mut watchers) = shared.dav_watchers.lock()
            && watchers.get(&account.id).is_some_and(|c| Arc::ptr_eq(c, &control))
        {
            watchers.remove(&account.id);
        }
    });
}

/// The phone's log at the start of the syncs: how many contacts-and-calendars
/// accounts this device has, switched on and off, and those it cannot sync
/// (no server named); never which.
fn watchers_line(on: usize, off: usize, unread: usize) -> String {
    let mut line = format!("calendars: {on} contacts-and-calendars account(s) here, synced while the window is open");
    if off > 0 {
        line.push_str(&format!("; {off} switched off"));
    }
    if unread > 0 {
        line.push_str(&format!("; {unread} without a server, not synced"));
    }
    if on == 0 {
        line.push_str("; the calendars shown are this device's own and those your other devices share (none of a server's)");
    }
    line
}

/// The phone's log after each sync of an account (21 October 2026): counts
/// only, and what went wrong as a code; never a name, an address or a calendar's.
fn sync_line(result: &Result<dav::Report, SyncError>) -> String {
    match result {
        Ok(r) => format!(
            "calendars: {} found ({} read only, {} for tasks only), {} synced, {} new or renamed; address books: {} found, {} synced; first problem: {}",
            r.calendars_listed,
            r.calendars_read_only,
            r.calendars_without_events,
            r.calendars_synced,
            r.registered,
            r.listed - r.calendars_listed,
            r.collections.saturating_sub(r.calendars_synced),
            r.problems.first().map_or("none", SyncError::code)
        ),
        Err(e) => format!("calendars: the account's sync stopped: {}{}", e.code(), if e.is_lasting() { "; it waits for a change (a password given, Sync now) before trying again" } else { "; tried again at the next sync" }),
    }
}

/// An account's status after a sync that listed its collections: how many
/// were found and how many synced whole, at what time; with what went wrong
/// with some of them, the first (the phone's calendars of 21 October 2026:
/// a partial state is never silent).
fn status_of(report: &dav::Report, account: &str, time: &str) -> (String, bool) {
    let (found, synced) = (report.listed.to_string(), report.collections.to_string());
    // The server asked Sioul to wait: said calmly, with the time it tries again.
    if let Some(wait) = report.problems.iter().find(|e| matches!(e, SyncError::Wait { .. })) {
        return (wait.sentence(tr(), account), false);
    }
    match report.problems.first() {
        None => (say("dav-synced-counts", &[("time", time.to_string()), ("found", found), ("synced", synced)]), false),
        Some(e) => (say("dav-synced-partial", &[("found", found), ("synced", synced), ("problem", e.sentence(tr(), account))]), true),
    }
}

/// The line a meeting you organize set aside by the sync says, once: its
/// server's version kept, your change not made; the messages that said it
/// taken out of Drafts; to whom an invitation of the server's version waits
/// there; the guests its server tells, who never heard your change.
fn meeting_set_aside_line(meeting: &dav::MeetingSetAside) -> String {
    let mut said = vec![undeleted_or_set_aside(meeting)];
    if meeting.withdrawn > 0 {
        said.push(tr().text("dav-withdrawn", None));
    }
    if !meeting.invited.is_empty() {
        said.push(say("dav-reinvited", &[("who", meeting.invited.join(", "))]));
    }
    if !meeting.served.is_empty() {
        said.push(say("dav-served-untold", &[("who", meeting.served.join(", "))]));
    }
    if !meeting.reinvited.is_empty() {
        said.push(say("dav-cancel-heard", &[("who", meeting.reinvited.join(", "))]));
    }
    said.join(" ")
}

/// The first sentence of a meeting's line: its deletion refused, or its
/// change set aside; one with no title said by its kind, never "“”" (review
/// of round 4, R4-B).
fn undeleted_or_set_aside(meeting: &dav::MeetingSetAside) -> String {
    match (meeting.deleted, meeting.summary.trim().is_empty()) {
        (true, true) => undeleted_line("event", ""),
        (true, false) => undeleted_line("event", &meeting.summary),
        (false, _) => say("dav-meeting-set-aside", &[("summary", meeting.summary.clone())]),
    }
}

/// An item whose deletion its server refused, back: by its title, else by
/// its kind ("event", "task", "contact").
fn undeleted_line(kind: &str, title: &str) -> String {
    if title.trim().is_empty() { say("dav-undeleted-untitled", &[("kind", kind.to_string())]) } else { say("dav-undeleted", &[("summary", title.to_string())]) }
}

/// An item moved here whose old copy changed on its server first: by its
/// title, else by its kind ("event", "task", "contact").
fn moved_changed_line(kind: &str, title: &str) -> String {
    if title.trim().is_empty() { say("dav-moved-changed-untitled", &[("kind", kind.to_string())]) } else { say("dav-moved-changed", &[("summary", title.to_string())]) }
}

/// An item moved here that is a meeting in both its calendars now: by its
/// title, else by its kind ("event", "task").
fn moved_both_line(kind: &str, title: &str) -> String {
    if title.trim().is_empty() { say("dav-moved-both-untitled", &[("kind", kind.to_string())]) } else { say("dav-moved-both", &[("summary", title.to_string())]) }
}

/// What a sync's report says of the account's password (`backend::want_password`):
/// the account's own error alone. A collection that answers 401 while the
/// account's homes took the password (a calendar someone stopped sharing)
/// is that collection's problem, not a password to give (`dav::go_on`): a
/// report that went through ends a refusal (the review of 9 December 2026).
fn refusal(result: &Result<dav::Report, SyncError>) -> Option<&SyncError> {
    result.as_ref().err()
}

/// What Agenda ⚙'s rows say of an account's last sync (`busytime::synced`):
/// the account's own error for each of its rows (never a wait its server
/// asked for, said calmly on the account's line); else the calendars whose
/// own sync did not go through, each with its reason; none when all went
/// through. A calendar that failed while others synced is never said of the
/// others (10 December 2026). `name`: the account as the sentences name it.
fn dav_said(result: &Result<dav::Report, SyncError>, name: &str) -> Option<crate::busytime::DavSaid> {
    match result {
        Err(SyncError::Wait { .. }) => None,
        Err(e) => Some(crate::busytime::DavSaid::Account(e.sentence(tr(), name))),
        Ok(report) => {
            let each: std::collections::BTreeMap<String, String> =
                report.failed.iter().filter(|(kind, _, _)| *kind == vdir::Kind::Calendars).map(|(_, id, e)| (id.clone(), e.sentence(tr(), name))).collect();
            (!each.is_empty()).then_some(crate::busytime::DavSaid::Collections(each))
        }
    }
}

/// Whether an account's line, from `before` to `now` (problem, lasting),
/// changed what its card and the warm dot read: a problem gone or come
/// (a calendar that failed in a report that went through, `status_of`),
/// a problem that stopped or started lasting (review 47, R47-5; review 48,
/// R48-5). None before (a first sync) counts as changed: one JSON sent.
fn card_moved(before: Option<(bool, bool)>, now: (bool, bool)) -> bool {
    before != Some(now)
}

/// What a sync said: the account's status, conflicts in the status line, the pages again.
fn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {
    eprintln!("{}", sync_line(&result));
    crate::issues::calendars(&shared.issues, account, &result);
    let (line, problem) = match &result {
        Ok(report) => status_of(report, &account.id, &sioul_core::zone::now().strftime("%H:%M").to_string()),
        // The server asked Sioul to wait: said calmly, with the time it tries again, never as a problem.
        Err(e) => (e.sentence(tr(), &account.id), !matches!(e, SyncError::Wait { .. })),
    };
    let lasting = result.as_ref().err().is_some_and(SyncError::is_lasting);
    let mut before = None;
    if let Ok(mut statuses) = shared.statuses.lock() {
        before = statuses.get(&account.id).map(|&(_, problem, lasting)| (problem, lasting));
        statuses.insert(account.id.clone(), (line.clone(), problem, lasting));
    }
    // Gone through: its calendars' and contacts' own problem's line leaves the title bar, if it still says it (15dg).
    let was = crate::backend::said_before(shared, &account.id, "dav", &line);
    if result.is_ok() {
        crate::backend::problem_over(qt, was);
    }
    let moved = card_moved(before, (problem, lasting));
    if let Ok(mut said) = shared.dav_said.lock() {
        match dav_said(&result, &account.address.clone().unwrap_or_else(|| account.id.clone())) {
            Some(now) => said.insert(account.id.clone(), now),
            None => said.remove(&account.id),
        };
    }
    crate::backend::want_password(shared, &account.id, refusal(&result));
    // The first report since « Sync now » is the person's answer, said with the bar on a phone
    // too, whatever it says (the owner's decision on review 47's R47-4); the news below follow it.
    let told = crate::backend::answers_asked(shared, &account.id, problem || result.is_err());
    if told {
        tell(qt, shared, line.clone());
    }
    if told && (problem || result.is_err()) {
        shared.refresh.problem(&line);
    }
    // The pages again only when something came, went or clashed: a sync that
    // changed nothing every quarter of an hour costs nothing (a phone's battery).
    let registered = result.as_ref().is_ok_and(|report| report.registered > 0);
    let changed = match result {
        Ok(report) => {
            // A sync of an account switched on: its calendars show here, whatever an old mark says.
            if vdir::follow_switches(std::slice::from_ref(&account.id), &[]) {
                eprintln!("calendars: an account's calendars were marked off here, though it is on: shown again");
            }
            // Collections new here, renamed or recoloured count too: the lists are read again.
            let changed = report.sent + report.received + report.removed > 0 || !report.conflicts.is_empty() || report.registered > 0;
            // Yours kept among the earlier versions, which the window lists and puts back, on a phone too;
            // a meeting you organize said apart, below, once.
            if report.conflicts.len() > report.meetings.iter().filter(|m| !m.deleted).count() + report.type_back.len() {
                tell(qt, shared, tr().text("dav-conflict", None));
            }
            // A conversion its server's version undid (shared ties A1, review 25 R25-3): said by its title.
            for (kind, title) in &report.type_back {
                tell(qt, shared, say("dav-type-back", &[("kind", kind.clone()), ("summary", title.clone())]));
            }
            // A deletion its server refused (it changed there first): the item is back, said once (R8).
            for (kind, title) in &report.undeleted {
                tell(qt, shared, undeleted_line(kind, title));
            }
            // Moved here, its old copy changed there first: the move holds, what changed kept, said once (R4-F).
            for (kind, title) in &report.moved_changed {
                tell(qt, shared, moved_changed_line(kind, title));
            }
            // Contacts moved here that someone changed there first: kept in both books, said in one line
            // with their names (review F16: one line per card replaced the one before).
            if !report.kept_both.is_empty() {
                let names: Vec<String> = report.kept_both.iter().map(|(_, title)| title.clone()).filter(|t| !t.trim().is_empty()).collect();
                tell(qt, shared, say("dav-kept-both", &[("n", report.kept_both.len().to_string()), ("names", names.join(", "))]));
            }
            // A book whose groups stopped deciding who reaches you, its writers changed (review V3).
            crate::addressbooks::tell_groups_stopped(&shared.hours);
            // Moved here, a meeting in both calendars by then: both stay, yours to choose, said once (M7).
            for (kind, title) in &report.moved_both {
                tell(qt, shared, moved_both_line(kind, title));
            }
            // An invitation you had answered otherwise on another device: its answer kept, said once.
            for (summary, kept) in report.answered {
                tell(qt, shared, say("dav-answered-elsewhere", &[("summary", summary), ("answer", kept.to_ascii_lowercase())]));
            }
            // Its tasks and events rewritten once in the form a phone can send back, said once, calmly, with the count.
            if report.rewritten > 0 {
                tell(qt, shared, say("dav-rewritten", &[("count", report.rewritten.to_string())]));
            }
            for summary in &report.moved_out {
                tell(qt, shared, say("dav-moved-out", &[("summary", summary.clone())]));
            }
            // A meeting you organize set aside for its server's copy: what its guests still need
            // to hear, worked out from the server's version, said once (second review of the door, N3, N8).
            for meeting in &report.meetings {
                tell(qt, shared, meeting_set_aside_line(meeting));
            }
            // "Counts as busy time" said while its server could not be told: told now (`busytime`).
            crate::busytime::synced_now(&account.id);
            crate::clientfiles::calendars_came(qt, shared);
            crate::busytime::keep_account(&account.id);
            // Events came or went: your availabilities' mirrors kept from this fresher view (design-availability-sharing §3).
            if report.received + report.removed > 0 {
                crate::servers::availability_upkeep(qt, shared);
            }
            changed || report.rewritten > 0 || !report.moved_out.is_empty()
        }
        // The account's problem or its server's wait, said again at each sync and kept on its
        // card: a background line, which a phone gives no bar of its own (review 45, R45-1).
        // On a phone, not while a line said through `tell` is fresh (review 47, R47-1; review 48, R48-3).
        Err(_) => {
            if !told {
                set_status_background(qt, shared, line);
            }
            true
        }
    };
    if changed {
        show(qt, shared);
        crate::work::show_work(qt, shared);
        show_pim(qt, shared);
    } else if moved {
        // Nothing new, but its card's line or the warm dot changed (gone through again, or a
        // calendar failing in a report that went through): sent at once, as a mail account's
        // report sends them (`mail_as_before`), not at the next views making, up to five
        // minutes later (review 47, R47-5; review 48, R48-5).
        let accounts = crate::backend::accounts_view(shared);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_accounts(QString::from(&accounts)));
    }
    // Calendars and address books its server listed for the first time: Agenda ⚙ lists them.
    if registered {
        sioul_core::changes::said(sioul_core::changes::Kind::Agendas);
    }
    // The refresh button turns until every side of every account has answered.
    shared.refresh.answered(&crate::refresh::Of::Dav(account.id.clone()));
}

/// Saves the contact form: into its file, or a new one in the address book
/// the form chose (else the one Sioul chooses first, `new_contact_book`);
/// then sent. Returns the contact's file.
pub(crate) fn save_contact(qt: &QtThread, shared: &Arc<Shared>, key: &str, edit: &str) -> Result<String, String> {
    let path = write_contact(shared, key, edit)?;
    if let Some(account) = account_of(&path) {
        nudge(shared, &account);
    }
    tell(qt, shared, tr().text("contact-saved", None));
    show_pim(qt, shared);
    Ok(path.display().to_string())
}

/// `save_contact`'s writing: a card that exists changed in its file, where it
/// stays; a new one written into the book its edit names (`ContactEdit::book`),
/// refused in words when that book is gone or takes no new card, and kept
/// as the book of the last card made on this device; a new one that names
/// none (a sender added) goes where Sioul chooses first.
fn write_contact(shared: &Shared, key: &str, edit: &str) -> Result<PathBuf, String> {
    let edit: ContactEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
    if edit.name_or_parts().is_empty() && edit.emails.iter().all(|e| e.value.trim().is_empty()) {
        return Err(tr().text("contact-no-name", None));
    }
    if let Some(path) = ours(key) {
        let current = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
        vdir::write_item(&path, &contacts::apply(&current, &edit))?;
        return Ok(path);
    }
    let chosen = edit.book.as_deref().map(str::trim).filter(|place| !place.is_empty());
    let book = match chosen {
        Some(place) => contacts::book_to_write(place).map_err(|refused| match refused {
            contacts::BookRefused::Gone => tr().text("contact-book-gone", None),
            contacts::BookRefused::Closed(book) => say("contact-book-closed", &[("book", book.label(&load_config(), tr()))]),
        })?,
        None => {
            let place = new_contact_book(shared);
            contacts::writable_books().into_iter().find(|b| format!("{}/{}", b.account, b.id) == place).ok_or_else(|| tr().text("dav-no-book", None))?
        }
    };
    let path = contacts::new_path(&book);
    vdir::write_item(&path, &contacts::new_card(&edit))?;
    if let Some(place) = chosen {
        crate::work::keep_contact_book(shared, place);
    }
    Ok(path)
}

/// The address book a new card's form proposes, "account/id" ("" when none
/// can be written): the one chosen in Contacts ⚙ ("New contacts go into"),
/// else the one the list is filtered on when it is one, else the book of
/// the last card made on this device, else the first (`contacts::book_for_new`).
pub(crate) fn new_contact_book(shared: &Shared) -> String {
    let writable: Vec<String> = contacts::writable_books().iter().map(|b| format!("{}/{}", b.account, b.id)).collect();
    let existing: Vec<String> = vdir::collections(Kind::Contacts).iter().map(|b| format!("{}/{}", b.account, b.id)).collect();
    let shown: Vec<String> = shared.pim.lock().map(|state| state.filter.books.clone()).unwrap_or_default().into_iter().filter(|b| existing.contains(b)).collect();
    let chosen = load_config().contacts.book.unwrap_or_default();
    contacts::book_for_new(&writable, &shown, &crate::work::contact_book(shared), &chosen).unwrap_or_default()
}

/// A contact's photo that its card names on the web, loaded because you
/// asked on the person's card ("Load the photo", decided 3 November 2026),
/// off the window's thread, then kept in the cache, where the card shows it
/// from then on (`contacts::web_photo_file`). Only an address a card gives
/// is asked for; never in the demo, which stays off the network.
pub(crate) fn load_contact_photo(qt: &QtThread, shared: &Arc<Shared>, url: &str) {
    let url = url.trim().to_string();
    if !sioul_sync::photo::may_ask(&url) {
        return;
    }
    if crate::backend::offline() {
        tell(qt, shared, tr().text("contact-photo-offline", None));
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("pim", move || match sioul_sync::photo::fetch(&url, &contacts::photos_folder()) {
        Ok(_) => show_pim(&qt, &shared),
        Err(error) => tell(&qt, &shared, say("contact-photo-failed", &[("error", error)])),
    });
}

/// The address books a contact can go into: [{id, name}], "id" its place
/// ("account/id"), which a card's `place` names too (wave D: the chooser
/// compared a label with the card's bare book name, and showed the first
/// writable book whatever the card's once two could be written).
pub(crate) fn books() -> String {
    let config = load_config();
    // A book its server refused to make is never offered: its cards would stay on this device alone (review V9).
    let rows: Vec<serde_json::Value> = contacts::writable_books().into_iter().map(|c| serde_json::json!({ "id": format!("{}/{}", c.account, c.id), "name": c.label(&config, tr()), "kept": c.kept(&config, tr()) })).collect();
    json(&rows)
}

/// Deletes a contact, after ten seconds to undo; one of a book you only read
/// is refused at once, said (the door refuses it too, `vdir::remove_item`).
pub(crate) fn delete_contact(qt: &QtThread, shared: &Arc<Shared>, key: &str) {
    let Some((path, account)) = ours(key).and_then(|p| Some((p.clone(), account_of(&p)?))) else { return };
    if vdir::address_book_read_only(&path) == Some(true) {
        tell(qt, shared, tr().text("contact-read-only", None));
        return;
    }
    mail::schedule_removal(qt, shared, &account, path, tr().text("undo-contact-deleted", None));
    show_pim(qt, shared);
}

#[derive(serde::Serialize)]
struct CalendarChoice {
    /// "account/id", to say where a new event goes.
    id: String,
    name: String,
    /// Its name on an event's card: no owner nor place, unless two are the same (`vdir::short_names`).
    short: String,
    color: Option<String>,
    /// Where it is kept: this device only, or a server (its icon, PlaceMark.qml).
    kept: sioul_core::vdir::Kept,
    /// Where Sioul's own mail tells a meeting's guests (`organized::from_choices`):
    /// the addresses its form's From offers, and the one it starts on; empty
    /// where its server tells them.
    senders: Vec<String>,
    from: String,
}

/// The calendars an event can go into.
pub(crate) fn calendars() -> String {
    let config = load_config();
    // Those that take events: a task list is the task views' (21 October 2026).
    let mut writable: Vec<Collection> = vdir::collections(Kind::Calendars).into_iter().filter(|c| !c.read_only && c.takes("VEVENT")).collect();
    // The one made for time blocks last: a new event goes elsewhere first (docs/tasks.md, "Pinned to a time");
    // the one chosen in Agenda ⚙ first.
    let default = agenda::default_calendar().map(|c| format!("{}/{}", c.account, c.id));
    // Yours before those someone else shares with you (the person's word of 15 December 2026).
    writable.sort_by_key(|c| (default.as_deref() != Some(format!("{}/{}", c.account, c.id).as_str()), c.shared_by().is_some(), c.id == sioul_core::blocks::CALENDAR));
    let short = vdir::short_names(&writable, &config, tr());
    let choices: Vec<CalendarChoice> = writable
        .into_iter()
        .zip(short)
        .map(|(c, short)| {
            let (senders, from) = crate::organized::from_choices(&c);
            CalendarChoice { id: format!("{}/{}", c.account, c.id), name: c.label(&config, tr()), short, kept: c.kept(&config, tr()), color: c.color.clone(), senders, from }
        })
        .collect();
    json(&choices)
}

#[derive(serde::Serialize)]
struct EventView {
    edit: EventEdit,
    calendar: String,
    /// Its calendar's name and place, for the editor to say it.
    calendar_name: String,
    /// "Only on this computer", when its calendar stays here alone; else "".
    here_only: String,
    read_only: bool,
    /// A meeting with others (`with_others`): the editor offers none of its
    /// organizer's fields (`agenda::may_change`), only your own around it.
    with_others: bool,
    /// What stays as it is, said in the editor: a meeting with others' time,
    /// title, place, notes and calendar (`with_others`); else "".
    stays: String,
    /// A meeting you organize (`agenda::organized_meeting`): the editor
    /// offers all its fields and its guests, written through the organizer's door.
    organized: bool,
    /// Its guests, as the form's "Invite…" field lists them (`organizer::guests_of`).
    guests: Vec<sioul_core::organizer::Guest>,
    /// A series ending after a number of times, some of them in pauses: how
    /// many take place (`series::count_words`); "" else.
    count_said: String,
    /// An event of another person's agenda (`Whose::another_person`), no
    /// meeting with others: it reminds you of nothing, so the editor offers
    /// no Remind (review of 3346ff96, 7).
    theirs: bool,
    /// Other programs' alarms on it (`agenda::alarms_of_text`), in words, for
    /// the grey chips beside its own reminders; none for an event of another
    /// person's agenda, which reminds you of nothing.
    alarms: Vec<sioul_core::reminders::AlarmSaid>,
}

/// The conflicts among `events` (the next two weeks', those whose deletion
/// waits left out): one person in two places (`overlaps::conflicts`, the
/// matrix of Agenda ⚙ for the exceptions), remembered for the events' cards
/// (`conflicts_known`); then those someone else's change made, to say once
/// at an admin window (`overlaps::Notices`, this device's memory of what it
/// saw, `conflicts.toml`), as JSON, as they are said (`overlaps::warnings`),
/// for the Porch (the `overlaps` property: since several agendas the Porch
/// lists no conflict you came upon, only these):
/// - a pair, {key, day, today, first, second, gap, needed, at_once, source,
///   tentative, notice, answers}, each event {key, start, title, from, to,
///   when} ("09:30"; `when` its clock times, or its span when it runs past
///   its day: fix W2), `gap` and `needed` in minutes, `source` where that
///   time is set, in words; `answers` what may be done ("move": your own
///   event, where Sioul may write it; "keep": both, set aside);
/// - an event of 24 hours or more once, {kind: "during", key, keys, day,
///   today, event, others, others_today} (fix W1): `key` `during:<uid>@<start>`
///   and `keys` its pairs, what its "Don't mention it again" sets aside
///   (`set_overlap_aside`); `others` how many other events it overlaps,
///   `others_today` those today.
pub(crate) fn overlaps_of(hours: &crate::hours::Hours, events: &[agenda::Occurrence]) -> String {
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let found = conflicts_among(events);
    let path = sioul_core::overlaps::Notices::default_path();
    let mut notices = sioul_core::overlaps::Notices::load(&path);
    if notices.look(events, &found, stamp) {
        let _ = notices.save(&path);
    }
    let aside = sioul_core::overlaps::SetAside::load(&sioul_core::overlaps::SetAside::default_path());
    let mode = crate::hours::mode_now(hours);
    let said: Vec<sioul_core::overlaps::Overlap> = notices.to_say(&found, &aside, stamp, |area| mode.brings(area)).into_iter().cloned().collect();
    json(&warning_rows(said, &aside, &now))
}

/// The conflicts among `events`, as the matrix says now, remembered for the
/// events' cards (`conflicts_known`): those of the last reads of the next two
/// weeks and of the days shown, an event's time by its file and start.
pub(crate) fn conflicts_among(events: &[agenda::Occurrence]) -> Vec<sioul_core::overlaps::Overlap> {
    let matrix = sioul_core::agendas::Matrix::current();
    let found = sioul_core::overlaps::conflicts(events, load_config().agenda.between(), &matrix);
    if let Ok(mut known) = KNOWN_CONFLICTS.lock() {
        let read: std::collections::BTreeSet<(String, i64)> = events.iter().map(|e| (e.key.clone(), e.start)).collect();
        // What this read covers is said again by it; the rest stays as last read.
        known.retain(|o| !read.contains(&(o.first.key.clone(), o.first.start)) && !read.contains(&(o.second.key.clone(), o.second.start)));
        known.extend(found.iter().cloned());
    }
    found
}

/// The conflicts last found (`conflicts_among`).
static KNOWN_CONFLICTS: std::sync::Mutex<Vec<sioul_core::overlaps::Overlap>> = std::sync::Mutex::new(Vec::new());

/// What an event's card says of its conflicts, one sentence each (research
/// on several agendas, §5.3): "At the same time as “Swimming”." or "Tight
/// with “Dentist”: 10 min between them, …", the other event's agenda named
/// when it is someone else's ("Léa’s “Swimming”"), "which you accepted" for
/// an invitation of another's agenda; never a count nor a list elsewhere.
pub(crate) fn conflicts_known(key: &str, start: i64) -> Vec<String> {
    let known = KNOWN_CONFLICTS.lock().map(|k| k.clone()).unwrap_or_default();
    let agendas = sioul_core::agendas::current();
    let whose = |o: &agenda::Occurrence| -> String {
        agendas.iter().find(|a| a.id == o.agenda && a.theirs()).map(|a| if a.person.is_empty() { a.name.clone() } else { a.person.clone() }).unwrap_or_default()
    };
    let mut out = Vec::new();
    for conflict in known.iter().filter(|c| (c.first.key == key && c.first.start == start) || (c.second.key == key && c.second.start == start)) {
        let other = if conflict.first.key == key && conflict.first.start == start { &conflict.second } else { &conflict.first };
        let title = if other.summary.trim().is_empty() { tr().text("agenda-untitled", None) } else { other.summary.trim().to_string() };
        let mut args = sioul_core::i18n::args();
        args.set("title", title);
        let owner = whose(other);
        args.set("whose", if owner.is_empty() { "none".to_string() } else { owner });
        let why = if conflict.tentative {
            "tentative"
        } else if other.theirs && other.invited && other.accepted {
            "accepted"
        } else {
            "none"
        };
        args.set("why", why);
        if conflict.at_once() {
            out.push(tr().text("conflict-same-time", Some(&args)));
        } else {
            args.set("gap", conflict.gap.to_string());
            args.set("needed", conflict.needed.to_string());
            args.set("source", if conflict.source.is_empty() { String::new() } else { tr().text(&format!("overlap-source-{}", conflict.source), None) });
            out.push(tr().text("conflict-tight", Some(&args)));
        }
    }
    out
}

/// A conflict notice answered: "keep" sets the pair aside and says it no
/// more; "move" says it no more and gives back your own event's file to
/// open in its form, where Sioul may write it ("" when neither may be moved
/// here). Returns {problem, open} as JSON.
pub(crate) fn answer_conflict(qt: &QtThread, shared: &Arc<Shared>, key: &str, answer: &str) -> String {
    let stamp = sioul_core::zone::now().timestamp().as_second();
    let path = sioul_core::overlaps::Notices::default_path();
    let mut notices = sioul_core::overlaps::Notices::load(&path);
    let known = KNOWN_CONFLICTS.lock().map(|k| k.clone()).unwrap_or_default();
    let conflict = known.iter().find(|c| c.key == key).cloned();
    let mut open = String::new();
    let problem = match answer {
        "keep" => set_overlap_aside(key),
        "move" => {
            // Your own event of the two, where Sioul may write it: its form opens.
            open = conflict.iter().flat_map(|c| [&c.first, &c.second]).find(|e| !e.theirs && !e.read_only && !e.with_others).map(|e| e.key.clone()).unwrap_or_default();
            if open.is_empty() { tr().text("conflict-none-movable", None) } else { String::new() }
        }
        // The child's event you take, of the two (several agendas, part 3): the other parent is
        // asked to take it, by their Sioul or an invitation drafted for them.
        "ask" => match conflict.iter().flat_map(|c| [&c.first, &c.second]).find_map(|e| if e.child { Some(e.key.clone()) } else { crate::children::child_key(&e.stands_for) }) {
            Some(child) => crate::children::take(qt, shared, &child, 0, "other"),
            None => tr().text("conflict-none-to-ask", None),
        },
        _ => format!("{answer}: keep, move or ask"),
    };
    if problem.is_empty() {
        notices.said_now(key, stamp);
        let _ = notices.save(&path);
    }
    serde_json::json!({ "problem": problem, "open": open }).to_string()
}

/// The warnings' rows of `overlaps` at `now` (`overlaps_of`): over already, or set aside, left out.
fn warning_rows(overlaps: Vec<sioul_core::overlaps::Overlap>, aside: &sioul_core::overlaps::SetAside, now: &jiff::Zoned) -> Vec<serde_json::Value> {
    use sioul_core::overlaps::{occurrence_id, Warning};
    let zone = now.time_zone().clone();
    let hm = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let day = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).date()).ok();
    // Each with its time: its card opens on that time of a series, not its next (review of 590eb18, later 6);
    // over several days, its span (fix W2).
    let one = |e: &agenda::Occurrence| {
        let when = sioul_core::ongoing::span_of(e.start, e.end, e.all_day, &zone, tr()).unwrap_or_else(|| format!("{} – {}", hm(e.start), hm(e.end)));
        serde_json::json!({ "key": e.key, "start": e.start, "title": e.summary, "from": hm(e.start), "to": hm(e.end), "when": when })
    };
    let open: Vec<sioul_core::overlaps::Overlap> = overlaps
        .into_iter()
        // Over already: nothing to do about it.
        .filter(|o| !aside.holds(o) && o.first.end.max(o.second.end) > now.timestamp().as_second())
        .collect();
    let today = |o: &sioul_core::overlaps::Overlap| day(o.second.start) == Some(now.date());
    sioul_core::overlaps::warnings(open)
        .into_iter()
        .map(|warning| match warning {
            Warning::Pair(o) => {
                // What may be done of it (the conflict notice's answers): the other parent asked to take
                // the child's event you take (part 3), your own event moved, where Sioul may write it; both kept.
                let movable = [&o.first, &o.second].iter().any(|e| !e.theirs && !e.read_only && !e.with_others);
                let askable = [&o.first, &o.second].iter().any(|e| !e.stands_for.is_empty());
                let answers: Vec<&str> = [askable.then_some("ask"), movable.then_some("move"), Some("keep")].into_iter().flatten().collect();
                serde_json::json!({ "key": o.key, "day": day(o.second.start).map(|d| d.to_string()).unwrap_or_default(), "today": today(&o), "first": one(&o.first), "second": one(&o.second), "gap": o.gap, "needed": o.needed, "at_once": o.at_once(), "tentative": o.tentative, "notice": true, "answers": answers, "source": if o.source.is_empty() { String::new() } else { tr().text(&format!("overlap-source-{}", o.source), None) } })
            }
            Warning::During { event, overlaps } => {
                let id = occurrence_id(&event);
                let other = |o: &sioul_core::overlaps::Overlap| if occurrence_id(&o.first) == id { occurrence_id(&o.second) } else { occurrence_id(&o.first) };
                let others: std::collections::BTreeSet<String> = overlaps.iter().map(other).collect();
                let others_today: std::collections::BTreeSet<String> = overlaps.iter().filter(|o| today(o)).map(other).collect();
                serde_json::json!({
                    "kind": "during",
                    "key": format!("during:{id}"),
                    "keys": overlaps.iter().map(|o| o.key.clone()).collect::<Vec<_>>(),
                    "day": overlaps.first().and_then(|o| day(o.second.start)).map(|d| d.to_string()).unwrap_or_default(),
                    "today": !others_today.is_empty(),
                    "event": one(&event),
                    "others": others.len(),
                    "others_today": others_today.len(),
                })
            }
        })
        .collect()
}

/// An overlap set aside for good, or a long event's warning whole: what its
/// "Don't mention it again" gives, one per line (`overlaps::SetAside::set`);
/// returns what went wrong, else "".
pub(crate) fn set_overlap_aside(given: &str) -> String {
    let path = sioul_core::overlaps::SetAside::default_path();
    let mut aside = sioul_core::overlaps::SetAside::load(&path);
    aside.set(given);
    aside.save(&path).err().unwrap_or_default()
}

/// An event as its form shows it: the calendar it belongs to, by name too,
/// and whether that calendar stays on this device alone.
pub(crate) fn event(key: &str) -> String {
    let Some(path) = ours(key) else { return String::new() };
    let Some(calendar) = collection_of(&path) else { return String::new() };
    let config = load_config();
    let place = if here_only(&calendar) { tr().text(&format!("event-calendar-here-{}", crate::devicekind::kind().word()), None) } else { String::new() };
    let text = crate::files::read_to_string(&path).unwrap_or_default();
    let organized = agenda::organized_meeting_at(&path, &text, &agenda::own_addresses());
    let others = with_others(&text) && !organized;
    let stays = if others { tr().text("event-change-with-others", None) } else { String::new() };
    let guests = if others { Vec::new() } else { sioul_core::organizer::guests_of(&text) };
    let theirs = !with_others(&text) && sioul_core::agendas::agenda_of(&calendar, &config).whose.another_person();
    edit_with_own(&path)
        .map(|edit| {
            // A series counted in times, some of them in pauses: how many take place, in plain words (F36).
            let count_said = sioul_core::series::count_words(&text, &sioul_core::zone::now(), tr());
            let alarms = if theirs { Vec::new() } else { sioul_core::reminders::event_alarms_said(tr(), &agenda::alarms_of_text(&text, &sioul_core::zone::current())) };
            json(&EventView { edit, calendar: format!("{}/{}", calendar.account, calendar.id), calendar_name: calendar.label(&config, tr()), here_only: place, read_only: calendar.read_only, with_others: others, stays, organized, guests, count_said, theirs, alarms })
        })
        .unwrap_or_default()
}

/// A meeting you organize whose server did not deliver some guests'
/// invitation, written with them left to you from now on
/// (`organized::leave_to_you`), for the window's sending thread
/// (`outbox::take_over`), only over the text it read.
pub(crate) fn guests_taken_over(path: &Path, was: &str, marked: &str) -> Result<(), String> {
    crate::organized::leave_to_you(path, was, marked)
}

/// What a meeting you organize says of its invitation on its card (`outbox::card_line`), as JSON.
pub(crate) fn invitation_line(key: &str) -> String {
    ours(key).map(|path| json(&crate::outbox::card_line(&path))).unwrap_or_else(|| json(&serde_json::json!({ "line": "", "act": "" })))
}

/// The button of a meeting's invitation line (`outbox::card_line`): "send-now"
/// (a meeting made before, `outbox::send_now`), "send-by-mail" (guests its
/// server gave no sign for, `send_by_mail`), "send-again" (a message not
/// known to have left, `send_again`). What the status line says.
pub(crate) fn invitation_act(key: &str, act: &str) -> String {
    let done = ours(key).ok_or_else(|| tr().text("agenda-gone", None)).and_then(|path| match act {
        "send-now" => crate::outbox::send_now(&path),
        "send-by-mail" => crate::outbox::send_by_mail(&path),
        "send-again" => crate::outbox::send_again(&path),
        _ => Err(tr().text("agenda-gone", None)),
    });
    match done {
        Ok(said) | Err(said) => said,
    }
}

/// An event's file moved to another calendar (its editor, 21 October 2026),
/// of any account, this device's own to a server's above all, so that an
/// event filed there by mistake reaches your other devices: noted, written
/// there, taken out here (`vdir::move_item`, a step cut short finished at the
/// next look), never twice, never lost. The sync sends both: the new item
/// there, the deletion here. Its new path.
pub(crate) fn move_event_file(path: &Path, to: &Collection) -> Result<PathBuf, String> {
    if path.parent() == Some(to.dir.as_path()) {
        return Ok(path.to_path_buf());
    }
    // A meeting with others is never moved: its server would cancel it (or
    // decline it) for them from the old calendar, then invite them again
    // (the review of 22 October 2026, F2).
    if crate::files::read_to_string(path).is_ok_and(|t| with_others(&t)) {
        return Err(tr().text("event-move-with-others", None));
    }
    if to.read_only || !to.takes("VEVENT") {
        return Err(tr().text("dav-no-calendar", None));
    }
    let moved = agenda::new_path(to);
    vdir::move_item(path, &moved)?;
    Ok(moved)
}

/// A meeting with others (`agenda::with_others`): never moved, deleted, nor
/// changed here but for Sioul's own lines (`agenda::may_change`, which every
/// event's writer applies through `vdir`).
pub(crate) fn with_others(text: &str) -> bool {
    agenda::with_others(text)
}

/// The notes of an event with an item of their checklist ticked (`line`,
/// "toggle", "done", "open" or "skipped"), its DESCRIPTION alone written:
/// one character of it (`checklist::ticked`). Refused for a calendar that can
/// only be read, and for a meeting with others: its list is its
/// organizer's, and its server would send the change to every guest.
/// Returns what went wrong, else "".
pub(crate) fn check_event_item(qt: &QtThread, shared: &Arc<Shared>, key: &str, line: usize, state: &str) -> String {
    let checked = || -> Result<(), String> {
        let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
        let read_only = vdir::collections(Kind::Calendars).into_iter().find(|c| path.parent() == Some(c.dir.as_path())).is_none_or(|c| c.read_only);
        if read_only {
            return Err(tr().text("agenda-read-only", None));
        }
        let current = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
        if with_others(&current) {
            return Err(tr().text("checklist-with-others", None));
        }
        let zone = sioul_core::zone::current();
        let mut edit = agenda::edit_of_text(&current, &zone).ok_or_else(|| tr().text("agenda-gone", None))?;
        edit.notes = crate::work::ticked_notes(&edit.notes, line, state)?;
        let text = agenda::apply(&current, &edit, &zone)?;
        if text != current {
            vdir::write_item(&path, &text)?;
            if let Some(account) = account_of(&path) {
                nudge(shared, &account);
            }
            show_pim(qt, shared);
        }
        Ok(())
    };
    checked().err().unwrap_or_default()
}

/// Your own time around a meeting with others, yours to organize or not,
/// set alone (the reminder chooser of its details): its margins, costs and
/// gain and your reminder into your own file (`own_time`), never into the
/// meeting, whose guests read its file (review of 1e8551e, F13); said as the
/// form's save is.
pub(crate) fn save_own_time(qt: &QtThread, shared: &Arc<Shared>, key: &str, edit: &EventEdit) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    set_own_time(&path, edit)?;
    tell(qt, shared, tr().text("event-saved", None));
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    Ok(())
}

/// `save_own_time` without the window: your own file written, the meeting's never.
pub(crate) fn set_own_time(path: &Path, edit: &EventEdit) -> Result<(), String> {
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    if !with_others(&text) {
        return Err(tr().text("agenda-gone", None));
    }
    let uid = uid_of(&text).ok_or_else(|| tr().text("agenda-gone", None))?;
    // What the form does not say, kept from the entry as the file holds it under its lock,
    // never from a read made before (review 39 R39-2).
    sioul_core::own_time::update(&sioul_core::own_time::default_path(), &uid, |kept| Some(sioul_core::own_time::Own::of_edit(edit, kept))).map(drop).map_err(own_problem)
}

/// The meetings you organize that an older Sioul wrote its own lines into,
/// written without them, once (`organized::tidy_once`): from the window's
/// start, off its thread.
pub(crate) fn tidy_meetings() {
    let written = crate::organized::tidy_once();
    if written > 0 {
        eprintln!("calendars: {written} meetings you organize kept Sioul's own lines, moved into your own files");
    }
}

/// Saves the event form: into its file, or a new one in `calendar` ("account/id"); then sent,
/// and said with Undo.
pub(crate) fn save_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, edit: &str, calendar: &str) -> Result<(), String> {
    save_event_said(qt, shared, key, edit, calendar).map(drop)
}

/// A new event made from its card (`eventwrites::make`): its form's fields
/// in `calendar`, said with Undo as a card's change; where its file is.
pub(crate) fn make_event(qt: &QtThread, shared: &Arc<Shared>, edit: &str, calendar: &str) -> Result<PathBuf, String> {
    save_event_said(qt, shared, "", edit, calendar)
}

/// `save_event`, where the event's file is now; said with Undo, which puts
/// back every file the change wrote, its legs too, unless one changed since,
/// and the event in the agenda it came from; a new one is taken out. No Undo
/// for a meeting you organize, whose guests are told, nor where a task took
/// the title with it.
fn save_event_said(qt: &QtThread, shared: &Arc<Shared>, key: &str, edit: &str, calendar: &str) -> Result<PathBuf, String> {
    // The events as last read, with the legs made since, never a read of the stores here
    // (reviews of ab7daa4, later 3, and 4d7bab4, later 5).
    let events = ours(key).map(|path| events_known(shared, &path, &sioul_core::zone::current())).unwrap_or_default();
    let was_at = ours(key);
    let was_in = was_at.as_deref().and_then(collection_of);
    // A project or a client among the form's links (« Lier à… » held on a new event's card,
    // handed to « Inviter… »'s form): a project's as its projects, a client's tied apart once
    // saved, never a LINK line in the event (as `eventwrites::made_edit` does; review 9 R9-10).
    let (edit, clients) = form_ties_split(edit);
    let saved = write_event_with(key, &edit, calendar, &events)?;
    if !clients.is_empty() {
        let uid = crate::files::read_to_string(&saved.path).ok().and_then(|text| sioul_core::agenda::event_ref(&text, &saved.path.display().to_string(), &sioul_core::zone::current())).map(|r| r.uid).unwrap_or_default();
        for client in clients.iter().filter(|_| !uid.is_empty()) {
            if let Err(problem) = crate::work::link_checked(qt, shared, &sioul_core::links::event_uri(&uid), client) {
                tell(qt, shared, problem);
            }
        }
    }
    for account in &saved.accounts {
        nudge(shared, account);
    }
    if let Some(task) = &saved.renamed {
        let _ = crate::work::retitle(qt, shared, task, &saved.title);
    }
    // Its legs moved with it (part E2), said as a drag says them.
    let legs = if saved.legs.is_empty() { String::new() } else { format!(" {}", say("legs-moved-with", &[("legs", saved.legs.join(", "))])) };
    let told = if saved.told.is_empty() { String::new() } else { format!(" {}", saved.told) };
    let line = format!("{}{legs}{told}", tr().text("event-saved", None));
    let moved = was_at.as_deref().is_none_or(|path| path != saved.path);
    let from = was_in.filter(|_| moved && saved.renamed.is_none());
    if let Some(from) = from {
        let at = saved.path.clone();
        let accounts = saved.accounts.clone();
        let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files: saved.files };
        let was = was_at.unwrap_or_default();
        mail::offer_back(qt, shared, line, move |qt, shared| match moved_back(&at, &from, &was, &with_pauses(&said, &at, &was)) {
            Ok(()) => undone(qt, shared, &accounts),
            Err(problem) => problem,
        });
    } else if !saved.files.is_empty() && saved.renamed.is_none() {
        let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files: saved.files };
        let accounts = saved.accounts.clone();
        mail::offer_back(qt, shared, line, move |qt, shared| if with_pauses(&said, Path::new(""), Path::new("")).put_back() { undone(qt, shared, &accounts) } else { tr().text("undo-too-late", None) });
    } else {
        tell(qt, shared, line);
    }
    // A series that pauses: its pauses settled at once, off the window (`series`).
    if crate::files::read_to_string(&saved.path).is_ok_and(|t| t.contains("X-SIOUL-PAUSE")) {
        crate::series::keep_paused(qt, shared, "saved");
    }
    // The re-plan due before the agenda's job starts (`work::replan_asked`).
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    Ok(saved.path)
}

/// What the save wrote, with the pauses its round added since (`series::REWRITTEN`): Undo takes them
/// back with it. `at`: where the file named `was` is now, for an event that changed agenda.
fn with_pauses(said: &sioul_core::agentwrites::Said, at: &Path, was: &Path) -> sioul_core::agentwrites::Said {
    let mut said = said.clone();
    for file in &mut said.files {
        let now = if file.path == was { at } else { file.path.as_path() };
        if let Some(rewritten) = file.after.as_deref().and_then(|after| crate::series::rewritten(now, after)) {
            file.after = Some(rewritten);
        }
    }
    said
}

/// The Undo of an event saved into another agenda: back in the one it came
/// from (`from`, under a name of its own), as the change found it at `was`,
/// then its legs as they were. Refused before anything moves once the event
/// changed since.
fn moved_back(at: &Path, from: &Collection, was: &Path, said: &sioul_core::agentwrites::Said) -> Result<(), String> {
    let late = || tr().text("undo-too-late", None);
    let (own, rest): (Vec<_>, Vec<_>) = said.files.iter().cloned().partition(|f| f.path == was);
    let own = own.into_iter().next();
    let now = crate::files::read_to_string(at).map_err(|_| late())?;
    if own.as_ref().is_some_and(|f| f.after.as_deref() != Some(now.as_str())) {
        return Err(late());
    }
    let rest = sioul_core::agentwrites::Said { files: rest, ..said.clone() };
    if !rest.files.is_empty() && !rest.undoable() {
        return Err(late());
    }
    let back = move_event_file(at, from)?;
    if let Some(before) = own.and_then(|f| f.before).filter(|before| *before != now) {
        vdir::write_item(&back, &before)?;
    }
    if rest.files.is_empty() || rest.put_back() { Ok(()) } else { Err(late()) }
}

/// The event form's `links` sorted by kind: a project's moved into its
/// `projects`, a client's taken out and given back (tied apart once the
/// event is saved), the rest left as they are. A form that does not read is
/// given back unchanged.
fn form_ties_split(edit: &str) -> (String, Vec<String>) {
    let Ok(mut form) = serde_json::from_str::<serde_json::Value>(edit) else { return (edit.to_string(), Vec::new()) };
    let Some(fields) = form.as_object_mut() else { return (edit.to_string(), Vec::new()) };
    let Some(links) = fields.get("links").and_then(serde_json::Value::as_array).cloned() else { return (edit.to_string(), Vec::new()) };
    let mut projects: Vec<serde_json::Value> = fields.get("projects").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
    let (mut kept, mut clients) = (Vec::new(), Vec::new());
    for link in links {
        let uri = link.as_str().map(str::to_string).or_else(|| link.get("uri").and_then(serde_json::Value::as_str).map(str::to_string)).unwrap_or_default();
        match sioul_core::links::kind_of(uri.trim()) {
            sioul_core::links::Kind::Project if !uri.trim().is_empty() => {
                let id = serde_json::json!(sioul_core::links::id_of(uri.trim()));
                if !projects.contains(&id) {
                    projects.push(id);
                }
            }
            sioul_core::links::Kind::Client if !uri.trim().is_empty() => clients.push(uri.trim().to_string()),
            _ => kept.push(link),
        }
    }
    if clients.is_empty() && kept.len() == fields.get("links").and_then(serde_json::Value::as_array).map_or(0, Vec::len) {
        return (edit.to_string(), clients);
    }
    fields.insert("links".into(), serde_json::Value::Array(kept));
    fields.insert("projects".into(), serde_json::Value::Array(projects));
    (form.to_string(), clients)
}

/// After an Undo of the card's change: the accounts told, the plan and the agenda made again.
fn undone(qt: &QtThread, shared: &Arc<Shared>, accounts: &[String]) -> String {
    for account in accounts {
        nudge(shared, account);
    }
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    String::new()
}

/// The fields of an event's form that are yours around a meeting with others, kept in your own file.
const YOURS: [&str; 6] = ["margins", "demands", "remind", "for_you", "remind_rings", "also_remind"];

/// Some fields of an event changed from its card (`changes`, by the names of
/// `EventEdit`), over the file as it is now; into another agenda when
/// `calendar` names one ("account/id"). A meeting with others takes yours
/// alone (`YOURS`), in your own file. Where the event's file is now.
pub(crate) fn patch_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, changes: &serde_json::Map<String, serde_json::Value>, calendar: &str) -> Result<String, String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let edit = patched(&path, changes)?;
    if crate::files::read_to_string(&path).is_ok_and(|text| with_others(&text)) {
        if !calendar.is_empty() || changes.keys().any(|field| !YOURS.contains(&field.as_str())) {
            return Err(tr().text("event-change-with-others", None));
        }
        return save_own_time(qt, shared, key, &edit).map(|()| key.to_string());
    }
    if collection_of(&path).is_none_or(|c| c.read_only) {
        return Err(tr().text("agenda-read-only", None));
    }
    let json = serde_json::to_string(&edit).map_err(|e| e.to_string())?;
    save_event_said(qt, shared, key, &json, calendar).map(|at| at.display().to_string())
}

/// The event's form as its file says it now, `changes` merged over it. A
/// place changed without its point drops the point it had.
fn patched(path: &Path, changes: &serde_json::Map<String, serde_json::Value>) -> Result<EventEdit, String> {
    let edit = edit_with_own(path).ok_or_else(|| tr().text("agenda-gone", None))?;
    let mut fields = serde_json::to_value(&edit).map_err(|e| e.to_string())?;
    if changes.contains_key("location") {
        fields["geo"] = serde_json::json!("");
    }
    for (name, value) in changes {
        fields[name.as_str()] = value.clone();
    }
    serde_json::from_value(fields).map_err(|e| e.to_string())
}

/// An event's notes as its file holds them now.
pub(crate) fn event_notes(key: &str) -> Result<String, String> {
    ours(key).and_then(|path| agenda::edit_of(&path)).map(|edit| edit.notes).ok_or_else(|| tr().text("agenda-gone", None))
}

/// An event's file as it is kept among this device's earlier versions, before its notes are written.
pub(crate) fn keep_event_version(key: &str) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    crate::work::keep_earlier_version(&path, &text)
}

/// Whether an event is a whole day's, whether it repeats, and its first start as its form says it.
pub(crate) fn event_shape(key: &str) -> Result<(bool, bool, String), String> {
    let edit = ours(key).and_then(|path| agenda::edit_of(&path)).ok_or_else(|| tr().text("agenda-gone", None))?;
    Ok((edit.all_day, !edit.repeat.is_empty(), edit.start))
}

/// What an event is for, set from its card (16u): "work", "admin+leisure"…,
/// "" (or its agenda's own) for its agenda's; kept in your own file
/// (`own_time`), for any event, never in the event's file, which others
/// sharing its agenda read. Said with Undo.
pub(crate) fn set_event_area(qt: &QtThread, shared: &Arc<Shared>, key: &str, area: &str) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let uid = uid_of(&text).filter(|u| !u.is_empty()).ok_or_else(|| tr().text("agenda-gone", None))?;
    let agenda_area = collection_of(&path).map(|c| sioul_core::agendas::agenda_of(&c, &load_config()).area.id()).unwrap_or_default();
    let area = sioul_core::areas::Area::parse(area).filter(|a| !a.is_empty()).map(|a| a.id()).filter(|a| *a != agenda_area).unwrap_or_default();
    let own = sioul_core::own_time::default_path();
    // The area alone changed on the entry as the file holds it under its lock, the rest kept as
    // it is then (an agent's word said meanwhile: review 39 R39-2); its Undo the same way.
    let entry = |area: String, kept: Option<&sioul_core::own_time::Own>| own_entry(sioul_core::own_time::Own { area, ..kept.cloned().unwrap_or_default() });
    let (before, written) = sioul_core::own_time::update(&own, &uid, |kept| entry(area.clone(), kept)).map_err(own_problem)?;
    if !written {
        return Ok(());
    }
    let was = before.map(|b| b.area).unwrap_or_default();
    mail::offer_back(qt, shared, tr().text("event-saved", None), move |qt, shared| {
        let path = sioul_core::own_time::default_path();
        match sioul_core::own_time::update(&path, &uid, |now| entry(was.clone(), now)) {
            Ok(_) => undone(qt, shared, &[]),
            Err(problem) => own_problem(problem),
        }
    });
    let _ = undone(qt, shared, &[]);
    Ok(())
}

/// Self-care or chore said on an event's card (« Corvée ou soin de soi »,
/// card-unity step 7): "care", "chore", "" unsaid; a repeating event's for
/// its time `rid` alone, as a task that comes back says it for one turn.
/// Kept in your own file (`own_time`), for any event, never in the event's
/// file; another person's own event is theirs to say. Said with Undo.
pub(crate) fn set_event_meaning(qt: &QtThread, shared: &Arc<Shared>, key: &str, word: &str, rid: &str) -> Result<(), String> {
    let Some(back) = meaning_written(&sioul_core::own_time::default_path(), key, word, rid)? else {
        return Ok(());
    };
    mail::offer_back(qt, shared, tr().text("event-saved", None), move |qt, shared| match back.put_back(&sioul_core::own_time::default_path()) {
        Ok(_) => undone(qt, shared, &[]),
        Err(problem) => problem,
    });
    let _ = undone(qt, shared, &[]);
    Ok(())
}

/// What `set_event_meaning` writes, the window aside: the word of event `key` in your own
/// file `own`, changed there under its lock (review 38 R38-9); None when it said so already,
/// else what its Undo puts back. Whether it repeats is read as the agenda reads it (R38-4).
fn meaning_written(own: &Path, key: &str, word: &str, rid: &str) -> Result<Option<MeaningBack>, String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let uid = uid_of(&text).filter(|u| !u.is_empty()).ok_or_else(|| tr().text("agenda-gone", None))?;
    let recurring = agenda::repeats_in(&text);
    if recurring && rid.is_empty() {
        return Err(tr().text("event-meaning-no-time", None));
    }
    let (before, written) = sioul_core::own_time::try_update(own, &uid, |was| was.cloned().unwrap_or_default().with_meaning(recurring, rid, word).map(own_entry)).map_err(own_problem)?;
    if !written {
        return Ok(None);
    }
    let was = before.map(|b| b.meaning_for(recurring, rid).to_string()).unwrap_or_default();
    Ok(Some(MeaningBack { uid, recurring, rid: rid.to_string(), was }))
}

/// A refusal of your own file for events in the window's words (review 39 R39-11): a later
/// Sioul's word for a time; any other error as it is. A file that does not read stays the
/// writer's refusal, which the status line says in its words with « Set it aside »
/// (`unreadable_answer`, review 40 R40-3).
fn own_problem(error: String) -> String {
    if error == sioul_core::own_time::LATER_MEANING { tr().text("event-meaning-later", None) } else { error }
}

/// The status line's answer for a writer's refusal of a file that does not read
/// (`filelock::is_not_written`): the refusal in the window's words, with what the person can do
/// in a sealed store, where no file is mended by hand (review 40 R40-3), as JSON
/// `{"of": status, "key", "line"}`. `key` is the sentence said: `file-unreadable` with « Set it
/// aside », then try again; `file-unreadable-kept` for a file the sharing carries (ties, own
/// time, meeting lines, do-not-disturb's people and switch, « not the same », the lists left,
/// the conflicts set aside, the invoice journal…), kept as it is with no button: moved aside and
/// written new, it would have its other entries taken out on every device at the next exchange
/// (review 41 R41-1). "" for any other line. Off the window's thread: whether the sharing
/// carries the file reads the configuration (`share::travels`); the status line tests the key
/// alone.
pub(crate) fn unreadable_answer(status: &str) -> String {
    unreadable_answer_in(status, &crate::share::travels)
}

/// `unreadable_answer`, `carried` saying which files the sharing carries.
fn unreadable_answer_in(status: &str, carried: &dyn Fn(&Path) -> bool) -> String {
    let Some(path) = sioul_core::filelock::not_written_path(status) else { return String::new() };
    let key = if carried(&path) { "file-unreadable-kept" } else { "file-unreadable" };
    let mut args = sioul_core::i18n::args();
    args.set("file", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    serde_json::json!({ "of": status, "key": key, "line": tr().text(key, Some(&args)) }).to_string()
}

/// What the status line holds while `unreadable_answer` is composed: a refusal said by no
/// sentence yet (key and line empty), so that the English error never shows; "" for any other
/// line. Reads nothing: asked on the window's thread.
pub(crate) fn unreadable_waiting(status: &str) -> String {
    if !sioul_core::filelock::is_not_written(status) {
        return String::new();
    }
    serde_json::json!({ "of": status, "key": "", "line": "" }).to_string()
}

/// « Set it aside » (`unreadable_answer`): the file the refusal names moved aside whole, byte
/// for byte, inside Sioul's own folders alone (`filelock::set_aside_refused`), never a file
/// the sharing carries (`share::travels`); what the status line says then. Off the window's
/// thread: it reads and moves a file.
pub(crate) fn set_aside_unreadable(status: &str) -> String {
    let roots = [sioul_core::config::config_dir(), sioul_core::config::data_dir(), sioul_core::config::state_dir(), sioul_core::config::cache_dir()];
    set_aside_unreadable_in(status, &roots, &crate::share::travels)
}

/// `set_aside_unreadable` inside `roots`, `carried` saying which files the sharing carries.
fn set_aside_unreadable_in(status: &str, roots: &[PathBuf], carried: &dyn Fn(&Path) -> bool) -> String {
    let path = sioul_core::filelock::not_written_path(status);
    let file = path.as_ref().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
    let mut args = sioul_core::i18n::args();
    args.set("file", file);
    if path.is_some_and(|path| carried(&path)) {
        return tr().text("file-unreadable-kept", Some(&args));
    }
    match sioul_core::filelock::set_aside_refused(status, roots) {
        Ok(copy) => {
            args.set("copy", copy.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            tr().text("file-set-aside", Some(&args))
        }
        // Each reason in the window's words (review 41 R41-4); a failed move with the system's.
        Err(sioul_core::filelock::NotSetAside::NoFile | sioul_core::filelock::NotSetAside::NotOwn) => tr().text("file-set-aside-not-own", Some(&args)),
        Err(sioul_core::filelock::NotSetAside::Gone) => tr().text("file-set-aside-gone", Some(&args)),
        Err(sioul_core::filelock::NotSetAside::ReadsAgain) => tr().text("file-set-aside-reads", Some(&args)),
        Err(sioul_core::filelock::NotSetAside::CannotOpen) => tr().text("file-set-aside-cannot-open", Some(&args)),
        Err(sioul_core::filelock::NotSetAside::NotMoved(why)) => {
            args.set("why", why);
            tr().text("file-set-aside-failed", Some(&args))
        }
    }
}

/// An entry of your own file for events, none when it says nothing.
fn own_entry(next: sioul_core::own_time::Own) -> Option<sioul_core::own_time::Own> {
    if next == sioul_core::own_time::Own::default() { None } else { Some(next) }
}

/// What an event's word was before the card said another (`meaning_written`): for the
/// event, or for one of its times.
struct MeaningBack {
    uid: String,
    recurring: bool,
    rid: String,
    was: String,
}

impl MeaningBack {
    /// Undo: that word as it was, the rest of the entry as your own file holds it now (its
    /// domain said since, another time's word are kept).
    fn put_back(&self, own: &Path) -> Result<bool, String> {
        sioul_core::own_time::try_update(own, &self.uid, |now| now.cloned().unwrap_or_default().with_meaning(self.recurring, &self.rid, &self.was).map(own_entry)).map(|(_, written)| written).map_err(own_problem)
    }
}

/// An event's needs set from its card (« Ce qu'il faut », shared supplies
/// B4), each as typed (« 250 g beurre »), where its categories are kept
/// (`categories_home`): the event, or the person's own file; said with Undo.
pub(crate) fn set_event_needs(qt: &QtThread, shared: &Arc<Shared>, key: &str, needs: &[String]) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let home = categories_home(&path, &text);
    let own = sioul_core::own_time::default_path();
    let uid = uid_of(&text).unwrap_or_default();
    let before = sioul_core::supplyneeds::event_needs(&uid, &text, &sioul_core::own_time::current());
    let wanted: Vec<sioul_core::supplyneeds::Need> = needs.iter().filter_map(|n| sioul_core::supplyneeds::parse(n)).collect();
    if !sioul_core::supplyneeds::set_event_needs(&path, home, &own, &wanted, &jiff::Timestamp::now())? {
        return Ok(());
    }
    let accounts: Vec<String> = if home == sioul_core::event_categories::Home::Event { account_of(&path).into_iter().collect() } else { Vec::new() };
    mail::offer_back(qt, shared, tr().text("event-saved", None), {
        let accounts = accounts.clone();
        move |qt, shared| match sioul_core::supplyneeds::set_event_needs(&path, home, &sioul_core::own_time::default_path(), &before, &jiff::Timestamp::now()) {
            Ok(_) => undone(qt, shared, &accounts),
            Err(problem) => problem,
        }
    });
    let _ = undone(qt, shared, &accounts);
    Ok(())
}

/// What there is to pay for an event set from its card (« À payer »,
/// `pay`), where its needs are kept (`categories_home`); said with Undo.
pub(crate) fn set_event_pays(qt: &QtThread, shared: &Arc<Shared>, key: &str, pays: &[sioul_core::pay::Pay]) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let home = categories_home(&path, &text);
    let own = sioul_core::own_time::default_path();
    let uid = uid_of(&text).unwrap_or_default();
    let before = sioul_core::pay::event_pays(&uid, &text, &sioul_core::own_time::current());
    if !sioul_core::pay::set_event_pays(&path, home, &own, pays, &jiff::Timestamp::now())? {
        return Ok(());
    }
    let accounts: Vec<String> = if home == sioul_core::event_categories::Home::Event { account_of(&path).into_iter().collect() } else { Vec::new() };
    mail::offer_back(qt, shared, tr().text("event-saved", None), {
        let accounts = accounts.clone();
        move |qt, shared| match sioul_core::pay::set_event_pays(&path, home, &sioul_core::own_time::default_path(), &before, &jiff::Timestamp::now()) {
            Ok(_) => undone(qt, shared, &accounts),
            Err(problem) => problem,
        }
    });
    let _ = undone(qt, shared, &accounts);
    Ok(())
}

/// An event's categories set from its card, where they are kept
/// (`categories_home`), said with Undo.
pub(crate) fn set_event_categories(qt: &QtThread, shared: &Arc<Shared>, key: &str, categories: &[String]) -> Result<(), String> {
    let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
    let home = categories_home(&path, &text);
    let own = sioul_core::own_time::default_path();
    let uid = uid_of(&text).unwrap_or_default();
    let before = sioul_core::event_categories::shown(&uid, &agenda::categories_in(&text), &sioul_core::own_time::current()).0;
    if !sioul_core::event_categories::set(&path, home, &own, categories)? {
        return Ok(());
    }
    let accounts: Vec<String> = if home == sioul_core::event_categories::Home::Event { account_of(&path).into_iter().collect() } else { Vec::new() };
    mail::offer_back(qt, shared, tr().text("event-saved", None), {
        let accounts = accounts.clone();
        move |qt, shared| match sioul_core::event_categories::set(&path, home, &sioul_core::own_time::default_path(), &before) {
            Ok(_) => undone(qt, shared, &accounts),
            Err(problem) => problem,
        }
    });
    let _ = undone(qt, shared, &accounts);
    Ok(())
}

/// What saving the event form wrote: its file at last, the accounts to tell,
/// the task of a time block renamed, and its title.
struct SavedEvent {
    // Where it is at last: what the tests look at.
    #[cfg_attr(not(test), allow(dead_code))]
    path: PathBuf,
    accounts: Vec<String>,
    renamed: Option<String>,
    title: String,
    /// The legs moved with it, as the line says them (part E2).
    legs: Vec<String>,
    /// Who was told of a meeting you organize, and how ("" for none).
    told: String,
    /// The files of an event already there as the change found and left them, its legs' too
    /// (its Undo), or the new one made; none for a meeting you organize.
    files: Vec<sioul_core::agentwrites::FileChange>,
}

/// `write_event_with`, no leg known (the tests').
#[cfg(test)]
fn write_event(key: &str, edit: &str, calendar: &str) -> Result<SavedEvent, String> {
    write_event_with(key, edit, calendar, &[])
}

/// The event form written (`save_event`, off the window): into its file, or
/// a new one in `calendar`; an event already there moved to `calendar` when
/// another is chosen (`move_event_file`). Its times changed, the legs of an
/// appointment (among `events`) move with it in the same change, and a leg
/// moved by hand is set from its appointment (`anchors::gesture`).
fn write_event_with(key: &str, edit: &str, calendar: &str, events: &[sioul_core::agenda::EventRef]) -> Result<SavedEvent, String> {
    // What a new event is made from: a message, a task, a letter (`links`): each an
    // address, or an address with its label (`{"uri", "label"}`); and its projects
    // (`projects`, a letter's: re-check of 857c39e, §3.4).
    let given = serde_json::from_str::<serde_json::Value>(edit).ok();
    let projects: Vec<String> = given.as_ref().and_then(|v| v.get("projects")?.as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(str::trim).filter(|p| !p.is_empty()).map(str::to_string)).collect())).unwrap_or_default();
    let links: Vec<(String, String)> = given
        .as_ref()
        .and_then(|v| {
            v.get("links").and_then(|l| l.as_array()).map(|a| {
                a.iter()
                    .filter_map(|x| match x {
                        serde_json::Value::String(uri) => Some((uri.clone(), String::new())),
                        serde_json::Value::Object(link) => Some((link.get("uri")?.as_str()?.to_string(), link.get("label").and_then(|l| l.as_str()).unwrap_or_default().to_string())),
                        _ => None,
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    // Its guests, as the form's "Invite…" field lists them (decision 7 of the event card):
    // absent from a form that shows no such field (an older window, the tests).
    let guests: Option<Vec<sioul_core::organizer::Guest>> = given.as_ref().and_then(|v| v.get("guests")).and_then(|g| serde_json::from_value(g.clone()).ok());
    // The address its From chose, where Sioul's own mail tells the guests (`organized::from_choices`):
    // absent from a form that shows no such field.
    let from: Option<String> = given.as_ref().and_then(|v| v.get("from")).and_then(|f| f.as_str()).map(str::trim).filter(|f| !f.is_empty()).map(str::to_string);
    let mut edit: EventEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
    // A series with guests never pauses: each time left out would be sent to every one of them.
    // The organizer's own address alone is no guest (`organized::cleaned`, as below): its
    // file's organizer, else the calendar's (review of the care-invites branch, B5).
    let first = ours(key).and_then(|p| crate::files::read_to_string(&p).ok());
    let kept_in = ours(key).and_then(|p| collection_of(&p)).or_else(|| vdir::collections(Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == calendar));
    let by = crate::organized::organizer_address_from(first.as_deref(), kept_in.as_ref(), from.as_deref());
    if guests.as_ref().is_some_and(|g| !crate::organized::cleaned(g, by.as_deref()).is_empty()) {
        edit.pauses.clear();
    }
    // "My vacations" chosen: named yours, your settings' owner id made first if need be.
    crate::series::mine_named(&mut edit.pauses)?;
    // An hour that does not read, or half typed, is refused in words, never completed.
    if let Some(hour) = [&edit.start, &edit.end].into_iter().filter(|_| !edit.all_day).find_map(|at| sioul_core::zone::hour_unread(at)) {
        return Err(say("health-take-unreadable", &[("time", hour.to_string())]));
    }
    // A series that would end before it starts is said, never written (F39).
    if agenda::ends_before_it_starts(&edit) {
        return Err(tr().text("event-until-before-start", None));
    }
    let zone = sioul_core::zone::current();
    let own = agenda::own_addresses();
    // A task's time block renamed here: its task takes the title too, as both are kept in step (docs/tasks.md, "Pinned to a time").
    let mut renamed: Option<String> = None;
    let mut before: Option<String> = None;
    let (path, text) = match ours(key) {
        Some(path) => {
            let current = crate::files::read_to_string(&path).map_err(|e| e.to_string())?;
            // A meeting you organize takes the whole form, through its own door (below).
            let meeting = with_others(&current) && !agenda::organized_meeting_at(&path, &current, &own);
            // Another calendar chosen for a meeting with others: nothing written (F2).
            let elsewhere = vdir::collections(Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == calendar).is_some_and(|c| path.parent() != Some(c.dir.as_path()));
            if elsewhere && meeting {
                return Err(tr().text("event-move-with-others", None));
            }
            // A meeting with others: its organizer's fields as its file has them, the form's
            // taken for yours alone (the time kept around it, its costs and gain, your
            // reminder). Its read-only notes come back from the form changed (a no-break
            // space, a line separator), never as the organizer wrote them (review of 36002ea, must-fix 2).
            // Yours about it is kept in your own file, never in the meeting's (decision 18,
            // the unified agenda's part 4): nothing written into it, whose server tells every guest.
            if meeting {
                let uid = uid_of(&current).ok_or_else(|| tr().text("agenda-gone", None))?;
                // Built from the entry as the file holds it under its lock (review 40 R40-5): an
                // agent's word or need said since the window read it is never put back.
                sioul_core::own_time::update(&sioul_core::own_time::default_path(), &uid, |kept| Some(sioul_core::own_time::Own::of_edit(&edit, kept))).map_err(own_problem)?;
                let title = agenda::edit_of_text(&current, &zone).map(|e| e.title).unwrap_or_default();
                return Ok(SavedEvent { path, accounts: Vec::new(), renamed: None, title, legs: Vec::new(), told: String::new(), files: Vec::new() });
            }
            if edit.title.trim().is_empty() {
                return Err(tr().text("event-no-title", None));
            }
            let task = sioul_core::lines::unfold(&current).iter().find(|l| sioul_core::lines::name(l) == sioul_core::blocks::TASK).map(|l| sioul_core::lines::value(l).trim().to_string());
            if let Some(task) = task.filter(|t| !t.is_empty())
                && agenda::edit_of_text(&current, &zone).is_some_and(|before| before.title.trim() != edit.title.trim())
            {
                renamed = Some(task);
            }
            let text = agenda::apply(&current, &edit, &zone)?;
            before = Some(current);
            (path, text)
        }
        None => {
            if edit.title.trim().is_empty() {
                return Err(tr().text("event-no-title", None));
            }
            let target = vdir::collections(Kind::Calendars)
                .into_iter()
                .find(|c| !c.read_only && c.takes("VEVENT") && format!("{}/{}", c.account, c.id) == calendar)
                .or_else(agenda::default_calendar)
                .ok_or_else(|| tr().text("dav-no-calendar", None))?;
            let text = agenda::new_event(&edit, &zone)?;
            let lines: Vec<String> = links
                .iter()
                .map(|(uri, label)| {
                    let rel = if uri.starts_with("mid:") { "via" } else { "related" };
                    sioul_core::tasks::link_line(&sioul_core::tasks::Link { uri: uri.clone(), label: label.clone(), rel: rel.into() })
                })
                .chain(projects.iter().map(|project| sioul_core::tasks::project_line(project)))
                .collect();
            (agenda::new_path(&target), agenda::add_lines(&text, &lines).unwrap_or(text))
        }
    };
    // A meeting you organize, or an event given guests: through the organizer's door,
    // its guests told by its server or by a draft (decision 7 of the event card).
    let by = crate::organized::organizer_address_from(before.as_deref(), collection_of(&path).as_ref(), from.as_deref());
    let organizing = before.as_deref().is_some_and(|b| agenda::organized_meeting_at(&path, b, &own)) || guests.as_ref().is_some_and(|g| !crate::organized::cleaned(g, by.as_deref()).is_empty());
    if organizing {
        // Moved to another calendar with guests: the old one's server would cancel it for them (F2).
        let elsewhere = vdir::collections(Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == calendar).is_some_and(|c| path.parent() != Some(c.dir.as_path()));
        if before.is_some() && elsewhere {
            return Err(tr().text("event-move-with-others", None));
        }
        let collection = path.parent().and_then(|dir| vdir::collections(Kind::Calendars).into_iter().find(|c| c.dir == dir)).ok_or_else(|| tr().text("dav-no-calendar", None))?;
        let mut plan = crate::organized::plan_from(&path, before.as_deref(), &text, guests.as_deref(), &collection, from.as_deref())?;
        // A meeting's file holds what its guests may read alone: the form's time kept around
        // it, its costs and gain and your reminder go to your own file (review of 1e8551e, F5).
        if agenda::meeting_with_others(&plan.text, &own) {
            // Your own reminders the form did not say: as the file had them, else as your own file keeps them.
            let kept = plan.aside.own.clone().filter(|own| own.remind_rings || !own.also.is_empty()).or_else(|| uid_of(&plan.text).and_then(|uid| sioul_core::own_time::current().events.get(&uid).cloned()));
            plan.aside.own = Some(sioul_core::own_time::Own::of_edit(&edit, kept.as_ref()));
            plan.own_given = true;
        }
        // Its times changed, its rides and walks move with it, as an appointment's (F19).
        let gesture = before.as_deref().map(|b| sioul_core::anchors::gesture(&path, b, &plan.text, events, &zone)).unwrap_or_default();
        let legs: Vec<String> = gesture.legs.iter().map(|(_, t)| sioul_core::anchors::moved_name(t, tr())).collect();
        let mut accounts: Vec<String> = account_of(&plan.path).into_iter().chain(gesture.legs.iter().filter_map(|(p, _)| account_of(p))).collect();
        accounts.sort();
        accounts.dedup();
        let written = crate::organized::write(&plan)?;
        if !gesture.legs.is_empty()
            && let Err(e) = (sioul_core::composed::Change { written: gesture.legs, ..sioul_core::composed::Change::default() }).write()
        {
            let _ = crate::organized::put_back(&written);
            return Err(e);
        }
        return Ok(SavedEvent { accounts, path, renamed, title: edit.title.trim().to_string(), legs, told: plan.done(), files: Vec::new() });
    }
    let mut accounts: Vec<String> = account_of(&path).into_iter().collect();
    let mut legs = Vec::new();
    let mut files = Vec::new();
    match &before {
        Some(before) => {
            let gesture = sioul_core::anchors::gesture(&path, before, &text, events, &zone);
            legs = gesture.legs.iter().map(|(_, t)| sioul_core::anchors::moved_name(t, tr())).collect();
            accounts.extend(gesture.legs.iter().filter_map(|(p, _)| account_of(p)));
            let mut written = vec![(path.clone(), gesture.own)];
            written.extend(gesture.legs);
            files = sioul_core::composed::Change { written, ..sioul_core::composed::Change::default() }.write()?;
        }
        None => {
            vdir::write_item(&path, &text)?;
            files.push(sioul_core::agentwrites::FileChange::of(&path, None));
        }
    }
    accounts.sort();
    accounts.dedup();
    let mut at = path.clone();
    // Another calendar chosen for an event already there: moved, its account told too.
    if ours(key).is_some()
        && let Some(target) = vdir::collections(Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == calendar)
        && path.parent() != Some(target.dir.as_path())
        && collection_of(&path).is_some_and(|from| !from.read_only)
    {
        at = move_event_file(&path, &target)?;
        accounts.push(target.account.clone());
    }
    Ok(SavedEvent { path: at, accounts, renamed, title: edit.title.trim().to_string(), legs, told: String::new(), files })
}

/// An event moved by a drag in the agenda: its occurrence starting at `start`
/// now from `new_start` to `new_end` (Unix seconds), that time alone or every
/// time (`agenda::moved`); then sent, the agenda and the plan made again, and
/// "Undo" offered for ten seconds, which writes back what the file held, unless
/// it changed since (a sync, another device). Returns what went wrong, else "".
pub(crate) fn move_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, start: i64, new_start: i64, new_end: i64, only_this: bool) -> String {
    let Moved { text, accounts, files, legs, organized, told } = match move_written(shared, key, start, new_start, new_end, only_this) {
        Ok(Some(moved)) => moved,
        Ok(None) => return String::new(),
        Err(problem) => return problem,
    };
    let zone = sioul_core::zone::current();
    // Said as it is now: its title, its day, its times.
    let at = |seconds: i64| Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone())).ok();
    let time = match (at(new_start), at(new_end)) {
        (Some(from), Some(to)) => format!("{}, {}–{}", tr().day(from.date()), from.strftime("%H:%M"), to.strftime("%H:%M")),
        _ => String::new(),
    };
    let title = agenda::edit_of_text(&text, &zone).map(|e| e.title).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| tr().text("agenda-untitled", None));
    let mut line = say("drag-done", &[("what", title), ("time", time)]);
    // Its legs moved with it, under the same Undo (part E2): "Moved with it: Bus 24 (timetable not checked)".
    if !legs.is_empty() {
        line = format!("{line} {}", say("legs-moved-with", &[("legs", legs.join(", "))]));
    }
    // A meeting you organize: how its guests were told.
    if !told.is_empty() {
        line = format!("{line} {told}");
    }
    let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    mail::offer_back(qt, shared, line, move |qt, shared| {
        // Only what this drag wrote is put back, every file or none: a change since stays.
        // A meeting you organize, through its own door, its unsent draft discarded; its legs
        // too, under the same Undo (F19), each looked at before any is put back (N10).
        let unchanged = said.files.iter().all(|f| crate::files::read_to_string(&f.path).ok() == f.after);
        let back = match &organized {
            Some(_) if !unchanged => Err(tr().text("undo-too-late", None)),
            Some(written) => crate::organized::put_back(written).and_then(|()| if said.files.is_empty() || said.put_back() { Ok(()) } else { Err(tr().text("undo-too-late", None)) }),
            None if said.put_back() => Ok(()),
            None => Err(tr().text("undo-too-late", None)),
        };
        if let Err(said) = back {
            return said;
        }
        for account in &accounts {
            nudge(shared, account);
        }
        crate::work::show_work(qt, shared);
        show_pim(qt, shared);
        String::new()
    });
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    String::new()
}

/// An event's own status set from its card (5 November 2026): "confirmed",
/// "tentative" or "cancelled" (`agenda::with_status`), on its main event;
/// never a calendar you only read, nor someone else's meeting (its
/// organizer's, whose server would tell every guest: the guard refuses it, and
/// so does this). A meeting you organize goes through its own door, its
/// guests told (`organized_status`). Sent, the plan made again (a cancelled
/// one holds no time), and "Undo" offered, which puts back what the file held
/// unless it changed since. Returns what went wrong, else "".
pub(crate) fn set_event_status(qt: &QtThread, shared: &Arc<Shared>, key: &str, status: &str) -> String {
    let Some(path) = ours(key) else { return tr().text("agenda-gone", None) };
    if collection_of(&path).is_none_or(|c| c.read_only) {
        return tr().text("agenda-read-only", None);
    }
    let Ok(before) = crate::files::read_to_string(&path) else { return tr().text("agenda-gone", None) };
    if agenda::organized_meeting_at(&path, &before, &agenda::own_addresses()) {
        return organized_status(qt, shared, &path, &before, status);
    }
    if with_others(&before) {
        return tr().text("event-change-with-others", None);
    }
    let Some(text) = agenda::with_status(&before, status) else { return tr().text("agenda-gone", None) };
    if text == before {
        return String::new();
    }
    let files = match (sioul_core::composed::Change { written: vec![(path.clone(), text.clone())], ..sioul_core::composed::Change::default() }).write() {
        Ok(files) => files,
        Err(e) => return e,
    };
    crate::work::replan_asked(shared);
    let accounts: Vec<String> = files.iter().filter_map(|f| account_of(&f.path)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for account in &accounts {
        nudge(shared, account);
    }
    let zone = sioul_core::zone::current();
    let title = agenda::edit_of_text(&text, &zone).map(|e| e.title).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| tr().text("agenda-untitled", None));
    let line = say("event-status-set", &[("what", title), ("status", tr().text(&format!("event-status-{}", status.trim().to_ascii_lowercase()), None))]);
    let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    mail::offer_back(qt, shared, line, move |qt, shared| {
        if !said.put_back() {
            return tr().text("undo-too-late", None);
        }
        for account in &accounts {
            nudge(shared, account);
        }
        crate::work::show_work(qt, shared);
        show_pim(qt, shared);
        String::new()
    });
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    String::new()
}

/// A meeting you organize given a status (`set_event_status`), its guests
/// told as its own way says, the plan made again, and "Undo" offered, which
/// tells back those who heard (`organized::put_back`), as for the door's other
/// acts. Returns what went wrong, else "".
fn organized_status(qt: &QtThread, shared: &Arc<Shared>, path: &Path, before: &str, status: &str) -> String {
    let (written, told, title) = match status_written(path, before, status) {
        Ok(Some(done)) => done,
        Ok(None) => return String::new(),
        Err(problem) => return problem,
    };
    crate::work::replan_asked(shared);
    let accounts: Vec<String> = account_of(path).into_iter().collect();
    for account in &accounts {
        nudge(shared, account);
    }
    let set = say("event-status-set", &[("what", title), ("status", tr().text(&format!("event-status-{}", status.trim().to_ascii_lowercase()), None))]);
    let line = if told.is_empty() { set } else { format!("{set} {told}") };
    mail::offer_back(qt, shared, line, move |qt, shared| {
        if let Err(said) = crate::organized::put_back(&written) {
            return said;
        }
        for account in &accounts {
            nudge(shared, account);
        }
        crate::work::show_work(qt, shared);
        show_pim(qt, shared);
        String::new()
    });
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    String::new()
}

/// The write of `organized_status`, without the window: through the door,
/// what Undo needs, how its guests were told and its title; None when it says
/// so already.
fn status_written(path: &Path, before: &str, status: &str) -> Result<Option<(crate::organized::Written, String, String)>, String> {
    let calendar = collection_of(path).ok_or_else(|| tr().text("agenda-gone", None))?;
    let Some(plan) = crate::organized::status_plan(path, before, status, &calendar)? else { return Ok(None) };
    let written = crate::organized::write(&plan)?;
    let title = agenda::edit_of_text(before, &sioul_core::zone::current()).map(|e| e.title).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| tr().text("agenda-untitled", None));
    Ok(Some((written, plan.done(), title)))
}

/// What giving a meeting you organize this status would tell its guests, said
/// before it is asked (`{"ask": …}`, "" for nobody; `{"error": …}` when it is
/// refused); nothing written. "" for any other event, written as it is.
pub(crate) fn status_said(key: &str, status: &str) -> String {
    let asked = || -> Result<String, String> {
        let Some(path) = ours(key) else { return Err(tr().text("agenda-gone", None)) };
        let before = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
        if !agenda::organized_meeting_at(&path, &before, &agenda::own_addresses()) {
            return Ok(String::new());
        }
        let calendar = collection_of(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
        Ok(crate::organized::status_plan(&path, &before, status, &calendar)?.map(|plan| plan.asked()).unwrap_or_default())
    };
    said_as_json(asked())
}

/// What deleting a meeting you organize, or the time of it starting at
/// `start` (`only_this`), would tell its guests, said before it is asked, as
/// `status_said` says it; nothing written. "" for any other event.
pub(crate) fn delete_said(key: &str, start: i64, only_this: bool) -> String {
    let asked = || -> Result<String, String> {
        let Some(path) = ours(key) else { return Err(tr().text("agenda-gone", None)) };
        let before = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
        if !agenda::organized_meeting_at(&path, &before, &agenda::own_addresses()) {
            return Ok(String::new());
        }
        let calendar = collection_of(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
        if !only_this {
            return crate::organized::deletion_asked(&before, &calendar);
        }
        let ask = crate::organized::time_plan(&path, &before, start, &calendar)?.asked();
        Ok(if ask.is_empty() { ask } else { format!("{} {ask}", tr().text("invite-delete-time-tells", None)) })
    };
    said_as_json(asked())
}

/// What a door's act asks before it is written, as the card reads it.
fn said_as_json(asked: Result<String, String>) -> String {
    match asked {
        Ok(ask) => json(&serde_json::json!({ "ask": ask })),
        Err(error) => json(&serde_json::json!({ "ask": "", "error": error })),
    }
}

/// An event's file as a drag moved it (`move_event`), written and sent: its
/// text, the accounts told, every file the gesture wrote (the event and its
/// legs, for one Undo), and the legs' names as the line says them.
pub(crate) struct Moved {
    text: String,
    accounts: Vec<String>,
    files: Vec<sioul_core::agentwrites::FileChange>,
    legs: Vec<String>,
    /// A meeting you organize, moved through its own door: what Undo puts back, and how its guests were told.
    organized: Option<crate::organized::Written>,
    told: String,
}

/// What a gesture on an event's file writes beside it (`anchors::gesture`):
/// the legs of an appointment moved with it, a leg moved by hand set from its
/// appointment; through the writers' one rule (`Change::write`, taking back
/// what it wrote when a file fails), every file once. The files written, and
/// the legs' names as the line says them.
pub(crate) fn written_with_legs(shared: &Shared, path: &Path, before: &str, text: &str, zone: &TimeZone) -> Result<(Vec<sioul_core::agentwrites::FileChange>, Vec<String>), String> {
    // The events as last read (`loaded_known`) with the legs made since in the calendars legs
    // go to (`events_known`), never a read of the stores on the window's thread (reviews of
    // ab7daa4, later 3, and 4d7bab4, later 5). What a drag reads: the file moved, the files
    // changed since the last read in those calendars, and its legs' files.
    let events = events_known(shared, path, zone);
    let gesture = sioul_core::anchors::gesture(path, before, text, &events, zone);
    let legs: Vec<String> = gesture.legs.iter().map(|(_, t)| sioul_core::anchors::moved_name(t, tr())).collect();
    let mut written = vec![(path.to_path_buf(), gesture.own)];
    written.extend(gesture.legs);
    let files = sioul_core::composed::Change { written, ..sioul_core::composed::Change::default() }.write()?;
    Ok((files, legs))
}

/// The write of `move_event`, without the window: its checks, the file
/// written, its account told, and its re-plan due at once, before any job
/// starts (`work::replan_asked`). None when nothing changes.
pub(crate) fn move_written(shared: &Shared, key: &str, start: i64, new_start: i64, new_end: i64, only_this: bool) -> Result<Option<Moved>, String> {
    let Some(path) = ours(key) else { return Err(tr().text("agenda-gone", None)) };
    if collection_of(&path).is_none_or(|c| c.read_only) {
        return Err(tr().text("agenda-read-only", None));
    }
    let Ok(before) = crate::files::read_to_string(&path) else { return Err(tr().text("agenda-gone", None)) };
    // Its organizer's time: never moved here (`agenda::may_change`; the window offers no drag of it),
    // but for a meeting you organize, through its own door (decision 8 of the event card).
    let organized = agenda::organized_meeting_at(&path, &before, &agenda::own_addresses());
    if with_others(&before) && !organized {
        return Err(tr().text("event-change-with-others", None));
    }
    let zone = sioul_core::zone::current();
    let text = match agenda::moved(&before, start, new_start, new_end, only_this, &zone) {
        Ok(text) => text,
        Err(agenda::MoveProblem::Gone) => return Err(tr().text("agenda-gone", None)),
        Err(agenda::MoveProblem::SetDays) => return Err(tr().text("agenda-move-set-days", None)),
        Err(agenda::MoveProblem::Unreadable(e)) => return Err(e),
    };
    if text == before {
        return Ok(None);
    }
    if organized {
        let calendar = collection_of(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
        let plan = crate::organized::plan(&path, Some(&before), &text, None, &calendar)?;
        // Its rides and walks move with it, as an appointment's (part E2): ordinary events of
        // yours, through the ordinary doors, under the same Undo (review of 1e8551e, F19).
        let gesture = sioul_core::anchors::gesture(&path, &before, &plan.text, &events_known(shared, &path, &zone), &zone);
        let legs: Vec<String> = gesture.legs.iter().map(|(_, t)| sioul_core::anchors::moved_name(t, tr())).collect();
        let written = crate::organized::write(&plan)?;
        let files = if gesture.legs.is_empty() {
            Vec::new()
        } else {
            match (sioul_core::composed::Change { written: gesture.legs, ..sioul_core::composed::Change::default() }).write() {
                Ok(files) => files,
                Err(e) => {
                    let _ = crate::organized::put_back(&written);
                    return Err(e);
                }
            }
        };
        crate::work::replan_asked(shared);
        let accounts: Vec<String> = account_of(&path).into_iter().chain(files.iter().filter_map(|f| account_of(&f.path))).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        for account in &accounts {
            nudge(shared, account);
        }
        return Ok(Some(Moved { text: plan.text.clone(), accounts, files, legs, organized: Some(written), told: plan.done() }));
    }
    let (files, legs) = written_with_legs(shared, &path, &before, &text, &zone)?;
    crate::work::replan_asked(shared);
    let accounts: Vec<String> = files.iter().filter_map(|f| account_of(&f.path)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for account in &accounts {
        nudge(shared, account);
    }
    Ok(Some(Moved { text, accounts, files, legs, organized: None, told: String::new() }))
}

/// Deletes an event, or only this occurrence of a repeating one, after ten
/// seconds to undo; never one of a calendar you only read, nor a meeting with
/// others (`agenda::may_change`, asked again when the ten seconds end).
/// Returns what went wrong, else "".
pub(crate) fn delete_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, start: i64, only_this: bool) -> String {
    let Some((path, account)) = ours(key).and_then(|p| Some((p.clone(), account_of(&p)?))) else { return tr().text("agenda-gone", None) };
    // A meeting you organize: deleted through its own door, whole or this time alone, its guests
    // told (decision 7 of the event card), after the window said so; Undo puts it back.
    if crate::files::read_to_string(&path).is_ok_and(|t| agenda::organized_meeting_at(&path, &t, &agenda::own_addresses())) {
        if only_this {
            let (written, told) = match deleted_time(&path, start) {
                Ok(done) => done,
                Err(e) => return e,
            };
            nudge(shared, &account);
            crate::work::replan_asked(shared);
            let left_out = tr().text("undo-occurrence-skipped", None);
            let line = if told.is_empty() { left_out } else { format!("{left_out} {told}") };
            mail::offer_back(qt, shared, line, move |qt, shared| {
                if let Err(said) = crate::organized::put_back(&written) {
                    return said;
                }
                nudge(shared, &account);
                crate::work::show_work(qt, shared);
                show_pim(qt, shared);
                String::new()
            });
            crate::work::show_work(qt, shared);
            show_pim(qt, shared);
            return String::new();
        }
        let (written, gone) = match deleted_with_legs(shared, &path) {
            Ok(done) => done,
            Err(e) => return e,
        };
        nudge(shared, &account);
        let mut accounts: Vec<String> = gone.iter().filter_map(|f| account_of(&f.path)).filter(|a| *a != account).collect();
        accounts.sort();
        accounts.dedup();
        for other in &accounts {
            nudge(shared, other);
        }
        crate::work::replan_asked(shared);
        // Cancelled already, your drafts told them: nobody hears of it again.
        let told = if !written.drafts.is_empty() { tr().text("invite-cancelled-draft", None) } else if !written.served.is_empty() { tr().text("invite-cancelled-server", None) } else { String::new() };
        let deleted = if gone.is_empty() { tr().text("undo-event-deleted", None) } else { tr().text("legs-deleted-with", Some(&tr().counted(gone.len()))) };
        let line = if told.is_empty() { deleted } else { format!("{deleted} {told}") };
        mail::offer_back(qt, shared, line, move |qt, shared| {
            let Some(said) = undeleted_with_legs(&written, &gone) else { return tr().text("undo-too-late", None) };
            nudge(shared, &account);
            for other in &accounts {
                nudge(shared, other);
            }
            crate::work::show_work(qt, shared);
            show_pim(qt, shared);
            if said.is_empty() { String::new() } else { format!("{} {said}", tr().text("undo-done", None)) }
        });
        crate::work::show_work(qt, shared);
        show_pim(qt, shared);
        return String::new();
    }
    let change = agenda::Change::Delete;
    if let Err(refusal) = agenda::guard(&path, change) {
        return tr().text(refusal.word(&change), None);
    }
    if only_this {
        mail::schedule_skip(qt, shared, &account, path, start, tr().text("undo-occurrence-skipped", None));
    } else {
        // Its legs to come go with it, under the same Undo (part E2); those over stay.
        let legs = legs_to_come(shared, &path, &sioul_core::zone::current());
        if legs.is_empty() {
            mail::schedule_removal(qt, shared, &account, path, tr().text("undo-event-deleted", None));
        } else {
            let line = tr().text("legs-deleted-with", Some(&tr().counted(legs.len())));
            let files = std::iter::once((account.clone(), path)).chain(legs.into_iter().map(|leg| (account_of(&leg).unwrap_or_default(), leg))).collect();
            mail::schedule_removals(qt, shared, files, None, line);
        }
    }
    show_pim(qt, shared);
    String::new()
}

/// One time of a repeating meeting you organize left out (`delete_event`):
/// through its own door, the guests of that time told (`organized::time_plan`).
/// What Undo needs, and how they were told.
fn deleted_time(path: &Path, start: i64) -> Result<(crate::organized::Written, String), String> {
    let before = crate::files::read_to_string(path).map_err(|_| tr().text("agenda-gone", None))?;
    let calendar = collection_of(path).ok_or_else(|| tr().text("agenda-gone", None))?;
    let plan = crate::organized::time_plan(path, &before, start, &calendar)?;
    let written = crate::organized::write(&plan)?;
    Ok((written, plan.done()))
}

/// A meeting you organize deleted (`delete_event`): through its own door,
/// its guests told (`organized::delete`), and its legs to come with it, as
/// an appointment's go (part E2; second review of the organizer's door,
/// N10), ordinary events of yours through the ordinary doors, one Undo for
/// both (`undeleted_with_legs`). The meeting's write, and the legs' files.
pub(crate) fn deleted_with_legs(shared: &Shared, path: &Path) -> Result<(crate::organized::Written, Vec<sioul_core::agentwrites::FileChange>), String> {
    let legs = legs_to_come(shared, path, &sioul_core::zone::current());
    let written = crate::organized::delete(path)?;
    match (sioul_core::composed::Change { gone: legs, ..sioul_core::composed::Change::default() }).write() {
        Ok(gone) => Ok((written, gone)),
        Err(e) => {
            let _ = crate::organized::undelete(&written);
            Err(e)
        }
    }
}

/// `deleted_with_legs` taken back (Undo): every leg looked at first, each
/// still as it was left, and the meeting's place still free; then the
/// meeting, its guests told as they hear of it coming back (review of
/// 1e8551e, F14), and its legs. What the line says (`organized::undelete`),
/// none when it is too late.
pub(crate) fn undeleted_with_legs(written: &crate::organized::Written, legs: &[sioul_core::agentwrites::FileChange]) -> Option<String> {
    if !legs.iter().all(|f| crate::files::read_to_string(&f.path).ok() == f.after) || written.file.as_ref().is_some_and(|f| f.path.present()) {
        return None;
    }
    let said = crate::organized::undelete(written)?;
    if !legs.is_empty() && !(sioul_core::agentwrites::Said { at: 0, line: String::new(), files: legs.to_vec() }).put_back() {
        return None;
    }
    Some(said)
}

/// The events as last read (`work::loaded_known`), with what changed since
/// in the calendars a leg of the appointment in `path` goes to (its own, and
/// the one `leg_calendar` gives): each file changed since that read taken as
/// it is now, leg or not (a leg untied since is no leg any more, an
/// appointment made since is found: review of 468a123, §3.3), a file that
/// no longer reads as an event left out. A leg made seconds before a delete
/// or a drag goes with its appointment (review of 4d7bab4, later 5). Only a
/// folder changed since the read is listed: every writer, Sioul's and a
/// sync's, puts an item in by renaming it into its folder (`vdir::store_item`,
/// as `vdir::calendars_stamp` reads it), so a folder unchanged holds no file
/// changed. Before the first read nothing is read: the legs are the window's
/// pass's then (§3.4). Never a read of the stores on the window's thread.
fn events_known(shared: &Shared, path: &Path, zone: &TimeZone) -> Vec<sioul_core::agenda::EventRef> {
    let Some(known) = crate::work::loaded_known(shared) else { return Vec::new() };
    let mut events: Vec<sioul_core::agenda::EventRef> = known.events.clone();
    // A margin for file systems that keep coarse times.
    let Some(since) = known.read_at.and_then(|t| t.checked_sub(Duration::from_secs(2))) else { return events };
    let changed = |path: &Path| crate::files::metadata(path).and_then(|m| m.modified()).is_ok_and(|m| m >= since);
    let own = collection_of(path);
    let mut dirs: Vec<PathBuf> = own.iter().map(|c| c.dir.clone()).chain(own.as_ref().and_then(leg_calendar).map(|c| c.dir)).collect();
    dirs.dedup();
    for dir in dirs.iter().filter(|dir| changed(dir)) {
        for entry in crate::files::read_dir(dir).into_iter().flatten().flatten() {
            let file = entry.path();
            let newer = entry.metadata().and_then(|m| m.modified()).is_ok_and(|m| m >= since);
            if !newer || file.extension().is_none_or(|e| e != "ics") {
                continue;
            }
            let key = file.display().to_string();
            events.retain(|e| e.key != key);
            events.extend(crate::files::read_to_string(&file).ok().and_then(|t| agenda::event_ref(&t, &key, zone)));
        }
    }
    events
}

/// The legs to come of the appointment in `path` (`anchors::to_come`), from
/// what `events_known` holds; none for a leg or a file that does not read.
fn legs_to_come(shared: &Shared, path: &Path, zone: &TimeZone) -> Vec<PathBuf> {
    let uid = crate::files::read_to_string(path).ok().and_then(|t| agenda::event_ref(&t, &path.display().to_string(), zone)).filter(|r| r.anchor.is_none()).map(|r| r.uid).unwrap_or_default();
    if uid.is_empty() {
        return Vec::new();
    }
    sioul_core::anchors::to_come(&uid, &events_known(shared, path, zone), Timestamp::now().as_second(), zone)
}

/// Whether a calendar is Google's: it may not keep a leg's lines (part E, D17's else).
fn google(calendar: &Collection) -> bool {
    sioul_core::capabilities::provider_of_collection(load_config().account(&calendar.account), calendar) == sioul_core::capabilities::Provider::Google
}

/// The calendar a leg of the appointment in `appointment` (its file's
/// calendar) goes into: that one, when it can be written, is no Google
/// calendar and is nobody else's shared with the person (journeys J1: the person's
/// drive to a dinner in a shared agenda would show in the other person's day
/// as theirs); else the calendar for new events, never a Google one.
fn leg_calendar(appointment: &Collection) -> Option<Collection> {
    sioul_core::anchors::leg_calendar(appointment, agenda::default_calendar(), &vdir::collections(Kind::Calendars), &google)
}

/// What a leg made says: before or after which appointment, and in which
/// calendar when the appointment's own could not take it (the calendar for
/// new events; review of ab7daa4, later 7).
fn leg_made_line(side: sioul_core::anchors::Side, leg: &str, appointment: &str, own: Option<&Collection>, calendar: &Collection) -> String {
    let word = if side == sioul_core::anchors::Side::Before { "leg-made" } else { "leg-made-after" };
    let line = say(word, &[("leg", leg.to_string()), ("appointment", appointment.to_string())]);
    if own.is_none_or(|c| c.dir != calendar.dir) {
        return format!("{line} {}", say("leg-elsewhere", &[("calendar", calendar.label(&load_config(), tr()))]));
    }
    line
}

/// A journey asked from the event's card (journeys J2, « + » ▸ « Trajet »):
/// its side ("before", "after"), its way, and its times as the editor shows
/// them, in the person's time zone ("2026-12-24T13:10"); `both`: the return
/// too, of the same length, from the appointment's end (« Aller et retour »).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Journey {
    side: String,
    way: String,
    start: String,
    end: String,
    both: bool,
    #[serde(rename = "return_start")]
    back_start: String,
    #[serde(rename = "return_end")]
    back_end: String,
}

/// The journeys asked, as one change: each made as a leg (`leg_change`) with
/// its way (`anchors::with_way`), titled by its way's word, « D'après un
/// horaire » for a bus or a train; said once, with Undo for all.
fn journey_change(key: &str, asked: &str) -> Result<(sioul_core::composed::Change, String), String> {
    let (journey, way) = journey_asked(asked)?;
    let title = tr().text(&format!("journey-way-{}", way.id()), None);
    let mut legs = vec![(journey.side.as_str(), journey.start.clone(), journey.end.clone())];
    if journey.both {
        legs.push((if journey.side == "after" { "before" } else { "after" }, journey.back_start.clone(), journey.back_end.clone()));
    }
    let mut change = sioul_core::composed::Change::default();
    let mut line = String::new();
    for (side, start, end) in legs {
        let edit = EventEdit { title: title.clone(), start, end, ..EventEdit::default() };
        let edit = serde_json::to_string(&edit).map_err(|e| e.to_string())?;
        let (mut one, said) = leg_change(key, &edit, side, !way.when_wanted())?;
        for (_, text) in &mut one.made {
            *text = sioul_core::anchors::with_way(text, Some(way)).ok_or_else(|| tr().text("leg-times", None))?;
        }
        change.made.extend(one.made);
        if line.is_empty() {
            line = said;
        }
    }
    Ok((change, line))
}

/// Makes the journeys asked on the event's card (`journey_change`), said with
/// Undo, on a thread of its own (review 21, R21-11: no file read or written
/// on the window's thread); what went wrong there is said on the status
/// line. Returns at once what is wrong with the asking itself (no way, a
/// way that is none), else "".
pub(crate) fn save_journey(qt: &QtThread, shared: &Arc<Shared>, key: &str, asked: &str) -> String {
    if let Err(e) = journey_asked(asked) {
        return e;
    }
    let (qt, shared, key, asked) = (qt.clone(), shared.clone(), key.to_string(), asked.to_string());
    crate::spawn_named("journey-save", move || {
        let made = || -> Result<(), String> {
            let (change, line) = journey_change(&key, &asked)?;
            let files = change.write()?;
            crate::agents::say(&qt, &shared, sioul_core::agentwrites::Said { at: 0, line, files });
            Ok(())
        };
        match made() {
            Ok(()) => {
                crate::work::show_work(&qt, &shared);
                show_pim(&qt, &shared);
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
    String::new()
}

/// What the editor asked, read, and its way: refused before anything is read or written.
fn journey_asked(asked: &str) -> Result<(Journey, sioul_core::anchors::Way), String> {
    let journey: Journey = serde_json::from_str(asked).map_err(|e| e.to_string())?;
    let way = sioul_core::anchors::Way::parse(&journey.way).ok_or_else(|| tr().text("journey-no-way", None))?;
    Ok((journey, way))
}

/// A journey's change, and what it says: the journey in the appointment's
/// calendar, else the one for new events (`leg_calendar`). A journey is an
/// event of its own, never a step's time (the owner's word of 22 December,
/// review 21, R21-13.2).
fn leg_change(key: &str, edit: &str, side: &str, timetable: bool) -> Result<(sioul_core::composed::Change, String), String> {
    let path = ours(key).ok_or_else(|| tr().text("leg-gone", None))?;
    let text = crate::files::read_to_string(&path).map_err(|_| tr().text("leg-gone", None))?;
    let zone = sioul_core::zone::current();
    let appointment = sioul_core::anchors::Followed::of(&text, &path, &zone).ok_or_else(|| tr().text("leg-gone", None))?;
    let edit: EventEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
    if edit.title.trim().is_empty() {
        return Err(tr().text("event-no-title", None));
    }
    let side = if side == "after" { sioul_core::anchors::Side::After } else { sioul_core::anchors::Side::Before };
    let projects = agenda::event_ref(&text, key, &zone).map(|r| r.projects).unwrap_or_default();
    let leg = sioul_core::anchors::new_leg(&edit, &appointment, &projects, side, timetable, &zone).map_err(|e| tr().text(&e, None))?;
    let own = collection_of(&path);
    let calendar = own.as_ref().and_then(leg_calendar).ok_or_else(|| tr().text("dav-no-calendar", None))?;
    let change = sioul_core::composed::Change { made: vec![(agenda::new_path(&calendar), leg)], ..sioul_core::composed::Change::default() };
    let named = agenda::edit_of_text(&text, &zone).map(|e| e.title).unwrap_or_default();
    Ok((change, leg_made_line(side, edit.title.trim(), &named, own.as_ref(), &calendar)))
}

/// The leg in `key` untied from its appointment (its card's ×): an event of
/// its own, its anchor and belonging gone, said with Undo. Returns what went
/// wrong, else "".
pub(crate) fn untie_leg(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    let untied = || -> Result<(), String> {
        let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
        let text = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
        let zone = sioul_core::zone::current();
        let known = crate::work::loaded_known(shared);
        let appointment = sioul_core::anchors::parse(&text).and_then(|a| known.as_ref()?.events.iter().find(|e| e.uid == a.appointment).map(|e| e.summary.clone())).unwrap_or_default();
        let Some(alone) = sioul_core::anchors::untied(&text) else { return Ok(()) };
        let files = sioul_core::composed::Change { written: vec![(path.clone(), alone)], ..sioul_core::composed::Change::default() }.write()?;
        let _ = zone;
        crate::agents::say(qt, shared, sioul_core::agentwrites::Said { at: 0, line: say("leg-untied", &[("appointment", appointment)]), files });
        Ok(())
    };
    match untied() {
        Ok(()) => {
            crate::work::show_work(qt, shared);
            show_pim(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// The events the event in `key` may be made a journey of (« + » ▸ « Trajet
/// pour… », journeys A3), as JSON [{key, title, when}]: within three hours
/// of it nearest first, then its day (`anchors::journey_targets`), from the
/// events as last read: no file is read on the window's thread.
pub(crate) fn journey_targets(shared: &Shared, key: &str) -> String {
    let Some(known) = crate::work::loaded_known(shared) else { return "[]".into() };
    let Some(of) = known.events.iter().find(|e| e.key == key) else { return "[]".into() };
    let zone = sioul_core::zone::current();
    let hm = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let found: Vec<serde_json::Value> = sioul_core::anchors::journey_targets(of, &known.events, &zone)
        .into_iter()
        .take(12)
        .map(|e| serde_json::json!({ "key": e.key, "title": e.summary, "when": format!("{} – {}", hm(e.start), hm(e.end)) }))
        .collect();
    json(&found)
}

/// The event in `key` made a journey of the event in `target` (« Trajet
/// pour… »: `anchors::tied_to`), on a thread of its own, said with Undo; what
/// went wrong is said on the status line. A meeting with others, a calendar
/// only read or an appointment that repeats are refused before anything is written.
pub(crate) fn tie_journey(qt: &QtThread, shared: &Arc<Shared>, key: &str, target: &str) {
    let (qt, shared, key, target) = (qt.clone(), shared.clone(), key.to_string(), target.to_string());
    crate::spawn_named("journey-tie", move || {
        let tied = || -> Result<(), String> {
            let path = ours(&key).ok_or_else(|| tr().text("agenda-gone", None))?;
            if collection_of(&path).is_some_and(|c| c.read_only) {
                return Err(tr().text("agenda-read-only", None));
            }
            let text = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
            let to = ours(&target).ok_or_else(|| tr().text("leg-gone", None))?;
            let target_text = crate::files::read_to_string(&to).map_err(|_| tr().text("leg-gone", None))?;
            let zone = sioul_core::zone::current();
            let appointment = sioul_core::anchors::Followed::of(&target_text, &to, &zone).ok_or_else(|| tr().text("leg-gone", None))?;
            let projects = agenda::event_ref(&target_text, &target, &zone).map(|r| r.projects).unwrap_or_default();
            let own = agenda::own_addresses();
            let written = sioul_core::anchors::tied_to(&text, &appointment, &projects, sioul_core::anchors::Side::Before, &own, &zone).map_err(|e| tr().text(&e, None))?;
            let named = agenda::edit_of_text(&target_text, &zone).map(|e| e.title).unwrap_or_default();
            let files = sioul_core::composed::Change { written: vec![(path, written)], ..sioul_core::composed::Change::default() }.write()?;
            crate::agents::say(&qt, &shared, sioul_core::agentwrites::Said { at: 0, line: say("journey-tied", &[("appointment", named)]), files });
            Ok(())
        };
        match tied() {
            Ok(()) => {
                crate::work::show_work(&qt, &shared);
                show_pim(&qt, &shared);
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// A journey's way (`X-SIOUL-WAY`) chosen on its card's pill: written on a
/// thread of its own, said with Undo; refused on an event that is no
/// journey, a calendar only read or a meeting with others; what went wrong
/// is said on the status line.
pub(crate) fn set_journey_way(qt: &QtThread, shared: &Arc<Shared>, key: &str, way: &str) {
    let (qt, shared, key, way) = (qt.clone(), shared.clone(), key.to_string(), way.to_string());
    crate::spawn_named("journey-way", move || {
        let set = || -> Result<(), String> {
            let way = sioul_core::anchors::Way::parse(&way).ok_or_else(|| tr().text("journey-no-way", None))?;
            let path = ours(&key).ok_or_else(|| tr().text("agenda-gone", None))?;
            if collection_of(&path).is_some_and(|c| c.read_only) {
                return Err(tr().text("agenda-read-only", None));
            }
            let text = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
            let written = journey_way_text(&text, way, &agenda::own_addresses())?;
            if written == text {
                return Ok(());
            }
            let files = sioul_core::composed::Change { written: vec![(path, written)], ..sioul_core::composed::Change::default() }.write()?;
            crate::agents::say(&qt, &shared, sioul_core::agentwrites::Said { at: 0, line: say("journey-way-set", &[("way", tr().text(&format!("journey-way-{}", way.id()), None))]), files });
            Ok(())
        };
        match set() {
            Ok(()) => {
                crate::work::show_work(&qt, &shared);
                show_pim(&qt, &shared);
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// Who drives a journey, chosen on its card (journeys J5, « Qui conduit »):
/// `address` "" when the person drives; else that person asked (their
/// answer to come), on the holder line, never a guest. Written on a thread
/// of its own, said with Undo; what went wrong said on the status line.
pub(crate) fn set_journey_driver(qt: &QtThread, shared: &Arc<Shared>, key: &str, name: &str, address: &str) {
    let driver = (!address.trim().is_empty()).then(|| sioul_core::holders::Holder { name: name.trim().to_string(), address: address.trim().trim_start_matches("mailto:").to_string(), answer: sioul_core::holders::Answer::NeedsAction, since: None, back: false });
    journey_write(qt, shared, key, move |text, own, zone| {
        let written = sioul_core::anchors::with_driver(text, driver.clone(), zone).ok_or_else(|| tr().text("leg-times", None))?;
        let line = match &driver {
            Some(d) => say("journey-driver-set", &[("who", if d.name.is_empty() { d.address.clone() } else { d.name.clone() })]),
            None => say("journey-driver-takes", &[("who", tr().text("journey-driver-me", None))]),
        };
        let _ = own;
        Ok((written, line))
    });
}

/// The driver's answer on a journey asked of the person (journeys J5): yes
/// (« Je m'en charge ») or not this time, with its instant; refused when it
/// asks someone else. On a thread of its own, said with Undo.
pub(crate) fn answer_drive(qt: &QtThread, shared: &Arc<Shared>, key: &str, yes: bool) {
    let now = sioul_core::zone::now().timestamp().as_second();
    journey_write(qt, shared, key, move |text, own, zone| {
        let written = drive_answered(text, yes, now, own, zone)?;
        Ok((written, tr().text(if yes { "holder-i-take-it" } else { "holder-not-this-time" }, None)))
    });
}

/// A journey's text with the person's answer to drive it; refused when its
/// driver is not the person (`own`, the person's addresses).
fn drive_answered(text: &str, yes: bool, now: i64, own: &[String], zone: &TimeZone) -> Result<String, String> {
    let driver = sioul_core::anchors::driver_of(text, zone).filter(|d| d.among(own)).ok_or_else(|| tr().text("leg-gone", None))?;
    let answer = if yes { sioul_core::holders::Answer::Accepted } else { sioul_core::holders::Answer::Declined };
    sioul_core::anchors::with_driver(text, Some(sioul_core::holders::Holder { answer, since: Some(now), ..driver }), zone).ok_or_else(|| tr().text("leg-times", None))
}

/// One change of a journey's file, on a thread of its own: refused for an
/// event that is no journey, a calendar only read, a meeting with others;
/// `change` gives the new text and what to say. Said with Undo.
fn journey_write(qt: &QtThread, shared: &Arc<Shared>, key: &str, change: impl FnOnce(&str, &[String], &TimeZone) -> Result<(String, String), String> + Send + 'static) {
    let (qt, shared, key) = (qt.clone(), shared.clone(), key.to_string());
    crate::spawn_named("journey-write", move || {
        let done = || -> Result<(), String> {
            let path = ours(&key).ok_or_else(|| tr().text("agenda-gone", None))?;
            if collection_of(&path).is_some_and(|c| c.read_only) {
                return Err(tr().text("agenda-read-only", None));
            }
            let text = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
            if sioul_core::anchors::parse(&text).is_none() {
                return Err(tr().text("leg-gone", None));
            }
            let own = agenda::own_addresses();
            if agenda::meeting_with_others(&text, &own) {
                return Err(tr().text("journey-meeting", None));
            }
            let (written, line) = change(&text, &own, &sioul_core::zone::current())?;
            if written == text {
                return Ok(());
            }
            let files = sioul_core::composed::Change { written: vec![(path, written)], ..sioul_core::composed::Change::default() }.write()?;
            crate::agents::say(&qt, &shared, sioul_core::agentwrites::Said { at: 0, line, files });
            Ok(())
        };
        match done() {
            Ok(()) => {
                crate::work::show_work(&qt, &shared);
                show_pim(&qt, &shared);
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// A journey's text with its way: refused for an event that is no journey and
/// for a meeting with others (`own`, the person's addresses).
fn journey_way_text(text: &str, way: sioul_core::anchors::Way, own: &[String]) -> Result<String, String> {
    if sioul_core::anchors::parse(text).is_none() {
        return Err(tr().text("leg-gone", None));
    }
    if agenda::meeting_with_others(text, own) {
        return Err(tr().text("journey-meeting", None));
    }
    sioul_core::anchors::with_way(text, Some(way)).ok_or_else(|| tr().text("leg-times", None))
}

/// Addresses to complete what is typed in an address field, as JSON.
pub(crate) fn completions(typed: &str) -> String {
    // Only the part after the last comma is being typed.
    let current = typed.rsplit([',', ';']).next().unwrap_or(typed);
    json(&contacts::completions(&contacts::all(), current, 6))
}

/// The guests the event form's "Invite…" field suggests for what is typed
/// (decision 7 of the event card): your address books' names and addresses,
/// then the people of Your people by their name, with their cards'
/// addresses; on this device, nothing asked of any network. At most 6.
pub(crate) fn guest_completions(typed: &str) -> String {
    let current = typed.rsplit([',', ';']).next().unwrap_or(typed).trim();
    let all = contacts::all();
    let mut found = contacts::completions(&all, current, 6);
    let folded = |t: &str| t.to_lowercase();
    if current.chars().count() >= 2 {
        let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
        for person in persons.persons.iter().filter(|p| folded(&p.name).split_whitespace().any(|w| w.starts_with(&folded(current))) || folded(&p.full_name).starts_with(&folded(current))) {
            // A guest's name is their full name, which every guest reads in the list of guests
            // and the server keeps; never the short name Your people know them by (N10).
            for card in all.iter().filter(|c| person.cards.contains(&c.uid)) {
                let name = guest_name(person, card);
                for email in &card.emails {
                    let line = if name.is_empty() { email.value.clone() } else { format!("{name} <{}>", email.value) };
                    if !found.iter().any(|f| f.to_lowercase().contains(&email.value.to_lowercase())) {
                        found.push(line);
                    }
                }
            }
        }
    }
    found.truncate(6);
    json(&found)
}

/// The name a guest from Your people is invited by: their full name, else
/// their card's, never the short name Your people know them by ("Maman"),
/// which every guest reads in the invitation's list of guests and the server
/// keeps (second review of the organizer's door, N10); "" for none.
fn guest_name(person: &sioul_core::persons::Person, card: &contacts::Contact) -> String {
    [person.full_name.trim(), card.name.trim()].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_string()
}

/// What saving the event form would tell anyone, said before it is asked
/// (decision 7 of the event card): `{"ask": "Saving sends an invitation
/// from your server to Anne, Bob."}`, its `ask` "" when nobody hears of it
/// (an event of no guest, a meeting with others you do not organize).
/// Nothing is written.
pub(crate) fn invite_said(key: &str, edit: &str, calendar: &str) -> String {
    let asked = || -> Result<String, String> {
        let given = serde_json::from_str::<serde_json::Value>(edit).map_err(|e| e.to_string())?;
        let guests: Option<Vec<sioul_core::organizer::Guest>> = given.get("guests").and_then(|g| serde_json::from_value(g.clone()).ok());
        let from: Option<String> = given.get("from").and_then(|f| f.as_str()).map(str::trim).filter(|f| !f.is_empty()).map(str::to_string);
        let edit: EventEdit = serde_json::from_value(given).map_err(|e| e.to_string())?;
        let zone = sioul_core::zone::current();
        let own = agenda::own_addresses();
        let (path, before, applied, collection) = match ours(key) {
            Some(path) => {
                let current = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
                if with_others(&current) && !agenda::organized_meeting_at(&path, &current, &own) {
                    return Ok(String::new());
                }
                let applied = agenda::apply(&current, &edit, &zone)?;
                let collection = collection_of(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
                (path, Some(current), applied, collection)
            }
            None => {
                let target = vdir::collections(Kind::Calendars)
                    .into_iter()
                    .find(|c| !c.read_only && c.takes("VEVENT") && format!("{}/{}", c.account, c.id) == calendar)
                    .or_else(agenda::default_calendar)
                    .ok_or_else(|| tr().text("dav-no-calendar", None))?;
                (agenda::new_path(&target), None, agenda::new_event(&edit, &zone)?, target)
            }
        };
        let by = crate::organized::organizer_address_from(before.as_deref(), Some(&collection), from.as_deref());
        let organizing = before.as_deref().is_some_and(|b| agenda::organized_meeting_at(&path, b, &own)) || guests.as_ref().is_some_and(|g| !crate::organized::cleaned(g, by.as_deref()).is_empty());
        if !organizing {
            return Ok(String::new());
        }
        Ok(crate::organized::plan_from(&path, before.as_deref(), &applied, guests.as_deref(), &collection, from.as_deref())?.asked())
    };
    match asked() {
        Ok(ask) => json(&serde_json::json!({ "ask": ask })),
        Err(error) => json(&serde_json::json!({ "ask": "", "error": error })),
    }
}

/// The contact with this address, by file; empty when there is none.
pub(crate) fn contact_for(address: &str) -> String {
    contacts::by_address(&contacts::all(), address).map(|c| c.key.clone()).unwrap_or_default()
}

/// A sender becomes a contact, in the first address book.
pub(crate) fn add_sender(qt: &QtThread, shared: &Arc<Shared>, name: &str, address: &str) -> Result<String, String> {
    let edit = ContactEdit {
        name: if name.trim().is_empty() { address.to_string() } else { name.trim().to_string() },
        emails: vec![contacts::Labeled { label: String::new(), value: address.trim().to_string() }],
        ..ContactEdit::default()
    };
    save_contact(qt, shared, "", &serde_json::to_string(&serde_json::json!({ "name": edit.name, "emails": edit.emails })).unwrap_or_default())
}

#[derive(serde::Serialize)]
struct InvitationView {
    /// "REQUEST": answer; "CANCEL": take it out; "PUBLISH": add; "REPLY": a
    /// guest's answer, said in `summary`.
    method: String,
    summary: String,
    /// "Thursday 8 October, 10:00 – 11:00"; on another clock, both
    /// ("Thursday 8 October, 10:00 – 11:00 here · 04:00 – 04:30 New York").
    when: String,
    location: String,
    organizer: String,
    /// Already in one of your calendars.
    known: bool,
    /// What the reader says under it, which leaves nothing to answer nor
    /// add: a later message cancelled or changed it (`superseded`), or the
    /// meeting an answer is about is no longer in your calendars; "" while
    /// it stands.
    note: String,
}

/// The invitation a message carries, as the reader shows it; empty when it
/// carries none. `shared` holds the last read's index of the messages by
/// their event's UID (`superseded`).
pub(crate) fn invitation(shared: &Shared, key: &str) -> String {
    let Some(path) = maildir::locate(Path::new(key)) else { return String::new() };
    let Some(text) = reading::calendar(&path) else { return String::new() };
    let zone = sioul_core::zone::current();
    let Some(asked) = agenda::invitation(&text, &zone) else { return String::new() };
    // An answer to the invitation to take a child's event (several agendas, part 3): its holder
    // line set from it, said in the reader, nothing to press.
    // Written only when the Porch would take it as coming from them (`children::replied`).
    if asked.method == "REPLY" {
        let Some(message) = crate::files::read(&path).ok().and_then(|raw| sioul_core::card::Card::from_bytes(&raw)) else { return String::new() };
        let config = load_config();
        let account = config.account_of(&path).map(|a| a.id.clone()).unwrap_or_default();
        let trusted = config.mail_sources().into_iter().find(|s| s.account.as_deref() == Some(account.as_str())).map(|s| s.trusted_ids).unwrap_or_default();
        // Else a guest's answer to a meeting you organize (decision 7 of the event card).
        if let Some(line) = crate::children::replied(&text, &message, &trusted, &config.own_domains()).or_else(|| crate::organized::replied(&text, &message, &trusted, &config.own_domains())) {
            return json(&InvitationView { method: asked.method, summary: line, when: String::new(), location: String::new(), organizer: String::new(), known: true, note: String::new() });
        }
        // Else said from the answer alone: who answered what, and whether the meeting is still here.
        let known = find_uid(&asked.uid).is_some();
        let note = if known { String::new() } else { tr().text("invite-replied-gone", None) };
        let summary = answer_said(&asked, &message);
        return json(&InvitationView { method: asked.method, summary, when: String::new(), location: String::new(), organizer: String::new(), known, note });
    }
    // Its own clock beside yours when it is another (`agenda::invitation_when`).
    let when = agenda::invitation_when(&text, &asked, &zone, tr());
    let note = if asked.method == "REQUEST" || asked.method == "PUBLISH" { crate::work::loaded_known(shared).map(|loaded| superseded(&loaded.mail, &path, &text, &asked.uid)).unwrap_or_default() } else { String::new() };
    let known = find_uid(&asked.uid).is_some();
    json(&InvitationView { method: asked.method, summary: asked.summary, when, location: asked.location, organizer: asked.organizer, known, note })
}

/// A guest's answer that no meeting here takes (`children::replied` and
/// `organized::replied` found none: the meeting deleted since, or not
/// yours), said from the answer itself, nothing written: "Anne may come to
/// “Planning”.", the name its line gives, else the message's sender's when
/// that is the address answering, else the address. One the message's
/// From does not match is said as unproven: anyone can write an answer in
/// another's name.
fn answer_said(asked: &agenda::Invitation, message: &sioul_core::card::Card) -> String {
    let title = if asked.summary.trim().is_empty() { tr().text("agenda-untitled", None) } else { asked.summary.clone() };
    let Some(guest) = asked.attendees.first() else { return title };
    let from = message.from_address.as_deref().map(str::trim).unwrap_or_default();
    let theirs = guest.address.eq_ignore_ascii_case(from);
    let who = [guest.name.trim(), if theirs { message.from_name.as_deref().unwrap_or_default().trim() } else { "" }].into_iter().find(|n| !n.is_empty()).unwrap_or(guest.address.as_str()).to_string();
    if !theirs {
        return say("invite-replied-unproven", &[("who", who), ("title", title)]);
    }
    let id = match guest.answer.as_str() {
        "accepted" => "invite-replied-yes",
        "declined" => "invite-replied-no",
        _ => "invite-replied-maybe",
    };
    say(id, &[("who", who), ("title", title)])
}

/// What a later message of an invitation's organizer did to it (RFC 5546
/// §2.1.5: the highest SEQUENCE is the meeting as it stands, a CANCEL ends
/// it), as the reader says it under the invitation, which then offers no
/// answer: "This meeting was cancelled on Thursday 10 December at 14:57."
/// or "This invitation changed on …: answer its newest message."; "" while
/// it stands. The messages are those of the event's UID in the last read's
/// index (`mailindex::invitations`), each one's calendar read; only a
/// message about the whole meeting counts (none of one time of a series),
/// and only one from the same organizer: a stranger who knows the UID
/// cancels nothing. A CANCEL counts from the same SEQUENCE, a REQUEST
/// from a higher one; the highest wins, the later of two equal ones.
fn superseded(mail: &sioul_core::mailindex::MailIndex, path: &Path, text: &str, uid: &str) -> String {
    let Some(this) = stamp_of(text).filter(|s| s.whole) else { return String::new() };
    if uid.is_empty() {
        return String::new();
    }
    let here = maildir::locate(path);
    let mut latest: Option<(i64, i64, bool)> = None;
    for other in mail.invitations(uid) {
        let Some(found) = maildir::locate(&other.path) else { continue };
        if Some(&found) == here.as_ref() {
            continue;
        }
        let Some(stamp) = reading::calendar(&found).and_then(|t| stamp_of(&t)) else { continue };
        if !stamp.whole || stamp.organizer.is_empty() || !stamp.organizer.eq_ignore_ascii_case(&this.organizer) {
            continue;
        }
        let cancel = stamp.method == "CANCEL";
        let later = if cancel { stamp.sequence >= this.sequence } else { stamp.method == "REQUEST" && stamp.sequence > this.sequence };
        if later && latest.is_none_or(|(sequence, date, _)| (stamp.sequence, other.date) > (sequence, date)) {
            latest = Some((stamp.sequence, other.date, cancel));
        }
    }
    let Some((_, date, cancel)) = latest else { return String::new() };
    let when = jiff::Timestamp::from_second(date).ok().map(|at| tr().date(&at.to_zoned(sioul_core::zone::current()), false)).unwrap_or_default();
    say(if cancel { "invite-cancelled-since" } else { "invite-changed-since" }, &[("when", when)])
}

/// An iTIP message's marks (RFC 5546 §2.1.4): its METHOD, and of its first
/// event the SEQUENCE (0 when it says none), the organizer's address, and
/// whether it is about the whole meeting (no RECURRENCE-ID).
struct Stamp {
    method: String,
    sequence: i64,
    organizer: String,
    whole: bool,
}

fn stamp_of(text: &str) -> Option<Stamp> {
    use sioul_core::lines;
    let all = lines::unfold(text);
    let method = all.iter().find(|l| lines::name(l) == "METHOD").map(|l| lines::value(l).trim().to_ascii_uppercase()).unwrap_or_default();
    let begin = all.iter().position(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VEVENT"))?;
    let end = all[begin..].iter().position(|l| lines::name(l) == "END" && lines::value(l).trim().eq_ignore_ascii_case("VEVENT")).map_or(all.len(), |e| begin + e);
    let event = &all[begin..end];
    let find = |name: &str| event.iter().find(|l| lines::name(l) == name).map(|l| lines::value(l).trim().to_string());
    Some(Stamp {
        method,
        sequence: find("SEQUENCE").and_then(|s| s.parse().ok()).unwrap_or(0),
        organizer: find("ORGANIZER").map(|o| o.trim_start_matches("mailto:").trim_start_matches("MAILTO:").to_ascii_lowercase()).unwrap_or_default(),
        whole: find("RECURRENCE-ID").is_none(),
    })
}

/// An event file's UID, its series' (the first one written).
fn uid_of(text: &str) -> Option<String> {
    sioul_core::lines::unfold(text).iter().find(|l| sioul_core::lines::name(l) == "UID").map(|l| sioul_core::lines::value(l).trim().to_string()).filter(|u| !u.is_empty())
}

/// An event marked busy or free from its card (`busy`: its TRANSP): one
/// changed time of a series (`rid`, its RECURRENCE-ID) that time alone
/// (review B7), else the event through the one writer of an event's form;
/// refused for a meeting with others, whose file is never written. What
/// went wrong, else "".
pub(crate) fn set_event_busy(qt: &QtThread, shared: &Arc<Shared>, key: &str, busy: bool, rid: &str) -> String {
    let saved = || -> Result<(), String> {
        let path = ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
        let text = crate::files::read_to_string(&path).map_err(|_| tr().text("agenda-gone", None))?;
        if let Some(changed) = busy_of_time(&text, busy, rid)? {
            vdir::write_item(&path, &changed)?;
            if let Some(calendar) = collection_of(&path) {
                nudge(shared, &calendar.account);
            }
            tell(qt, shared, tr().text("event-saved", None));
            crate::work::show_work(qt, shared);
            show_pim(qt, shared);
            return Ok(());
        }
        let mut edit = agenda::edit_of(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
        edit.busy = Some(busy);
        let json = serde_json::to_string(&edit).map_err(|e| e.to_string())?;
        save_event(qt, shared, key, &json, "")
    };
    saved().err().unwrap_or_default()
}

/// The text an event's file takes when its card marks one changed time busy
/// or free (`rid`), that time alone; none for the event as a whole, which
/// goes through the event's form; refused for a meeting with others.
fn busy_of_time(text: &str, busy: bool, rid: &str) -> Result<Option<String>, String> {
    if with_others(text) {
        return Err(tr().text("busy-with-others", None));
    }
    Ok(agenda::set_busy_of_time(text, rid, busy))
}

/// The form's fields of an event, yours about a meeting with others read
/// from your own file when it has it (`own_time`), else from the meeting's
/// lines an older Sioul wrote: what the form and the reminder chooser start
/// from. An event that is no meeting reads its own lines, whatever your own
/// file holds of it (its guests taken out elsewhere; review of part 4, later 4).
pub(crate) fn edit_with_own(path: &Path) -> Option<EventEdit> {
    let text = crate::files::read_to_string(path).ok()?;
    let mut edit = agenda::edit_of_text(&text, &sioul_core::zone::current())?;
    if let Some(own) = Some(&text).filter(|text| with_others(text)).and_then(|text| uid_of(text)).and_then(|uid| sioul_core::own_time::current().events.get(&uid).cloned()) {
        (edit.margins, edit.demands, edit.remind, edit.for_you) = (own.margins(), own.demands, own.remind, own.for_you);
    }
    Some(edit)
}

/// The message that brought a meeting's invitation, while it is in your
/// mail: its file, for the card's Answer… (the unified agenda, part 4); ""
/// when none is known. The newest of its organizer's messages whose calendar
/// names this event's UID, among those the last read knows (each folder's
/// index keeps that UID): the event's file is read, no message.
pub(crate) fn invitation_of(shared: &Shared, key: &str) -> String {
    let Some(path) = ours(key) else { return String::new() };
    let Ok(text) = crate::files::read_to_string(&path) else { return String::new() };
    if !with_others(&text) {
        return String::new();
    }
    let Some(uid) = uid_of(&text) else { return String::new() };
    let organizer = sioul_core::lines::unfold(&text).iter().find(|l| sioul_core::lines::name(l) == "ORGANIZER").map(|l| sioul_core::lines::value(l).trim().trim_start_matches("mailto:").trim_start_matches("MAILTO:").to_ascii_lowercase()).unwrap_or_default();
    let Some(loaded) = crate::work::loaded_known(shared) else { return String::new() };
    // By the event's UID, as each folder's index read it from the message's
    // calendar part once (`mailcache`): no message read here. The organizer's
    // own, the newest; of its copies, the one that ranks first.
    let mut theirs: Vec<&sioul_core::mailindex::MailRef> = loaded.mail.invitations(&uid).iter().filter(|m| !organizer.is_empty() && m.address == organizer).collect();
    theirs.sort_by_key(|m| std::cmp::Reverse(m.date));
    theirs.first().map(|m| m.path.display().to_string()).unwrap_or_default()
}

/// The event file with this UID, in any calendar.
pub(crate) fn find_uid(uid: &str) -> Option<PathBuf> {
    if uid.is_empty() {
        return None;
    }
    // A calendar you may write first: a twin in a subscribed copy (your own
    // agenda also read by its public address) is never the one an answer lands on.
    let mut calendars = vdir::collections(Kind::Calendars);
    calendars.sort_by_key(|c| (c.account == vdir::SUBSCRIBED, c.read_only));
    calendars.into_iter().flat_map(|c| c.items()).find(|path| {
        crate::files::read_to_string(path).ok().is_some_and(|text| sioul_core::lines::unfold(&text).iter().any(|l| sioul_core::lines::name(l) == "UID" && sioul_core::lines::value(l).trim() == uid))
    })
}

/// The copy of the event with this UID kept as a guest by another of your
/// addresses (`agenda::guest_copy_at`), in a calendar you may write first: what
/// an invitation from one of your addresses to another is answered into (TODO 5at).
fn find_guest_copy(uid: &str) -> Option<PathBuf> {
    if uid.is_empty() {
        return None;
    }
    let mut calendars = vdir::collections(Kind::Calendars);
    calendars.sort_by_key(|c| (c.account == vdir::SUBSCRIBED, c.read_only));
    calendars.into_iter().flat_map(|c| c.items()).find(|path| {
        crate::files::read_to_string(path).ok().is_some_and(|text| sioul_core::lines::unfold(&text).iter().any(|l| sioul_core::lines::name(l) == "UID" && sioul_core::lines::value(l).trim() == uid) && agenda::guest_copy_at(path, &text))
    })
}

/// Answers an invitation: "accepted", "tentative" or "declined". Accepted or
/// maybe, the event goes into your first calendar; then your answer goes to
/// the organizer, from the account the invitation came to. "add" only adds it
/// (an event published, not asked); "remove" takes a cancelled one out.
pub(crate) fn answer(qt: &QtThread, shared: &Arc<Shared>, key: &str, answer: &str) -> Result<(), String> {
    let path = maildir::locate(Path::new(key)).ok_or_else(|| tr().text("mail-message-gone", None))?;
    let text = reading::calendar(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
    let zone = sioul_core::zone::current();
    let asked = agenda::invitation(&text, &zone).ok_or_else(|| tr().text("agenda-gone", None))?;
    let known = find_uid(&asked.uid);
    // The address asked: the account's own, or another address of the same account the
    // invitation names (review of the care-invites branch, B2); the answer goes as it.
    let config = load_config();
    let account = config.account_of(&path).cloned();
    let here = account.as_ref().map(|a| agenda::account_addresses(&config, &a.id)).unwrap_or_default();
    let me = agenda::invited_as(&text, &here, account.as_ref().and_then(|a| a.address.as_deref()).unwrap_or_default());
    // From another of your addresses to this one (TODO 5at): an invitation to this address,
    // answered from it, never adopted as a meeting you organize.
    let yours_to_yours = agenda::from_your_other_address(&text, &me, &agenda::own_addresses());
    match answer {
        "remove" => {
            // Your answer to its cancellation: the one path that takes a meeting with
            // others out (`mail`), as its organizer asks it alone, and only what it
            // cancels (review of 36002ea, can-wait 5).
            // Sent from another of your addresses: only the copy kept as a guest is taken out,
            // never the meeting you organize, whose cancellation was your own act (TODO 5at).
            let known = if yours_to_yours { find_guest_copy(&asked.uid) } else { known };
            let Some(file) = known else { return Ok(()) };
            let there = crate::files::read_to_string(&file).map_err(|e| e.to_string())?;
            match agenda::cancellation(&there, &text, &agenda::own_for(&file, &there, &agenda::own_addresses())) {
                agenda::Cancellation::Refused => return Err(tr().text("invitation-cancel-refused", None)),
                agenda::Cancellation::Whole => {
                    let account = account_of(&file).unwrap_or_default();
                    mail::schedule_cancelled_removal(qt, shared, &account, file, text.clone(), tr().text("undo-event-deleted", None));
                }
                agenda::Cancellation::Changed(changed) => {
                    if vdir::calendar_read_only(&file) == Some(true) {
                        return Err(tr().text("agenda-read-only", None));
                    }
                    vdir::store_item(&file, &changed)?;
                    if let Some(account) = account_of(&file) {
                        nudge(shared, &account);
                    }
                    crate::work::show_work(qt, shared);
                    show_pim(qt, shared);
                }
            }
            return Ok(());
        }
        // An invitation naming you as the organizer of guests: added only when you sent it,
        // through the organizer's door, never stored as it came (review of 1e8551e, F6).
        "accepted" | "tentative" | "add" if !yours_to_yours && agenda::scheduled_for_you(&text, &agenda::own_addresses()) => {
            if known.is_some() {
                return Err(tr().text("invitation-update-refused", None));
            }
            let calendar = agenda::default_calendar().ok_or_else(|| tr().text("dav-no-calendar", None))?;
            let message = crate::files::read(&path).ok().and_then(|raw| sioul_core::card::Card::from_bytes(&raw)).ok_or_else(|| tr().text("mail-message-gone", None))?;
            let config = load_config();
            let account = config.account_of(&path).map(|a| a.id.clone()).unwrap_or_default();
            let trusted = config.mail_sources().into_iter().find(|s| s.account.as_deref() == Some(account.as_str())).map(|s| s.trusted_ids).unwrap_or_default();
            let target = agenda::new_path(&calendar);
            crate::organized::adopt(&target, &text, &message, &trusted)?;
            if let Some(account) = account_of(&target) {
                nudge(shared, &account);
            }
            tell(qt, shared, tr().text("invitation-add", None));
            crate::work::show_work(qt, shared);
            show_pim(qt, shared);
            return Ok(());
        }
        "accepted" | "tentative" | "add" => {
            // From another of your addresses, a new copy goes only into a calendar of the
            // address asked, where it reads as a guest's (`agenda::guest_calendar`): any
            // other would read it as a meeting you organize, and its server would invite
            // again (review of the care-invites branch, B1). None here: your answer alone.
            let calendar = if yours_to_yours { agenda::guest_calendar(&text, &me) } else { Some(agenda::default_calendar().ok_or_else(|| tr().text("dav-no-calendar", None))?) };
            let mut older = false;
            let mut alone = false;
            // From another of your addresses: into the copy kept as a guest, if any; never into the
            // meeting you organize, which reads this answer once it arrives (`organized::replied`),
            // nor a second copy beside it (TODO 5at).
            let organizer_copy = yours_to_yours && find_guest_copy(&asked.uid).is_none() && known.is_some();
            let known = if yours_to_yours { find_guest_copy(&asked.uid) } else { known };
            // Your answer made before anything is written: one that cannot be made writes nothing (can-wait 4).
            let reply = if answer == "add" { None } else { Some(agenda::reply(&text, &me, &answer.to_ascii_uppercase()).ok_or_else(|| tr().text("agenda-gone", None))?) };
            // A copy in a calendar you only read is never written: its server keeps it, and your answer goes all the same.
            if !organizer_copy && known.as_deref().is_none_or(|file| vdir::calendar_read_only(file) != Some(true)) {
                // Answered, your calendar keeps your answer on your own line: a device
                // answering it too can tell whether it said the same (`dav`, an item
                // the server holds already under its UID). The one path that writes a
                // meeting with others (`vdir::store_item`): how a guest speaks to its
                // organizer. Into a copy there already, only what the message carries
                // (one time of a series, say), your own lines kept, nothing for an
                // older version (`agenda::answered_into`).
                let partstat = if answer == "add" { String::new() } else { answer.to_ascii_uppercase() };
                let written = match &known {
                    Some(file) => {
                        let there = crate::files::read_to_string(file).map_err(|e| e.to_string())?;
                        match agenda::answered_into(&there, &text, &me, &partstat, &agenda::own_for(file, &there, &agenda::own_addresses())) {
                            agenda::Answered::Written(changed) => Some((file.clone(), changed)),
                            agenda::Answered::Same => None,
                            // Older than your copy (the organizer's SEQUENCE, then when its
                            // message was made): its times never written, your answer alone,
                            // and said so, never "it is in your calendar" (review of 36002ea's
                            // check, must-fix 6; the check of 1b6795e, M7, M8).
                            agenda::Answered::Older(answer_alone) => {
                                older = true;
                                answer_alone.map(|changed| (file.clone(), changed))
                            }
                            // Not from its organizer, or a meeting you organize: nothing written, no answer sent (its check, low 8).
                            agenda::Answered::Refused => return Err(tr().text("invitation-update-refused", None)),
                        }
                    }
                    None => match &calendar {
                        Some(calendar) => Some((agenda::new_path(calendar), if answer == "add" { agenda::stored(&text) } else { agenda::stored_answered(&text, &me, &partstat) })),
                        None => {
                            alone = true;
                            None
                        }
                    },
                };
                if let Some((target, kept)) = written {
                    vdir::store_item(&target, &kept)?;
                    if let Some(account) = account_of(&target) {
                        nudge(shared, &account);
                    }
                }
            }
            if let Some(ics) = reply {
                send_answer(qt, shared, &path, &me, &ics, &asked, answer)?;
            }
            if alone {
                tell(qt, shared, tr().text(if answer == "add" { "invitation-added-elsewhere" } else { "invitation-sent-alone" }, None));
                show_pim(qt, shared);
                return Ok(());
            }
            if older {
                tell(qt, shared, tr().text(if answer == "add" { "invitation-older-added" } else { "invitation-older" }, None));
                show_pim(qt, shared);
                return Ok(());
            }
        }
        _ => send_answer(qt, shared, &path, &me, &agenda::reply(&text, &me, &answer.to_ascii_uppercase()).ok_or_else(|| tr().text("agenda-gone", None))?, &asked, answer)?,
    }
    tell(qt, shared, tr().text(&format!("invitation-{answer}"), None));
    // Accepted or added, it takes its time in the plan at once, not after the
    // sync; its re-plan due before the agenda's job starts.
    crate::work::show_work(qt, shared);
    show_pim(qt, shared);
    Ok(())
}

/// The REPLY (`ics`, made by `agenda::reply`) to the organizer, through the account the invitation came to.
/// Sent from the account the invitation came to, as `me`, the address it
/// asked (`agenda::invited_as`): the account's own address, or another the
/// account is known by, so that its organizer reads the answer as that
/// guest's (`organized::replied` asks its From to be the guest's).
fn send_answer(qt: &QtThread, shared: &Arc<Shared>, message: &Path, me: &str, ics: &str, asked: &agenda::Invitation, answer: &str) -> Result<(), String> {
    let config = load_config();
    let account = config.account_of(message).cloned().ok_or_else(|| tr().text("mail-no-account", None))?;
    let me = if agenda::account_addresses(&config, &account.id).contains(&me.trim().to_lowercase()) { me.trim().to_string() } else { account.address.clone().unwrap_or_default() };
    let name = sioul_core::persons::from_name(account.name.as_deref(), &sioul_core::persons::here());
    let sentence = say(&format!("invitation-sentence-{answer}"), &[("name", if name.is_empty() { me.clone() } else { name.clone() }), ("summary", asked.summary.clone())]);
    let subject = say(&format!("invitation-subject-{answer}"), &[("summary", asked.summary.clone())]);
    let outgoing = sioul_core::compose::invitation_answer((&name, &me), &asked.organizer_address, &subject, &sentence, ics, sioul_core::zone::now().timestamp().as_second())?;
    let password = secret::password(&account).map_err(|e| e.sentence(tr(), &account.id))?;
    let mut moved = None;
    let sent = sioul_sync::send::send_built(&config_path(), &account, &password, &outgoing, &mut moved);
    // A sending server moved on the way: said once, whatever became of the answer.
    if let Some(moved) = &moved {
        tell(qt, shared, moved.sentence(tr(), &account.id));
    }
    match sent {
        Ok(()) | Err(SyncError::NotFiled(_)) => Ok(()),
        Err(e) => Err(e.sentence(tr(), &account.id)),
    }
}

/// Adds a Google account, or signs one in again (`again`: its id): Google's
/// page opens in your browser, Sioul waits for its answer here (Cancel stops
/// the wait), finds the calendars and contacts, and syncs them. On a thread.
pub(crate) fn add_google_account(qt: &QtThread, shared: &Arc<Shared>, address: String, client_id: String, client_secret: String, again: Option<String>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    shared.oauth_stop.store(false, Ordering::Relaxed);
    crate::spawn_named("pim", move || {
        let config = load_config();
        let address = address.trim().to_ascii_lowercase();
        // Signed in again: the client kept with its grant. The keyring not
        // answering: said, nothing signed in with another client meanwhile.
        let kept = match again.as_ref().map(|_| google::grant(&address)).transpose() {
            Ok(kept) => kept.flatten(),
            Err(e) => {
                let line = e.sentence(tr(), &address);
                let _ = qt.queue(move |mut sioul| {
                    sioul.as_mut().set_form_busy(false);
                    sioul.as_mut().set_form_error(QString::from(&line));
                });
                return;
            }
        };
        // The key kept (signing in again), else the one given, else Sioul's own when the build has one.
        let (client_id, client_secret) = match (&kept, google::built_in()) {
            (Some(grant), _) if client_id.trim().is_empty() => (grant.client_id.clone(), grant.client_secret.clone()),
            (_, Some((id, secret))) if client_id.trim().is_empty() => (id.to_string(), secret.to_string()),
            _ => (client_id, client_secret),
        };
        let id = again.clone().unwrap_or_else(|| {
            let base = config::slug("google");
            // Those switched off keep their id too.
            std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(|id| config.every_account().all(|a| &a.id != id)).unwrap_or(base)
        });
        let outcome = google::begin(&client_id, &address)
            .and_then(|sign_in| {
                let url = sign_in.url.clone();
                let _ = qt.queue(move |mut sioul| sioul.as_mut().open_url(QString::from(&url)));
                google::finish(sign_in, &client_id, &client_secret, &address, &shared.oauth_stop)
            })
            .and_then(|_| dav::test_google(&address))
            .map_err(|e| google_sentence(&e, &id))
            .and_then(|homes: Homes| {
                if again.is_none() {
                    let mut account = Account::dav(&id, &address, "apidata.googleusercontent.com", None, Some(&address));
                    account.auth = Some("google".into());
                    config::add_dav_account(&config_path(), &account)?;
                }
                homes.save(&id).map_err(|e| e.sentence(tr(), &id))?;
                load_config().account(&id).cloned().ok_or_else(|| say("account-unknown", &[("id", id.clone())]))
            });
        let added = outcome.as_ref().ok().map(|a| say("dav-added", &[("id", a.id.clone())]));
        if let Ok(account) = outcome.as_ref() {
            stop_dav_watcher(&shared, &account.id);
            start_dav_watcher(&qt, &shared, account.clone());
        }
        let error = outcome.err();
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_form_busy(false);
            match (added, error) {
                (Some(line), _) => {
                    sioul.as_mut().set_status(QString::from(&line));
                    sioul.as_mut().account_added();
                }
                (None, Some(e)) => sioul.as_mut().set_form_error(QString::from(&e)),
                (None, None) => {}
            }
        });
        show(&qt, &shared);
    });
}

/// What went wrong while signing in with Google, in your language (its mail's sign-in too, gmail.rs).
pub(crate) fn google_sentence(error: &SyncError, id: &str) -> String {
    match error {
        SyncError::Message(m) if m.starts_with("google-") => {
            let (key, other) = m.split_once(':').unwrap_or((m.as_str(), ""));
            say(key, &[("address", other.to_string())])
        }
        e => e.sentence(tr(), id),
    }
}

/// Adds a contacts-and-calendars account: finds where they are, tests the
/// password, keeps it in the keyring, and starts syncing. On a thread.
pub(crate) fn add_account(qt: &QtThread, shared: &Arc<Shared>, address: String, url: String, login: String, password: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("pim", move || {
        let config = load_config();
        let address = address.trim().to_ascii_lowercase();
        let login = if login.trim().is_empty() { address.clone() } else { login.trim().to_string() };
        let mail_host = config.accounts.iter().find(|a| a.address.as_deref() == Some(address.as_str())).and_then(|a| a.host.clone());
        let given = Some(url.trim()).filter(|u| !u.is_empty());
        let label = address.rsplit('@').next().unwrap_or("dav").split('.').next().unwrap_or("dav");
        let base = config::slug(&format!("{label}-agenda"));
        let id = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(|id| config.every_account().all(|a| &a.id != id)).unwrap_or(base);
        let outcome = dav::test(&address, &login, &password, given, mail_host.as_deref()).map_err(|e| e.sentence(tr(), &id)).and_then(|homes: Homes| {
            let found = homes.calendars.clone().or(homes.contacts.clone()).unwrap_or_default();
            let host = found.split_once("://").map_or(found.as_str(), |(_, r)| r).split(['/', ':']).next().unwrap_or("").to_string();
            let account = Account::dav(&id, &address, &host, Some(&found), Some(&login));
            secret::save(&account, &password).map_err(|e| e.sentence(tr(), &id))?;
            config::add_dav_account(&config_path(), &account)?;
            homes.save(&id).map_err(|e| e.sentence(tr(), &id))?;
            Ok(account)
        });
        let added = outcome.as_ref().ok().map(|a| say("dav-added", &[("id", a.id.clone())]));
        if let Ok(account) = outcome.as_ref() {
            start_dav_watcher(&qt, &shared, account.clone());
        }
        let error = outcome.err();
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_form_busy(false);
            match (added, error) {
                (Some(line), _) => {
                    sioul.as_mut().set_status(QString::from(&line));
                    sioul.as_mut().account_added();
                }
                (None, Some(e)) => sioul.as_mut().set_form_error(QString::from(&e)),
                (None, None) => {}
            }
        });
        show(&qt, &shared);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A calendar or contacts account whose sync goes through again after a problem sends the
    /// accounts' view at once, as a mail account's does: the warm dot and the card's line do
    /// not wait for the next views making (review 47, R47-5).
    #[test]
    fn a_calendar_account_gone_through_again_is_shown_at_once() {
        assert!(card_moved(Some((true, true)), (false, false)), "a refusal, then through");
        assert!(card_moved(Some((true, false)), (false, false)), "offline, then through");
        assert!(card_moved(Some((true, true)), (true, false)), "a refusal, then one calendar failed: the dot goes");
        assert!(card_moved(Some((false, false)), (true, false)), "through, then one calendar failed with nothing new: its card says so at once (R48-5)");
        assert!(card_moved(Some((true, false)), (true, true)), "offline, then refused: the dot comes");
        assert!(!card_moved(Some((false, false)), (false, false)), "through, through: nothing to send");
        assert!(!card_moved(Some((true, true)), (true, true)), "the same problem");
        assert!(card_moved(None, (false, false)), "its first sync: sent, one JSON (R48-5)");
        let source = include_str!("pim.rs");
        let dav = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let kept = dav.find("before = statuses.get(&account.id).map(|&(_, problem, lasting)| (problem, lasting));").expect("the line before read");
        assert!(kept < dav.find("statuses.insert(account.id.clone(), (line.clone(), problem, lasting))").unwrap(), "read before it is replaced");
        assert!(dav.contains("let moved = card_moved(before, (problem, lasting));"));
        let sent = dav.split("} else if moved {").nth(1).expect("sent when nothing else made the views").split("\n    }\n").next().unwrap();
        assert!(sent.contains("crate::backend::accounts_view(shared)") && sent.contains("set_accounts(QString::from(&accounts))"), "the accounts' view sent");
    }

    /// The key and the sentence of a status line's answer (`unreadable_answer`), checked to be
    /// the answer for `status`.
    fn answered(answer: &str, status: &str) -> (String, String) {
        let answer: serde_json::Value = serde_json::from_str(answer).unwrap_or_else(|e| panic!("{answer}: {e}"));
        assert_eq!(answer["of"], status, "the answer names the line it answers");
        (answer["key"].as_str().unwrap().to_string(), answer["line"].as_str().unwrap().to_string())
    }

    /// Review 42 (I/O off the window's thread): while a refusal's answer is composed, the line
    /// holds an answer with no sentence and no key, so that neither the English error nor the
    /// button shows; any other line, nothing to compose.
    #[test]
    fn a_refusal_waits_for_its_answer_with_no_sentence() {
        let refused = "/somewhere/links.toml does not read (cut short): nothing was written, so that nothing it holds is lost. Mend or move the file, and try again.";
        assert!(sioul_core::filelock::is_not_written(refused), "the writers' own form");
        assert_eq!(answered(&unreadable_waiting(refused), refused), (String::new(), String::new()));
        assert_eq!(unreadable_waiting("Saved."), "");
        assert_eq!(unreadable_waiting(""), "");
        let (key, _) = answered(&unreadable_answer_in(refused, &|_| true), refused);
        assert_eq!(key, "file-unreadable-kept");
        let (key, line) = answered(&unreadable_answer_in(refused, &|_| false), refused);
        assert_eq!(key, "file-unreadable");
        assert!(line.contains("links.toml"), "{line}");
    }

    /// Review 40 R40-3: a writer's refusal of a file that does not read is said in the window's
    /// words, never the English error, and « Set it aside » moves the file aside whole, after
    /// which the write goes through; any other line says nothing here.
    #[test]
    fn a_refused_file_is_said_in_words_and_set_aside() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let links = dir.join("links.toml");
        std::fs::write(&links, "[[[ cut short").unwrap();
        let refused = sioul_core::links::LocalLinks::default().save(&links).unwrap_err();
        let mut args = sioul_core::i18n::args();
        args.set("file", "links.toml".to_string());
        let (key, line) = answered(&unreadable_answer(&refused), &refused);
        assert_eq!(key, "file-unreadable", "a file the sharing does not carry: « Set it aside »");
        assert_eq!(line, tr().text("file-unreadable", Some(&args)));
        assert!(!line.contains("Mend"), "never the English error");
        assert_eq!(unreadable_answer("Saved."), "");
        let said = set_aside_unreadable(&refused);
        assert!(!links.exists(), "{said}");
        assert!(said.contains("links.toml.broken-"), "{said}");
        assert!(sioul_core::links::LocalLinks::default().save(&links).is_ok(), "then written new");
        // Pressed again once it reads: said in the window's words (review 41 R41-4).
        assert_eq!(set_aside_unreadable(&refused), tr().text("file-set-aside-reads", Some(&args)));
        assert!(!set_aside_unreadable(&refused).contains("it reads again"), "never the English reason");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 41 R41-1: « Set it aside » is never offered for a file the sharing carries; its
    /// refusal says the file is kept as it is, and pressed anyway it moves nothing. Sioul's own
    /// memories that do not travel keep the button. In a home of its own, with the stores the
    /// sharing reads there: a broken file at the stand-in home's own places was read by the
    /// tests running beside it (CI of 25 December 2026: a persons' card said empty).
    #[test]
    fn a_file_the_sharing_carries_is_never_set_aside() {
        sioul_core::config::stand_ins_only();
        let home = std::env::temp_dir().join(format!("sioul-carried-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let roots = sioul_sync::share::Roots { config: home.join("config"), data: home.join("data"), state: home.join("state") };
        let cache = home.join("cache");
        let stores = sioul_sync::share::stores_of(&sioul_core::config::Config::default(), &roots, &|_| true);
        let carried = |path: &Path| crate::share::carried_by(&stores, path);
        let own = [roots.config.clone(), roots.data.clone(), roots.state.clone(), cache.clone()];
        let (config, data, state) = (&roots.config, &roots.data, &roots.state);
        let refusal = |path: &Path| sioul_core::filelock::writable_over::<toml::Table>(path, sioul_core::filelock::Form::Toml).unwrap_err();
        let kinds = [
            data.join("links.toml"),
            data.join(sioul_core::own_time::FILE),
            data.join(sioul_core::meeting_lines::FILE),
            data.join(sioul_core::ways::FILE),
            config.join(sioul_core::everywhere::PEOPLE_FILE),
            state.join(sioul_core::everywhere::SWITCH_FILE),
            state.join(sioul_core::duplicates::NOT_THE_SAME_FILE),
            state.join(sioul_core::unsubscribe::RECORD_FILE),
            state.join(sioul_core::overlaps::SET_ASIDE_FILE),
            // Your contacts' places, shared with the settings since 29 December 2026.
            state.join(sioul_core::places::FILE),
            // Where the person is now, in the time part.
            state.join(sioul_core::whereabouts::FILE),
            data.join("invoices").join("series").join("this-device.toml"),
            data.join("health-days.toml"),
        ];
        for path in &kinds {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "[[[ cut short").unwrap();
            let refused = refusal(path);
            let mut args = sioul_core::i18n::args();
            args.set("file", path.file_name().unwrap().to_string_lossy().to_string());
            assert!(carried(path), "{}: the sharing carries it", path.display());
            let said = tr().text("file-unreadable-kept", Some(&args));
            assert_eq!(answered(&unreadable_answer_in(&refused, &carried), &refused), ("file-unreadable-kept".to_string(), said), "{}: its sentence, no button", path.display());
            assert_eq!(set_aside_unreadable_in(&refused, &own, &carried), tr().text("file-unreadable-kept", Some(&args)), "{}", path.display());
            assert_eq!(std::fs::read_to_string(path).unwrap(), "[[[ cut short", "{}: kept as it is", path.display());
        }
        // The places' copy from before they travelled, still in the cache folder, is Sioul's own memory.
        for path in [state.join("holder-questions.toml"), cache.join(sioul_core::places::FILE)] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "[[[ cut short").unwrap();
            let refused = refusal(&path);
            let mut args = sioul_core::i18n::args();
            args.set("file", path.file_name().unwrap().to_string_lossy().to_string());
            assert!(!carried(&path), "{}: Sioul's own memory", path.display());
            let said = tr().text("file-unreadable", Some(&args));
            assert_eq!(answered(&unreadable_answer_in(&refused, &carried), &refused), ("file-unreadable".to_string(), said), "{}: the button", path.display());
            let said = set_aside_unreadable_in(&refused, &own, &carried);
            assert!(!path.exists(), "{said}");
            assert!(said.contains(&format!("{}.broken-", path.file_name().unwrap().to_string_lossy())), "{said}");
        }
        // The device's own stores answer the same, read alone: nothing written at its places.
        assert!(crate::share::travels(&sioul_core::config::data_dir().join("links.toml")), "the ties travel here too");
        assert!(!crate::share::travels(&sioul_core::config::state_dir().join("holder-questions.toml")), "a memory stays here too");
        let _ = std::fs::remove_dir_all(&home);
    }

    /// « Inviter… » hands a new event's held ties to the form as links: a project's becomes its
    /// projects, a client's is given back to be tied apart, the others stay (review 9 R9-10).
    #[test]
    fn a_form_s_project_and_client_links_are_never_link_lines() {
        let (edit, clients) = form_ties_split(r#"{"title":"Repas","links":["sioul:project/p1","sioul:client/c1",{"uri":"mid:a@example.org","label":"Devis"}],"projects":["p0"]}"#);
        let form: serde_json::Value = serde_json::from_str(&edit).unwrap();
        assert_eq!(form["projects"], serde_json::json!(["p0", "p1"]));
        assert_eq!(form["links"], serde_json::json!([{ "uri": "mid:a@example.org", "label": "Devis" }]));
        assert_eq!(clients, ["sioul:client/c1"]);
        let plain = r#"{"title":"Repas","links":["mid:a@example.org"]}"#;
        assert_eq!(form_ties_split(plain), (plain.to_string(), Vec::new()), "nothing to sort: unchanged");
        assert_eq!(form_ties_split("{").0, "{", "unreadable: unchanged");
    }

    /// A calendar whose own sync did not go through is said of itself alone,
    /// with its reason; an address book is no agenda's row; an account whose
    /// sync did not go through at all is said of every row; a wait its
    /// server asked for, and a sync that went through, say nothing (a
    /// real account, 10 December 2026).
    #[test]
    fn a_calendar_that_failed_is_said_of_itself_alone() {
        let refused = SyncError::Said(sioul_sync::said::NOT_TAKEN, "Laundry (PUT https://cloud.example.org/cal/plan/x.ics: 500)".into());
        let report = dav::Report { failed: vec![(Kind::Calendars, "plan".into(), refused.clone()), (Kind::Contacts, "book".into(), SyncError::Server("REPORT: 500".into()))], problems: vec![refused], ..dav::Report::default() };
        let Some(crate::busytime::DavSaid::Collections(each)) = dav_said(&Ok(report), "me@cloud.example.org") else { panic!("the calendar named") };
        assert_eq!(each.keys().collect::<Vec<_>>(), ["plan"], "an address book is no agenda's row");
        assert!(each["plan"].contains("Laundry") && each["plan"].contains("me@cloud.example.org") && !each["plan"].contains("sync-said"), "{}", each["plan"]);
        assert_eq!(dav_said(&Ok(dav::Report::default()), "me"), None);
        assert!(matches!(dav_said(&Err(SyncError::Login("refused".into())), "me"), Some(crate::busytime::DavSaid::Account(_))));
        assert_eq!(dav_said(&Err(SyncError::Wait { host: "cloud.example.org".into(), until: 0, status: 0 }), "me"), None);
    }

    /// One calendar answering 401 while the account's homes took the password
    /// (`dav::tests::a_lasting_error_on_one_calendar_keeps_the_others`) asks
    /// for no password, and a sync that went through so ends a refusal; the
    /// account's own refusal asks for one (the review of 9 December 2026: the
    /// branch first marked the account at every round, for good).
    #[test]
    fn a_calendar_s_401_asks_for_no_password_but_the_account_s_own_refusal_does() {
        let mut wanted = std::collections::BTreeSet::new();
        let refused = SyncError::Login("PROPFIND https://dav.example.org/calendars/jane/: 401".into());
        crate::backend::note_wanted(&mut wanted, "home", refusal(&Err(refused.clone())));
        assert!(wanted.contains("home"), "the homes refused: the password is wanted");
        let one_calendar = Ok(dav::Report { problems: vec![SyncError::Login("REPORT https://dav.example.org/cal/b/: 401".into())], ..Default::default() });
        assert!(refusal(&one_calendar).is_none());
        crate::backend::note_wanted(&mut wanted, "home", refusal(&one_calendar));
        assert!(!wanted.contains("home"), "the round went through: no password asked, the refusal ended");
        crate::backend::note_wanted(&mut wanted, "home", refusal(&one_calendar));
        assert!(!wanted.contains("home"), "and never asked again by that calendar");
    }

    /// The lists asked again at most once in five minutes, however often a page shows.
    #[test]
    fn lists_are_asked_again_at_most_every_five_minutes() {
        let now = std::time::Instant::now();
        assert!(refresh_due(None, now), "never yet");
        assert!(!refresh_due(Some(now), now + Duration::from_secs(60)));
        assert!(refresh_due(Some(now), now + Duration::from_secs(5 * 60)));
    }

    /// The card's Busy (review T2, B7): one changed time of a series takes the
    /// mark alone; the event as a whole goes through its form; a meeting with
    /// others is refused, its file never written.
    #[test]
    fn the_card_s_busy_writes_what_it_names() {
        let series = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly\r\nDTSTART:20991102T090000Z\r\nDTEND:20991102T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Choir\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:weekly\r\nRECURRENCE-ID:20991109T090000Z\r\nDTSTART:20991109T110000Z\r\nDTEND:20991109T120000Z\r\nSUMMARY:Choir\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let changed = busy_of_time(series, false, "20991109T090000Z").unwrap().unwrap();
        assert_eq!(changed.matches("TRANSP:TRANSPARENT").count(), 1, "{changed}");
        assert!(busy_of_time(series, false, "").unwrap().is_none(), "the series: through its form");
        let meeting = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:board\r\nDTSTART:20991104T130000Z\r\nDTEND:20991104T140000Z\r\nSUMMARY:Board\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:someone@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert!(busy_of_time(meeting, true, "").is_err(), "a meeting with others: never written");
    }

    /// An event's « Corvée ou soin de soi » said on its card (card-unity step 7): written in
    /// your own file alone, the event's file untouched; said again, nothing written; Undo puts
    /// the word back and keeps what was said of the event since (its domain); a repeating
    /// event's for one of its times, refused without it, and its Undo leaves no entry where
    /// nothing else was said.
    #[test]
    fn an_event_s_meaning_is_written_in_your_own_file_with_its_undo() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "meaning-said", None, &["VEVENT"]).unwrap();
        let one = calendar.dir.join("meaning-said-one.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meaning-said-one\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T130000Z\r\nDTEND:20991029T133000Z\r\nSUMMARY:Laundry\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        vdir::write_item(&one, text).unwrap();
        let weekly = calendar.dir.join("meaning-said-weekly.ics");
        vdir::write_item(&weekly, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meaning-said-weekly\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991102T090000Z\r\nDTEND:20991102T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Choir\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let own = sioul_core::config::data_dir().join("meaning-said-own.toml");
        let _ = std::fs::remove_file(&own);
        let entry = |uid: &str| sioul_core::own_time::load(&own).events.get(uid).cloned();
        let key = one.display().to_string();
        let back = meaning_written(&own, &key, "care", "").unwrap().expect("written");
        assert_eq!(entry("meaning-said-one").map(|e| e.meaning), Some("care".to_string()));
        assert_eq!(std::fs::read_to_string(&one).unwrap(), text, "the event's file untouched");
        assert!(meaning_written(&own, &key, "care", "").unwrap().is_none(), "said already: nothing written");
        // Its domain said since: Undo puts the word back and keeps the domain.
        let mut since = entry("meaning-said-one").unwrap();
        since.area = "work".into();
        sioul_core::own_time::set(&own, "meaning-said-one", Some(since)).unwrap();
        assert!(back.put_back(&own).unwrap());
        let undone = entry("meaning-said-one").unwrap();
        assert_eq!((undone.meaning.as_str(), undone.area.as_str()), ("", "work"), "the word back, the domain kept");
        assert!(meaning_written(&own, "/elsewhere/meaning.ics", "care", "").is_err(), "a file outside the agendas: refused");
        // A repeating event: for one time, by its rid; refused without it.
        let weekly_key = weekly.display().to_string();
        assert!(meaning_written(&own, &weekly_key, "chore", "").is_err(), "a repeating event's word for one of its times");
        assert!(entry("meaning-said-weekly").is_none(), "refused before writing");
        let back = meaning_written(&own, &weekly_key, "chore", "20991102T090000Z").unwrap().unwrap();
        let said = entry("meaning-said-weekly").unwrap();
        assert_eq!(said.meaning_for(true, "20991102T090000Z"), "chore");
        assert_eq!((said.meaning.as_str(), said.meaning_for(true, "20991109T090000Z")), ("", ""), "the next time unsaid");
        // Another time said since: Undo of the first keeps it (review 38 R38-5).
        let second = meaning_written(&own, &weekly_key, "care", "20991109T090000Z").unwrap().unwrap();
        assert!(back.put_back(&own).unwrap());
        let kept = entry("meaning-said-weekly").unwrap();
        assert_eq!((kept.meaning_for(true, "20991102T090000Z"), kept.meaning_for(true, "20991109T090000Z")), ("", "care"));
        assert!(second.put_back(&own).unwrap());
        assert!(entry("meaning-said-weekly").is_none(), "Undo: no entry left where nothing else was said");
        // One time of a series alone (RECURRENCE-ID, no rule): it repeats, as the agenda reads it (R38-4).
        let moved = calendar.dir.join("meaning-said-moved.ics");
        vdir::write_item(&moved, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meaning-said-moved\r\nDTSTAMP:20991020T100000Z\r\nRECURRENCE-ID:20991102T090000Z\r\nDTSTART:20991102T110000Z\r\nDTEND:20991102T120000Z\r\nSUMMARY:Choir\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        assert!(meaning_written(&own, &moved.display().to_string(), "care", "").is_err(), "one time of a series: said for its time");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&own);
    }

    /// An appointment and a bus 25 minutes before it, on 29 October 2099 (UTC).
    fn doctor_and_bus(name: &str) -> (Collection, PathBuf, PathBuf) {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, name, None, &["VEVENT"]).unwrap();
        let doctor = calendar.dir.join(format!("{name}-doctor.ics"));
        vdir::write_item(&doctor, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{name}-doctor\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T130000Z\r\nDTEND:20991029T133000Z\r\nSUMMARY:Doctor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
        let bus = calendar.dir.join(format!("{name}-bus.ics"));
        vdir::write_item(&bus, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{name}-bus\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T121000Z\r\nDTEND:20991029T123500Z\r\nSUMMARY:Bus 24\r\nRELATED-TO;RELTYPE=PARENT:{name}-doctor\r\nX-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS=20991029T130000Z:BEFORE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
        (calendar, doctor, bus)
    }

    /// A leg made in the calendar for new events, the appointment's own not
    /// taking it, says where it went; one made beside its appointment says
    /// nothing more (review of ab7daa4, later 7).
    #[test]
    fn a_leg_made_elsewhere_says_where() {
        let (own, _, _) = doctor_and_bus("legs-elsewhere");
        let (other, _, _) = doctor_and_bus("legs-elsewhere-new");
        let beside = leg_made_line(sioul_core::anchors::Side::Before, "Bus 24", "Doctor", Some(&own), &own);
        assert_eq!(beside, say("leg-made", &[("leg", "Bus 24".into()), ("appointment", "Doctor".into())]));
        let label = other.label(&load_config(), tr());
        let elsewhere = leg_made_line(sioul_core::anchors::Side::After, "Walk home", "Doctor", Some(&own), &other);
        assert!(elsewhere.starts_with(&say("leg-made-after", &[("leg", "Walk home".into()), ("appointment", "Doctor".into())])));
        assert!(elsewhere.ends_with(&say("leg-elsewhere", &[("calendar", label.clone())])), "said where: {elsewhere}");
        assert!(leg_made_line(sioul_core::anchors::Side::Before, "Bus 24", "Doctor", None, &other).contains(&label));
    }

    /// A leg made since the last read (seconds before a delete) goes with its
    /// appointment: the calendars legs go to are read for the files changed
    /// since, never the stores (review of 4d7bab4, later 5).
    #[test]
    fn a_leg_made_just_before_a_delete_goes_with_its_appointment() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-late");
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let walk = calendar.dir.join("legs-late-walk.ics");
        vdir::write_item(&walk, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-late-walk\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T133000Z\r\nDTEND:20991029T135000Z\r\nSUMMARY:Walk home\r\nRELATED-TO;RELTYPE=PARENT:legs-late-doctor\r\nX-SIOUL-ANCHOR;GAP=PT0M;WAS=20991029T133000Z:AFTER\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let legs = legs_to_come(&shared, &doctor, &TimeZone::system());
        assert!(legs.contains(&bus) && legs.contains(&walk), "the leg read before, and the one made since: {legs:?}");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A file changed since the last read is taken as it is now, leg or not
    /// (review of 468a123, §3.3): a leg untied since is no leg of its
    /// appointment any more, so a delete leaves it.
    #[test]
    fn a_leg_untied_since_the_read_is_no_leg_any_more() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-fresh");
        let zone = TimeZone::system();
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let untied = std::fs::read_to_string(&bus).unwrap().replace("RELATED-TO;RELTYPE=PARENT:legs-fresh-doctor\r\n", "").replace("X-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS=20991029T130000Z:BEFORE\r\n", "");
        vdir::write_item(&bus, &untied).unwrap();
        assert!(legs_to_come(&shared, &doctor, &zone).is_empty(), "untied since the read: no leg of it");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An appointment made since the last read is found (review of 468a123,
    /// §3.3): its leg dragged by hand takes its anchor again.
    #[test]
    fn an_appointment_made_since_the_read_anchors_its_leg_dragged() {
        let (calendar, _, _) = doctor_and_bus("legs-made-since");
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let dentist = calendar.dir.join("legs-made-since-dentist.ics");
        vdir::write_item(&dentist, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-made-since-dentist\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991030T090000Z\r\nDTEND:20991030T093000Z\r\nSUMMARY:Dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let walk = calendar.dir.join("legs-made-since-walk.ics");
        vdir::write_item(&walk, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-made-since-walk\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991030T084000Z\r\nDTEND:20991030T085000Z\r\nSUMMARY:Walk\r\nRELATED-TO;RELTYPE=PARENT:legs-made-since-dentist\r\nX-SIOUL-ANCHOR;GAP=PT10M;WAS=20991030T090000Z:BEFORE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let at = |h: i8, m: i8| jiff::civil::date(2099, 10, 30).at(h, m, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        move_written(&shared, &walk.display().to_string(), at(8, 40), at(8, 30), at(8, 40), false).unwrap().unwrap();
        let anchor = sioul_core::anchors::parse(&std::fs::read_to_string(&walk).unwrap()).unwrap();
        assert_eq!(anchor.gap, 20 * 60, "its distance taken again from the appointment made since the read");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A folder unchanged since the read is not listed (review of 468a123,
    /// §3.4): every writer renames an item into its folder, so a file changed
    /// in place, which no writer does, is not seen until the next read; one
    /// put in as writers do is.
    #[test]
    fn a_folder_unchanged_since_the_read_is_not_listed() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-folder");
        let zone = TimeZone::system();
        // The read comes seconds after the last write, past the margin for coarse clocks.
        std::thread::sleep(Duration::from_secs(3));
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let untied = std::fs::read_to_string(&bus).unwrap().replace("X-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS=20991029T130000Z:BEFORE\r\n", "");
        std::fs::write(&bus, &untied).unwrap();
        assert_eq!(legs_to_come(&shared, &doctor, &zone), vec![bus.clone()], "its folder unchanged: not listed");
        vdir::write_item(&bus, &untied).unwrap();
        assert!(legs_to_come(&shared, &doctor, &zone).is_empty(), "put in as writers do: seen");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// What `events_known` costs on the window's thread, on a calendar of
    /// 3,000 files: once read (a folder unchanged since the read) and before
    /// any read (review of 468a123, §3.4). Run by hand:
    /// `cargo test --release -p sioul-app events_known_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn events_known_cost_on_3000_files() {
        let (calendar, doctor, _bus) = doctor_and_bus("legs-cost");
        for n in 0..3_000 {
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-cost-{n}\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991101T090000Z\r\nDTEND:20991101T093000Z\r\nSUMMARY:Event {n}\r\nDESCRIPTION:Some words of notes for an event of the stand-in calendar\\, as one has.\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
            vdir::write_item(&calendar.dir.join(format!("legs-cost-{n}.ics")), &text).unwrap();
        }
        let zone = TimeZone::system();
        let cold = Shared::default();
        let started = std::time::Instant::now();
        let _ = events_known(&cold, &doctor, &zone);
        let before_any_read = started.elapsed();
        let shared = Shared::default();
        // The read a few seconds after the last write, as the window's pass comes.
        std::thread::sleep(Duration::from_secs(3));
        let _ = crate::work::loaded(&shared);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            let _ = events_known(&shared, &doctor, &zone);
        }
        let once_read = started.elapsed() / 20;
        println!("events_known on 3,000 files: before any read {before_any_read:?}, once read {once_read:?} a call");
        let started = std::time::Instant::now();
        for _ in 0..20 {
            let _ = collection_of(&doctor).and_then(|c| leg_calendar(&c));
        }
        let calendars = started.elapsed() / 20;
        let known = crate::work::loaded_known(&shared).unwrap();
        let started = std::time::Instant::now();
        for _ in 0..20 {
            let _ = known.events.clone();
        }
        println!("of which the calendars found {calendars:?}, the events copied {:?}", started.elapsed() / 20);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Part E2: a drag of the appointment moves its legs in the same change, the
    /// line names them with their doubt, and one Undo puts every file back; a leg
    /// dragged by hand keeps its time, its distance taken again; the form moves
    /// them too; a deletion takes the legs to come with it.
    #[test]
    fn a_drag_moves_the_legs_with_the_appointment_under_one_undo() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-drag");
        let (doctor_before, bus_before) = (std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap());
        let at = |h: i8, m: i8| jiff::civil::date(2099, 10, 29).at(h, m, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        // Nothing read yet: a drag reads no store on the window's thread (review of ab7daa4, later 3),
        // nor its calendar: its legs are left to the window's pass, which follows them as a move this
        // device saw (review of 468a123, §3.4, as 4d7bab4 did).
        let cold = Shared::default();
        assert!(move_written(&cold, &doctor.display().to_string(), at(13, 0), at(13, 5), at(13, 35), false).unwrap().is_some());
        assert!(cold.loaded.lock().unwrap().is_none(), "no read of the stores for a drag");
        assert_eq!(agenda::first_times(&std::fs::read_to_string(&bus).unwrap(), &TimeZone::system()), Some((at(12, 10), at(12, 35))), "its leg left to the pass");
        std::fs::write(&doctor, &doctor_before).unwrap();
        std::fs::write(&bus, &bus_before).unwrap();
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let moved = move_written(&shared, &doctor.display().to_string(), at(13, 0), at(14, 0), at(14, 30), false).unwrap().unwrap();
        let zone = TimeZone::system();
        assert_eq!(agenda::first_times(&std::fs::read_to_string(&bus).unwrap(), &zone), Some((at(13, 10), at(13, 35))), "the bus moved with it");
        let doubt = say("legs-unconfirmed", &[("leg", "Bus 24".to_string())]);
        assert_eq!(moved.legs, [doubt.clone()]);
        assert_eq!(moved.files.len(), 2, "one change, one Undo");
        assert!(sioul_core::agentwrites::Said { at: 0, line: String::new(), files: moved.files }.put_back());
        assert_eq!([std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap()], [doctor_before.clone(), bus_before.clone()], "every file back");
        // The bus dragged by hand ten minutes earlier: its time kept, its distance 35 minutes now.
        move_written(&shared, &bus.display().to_string(), at(12, 10), at(12, 0), at(12, 25), false).unwrap().unwrap();
        let anchor = sioul_core::anchors::parse(&std::fs::read_to_string(&bus).unwrap()).unwrap();
        assert_eq!((anchor.gap, anchor.unconfirmed), (35 * 60, None));
        // The form moves the appointment, and its leg with it.
        std::fs::write(&bus, &bus_before).unwrap();
        let events = crate::work::loaded(&shared).events.clone();
        let mut edit = agenda::edit_of(&doctor).unwrap();
        (edit.start, edit.end) = ("2099-10-30T09:00".into(), "2099-10-30T09:30".into());
        let form = |edit: &EventEdit| serde_json::to_string(edit).unwrap();
        let local = |h: i8, m: i8| jiff::civil::date(2099, 10, 30).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let saved = write_event_with(&doctor.display().to_string(), &form(&edit), &format!("{}/{}", calendar.account, calendar.id), &events).unwrap();
        assert_eq!(saved.legs, [doubt]);
        assert_eq!(agenda::first_times(&std::fs::read_to_string(&bus).unwrap(), &zone), Some((local(8, 10), local(8, 35))));
        // Deleted: its legs to come go with it.
        assert_eq!(sioul_core::anchors::to_come("legs-drag-doctor", &events, Timestamp::now().as_second(), &zone), vec![bus.clone()]);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An appointment with a bus before it, made a meeting you organize
    /// (Anne invited): dragged an hour later, its bus moves with it under the
    /// same Undo, as an appointment's legs do, and Undo puts both back; the
    /// form moves it too (review of 1e8551e, F19).
    #[test]
    fn a_meeting_you_organize_moves_with_its_legs() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-organized");
        let dir = sioul_core::config::data_dir().join(format!("legs-organized-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n\n[[account]]\nid = \"camille-legs\"\nkind = \"imap\"\naddress = \"camille.legs@example.org\"\nname = \"Camille\"\nhost = \"imap.example.org\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        agenda::own_addresses_here(Some(&["camille.legs@example.org"]));
        agenda::open_organizer_door_here(true);
        let own = std::fs::read_to_string(&doctor).unwrap();
        let anne = [sioul_core::organizer::Guest { address: "anne@example.net".into(), name: "Anne".into() }];
        let invited = crate::organized::write(&crate::organized::plan(&doctor, Some(&own), &own, Some(&anne), &calendar).unwrap()).unwrap();
        let (doctor_before, bus_before) = (std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap());
        let at = |h: i8, m: i8| jiff::civil::date(2099, 10, 29).at(h, m, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let moved = move_written(&shared, &doctor.display().to_string(), at(13, 0), at(14, 0), at(14, 30), false).unwrap().unwrap();
        let zone = TimeZone::system();
        assert_eq!(agenda::first_times(&std::fs::read_to_string(&bus).unwrap(), &zone), Some((at(13, 10), at(13, 35))), "the bus moved with it");
        assert!(moved.organized.is_some() && moved.files.len() == 1 && moved.legs.len() == 1, "the meeting through its door, its leg under the same Undo");
        let written = moved.organized.clone().unwrap();
        assert!(crate::organized::put_back(&written).is_ok() && sioul_core::agentwrites::Said { at: 0, line: String::new(), files: moved.files.clone() }.put_back());
        assert_eq!([std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap()], [doctor_before.clone(), bus_before.clone()], "both back");
        // The form moves it, and its leg.
        let events = crate::work::loaded(&shared).events.clone();
        let mut edit = edit_with_own(&doctor).unwrap();
        (edit.start, edit.end) = ("2099-10-30T09:00".into(), "2099-10-30T09:30".into());
        let saved = write_event_with(&doctor.display().to_string(), &serde_json::to_string(&edit).unwrap(), &format!("{}/{}", calendar.account, calendar.id), &events).unwrap();
        assert_eq!(saved.legs.len(), 1, "{:?}", saved.legs);
        let local = |h: i8, m: i8| jiff::civil::date(2099, 10, 30).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        assert_eq!(agenda::first_times(&std::fs::read_to_string(&bus).unwrap(), &zone), Some((local(8, 10), local(8, 35))));
        for draft in sioul_core::compose::Draft::all().into_iter().chain(sioul_core::compose::Draft::outbox_all()).filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains("UID:legs-organized-doctor"))) {
            draft.discard();
        }
        let _ = invited;
        agenda::open_organizer_door_here(false);
        agenda::own_addresses_here(None);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A guest from Your people goes by their full name, else their card's,
    /// never their short name (the second review's N10); a meeting set aside
    /// by the sync is said in one line, its server-told guests named (N3, N8).
    #[test]
    fn guests_are_named_and_a_set_aside_meeting_said_once() {
        let person = sioul_core::persons::Person { name: "Mum".into(), full_name: "Jeanne Exemple".into(), ..Default::default() };
        let card = contacts::Contact { name: "Jeanne E.".into(), ..Default::default() };
        assert_eq!(guest_name(&person, &card), "Jeanne Exemple");
        assert_eq!(guest_name(&sioul_core::persons::Person { full_name: String::new(), ..person.clone() }, &card), "Jeanne E.", "the card's, never the short name");
        assert_eq!(guest_name(&sioul_core::persons::Person { full_name: String::new(), ..person }, &contacts::Contact::default()), "");
        let line = meeting_set_aside_line(&dav::MeetingSetAside { summary: "Planning".into(), withdrawn: 2, invited: vec!["Anne".into()], served: vec!["Bob".into()], ..Default::default() });
        let parts = [say("dav-meeting-set-aside", &[("summary", "Planning".into())]), tr().text("dav-withdrawn", None), say("dav-reinvited", &[("who", "Anne".into())]), say("dav-served-untold", &[("who", "Bob".into())])];
        assert_eq!(line, parts.join(" "));
        assert_eq!(meeting_set_aside_line(&dav::MeetingSetAside { summary: "Planning".into(), ..Default::default() }), parts[0], "nothing more to say");
        // Its deletion refused by its server (the third review's R8): back, its cancellation withdrawn, said once.
        let back = meeting_set_aside_line(&dav::MeetingSetAside { summary: "Planning".into(), withdrawn: 1, deleted: true, reinvited: vec!["Anne".into()], ..Default::default() });
        assert_eq!(back, [say("dav-undeleted", &[("summary", "Planning".into())]), tr().text("dav-withdrawn", None), say("dav-cancel-heard", &[("who", "Anne".into())])].join(" "));
        // No title: said by its kind, never "“”" (review of round 4, R4-B).
        let untitled = meeting_set_aside_line(&dav::MeetingSetAside { deleted: true, ..Default::default() });
        assert!(!untitled.contains("“”") && untitled == say("dav-undeleted-untitled", &[("kind", "event".into())]), "{untitled}");
        // Moved, a meeting in both calendars by then (review of f85f504, M7): by its title, else its kind.
        assert!(moved_both_line("event", "Planning").contains("Planning"));
        assert_eq!(moved_both_line("task", " "), say("dav-moved-both-untitled", &[("kind", "task".into())]));
        for kind in ["event", "task", "contact"] {
            let line = undeleted_line(kind, "");
            assert!(!line.is_empty() && !line.contains("“”") && !line.contains('{'), "{kind}: {line}");
        }
    }

    /// An appointment with a bus before it, made a meeting you organize
    /// (Anne invited), deleted: its bus to come goes with it, Anne's
    /// cancellation drafted; Undo puts both back, the cancellation unsent
    /// discarded (the second review's N10: its legs stayed before).
    #[test]
    fn a_meeting_you_organize_is_deleted_with_its_legs() {
        let (calendar, doctor, bus) = doctor_and_bus("legs-deleted");
        let dir = sioul_core::config::data_dir().join(format!("legs-deleted-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n\n[[account]]\nid = \"camille-gone\"\nkind = \"imap\"\naddress = \"camille.gone@example.org\"\nname = \"Camille\"\nhost = \"imap.example.org\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        agenda::own_addresses_here(Some(&["camille.gone@example.org"]));
        agenda::open_organizer_door_here(true);
        let own = std::fs::read_to_string(&doctor).unwrap();
        let anne = [sioul_core::organizer::Guest { address: "anne@example.net".into(), name: "Anne".into() }];
        let invited = crate::organized::write(&crate::organized::plan(&doctor, Some(&own), &own, Some(&anne), &calendar).unwrap()).unwrap();
        invited.drafts.iter().filter_map(|id| sioul_core::compose::Draft::by_id(id)).for_each(|d| d.discard());
        let (doctor_before, bus_before) = (std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap());
        let shared = Shared::default();
        let _ = crate::work::loaded(&shared);
        let (written, legs) = deleted_with_legs(&shared, &doctor).unwrap();
        assert!(!doctor.exists() && !bus.exists() && legs.len() == 1, "its bus to come went with it");
        let cancel = sioul_core::compose::Draft::by_id(&written.drafts[0]).unwrap();
        assert!(cancel.to[0].contains("anne@example.net") && cancel.calendar.as_deref().unwrap().contains("METHOD:CANCEL"));
        assert_eq!(undeleted_with_legs(&written, &legs).as_deref(), Some(""));
        assert_eq!([std::fs::read_to_string(&doctor).unwrap(), std::fs::read_to_string(&bus).unwrap()], [doctor_before, bus_before], "both back");
        assert!(sioul_core::compose::Draft::by_id(&written.drafts[0]).is_none(), "its cancellation, unsent, discarded");
        assert!(undeleted_with_legs(&written, &legs).is_none(), "once");
        agenda::open_organizer_door_here(false);
        agenda::own_addresses_here(None);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Your own time around a meeting with others (decision 18, the unified
    /// agenda's part 4): the form's time kept before and after it, its costs
    /// and your reminder go into your own file, by its UID; the meeting's file
    /// stays byte for byte, and every reader takes your time from your file:
    /// the expander (the plan, the reminders, the agenda), its form again, and
    /// when to leave.
    #[test]
    fn your_own_time_around_a_meeting_never_writes_into_it() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Own time", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("board.ics");
        let meeting = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:own-time-board\r\nDTSTART:20991104T130000Z\r\nDTEND:20991104T140000Z\r\nSUMMARY:Board\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:someone@example.org\r\nX-SIOUL-BEFORE:5\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        vdir::store_item(&file, meeting).unwrap();
        let key = file.display().to_string();
        let own = sioul_core::own_time::default_path();
        let _ = sioul_core::own_time::set(&own, "own-time-board", None);
        // An older Sioul's line read until your file has the meeting.
        let start = 4_097_480_400; // 2099-11-04 13:00Z
        let read = || sioul_core::agenda::file_occurrences(&file, &calendar, start - 60, start + 60, &TimeZone::system()).into_iter().next().unwrap();
        assert_eq!(read().margins.before, 5);
        let mut edit = edit_with_own(&file).unwrap();
        edit.margins.before = 25;
        edit.remind = "15".into();
        let saved = write_event(&key, &serde_json::to_string(&edit).unwrap(), "").unwrap();
        assert!(saved.accounts.is_empty(), "nothing to send");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), meeting, "the meeting byte for byte");
        let kept = sioul_core::own_time::load(&own);
        assert_eq!(kept.events.get("own-time-board").map(|o| (o.before, o.remind.as_str())), Some((25, "15")));
        // Read everywhere from your file: the expander, the form, when to leave.
        let o = read();
        assert_eq!((o.margins.before, o.remind.as_str()), (25, "15"), "this file wins");
        assert_eq!(edit_with_own(&file).map(|e| e.margins.before), Some(25));
        assert_eq!(sioul_core::pairs::appointment_view(&o, &[], &[], &[], None, tr(), &TimeZone::system()).leave_at, Some(start - 25 * 60));
        // Counting as time for you (13 December 2026): kept in your file, never in the meeting.
        let mut edit = edit_with_own(&file).unwrap();
        assert!(!edit.for_you);
        edit.for_you = true;
        // An agent's need said after the form was read (review 40 R40-5): kept, never put back.
        sioul_core::own_time::update(&own, "own-time-board", |was| Some(sioul_core::own_time::Own { needs: vec!["2 Pain".into()], ..was.cloned().unwrap_or_default() })).unwrap();
        write_event(&key, &serde_json::to_string(&edit).unwrap(), "").unwrap();
        assert_eq!(sioul_core::own_time::load(&own).events.get("own-time-board").map(|o| o.needs.clone()), Some(vec!["2 Pain".to_string()]), "the need said meanwhile stays");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), meeting, "the meeting byte for byte, again");
        assert!(sioul_core::own_time::load(&own).events.get("own-time-board").is_some_and(|o| o.for_you && o.before == 25));
        assert!(read().for_you && edit_with_own(&file).is_some_and(|e| e.for_you), "read from your file everywhere");
        // And no writer writes into it: a raw write through the doors is refused.
        assert!(vdir::write_item(&file, &meeting.replace("X-SIOUL-BEFORE:5", "X-SIOUL-BEFORE:25")).is_err());
        let _ = sioul_core::own_time::set(&own, "own-time-board", None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// One field changed from the event's card (`patched`), over the file as it is: the
    /// others as the file has them, the files written given for Undo, and a place's point
    /// gone with the place; a field that does not read changes nothing.
    #[test]
    fn the_card_changes_one_field_over_the_file_as_it_is() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Card patch", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("card-patch.ics");
        std::fs::write(&file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:card-patch\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991104T130000Z\r\nDTEND:20991104T140000Z\r\nSUMMARY:Garage\r\nLOCATION:Rue Blanche\r\nGEO:48.880000;2.330000\r\nDESCRIPTION:Bring the papers\r\nX-OTHER:kept\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let before = std::fs::read_to_string(&file).unwrap();
        let changes = |value: serde_json::Value| value.as_object().cloned().unwrap();
        let edit = patched(&file, &changes(serde_json::json!({ "location": "Rue Noire" }))).unwrap();
        assert_eq!((edit.title.as_str(), edit.location.as_str(), edit.geo.as_str(), edit.notes.as_str()), ("Garage", "Rue Noire", "", "Bring the papers"));
        let saved = write_event(&file.display().to_string(), &serde_json::to_string(&edit).unwrap(), "").unwrap();
        assert_eq!(saved.path, file);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("LOCATION:Rue Noire") && !text.contains("GEO:") && text.contains("X-OTHER:kept"), "{text}");
        assert_eq!(saved.files.iter().map(|f| (f.path.clone(), f.before.clone(), f.after.clone())).collect::<Vec<_>>(), [(file.clone(), Some(before), Some(text))], "what Undo puts back");
        assert!(patched(&file, &changes(serde_json::json!({ "margins": "soon" }))).is_err());
        assert_eq!(event_shape(&file.display().to_string()).map(|(whole, repeats, _)| (whole, repeats)), Ok((false, false)));
        assert_eq!(event_notes(&file.display().to_string()), Ok("Bring the papers".to_string()));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An appointment saved from the form (the computer's and the phone's,
    /// one writer) is on the local clock with its zone, and every reader finds
    /// it at the instant typed: the agenda's, the plan's, Health's week's and
    /// the Porch's overlaps' read (`agenda::occurrences`), the reminders',
    /// the phone's alarms' and the MCP's (the same core), its card (item 11 of
    /// the fix round of 590eb18).
    #[test]
    fn a_form_s_appointment_reads_back_at_its_instant() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Local clock", None, &["VEVENT"]).unwrap();
        let zone = TimeZone::system();
        let day = Zoned::now().date().checked_add(jiff::Span::new().days(120)).unwrap();
        let typed = day.at(9, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let edit = serde_json::json!({ "title": "Local clock", "start": format!("{day}T09:00"), "end": format!("{day}T09:30") }).to_string();
        let saved = write_event("", &edit, &format!("{}/{}", calendar.account, calendar.id)).unwrap();
        let text = std::fs::read_to_string(&saved.path).unwrap();
        if let Some(name) = zone.iana_name() {
            assert!(text.contains(&format!("DTSTART;TZID={name}:")) && text.contains("BEGIN:VTIMEZONE"), "on the local clock: {text}");
        }
        let found: Vec<i64> = sioul_core::agenda::occurrences(typed - 86_400, typed + 86_400).into_iter().filter(|o| o.summary == "Local clock").map(|o| o.start).collect();
        assert_eq!(found, vec![typed], "read back at the instant typed");
        let card: serde_json::Value = serde_json::from_str(&crate::agenda::event_card(&Shared::default(), &saved.path.display().to_string(), typed)).unwrap();
        assert_eq!(card["start"], typed);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Each side of an overlap says its time, which its card opens (review
    /// of 590eb18, later 6): a daily series' Thursday, not its next time.
    #[test]
    fn an_overlap_names_each_time() {
        sioul_core::config::stand_ins_only();
        let start = Zoned::now().timestamp().as_second() + 3 * 86_400;
        let one = |key: &str, from: i64| agenda::Occurrence { key: key.into(), uid: key.into(), summary: key.into(), start: from, end: from + 3_600, recurring: true, ..Default::default() };
        let found = sioul_core::overlaps::conflicts(&[one("/c/daily.ics", start), one("/c/other.ics", start + 1_800)], 0, &sioul_core::agendas::Matrix::default());
        let rows = serde_json::Value::Array(warning_rows(found, &sioul_core::overlaps::SetAside::default(), &Zoned::now()));
        assert_eq!(rows[0]["first"]["start"], start, "{rows}");
        assert_eq!(rows[0]["second"]["start"], start + 1_800, "{rows}");
    }

    /// The warnings as they are said (fixes W1 and W2): an event of 24 hours or
    /// more is one row, "during", the other events it overlaps counted and its
    /// pairs given to set aside; an evening past midnight is named by its span;
    /// set aside whole, none of its overlaps comes back, one made later neither.
    #[test]
    fn a_long_event_is_one_warning_named_by_its_span() {
        use sioul_core::overlaps::{overlaps, SetAside};
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let at = |days: i64, hour: i8, minute: i8| now.date().checked_add(jiff::Span::new().days(days)).unwrap().at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let one = |uid: &str, start: i64, end: i64| agenda::Occurrence { key: format!("/c/{uid}.ics"), uid: uid.into(), summary: uid.into(), start, end, ..Default::default() };
        let events = vec![
            one("warn-residency", at(1, 10, 0), at(15, 10, 15)),
            one("warn-dentist", at(2, 11, 0), at(2, 12, 0)),
            one("warn-evening", at(3, 22, 0), at(4, 2, 0)),
            one("warn-call", at(3, 23, 0), at(3, 23, 30)),
        ];
        let rows = warning_rows(overlaps(&events, 0), &SetAside::default(), &now);
        assert_eq!(rows.len(), 2, "{rows:#?}");
        let during = &rows[0];
        assert_eq!((during["kind"].as_str(), during["key"].as_str(), during["others"].as_u64()), (Some("during"), Some(format!("during:warn-residency@{}", at(1, 10, 0)).as_str()), Some(3)), "{during}");
        assert_eq!(during["keys"].as_array().map(Vec::len), Some(3));
        let span = |e: &serde_json::Value| e["when"].as_str().unwrap_or_default().to_string();
        assert!(span(&during["event"]).contains('→'), "the residency by its span: {during}");
        let pair = &rows[1];
        assert_eq!((pair["first"]["title"].as_str(), pair["second"]["title"].as_str()), (Some("warn-evening"), Some("warn-call")));
        assert!(span(&pair["first"]).contains('→') && span(&pair["first"]).contains("22:00") && span(&pair["first"]).contains("02:00"), "the evening by its span: {pair}");
        assert_eq!(span(&pair["second"]), "23:00 – 23:30", "the call by its times");
        // Set aside whole: its pairs and the event; an overlap made later with it, none.
        let mut aside = SetAside::default();
        let keys: Vec<&str> = during["keys"].as_array().unwrap().iter().filter_map(|k| k.as_str()).collect();
        aside.set(&format!("{}\n{}", during["key"].as_str().unwrap(), keys.join("\n")));
        let mut later = events.clone();
        later.push(one("warn-later", at(10, 9, 0), at(10, 10, 0)));
        let rows = warning_rows(overlaps(&later, 0), &aside, &now);
        assert_eq!(rows.iter().map(|r| r["key"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(), [pair["key"].as_str().unwrap().to_string()], "only the evening and the call: {rows:#?}");
    }

    /// An event moved to another calendar (21 October 2026): written there,
    /// taken out here, never twice, never lost; not into a read-only one. A
    /// calendar of this device's own, the sharing not carrying it, is said
    /// to stay here.
    #[test]
    fn an_event_moves_to_another_calendar_once() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let account = "moves-here";
        for (id, name) in [("from", "From"), ("to", "To"), ("shared", "Shared")] {
            vdir::prepare(Kind::Calendars, account, id, name, None).unwrap();
        }
        let path = vdir::state_path(account, Kind::Calendars, "shared");
        let mut state = vdir::State::load(&path);
        state.read_only = true;
        state.save(&path).unwrap();
        let find = |id: &str| vdir::collections(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id).unwrap();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:move-1\r\nDTSTART:20261022T090000Z\r\nSUMMARY:Moved\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let event = find("from").dir.join("e.ics");
        std::fs::write(&event, text).unwrap();
        assert!(move_event_file(&event, &find("shared")).is_err(), "never into a read-only calendar");
        assert!(event.exists());
        let moved = move_event_file(&event, &find("to")).unwrap();
        assert!(!event.exists() && std::fs::read_to_string(&moved).unwrap() == text, "there, the same, and no longer here");
        assert_eq!(find("to").items().len() + find("from").items().len(), 1, "never twice");
        assert_eq!(move_event_file(&moved, &find("to")).unwrap(), moved, "already there: nothing done");
        vdir::prepare(Kind::Calendars, vdir::LOCAL, "moves-mine", "Mine", None).unwrap();
        let mine = vdir::collections(Kind::Calendars).into_iter().find(|c| c.id == "moves-mine").unwrap();
        assert!(here_only(&mine), "this device's own, no sharing set up in a test: here only");
        assert!(!here_only(&find("to")), "a server's: on every device with its account");
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(&mine.dir);
    }

    /// A meeting with others is never moved to another calendar: its server
    /// would cancel it for them, then invite them again (the review of 22
    /// October 2026, F2). Nothing is written; the editor says why.
    #[test]
    fn a_meeting_with_others_stays_in_its_calendar() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let account = "with-others";
        let from = vdir::create(Kind::Calendars, account, "Personal", None, &["VEVENT"]).unwrap();
        let to = vdir::create(Kind::Calendars, vdir::LOCAL, "With others mine", None, &["VEVENT"]).unwrap();
        let path = from.dir.join("meeting.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meeting-1\r\nDTSTART:20991023T120000Z\r\nDTEND:20991023T130000Z\r\nSUMMARY:Meeting\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(&path, text).unwrap();
        assert!(move_event_file(&path, &to).is_err());
        let form = serde_json::to_string(&agenda::edit_of(&path).unwrap()).unwrap();
        assert!(write_event(path.to_str().unwrap(), &form, &format!("{}/{}", to.account, to.id)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing written, nothing moved");
        assert!(to.items().is_empty());
        let shown: serde_json::Value = serde_json::from_str(&event(path.to_str().unwrap())).unwrap();
        assert!(!shown["stays"].as_str().unwrap_or_default().is_empty(), "the editor says why");
        assert_eq!(shown["with_others"], true, "and offers none of its organizer's fields");
        // In its own calendar: the time kept before it changes from its form, kept in your
        // own file (decision 18, the unified agenda's part 4); the meeting's file, never.
        let here = format!("{}/{}", from.account, from.id);
        let mut edit = agenda::edit_of(&path).unwrap();
        edit.margins.before = 15;
        assert!(write_event(path.to_str().unwrap(), &serde_json::to_string(&edit).unwrap(), &here).is_ok());
        let kept = std::fs::read_to_string(&path).unwrap();
        assert_eq!(kept, text, "the meeting as it was");
        assert_eq!(sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.get("meeting-1").map(|o| o.before), Some(15));
        // Its organizer's fields typed in its form anyway (they are not offered): never written (must-fix 2).
        let mut theirs = edit.clone();
        theirs.title = "Meeting, moved".into();
        theirs.location = "Room 2".into();
        (theirs.start, theirs.end) = ("2099-10-23T15:00".into(), "2099-10-23T16:00".into());
        assert!(write_event(path.to_str().unwrap(), &serde_json::to_string(&theirs).unwrap(), &here).is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), kept, "nothing of its organizer's written");
        // And the door refuses it whatever writes it (`agenda::may_change`).
        assert!(vdir::write_item(&path, &kept.replace("SUMMARY:Meeting", "SUMMARY:Meeting, moved")).is_err());
        let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), "meeting-1", None);
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(&to.dir);
    }

    /// Must-fix 2 of the review of 36002ea: a meeting's own fields (the time
    /// kept before it) go to your own file (`own_time`), never into the
    /// meeting, whatever its notes hold and however the form gives them back
    /// (a notes field turns a no-break space and a line separator into plain
    /// ones), and a meeting with no title too: the meeting's file stays as it
    /// was, byte for byte (the unified agenda's part 4).
    #[test]
    fn a_meeting_s_own_time_goes_to_your_own_file_whatever_its_notes_hold() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Meeting notes", None, &["VEVENT"]).unwrap();
        let here = format!("{}/{}", calendar.account, calendar.id);
        let theirs = |text: &str| text.lines().filter(|l| !l.starts_with("X-SIOUL-") && !l.starts_with("DTSTAMP") && !l.starts_with("LAST-MODIFIED")).map(str::to_string).collect::<Vec<_>>();
        for (name, extra) in [("spaces", "SUMMARY:Point d\u{2019}équipe\r\nDESCRIPTION:Ordre du jour\u{a0}: budget\u{2028}puis questions\r\n"), ("untitled", "")] {
            let path = calendar.dir.join(format!("{name}.ics"));
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{name}-1\r\nDTSTART:20991023T120000Z\r\nDTEND:20991023T130000Z\r\n{extra}ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
            std::fs::write(&path, &text).unwrap();
            let mut edit = agenda::edit_of(&path).unwrap();
            // As Qt's text field gives the notes back.
            edit.notes = edit.notes.replace('\u{a0}', " ").replace('\u{2028}', "\n");
            edit.margins.before = 15;
            let saved = write_event(path.to_str().unwrap(), &serde_json::to_string(&edit).unwrap(), &here);
            assert!(saved.is_ok(), "{name}: {:?}", saved.err());
            let written = std::fs::read_to_string(&path).unwrap();
            assert_eq!(written, text, "{name}: the meeting as it was");
            assert_eq!(theirs(&written), theirs(&text), "{name}: the organizer's lines as they were");
            let own = sioul_core::own_time::load(&sioul_core::own_time::default_path());
            assert_eq!(own.events.get(&format!("{name}-1")).map(|o| o.before), Some(15), "{name}: in your own file");
            let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), &format!("{name}-1"), None);
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An event made from a landlord's message (its link and project) with a
    /// guest invited in the same save, then its time kept before it changed
    /// from the form, then its reminder chosen: the meeting's file holds what
    /// its guests may read alone, never Sioul's own lines nor the person's
    /// ties; those go to the person's own files (`own_time`, links.toml),
    /// where the form and every view of ties read them, and the reminder
    /// chooser writes the file nothing (review of 1e8551e, F5, F13).
    #[test]
    fn a_meeting_you_organize_keeps_yours_in_your_own_files() {
        sioul_core::config::stand_ins_only();
        // The ties of this device (links.toml) are one file for every test: one writer at a time.
        let _people = crate::test_locks::people();
        let dir = sioul_core::config::data_dir().join(format!("organized-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n\n[[account]]\nid = \"camille-own\"\nkind = \"imap\"\naddress = \"camille.own@example.org\"\nname = \"Camille\"\nhost = \"imap.example.org\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        agenda::own_addresses_here(Some(&["camille.own@example.org"]));
        agenda::open_organizer_door_here(true);
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Organized own lines", None, &["VEVENT"]).unwrap();
        let here = format!("{}/{}", calendar.account, calendar.id);
        let form = serde_json::json!({
            "title": "Planning", "start": "2099-11-10T09:00", "end": "2099-11-10T10:00", "location": "Room 2",
            "margins": { "before": 15, "after": 5 }, "remind": "30",
            "links": [{ "uri": "mid:landlord-1@mail.example", "label": "Landlord" }, "file:///srv/papers/scan.pdf"],
            "projects": ["tenancy"],
            "guests": [{ "address": "anne@example.net", "name": "Anne" }],
        });
        let saved = write_event("", &form.to_string(), &here).unwrap();
        let text = std::fs::read_to_string(&saved.path).unwrap();
        let unfolded = sioul_core::lines::unfold(&text).join("\n");
        for private in ["X-SIOUL", "LINK", "REFID", "mid:landlord", "file:///", "tenancy", "VALARM"] {
            assert!(!unfolded.contains(private), "{private} in the meeting's file:\n{unfolded}");
        }
        assert!(agenda::organized_meeting(&text, &agenda::own_addresses()) && unfolded.contains("LOCATION:Room 2"), "{unfolded}");
        let uid = uid_of(&text).unwrap();
        let own = || sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.get(&uid).cloned().unwrap_or_default();
        assert_eq!((own().before, own().after, own().remind.as_str()), (15, 5, "30"), "in your own file");
        let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
        let event = sioul_core::links::event_uri(&uid);
        for (to, how) in [("mid:landlord-1@mail.example", "source"), ("file:///srv/papers/scan.pdf", "link"), ("sioul:project/tenancy", "project")] {
            assert!(ties.links.iter().any(|e| e.from == event && e.to == to && e.how == how), "{to} ({how}) among your ties: {:?}", ties.links);
        }
        let drafts: Vec<_> = sioul_core::compose::Draft::all().into_iter().chain(sioul_core::compose::Draft::outbox_all()).filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains(&uid))).collect();
        assert_eq!(drafts.len(), 1, "the invitation drafted");
        assert!(!drafts[0].calendar.as_deref().unwrap().contains("X-SIOUL") && !drafts[0].calendar.as_deref().unwrap().contains("landlord"));
        // The form again: its fields read from your own file, the time before changed there.
        let mut edit = edit_with_own(&saved.path).unwrap();
        assert_eq!((edit.margins.before, edit.remind.as_str()), (15, "30"), "the form reads your own file");
        edit.margins.before = 25;
        let mut again = serde_json::to_value(&edit).unwrap();
        again["guests"] = serde_json::json!([{ "address": "anne@example.net", "name": "Anne" }]);
        write_event(saved.path.to_str().unwrap(), &again.to_string(), &here).unwrap();
        assert!(!std::fs::read_to_string(&saved.path).unwrap().contains("X-SIOUL"), "still none in its file");
        assert_eq!(own().before, 25, "shown as you set it (`own_time::apply`)");
        // The reminder chooser: your own file alone, the meeting byte for byte.
        let before = std::fs::read_to_string(&saved.path).unwrap();
        let mut reminded = edit_with_own(&saved.path).unwrap();
        reminded.remind = "60".into();
        set_own_time(&saved.path, &reminded).unwrap();
        assert_eq!(std::fs::read_to_string(&saved.path).unwrap(), before, "the meeting as it was");
        assert_eq!(own().remind, "60");
        for draft in sioul_core::compose::Draft::all().into_iter().chain(sioul_core::compose::Draft::outbox_all()).filter(|d| d.calendar.as_deref().is_some_and(|ics| ics.contains(&uid))) {
            draft.discard();
        }
        let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), &uid, None);
        let _ = sioul_core::links::LocalLinks::change(&sioul_core::links::LocalLinks::default_path(), |l| {
            let n = l.links.len();
            l.links.retain(|e| e.from != event);
            l.links.len() != n
        });
        agenda::open_organizer_door_here(false);
        agenda::own_addresses_here(None);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "Into the agenda" (`letters::event_of`): the new event carries the
    /// letter's address labelled with its sender, a comma and an accent
    /// quoted and read back as written, and stands for the letter's
    /// appointment there (review of part 4, later 11); it is in the letter's
    /// project (re-check of 857c39e, §3.4 and §3.6).
    #[test]
    fn a_letter_s_appointment_carries_its_address_and_its_sender() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Letters' appointments", None, &["VEVENT"]).unwrap();
        let here = format!("{}/{}", calendar.account, calendar.id);
        let reading = sioul_core::letters::Reading { sender: "Caisse, Défense".into(), appointment: Some(("2099-10-29".parse().unwrap(), Some((14, 0)))), ..Default::default() };
        let letter = sioul_core::letters::Letter { id: "2026-10-28-1a2b".into(), file: "letters/inbox/caf.pdf".into(), status: "new".into(), project: "caf-file".into(), reading, ..Default::default() };
        let letters = sioul_core::letters::Letters { docs: sioul_core::storage::Places::under(std::path::Path::new("/nowhere/Notes")).letters, root: "/nowhere/Notes".into(), list: vec![letter.clone()], ..Default::default() };
        let edit = crate::letters::event_of(&letters, &letter, "2099-10-29".parse().unwrap(), Some((14, 0)));
        let saved = write_event("", &edit.to_string(), &here).unwrap();
        let text = std::fs::read_to_string(&saved.path).unwrap();
        let tie = sioul_core::lines::unfold(&text).into_iter().find(|l| l.ends_with(":sioul:letter/2026-10-28-1a2b"));
        // In the letter's project, as its task would be (re-check of 857c39e, §3.4).
        assert!(sioul_core::lines::unfold(&text).contains(&sioul_core::tasks::project_line("caf-file")), "{text}");
        assert!(tie.as_deref().is_some_and(|l| sioul_core::lines::name(l).ends_with("LINK") && l.contains(";LABEL=\"Caisse, Défense\";") && sioul_core::lines::params(l).iter().any(|(name, value)| name == "LABEL" && value == "Caisse, Défense")), "{text}");
        let seen = sioul_core::dated::EventSeen { start: 0, yours: false, text };
        assert_eq!(sioul_core::dated::letter_event(&letters, &letter, None, &[seen]), Some(0), "it stands for the letter's appointment");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An event of yours that your own file still has (a meeting whose guests
    /// were taken out elsewhere) reads its own lines, and its form saves into
    /// it: the change reads back (review of part 4, later 4).
    #[test]
    fn an_event_of_yours_reads_its_own_lines_whatever_your_own_file_holds() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Own lines", None, &["VEVENT"]).unwrap();
        let here = format!("{}/{}", calendar.account, calendar.id);
        let path = calendar.dir.join("alone.ics");
        let uid = format!("alone-{}", std::process::id());
        std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:20991023T120000Z\r\nDTEND:20991023T130000Z\r\nSUMMARY:Alone now\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
        sioul_core::own_time::set(&sioul_core::own_time::default_path(), &uid, Some(sioul_core::own_time::Own { before: 25, remind: "30".into(), ..Default::default() })).unwrap();
        let mut edit = edit_with_own(&path).unwrap();
        assert_eq!((edit.margins.before, edit.remind.as_str()), (0, ""), "its own lines, not your own file's");
        edit.margins.before = 10;
        write_event(path.to_str().unwrap(), &serde_json::to_string(&edit).unwrap(), &here).unwrap();
        assert_eq!(edit_with_own(&path).unwrap().margins.before, 10, "the change reads back");
        let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), &uid, None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// No writer of the window writes an event of a calendar you only read:
    /// its form, its reminder (through the form), its checklist, its drag
    /// and its Delete (`agenda::may_change`, in `vdir`'s doors and asked first).
    #[test]
    fn a_calendar_you_only_read_is_never_written() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let account = "read-only-writers";
        vdir::prepare(Kind::Calendars, account, "theirs", "Theirs", None).unwrap();
        let state = vdir::state_path(account, Kind::Calendars, "theirs");
        let mut read_only = vdir::State::load(&state);
        read_only.read_only = true;
        read_only.save(&state).unwrap();
        let path = Kind::Calendars.root().join(account).join("theirs").join("e.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:theirs-1\r\nDTSTART:20991023T120000Z\r\nDTEND:20991023T130000Z\r\nSUMMARY:Theirs\r\nDESCRIPTION:- [ ] bring the form\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(&path, text).unwrap();
        let mut edit = agenda::edit_of(&path).unwrap();
        edit.remind = "30".into();
        assert!(write_event(path.to_str().unwrap(), &serde_json::to_string(&edit).unwrap(), "").is_err(), "its form, its reminder");
        assert!(agenda::guard(&path, agenda::Change::Delete).is_err() && agenda::guard(&path, agenda::Change::Move).is_err(), "its Delete, its drag");
        let ticked = text.replace("- [ ] bring", "- [x] bring");
        assert!(vdir::write_item(&path, &ticked).is_err(), "its checklist");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
    }

    /// The choosers by what a collection takes (21 October 2026): a new
    /// event's calendars take events, a task's lists take tasks (a calendar
    /// of events alone greyed, never offered); one taking both is in both and
    /// says so.
    #[test]
    fn each_chooser_offers_what_takes_its_kind() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let events = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds chooser events", None, &["VEVENT"]).unwrap();
        let both = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds chooser both", None, &["VEVENT", "VTODO"]).unwrap();
        let tasks = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds chooser tasks", None, &["VTODO"]).unwrap();
        let id = |c: &Collection| format!("{}/{}", c.account, c.id);
        let offered: Vec<serde_json::Value> = serde_json::from_str(&calendars()).unwrap();
        let offered_id = |c: &Collection| offered.iter().find(|o| o["id"] == id(c)).map(|o| o["name"].as_str().unwrap_or_default().to_string());
        assert!(offered_id(&events).is_some() && offered_id(&tasks).is_none());
        assert!(offered_id(&both).is_some_and(|name| name.contains("events and tasks") || name.contains("événements et tâches")), "{offered:?}");
        let lists = crate::work::writable_lists();
        let takes = |c: &Collection| lists.iter().find(|l| l.id == id(c)).map(|l| l.tasks);
        assert_eq!((takes(&tasks), takes(&both), takes(&events)), (Some(true), Some(true), Some(false)));
        for c in [events, both, tasks] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// An event in a server's "Personal":
    /// its form saved with a calendar of this device's own moves it there,
    /// and back, one file each time; saved with its own calendar, it stays.
    #[test]
    fn a_saved_event_goes_to_the_calendar_chosen() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let account = "saved-moves";
        let personal = vdir::create(Kind::Calendars, account, "Personal", None, &["VEVENT", "VTODO"]).unwrap();
        let mine = vdir::create(Kind::Calendars, vdir::LOCAL, "Saved moves mine", None, &["VEVENT"]).unwrap();
        let id = |c: &Collection| format!("{}/{}", c.account, c.id);
        let event = personal.dir.join("dentist.ics");
        std::fs::write(&event, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:saved-1\r\nDTSTART:20991023T120000Z\r\nDTEND:20991023T124000Z\r\nSUMMARY:Dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let form = serde_json::to_string(&agenda::edit_of(&event).unwrap()).unwrap();
        let stays = write_event(event.to_str().unwrap(), &form, &id(&personal)).unwrap();
        assert_eq!(stays.path, event, "its own calendar: it stays");
        let moved = write_event(event.to_str().unwrap(), &form, &id(&mine)).unwrap();
        assert!(moved.path.starts_with(&mine.dir) && !event.exists(), "moved there, gone from here");
        assert_eq!(moved.accounts, [account.to_string(), vdir::LOCAL.to_string()], "both accounts told");
        assert_eq!(personal.items().len() + mine.items().len(), 1, "never twice");
        let back = write_event(moved.path.to_str().unwrap(), &form, &id(&personal)).unwrap();
        assert!(back.path.starts_with(&personal.dir) && !moved.path.exists(), "and back");
        assert!(std::fs::read_to_string(&back.path).unwrap().contains("UID:saved-1"));
        // Renamed and moved in one Save, then its Undo: back there, named as it was; too late once changed since.
        let mut edit = agenda::edit_of(&back.path).unwrap();
        edit.title = "Dentist again".into();
        let renamed = write_event(back.path.to_str().unwrap(), &serde_json::to_string(&edit).unwrap(), &id(&mine)).unwrap();
        let said = sioul_core::agentwrites::Said { files: renamed.files.clone(), ..Default::default() };
        let text = std::fs::read_to_string(&renamed.path).unwrap();
        std::fs::write(&renamed.path, text.replace("Dentist again", "Another device's")).unwrap();
        assert!(moved_back(&renamed.path, &personal, &back.path, &said).is_err() && renamed.path.exists(), "changed since: nothing moves");
        std::fs::write(&renamed.path, &text).unwrap();
        moved_back(&renamed.path, &personal, &back.path, &said).unwrap();
        assert!(mine.items().is_empty(), "gone from there");
        let items = personal.items();
        assert_eq!(items.len(), 1);
        assert!(std::fs::read_to_string(&items[0]).unwrap().contains("SUMMARY:Dentist\r\n"), "named as before");
        // A new event's Undo takes it out.
        edit.title = "New one".into();
        let new = write_event("", &serde_json::to_string(&edit).unwrap(), &id(&mine)).unwrap();
        assert!(new.path.exists());
        assert!(sioul_core::agentwrites::Said { files: new.files, ..Default::default() }.put_back() && !new.path.exists());
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(&mine.dir);
    }

    /// The phone's calendars of 21 October 2026: an account's status says how
    /// many collections were found and how many synced, and what went wrong
    /// with some, never a partial state in silence.
    #[test]
    fn the_status_says_found_and_synced() {
        let whole = dav::Report { listed: 3, collections: 3, ..dav::Report::default() };
        let (line, problem) = status_of(&whole, "Murena", "09:30");
        assert!(!problem && line.contains("09:30") && line.contains('3'), "{line}");
        let partial = dav::Report { listed: 3, collections: 1, problems: vec![SyncError::Login("401".into())], ..dav::Report::default() };
        let (line, problem) = status_of(&partial, "Murena", "09:30");
        assert!(problem && line.contains('1') && line.contains('3') && line.len() > 30, "{line}");
        assert!(!line.contains("dav-") && !line.contains('{'), "{line}");
    }

    /// The phone's log: one line per sync, counts and a code, never a name
    /// nor an address; and one at the start, saying whether there is any
    /// account to sync at all.
    #[test]
    fn the_log_says_counts_and_codes_only() {
        let report = dav::Report { listed: 5, collections: 3, calendars_listed: 3, calendars_synced: 2, problems: vec![SyncError::Server("PROPFIND https://dav.example.org/cal/secret/: 500".into())], ..dav::Report::default() };
        let line = sync_line(&Ok(report));
        assert_eq!(line, "calendars: 3 found (0 read only, 0 for tasks only), 2 synced, 0 new or renamed; address books: 2 found, 1 synced; first problem: sync-error-server");
    }

    /// 21 October 2026: a calendar that holds no event yet is offered for a
    /// new event like the others; only a read-only one stays out of the
    /// chooser. Renaming and removing (24 November 2026): no row of calendars
    /// in Agenda ⚙ (their line in Your agendas is their one place); the lists
    /// that hold only tasks are Tasks ⚙'s own block (`task_lists`), shown once
    /// there is one, which goes through `servers` as Your agendas does
    /// (`servers::tests::a_list_of_tasks_alone_is_removed_as_an_agenda_is`).
    #[test]
    fn an_empty_calendar_is_offered_and_a_read_only_one_says_why() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let account = "offered-here";
        for (id, name) in [("full", "Full"), ("empty", "Empty"), ("shared", "Shared")] {
            vdir::prepare(Kind::Calendars, account, id, name, None).unwrap();
        }
        std::fs::write(Kind::Calendars.root().join(account).join("full").join("x.ics"), "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
        let path = vdir::state_path(account, Kind::Calendars, "shared");
        let mut state = vdir::State::load(&path);
        state.read_only = true;
        state.save(&path).unwrap();
        let offered: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&calendars()).unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).filter(|id| id.starts_with(account)).collect();
        assert!(offered.contains(&format!("{account}/empty")) && offered.contains(&format!("{account}/full")), "{offered:?}");
        assert!(!offered.contains(&format!("{account}/shared")), "read only: not offered");
        vdir::create(Kind::Calendars, account, "Errands", None, &["VTODO"]).unwrap();
        let offered: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(&calendars()).unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect();
        assert!(!offered.iter().any(|n| n.starts_with("Errands")), "a task list is never offered for an event: {offered:?}");
        let rows = |view: &str| sioul_core::settings::for_view(view, &load_config(), tr(), &[], None);
        assert!(!rows("agenda").iter().chain(rows("tasks").iter()).any(|s| s.key == "collections"), "no row of calendars to rename or delete");
        let lists = rows("tasks").into_iter().filter(|s| s.key == "task_lists").collect::<Vec<_>>();
        assert_eq!(lists.iter().map(|s| s.kind).collect::<Vec<_>>(), [sioul_core::settings::Kind::TaskLists], "the lists of tasks alone, Tasks ⚙'s own block, once there is one");
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let stopped = sync_line(&Err(SyncError::NoPassword));
        assert!(stopped.starts_with("calendars: the account's sync stopped: ") && stopped.contains("waits"), "{stopped}");
        assert!(!stopped.contains("example"));
        assert!(watchers_line(0, 0, 0).contains("0 contacts-and-calendars account(s) here") && watchers_line(0, 0, 0).contains("none of a server's"));
        assert!(watchers_line(1, 1, 0).contains("1 switched off"));
    }

    /// A meeting's invitation, found by its event's UID in the folders'
    /// indexes (the organizer's newest, the inbox's copy before "All Mail"),
    /// on the window's thread without reading one message.
    #[test]
    fn an_invitation_is_found_by_its_events_uid() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "invitation by uid", None, &["VEVENT"]).unwrap();
        let event = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:review-42\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:20991028T090000Z\r\nDTEND:20991028T100000Z\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let file = calendar.dir.join("review.ics");
        std::fs::write(&file, event).unwrap();
        let root = sioul_core::config::data_dir().join(format!("invitation-uid-{}", std::process::id()));
        let all = root.join(".All Mail");
        for dir in [&root, &all] {
            for sub in ["tmp", "new", "cur"] {
                std::fs::create_dir_all(dir.join(sub)).unwrap();
            }
        }
        let message = |dir: &Path, uid: u32, from: &str, date: &str| {
            let path = dir.join("cur").join(format!("17770000{uid:02}.U7-{uid}.sioul{}2,S", maildir::INFO));
            let raw = format!("Message-ID: <invite-{uid}@example.org>\r\nFrom: <{from}>\r\nTo: me@example.org\r\nDate: {date}\r\nSubject: Review\r\nMIME-Version: 1.0\r\nContent-Type: text/calendar; method=REQUEST; charset=UTF-8\r\n\r\n{}", event.replace("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n", "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\n"));
            std::fs::write(&path, raw).unwrap();
            path
        };
        message(&root, 1, "boss@example.org", "Mon, 26 Oct 2026 09:00:00 +0100");
        let newest = message(&root, 2, "boss@example.org", "Tue, 27 Oct 2026 09:00:00 +0100");
        let mut copy = std::fs::read(&newest).unwrap();
        std::fs::write(all.join("cur").join(format!("1777000003.U7-3.sioul{}2,S", maildir::INFO)), &copy).unwrap();
        // The same UID from someone who is not its organizer, newer still.
        copy = String::from_utf8(copy).unwrap().replace("boss@example.org>", "eve@example.org>").replace("invite-2@", "invite-4@").replace("27 Oct", "28 Oct").into_bytes();
        std::fs::write(root.join("cur").join(format!("1777000004.U7-4.sioul{}2,S", maildir::INFO)), &copy).unwrap();
        let roots = [sioul_core::mailindex::Root { account: format!("invitation-uid-{}", std::process::id()), path: root.clone(), folders: Vec::new() }];
        let shared = Shared::default();
        *shared.loaded.lock().unwrap() = Some(Arc::new(sioul_core::links::Loaded { mail: sioul_core::mailindex::MailIndex::build_ranked(&roots).into(), ..Default::default() }));
        maildir::parses_reset();
        assert_eq!(invitation_of(&shared, &file.display().to_string()), newest.display().to_string());
        assert_eq!(maildir::parses(), 0, "no message read");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&calendar.dir);
        if let Some(dir) = sioul_core::mailcache::account_dir(&roots[0].account) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// The reader's box of an invitation the organizer changed then
    /// cancelled, as Nextcloud sends them (its shape read from real ones, 10
    /// December 2026; addresses and words invented): the first REQUEST
    /// (no SEQUENCE), its update (SEQUENCE 1) and the CANCEL (SEQUENCE 2),
    /// each `text/calendar; name=event.ics` beside the text. Before the
    /// cancellation, the first says it changed and the update stands; after
    /// it, both say the meeting was cancelled, and so offer no answer (the
    /// note). A stranger's CANCEL of the same UID changes nothing. An answer
    /// to that meeting, read once it is gone from every calendar, says who
    /// answered what and that it is no longer there, never nothing (the
    /// invitations run of 10 December 2026: no box at all).
    #[test]
    fn an_invitation_cancelled_since_says_so_and_an_answer_to_a_gone_meeting_too() {
        sioul_core::config::stand_ins_only();
        let root = sioul_core::config::data_dir().join(format!("invitation-since-{}", std::process::id()));
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let uid = format!("since-{}", std::process::id());
        let calendar = |method: &str, sequence: &str, from_organizer: &str| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sabre//Sabre VObject 4.5.6//EN\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:{uid}\r\n{sequence}\
                 DTSTART:20990115T090000Z\r\nDTEND:20990115T093000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:{from_organizer}\r\n\
                 ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@example.net\r\nDTSTAMP:20261210T132924Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            )
        };
        let message = |n: u32, date: &str, ics: &str| {
            let method = ics.lines().find_map(|l| l.strip_prefix("METHOD:")).unwrap_or("REQUEST").trim().to_string();
            let path = root.join("cur").join(format!("17960000{n:02}.U9-{n}.sioul{}2,S", maildir::INFO));
            let raw = format!(
                "Message-ID: <since-{n}@cloud.example.org>\r\nFrom: Ana via Cloud <noreply@cloud.example.org>\r\nTo: sam@example.net\r\nDate: {date}\r\nSubject: Planning\r\n\
                 MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=m\r\n\r\n--m\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nAna invites you.\r\n\
                 --m\r\nContent-Type: text/calendar; method={method}; charset=\"utf-8\"; name=event.ics\r\nContent-Disposition: inline; filename=event.ics\r\n\r\n{ics}--m--\r\n"
            );
            std::fs::write(&path, raw).unwrap();
            path
        };
        let first = message(1, "Thu, 10 Dec 2026 13:29:24 +0000", &calendar("REQUEST", "", "ana@example.org"));
        let update = message(2, "Thu, 10 Dec 2026 13:49:51 +0000", &calendar("REQUEST", "SEQUENCE:1\r\n", "ana@example.org"));
        let account = format!("invitation-since-{}", std::process::id());
        let roots = || [sioul_core::mailindex::Root { account: account.clone(), path: root.clone(), folders: Vec::new() }];
        let shared = Shared::default();
        let index = |shared: &Shared| *shared.loaded.lock().unwrap() = Some(Arc::new(sioul_core::links::Loaded { mail: sioul_core::mailindex::MailIndex::build_ranked(&roots()).into(), ..Default::default() }));
        let view = |path: &Path| serde_json::from_str::<serde_json::Value>(&invitation(&shared, &path.display().to_string())).unwrap();
        let when = |at: i64| tr().date(&jiff::Timestamp::from_second(at).unwrap().to_zoned(sioul_core::zone::current()), false);
        index(&shared);
        assert_eq!(view(&first)["note"], say("invite-changed-since", &[("when", when(1_796_910_591))]), "changed by the update");
        assert_eq!(view(&update)["note"], "", "the update stands");
        assert_eq!(view(&update)["method"], "REQUEST");
        // A stranger who knows the UID cancels nothing.
        message(3, "Thu, 10 Dec 2026 13:55:00 +0000", &calendar("CANCEL", "SEQUENCE:5\r\n", "eve@example.org"));
        index(&shared);
        assert_eq!(view(&update)["note"], "", "a CANCEL from another organizer");
        message(4, "Thu, 10 Dec 2026 13:57:13 +0000", &calendar("CANCEL", "SEQUENCE:2\r\n", "ana@example.org"));
        index(&shared);
        let cancelled = say("invite-cancelled-since", &[("when", when(1_796_911_033))]);
        assert_eq!(view(&first)["note"], cancelled);
        assert_eq!(view(&update)["note"], cancelled);
        assert_eq!(view(&update)["known"], false, "in no calendar");
        // Sam's answer, read by the organizer once the meeting is gone: said, never nothing.
        let reply = root.join("cur").join(format!("1796000005.U9-5.sioul{}2,S", maildir::INFO));
        std::fs::write(
            &reply,
            format!(
                "Message-ID: <since-5@example.net>\r\nFrom: Sam Exemple <sam@example.net>\r\nTo: <ana@example.org>\r\nDate: Thu, 10 Dec 2026 13:39:02 +0000\r\nSubject: Maybe: Planning\r\n\
                 MIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=a\r\n\r\n--a\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nSam may come.\r\n\
                 --a\r\nContent-Type: text/calendar; method=REPLY; charset=utf-8\r\n\r\nBEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:{uid}\r\n\
                 DTSTART:20990115T090000Z\r\nDTEND:20990115T093000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:ana@example.org\r\nATTENDEE;PARTSTAT=TENTATIVE:mailto:sam@example.net\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n--a--\r\n"
            ),
        )
        .unwrap();
        let answer = view(&reply);
        assert_eq!(answer["method"], "REPLY");
        assert_eq!(answer["summary"], say("invite-replied-maybe", &[("who", "Sam Exemple".to_string()), ("title", "Planning".to_string())]));
        assert_eq!(answer["note"], tr().text("invite-replied-gone", None));
        assert_eq!(answer["known"], false);
        let _ = std::fs::remove_dir_all(&root);
        if let Some(dir) = sioul_core::mailcache::account_dir(&account) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A new card goes into the address book its form chose, kept as the
    /// last one made on this device and proposed the next time, after the
    /// book the list is filtered on when it can be written; a book that can
    /// only be read, or that is gone, is refused in words, nothing written
    /// (a card's book, 20 November 2026).
    #[test]
    fn a_new_card_goes_into_the_book_its_form_chose() {
        sioul_core::config::stand_ins_only();
        let home = vdir::create(Kind::Contacts, vdir::LOCAL, "Chosen book home", None, &[]).unwrap();
        let team = vdir::create(Kind::Contacts, vdir::LOCAL, "Chosen book team", None, &[]).unwrap();
        let place = |b: &Collection| format!("{}/{}", b.account, b.id);
        let edit = |book: &str| serde_json::json!({ "name": "Ada Exemple", "emails": [{ "label": "", "value": "ada@example.org" }], "book": book }).to_string();
        let cards = |b: &Collection| std::fs::read_dir(&b.dir).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "vcf")).count();
        let shared = Shared::default();
        let made = write_contact(&shared, "", &edit(&place(&team))).unwrap();
        assert_eq!(made.parent(), Some(team.dir.as_path()), "written into the book named");
        assert!(std::fs::read_to_string(&made).unwrap().contains("FN:Ada Exemple"));
        assert_eq!(crate::work::contact_book(&shared), place(&team), "kept as the last book used here");
        assert_eq!(new_contact_book(&shared), place(&team), "proposed the next time");
        // The list filtered on one book that can be written: that one first.
        shared.pim.lock().unwrap().filter.books = vec![place(&home)];
        assert_eq!(new_contact_book(&shared), place(&home), "the book the list shows");
        // Changed, the card stays in its book, whatever the edit names.
        let changed = serde_json::json!({ "name": "Ada Exemple-Martin", "book": place(&home) }).to_string();
        assert_eq!(write_contact(&shared, &made.display().to_string(), &changed).unwrap(), made, "a card that exists stays where it is");
        // A book that can only be read: refused, said with its name, nothing written.
        let state_path = home.state_path();
        let mut state = vdir::State::load(&state_path);
        state.read_only = true;
        state.save(&state_path).unwrap();
        let before = cards(&home);
        let label = home.label(&load_config(), tr());
        assert_eq!(write_contact(&shared, "", &edit(&place(&home))).err(), Some(say("contact-book-closed", &[("book", label)])));
        assert_eq!(cards(&home), before, "nothing written");
        assert_eq!(new_contact_book(&shared), place(&team), "a filter on a book that can only be read: the last one used");
        // A book gone.
        assert_eq!(write_contact(&shared, "", &edit("local/no-such-book")).err(), Some(tr().text("contact-book-gone", None)));
        let _ = std::fs::remove_dir_all(&home.dir);
        let _ = std::fs::remove_dir_all(&team.dir);
        let _ = std::fs::remove_file(&state_path);
    }

    /// Journeys J1: a journey of an appointment in an agenda someone else shares with the
    /// person goes to the person's calendar for new events, as one Google's or one read only.
    #[test]
    fn a_journey_of_a_shared_agenda_goes_to_the_person_s_own_calendar() {
        let stays = sioul_core::anchors::leg_stays_in;
        assert!(stays(false, true, false, false));
        assert!(!stays(false, true, false, true), "someone else's shared agenda");
        assert!(!stays(true, true, false, false) && !stays(false, true, true, false) && !stays(false, false, false, false));
    }

    /// Journeys J2: a journey asked with no way, or a way that is none, is refused before
    /// anything is read or written; a way for an event that is gone says so.
    #[test]
    fn a_journey_needs_its_way_and_its_event() {
        assert_eq!(journey_change("/nowhere/gone.ics", r#"{"side":"before","way":"rocket"}"#).err(), Some(tr().text("journey-no-way", None)));
        assert_eq!(journey_change("/nowhere/gone.ics", r#"{"side":"before","way":"bike","start":"2096-10-02T08:30","end":"2096-10-02T08:55"}"#).err(), Some(tr().text("leg-gone", None)));
    }

    /// Journeys J2, the success path (review 21): « Aller et retour » by bike makes two
    /// journeys in one change (one Undo), each with its way and its side; a journey back
    /// across midnight is taken.
    #[test]
    fn a_journey_there_and_back_is_one_change_and_may_cross_midnight() {
        let (calendar, doctor, _bus) = doctor_and_bus("journey-both");
        let key = doctor.display().to_string();
        let asked = r#"{"side":"before","way":"bike","start":"2099-10-29T13:40","end":"2099-10-29T14:00","both":true,"return_start":"2099-10-29T14:30","return_end":"2099-10-29T14:50"}"#;
        let (change, line) = journey_change(&key, asked).unwrap();
        assert_eq!(change.made.len(), 2, "there and back in one change");
        assert!(change.made.iter().all(|(_, t)| sioul_core::anchors::way_of(t) == Some(sioul_core::anchors::Way::Bike)));
        let sides: Vec<_> = change.made.iter().map(|(_, t)| sioul_core::anchors::parse(t).map(|a| a.side)).collect();
        assert_eq!(sides, [Some(sioul_core::anchors::Side::Before), Some(sioul_core::anchors::Side::After)]);
        assert!(!line.is_empty());
        let night = r#"{"side":"after","way":"car","start":"2099-10-29T23:55","end":"2099-10-30T00:15","both":false,"return_start":"","return_end":""}"#;
        let (late, _) = journey_change(&key, night).unwrap();
        assert_eq!(late.made.len(), 1, "a journey across midnight is taken");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Journeys J2: a journey's pill writes its way on the journey alone; an event that is
    /// no journey and a meeting with others are refused, nothing written.
    #[test]
    fn a_journey_s_way_is_written_on_a_journey_alone() {
        let journey = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:j\r\nDTSTART:20961002T083000Z\r\nDTEND:20961002T085500Z\r\nSUMMARY:Trajet\r\nRELATED-TO;RELTYPE=PARENT:appt\r\nX-SIOUL-ANCHOR;GAP=PT5M:BEFORE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let biked = journey_way_text(journey, sioul_core::anchors::Way::Bike, &[]).unwrap();
        assert_eq!(sioul_core::anchors::way_of(&biked), Some(sioul_core::anchors::Way::Bike));
        let plain = journey.replace("RELATED-TO;RELTYPE=PARENT:appt\r\nX-SIOUL-ANCHOR;GAP=PT5M:BEFORE\r\n", "");
        assert_eq!(journey_way_text(&plain, sioul_core::anchors::Way::Bike, &[]).err(), Some(tr().text("leg-gone", None)));
        let meeting = journey.replace("SUMMARY:Trajet\r\n", "SUMMARY:Trajet\r\nORGANIZER:mailto:someone@example.org\r\nATTENDEE:mailto:other@example.org\r\n");
        assert_eq!(journey_way_text(&meeting, sioul_core::anchors::Way::Car, &[]).err(), Some(tr().text("journey-meeting", None)));
    }

    /// Journeys J5: the person answers a journey asked of them, yes or not this time, with its
    /// instant; a journey asking someone else is refused, nothing written.
    #[test]
    fn the_person_answers_a_drive_asked_of_them_alone() {
        let zone = TimeZone::UTC;
        let journey = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:j\r\nDTSTART:20961002T083000Z\r\nDTEND:20961002T085500Z\r\nSUMMARY:Trajet\r\nRELATED-TO;RELTYPE=PARENT:appt\r\nX-SIOUL-ANCHOR;GAP=PT5M:BEFORE\r\nX-SIOUL-TAKEN-BY;CN=Me;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let own = vec!["me@example.org".to_string()];
        let yes = drive_answered(journey, true, 4_000_000_000, &own, &zone).unwrap();
        let driver = sioul_core::anchors::driver_of(&yes, &zone).unwrap();
        assert_eq!((driver.answer, driver.since), (sioul_core::holders::Answer::Accepted, Some(4_000_000_000)));
        let no = drive_answered(journey, false, 4_000_000_000, &own, &zone).unwrap();
        assert_eq!(sioul_core::anchors::driver_of(&no, &zone).map(|d| d.answer), Some(sioul_core::holders::Answer::Declined));
        assert!(drive_answered(journey, true, 4_000_000_000, &["other@example.org".to_string()], &zone).is_err(), "asked of someone else");
    }
}
