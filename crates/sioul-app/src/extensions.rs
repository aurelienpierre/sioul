// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Extensions in the window (docs/extensions.md): Settings ▸ Extensions,
//! each extension's runs, and the sign-in page it asks for.
//!
//! - **The page** (`page`): what the manifest offers, each with what
//!   it brings, the sites it talks to and whether it keeps a sign-in, before
//!   anything is enabled; then Enable, Sign in…, its state and last problem
//!   in one sentence, Disable, Remove (keeping its agendas or not). Opening
//!   it reads the manifest; so does a day passed while one is enabled
//!   (`tick`); nothing else does.
//! - **An update** that asks for no more than the version in use (no other
//!   host, no new sign-in) is taken when the manifest is read; one that asks
//!   for more waits for the person's yes (`accept`).
//! - **The runs**: an extension enabled here and signed in refreshes when
//!   Sioul starts, then every three hours while the window runs (`tick`),
//!   and in the phone's background step (`background_step`); never two of
//!   the same at once, in one process (`RUNNING`) or across a phone's two
//!   (the window's and the background service's: `run_lock`); never on the
//!   window's thread.
//! - **The sign-in page** (`show_page`): on a computer the window's
//!   SignInWindow.qml, on Android SignIn.java; the address returned comes
//!   back through `returned`.
//! - **The agendas** an extension brings (a pupil's timetable each) go into
//!   calendars of the person's own, one each, chosen on this page
//!   (`choose_calendar`, kept in the shared settings: `[extensions.calendars]`),
//!   through the agendas' door (`sioul_core::extensions::door`: the agenda's
//!   own door for events, its events marked as the extension's); the
//!   calendar's server carries them to every device and to whom it is shared
//!   with. A device whose fetch is older than another's writes nothing
//!   (`availability::may_write`, `devices::mirror_writers`).
//! - **The sets of contacts** an extension brings (a business's clients) go
//!   into address books of the person's own, one each, chosen on this page
//!   as a calendar is (`choose_book`, `[extensions.addressbooks]`), through
//!   the contacts' door (`sioul_core::extensions::cards`: each card bound to
//!   its person by a mark, additively, never deleted), under the same
//!   freshest-fetch rule. Remove leaves every card where it is.
//! - **The sets of tasks** an extension brings (GitHub's issues assigned to
//!   the person) go into task lists of the person's own, one each, chosen on
//!   this page or "Not brought" (`choose_list`, `[extensions.lists]`), through
//!   the tasks' door (`sioul_core::extensions::tasks`: each task bound to its
//!   item by a mark, or adopted by its link, the service's state followed only
//!   when it changes, never deleted), under the same freshest-fetch rule.
//!   Remove leaves every task where it is.
//! - **The invoices** an extension brings (a service's customer invoices) are
//!   kept as external invoices in Budgets ▸ Invoices (`take_in_invoices`,
//!   `sioul_core::invoice::external`), each file fetched by Sioul's host
//!   itself under the manifest's hosts (`sioul_sync::extensions::files`), a
//!   file not fetched asked again at the next refresh (`Installed::wanted`),
//!   two hundred at a time in turn until every invoice has its own;
//!   a reply with more to hand, or files kept while others are still
//!   wanted, runs again a minute later, twenty times in a
//!   row at most (`Installed::more`).

use crate::backend::{QtThread, load_config, say, tr};
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use sioul_core::extensions::manifest::{CredField, FieldWords, Grants, Manifest, Offer};
use sioul_core::extensions::tasks as listed_tasks;
use sioul_core::extensions::{cards, door, lists, origin};
use sioul_core::extensions::reply::{self, AgendaReply, ContactSet, InvoiceItem, InvoiceSet, ProblemKind, RefreshReply, SignInReply};
use sioul_core::extensions::state::{self, Brought, BroughtInvoices, BroughtMoney, BroughtSet, BroughtTasks, Installed, State};
use sioul_sync::extensions::{self as store, Asked, Call, Real, SignInPage, engine::Outcome};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// Every three hours.
const EVERY: i64 = 3 * 3600;
/// The manifest read once a day while an extension is enabled.
const DAILY: i64 = 24 * 3600;
/// A reply with more to hand (`reply::RefreshReply::more`) runs again a minute later.
const MORE_WAIT: i64 = 60;
/// The most invoices' files one refresh fetches: the others are asked for again at the next.
const MOST_FILES: usize = 100;

/// The manifest last read here, and where from; or why it was not.
struct Listed {
    address: String,
    manifest: Option<Manifest>,
    problem: Option<String>,
    /// The address is a file on this device that was not there when it was read (`list_why`).
    missing: bool,
}

static LISTED: Mutex<Option<Listed>> = Mutex::new(None);
/// The private lists last read here, by their addresses (`State::lists`,
/// docs/extensions.md, "Private lists"): each read from its own origin,
/// its offers that stand alone kept (`lists::standing`).
static PRIVATE: Mutex<BTreeMap<String, Listed>> = Mutex::new(BTreeMap::new());
/// A private list's address pasted on the page and read before it is
/// trusted, for the person to see where it comes from and what it offers.
static PREVIEW: Mutex<Option<Preview>> = Mutex::new(None);

/// A pasted list, as read before it is trusted (`preview_list`).
#[derive(Debug, Clone, Default)]
struct Preview {
    address: String,
    /// Being read now.
    reading: bool,
    /// The names of what it offers, in Sioul's language.
    names: Vec<String>,
    /// Why it cannot be trusted, a message's key; none when it read.
    problem: Option<&'static str>,
}
/// The extensions running now, by id: never two calls of one at once.
static RUNNING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// The extensions refreshed since this process started ("when Sioul starts").
static STARTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// When each extension last ran in this process, whether or not its record
/// could be written: a record that cannot be written (a full disk) never
/// makes it run again before three hours.
static ATTEMPTED: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());
/// The manifest being read.
static READING: Mutex<bool> = Mutex::new(false);
/// When the window's minute last tried to read the manifest.
static TRIED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Whether an extension enabled here may be refreshed now, as far as its
/// sign-in goes: one that keeps a sign-in (a redirect's or a credentials
/// form's: `Offer::signs_in`) once signed in on this device, and until a
/// sign-in problem with a reply that brought nothing (`signs_out`); one that
/// keeps none, always.
fn may_run(installed: &Installed) -> bool {
    installed.signed_in || !installed.offer.signs_in()
}

fn french() -> bool {
    tr().language().starts_with("fr")
}

/// The extensions that put something into a calendar or a task list
/// (`place`, "account/id"), one sentence for each, naming it and its sets
/// (Agenda ⚙'s card, Tasks ⚙ ▸ Task lists, the removal card: 10 December
/// 2026, a list on a server made for an extension's set, whose window said
/// nothing of it). Read from the shared settings (`[extensions.calendars]`,
/// `[extensions.lists]`), the names from this device's record of its
/// extensions (`installed`), in French when `fr`; one this device does not
/// hold is named by its id, a set by its id when no name was kept.
pub(crate) fn filling(config: &sioul_core::config::Config, installed: &State, place: &str, fr: bool) -> Vec<String> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (chosen, agendas) in [(&config.extensions.calendars, true), (&config.extensions.lists, false)] {
        for key in chosen.iter().filter(|(_, at)| at.as_str() == place).map(|(key, _)| key) {
            let Some((extension, set)) = key.split_once('/') else { continue };
            let kept = installed.get(extension).and_then(|i| if agendas { i.agendas.iter().find(|a| a.id == set).map(|a| a.name.clone()) } else { i.tasks.iter().find(|t| t.id == set).map(|t| t.name.clone()) });
            let name = kept.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| set.to_string());
            by.entry(extension.to_string()).or_default().push(say("rule-quoted", &[("text", name)]));
        }
    }
    by.into_iter()
        .map(|(extension, sets)| {
            let name = installed.get(&extension).map(|i| i.offer.name.said(fr).to_string()).filter(|n| !n.trim().is_empty()).unwrap_or(extension);
            say("agenda-origin-extension", &[("extension", name), ("count", sets.len().to_string()), ("sets", sets.join(", "))])
        })
        .collect()
}

/// `filling` for the running language, from this device's record of its extensions.
pub(crate) fn filling_here(config: &sioul_core::config::Config, place: &str) -> Vec<String> {
    filling(config, &state::load(&state::path()), place, french())
}

// ---------------------------------------------------------------- the agendas' door

/// The agendas' door an extension's lessons go through: into the calendar
/// the person chose for each agenda, through the agenda's own door for
/// events (`door::take`), and out of every calendar on Remove (`door::take_out`).
/// A trait so that the runs' rules are tested without calendars.
pub(crate) trait AgendaDoor {
    /// An agenda's lessons written into the calendar at `place` ("account/id").
    fn take(&self, extension: &str, agenda: &AgendaReply, place: &str) -> Result<door::Done, door::Problem>;
    /// Every lesson of `extension` taken out of the person's calendars: how many, and how many refused.
    fn take_out(&self, extension: &str) -> (usize, usize);
}

/// The agendas' door itself.
pub(crate) struct Door;

/// Whether "Count these as my busy time" is offered for the agenda a
/// calendar is: not for another person's (a partner's, another parent's,
/// someone else's, `Whose::another_person`), whose events are never the
/// person's time.
fn busy_offered(calendar: &sioul_core::vdir::Collection, config: &sioul_core::config::Config) -> bool {
    !sioul_core::agendas::agenda_of(calendar, config).whose.another_person()
}

/// An extension agenda's busy mark when the person said none: its
/// suggestion, but free for another person's agenda (review of 3346ff96, 3):
/// their events are written as taking none of the person's time, for
/// whoever else reads the calendar (its server, a phone's own calendar app).
/// A choice the person made is kept and honoured (`busy_for`).
fn busy_default(calendar: &sioul_core::vdir::Collection, config: &sioul_core::config::Config, suggestion: bool) -> bool {
    busy_offered(calendar, config) && suggestion
}

/// Whether the agenda at `place` is another person's now, as the settings say.
pub(crate) fn another_persons(place: &str) -> bool {
    let Some(calendar) = door::calendar_at(place) else { return false };
    crate::backend::config_read().is_some_and(|c| !busy_offered(&calendar, &c))
}

/// "Whose it is" of the agenda at `place` changed, crossing between the
/// person's own and another person's (`was`: another person's before): each
/// extension agenda written into it whose extension this device runs (and
/// so writes back at once: `split_rewritable`) has its lessons taken out and
/// written again with its mark as it is now (`busy_default`), as
/// `choose_busy` does; a lesson's mark is not part of its hash, so a refresh
/// alone would leave them. The others are left as they are, a line in their
/// log (second review, 1): taking them out from a device that never writes
/// them back would empty that calendar on every device until the one that
/// runs the extension refreshes. Their old mark is read only by the
/// calendar's server, a phone's own calendar app and a Sioul 0.1.0; an
/// updated Sioul decides by whose the agenda is, whatever the mark says.
pub(crate) fn whose_changed(qt: &QtThread, place: &str, was: bool) {
    if another_persons(place) == was {
        return;
    }
    let Some(config) = crate::backend::config_read() else { return };
    let (rewritten, left) = split_rewritable(&config.extensions.calendars, place, &state::load(&state::path()));
    for (id, agenda) in &left {
        let _ = state::append_log(&state::log_path(id), &[format!("{} sioul: agenda {agenda}: whose its calendar is changed; its lessons left as they are, this device not running the extension", jiff::Timestamp::now())]);
    }
    if rewritten.is_empty() {
        return;
    }
    let (qt, place) = (qt.clone(), place.to_string());
    crate::spawn_named("extensions", move || {
        let Some(calendar) = door::calendar_at(&place) else { return };
        let mut refreshed = BTreeSet::new();
        for (id, agenda) in rewritten {
            let (removed, refused) = door::take_out_of(&calendar, &id, &agenda);
            let _ = state::append_log(&state::log_path(&id), &[format!("{} sioul: agenda {agenda}: whose its calendar is changed; {removed} lessons taken out to rewrite their busy state, {refused} refused", jiff::Timestamp::now())]);
            if refreshed.insert(id.clone()) {
                refresh(Some(&qt), &id);
            }
        }
    });
}

/// The extension agendas written into `place` (`[extensions.calendars]`, the
/// same on every device), by (extension, agenda): first those whose
/// extension this device runs, installed, enabled, and signed in or needing
/// no sign-in (`installed`, this device's own), so that a refresh writes
/// their lessons back at once; then the others, never taken out from here.
fn split_rewritable(calendars: &BTreeMap<String, String>, place: &str, installed: &State) -> (Vec<(String, String)>, Vec<(String, String)>) {
    calendars
        .iter()
        .filter(|(_, p)| p.as_str() == place)
        .filter_map(|(key, _)| key.split_once('/').map(|(e, a)| (e.to_string(), a.to_string())))
        .partition(|(id, _)| installed.get(id).is_some_and(|i| i.enabled && !i.leaving && (i.signed_in || !i.offer.signs_in())))
}

/// Whose the calendar at `place` is, in words, for an extension's agenda
/// line (24 November 2026): "Lessons is your own agenda.", "Lessons is
/// Sam's agenda.", "… made by a program."; for another person's,
/// that its events tell the person nothing. Said in Agenda ⚙ ▸ Your agendas
/// or in the form that made it, never chosen here.
fn whose_line(agenda: &sioul_core::agendas::Agenda, label: &str) -> String {
    use sioul_core::agendas::Whose;
    let calendar = ("calendar", label.to_string());
    let said = match agenda.whose {
        whose if whose != Whose::Yours && whose != Whose::Shared && !agenda.person.trim().is_empty() => say("extension-agenda-whose-person", &[calendar, ("person", agenda.person.clone())]),
        whose => say("extension-agenda-whose", &[calendar, ("whose", whose.id().to_string())]),
    };
    if agenda.whose.another_person() { format!("{said} {}", say("extension-agenda-theirs", &[])) } else { said }
}

impl AgendaDoor for Door {
    fn take(&self, extension: &str, agenda: &AgendaReply, place: &str) -> Result<door::Done, door::Problem> {
        let Some(calendar) = door::calendar_at(place) else { return Err(door::Problem::CalendarGone) };
        let cancelled = |title: &str| say("extension-event-cancelled", &[("title", title.to_string())]);
        let words = door::Words { cancelled: &cancelled, from: say("extension-event-from-line", &[("name", sioul_core::extensions::category(extension))]) };
        // Each lesson's mark from its agenda's own choice (`[extensions.busy]`, which its calendar's
        // switch in Your agendas writes for every agenda in it), else the extension's suggestion,
        // another person's agenda free (`busy_default`): as a Sioul 0.1.0 writes it, so that its
        // calendar's server, a phone's own calendar app and an older Sioul read the same. Never the
        // calendar's own value (review of edef0091, F7): a pupil's lessons say nothing of the
        // person's own events in that calendar, and nothing is written to the settings or the
        // server here.
        let busy = crate::backend::config_read().map_or(agenda.busy, |c| c.extensions.busy_for(extension, &agenda.id, busy_default(&calendar, &c, agenda.busy)));
        door::take(extension, agenda, &calendar, &words, busy)
    }

    fn take_out(&self, extension: &str) -> (usize, usize) {
        door::take_out(extension)
    }
}

fn door() -> Door {
    Door
}

/// What the freshest-view rule knows an extension's agendas by, in each device's sealed entry.
fn writer_key(id: &str) -> String {
    format!("extension:{id}")
}

/// Whether this device may write the agendas of `id` from a fetch made at
/// `fetched`: when no other device last wrote them from a later one.
fn may_write(id: &str, fetched: i64) -> bool {
    let others = crate::devices::entries().map(|(own, all)| sioul_sync::devices::mirror_writers(&all, &own, &writer_key(id), now())).unwrap_or_default();
    sioul_core::availability::may_write(Some((fetched, fetched)), others)
}

/// What this device wrote the agendas of `id` from, in its sealed entry.
fn note_written(id: &str, fetched: i64) {
    let Some((_, vault)) = crate::share::vault() else { return };
    let path = sioul_sync::devices::own_path(&sioul_core::config::state_dir());
    let _ = sioul_sync::devices::change(&path, vault.as_ref().map(|(folder, key)| (folder.as_path(), key)), |entry| {
        entry.mirrors.insert(writer_key(id), fetched);
    });
}

/// A refresh's agendas taken in through `door` when `write` (this device's
/// fetch is the freshest), each into the calendar `chosen` names for it,
/// none written while no calendar is chosen. What each agenda is now (its
/// lessons, its calendar, when read: only when written here, R3; its
/// problem: "choose", or the door's word), and the log's lines, fixed words
/// and ids alone.
pub(crate) fn take_in(door: &dyn AgendaDoor, extension: &str, reply: &RefreshReply, write: bool, chosen: &dyn Fn(&str) -> Option<String>, fetched: i64) -> (Vec<Brought>, Vec<String>) {
    let (mut brought, mut log) = (Vec::new(), Vec::new());
    for agenda in &reply.agendas {
        let mut now = Brought { id: agenda.id.clone(), name: agenda.name.clone(), events: agenda.events, busy: agenda.busy, ..Brought::default() };
        match chosen(&agenda.id) {
            None => {
                now.problem = Some("choose".into());
                log.push(format!("agenda {}: {} lessons, waiting for a calendar to be chosen", agenda.id, agenda.events));
            }
            Some(place) if !write => now.calendar = place,
            Some(place) => {
                match door.take(extension, agenda, &place) {
                    Ok(done) => {
                        now.events = done.lessons;
                        now.read = fetched;
                        if done.refused > 0 || done.clash > 0 {
                            now.problem = Some("refused".into());
                        }
                        log.push(format!("agenda {}: {} lessons; {} written, {} taken out, {} unchanged, {} refused, {} names taken", agenda.id, done.lessons, done.written, done.removed, done.unchanged, done.refused, done.clash));
                    }
                    Err(problem) => {
                        now.problem = Some(problem.word().into());
                        log.push(format!("agenda {}: nothing written: {}", agenda.id, problem.word()));
                    }
                }
                now.calendar = place;
            }
        }
        brought.push(now);
    }
    (brought, log)
}

/// The record's agendas once `now` is taken in: each agenda named now
/// updated (when it was read and where it went kept from before when not
/// written now), those named before and not now kept as they were (a pupil
/// gone stays listed), `state::MOST_KEPT` at most.
fn merged(before: &[Brought], now: Vec<Brought>) -> Vec<Brought> {
    let mut out: Vec<Brought> = now
        .into_iter()
        .map(|mut agenda| {
            if let Some(old) = before.iter().find(|b| b.id == agenda.id) {
                if agenda.read == 0 {
                    agenda.read = old.read;
                }
                if agenda.calendar.is_empty() && agenda.problem.as_deref() != Some("choose") {
                    agenda.calendar = old.calendar.clone();
                }
            }
            agenda
        })
        .collect();
    for old in before {
        if !out.iter().any(|b| b.id == old.id) {
            out.push(old.clone());
        }
    }
    out.truncate(state::MOST_KEPT);
    out
}

/// The calendar each agenda of `extension` goes into, as the shared settings
/// say (`[extensions.calendars]`); none for any when the settings do not
/// read (absence proves nothing: nothing is written then).
fn chosen_calendars(extension: &str) -> Option<BTreeMap<String, String>> {
    crate::backend::config_read().map(|config| chosen_in(&config.extensions.calendars, extension))
}

/// The address book each set of contacts of `extension` goes into, as the
/// shared settings say (`[extensions.addressbooks]`); none when they do not read.
fn chosen_books(extension: &str) -> Option<BTreeMap<String, String>> {
    crate::backend::config_read().map(|config| chosen_in(&config.extensions.addressbooks, extension))
}

/// The entries of one of `[extensions]`'s maps for `extension`, by agenda or set.
fn chosen_in(map: &BTreeMap<String, String>, extension: &str) -> BTreeMap<String, String> {
    let prefix = format!("{extension}/");
    map.iter().filter_map(|(key, place)| Some((key.strip_prefix(&prefix)?.to_string(), place.clone()))).collect()
}

// ---------------------------------------------------------------- the contacts' door

/// The contacts' door an extension's sets go through: into the address book
/// the person chose for each set (`cards::take`). A trait so that the runs'
/// rules are tested without address books.
pub(crate) trait ContactsDoor {
    /// A set's people written into the address book at `place` ("account/id").
    fn take_contacts(&self, extension: &str, set: &ContactSet, place: &str) -> Result<cards::Done, cards::Problem>;
}

impl ContactsDoor for Door {
    fn take_contacts(&self, extension: &str, set: &ContactSet, place: &str) -> Result<cards::Done, cards::Problem> {
        let Some(book) = cards::book_at(place) else { return Err(cards::Problem::BookGone) };
        // Numbers without their country read as the Contacts settings say; the
        // person's cards judged by the lists of who may reach them, as they stand.
        let config = load_config();
        // The people let go (a card deleted in Sioul, on any device, from a set that lets go): passed over.
        // A set of the person's clients is also found by proof in their other address books
        // (docs/extensions.md, "Where contacts go"): one card for a client wherever it is kept.
        let also = if set.clients { cards::other_books(&book) } else { Vec::new() };
        let done = cards::take_among(extension, set, &book, &also, sioul_core::reach::region(&config), &cards::Trust::load(&config), &config.extensions.let_go)?;
        // Its people made clients when the set says so and the person did not take it back (docs/clients.md).
        sioul_core::clients::extension::after_set(&config, extension, set, &done.cards);
        Ok(done)
    }
}

/// A refresh's sets of contacts taken in through `door` when `write` (this
/// device's fetch is the freshest), each into the address book `chosen`
/// names for it, none written while no book is chosen. What each set is now
/// (its people, its book, when read: only when written here; its problem:
/// "choose", "refused", or the door's word), and the log's lines, fixed
/// words and ids alone.
pub(crate) fn take_in_contacts(door: &dyn ContactsDoor, extension: &str, reply: &RefreshReply, write: bool, chosen: &dyn Fn(&str) -> Option<String>, fetched: i64) -> (Vec<BroughtSet>, Vec<String>) {
    let (mut brought, mut log) = (Vec::new(), Vec::new());
    for set in &reply.contacts {
        let mut now = BroughtSet { id: set.id.clone(), name: set.name.clone(), people: set.people.len(), clients: set.clients, ..BroughtSet::default() };
        match chosen(&set.id) {
            None => {
                now.problem = Some("choose".into());
                log.push(format!("contacts {}: {} people, waiting for an address book to be chosen", set.id, set.people.len()));
            }
            Some(place) if !write => now.book = place,
            Some(place) => {
                match door.take_contacts(extension, set, &place) {
                    Ok(done) => {
                        now.read = fetched;
                        now.recognised = done.recognised;
                        // The cards it holds, whatever the reply held: a set may hand only who changed.
                        now.people = done.held;
                        if done.refused > 0 || done.clash > 0 {
                            now.problem = Some("refused".into());
                        }
                        log.push(format!(
                            "contacts {}: {} people; {} made, {} found and bound, {} completed, {} unchanged, {} recognised and left as they are, {} let go, {} in a book read only, {} refused, {} names taken",
                            set.id, done.people, done.made, done.bound, done.updated, done.unchanged, done.recognised, done.let_go, done.left, done.refused, done.clash
                        ));
                    }
                    Err(problem) => {
                        now.problem = Some(problem.word().into());
                        log.push(format!("contacts {}: nothing written: {}", set.id, problem.word()));
                    }
                }
                now.book = place;
            }
        }
        brought.push(now);
    }
    (brought, log)
}

/// The record's sets once `now` is taken in, as `merged` does the agendas':
/// each set named now updated (when it was read and where it went kept from
/// before when not written now), those named before and not now kept as
/// they were, `state::MOST_KEPT` at most.
fn merged_sets(before: &[BroughtSet], now: Vec<BroughtSet>) -> Vec<BroughtSet> {
    let mut out: Vec<BroughtSet> = now
        .into_iter()
        .map(|mut set| {
            if let Some(old) = before.iter().find(|b| b.id == set.id) {
                if set.read == 0 {
                    set.read = old.read;
                    set.recognised = old.recognised;
                }
                if set.book.is_empty() && set.problem.as_deref() != Some("choose") {
                    set.book = old.book.clone();
                }
            }
            set
        })
        .collect();
    for old in before {
        if !out.iter().any(|b| b.id == old.id) {
            out.push(old.clone());
        }
    }
    out.truncate(state::MOST_KEPT);
    out
}

// ---------------------------------------------------------------- the invoices

/// The invoices' door an extension's set goes through: its files fetched by
/// Sioul's host, the set kept as external invoices in the invoices' folder.
/// A trait so that the runs' rules are tested without the network.
pub(crate) trait InvoicesDoor {
    /// Whether the file of `item` is still to fetch (`external::wants_file`).
    fn wants(&self, extension: &str, item: &InvoiceItem) -> bool;
    /// The file at `url`, fetched under the manifest's `hosts` (`store::files::fetch`).
    fn fetch(&self, url: &str, hosts: &BTreeSet<String>) -> Result<Vec<u8>, store::files::Refusal>;
    /// The set taken in (`external::take_in`).
    fn take_invoices(&self, extension: &str, set: &InvoiceSet, files: &BTreeMap<String, Vec<u8>>) -> Result<sioul_core::invoice::external::Taken, String>;
    /// The service's ids of the invoices kept here without their file, in order (`external::without_file`).
    fn without_file(&self, extension: &str) -> Vec<String>;
    /// How many external invoices of the extension are kept.
    fn kept(&self, extension: &str) -> usize;
}

impl InvoicesDoor for Door {
    fn wants(&self, extension: &str, item: &InvoiceItem) -> bool {
        sioul_core::invoice::external::wants_file(&sioul_core::invoice::folder(), extension, item)
    }

    fn fetch(&self, url: &str, hosts: &BTreeSet<String>) -> Result<Vec<u8>, store::files::Refusal> {
        store::files::fetch(url, hosts)
    }

    fn take_invoices(&self, extension: &str, set: &InvoiceSet, files: &BTreeMap<String, Vec<u8>>) -> Result<sioul_core::invoice::external::Taken, String> {
        let taken = sioul_core::invoice::external::take_in(&sioul_core::invoice::folder(), extension, set, files);
        if taken.as_ref().is_ok_and(|t| t.written + t.removed + t.marked_gone > 0) {
            sioul_core::changes::said(sioul_core::changes::Kind::Issued);
        }
        taken
    }

    fn without_file(&self, extension: &str) -> Vec<String> {
        sioul_core::invoice::external::without_file(&sioul_core::invoice::folder(), extension)
    }

    fn kept(&self, extension: &str) -> usize {
        sioul_core::invoice::external::of_extension(&sioul_core::invoice::folder(), extension).len()
    }
}

/// The invoices the service gives no file for, by its ids (`state::Installed::no_file`).
type NoFiles = BTreeMap<String, sioul_core::invoice::external::NoFile>;

/// The invoices kept here without their file (`missing`) but those the
/// service gives none for, while they rest (`external::NoFile::rests`).
fn to_ask(missing: Vec<String>, no_file: &NoFiles, now: i64) -> Vec<String> {
    missing.into_iter().filter(|id| !no_file.get(id).is_some_and(|n| n.rests(now))).collect()
}

/// What taking a refresh's invoices in came to: the set as last seen here,
/// the ids whose files are still wanted, whether to ask for them a minute
/// later (`more`), and the log's lines (fixed words, counts and the
/// refusals' words, never an address nor a number).
pub(crate) struct InvoicesTaken {
    pub brought: Option<BroughtInvoices>,
    pub wanted: Vec<String>,
    /// The invoices the service gives no file for (`external::no_files`), which rest some weeks.
    pub no_file: NoFiles,
    /// Files were kept now and others are still wanted: a long history's
    /// come one refresh after the other. Never when none was kept, so that
    /// files the service refuses wait for the ordinary rhythm.
    pub more: bool,
    pub log: Vec<String>,
}

/// A refresh's readings (`brings = ["readings"]`, docs/health.md, « Your
/// watch's readings »): each day kept in the record in `dir`
/// (`readings::record_in`: never over a day the person corrected or
/// deleted), read by extension `id`; then today's morning weighed on the
/// day's file at `today_path` (the preset J.4, `readings::weigh`), as the
/// settings say it (`preset`, none when they do not read: nothing set). Only
/// when this device may write what it fetched. The lines for its log, never
/// a value.
pub(crate) fn take_in_readings(dir: &std::path::Path, today_path: &std::path::Path, id: &str, reply: &RefreshReply, write: bool, preset: Option<(bool, bool)>, now: &jiff::Zoned) -> Vec<String> {
    if reply.readings.is_empty() || !write {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut kept = 0;
    for day in &reply.readings {
        match sioul_core::readings::record_in(dir, &day.reading(id)) {
            Ok(true) => kept += 1,
            Ok(false) => {}
            Err(why) => lines.push(format!("readings: {}: not kept: {why}", day.day)),
        }
    }
    lines.push(format!("readings: {} days handed, {kept} kept anew", reply.readings.len()));
    let Some(preset) = preset else { return lines };
    // Read, weighed and written under the file's lock, so that a tap saved meanwhile is seen (R-RL-2).
    let weighed = sioul_core::filelock::with_lock(today_path, || -> Result<Option<String>, String> {
        let mut today = sioul_core::today::Today::load(today_path, now.date());
        if !sioul_core::readings::weigh(&mut today, dir, preset, now) {
            return Ok(None);
        }
        Ok(Some(match today.save(today_path) {
            Ok(_) => format!("readings: today weighed: {}", today.watch.split(' ').nth(1).unwrap_or_default()),
            Err(why) => format!("readings: today weighed, not kept: {why}"),
        }))
    });
    match weighed {
        Ok(line) => lines.extend(line),
        Err(why) => lines.push(format!("readings: today not weighed: {why}")),
    }
    lines
}

/// The files a refresh asks for next: `changed` first (the service changed
/// them since the ones kept here), those not tried now before those tried;
/// then `missing`, every invoice kept without its file, in turn, from after
/// the last one tried of those asked before (`before`; of them all when none
/// was tried) and round again, `reply::MOST_WANTED` in all, half of them at
/// least left to `missing`: each has its turn however many the service
/// refuses, though fewer are tried than asked (`MOST_FILES`).
fn wanted_next(mut changed: Vec<String>, mut missing: Vec<String>, before: &[String], tried: &BTreeSet<String>) -> Vec<String> {
    // All tried at each refresh: no turn to take.
    if missing.len() > MOST_FILES
        && let Some(last) = before.iter().rev().find(|id| tried.contains(*id)).or(before.last())
    {
        let from = missing.partition_point(|id| sioul_core::invoice::external::id_order(id, last).is_le());
        missing.rotate_left(from);
    }
    changed.sort_by_key(|id| tried.contains(id));
    changed.truncate(reply::MOST_WANTED - missing.len().min(reply::MOST_WANTED / 2));
    let mut wanted = changed;
    let first: BTreeSet<String> = wanted.iter().cloned().collect();
    wanted.extend(missing.into_iter().filter(|id| !first.contains(id)));
    wanted.truncate(reply::MOST_WANTED);
    wanted
}

/// A refresh's invoices taken in through `door` when `write` (this device's
/// fetch is the freshest): first the files still to fetch, each by Sioul's
/// host under the accepted `grants`' hosts while they give GET, `MOST_FILES`
/// at most; then the set kept as external invoices. The files still wanted:
/// every invoice kept here without its file, `reply::MOST_WANTED` at a time
/// in turn (`wanted_next`), so that a long history's all come, but those the
/// service gives no file for (`no_file_before`), asked again after some
/// weeks. Without invoices in the reply, what was wanted stays wanted, or
/// what is still without its file when nothing was.
pub(crate) fn take_in_invoices(door: &dyn InvoicesDoor, extension: &str, grants: &Grants, reply: &RefreshReply, write: bool, fetched: i64, wanted_before: &[String], no_file_before: &NoFiles) -> InvoicesTaken {
    let Some(set) = &reply.invoices else {
        let wanted = if wanted_before.is_empty() { wanted_next(Vec::new(), to_ask(door.without_file(extension), no_file_before, fetched), &[], &BTreeSet::new()) } else { wanted_before.to_vec() };
        return InvoicesTaken { brought: None, wanted, no_file: no_file_before.clone(), more: false, log: Vec::new() };
    };
    let mut log = Vec::new();
    let mut brought = BroughtInvoices { id: set.id.clone(), name: set.name.clone(), kept: door.kept(extension), ..BroughtInvoices::default() };
    if !write {
        log.push(format!("invoices {}: {} handed, not written: another device's fetch is fresher", set.id, set.items.len()));
        return InvoicesTaken { brought: Some(brought), wanted: wanted_before.to_vec(), no_file: no_file_before.clone(), more: false, log };
    }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let mut tried: BTreeSet<String> = BTreeSet::new();
    // Those asked before first, in the order asked: their turn came (`wanted_next`).
    let turn: BTreeMap<&str, usize> = wanted_before.iter().enumerate().map(|(n, id)| (id.as_str(), n)).collect();
    let mut items: Vec<_> = set.items.iter().collect();
    items.sort_by_key(|item| turn.get(item.id.as_str()).copied().unwrap_or(usize::MAX));
    for item in items.into_iter().filter(|i| door.wants(extension, i)) {
        let Some(file) = &item.file else { continue };
        if tried.len() >= MOST_FILES {
            break;
        }
        tried.insert(item.id.clone());
        // The host's fetch is a GET without the sign-in's token; still never
        // given to an offer whose accepted methods leave GET out.
        if !grants.methods.contains("GET") {
            *refused.entry("the methods accepted leave GET out".to_string()).or_default() += 1;
            continue;
        }
        match door.fetch(&file.url, &grants.hosts) {
            Ok(bytes) => {
                files.insert(item.id.clone(), bytes);
            }
            Err(refusal) => *refused.entry(refusal.to_string()).or_default() += 1,
        }
    }
    let wanted;
    let mut more = false;
    let mut no_file = no_file_before.clone();
    match door.take_invoices(extension, set, &files) {
        Ok(taken) => {
            brought.read = fetched;
            brought.kept = door.kept(extension);
            let missing = door.without_file(extension);
            no_file = sioul_core::invoice::external::no_files(no_file_before, set, &missing, fetched);
            let missing = to_ask(missing, &no_file, fetched);
            let without = missing.len();
            let known: BTreeSet<&str> = missing.iter().map(String::as_str).collect();
            let changed: Vec<String> = taken.wanted.iter().filter(|id| !known.contains(id.as_str())).cloned().collect();
            let still = changed.len() + without;
            more = taken.files > 0 && still > 0;
            log.push(format!(
                "invoices {}: {} handed; {} written, {} unchanged, {} drafts removed, {} marked no longer at the service, {} files kept, {} files fetched, {} still wanted",
                set.id,
                set.items.len(),
                taken.written,
                taken.unchanged,
                taken.removed,
                taken.marked_gone,
                taken.files,
                files.len(),
                still
            ));
            if taken.newer > 0 {
                log.push(format!("invoices {}: {} written by a newer Sioul, left as they are", set.id, taken.newer));
            }
            wanted = wanted_next(changed, missing, wanted_before, &tried);
        }
        Err(problem) => {
            brought.problem = Some("written".into());
            log.push(format!("invoices {}: nothing written: {}", set.id, problem.chars().filter(|c| !c.is_control()).take(200).collect::<String>()));
            let mut again: Vec<String> = set.items.iter().filter(|i| !i.draft && i.file.is_some()).map(|i| i.id.clone()).collect();
            again.extend(wanted_before.iter().filter(|id| !set.items.iter().any(|i| i.id == **id)).cloned());
            again.truncate(reply::MOST_WANTED);
            wanted = again;
        }
    }
    for (why, count) in refused {
        log.push(format!("invoices {}: {count} files not fetched: {why}", set.id));
    }
    InvoicesTaken { brought: Some(brought), wanted, no_file, more, log }
}

/// How many refreshes in a row an extension's replies asked for, once this
/// one is taken in: one more when the reply has more to hand, until
/// `reply::MOST_MORE`, where the run ends and the next waits three hours;
/// none when it has not.
fn more_after(before: u32, more: bool) -> u32 {
    if !more || before >= reply::MOST_MORE { 0 } else { before + 1 }
}

// ---------------------------------------------------------------- the tasks' door

/// The task list each set of tasks of `extension` goes into, as the shared
/// settings say (`[extensions.lists]`); none when they do not read. A set
/// not named there is not brought.
fn chosen_lists(extension: &str) -> Option<BTreeMap<String, String>> {
    crate::backend::config_read().map(|config| chosen_in(&config.extensions.lists, extension))
}

/// The tasks' door an extension's sets go through: into the list the person
/// chose for each set (`listed_tasks::take`). A trait so that the runs' rules
/// are tested without lists.
pub(crate) trait TasksDoor {
    /// The reply's sets of tasks written, each into the list `places` names for it.
    fn take_tasks(&self, extension: &str, sets: &[reply::TaskSet], places: &BTreeMap<String, String>) -> listed_tasks::Taken;
}

impl TasksDoor for Door {
    fn take_tasks(&self, extension: &str, sets: &[reply::TaskSet], places: &BTreeMap<String, String>) -> listed_tasks::Taken {
        let config = load_config();
        let name = name_of(extension);
        let words = listed_tasks::Words { from: say("extension-task-from-line", &[("name", name)]) };
        // The project of a new task: the person's routes read `[<context>] <title>`, as
        // they read a message's subject; no sender, so a route that names one takes none.
        let store = config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok());
        let project_of = |subject: &str| {
            let mut card = sioul_core::card::Card::from_bytes(b"Subject: x\r\n\r\n")?;
            card.subject = subject.to_string();
            store.as_ref().and_then(|s| s.route(&card).first().map(|r| r.project.id.clone()))
        };
        listed_tasks::take(extension, sets, places, &config, &words, &project_of, now())
    }
}

/// A refresh's sets of tasks taken in through `door` when `write` (this
/// device's fetch is the freshest), each into the list `chosen` names for it;
/// a set not named is not brought. What each set is now (its items, its
/// list, when read: only when written here; its problem: the door's word,
/// "refused"), and the log's lines, fixed words and ids alone.
pub(crate) fn take_in_tasks(door: &dyn TasksDoor, extension: &str, reply: &RefreshReply, write: bool, chosen: &BTreeMap<String, String>, fetched: i64) -> (Vec<BroughtTasks>, Vec<String>) {
    let (mut brought, mut log) = (Vec::new(), Vec::new());
    let taken = if write && reply.tasks.iter().any(|s| chosen.contains_key(&s.id)) { door.take_tasks(extension, &reply.tasks, chosen) } else { Vec::new() };
    for set in &reply.tasks {
        let mut now = BroughtTasks { id: set.id.clone(), name: set.name.clone(), items: set.items.len(), ..BroughtTasks::default() };
        match chosen.get(&set.id) {
            None => log.push(format!("tasks {}: {} items, not brought", set.id, set.items.len())),
            Some(place) => {
                now.list = place.clone();
                match taken.iter().find(|(id, _)| *id == set.id).map(|(_, result)| result) {
                    None => {}
                    Some(Ok(done)) => {
                        now.read = fetched;
                        if done.refused > 0 || done.clash > 0 {
                            now.problem = Some("refused".into());
                        }
                        log.push(format!(
                            "tasks {}: {} items; {} made, {} found and bound, {} changed, {} unchanged, {} let go, {} closed and not made, {} in a list read only, {} refused, {} names taken",
                            set.id, done.items, done.made, done.bound, done.updated, done.unchanged, done.gone, done.closed, done.left, done.refused, done.clash
                        ));
                    }
                    Some(Err(problem)) => {
                        now.problem = Some(problem.word().into());
                        log.push(format!("tasks {}: nothing written: {}", set.id, problem.word()));
                    }
                }
            }
        }
        brought.push(now);
    }
    (brought, log)
}

/// The ids of an extension's sets of tasks and of contacts that have a list
/// or an address book chosen in the shared settings (`[extensions.lists]`,
/// `[extensions.addressbooks]`): what a refresh's call says is brought.
fn brought_sets(settings: &sioul_core::config::ExtensionSettings, extension: &str) -> Vec<String> {
    let mut brought: Vec<String> = chosen_in(&settings.lists, extension).into_keys().collect();
    brought.extend(chosen_in(&settings.addressbooks, extension).into_keys().filter(|set| !brought.contains(set)).collect::<Vec<_>>());
    brought
}

/// A card removed in Sioul (`text`, as it was): when its set lets go of
/// deleted cards (its `cards::LET_GO_LINE`), its person kept as let go in the
/// shared settings (`config::add_let_go`), so that no device's door makes or
/// binds them again. Every way a card is removed calls it: one card's
/// Delete after its Undo, a selection's Delete.
pub(crate) fn let_go_removed(text: &str) {
    for mark in cards::let_go_of_removed(text) {
        if let Err(why) = sioul_core::config::add_let_go(&crate::backend::config_path(), &mark) {
            eprintln!("sioul: extensions: a card let go, in the settings: {why}");
        }
    }
}

/// The record's sets of tasks once `now` is taken in, as `merged_sets` does
/// the contacts': when it was read kept from before when not written now;
/// those named before and not now kept; `state::MOST_KEPT` at most.
fn merged_tasks(before: &[BroughtTasks], now: Vec<BroughtTasks>) -> Vec<BroughtTasks> {
    let mut out: Vec<BroughtTasks> = now
        .into_iter()
        .map(|mut set| {
            if let Some(old) = before.iter().find(|b| b.id == set.id)
                && set.read == 0
                && set.list == old.list
            {
                set.read = old.read;
            }
            set
        })
        .collect();
    for old in before {
        if !out.iter().any(|b| b.id == old.id) {
            out.push(old.clone());
        }
    }
    out.truncate(state::MOST_KEPT);
    out
}

// ---------------------------------------------------------------- the move from Sioul's own GitHub connector

/// Tasks ⚙'s or the Porch's Enable, where Sioul's own GitHub connector was
/// on (`[github] enabled`): the list read now when it was not, then the
/// GitHub extension enabled (`enable`), which moves the connector's list,
/// its switches and its token. Off the window's thread.
pub(crate) fn move_github(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("extensions", move || {
        crate::backend::set_status(&qt, say("github-moving", &[]));
        if offered(sioul_core::github::EXTENSION).is_none() {
            read_list_now(Some(&qt), false);
        }
        enable(&qt, sioul_core::github::EXTENSION);
    });
}

/// The move begun, on Enable (decision 12 of the plan): each set the
/// connector's switches brought gets its list, `local/github`, when this
/// device holds it, unless a list is chosen for it already; never one made
/// for it (the hard rule of 3 December 2026): without it, each set waits on
/// the page for a list chosen, or a new one under the name typed. The
/// token the connector kept, read from its keyring entry to be handed to the
/// extension's sign-in (never shown, never logged: the engine hides every
/// credential). The rest waits for the first refresh that writes the tasks
/// (`finish_move`). Run before the extension is marked enabled here
/// (`enabled_after_move`).
fn begin_move() -> Option<String> {
    let list = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.account == sioul_core::vdir::LOCAL && c.id == sioul_core::github::LIST_ID);
    // The connector's own list when this device holds it; never made (3 December 2026).
    let place = list.map(|list| format!("{}/{}", list.account, list.id)).unwrap_or_default();
    let given = give_move_lists(&place);
    let _ = state::append_log(&state::log_path(sioul_core::github::EXTENSION), &[format!("{} sioul: the move from Sioul's own connector: {given} sets given its list", jiff::Timestamp::now())]);
    connector_token().ok().flatten()
}

/// The move's lists: each set the connector's switches brought gets `place`
/// (its list, "account/id"; "" when this device does not hold it: none
/// given), unless a list is chosen for it already. How many were given.
fn give_move_lists(place: &str) -> usize {
    let config = load_config();
    let chosen = chosen_lists(sioul_core::github::EXTENSION).unwrap_or_default();
    let mut given = 0;
    // The switches give lists while the shared switch is on: once another device moved, the
    // lists chosen there (or "Not brought" since) stand.
    for set in sioul_core::github::sets(&config.github).into_iter().filter(|set| config.github.enabled && !place.is_empty() && !chosen.contains_key(*set)) {
        match sioul_core::config::set_extension_list(&crate::backend::config_path(), sioul_core::github::EXTENSION, set, place) {
            Ok(()) => given += 1,
            Err(why) => eprintln!("sioul: extensions: github: a list chosen at the move: {why}"),
        }
    }
    given
}

/// Enable's two writes, in their order: the move's lists first (`begin`,
/// only while `moving`: GitHub's extension where Sioul's own connector was
/// on), then the record that says the extension is enabled here (`record`).
/// Sioul quit between the two leaves the lists given and the extension not
/// enabled: the Porch still invites, and the next Enable goes on (the lists
/// chosen stand). The other order left it enabled with no list, so that no
/// refresh wrote anything and the move never ended (the GitHub review of 3
/// December 2026, M4). The token `begin` read, for the sign-in once enabled.
fn enabled_after_move(moving: bool, begin: impl FnOnce() -> Option<String>, record: impl FnOnce() -> Result<(), String>) -> (Result<(), String>, Option<String>) {
    let handed = if moving { begin() } else { None };
    (record(), handed)
}

/// The move ended, after the first refresh of the GitHub extension that
/// wrote its tasks while `[github] enabled` was still on: that switch off (a
/// shared setting: an older device's own connector stops, so two writers
/// never meet), the area work written once on the connector's old tasks
/// (the list `local/github` was work until now), and the projects whose
/// routes name GitHub's sender alone, which no longer place new issues, said once.
fn finish_move(qt: Option<&QtThread>) {
    let config = load_config();
    if !config.github.enabled {
        return;
    }
    if let Err(why) = sioul_core::config::set_value(&crate::backend::config_path(), "github.enabled", &sioul_core::config::SettingValue::Bool(false)) {
        eprintln!("sioul: extensions: github: the move's end: {why}");
        return;
    }
    let now = sioul_core::zone::now();
    let mut worked = 0;
    if let Some(list) = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.account == sioul_core::vdir::LOCAL && c.id == sioul_core::github::LIST_ID) {
        for path in list.items() {
            let Some(text) = crate::files::read_to_string(&path).ok().and_then(|text| sioul_core::github::with_work(&text, &now)) else { continue };
            match sioul_core::vdir::write_item(&path, &text) {
                Ok(()) => worked += 1,
                Err(why) => eprintln!("sioul: extensions: github: a task's area: {why}"),
            }
        }
    }
    let routes = config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok()).map(|store| sioul_core::github::sender_routes(&store)).unwrap_or_default();
    let _ = crate::files::remove_file(sioul_core::config::state_dir().join("github-cache.json"));
    let _ = state::append_log(&state::log_path(sioul_core::github::EXTENSION), &[format!("{} sioul: the move ended: Sioul's own connector off, {worked} old tasks given the area work, {} projects' routes name GitHub's sender alone", jiff::Timestamp::now(), routes.len())]);
    if let Some(qt) = qt {
        let line = if routes.is_empty() { say("github-moved", &[]) } else { say("github-moved-routes", &[("projects", routes.join(", "))]) };
        crate::backend::set_status(qt, line);
    }
}

/// Whether the Porch invites to the move, as last made off the window's
/// thread (`invite_now`); none before the first is made.
static INVITE: Mutex<Option<bool>> = Mutex::new(None);
/// An `invite_now` under way: never two at once.
static INVITE_MAKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this device keeps the connector's token, read now from its
/// keyring entry ("GitHub token"); none when the keyring did not answer.
fn connector_token() -> Result<Option<String>, ()> {
    sioul_sync::secret::named_checked(sioul_core::github::TOKEN_ENTRY).map(|t| t.filter(|t| !t.trim().is_empty())).map_err(|_| ())
}

/// The token Sioul's own GitHub connector kept on this device, for a Sign in…
/// of GitHub's extension: only while its last problem is not a refused
/// sign-in (GitHub refused that token: the form asks a new one). Reads the
/// keyring: never on the window's thread.
fn kept_connector_token(installed: &Installed) -> Option<String> {
    (installed.offer.id == sioul_core::github::EXTENSION && installed.offer.credentials.contains(&CredField::Token) && may_hand_kept(installed.problem.as_deref())).then(connector_token).and_then(Result::ok).flatten()
}

/// Whether the connector's kept token may be handed at a Sign in…, by the
/// extension's last problem: any but a refused sign-in.
fn may_hand_kept(problem: Option<&str>) -> bool {
    problem != Some(ProblemKind::SignIn.word())
}

/// The connector's token was asked of the keyring and it did not answer:
/// not asked again until Sioul starts again (`invite_now`).
static KEYRING_UNANSWERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the move waits for this device: the GitHub extension not enabled
/// here, and Sioul's own connector on here (the shared switch, or this
/// device's keyring still keeping its token: the move is each device's own,
/// since each kept its token in its own keyring), once the list
/// offers the extension. A keyring that does not answer (a locked one) is
/// never taken for an empty one, nor asked again in this session. Reads the
/// keyring, the record and the settings: never on the window's thread.
fn invite_now() -> Option<bool> {
    let enabled = state::load(&state::path()).get(sioul_core::github::EXTENSION).is_some_and(|i| i.enabled);
    if enabled {
        return Some(false);
    }
    // A keyring that did not answer once is not asked again in this session
    // (a Secret Service may ask to unlock it at each look: the GitHub
    // review of 3 December 2026, M5); the invitation then waits for the next start.
    let here = load_config().github.enabled || {
        if KEYRING_UNANSWERED.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        match connector_token() {
            Ok(token) => token.is_some(),
            Err(_) => {
                KEYRING_UNANSWERED.store(true, std::sync::atomic::Ordering::Relaxed);
                return None;
            }
        }
    };
    if !here {
        return Some(false);
    }
    if offered(sioul_core::github::EXTENSION).is_none() {
        // Not offered by the list read here yet: read it once, for a later look.
        if LISTED.lock().is_ok_and(|l| l.is_none()) {
            read_list_now(None, false);
        }
        return Some(offered(sioul_core::github::EXTENSION).is_some());
    }
    Some(true)
}

/// The Porch's line that invites, where Sioul's own GitHub connector was on
/// here and the GitHub extension is not enabled on this device, once the
/// list offers it; "" otherwise. What it needs (the keyring, the
/// record, the list) is read off the window's thread at each look, for the
/// next one: this look shows what the last one found.
pub(crate) fn github_invite() -> String {
    if !INVITE_MAKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        crate::spawn_named("extensions", || {
            if let Some(invite) = invite_now()
                && let Ok(mut known) = INVITE.lock()
            {
                *known = Some(invite);
            }
            INVITE_MAKING.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
    if INVITE.lock().is_ok_and(|i| *i == Some(true)) { say("github-invite", &[]) } else { String::new() }
}

/// After any good sign-in of the GitHub extension on this device: the old
/// connector's token forgotten from this device's keyring (it moved, or a new
/// one was typed), and its cache of GitHub's answers taken out.
fn connector_forgotten(id: &str) {
    if id != sioul_core::github::EXTENSION {
        return;
    }
    if let Err(why) = sioul_sync::secret::forget_named(sioul_core::github::TOKEN_ENTRY) {
        // Kept still: forgotten at the next good sign-in; nothing of it is said.
        eprintln!("sioul: extensions: {id}: the connector's token not forgotten from the keyring: {}", why.sentence(tr(), "GitHub"));
    } else if let Ok(mut known) = INVITE.lock() {
        *known = Some(false);
    }
    let _ = crate::files::remove_file(sioul_core::config::state_dir().join("github-cache.json"));
}

// ---------------------------------------------------------------- woken by mail

/// The least time between two runs of one extension that a mail asks for.
const WOKEN_EVERY: i64 = 15 * 60;
/// The first bytes of a message read to tell whether it may be from a sender that wakes an extension.
const WOKEN_HEAD: usize = 16 << 10;
/// When each extension was last woken by a mail, or will be by a run waiting
/// (a moment to come): never more than one waits.
static WOKEN: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

/// Mail just arrived (`files`): each extension enabled and signed in here
/// whose list names one of their senders (`woken_by`, GitHub's
/// `notifications@github.com`), that sender proven by the message's
/// signature as the Porch judges it (`Trust::Verified`), refreshed soon: at
/// once when it last ran fifteen minutes ago or more, else once those
/// fifteen minutes are over, one run waiting at most. Nothing of the message
/// is handed over: the call is an ordinary refresh. Only messages whose first
/// bytes name one of those senders are judged. Off the window's thread.
pub(crate) fn woken_by_mail(qt: Option<&QtThread>, config: &sioul_core::config::Config, files: &[std::path::PathBuf]) {
    let state = state::load(&state::path());
    let waking: Vec<&Installed> = state.extensions.iter().filter(|i| i.enabled && !i.leaving && may_run(i) && !i.offer.woken_by.is_empty()).collect();
    if waking.is_empty() || files.is_empty() {
        return;
    }
    let senders: BTreeSet<String> = waking.iter().flat_map(|i| i.offer.woken_by.iter().cloned()).collect();
    let names = |head: &[u8]| senders.iter().any(|s| head.windows(s.len()).any(|w| w.eq_ignore_ascii_case(s.as_bytes())));
    let head = |path: &std::path::PathBuf| crate::files::read_head(path, WOKEN_HEAD).unwrap_or_default();
    let maybe: Vec<std::path::PathBuf> = files.iter().filter(|path| names(&head(path))).cloned().collect();
    if maybe.is_empty() {
        return;
    }
    let known = sioul_core::porch::Senders::load(config);
    let proven: BTreeSet<String> = sioul_core::porch::judge(&maybe, &config.mail_sources(), None, &sioul_core::porch::KnownSenders::default(), &known, now())
        .into_iter()
        .filter(|t| t.trust == sioul_core::trust::Trust::Verified)
        .filter_map(|t| t.card.from_address.map(|a| a.to_ascii_lowercase()))
        .collect();
    for installed in waking.into_iter().filter(|i| i.offer.woken_by.iter().any(|s| proven.contains(s))) {
        wake(qt, &installed.offer.id, installed.last_run);
    }
}

/// When a mail that arrives at `moment` makes an extension run (`wake`):
/// fifteen minutes after its last run, its last run begun in this process,
/// or the last waking, whichever came last, and never before `moment`; none
/// when a waking still waits (one at most).
fn wake_at(last_run: i64, attempted: i64, woken: i64, moment: i64) -> Option<i64> {
    if woken > moment {
        return None;
    }
    Some((last_run.max(attempted).max(woken) + WOKEN_EVERY).max(moment))
}

/// One extension woken by a mail (`woken_by_mail`): refreshed now when its
/// last run, or the last waking, is fifteen minutes old, else once it is;
/// nothing when a run waits already. Without the window (a phone's
/// background step, which ends when its work is done), only a run due now
/// is made, on this thread; a later one is left to the next step.
fn wake(qt: Option<&QtThread>, id: &str, last_run: i64) {
    let moment = now();
    let tried = attempted().get(id).copied().unwrap_or(0);
    let at = {
        let Ok(mut woken) = WOKEN.lock() else { return };
        let Some(at) = wake_at(last_run, tried, woken.get(id).copied().unwrap_or(0), moment) else { return };
        if qt.is_none() && at > moment {
            return;
        }
        woken.insert(id.to_string(), at);
        at
    };
    let _ = state::append_log(&state::log_path(id), &[format!("{} sioul: woken by a mail; a refresh {}", stamp(), if at <= moment { "now".to_string() } else { format!("in {} min", (at - moment + 59) / 60) })]);
    let Some(qt) = qt else {
        refresh_since(None, id, None, Asked::Mail);
        return;
    };
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        let wait = at - now();
        if wait > 0 {
            std::thread::sleep(std::time::Duration::from_secs(wait as u64));
        }
        refresh_since(Some(&qt), &id, None, Asked::Mail);
    });
}

// ---------------------------------------------------------------- the page

/// The words of a problem kept (`Installed::problem`), in one sentence.
fn problem_line(word: &str, name: &str) -> String {
    let id = match word {
        "sign-in" => "extension-problem-sign-in",
        "unreachable" => "extension-problem-unreachable",
        "refused" => "extension-problem-refused",
        "changed" => "extension-problem-changed",
        "stopped-time" => "extension-stopped-time",
        "stopped-memory" => "extension-stopped-memory",
        "stopped-error" => "extension-stopped-error",
        "stopped-nonsense" => "extension-stopped-nonsense",
        "stopped-asks-more" => "extension-stopped-asks-more",
        "stopped-interface" => "extension-stopped-interface",
        "stopped-unread" => "extension-stopped-unread",
        "stopped-removed" => "extension-stopped-removed",
        "stopped-panicked" => "extension-stopped-panicked",
        "settings" => "extension-problem-settings",
        "keyring" => "extension-problem-keyring",
        "record" => "extension-problem-record",
        "withdrawn" => "extension-problem-withdrawn",
        "form-wait" => "extension-problem-form-wait",
        _ => "extension-problem-other",
    };
    say(id, &[("name", name.to_string()), ("minutes", (FORM_WAIT.as_secs() / 60).to_string())])
}

/// The line under a problem's sentence: its own detail (`Installed::detail`), in its words; "" none.
fn detail_line(installed: &Installed) -> String {
    if installed.problem.is_none() || installed.detail.trim().is_empty() {
        return String::new();
    }
    say("extension-problem-detail", &[("detail", state::detail_shown(&installed.detail))])
}

fn when(at: i64) -> String {
    jiff::Timestamp::from_second(at).map(|t| tr().date(&t.to_zoned(sioul_core::zone::current()), true)).unwrap_or_default()
}

/// What an offer brings, said: a sentence for each kind its list names, in
/// the interface's order. Its tasks in the manifest's own words when the
/// entry says what they are (`Offer::tasks_are`), then where they go.
fn brings_line(offer: &Offer, fr: bool) -> String {
    let mut said = Vec::new();
    for (kind, id) in [("agenda", "extension-brings-agenda"), ("contacts", "extension-brings-contacts"), ("tasks", "extension-brings-tasks"), ("invoices", "extension-brings-invoices"), ("readings", "extension-brings-readings"), ("money", "extension-brings-money")] {
        if offer.brings.iter().any(|b| b == kind) {
            let tasks = offer.tasks_are.said(fr).trim();
            said.push(if kind == "tasks" && !tasks.is_empty() { say("extension-brings-tasks-named", &[("tasks", tasks.to_string())]) } else { say(id, &[]) });
        }
    }
    said.join(" ")
}

/// The sites an offer talks to, said; and, when its requests only read
/// (`Offer::only_reads`), that it only reads, whatever its sign-in allows:
/// said where the person accepts it, before anything is enabled.
fn sites_line(offer: &Offer) -> String {
    let hosts: Vec<&str> = offer.hosts.iter().map(String::as_str).collect();
    let sites = say("extension-sites", &[("count", hosts.len().to_string()), ("sites", hosts.join(", "))]);
    if offer.only_reads() { format!("{sites} {}", say("extension-only-reads", &[])) } else { sites }
}

/// The most characters of the sentence a card shows by default, when it is
/// cut from `about` (`summary_of`).
const SUMMARY_CHARS: usize = 140;

/// What an offer's card says by default, in one short sentence (29 December
/// 2026: whole descriptions made the page far too long): the manifest's
/// `summary` in Sioul's language when the entry has one, else `about`'s first
/// sentence (`first_sentence`). The whole `about` is folded under it.
fn summary_of(offer: &Offer, fr: bool) -> String {
    let own = offer.summary.said(fr).trim();
    if own.is_empty() { first_sentence(offer.about.said(fr)) } else { own.to_string() }
}

/// A text's first sentence: up to its first period followed by a space or a
/// line's end, the period kept; one longer than `SUMMARY_CHARS` characters
/// cut at a word, with « … ».
fn first_sentence(text: &str) -> String {
    let text = text.trim();
    // A period is one byte: what follows it starts at the next.
    let end = text.char_indices().find(|&(at, c)| c == '.' && text[at + 1..].chars().next().is_some_and(char::is_whitespace)).map_or(text.len(), |(at, _)| at + 1);
    let sentence = &text[..end];
    if sentence.chars().count() <= SUMMARY_CHARS {
        return sentence.to_string();
    }
    let cut: String = sentence.chars().take(SUMMARY_CHARS).collect();
    let words = cut.rfind(char::is_whitespace).map_or(cut.as_str(), |at| &cut[..at]);
    format!("{}…", words.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.')))
}

/// An offer, and this device's record of it, for ExtensionsTab.qml.
fn offer_json(offer: &Offer, installed: Option<&Installed>, running: bool, calendars: &Calendars, books: &Books, lists: &Lists, cards: &Cards) -> Value {
    let fr = french();
    let name = offer.name.said(fr).to_string();
    let mut line = String::new();
    let mut agendas = Vec::new();
    let mut sets = Vec::new();
    let mut task_sets = Vec::new();
    let mut money_sets = Vec::new();
    if let Some(installed) = installed {
        sets = installed
            .contacts
            .iter()
            .map(|s| {
                let mut set = set_json(&offer.id, s, books);
                set["clients"] = theirs_json(&offer.id, s);
                set
            })
            .collect();
        task_sets = installed.tasks.iter().map(|s| tasks_json(&offer.id, s, lists)).collect();
        money_sets = installed.money.iter().map(|s| money_json(&offer.id, s, cards)).collect();
        line = if installed.last_run == 0 {
            say("extension-never-ran", &[])
        } else if installed.agendas.is_empty() {
            say("extension-ran", &[("when", when(installed.last_run))])
        } else {
            let events: usize = installed.agendas.iter().map(|a| a.events).sum();
            say("extension-brought", &[("when", when(installed.last_brought.max(installed.last_run))), ("agendas", installed.agendas.len().to_string()), ("events", events.to_string())])
        };
        agendas = installed.agendas.iter().map(|a| agenda_json(&offer.id, a, calendars)).collect();
    }
    let waiting = installed.and_then(waiting_line);
    let needs_sign_in = offer.sign_in.is_some() || !offer.credentials.is_empty();
    // The update offered here: by its own button when it asks for no more; by "Take the
    // update" under the sentence of what it asks when it asks for more (`waiting`).
    let update = installed.and_then(|i| update_of(i, Some(offer)));
    json!({
        "id": offer.id,
        "name": name,
        "about": offer.about.said(fr),
        // One sentence by default; the whole `about` folded under « More about it » when it says more.
        "summary": summary_of(offer, fr),
        "more": offer.about.said(fr).trim() != summary_of(offer, fr),
        "version": installed.map_or(offer.version.clone(), |i| i.offer.version.clone()),
        "versionLine": version_line(offer, installed),
        "update": update.as_ref().filter(|(_, waits)| !waits).map(|(o, _)| o.version.clone()).unwrap_or_default(),
        "updateLabel": update.as_ref().filter(|(_, waits)| !waits).map(|(o, _)| say("extension-update", &[("version", o.version.clone())])).unwrap_or_default(),
        "brings": brings_line(offer, fr),
        "sites": sites_line(offer),
        "signIn": if !offer.credentials.is_empty() { say("extension-keeps-credentials", &[]) } else if offer.sign_in.is_some() { say("extension-keeps-sign-in", &[]) } else { say("extension-keeps-no-sign-in", &[]) },
        "needsSignIn": needs_sign_in,
        "usable": offer.usable(),
        "unusable": if offer.usable() { String::new() } else { say("extension-needs-newer-sioul", &[]) },
        "installed": installed.is_some(),
        "enabled": installed.is_some_and(|i| i.enabled),
        "signedIn": installed.is_some_and(|i| i.signed_in),
        "running": running,
        "line": line,
        "problem": installed.and_then(|i| i.problem.as_deref()).map(|p| problem_line(p, &name)).unwrap_or_default(),
        "detail": installed.map(detail_line).unwrap_or_default(),
        "waiting": waiting.unwrap_or_default(),
        "agendas": agendas,
        "sets": sets,
        "taskSets": task_sets,
        // Its accounts: each into a bank account card of yours, chosen beside it.
        "moneySets": money_sets,
        // Its invoices: kept in Budgets ▸ Invoices, with how it went (no place to choose).
        "invoicesLine": installed.and_then(|i| i.invoices.as_ref()).map(invoices_line).unwrap_or_default(),
        "invoicesWarn": installed.and_then(|i| i.invoices.as_ref()).is_some_and(|b| b.problem.is_some()),
        // Remove asks of its lessons only when it brings agendas.
        "bringsAgenda": offer.brings.iter().any(|b| b == "agenda"),
    })
}

/// What an update waiting for the person's yes asks, in one sentence, under
/// which **Take the update** shows; none while the extension is disabled here
/// (or leaving): it takes no update then (M4), so no button would do anything.
fn waiting_line(installed: &Installed) -> Option<String> {
    if !installed.enabled || installed.leaving {
        return None;
    }
    let w = installed.waiting.as_ref()?;
    let added: Vec<&str> = w.hosts.iter().filter(|h| !installed.offer.hosts.contains(h)).map(String::as_str).collect();
    // A redirect sign-in newly asked for, or a credential field not accepted before.
    let had = &installed.offer;
    let new_sign_in = w.sign_in.is_some() && had.sign_in != w.sign_in;
    let new_credentials = !w.credentials.iter().all(|c| had.credentials.contains(c));
    let sign_in = new_sign_in || new_credentials;
    let asks = say("extension-update-asks", &[("version", w.version.clone()), ("sites", if added.is_empty() { "none".to_string() } else { added.join(", ") }), ("signin", if sign_in { "yes" } else { "no" }.to_string())]);
    // A method not accepted (POST where the version in use only reads): said in its own sentence.
    let writes = !w.methods_given().is_subset(&had.methods_given());
    Some(if writes { format!("{asks} {}", say("extension-update-writes", &[])) } else { asks })
}

/// The versions of an offer, in one sentence: the one that runs on this
/// device, and the one offered when it differs (an update, taken or waiting
/// for a yes); for one not installed here, the one offered.
fn version_line(offer: &Offer, installed: Option<&Installed>) -> String {
    let Some(installed) = installed else { return say("extension-version-new", &[("version", offer.version.clone())]) };
    let running = installed.offer.version.clone();
    let offered = installed.waiting.as_ref().map(|w| w.version.clone()).or_else(|| (offer.version != running && version_order(&offer.version, &running) == std::cmp::Ordering::Greater).then(|| offer.version.clone()));
    match offered {
        Some(offered) if offered != running => say("extension-version-offered", &[("version", running), ("offered", offered)]),
        _ => say("extension-version-runs", &[("version", running)]),
    }
}

/// The list in use on this device, in one sentence: its number, when it was
/// read, and that it came from its origin over a checked connection (only a
/// list read from there is ever taken: `store::read_manifest`,
/// `State::accept`); where from is the line under it.
fn list_line(state: &State) -> String {
    if state.serial == 0 || state.manifest.is_empty() {
        return say("extensions-list-none", &[]);
    }
    say("extensions-list-in-use", &[("serial", state.serial.to_string()), ("when", when(state.checked))])
}

/// The entries of the list this Sioul cannot use (`Manifest::left_out_ids`),
/// named in one sentence at the page's foot: before 29 December 2026 the
/// terminal alone said so, and an extension announced was simply not there.
fn left_out_line(ids: &[String]) -> String {
    if ids.is_empty() { String::new() } else { say("extensions-list-left-out", &[("count", ids.len().to_string()), ("names", ids.join(", "))]) }
}

/// The sentence of a list that did not read, in Sioul's language alone (P3):
/// an address this device was not told to trust, one that sent Sioul
/// elsewhere, an older list than the one accepted here, or a list that could
/// not be fetched or read. The detail, in English, goes to the terminal only
/// (`read_list`).
fn list_problem(detail: &str) -> &'static str {
    if detail == origin::Refusal::NotTrusted.to_string() {
        "extensions-list-untrusted"
    } else if detail.starts_with("the list's origin") {
        "extensions-list-origin"
    } else if detail.starts_with("an older manifest") || detail.starts_with("another manifest under serial") {
        "extensions-list-older"
    } else {
        "extensions-list-unread"
    }
}

/// Why the list at `address` was not read, in one of Sioul's sentences that
/// names what it read and why, never an error code nor the English detail
/// (`detail`, for the terminal): an address not trusted, one that sent Sioul
/// elsewhere, or an older list, as `list_problem` says; a file on this device
/// that is not there (`missing`, looked at when the read failed) or that does
/// not open, by its file and its folder; a host that has no list there (404,
/// 410), refuses it (any other answer) or cannot be reached; and what was read
/// but is no list Sioul reads. Anything else: "could not be read".
fn list_why(detail: &str, address: &str, missing: bool) -> String {
    let key = list_problem(detail);
    if key != "extensions-list-unread" {
        return say(key, &[]);
    }
    // What came is no list (its text, its form, its size): the same words for a file and a site.
    if ["the manifest does not read", "the manifest is not UTF-8", "a manifest of form"].iter().any(|start| detail.starts_with(start)) || detail.contains(": larger than ") {
        return say("extensions-list-garbled", &[]);
    }
    if let Some(path) = local_file(address) {
        let (file, folder) = file_and_folder(&path);
        return say(if missing { "extensions-list-missing" } else { "extensions-list-file-unread" }, &[("file", file), ("folder", folder)]);
    }
    let Some(host) = origin::https_host(address.trim()) else { return say(key, &[]) };
    match detail.split_once(": the server answered ").map(|(_, status)| status.split(' ').next().unwrap_or_default()) {
        Some("404" | "410") => say("extensions-list-not-there", &[("host", host)]),
        Some(_) => say("extensions-list-refused", &[("host", host)]),
        // No answer at all: the name not found, no connection, a certificate refused, no time left.
        None => say("extensions-list-unreached", &[("host", host)]),
    }
}

/// The file a list's address names on this device (a path, or `file://`), as
/// `sioul_sync::extensions` reads it; none for a web address.
fn local_file(address: &str) -> Option<std::path::PathBuf> {
    let address = address.trim();
    if !origin::is_local(address) {
        return None;
    }
    Some(std::path::PathBuf::from(address.strip_prefix("file://").unwrap_or(address)))
}

/// A path as the page names it: its file's name, and the folder it is in.
fn file_and_folder(path: &std::path::Path) -> (String, String) {
    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
    let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    (file, folder)
}

/// Which list this device reads, when it is not Sioul's own: « List read: … »,
/// an `https` address as it is, a file by its name and its folder.
fn list_read_line(address: &str) -> String {
    match local_file(address) {
        Some(path) => {
            let (file, folder) = file_and_folder(&path);
            say("extensions-list-read-file", &[("file", file), ("folder", folder)])
        }
        None => say("extensions-list-read-from", &[("address", address.trim().to_string())]),
    }
}

/// Where this device reads its list (`[extensions] manifest`, the repository's
/// when unset) and whether it is Sioul's own; then whether it is another
/// address not trusted here yet (`trusted`, `State::source`): asked once at the
/// page's head, nothing read from it before (`trust_source`).
fn main_list(set: &str, trusted: &str) -> (bool, bool) {
    let own = origin::is_repository(set);
    (own, !own && set.trim() != trusted.trim())
}

/// The page's view: the offers of the manifest last read, then those this
/// device has that it no longer lists; where the list is read and how it went.
fn page_json() -> String {
    let state = state::load(&state::path());
    let calendars = Calendars::now();
    let books = Books::now();
    let lists = Lists::now();
    let cards = Cards::now();
    let running = RUNNING.lock().map(|r| r.clone()).unwrap_or_default();
    let listed = LISTED.lock().ok();
    let listed = listed.as_ref().and_then(|l| l.as_ref());
    let mut offers: Vec<Value> = Vec::new();
    let mut seen = BTreeSet::new();
    // Each card says where it comes from once a private list is trusted here (its version line).
    let said_from = !state.lists.is_empty();
    let from = |mut offer: Value, list: &str| {
        if said_from {
            let line = format!("{} {}", offer["versionLine"].as_str().unwrap_or(""), from_words(list));
            offer["versionLine"] = Value::String(line);
        }
        offer["from"] = Value::String(list.to_string());
        offer
    };
    if let Some(manifest) = listed.and_then(|l| l.manifest.as_ref()) {
        // An entry whose id is installed here from a private list waits: that one shows.
        for offer in manifest.offers.iter().filter(|o| lists::waits_for(&state, &o.id).is_none()) {
            seen.insert(offer.id.clone());
            offers.push(from(offer_json(offer, state.get(&offer.id).filter(|i| !i.leaving), running.contains(&offer.id), &calendars, &books, &lists, &cards), ""));
        }
    }
    // Then each private list's offers that stand, in the order the lists were trusted.
    let private: Vec<(String, Vec<Offer>)> = PRIVATE.lock().map(|p| state.lists.iter().filter_map(|l| Some((l.address.clone(), p.get(&l.address)?.manifest.as_ref()?.offers.clone()))).collect()).unwrap_or_default();
    for (list, listed_offers) in &private {
        for offer in listed_offers {
            // An id already shown (the public list's, or an earlier private list's) is passed over.
            if !seen.insert(offer.id.clone()) {
                continue;
            }
            offers.push(from(offer_json(offer, state.get(&offer.id).filter(|i| !i.leaving && i.list == *list), running.contains(&offer.id), &calendars, &books, &lists, &cards), list));
        }
    }
    // Those removed here are gone from the page, even while their sign-in is still to forget.
    for installed in state.extensions.iter().filter(|i| !seen.contains(&i.offer.id) && !i.leaving) {
        offers.push(from(offer_json(&installed.offer, Some(installed), running.contains(&installed.offer.id), &calendars, &books, &lists, &cards), &installed.list));
    }
    // An address other than the repository's, set on this device and not yet trusted here: asked once.
    let set = load_config().extensions.manifest_address().trim().to_string();
    let (own, untrusted) = main_list(&set, &state.source);
    // How the last reading of the address set now went: one of another address (just changed) says nothing.
    let problem = listed.filter(|l| l.address.trim() == set).and_then(|l| l.problem.as_deref().map(|p| list_why(p, &l.address, l.missing))).unwrap_or_default();
    // The updates offered here, for "Update all" (two at least), and what those that ask for more ask.
    let manifest = listed.and_then(|l| l.manifest.as_ref());
    let private_offer = |i: &Installed| private.iter().find(|(list, _)| *list == i.list).and_then(|(_, offers)| offers.iter().find(|o| o.id == i.offer.id));
    let updates: Vec<(Offer, bool)> = state.extensions.iter().filter(|i| !i.leaving).filter_map(|i| update_of(i, if i.list.is_empty() { manifest.and_then(|m| m.offers.iter().find(|o| o.id == i.offer.id)) } else { private_offer(i) })).collect();
    let asks: Vec<String> = offers.iter().filter(|o| o["waiting"].as_str().is_some_and(|w| !w.is_empty())).map(|o| format!("{}: {}", o["name"].as_str().unwrap_or(""), o["waiting"].as_str().unwrap_or(""))).collect();
    json!({
        "reading": READING.lock().map(|r| *r).unwrap_or(false),
        // Sioul's own list: where it is read, at the page's foot; another one: which, at its head,
        // with « Back to Sioul's list » (once trusted; before, the question names it).
        "where": if own { say("extensions-where", &[("address", set.clone())]) } else { String::new() },
        "own": own,
        "listRead": if own || untrusted { String::new() } else { list_read_line(&set) },
        "trust": if untrusted { say("extensions-trust-ask", &[("address", set.clone())]) } else { String::new() },
        "trustAddress": if untrusted { set } else { String::new() },
        "list": list_line(&state),
        "leftOut": listed.and_then(|l| l.manifest.as_ref()).map(|m| left_out_line(&m.left_out_ids)).unwrap_or_default(),
        "updates": updates.len(),
        "updateAll": say("extensions-update-all", &[("count", updates.len().to_string())]),
        "asks": asks,
        "problem": problem,
        "offers": offers,
        "calendars": calendars.choices,
        "books": books.choices,
        "lists": lists.choices,
        "cards": cards.choices,
        "private": private_json(&state),
    })
    .to_string()
}

/// The calendars an agenda's lessons may go into, as the page offers them:
/// a new one on each account that keeps calendars (named after the pupil),
/// each of the person's calendars that holds events, and a new one on this
/// device; and what the shared settings chose for each agenda. Each of the
/// person's says whose it is, as the agendas' table says it (26 November
/// 2026: the picker offers every agenda and says whether it is the
/// person's); one the door cannot write (`door::closed`: its server keeps it
/// read only, a subscription, Sioul's busy blocks, or not on this device) is
/// listed last, its reason beside it, and cannot be chosen. The person's own
/// word on what they may do with an agenda (read only, its availability
/// only) hides none and closes none: the line under the picker says it (`agenda_json`).
struct Calendars {
    /// {choice, label, whose, closed, why}: `new:<account>` or `place:<account/id>`.
    choices: Vec<Value>,
    /// The person's calendars that may receive lessons, by place: their label.
    labels: BTreeMap<String, String>,
    /// `[extensions.calendars]`, as the settings read now (none when they do not).
    chosen: Option<BTreeMap<String, String>>,
    /// Whose each of those calendars is, by place: its line's words (`whose_line`), and
    /// whether it is another person's.
    whose: BTreeMap<String, (String, bool)>,
    /// What the person keeps each of those to, by place, when it is not read and
    /// write (`door::kept_from_writers`): its words ("Read only").
    kept: BTreeMap<String, String>,
}

/// Whose an agenda is, as the agendas' table says it ("Yours", "Kim", "Made by a program").
fn whose_short(agenda: &sioul_core::agendas::Agenda) -> String {
    use sioul_core::agendas::Whose;
    let role = say(
        match agenda.whose {
            Whose::Yours => "agenda-whose-short-yours",
            Whose::Child => "agenda-whose-short-child",
            Whose::Parent => "agenda-whose-short-parent",
            Whose::Partner => "agenda-whose-short-partner",
            Whose::Someone => "agenda-whose-short-someone",
            Whose::Shared => "agenda-whose-short-shared",
        },
        &[],
    );
    let person = agenda.person.trim();
    if agenda.whose.a_person() && !person.is_empty() { person.to_string() } else { role }
}

/// Why the door cannot write into a calendar, in the window's words.
fn closed_words(why: door::Closed) -> String {
    say(
        match why {
            door::Closed::Subscribed => "extension-calendar-closed-subscribed",
            door::Closed::BusyTimes => "extension-calendar-closed-busy-times",
            door::Closed::ServerReadOnly => "extension-calendar-closed-server-read-only",
            door::Closed::NotHere => "extension-calendar-closed-not-here",
        },
        &[],
    )
}

impl Calendars {
    fn now() -> Self {
        let config = load_config();
        // First a new calendar on each account that keeps calendars (to share from its server), then
        // the person's own, then a new one on this device alone (for someone with no server), then
        // those the door cannot write, each with its reason.
        let accounts = crate::servers::accounts(&config);
        let id_of = |account: &Value| account["id"].as_str().unwrap_or_default().to_string();
        let mut choices: Vec<Value> = accounts
            .iter()
            .filter(|account| ![sioul_core::vdir::LOCAL, sioul_core::vdir::ALONE].contains(&id_of(account).as_str()))
            .map(|account| json!({ "choice": format!("new:{}", id_of(account)), "label": say("extension-calendar-new", &[("account", account["name"].as_str().unwrap_or_default().to_string())]), "whose": "", "closed": false, "why": "", "kept": sioul_core::vdir::kept_on_account(&config, &id_of(account), tr()) }))
            .collect();
        let mut closed: Vec<Value> = Vec::new();
        let (mut labels, mut whose, mut kept) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut folders: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
        for calendar in sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().filter(|c| c.holds("VEVENT")) {
            let place = sioul_core::agendas::place(&calendar);
            folders.insert(format!("place:{place}"), calendar.dir.clone());
            let label = calendar.label(&config, tr());
            let agenda = sioul_core::agendas::agenda_of(&calendar, &config);
            if let Some(why) = door::closed(&calendar, &config) {
                closed.push(json!({ "choice": format!("place:{place}"), "label": label, "whose": whose_short(&agenda), "closed": true, "why": closed_words(why), "kept": calendar.kept(&config, tr()) }));
                continue;
            }
            choices.push(json!({ "choice": format!("place:{place}"), "label": label, "whose": whose_short(&agenda), "closed": false, "why": "", "kept": calendar.kept(&config, tr()) }));
            whose.insert(place.clone(), (whose_line(&agenda, &calendar.name), agenda.whose.another_person()));
            if let Some(access) = door::kept_from_writers(&calendar, &config) {
                let words = if access == sioul_core::agendas::Access::Availability { "agenda-access-availability" } else { "agenda-access-read" };
                kept.insert(place.clone(), say(words, &[]));
            }
            labels.insert(place, label);
        }
        // A new calendar in Sioul alone, carried to the other devices by the sharing or never, by hand (decided 27 November 2026: a collection on this
        // device is added by hand only): one choice among the others, never made unasked.
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::LOCAL), "label": say("extension-calendar-new-here", &[]), "whose": "", "closed": false, "why": "", "kept": sioul_core::vdir::kept_on_account(&config, sioul_core::vdir::LOCAL, tr()) }));
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::ALONE), "label": say("extension-calendar-new-alone", &[]), "whose": "", "closed": false, "why": "", "kept": sioul_core::vdir::kept_on_account(&config, sioul_core::vdir::ALONE, tr()) }));
        let settings = crate::backend::config_read().map(|c| c.extensions);
        // A calendar chosen on another device that this one does not hold: shown, never chosen from here.
        for place in settings.iter().flat_map(|e| e.calendars.values()).collect::<BTreeSet<_>>() {
            let listed = |choice: &Value| choice["choice"].as_str() == Some(format!("place:{place}").as_str());
            if !choices.iter().any(listed) && !closed.iter().any(listed) {
                closed.push(json!({ "choice": format!("place:{place}"), "label": place, "whose": "", "closed": true, "why": closed_words(door::Closed::NotHere) }));
            }
        }
        choices.extend(closed);
        apart(&mut choices, &folders);
        Self { choices, labels, chosen: settings.map(|e| e.calendars), whose, kept }
    }
}

/// Two choices that would read the same (two calendars of one name on one
/// account) each say what tells them apart (26 November 2026: two lines
/// "Bookings · cloud.example.org"): how many events each holds, then, while
/// two still read the same, its place ("account/folder"). Never two
/// identical lines. `folders`: each calendar's folder by its choice.
fn apart(choices: &mut [Value], folders: &BTreeMap<String, std::path::PathBuf>) {
    // The closed box shows the label alone: two labels alike are two lines alike.
    let line = |c: &Value| c["label"].as_str().unwrap_or_default().to_string();
    let twice = |choices: &[Value]| {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for choice in choices {
            *seen.entry(line(choice)).or_default() += 1;
        }
        seen.into_iter().filter(|(_, n)| *n > 1).map(|(l, _)| l).collect::<BTreeSet<String>>()
    };
    let same = twice(choices);
    for choice in choices.iter_mut().filter(|c| same.contains(&line(c))) {
        let Some(folder) = choice["choice"].as_str().and_then(|c| folders.get(c)) else { continue };
        let events = crate::files::read_dir(folder).map(|all| all.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "ics")).count()).unwrap_or(0);
        let label = format!("{} · {}", choice["label"].as_str().unwrap_or_default(), say("extension-calendar-count", &[("count", events.to_string())]));
        choice["label"] = Value::String(label);
    }
    let still = twice(choices);
    for choice in choices.iter_mut().filter(|c| still.contains(&line(c))) {
        let Some(place) = choice["choice"].as_str().and_then(|c| c.strip_prefix("place:")).map(str::to_string) else { continue };
        let label = format!("{} · {}", choice["label"].as_str().unwrap_or_default(), say("extension-calendar-folder", &[("place", place)]));
        choice["label"] = Value::String(label);
    }
}

/// An agenda an extension brought, for the page: its name, where its lessons
/// go and how it went, in one line; the calendar chosen ("" none); whose that
/// calendar is, in words, and whether it is another person's (`theirs`).
/// Whether its lessons count as busy time is the calendar's own switch, in
/// Agenda ⚙ ▸ Your agendas (`busytime`), not this page's.
fn agenda_json(extension: &str, agenda: &Brought, calendars: &Calendars) -> Value {
    let place = calendars.chosen.as_ref().and_then(|c| c.get(&sioul_core::config::extension_calendar_key(extension, &agenda.id))).cloned().unwrap_or_default();
    let label = calendars.labels.get(&place).cloned();
    let (line, warn) = match (place.is_empty(), &label, agenda.problem.as_deref()) {
        (true, ..) => (say("extension-agenda-choose", &[]), true),
        (false, None, _) | (false, _, Some("calendar-gone")) => (say("extension-agenda-gone", &[]), true),
        (false, _, Some("too-large")) => (say("extension-agenda-too-large", &[]), true),
        (false, _, Some("unreadable")) => (say("extension-agenda-unreadable", &[]), true),
        (false, Some(label), Some("refused")) => (say("extension-agenda-refused", &[("calendar", label.clone())]), true),
        (false, Some(label), _) if agenda.read > 0 && agenda.calendar == place => {
            (say("extension-agenda-read", &[("calendar", label.clone()), ("lessons", agenda.events.to_string()), ("when", when(agenda.read))]), false)
        }
        (false, Some(label), _) => (say("extension-agenda-next", &[("calendar", label.clone())]), false),
    };
    let (whose, theirs) = calendars.whose.get(&place).cloned().unwrap_or_default();
    // The person's own word on that agenda (read only, its availability only) does not keep the extension
    // out: said under the picker, with where it is changed.
    let kept = match (calendars.kept.get(&place), &label) {
        (Some(access), Some(label)) => say("extension-calendar-kept", &[("name", name_of(extension)), ("calendar", label.clone()), ("access", access.clone())]),
        _ => String::new(),
    };
    json!({ "id": agenda.id, "name": agenda.name, "line": line, "warn": warn, "place": place, "whose": whose, "theirs": theirs, "kept": kept })
}

/// The address books a set's contacts may go into, as the page offers them:
/// a new one on each account that keeps address books (named after the
/// set), one of the person's own that they may write (`cards::writable`), or
/// a new one on this device; and what the shared settings chose for each set.
struct Books {
    /// {choice, label}: `new:<account>` or `place:<account/id>`.
    choices: Vec<Value>,
    /// The person's address books that may receive contacts, by place: their label.
    labels: BTreeMap<String, String>,
    /// `[extensions.addressbooks]`, as the settings read now (none when they do not).
    chosen: Option<BTreeMap<String, String>>,
}

impl Books {
    fn now() -> Self {
        let config = load_config();
        // A new book on each account whose server makes them (to share from it), the person's own,
        // then a new one in Sioul alone (for someone with no server), carried by the sharing or never.
        let mut choices: Vec<Value> = sioul_core::addressbooks::homes(&config, tr())
            .into_iter()
            .filter(|home| ![sioul_core::vdir::LOCAL, sioul_core::vdir::ALONE].contains(&home.id.as_str()))
            .map(|home| json!({ "choice": format!("new:{}", home.id), "label": say("extension-book-new", &[("account", home.name)]), "kept": sioul_core::vdir::kept_on_account(&config, &home.id, tr()) }))
            .collect();
        let mut labels = BTreeMap::new();
        for book in sioul_core::vdir::collections(sioul_core::vdir::Kind::Contacts).into_iter().filter(cards::writable) {
            let place = format!("{}/{}", book.account, book.id);
            let label = book.label(&config, tr());
            choices.push(json!({ "choice": format!("place:{place}"), "label": label, "kept": book.kept(&config, tr()) }));
            labels.insert(place, label);
        }
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::LOCAL), "label": say("extension-book-new-here", &[]), "kept": sioul_core::vdir::kept_on_account(&config, sioul_core::vdir::LOCAL, tr()) }));
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::ALONE), "label": say("extension-book-new-alone", &[]), "kept": sioul_core::vdir::kept_on_account(&config, sioul_core::vdir::ALONE, tr()) }));
        Self { choices, labels, chosen: crate::backend::config_read().map(|c| c.extensions.addressbooks) }
    }
}

/// A set of contacts an extension brought, for the page: its name, where its
/// contacts go and how it went, in one line; the address book chosen ("" none).
fn set_json(extension: &str, set: &BroughtSet, books: &Books) -> Value {
    let place = books.chosen.as_ref().and_then(|c| c.get(&sioul_core::config::extension_calendar_key(extension, &set.id))).cloned().unwrap_or_default();
    let label = books.labels.get(&place).cloned();
    let (line, warn) = match (place.is_empty(), &label, set.problem.as_deref()) {
        (true, ..) => (say("extension-contacts-choose", &[]), true),
        (false, None, _) | (false, _, Some("book-gone")) => (say("extension-contacts-gone", &[]), true),
        (false, _, Some("too-large")) => (say("extension-contacts-too-large", &[]), true),
        (false, Some(label), Some("refused")) => (recognised(say("extension-contacts-refused", &[("book", label.clone())]), set), true),
        (false, Some(label), _) if set.read > 0 && set.book == place => {
            (recognised(say("extension-contacts-read", &[("book", label.clone()), ("contacts", set.people.to_string()), ("when", when(set.read))]), set), false)
        }
        (false, Some(label), _) => (say("extension-contacts-next", &[("book", label.clone())]), false),
    };
    json!({ "id": set.id, "name": set.name, "line": line, "warn": warn, "place": place })
}

/// Whether the people of a set are the person's clients, for the page: its line and what its button
/// does (`mine`: what it makes them); null where the extension does not say they are, or while
/// Clients is off.
fn theirs_json(extension: &str, set: &BroughtSet) -> Value {
    let Some(config) = crate::backend::config_read().filter(|c| set.clients && sioul_core::clients::on(c)) else { return Value::Null };
    let refused = config.extensions.clients.get(&sioul_core::clients::extension::set_key(extension, &set.id)) == Some(&false);
    let stands = sioul_core::clients::door::opened().and_then(|door| sioul_core::clients::extension::of_set(door.as_ref(), extension, &set.id)).unwrap_or_default();
    theirs_said(refused, stands)
}

/// `theirs_json` of a set as the settings (`refused`) and the clients of this device say it. Those out
/// of the lists by the set's word are not clients, whatever became of the setting (the extension taken
/// out, then installed again). Why the others stay is said only where they were gone through: where
/// some are out; else how many are still there. Where the setting stands and some are listed, the set's
/// people are clients, and how many are out is told beside the way back.
fn theirs_said(refused: bool, stands: sioul_core::clients::extension::SetStands) -> Value {
    if !refused && stands.away == 0 {
        return json!({ "line": say("clients-set-theirs", &[]), "button": say("clients-set-not-mine", &[]), "mine": false });
    }
    if !refused && stands.listed > 0 {
        return json!({ "line": format!("{}. {}", say("clients-set-theirs", &[]), say("clients-set-out", &[("count", stands.away.to_string())])), "button": say("clients-set-mine", &[]), "mine": true });
    }
    let others = match stands.listed {
        0 => String::new(),
        n => say(if refused && stands.away > 0 { "clients-set-stay" } else { "clients-set-still" }, &[("count", n.to_string())]),
    };
    json!({ "line": format!("{} {others}", say("clients-set-away", &[])).trim_end(), "button": say("clients-set-mine", &[]), "mine": true })
}

/// A set's line, and how many of its people's cards were recognised and left
/// as they are, with why, when some were (`cards::Done::recognised`).
fn recognised(line: String, set: &BroughtSet) -> String {
    if set.recognised == 0 {
        return line;
    }
    format!("{line} {}", say("extension-contacts-recognised", &[("count", set.recognised.to_string())]))
}

/// The task lists a set's tasks may go into, as the page offers them: not
/// brought, a new list on each account that keeps tasks with Sioul's lines (a
/// calendar server; never Google Tasks, which drops them), one of the
/// person's own that may receive them (`listed_tasks::writable`), or a new
/// list on this device; and what the shared settings chose for each set.
struct Lists {
    /// {choice, label}: "" (not brought), `new:<account>` or `place:<account/id>`.
    choices: Vec<Value>,
    /// The person's lists that may receive tasks, by place: their label.
    labels: BTreeMap<String, String>,
    /// `[extensions.lists]`, as the settings read now (none when they do not).
    chosen: Option<BTreeMap<String, String>>,
}

impl Lists {
    fn now() -> Self {
        let config = load_config();
        let mut choices = vec![json!({ "choice": "", "label": say("extension-list-not-brought", &[]) })];
        // The person's own lists first: the "GitHub" list the core kept is among them.
        let mut labels = BTreeMap::new();
        let mut own: Vec<sioul_core::vdir::Collection> = sioul_core::tasks::lists().into_iter().filter(|l| listed_tasks::writable(l, &config)).collect();
        own.sort_by_key(|l| (l.account != sioul_core::vdir::LOCAL || l.id != "github", l.name.to_lowercase()));
        for list in own {
            let place = format!("{}/{}", list.account, list.id);
            let label = list.label(&config, tr());
            choices.push(json!({ "choice": format!("place:{place}"), "label": label }));
            labels.insert(place, label);
        }
        for account in config.accounts.iter().filter(|a| a.is_dav() && a.auth.as_deref() != Some("google")) {
            choices.push(json!({ "choice": format!("new:{}", account.id), "label": say("extension-list-new", &[("account", account.address.clone().unwrap_or_else(|| account.id.clone()))]) }));
        }
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::LOCAL), "label": say("extension-list-new-here", &[]) }));
        choices.push(json!({ "choice": format!("new:{}", sioul_core::vdir::ALONE), "label": say("extension-list-new-alone", &[]) }));
        Self { choices, labels, chosen: crate::backend::config_read().map(|c| c.extensions.lists) }
    }
}

/// A set of tasks an extension brought, for the page: its name, where its
/// tasks go and how it went, in one line; the list chosen ("" not brought).
fn tasks_json(extension: &str, set: &BroughtTasks, lists: &Lists) -> Value {
    let place = lists.chosen.as_ref().and_then(|c| c.get(&sioul_core::config::extension_calendar_key(extension, &set.id))).cloned().unwrap_or_default();
    let label = lists.labels.get(&place).cloned();
    let (line, warn) = match (place.is_empty(), &label, set.problem.as_deref()) {
        (true, ..) => (say("extension-tasks-not-brought", &[]), false),
        (false, None, _) | (false, _, Some("list-gone")) => (say("extension-tasks-gone", &[]), true),
        (false, Some(label), Some("refused")) => (say("extension-tasks-refused", &[("list", label.clone())]), true),
        (false, Some(label), _) if set.read > 0 && set.list == place => (say("extension-tasks-read", &[("list", label.clone()), ("tasks", set.items.to_string()), ("when", when(set.read))]), false),
        (false, Some(label), _) => (say("extension-tasks-next", &[("list", label.clone())]), false),
    };
    json!({ "id": set.id, "name": set.name, "line": line, "warn": warn, "place": place })
}

/// The line of an extension's invoices on its card: where they are kept, how
/// many, when read; or that they could not be written.
fn invoices_line(set: &BroughtInvoices) -> String {
    match (set.problem.as_deref(), set.read) {
        (Some(_), _) => say("extension-invoices-not-written", &[("name", set.name.clone())]),
        (None, 0) => say("extension-invoices-next", &[("name", set.name.clone())]),
        (None, read) => say("extension-invoices-read", &[("name", set.name.clone()), ("count", set.kept.to_string()), ("when", when(read))]),
    }
}

/// A refresh's accounts (`brings = ["money"]`) taken in when `write` (this
/// device's fetch is the freshest): each into the bank account card the
/// shared settings name for it (`accounts`, `[extensions.accounts]`), by the
/// core (`extensions::money::take`: after the card's last export, by the
/// bank's two-sources rule). An account with no card chosen is not taken in
/// and waits for the person's choice ("choose"). The sets as last seen here,
/// and the log's lines (counts and words, never a label nor an amount).
pub(crate) fn take_in_money(extension: &str, reply: &RefreshReply, write: bool, accounts: &BTreeMap<String, String>, fetched: i64) -> (Vec<BroughtMoney>, Vec<String>) {
    let mut sets = Vec::new();
    let mut log = Vec::new();
    let config = load_config();
    let words = sioul_core::words::Words::of(&config);
    let today = sioul_core::zone::now().date();
    for set in &reply.money {
        let card = accounts.get(&sioul_core::config::extension_calendar_key(extension, &set.id)).cloned().unwrap_or_default();
        let mut brought = BroughtMoney { id: set.id.clone(), name: set.name.clone(), card: card.clone(), until: set.until, ..BroughtMoney::default() };
        if card.is_empty() {
            brought.problem = Some("choose".into());
            log.push(format!("money {}: {} lines handed, no bank account chosen: nothing written", set.id, set.lines.len()));
        } else if !write {
            log.push(format!("money {}: {} lines handed, not written: another device's fetch is fresher", set.id, set.lines.len()));
        } else {
            let Some(root) = config.records_root() else {
                brought.problem = Some("written".into());
                log.push(format!("money {}: nothing written: no records' folder on this device", set.id));
                sets.push(brought);
                continue;
            };
            match sioul_core::extensions::money::take(&root, set, &card, &words, today, &crate::notices::here_id()) {
                Ok(taken) => {
                    brought.new = taken.new;
                    brought.read = fetched;
                    log.push(format!("money {}: {} lines handed, {} new, {} before the last export left out", set.id, taken.read, taken.new, taken.before));
                }
                Err(why) => {
                    log.push(format!("money {}: nothing written: {}", set.id, why.word()));
                    brought.problem = Some(why.word().to_string());
                }
            }
        }
        sets.push(brought);
    }
    (sets, log)
}

/// The accounts as last seen here, the newest of each first: one not handed
/// this time stays as it was; one handed with nothing written keeps the day it
/// was last read while its card is the same.
fn merged_money(before: &[BroughtMoney], now: Vec<BroughtMoney>) -> Vec<BroughtMoney> {
    let mut out: Vec<BroughtMoney> = now
        .into_iter()
        .map(|mut set| {
            if let Some(old) = before.iter().find(|b| b.id == set.id)
                && set.read == 0
                && set.card == old.card
            {
                set.read = old.read;
                set.new = old.new;
            }
            set
        })
        .collect();
    for old in before {
        if !out.iter().any(|b| b.id == old.id) {
            out.push(old.clone());
        }
    }
    out.truncate(state::MOST_KEPT);
    out
}

/// The bank account cards an extension's account may go into, as the page
/// offers them: "Not taken in", each card of the budgets, then a new card
/// under a name typed; and what the shared settings chose for each account.
struct Cards {
    /// {choice, label}: "" (not taken in), `place:<card id>` or `new:`.
    choices: Vec<Value>,
    /// The cards by id: their names.
    labels: BTreeMap<String, String>,
    /// `[extensions.accounts]`, as the settings read now (none when they do not).
    chosen: Option<BTreeMap<String, String>>,
}

impl Cards {
    fn now() -> Self {
        let config = load_config();
        let mut choices = vec![json!({ "choice": "", "label": say("extension-account-not-taken", &[]) })];
        let mut labels = BTreeMap::new();
        let ledger = config.records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok()).unwrap_or_default();
        for card in &ledger.bank_accounts {
            let label = if card.title.trim().is_empty() { card.id.clone() } else { card.title.trim().to_string() };
            choices.push(json!({ "choice": format!("place:{}", card.id), "label": label }));
            labels.insert(card.id.clone(), label);
        }
        choices.push(json!({ "choice": "new:", "label": say("extension-account-new", &[]) }));
        Self { choices, labels, chosen: crate::backend::config_read().map(|c| c.extensions.accounts) }
    }
}

/// An account an extension brought, for the page: its name, the card its
/// lines go into and how it went, in one line, with the day the service's
/// permission ends folded into it; the card chosen ("" not taken in).
fn money_json(extension: &str, set: &BroughtMoney, cards: &Cards) -> Value {
    let card = cards.chosen.as_ref().and_then(|c| c.get(&sioul_core::config::extension_calendar_key(extension, &set.id))).cloned().unwrap_or_default();
    let label = cards.labels.get(&card).cloned();
    let (mut line, warn) = match (card.is_empty(), &label, set.problem.as_deref()) {
        (true, ..) => (say("extension-money-not-taken", &[]), false),
        (false, None, _) | (false, _, Some("gone")) => (say("extension-money-gone", &[]), true),
        (false, Some(_), Some("currency")) => (say("extension-money-currency", &[]), true),
        (false, Some(label), Some("written")) => (say("extension-money-not-written", &[("card", label.clone())]), true),
        (false, Some(label), _) if set.read > 0 && set.card == card => (say("extension-money-read", &[("card", label.clone()), ("count", set.new.to_string()), ("when", when(set.read))]), false),
        (false, Some(label), _) => (say("extension-money-next", &[("card", label.clone())]), false),
    };
    if let Some(until) = set.until {
        line = format!("{line} {}", say("extension-money-until", &[("day", tr().day_month(until))]));
    }
    json!({ "id": set.id, "name": set.name, "line": line, "warn": warn, "place": card })
}

/// The bank account card an extension's account goes into: `choice` "" (not
/// taken in), `place:<card id>`, or `new:<name typed>`, a card made under
/// that name in the budgets first. Off the window's thread.
pub(crate) fn choose_account(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, choice: &str) {
    let (qt, id, set, choice) = (qt.clone(), id.to_string(), set.to_string(), choice.to_string());
    shared.extension_choices.ask(move || account_chosen(&qt, &id, &set, &choice));
}

/// The kind of a new account's card: the payment service all the extension's `hosts` belong to,
/// so that what goes from it to the bank is the person's own money moved, else a bank's.
fn kind_of_card(hosts: &[String]) -> String {
    let known = sioul_core::processors::known();
    hosts.first().and_then(|h| known.by_domain(h)).filter(|p| hosts.iter().all(|h| p.sends_from(h))).map_or_else(|| "bank".into(), |p| p.id.clone())
}

fn account_chosen(qt: &QtThread, id: &str, set: &str, choice: &str) {
    let Some(installed) = state::load(&state::path()).get(id).cloned() else { return };
    let Some(brought) = installed.money.iter().find(|s| s.id == set).cloned() else { return };
    let root = load_config().records_root();
    let card = if choice.is_empty() {
        String::new()
    } else if let Some(name) = choice.strip_prefix("new:") {
        let name = name.trim();
        let Some(root) = root.filter(|_| !name.is_empty()) else {
            crate::backend::set_status(qt, say("extension-new-needs-name", &[]));
            return;
        };
        match sioul_core::accounts::save_bank_account(&root.join(sioul_core::budget::LEDGER), "", &sioul_core::accounts::BankAccountEdit { title: name.to_string(), kind: kind_of_card(&installed.offer.hosts), ..sioul_core::accounts::BankAccountEdit::default() }) {
            Ok(made) => made,
            Err(why) => {
                eprintln!("sioul: extensions: {id}: a bank account made: {why}");
                crate::backend::set_status(qt, say("extension-account-not-kept", &[]));
                return;
            }
        }
    } else if let Some(card) = choice.strip_prefix("place:").filter(|c| root.as_ref().and_then(|r| sioul_core::budget::Ledger::load(r).ok()).is_some_and(|l| l.bank_accounts.iter().any(|a| a.id == *c))) {
        card.to_string()
    } else {
        crate::backend::set_status(qt, say("extension-money-gone", &[]));
        show(qt);
        return;
    };
    if let Err(why) = sioul_core::config::set_extension_account(&crate::backend::config_path(), id, set, &card) {
        eprintln!("sioul: extensions: {id}: a bank account chosen: {why}");
        crate::backend::set_status(qt, say("extension-account-not-kept", &[]));
        return;
    }
    let _ = state::change(&state::path(), |s| {
        if let Some(m) = s.get_mut(id).and_then(|i| i.money.iter_mut().find(|m| m.id == set)) {
            m.problem = None;
        }
    });
    let said = if card.is_empty() { "extension-account-stopped" } else { "extension-account-chosen" };
    crate::backend::set_status(qt, say(said, &[("name", brought.name.clone())]));
    show(qt);
    if !card.is_empty() && installed.enabled && may_run(&installed) {
        let (qt, id) = (qt.clone(), id.to_string());
        crate::spawn_named("extensions", move || refresh(Some(&qt), &id));
    }
}

/// The page's view set on the window's thread.
fn show(qt: &QtThread) {
    let view = page_json();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_extensions(QString::from(&view)));
}

/// Settings ▸ Extensions shown: its view at once, then the manifest read.
pub(crate) fn page(qt: &QtThread) {
    show(qt);
    read_list(Some(qt.clone()), false);
}

/// "Read the list again": the manifest read now, whatever the daily rhythm,
/// and what it found said in one sentence.
pub(crate) fn read_again(qt: &QtThread) {
    read_list(Some(qt.clone()), true);
}

/// Trust this address: the list's address set on this device
/// (`[extensions] manifest`), other than the repository's, trusted here from
/// now on (`State::source`), then the list read from there at once. Only the
/// address the page showed is trusted: one changed since is asked again.
pub(crate) fn trust_source(qt: &QtThread, shown: &str) {
    let set = load_config().extensions.manifest_address().trim().to_string();
    if shown.trim() != set || origin::is_repository(&set) {
        show(qt);
        return;
    }
    if let Err(problem) = state::change(&state::path(), |state| state.source = set.clone()) {
        eprintln!("sioul: extensions: the list's address could not be noted as trusted: {problem}");
        crate::backend::set_status(qt, say("extensions-trust-not-kept", &[]));
        show(qt);
        return;
    }
    read_list(Some(qt.clone()), true);
}

/// Where this device reads the extensions' list (`[extensions] manifest`):
/// the key the page's « Back to Sioul's list » and « Another list… » write.
pub(crate) const LIST_KEY: &str = "extensions.manifest";

/// « Back to Sioul's list » (`typed` empty) or « Another list… » (Settings ▸
/// Extensions), on the settings' writer's thread (`backend::write_setting`),
/// never the window's: `typed` written as this device's `[extensions]
/// manifest` by the settings' own writer (`settings::change`, which keeps an
/// address the list can be read from, takes the key out for nothing or the
/// repository's own address, and refuses anything else in the window's
/// words); said with Undo, which writes the address of before again; then the
/// list read at once from where it is set now: Sioul's list, or, for another
/// address not trusted yet, nothing until the person trusts it on the page
/// (`trust_source`).
pub(crate) fn set_list(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, typed: &str) -> Result<(), String> {
    let set_now = || load_config().extensions.manifest.map(|m| m.trim().to_string()).unwrap_or_default();
    let before = set_now();
    sioul_core::settings::change(&crate::backend::config_path(), LIST_KEY, None, &sioul_core::config::SettingValue::Text(typed.to_string()))?;
    let after = set_now();
    if after != before {
        let line = if after.is_empty() { say("extensions-back-done", &[]) } else { say("extensions-another-set", &[("address", after)]) };
        crate::mail::offer_back(qt, shared, line, move |qt, _| {
            let back = sioul_core::settings::change(&crate::backend::config_path(), LIST_KEY, None, &sioul_core::config::SettingValue::Text(before.clone()));
            read_list(Some(qt.clone()), false);
            back.err().unwrap_or_default()
        });
    }
    read_list(Some(qt.clone()), false);
    Ok(())
}

/// What reading the manifest found, in one sentence (`read_again`): its
/// number, then what changed here (extensions updated, updates waiting for
/// the person's yes), or why it was not read (`list_why`, for the list at
/// `address`, a file there `missing` or not).
fn read_line(read: &Result<(u64, Applied), String>, address: &str, missing: bool) -> String {
    match read {
        Err(problem) => list_why(problem, address, missing),
        Ok((serial, applied)) => {
            let taken = (applied.taken > 0).then(|| say("extensions-list-taken", &[("count", applied.taken.to_string())]));
            let waiting = (applied.waiting > 0).then(|| say("extensions-list-waiting", &[("count", applied.waiting.to_string())]));
            let what = match (taken, waiting) {
                (Some(taken), Some(waiting)) => say("extensions-list-both", &[("taken", taken), ("waiting", waiting)]),
                (Some(one), None) | (None, Some(one)) => one,
                (None, None) => say("extensions-list-nothing", &[]),
            };
            say("extensions-list-read", &[("serial", serial.to_string()), ("what", what)])
        }
    }
}

// ---------------------------------------------------------------- the manifest

/// The manifest read, off the window's thread; an update taken or set
/// waiting; the page told when there is one, and, when `said`, what it found
/// in one sentence on the status line.
fn read_list(qt: Option<QtThread>, said: bool) {
    {
        let Ok(mut reading) = READING.lock() else { return };
        if *reading {
            return;
        }
        *reading = true;
    }
    if let Some(qt) = &qt {
        show(qt);
    }
    crate::spawn_named("extensions", move || listed_now(qt.as_ref(), said));
}

/// The manifest read now, on this thread, unless it is being read already
/// (then the reading under way gives it).
fn read_list_now(qt: Option<&QtThread>, said: bool) {
    {
        let Ok(mut reading) = READING.lock() else { return };
        if *reading {
            return;
        }
        *reading = true;
    }
    listed_now(qt, said);
}

/// The manifest read, an update taken or set waiting, the page told; the
/// reading's mark taken off.
fn listed_now(qt: Option<&QtThread>, said: bool) {
    {
        let address = load_config().extensions.manifest_address().to_string();
        let trusted = state::load(&state::path()).source;
        let read = store::read_manifest(&address, &trusted).and_then(|manifest| apply(&manifest, &address).map(|applied| (manifest, applied)));
        // A file on this device that did not read: whether it is there at all, for the page's words.
        use crate::files::Probe as _;
        let missing = read.is_err() && local_file(&address).is_some_and(|path| !path.present());
        if said && let Some(qt) = &qt {
            crate::backend::set_status(qt, read_line(&read.as_ref().map(|(m, a)| (m.serial, *a)).map_err(String::clone), &address, missing));
        }
        let (manifest, problem) = match read.map(|(manifest, _)| manifest) {
            Ok(manifest) => {
                // An entry this Sioul cannot use is left out alone: said in the log.
                for why in &manifest.left_out {
                    eprintln!("sioul: extensions: the list: left out: {why}");
                }
                (Some(manifest), None)
            }
            Err(problem) => {
                eprintln!("sioul: extensions: the list: {problem}");
                (None, Some(problem))
            }
        };
        if let Ok(mut listed) = LISTED.lock() {
            let kept = listed.take().and_then(|l| l.manifest);
            // A list that did not read leaves the last one shown, with why.
            *listed = Some(Listed { address, manifest: manifest.or(kept), problem, missing });
        }
        // Then each private list trusted here, apart (its own origin, its own serial).
        read_private_lists();
        if let Ok(mut reading) = READING.lock() {
            *reading = false;
        }
        if let Some(qt) = qt {
            show(qt);
        }
    }
}

/// Each private list set on this device and trusted here read from its own
/// origin, in the order they were trusted (docs/extensions.md, "Private
/// lists"): its offers whose ids another list holds, or whose files are on
/// another host, left out (`lists::standing`, said in the terminal), the
/// rest taken as the repository's list is (`apply_from`). A list that does
/// not read leaves its last offers shown, and its extensions running.
fn read_private_lists() {
    let set = load_config().extensions.private_lists;
    let path = state::path();
    let trusted: Vec<String> = state::load(&path).lists.iter().map(|l| l.address.clone()).filter(|a| set.contains(a)).collect();
    if let Ok(mut private) = PRIVATE.lock() {
        private.retain(|address, _| trusted.contains(address));
    }
    let mut earlier: Vec<(String, String)> = Vec::new();
    for address in trusted {
        let _ = state::change(&path, |s| {
            if let Some(l) = s.lists.iter_mut().find(|l| l.address == address) {
                l.checked = now();
            }
        });
        let read = store::read_manifest(&address, &address).and_then(|manifest| {
            let current = state::load(&path);
            let (stand, left_out) = lists::standing(&address, &manifest.offers, claimed_ids(&current).as_ref(), &earlier, &current);
            for (id, why) in &left_out {
                eprintln!("sioul: extensions: a private list: left out: {id}: {why}");
            }
            let kept = Manifest { offers: stand.into_iter().cloned().collect(), ..manifest.clone() };
            apply_from(&kept, &address, &address).map(|_| kept)
        });
        let (manifest, problem) = match read {
            Ok(manifest) => {
                earlier.extend(manifest.offers.iter().map(|o| (o.id.clone(), address.clone())));
                (Some(manifest), None)
            }
            Err(problem) => {
                eprintln!("sioul: extensions: a private list: {problem}");
                (None, Some(problem))
            }
        };
        if let Ok(mut private) = PRIVATE.lock() {
            let kept = private.remove(&address).and_then(|l| l.manifest);
            if let Some(kept) = &kept
                && manifest.is_none()
            {
                earlier.extend(kept.offers.iter().map(|o| (o.id.clone(), address.clone())));
            }
            private.insert(address.clone(), Listed { address: address.clone(), manifest: manifest.or(kept), problem, missing: false });
        }
    }
}

/// "Read the list" under a pasted address: the list read from there for
/// this look alone (nothing taken, nothing kept but what the page shows),
/// off the window's thread; the page then says where it comes from, what it
/// offers and what trusting it means. An address that cannot be a private
/// list is said at once, nothing fetched.
pub(crate) fn preview_list(qt: &QtThread, address: &str) {
    let address = address.trim().to_string();
    let refused = lists::refused(&address).map(|why| match why {
        "repository" => "extensions-private-refused-repository",
        "empty" => "extensions-private-refused-empty",
        _ => "extensions-private-refused-https",
    });
    if let Ok(mut preview) = PREVIEW.lock() {
        *preview = Some(Preview { address: address.clone(), reading: refused.is_none(), names: Vec::new(), problem: refused });
    }
    show(qt);
    if refused.is_some() {
        return;
    }
    let qt = qt.clone();
    crate::spawn_named("extensions", move || {
        let fr = french();
        let read = store::read_manifest(&address, &address);
        if let Err(problem) = &read {
            eprintln!("sioul: extensions: a pasted list: {problem}");
        }
        if let Ok(mut preview) = PREVIEW.lock()
            && preview.as_ref().is_some_and(|p| p.address == address)
        {
            *preview = Some(match read {
                Ok(manifest) => Preview { address: address.clone(), reading: false, names: manifest.offers.iter().map(|o| o.name.said(fr).to_string()).collect(), problem: None },
                Err(_) => Preview { address: address.clone(), reading: false, names: Vec::new(), problem: Some("extensions-private-unread") },
            });
        }
        show(&qt);
    });
}

/// "Cancel" under a pasted list: nothing kept of it.
pub(crate) fn cancel_preview(qt: &QtThread) {
    if let Ok(mut preview) = PREVIEW.lock() {
        *preview = None;
    }
    show(qt);
}

/// "Trust this list": the private list at `shown` (the one the page showed,
/// read for a look: pasted, or set on this device and read from its asked
/// row, `may_trust`) trusted on this
/// device from now on and set in its settings (`[extensions]
/// private_lists`, this device's own), then every list read at once.
pub(crate) fn trust_list(qt: &QtThread, shown: &str) {
    let shown = shown.trim().to_string();
    let previewed = PREVIEW.lock().ok().and_then(|p| p.clone()).is_some_and(|p| p.address == shown && p.problem.is_none() && !p.reading);
    if !may_trust(previewed, lists::refused(&shown).is_some()) {
        show(qt);
        return;
    }
    let trusted = state::change(&state::path(), |state| state.trust(&shown, now())).and_then(|_| sioul_core::config::add_extension_list(&crate::backend::config_path(), &shown));
    if let Err(problem) = trusted {
        eprintln!("sioul: extensions: a private list could not be noted as trusted: {problem}");
        crate::backend::set_status(qt, say("extensions-trust-not-kept", &[]));
        show(qt);
        return;
    }
    if let Ok(mut preview) = PREVIEW.lock() {
        *preview = None;
    }
    crate::backend::set_status(qt, say("extensions-private-trusted", &[("host", lists::host_of(&shown))]));
    read_list(Some(qt.clone()), false);
}

/// Whether a private list may be trusted: only one read for a look just now
/// (`preview_list`), which said where it comes from, what it offers and
/// what trusting it means, and that may be a private list. An address set
/// in the settings (by hand, or by an agent's `edit_config`) is read for a
/// look first too, never trusted on its being set (review R-RL-10).
fn may_trust(previewed: bool, refused: bool) -> bool {
    previewed && !refused
}

/// "Forget this list": its extensions removed from this device as Remove
/// does with their lessons kept (their contacts and appointments stay), the
/// list no longer trusted here nor set in this device's settings.
pub(crate) fn forget_list(qt: &QtThread, address: &str) {
    let address = address.trim().to_string();
    let ids: Vec<String> = state::load(&state::path()).extensions.iter().filter(|i| i.list == address && !i.leaving).map(|i| i.offer.id.clone()).collect();
    for id in &ids {
        remove(qt, id, true);
    }
    let forgotten = state::change(&state::path(), |state| state.lists.retain(|l| l.address != address)).and_then(|_| sioul_core::config::forget_extension_list(&crate::backend::config_path(), &address));
    if let Err(problem) = forgotten {
        eprintln!("sioul: extensions: a private list could not be forgotten: {problem}");
    }
    if let Ok(mut private) = PRIVATE.lock() {
        private.remove(&address);
    }
    crate::backend::set_status(qt, say("extensions-private-forgotten", &[("host", lists::host_of(&address))]));
    show(qt);
}

/// The private lists as the page shows them: each trusted here with one
/// line (when it was read and what it offers, why it did not read, or that
/// it has been silent for two weeks); each set on this device and not yet
/// trusted, with the question; and a pasted one being looked at.
fn private_json(state: &State) -> Value {
    let set = load_config().extensions.private_lists;
    let private = PRIVATE.lock().map(|p| p.iter().map(|(a, l)| (a.clone(), (l.manifest.as_ref().map(|m| m.offers.len()), l.problem.is_some()))).collect::<BTreeMap<_, _>>()).unwrap_or_default();
    let at = now();
    let trusted: Vec<Value> = state
        .lists
        .iter()
        .filter(|l| set.contains(&l.address))
        .map(|l| {
            let host = lists::host_of(&l.address);
            let (offers, failed) = private.get(&l.address).cloned().unwrap_or((None, false));
            let (line, warn) = if let Some(since) = l.silent_since(at) {
                (say("extensions-private-silent", &[("host", host.clone()), ("when", when(since))]), true)
            } else if failed {
                (say("extensions-private-problem", &[("host", host.clone())]), true)
            } else if l.answered == 0 {
                (say("extensions-private-never", &[("host", host.clone())]), false)
            } else {
                (say("extensions-private-read-on", &[("host", host.clone()), ("when", when(l.answered)), ("count", offers.unwrap_or(0).to_string())]), false)
            };
            json!({ "address": l.address, "host": host, "line": line, "warn": warn })
        })
        .collect();
    let asked: Vec<Value> = set.iter().filter(|a| !state.trusts(a) && lists::refused(a).is_none()).map(|a| json!({ "address": a, "line": say("extensions-private-trust-ask", &[("address", a.clone())]) })).collect();
    let preview = PREVIEW.lock().ok().and_then(|p| p.clone());
    let preview = preview.map(|p| {
        let host = lists::host_of(&p.address);
        let line = match (p.reading, p.problem) {
            (true, _) => say("extensions-reading", &[]),
            (false, Some(problem)) => say(problem, &[]),
            (false, None) => format!("{} {}", say("extensions-private-offers", &[("host", host.clone()), ("count", p.names.len().to_string()), ("names", p.names.join(", "))]), say("extensions-private-means", &[("host", host)])),
        };
        json!({ "address": p.address, "line": line, "reading": p.reading, "trustable": !p.reading && p.problem.is_none(), "warn": p.problem.is_some() })
    });
    json!({ "trusted": trusted, "asked": asked, "preview": preview.unwrap_or(Value::Null) })
}

/// Where an extension comes from, as its card's version line ends when this
/// device trusts a private list: Sioul's public list, or a private list's host.
fn from_words(list: &str) -> String {
    if list.is_empty() { say("extension-from-public", &[]) } else { say("extension-from-private", &[("host", lists::host_of(list))]) }
}

/// What a manifest read from its origin changes in this device's record.
#[derive(Debug, Default, PartialEq, Eq)]
struct Plan {
    /// Installed here and no longer listed: they stop, and say so.
    withdrawn: Vec<String>,
    /// Listed again after they were withdrawn: they may be enabled again.
    listed_again: Vec<String>,
    /// What an extension is given narrowed at once to what the manifest lists
    /// now (its hosts, its sign-in), its file unchanged: no question asked.
    narrowed: Vec<Offer>,
    /// A newer offer that asks for no more: taken now (its file downloaded when it changed).
    taken: Vec<Offer>,
    /// A newer offer that asks for more: waiting for the person's yes.
    waiting: Vec<Offer>,
    /// An update waiting that the manifest no longer offers: dropped.
    unwaited: Vec<String>,
}

/// Versions compared part by part (`0.10.0` after `0.9.1`), numbers as
/// numbers, any other part as text.
fn version_order(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| v.split(['.', '-', '+']).map(|p| p.parse::<u64>().map_or_else(|_| (1, 0, p.to_string()), |n| (0, n, String::new()))).collect::<Vec<_>>();
    parts(a).cmp(&parts(b))
}

/// What the offer accepted here may still be given under `listed`: its hosts
/// that `listed` names too, the methods both give, its sign-in only while
/// `listed` has one.
fn narrowed(accepted: &Offer, listed: &Offer) -> Offer {
    let hosts: Vec<String> = accepted.hosts.iter().filter(|h| listed.hosts.iter().any(|l| l.eq_ignore_ascii_case(h))).cloned().collect();
    let sign_in = if listed.sign_in.is_some() { accepted.sign_in.clone() } else { None };
    // Only the credential fields the list still names: no field is asked for that the list dropped.
    let credentials: Vec<CredField> = accepted.credentials.iter().filter(|c| listed.credentials.contains(c)).copied().collect();
    // Only the methods both give: a list that now says GET alone takes POST away at once.
    let methods = accepted.methods_under(listed);
    // Only the acts both offer: a list that drops one takes it away at once.
    let acts: Vec<String> = accepted.acts.iter().filter(|a| listed.acts.contains(a)).cloned().collect();
    Offer { hosts, methods, sign_in, credentials, acts, ..accepted.clone() }
}

/// The changes `manifest` brings to `state` (M1): an installed extension it
/// no longer lists stops; one it lists is given at once no more than the
/// manifest says; a newer offer is taken when it asks for no more, else waits.
/// Never an older version than the one in use (M3); an update waiting that
/// the manifest no longer offers is dropped; and nothing is fetched for an
/// extension disabled here (M4): it takes its update when enabled again.
#[cfg(test)]
fn plan(state: &State, manifest: &Manifest) -> Plan {
    plan_of(state, manifest, "")
}

/// `plan` for the extensions enabled from the list `list` alone ("" the
/// repository's): another list's are neither withdrawn nor updated by it.
fn plan_of(state: &State, manifest: &Manifest, list: &str) -> Plan {
    let mut plan = Plan::default();
    for installed in state.extensions.iter().filter(|i| !i.leaving && i.list == list) {
        let id = &installed.offer.id;
        let Some(offer) = manifest.offers.iter().find(|o| o.id == *id) else {
            if installed.enabled || installed.problem.as_deref() != Some("withdrawn") || installed.waiting.is_some() {
                plan.withdrawn.push(id.clone());
            }
            continue;
        };
        if installed.problem.as_deref() == Some("withdrawn") {
            plan.listed_again.push(id.clone());
        }
        if installed.waiting.as_ref().is_some_and(|w| w.sha256 != offer.sha256 || !offer.grants().asks_more_than(&installed.offer.grants())) {
            plan.unwaited.push(id.clone());
        }
        if offer.sha256 == installed.offer.sha256 && !offer.grants().asks_more_than(&installed.offer.grants()) {
            // The same file, asking no more: the manifest's offer as it is now.
            if *offer != installed.offer {
                plan.narrowed.push(offer.clone());
            }
            continue;
        }
        let less = narrowed(&installed.offer, offer);
        if less != installed.offer {
            plan.narrowed.push(less);
        }
        if !offer.usable() || !installed.enabled || version_order(&offer.version, &installed.offer.version) == std::cmp::Ordering::Less {
            continue;
        }
        if offer.grants().asks_more_than(&installed.offer.grants()) {
            plan.waiting.push(offer.clone());
        } else {
            plan.taken.push(offer.clone());
        }
    }
    plan
}

/// What a manifest changed here: the extensions updated to a version that
/// asks for no more, and the updates set waiting for the person's yes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Applied {
    taken: usize,
    waiting: usize,
}

/// A manifest read from its origin taken in this device's state: its serial
/// first (never lower than the last accepted here, or the whole manifest is
/// refused), then `plan`'s changes: withdrawn extensions stopped, what each
/// is given narrowed at once, a newer version taken when it asks for no
/// more, else set waiting for the person's yes. Files are downloaded outside
/// the state's lock.
fn apply(manifest: &Manifest, address: &str) -> Result<Applied, String> {
    apply_from(manifest, address, "")
}

/// `apply` for the list `list` ("" the repository's, else a private list's
/// address): its own serial (`State::accept_from`), and only the extensions
/// enabled from it.
fn apply_from(manifest: &Manifest, address: &str, list: &str) -> Result<Applied, String> {
    let path = state::path();
    state::change(&path, |state| {
        state.accept_from(list, manifest.serial, &manifest.sha256)?;
        // The main list's ids kept with what was accepted: what no private list may offer, even
        // before the main list is read again after a start (R-RL-9). Added to, never replaced: an
        // id the repository's list once held stays claimed after it withdraws it (R103e-13).
        if list.trim().is_empty() {
            state.listed = listed_with(&state.listed, manifest);
        }
        let at = now();
        match state.lists.iter_mut().find(|l| !list.is_empty() && l.address == list) {
            Some(private) => private.answered = at,
            None => state.checked = at,
        }
        Ok::<(), String>(())
    })??;
    let plan = plan_of(&state::load(&path), manifest, list);
    let mut taken = Vec::new();
    for offer in &plan.taken {
        let installed = state::load(&path).get(&offer.id).map(|i| i.offer.clone());
        let Some(old) = installed else { continue };
        if old.sha256 == offer.sha256 {
            taken.push((old, offer.clone()));
            continue;
        }
        match store::install(address, offer) {
            Ok(_) => taken.push((old, offer.clone())),
            Err(problem) => eprintln!("sioul: extensions: {}: an update: {problem}", offer.id),
        }
    }
    for id in &plan.withdrawn {
        let _ = state::append_log(&state::log_path(id), &[format!("{} sioul: no longer in the extensions' list: it no longer runs here", jiff::Timestamp::now())]);
    }
    state::change(&path, |state| {
        for id in &plan.withdrawn {
            if let Some(installed) = state.get_mut(id) {
                installed.enabled = false;
                if let Some(waiting) = installed.waiting.take() {
                    store::discard_file(&waiting);
                }
                installed.problem = Some("withdrawn".into());
            }
        }
        for id in &plan.listed_again {
            if let Some(installed) = state.get_mut(id)
                && installed.problem.as_deref() == Some("withdrawn")
            {
                installed.problem = None;
            }
        }
        for id in &plan.unwaited {
            if let Some(installed) = state.get_mut(id) {
                installed.waiting = None;
            }
        }
        for offer in &plan.narrowed {
            if let Some(installed) = state.get_mut(&offer.id)
                && installed.offer.sha256 == offer.sha256
            {
                installed.offer = offer.clone();
            }
        }
        for (old, offer) in &taken {
            if let Some(installed) = state.get_mut(&offer.id) {
                if old.sha256 != offer.sha256 {
                    store::discard_file(old);
                }
                installed.offer = offer.clone();
                installed.waiting = None;
            }
        }
        for offer in &plan.waiting {
            if let Some(installed) = state.get_mut(&offer.id) {
                installed.waiting = Some(offer.clone());
            }
        }
    })?;
    // Updated: a new version taken (narrowing alone is no update); waiting: newly set aside for a yes.
    let updated = taken.iter().filter(|(old, offer)| old.version != offer.version || old.sha256 != offer.sha256).count();
    Ok(Applied { taken: updated, waiting: plan.waiting.len() })
}

/// The offer of `id` in the lists last read, with the address its file is
/// fetched from beside.
fn offered(id: &str) -> Option<(Offer, String)> {
    offered_in(id).map(|(offer, address, _)| (offer, address))
}

/// The offer of `id` in the lists last read: the repository's, unless that
/// id is installed here from a private list (then it waits: `lists::waits_for`);
/// else the private list whose offers hold it (ids are unique across lists).
/// With the address its file is fetched from beside, and its list's address
/// ("" the repository's).
fn offered_in(id: &str) -> Option<(Offer, String, String)> {
    let state = state::load(&state::path());
    if lists::waits_for(&state, id).is_none() {
        let main = LISTED.lock().ok().and_then(|l| {
            let l = l.as_ref()?;
            Some((l.manifest.as_ref()?.offers.iter().find(|o| o.id == id)?.clone(), l.address.clone()))
        });
        if let Some((offer, address)) = main {
            return Some((offer, address, String::new()));
        }
    }
    let private = PRIVATE.lock().ok()?;
    state.lists.iter().find_map(|list| {
        let offer = private.get(&list.address)?.manifest.as_ref()?.offers.iter().find(|o| o.id == id)?.clone();
        Some((offer, list.address.clone(), list.address.clone()))
    })
}

/// The offer of `id` in the list it was enabled from (`Installed::list`), as
/// last read here: the repository's, or that private list's.
fn listed_in(list: &str, id: &str) -> Option<Offer> {
    let manifest_offer = |listed: &Listed| listed.manifest.as_ref().and_then(|m| m.offers.iter().find(|o| o.id == id).cloned());
    if list.is_empty() {
        return LISTED.lock().ok().and_then(|l| l.as_ref().and_then(manifest_offer));
    }
    PRIVATE.lock().ok().and_then(|p| p.get(list).and_then(manifest_offer))
}

/// Every id a main list holds, those of its entries this Sioul cannot use
/// included, sorted, each once.
fn listed_ids(manifest: &Manifest) -> Vec<String> {
    let ids: BTreeSet<String> = manifest.offers.iter().map(|o| o.id.clone()).chain(manifest.left_out_ids.iter().cloned()).collect();
    ids.into_iter().collect()
}

/// The ids kept as the repository's (`State::listed`): those held already and
/// the accepted list's, so that an id withdrawn from the list, or a whole set
/// left behind when the main list's address changes, can never be taken by a
/// private list afterwards (its keyring entry, its marks on cards and events).
fn listed_with(held: &[String], manifest: &Manifest) -> Vec<String> {
    let ids: BTreeSet<String> = held.iter().cloned().chain(listed_ids(manifest)).collect();
    ids.into_iter().collect()
}

/// The ids the main list offers, as read in this run or as kept with what
/// was last accepted here (`State::listed`), less those installed here from
/// a private list (their entry waits): what a private list may not offer.
/// None while neither is known: a private list then offers nothing new
/// (`lists::standing`, review R-RL-9).
fn claimed_ids(state: &State) -> Option<BTreeSet<String>> {
    let read: Option<Vec<String>> = LISTED.lock().ok().and_then(|l| l.as_ref().and_then(|l| l.manifest.as_ref()).map(listed_ids));
    claimed_from(read, state)
}

/// `claimed_ids` from what this run read of the main list (`read`) and what
/// the state kept, both counted.
fn claimed_from(read: Option<Vec<String>>, state: &State) -> Option<BTreeSet<String>> {
    if read.is_none() && state.listed.is_empty() {
        return None;
    }
    Some(read.into_iter().flatten().chain(state.listed.iter().cloned()).filter(|id| lists::waits_for(state, id).is_none()).collect())
}

// ---------------------------------------------------------------- the person's acts

/// Enable: the file downloaded, checked against the manifest and
/// kept; then a sign-in asked for, or a first refresh.
pub(crate) fn enable(qt: &QtThread, id: &str) {
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        let installed = state::load(&state::path()).get(&id).cloned();
        let withdrawn = installed.as_ref().is_some_and(|i| i.problem.as_deref() == Some("withdrawn"));
        let enabled = installed.map(|i| i.offer).filter(|_| !withdrawn);
        // Sioul's own GitHub connector was on here: its list, switches and token move here, the
        // lists given before the record says it is enabled (`enabled_after_move`).
        let moving = || id == sioul_core::github::EXTENSION && (load_config().github.enabled || connector_token().is_ok_and(|t| t.is_some()));
        let mut handed = None;
        let outcome = match enabled {
            // Installed before, disabled since: enabled again as it was accepted.
            Some(offer) if store::checked_file(&offer).is_ok() => {
                let (recorded, token) = enabled_after_move(moving(), begin_move, || {
                    state::change(&state::path(), |s| {
                        if let Some(i) = s.get_mut(&id) {
                            i.enabled = true;
                        }
                    })
                });
                handed = token;
                recorded
            }
            _ if withdrawn => Err(say("extension-not-listed", &[])),
            _ => match offered_in(&id) {
                None => Err(say("extension-not-listed", &[])),
                Some((offer, ..)) if !offer.usable() => Err(say("extension-needs-newer-sioul", &[])),
                Some((offer, address, list)) => store::install(&address, &offer).and_then(|_| {
                    let (recorded, token) = enabled_after_move(moving(), begin_move, || {
                        state::change(&state::path(), |s| {
                            s.extensions.retain(|i| i.offer.id != offer.id);
                            // Its list noted: its updates and its withdrawal come from there alone.
                            s.extensions.push(Installed::from_list(offer.clone(), &list));
                        })
                    });
                    handed = token;
                    recorded
                }),
            },
        };
        let name = name_of(&id);
        match outcome {
            Ok(()) => {
                crate::backend::set_status(&qt, say("extension-enabled", &[("name", name)]));
                let installed = state::load(&state::path()).get(&id).cloned();
                match (installed, handed) {
                    (Some(installed), Some(token)) if installed.offer.credentials.contains(&CredField::Token) => {
                        signing_in(&qt, &id, &installed, None, &[(CredField::Token, token)]);
                    }
                    (Some(installed), _) if !installed.offer.signs_in() => refresh(Some(&qt), &id),
                    _ => {}
                }
            }
            Err(problem) => {
                eprintln!("sioul: extensions: {id}: enabling: {problem}");
                crate::backend::set_status(&qt, say("extension-not-enabled", &[("name", name)]));
            }
        }
        show(&qt);
    });
}

/// What an extension turned off or removed had wrong closes, on a thread of its own.
fn issues_off(id: &str) {
    let id = id.to_string();
    crate::spawn_named("extensions", move || crate::issues::during("extension", |issues| issues.off(&id)));
}

/// Disable: it no longer runs here; its sign-in and its lessons stay.
pub(crate) fn disable(qt: &QtThread, id: &str) {
    let _ = state::change(&state::path(), |s| {
        if let Some(i) = s.get_mut(id) {
            i.enabled = false;
        }
    });
    issues_off(id);
    crate::backend::set_status(qt, say("extension-disabled", &[("name", name_of(id))]));
    show(qt);
}

/// How long Remove waits for a call under way to end: it ends at its next
/// ask or slice once the extension is marked as leaving; a web request may
/// still take its 30 seconds.
const ENDING: std::time::Duration = std::time::Duration::from_secs(45);
/// A sign-in the keyring refused to forget is tried again this often.
const FORGET_AGAIN: i64 = 6 * 3600;
/// When this process last tried to forget the sign-ins of extensions removed.
static FORGOT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Remove (K1): the extension marked as leaving (nothing schedules it, a call
/// under way ends at its next ask, never writing its secret back), its
/// sign-in page closed, the call waited for; then its sign-in forgotten, its
/// files and log taken out, its lessons taken out of the person's calendars
/// when `keep` is false (the calendars stay), its contacts left in every
/// case (this device's notes of them and the address books chosen for it
/// go), and its record gone. While the keyring refuses, the record stays,
/// marked, and the sign-in is tried again later (`forget_leaving`).
pub(crate) fn remove(qt: &QtThread, id: &str, keep: bool) {
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        let name = name_of(&id);
        let _ = state::change(&state::path(), |s| {
            if let Some(i) = s.get_mut(&id) {
                i.leaving = true;
                i.enabled = false;
            }
        });
        cancel_page(&id);
        cancel_form(&id);
        // The call under way, here or in another process, ends: its lock is ours once it has.
        let started = std::time::Instant::now();
        let held = loop {
            if let Some(held) = run_lock(&id) {
                break held;
            }
            if started.elapsed() > ENDING {
                break None;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        };
        crate::issues::during("extension", |issues| issues.off(&id));
        let installed = state::load(&state::path()).get(&id).cloned();
        let mut taken = true;
        if let Some(installed) = &installed {
            store::discard_file(&installed.offer);
            if let Some(waiting) = &installed.waiting {
                store::discard_file(waiting);
            }
        }
        // Its contacts and its tasks stay as they are, whatever is said of its lessons:
        // only this device's notes of its cards go, its memo, and the address books
        // and task lists chosen for it.
        cards::forget(&id);
        if let Err(why) = state::forget_memo(&id) {
            eprintln!("sioul: extensions: {id}: its memo: {why}");
        }
        let unset = if keep {
            sioul_core::config::forget_extension_books(&crate::backend::config_path(), &id)
        } else {
            // Every lesson of it, whatever calendar and agenda, by the form of its UID (never
            // the last reply's list, R2 d); the calendars themselves stay.
            let (_, refused) = door().take_out(&id);
            taken = refused == 0;
            // The calendars chosen for it leave the shared settings: another device that
            // still runs it writes nothing until one is chosen again there (R2 c);
            // its busy choices and its address books leave with them.
            sioul_core::config::forget_extension(&crate::backend::config_path(), &id)
        };
        if let Err(why) = unset {
            eprintln!("sioul: extensions: {id}: its calendars and address books in the settings: {why}");
        }
        let forgotten = forget(&id);
        drop(held);
        let line = if !forgotten {
            say("extension-removed-keyring", &[("name", name)])
        } else if !taken {
            say("extension-removed-agendas-stay", &[("name", name)])
        } else if keep {
            say("extension-removed-kept", &[("name", name)])
        } else {
            say("extension-removed", &[("name", name)])
        };
        crate::backend::set_status(&qt, line);
        show(&qt);
    });
}

/// The sign-in of `id` forgotten: then its record, its log and its lock go;
/// else its record stays, marked as leaving. Whether it was.
fn forget(id: &str) -> bool {
    if store::forget_secret(id).is_err() {
        return false;
    }
    let gone = state::change(&state::path(), |s| s.extensions.retain(|i| !(i.offer.id == id && i.leaving)));
    let _ = crate::files::remove_file(state::log_path(id));
    let _ = crate::files::remove_file(run_lock_path(id));
    gone.is_ok()
}

/// The sign-ins of extensions removed while the keyring refused, tried again
/// at the first minute of the window and every six hours (never each minute:
/// a locked keyring may ask for its password).
fn forget_leaving(now: i64) {
    if now - FORGOT.load(std::sync::atomic::Ordering::Relaxed) < FORGET_AGAIN {
        return;
    }
    FORGOT.store(now, std::sync::atomic::Ordering::Relaxed);
    let leaving: Vec<String> = state::load(&state::path()).extensions.iter().filter(|i| i.leaving).map(|i| i.offer.id.clone()).collect();
    for id in leaving {
        if run_lock(&id).is_some() && forget(&id) {
            eprintln!("sioul: extensions: {id}: its sign-in forgotten, at last");
        }
    }
}

/// A "new" choice of the page with the name the person typed:
/// `new:<account>/<name>` (an account's id is one folder name, never a
/// `/`). None for a choice without a name, or another choice: Sioul never
/// names a new calendar, address book or list itself (the hard rule of
/// 3 December 2026).
fn typed_new(choice: &str) -> Option<(&str, &str)> {
    let (account, name) = choice.strip_prefix("new:")?.split_once('/')?;
    Some((account, name.trim())).filter(|(a, n)| !a.is_empty() && !n.is_empty())
}

/// The collection of `account` already named `name` (its display name,
/// trimmed, in any case) among `found`: what a "new" choice takes rather
/// than making a second one of the same name. A choice made again, because
/// the page had not shown the first yet or went back to its top meanwhile,
/// made a second address book with the set's name on 3 December 2026; the
/// book, calendar or list of that name, there already, is the one the choice
/// asked for. Only one an earlier "new" made can be it (`made_for_a_set`):
/// never someone else's shared with the person, nor one of the person's own
/// that holds their own events or cards (a calendar named after a child, the
/// other parent's or the person's): those stay as they are, and a new one is
/// made, as the menu says.
fn same_named(found: impl IntoIterator<Item = sioul_core::vdir::Collection>, account: &str, name: &str) -> Option<sioul_core::vdir::Collection> {
    let name = name.trim();
    let there = |c: &sioul_core::vdir::Collection| if account == sioul_core::vdir::ALONE { c.alone() } else { c.account == account && !c.alone() };
    found.into_iter().find(|c| there(c) && !name.is_empty() && c.name.trim().to_lowercase() == name.to_lowercase() && made_for_a_set(c))
}

/// Whether a collection is one a "new" choice made for an extension's set:
/// not someone else's (its server's word, `State::owned`), and holding
/// nothing but what extensions brought (each item carries Sioul's mark of an
/// extension, or an extension's event UID), or nothing yet.
fn made_for_a_set(collection: &sioul_core::vdir::Collection) -> bool {
    if sioul_core::vdir::State::load(&collection.state_path()).owned == Some(false) {
        return false;
    }
    let entries = match crate::files::read_dir(&collection.dir) {
        Ok(entries) => entries,
        // No folder yet: nothing in it.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let uid_domain = format!("@{}", sioul_core::extensions::UID_DOMAIN);
    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ics" || x == "vcf")).all(|path| {
        // Unfolded: a long UID line is folded by some servers.
        crate::files::read_to_string(&path).is_ok_and(|text| {
            let text = text.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", "").replace("\n\t", "");
            text.contains(sioul_core::extensions::cards::MARK_LINE) || text.contains(&uid_domain)
        })
    })
}

/// The page's choices (a calendar, an address book, a task list), off the
/// window's thread: each reads the record and the settings, may make a
/// collection, and writes the shared settings, which the window's thread
/// never does (docs/store.md, "Threads"; the GitHub review of 3 December
/// 2026, M3). One thread, the choices in the order asked, so that two made
/// in a breath are written as made; it ends when none waits.
#[derive(Default, Clone)]
pub(crate) struct Choices(std::sync::Arc<Mutex<ChoicesLine>>);

#[derive(Default)]
struct ChoicesLine {
    waiting: std::collections::VecDeque<Box<dyn FnOnce() + Send>>,
    running: bool,
}

impl Choices {
    /// `work` made after the choices asked before it, on the choices'
    /// thread, started when none runs. Returns at once.
    pub(crate) fn ask(&self, work: impl FnOnce() + Send + 'static) {
        let mut line = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        line.waiting.push_back(Box::new(work));
        if std::mem::replace(&mut line.running, true) {
            return;
        }
        drop(line);
        let line = std::sync::Arc::clone(&self.0);
        crate::spawn_named("extensions", move || {
            loop {
                let next = {
                    let mut line = line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    match line.waiting.pop_front() {
                        Some(next) => next,
                        None => {
                            line.running = false;
                            return;
                        }
                    }
                };
                // A panic on bad data leaves the choices after it free to run.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(next));
            }
        });
    }
}

/// The calendar an agenda's lessons go into, chosen on the page. `choice`
/// is `new:<account>/<name>`, a new calendar there under the name typed (made as
/// Agenda ⚙'s New agenda makes one, on its server by the next sync), or
/// "place:<account/id>", one of the person's own that may be written
/// (`door::writable`). Kept in the shared settings, so that every device
/// writes into it; the agenda's lessons in the calendar chosen before are
/// taken out of it; then a refresh writes them into the new one. On the
/// choices' thread (`Choices`).
pub(crate) fn choose_calendar(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, agenda: &str, choice: &str) {
    let (qt, held, id, agenda, choice) = (qt.clone(), std::sync::Arc::clone(shared), id.to_string(), agenda.to_string(), choice.to_string());
    shared.extension_choices.ask(move || calendar_chosen(&qt, &held, &id, &agenda, &choice));
}

fn calendar_chosen(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, agenda: &str, choice: &str) {
    let Some(installed) = state::load(&state::path()).get(id).cloned() else { return };
    let Some(brought) = installed.agendas.iter().find(|a| a.id == agenda).cloned() else { return };
    let place = if choice.starts_with("new:") && typed_new(choice).is_none() {
        crate::backend::set_status(qt, say("extension-new-needs-name", &[]));
        return;
    } else if let Some(made) = typed_new(choice).and_then(|(account, name)| same_named(sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().filter(|c| c.holds("VEVENT") && door::writable(c)), account, name)) {
        format!("{}/{}", made.account, made.id)
    } else if let Some((account, name)) = typed_new(choice) {
        match crate::servers::make(qt, shared, &json!({ "account": account, "name": name }).to_string()) {
            Ok(place) => place,
            Err(why) => {
                crate::backend::set_status(qt, why);
                return;
            }
        }
    } else if let Some(place) = choice.strip_prefix("place:").filter(|p| door::calendar_at(p).is_some_and(|c| door::writable(&c))) {
        place.to_string()
    } else {
        crate::backend::set_status(qt, say("extension-agenda-gone", &[]));
        show(qt);
        return;
    };
    let before = chosen_calendars(id).and_then(|c| c.get(agenda).cloned());
    if let Err(why) = sioul_core::config::set_extension_calendar(&crate::backend::config_path(), id, agenda, &place) {
        eprintln!("sioul: extensions: {id}: a calendar chosen: {why}");
        crate::backend::set_status(qt, say("extension-calendar-not-kept", &[]));
        return;
    }
    let _ = state::change(&state::path(), |s| {
        if let Some(a) = s.get_mut(id).and_then(|i| i.agendas.iter_mut().find(|a| a.id == agenda)) {
            a.problem = None;
        }
    });
    crate::backend::set_status(qt, say("extension-calendar-chosen", &[("name", brought.name.clone())]));
    show(qt);
    let (qt, id, agenda) = (qt.clone(), id.to_string(), agenda.to_string());
    crate::spawn_named("extensions", move || {
        // Its lessons leave the calendar chosen before: they go into this one now.
        if let Some(old) = before.filter(|old| *old != place).and_then(|old| door::calendar_at(&old)) {
            let (removed, refused) = door::take_out_of(&old, &id, &agenda);
            let _ = state::append_log(&state::log_path(&id), &[format!("{} sioul: agenda {agenda}: another calendar chosen; {removed} lessons taken out of the one before, {refused} refused", jiff::Timestamp::now())]);
        }
        if installed.enabled && may_run(&installed) {
            refresh(Some(&qt), &id);
        }
    });
}

/// Whether an agenda's lessons count as the person's own busy time, chosen on
/// the page (the toggle beside the calendar). Kept in the shared settings
/// (`[extensions.busy]`), so every device writes the same transparency; then
/// a refresh writes the lessons again with it (`TRANSP:OPAQUE` or
/// `TRANSPARENT`). A shared setting like the calendar choice, not a secret.
pub(crate) fn choose_busy(qt: &QtThread, id: &str, agenda: &str, counts: bool) {
    let Some(installed) = state::load(&state::path()).get(id).cloned() else { return };
    if let Err(why) = sioul_core::config::set_extension_busy(&crate::backend::config_path(), id, agenda, counts) {
        eprintln!("sioul: extensions: {id}: a busy choice: {why}");
        crate::backend::set_status(qt, say("extension-calendar-not-kept", &[]));
        return;
    }
    // The calendar its lessons are in now, to take them out of so the refresh writes them fresh.
    let place = chosen_calendars(id).and_then(|c| c.get(agenda).cloned());
    show(qt);
    let (qt, id, agenda) = (qt.clone(), id.to_string(), agenda.to_string());
    crate::spawn_named("extensions", move || {
        let _ = state::append_log(&state::log_path(&id), &[format!("{} sioul: agenda {agenda}: busy time set to {counts}", jiff::Timestamp::now())]);
        // The busy mark is not part of the lesson's hash, so a refresh alone would
        // leave the events already written as they are: they are taken out first,
        // then the refresh writes them again with the transparency now chosen (the
        // way a calendar change relocates them). A device whose fetch is not the
        // freshest writes nothing; another device's next refresh restores them.
        if let Some(calendar) = place.and_then(|p| door::calendar_at(&p)) {
            let (removed, refused) = door::take_out_of(&calendar, &id, &agenda);
            let _ = state::append_log(&state::log_path(&id), &[format!("{} sioul: agenda {agenda}: {removed} lessons taken out to rewrite their busy state, {refused} refused", jiff::Timestamp::now())]);
        }
        if installed.enabled && may_run(&installed) {
            refresh(Some(&qt), &id);
        }
    });
}

/// The address book a set's contacts go into, chosen on the page. `choice`
/// is `new:<account>/<name>`, a new address book there under the name typed (made
/// as Contacts ⚙ makes one, on its server by the next sync), or
/// "place:<account/id>", one of the person's own that may be written
/// (`cards::writable`). Kept in the shared settings, so that every device
/// writes into it; the cards the door made in the book chosen before move
/// into it (`cards::move_made`), those it only bound stay where they are;
/// then a refresh writes the set into it. On the choices' thread (`Choices`).
pub(crate) fn choose_book(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, choice: &str) {
    let (qt, held, id, set, choice) = (qt.clone(), std::sync::Arc::clone(shared), id.to_string(), set.to_string(), choice.to_string());
    shared.extension_choices.ask(move || book_chosen(&qt, &held, &id, &set, &choice));
}

fn book_chosen(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, choice: &str) {
    let Some(installed) = state::load(&state::path()).get(id).cloned() else { return };
    let Some(brought) = installed.contacts.iter().find(|s| s.id == set).cloned() else { return };
    let place = if choice.starts_with("new:") && typed_new(choice).is_none() {
        crate::backend::set_status(qt, say("extension-new-needs-name", &[]));
        return;
    } else if let Some(made) = typed_new(choice).and_then(|(account, name)| same_named(sioul_core::vdir::collections(sioul_core::vdir::Kind::Contacts).into_iter().filter(cards::writable), account, name)) {
        format!("{}/{}", made.account, made.id)
    } else if let Some((account, name)) = typed_new(choice) {
        match sioul_core::addressbooks::make(&load_config(), account, name, tr()) {
            Ok(made) => {
                crate::pim::nudge(shared, &made.account);
                crate::pim::show_pim(qt, shared);
                format!("{}/{}", made.account, made.id)
            }
            Err(why) => {
                crate::backend::set_status(qt, why);
                return;
            }
        }
    } else if let Some(place) = choice.strip_prefix("place:").filter(|p| cards::book_at(p).is_some_and(|b| cards::writable(&b))) {
        place.to_string()
    } else {
        crate::backend::set_status(qt, say("extension-contacts-gone", &[]));
        show(qt);
        return;
    };
    let before = chosen_books(id).and_then(|c| c.get(set).cloned());
    if let Err(why) = sioul_core::config::set_extension_book(&crate::backend::config_path(), id, set, &place) {
        eprintln!("sioul: extensions: {id}: an address book chosen: {why}");
        crate::backend::set_status(qt, say("extension-book-not-kept", &[]));
        return;
    }
    let _ = state::change(&state::path(), |s| {
        if let Some(c) = s.get_mut(id).and_then(|i| i.contacts.iter_mut().find(|c| c.id == set)) {
            c.problem = None;
        }
    });
    crate::backend::set_status(qt, say("extension-book-chosen", &[("name", brought.name.clone())]));
    show(qt);
    let (qt, id, set) = (qt.clone(), id.to_string(), set.to_string());
    crate::spawn_named("extensions", move || {
        // The cards it made leave the book chosen before for this one; those it bound stay with their person.
        if let Some((old, new)) = before.filter(|old| *old != place).and_then(|old| cards::book_at(&old)).zip(cards::book_at(&place)) {
            let (moved, left) = cards::move_made(&old, &new, &id, &set);
            let _ = state::append_log(&state::log_path(&id), &[format!("{} sioul: contacts {set}: another address book chosen; {moved} cards moved into it, {left} left", jiff::Timestamp::now())]);
        }
        if installed.enabled && may_run(&installed) {
            refresh(Some(&qt), &id);
        }
    });
}

/// « They are not my clients », or the way back (`mine`), for the people of a set: kept in the shared
/// settings first, which alone keeps a refresh from making them again; then the clients it made go,
/// or return (`clients::extension::decline_set`, `undecline_set`). Their cards stay. On the choices'
/// thread (`Choices`).
pub(crate) fn choose_clients(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, mine: bool) {
    let (qt, held, id, set) = (qt.clone(), std::sync::Arc::clone(shared), id.to_string(), set.to_string());
    shared.extension_choices.ask(move || {
        if let Err(why) = sioul_core::config::set_extension_clients(&crate::backend::config_path(), &id, &set, mine) {
            eprintln!("sioul: extensions: {id}: whose clients a set is: {why}");
            crate::backend::set_status(&qt, say("extension-book-not-kept", &[]));
            return;
        }
        match crate::clientsview::set_is_mine(&held, &id, &set, mine) {
            Ok(said) => crate::backend::set_status(&qt, said),
            Err(why) => crate::backend::set_status(&qt, why),
        }
        show(&qt);
        // Theirs again: those never made are made by a refresh.
        if mine && state::load(&state::path()).get(&id).is_some_and(|i| i.enabled && may_run(i)) {
            let (qt, id) = (qt.clone(), id.clone());
            crate::spawn_named("extensions", move || refresh(Some(&qt), &id));
        }
    });
}

/// The task list a set's tasks go into, chosen on the page. `choice` is ""
/// (not brought: nothing more is written for it, its tasks stay as they
/// are), `new:<account>/<name>`, a new list there under the name typed (made as
/// Tasks ⚙ makes one, on its server by the next sync), or
/// `"place:<account/id>"`, one of the person's own that may receive them
/// (`listed_tasks::writable`). Kept in the shared settings, so that every
/// device writes into it; the tasks already made stay in their list (a task
/// may have steps and ties there); then a refresh writes the set. On the
/// choices' thread (`Choices`).
pub(crate) fn choose_list(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, choice: &str) {
    let (qt, held, id, set, choice) = (qt.clone(), std::sync::Arc::clone(shared), id.to_string(), set.to_string(), choice.to_string());
    shared.extension_choices.ask(move || list_chosen(&qt, &held, &id, &set, &choice));
}

fn list_chosen(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, id: &str, set: &str, choice: &str) {
    let Some(installed) = state::load(&state::path()).get(id).cloned() else { return };
    let Some(brought) = installed.tasks.iter().find(|s| s.id == set).cloned() else { return };
    let place = if choice.is_empty() {
        String::new()
    } else if choice.starts_with("new:") && typed_new(choice).is_none() {
        crate::backend::set_status(qt, say("extension-new-needs-name", &[]));
        return;
    } else if let Some(made) = typed_new(choice).and_then(|(account, name)| {
        let config = load_config();
        same_named(sioul_core::tasks::lists().into_iter().filter(|l| listed_tasks::writable(l, &config)), account, name)
    }) {
        format!("{}/{}", made.account, made.id)
    } else if let Some((account, name)) = typed_new(choice) {
        match crate::servers::make(qt, shared, &json!({ "account": account, "name": name, "events": false, "tasks": true }).to_string()) {
            Ok(place) => place,
            Err(why) => {
                crate::backend::set_status(qt, why);
                return;
            }
        }
    } else if let Some(place) = choice.strip_prefix("place:").filter(|p| listed_tasks::list_at(p).is_some_and(|l| listed_tasks::writable(&l, &load_config()))) {
        place.to_string()
    } else {
        crate::backend::set_status(qt, say("extension-tasks-gone", &[]));
        show(qt);
        return;
    };
    if let Err(why) = sioul_core::config::set_extension_list(&crate::backend::config_path(), id, set, &place) {
        eprintln!("sioul: extensions: {id}: a task list chosen: {why}");
        crate::backend::set_status(qt, say("extension-list-not-kept", &[]));
        return;
    }
    let _ = state::change(&state::path(), |s| {
        if let Some(t) = s.get_mut(id).and_then(|i| i.tasks.iter_mut().find(|t| t.id == set)) {
            t.problem = None;
        }
    });
    // A list newly chosen gets a whole read: the memo forgotten, the extension asks its
    // service afresh rather than only what changed since its last run. Never one that brings
    // money: its memo says which payments it brought, and they would be counted twice.
    if !place.is_empty()
        && installed.money.is_empty()
        && place != brought.list
        && let Err(why) = state::forget_memo(id)
    {
        eprintln!("sioul: extensions: {id}: its memo: {why}");
    }
    let said = if place.is_empty() { "extension-list-stopped" } else { "extension-list-chosen" };
    crate::backend::set_status(qt, say(said, &[("name", brought.name.clone())]));
    show(qt);
    if !place.is_empty() && installed.enabled && may_run(&installed) {
        let (qt, id) = (qt.clone(), id.to_string());
        crate::spawn_named("extensions", move || refresh(Some(&qt), &id));
    }
}

/// Yes to an update that asks for more: installed, what it is given now its own.
pub(crate) fn accept(qt: &QtThread, id: &str) {
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        if let Some(said) = take_update(&id, true) {
            crate::backend::set_status(&qt, said.unwrap_or_else(|failed| failed));
        }
        show(&qt);
    });
}

/// "Update to version …" on a card: the newer version the manifest offers,
/// which asks for no more than the one in use (one that asks for more waits
/// for its yes: `accept`), downloaded, checked and taken.
pub(crate) fn update(qt: &QtThread, id: &str) {
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        if let Some(said) = take_update(&id, false) {
            crate::backend::set_status(&qt, said.unwrap_or_else(|failed| failed));
        }
        show(&qt);
    });
}

/// "Update all": every update offered here taken, each as its own button
/// would (the window asked first for those that ask for more); one sentence
/// says how many.
pub(crate) fn update_all(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("extensions", move || {
        let ids: Vec<(String, bool)> = state::load(&state::path()).extensions.iter().filter(|i| !i.leaving).filter_map(|i| update_here(i).map(|(_, waits)| (i.offer.id.clone(), waits))).collect();
        let mut updated = 0;
        let mut failed = None;
        for (id, waits) in ids {
            match take_update(&id, waits) {
                Some(Ok(_)) => updated += 1,
                Some(Err(said)) => failed = Some(said),
                None => {}
            }
        }
        // How many were updated; one that could not be, said after.
        let said = [(updated > 0).then(|| say("extensions-updated-all", &[("count", updated.to_string())])), failed].into_iter().flatten().collect::<Vec<_>>().join(" ");
        if !said.is_empty() {
            crate::backend::set_status(&qt, said);
        }
        show(&qt);
    });
}

/// The update offered to an extension installed here, and whether it waits
/// for the person's yes (it asks for more: `Installed::waiting`); none when
/// it runs the newest version the manifest offers, or is disabled here (it
/// takes its update when enabled again, M4). `listed`: its offer in the
/// manifest last read.
fn update_of(installed: &Installed, listed: Option<&Offer>) -> Option<(Offer, bool)> {
    if !installed.enabled || installed.leaving {
        return None;
    }
    if let Some(waiting) = &installed.waiting {
        return Some((waiting.clone(), true));
    }
    let listed = listed.filter(|l| l.id == installed.offer.id)?;
    let newer = version_order(&listed.version, &installed.offer.version) == std::cmp::Ordering::Greater && listed.sha256 != installed.offer.sha256;
    (listed.usable() && newer && !listed.grants().asks_more_than(&installed.offer.grants())).then(|| (listed.clone(), false))
}

/// `update_of` against the list it was enabled from, as last read
/// (`LISTED` or `PRIVATE`, taken here: never while it is held).
fn update_here(installed: &Installed) -> Option<(Offer, bool)> {
    let listed = listed_in(&installed.list, &installed.offer.id);
    update_of(installed, listed.as_ref())
}

/// `offer` made the version in use of `id` in `state`, only over the version
/// whose SHA-256 is `from` (the one the update started from) and not while
/// Remove runs: the offer it replaced, whose file is to discard. Otherwise
/// nothing changes, and whether the file downloaded for `offer` is still
/// needed (the one in use, or the update waiting).
fn take_over(state: &mut State, id: &str, from: &str, offer: &Offer) -> Result<Offer, bool> {
    let Some(i) = state.get_mut(id) else { return Err(false) };
    if i.leaving || i.offer.sha256 != from {
        return Err(i.offer.sha256 == offer.sha256 || i.waiting.as_ref().is_some_and(|w| w.sha256 == offer.sha256));
    }
    // A new sign-in asked for: the old one no longer counts.
    if i.offer.sign_in != offer.sign_in {
        i.signed_in = false;
    }
    i.waiting = None;
    Ok(std::mem::replace(&mut i.offer, offer.clone()))
}

/// The update offered to `id` taken: its file downloaded and checked against
/// the manifest, then made the version in use, the file before
/// discarded (until then the version before runs, as before); `waiting` for
/// the one that asked for more, said yes to. The sentence to say, `Err` when
/// it could not be taken; none when nothing is offered.
fn take_update(id: &str, waiting: bool) -> Option<Result<String, String>> {
    let installed = state::load(&state::path()).get(id).cloned()?;
    let (offer, waits) = update_here(&installed)?;
    if waits != waiting {
        return None;
    }
    // Its file fetched beside the list it was enabled from.
    let address = if installed.list.is_empty() { load_config().extensions.manifest_address().to_string() } else { installed.list.clone() };
    match store::install(&address, &offer) {
        Ok(_) => {
            // Taken only over the version the update started from: a list read meanwhile
            // may have taken a newer one (or Remove begun), which an older update never
            // replaces (M3); the file just downloaded then goes, unless it is the one in use.
            let taken = state::change(&state::path(), |s| match take_over(s, id, &installed.offer.sha256, &offer) {
                Ok(before) => {
                    if before.sha256 != offer.sha256 {
                        store::discard_file(&before);
                    }
                    true
                }
                Err(keep) => {
                    if !keep {
                        store::discard_file(&offer);
                    }
                    false
                }
            });
            if taken != Ok(true) {
                note(id, &format!("the update to version {} was not taken: the version in use changed meanwhile", offer.version));
                return None;
            }
            note(id, &format!("updated to version {}", offer.version));
            Some(Ok(say("extension-updated", &[("name", name_of(id)), ("version", offer.version.clone())])))
        }
        Err(problem) => {
            eprintln!("sioul: extensions: {id}: an update: {problem}");
            note(id, &format!("the update to version {} could not be taken: its file could not be downloaded, or is not the one the list names", offer.version));
            Some(Err(say("extension-update-failed", &[("name", name_of(id))])))
        }
    }
}

fn name_of(id: &str) -> String {
    let fr = french();
    state::load(&state::path()).get(id).map(|i| i.offer.name.said(fr).to_string()).or_else(|| offered(id).map(|(o, _)| o.name.said(fr).to_string())).unwrap_or_else(|| id.to_string())
}

// ---------------------------------------------------------------- the runs

/// The log's lines of one call written, under a line saying which.
fn keep_log(id: &str, what: &str, outcome: &Outcome) {
    let mut lines = vec![format!("{} {what}", stamp())];
    lines.extend(outcome.log.iter().cloned());
    if let Err(problem) = state::append_log(&state::log_path(id), &lines) {
        eprintln!("sioul: extensions: {id}: its log: {problem}");
    }
}

/// Now, as the log writes it: to the second, in UTC.
fn stamp() -> String {
    jiff::Timestamp::from_second(now()).map(|t| t.to_string()).unwrap_or_default()
}

/// One line of Sioul's own in the log of `id`, with the time: what happened
/// outside the extension's code (its sign-in form, a run's record).
fn note(id: &str, line: &str) {
    if let Err(problem) = state::append_log(&state::log_path(id), &[format!("{} sioul: {line}", stamp())]) {
        eprintln!("sioul: extensions: {id}: its log: {problem}");
    }
}

/// The detail kept with a run's problem (`Installed::detail`): what the
/// engine said of it (the reply's own detail, its hidden values replaced, or
/// why the call stopped), unless Sioul's own reading of the reply says more.
fn detail_of(outcome: &Outcome, own: Option<&str>) -> String {
    own.map(str::to_string).or_else(|| outcome.detail.clone()).unwrap_or_default()
}

/// The most lines of the log the card's Details… shows.
const DETAILS_LINES: usize = 50;

/// The last lines of the log of `id`, the newest first, for Details…
/// (`ExtensionLog.qml`): {title, lines}. Each line as the log keeps it
/// (`state::log_tail`, scrubbed whoever wrote it), its time first in this
/// device's zone ("2026-11-26 10:58:12") when it begins with one.
pub(crate) fn log_json(id: &str) -> String {
    let zone = sioul_core::zone::current();
    let local = |line: String| -> String {
        let (head, rest) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        match head.parse::<jiff::Timestamp>() {
            Ok(at) => format!("{} {rest}", at.to_zoned(zone.clone()).strftime("%Y-%m-%d %H:%M:%S")),
            Err(_) => line.clone(),
        }
    };
    let lines: Vec<String> = if sioul_core::extensions::valid_id(id) { state::log_tail(&state::log_path(id), DETAILS_LINES).into_iter().map(local).collect() } else { Vec::new() };
    json!({ "title": say("extension-log-title", &[("name", name_of(id))]), "lines": lines }).to_string()
}

/// The mark of a call running (`RUNNING`), taken away when it is dropped:
/// at the call's end, or as its thread unwinds from a panic (R5), so that a
/// run that panicked never stays "running" until Sioul is closed.
struct Running(String);

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut running) = RUNNING.lock() {
            running.remove(&self.0);
        }
    }
}

/// Marks `id` running; none when it runs already.
fn start(id: &str) -> Option<Running> {
    RUNNING.lock().ok().and_then(|mut r| r.insert(id.to_string()).then(|| Running(id.to_string())))
}

/// Where the lock of one call of `id` is, beside its log (this device's state).
fn run_lock_path(id: &str) -> std::path::PathBuf {
    state::log_path(id).with_extension("run")
}

/// The lock of one call of `id` across processes (a phone's window and its
/// background service share the extension's sign-in): taken without
/// waiting, held for the whole call, let go when the file is dropped. None
/// when another process holds it. A lock that cannot be taken here at all (a
/// file system without locks) lets the call run: `RUNNING` still holds within the process.
#[must_use]
fn run_lock(id: &str) -> Option<Option<crate::files::File>> {
    let path = run_lock_path(id);
    if let Some(folder) = path.parent() {
        let _ = crate::files::create_dir_all(folder);
    }
    let Ok(file) = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(&path) else { return Some(None) };
    match file.try_lock() {
        Ok(()) => Some(Some(file)),
        Err(crate::files::TryLockError::WouldBlock) => None,
        Err(_) => Some(None),
    }
}

/// One refresh of `id`, here and now (off the window's thread): its agendas
/// taken in when this device's fetch is the freshest, its state noted.
pub(crate) fn refresh(qt: Option<&QtThread>, id: &str) {
    refresh_since(qt, id, None, Asked::Person);
}

/// A refresh decided from a record whose last run was `seen` (the minute's
/// tick, the phone's step): none when another process ran it meanwhile.
/// `asked`: why it runs, which the call says (`Call::Refresh::asked`).
fn refresh_since(qt: Option<&QtThread>, id: &str, seen: Option<i64>, asked: Asked) {
    let Some(running) = start(id) else { return };
    // One call of an extension at a time across processes: the other process runs it.
    let Some(_held) = run_lock(id) else { return };
    // Enabled, and not signed out (a refusal of its sign-in waits for a new one): a run woken
    // by a mail, or asked after a choice, checks it here too.
    let Some(installed) = state::load(&state::path()).get(id).cloned().filter(|i| i.enabled && may_run(i)) else { return };
    if seen.is_some_and(|seen| ran_meanwhile(seen, installed.last_run)) {
        return;
    }
    if let Some(qt) = qt {
        show(qt);
    }
    if let Ok(mut started) = STARTED.lock() {
        started.insert(id.to_string());
    }
    let started = now();
    note_attempt(id, started);
    // The memo its last refresh left on this device, handed back as it was kept, and the
    // sets the shared settings give a place, so that it may ask its service only those.
    let memo = state::memo(id);
    let brought = crate::backend::config_read().map(|c| brought_sets(&c.extensions, id)).unwrap_or_default();
    let (outcome, _) = store::run(&installed.offer, Call::Refresh { memo: memo.as_deref(), brought: &brought, wanted_files: &installed.wanted, issues: &crate::issues::carried(id), asked }, french(), Real::new(id, None).removable());
    keep_log(id, "refresh", &outcome);
    // The data's age: when its last answer came, not when the run began (R2 b).
    let fetched = outcome.answered.unwrap_or_else(now);
    let mut brought: Option<Vec<Brought>> = None;
    let mut brought_sets: Option<Vec<BroughtSet>> = None;
    let mut brought_tasks: Option<Vec<BroughtTasks>> = None;
    let mut brought_invoices: Option<InvoicesTaken> = None;
    let mut brought_money: Option<Vec<BroughtMoney>> = None;
    let mut more = false;
    let mut wrote = false;
    // Whether the reply brought anything (an agenda, a set of contacts): a sign-in problem
    // then ends nothing (one half of an extension still works, its card asking for a sign-in).
    let mut brought_any = false;
    // Its reply read, and only what its list says it brings (agendas, contacts): anything else is nonsense.
    // …and only its own service's sites in the addresses it names (`reply::check_sites`).
    let read = |text: &str| {
        reply::refresh_reply(text).and_then(|answer| reply::check_brought(&answer, &installed.offer.brings).and_then(|()| reply::check_sites(&answer, &installed.offer.hosts)).map(|()| answer))
    };
    // Sioul's own detail of a problem it found reading the reply; else the engine's.
    let mut own: Option<String> = None;
    let problem: Option<String> = match &outcome.reply {
        Err(stop) => Some(stop.word().to_string()),
        Ok(text) => match read(text) {
            Err(nonsense) => {
                let said = format!("it replied nonsense: {}", nonsense.0);
                note(id, &format!("stopped: {said}"));
                own = Some(said);
                Some("stopped-nonsense".into())
            }
            // Removed meanwhile: nothing of it is taken in.
            Ok(_) if state::load(&state::path()).get(id).is_none_or(|i| i.leaving) => Some("stopped-removed".into()),
            Ok(reply) => match chosen_calendars(id).zip(chosen_books(id)).zip(chosen_lists(id)) {
                // Settings that do not read change nothing: no lesson written, none taken out, no card written.
                None => {
                    note(id, "the settings file does not read: nothing written");
                    own = Some("the settings file does not read: nothing written".into());
                    Some("settings".into())
                }
                Some(((calendars, books), lists)) => {
                    brought_any = !reply.agendas.is_empty() || !reply.contacts.is_empty() || !reply.tasks.is_empty() || reply.invoices.is_some() || !reply.readings.is_empty() || !reply.money.is_empty();
                    let write = brought_any && may_write(id, fetched);
                    // The sets first: an appointment is tied to its client's card as the books stand
                    // once they are written (a card made now, bound, merged since: `door::lessons`).
                    let (sets, set_lines) = take_in_contacts(&door(), id, &reply, write, &|set| books.get(set).cloned(), fetched);
                    let (taken, mut lines) = take_in(&door(), id, &reply, write, &|agenda| calendars.get(agenda).cloned(), fetched);
                    lines.extend(set_lines);
                    let (task_sets, task_lines) = take_in_tasks(&door(), id, &reply, write, &lists, fetched);
                    lines.extend(task_lines);
                    // The invoices after the sets: a customer's card is written before its invoices are read.
                    let invoices = take_in_invoices(&door(), id, &installed.offer.grants(), &reply, write, fetched, &installed.wanted, &installed.no_file);
                    lines.extend(invoices.log.iter().cloned());
                    // The readings of the body's charge, and the morning weighed on the day (preset J.4).
                    lines.extend(take_in_readings(&sioul_core::readings::folder(), &sioul_core::today::Today::default_path(), id, &reply, write, crate::backend::config_read().map(|c| sioul_core::readings::preset_of(&c)), &sioul_core::zone::now()));
                    // Last night's waking as measured, when nobody said it (preset J.5).
                    if !reply.readings.is_empty() && write && crate::health::measured_waking() {
                        lines.push("readings: the day starts at the measured waking".to_string());
                        // The meals laid from it, and the doses tied to them: handed to Android at once.
                        if let Some(qt) = qt {
                            let _ = qt.queue(|sioul| {
                                let hours = sioul.shared().hours.clone();
                                crate::spawn_named("health-tick", move || crate::health::day_written(&hours));
                            });
                        }
                    }
                    // The accounts' lines, each into the card chosen for it (`[extensions.accounts]`).
                    let accounts = crate::backend::config_read().map(|c| c.extensions.accounts).unwrap_or_default();
                    let (money, money_lines) = take_in_money(id, &reply, write, &accounts, fetched);
                    lines.extend(money_lines);
                    more = reply.more || invoices.more;
                    let at = stamp();
                    let _ = state::append_log(&state::log_path(id), &lines.iter().map(|line| format!("{at} sioul: {line}")).collect::<Vec<_>>());
                    wrote = taken.iter().any(|b| b.read == fetched) || sets.iter().any(|s| s.read == fetched) || task_sets.iter().any(|s| s.read == fetched) || invoices.brought.as_ref().is_some_and(|b| b.read == fetched) || money.iter().any(|m| m.read == fetched);
                    brought_invoices = Some(invoices);
                    brought_money = Some(money);
                    if wrote {
                        note_written(id, fetched);
                    }
                    // Taken in whole: its memo kept for the next refresh. A set of tasks the door
                    // refused, or whose list is gone, keeps the memo before it, so that the items
                    // not written are handed again rather than waiting for the service's next change.
                    if task_sets.iter().all(|s| s.problem.is_none()) {
                        keep_memo(id, &reply);
                    }
                    brought = Some(taken);
                    brought_sets = Some(sets);
                    brought_tasks = Some(task_sets);
                    reply.problem.as_ref().map(|p| p.kind.word().to_string())
                }
            },
        },
    };
    let signed_out = signs_out(problem.as_deref(), brought_any);
    let detail = detail_of(&outcome, own.as_deref());
    let noted = state::change(&state::path(), |s| {
        if let Some(i) = s.get_mut(id) {
            i.last_run = started;
            if let Some(brought) = &brought {
                i.agendas = merged(&i.agendas, brought.clone());
                if wrote {
                    i.last_brought = fetched;
                }
            }
            if let Some(sets) = &brought_sets {
                i.contacts = merged_sets(&i.contacts, sets.clone());
            }
            if let Some(sets) = &brought_tasks {
                i.tasks = merged_tasks(&i.tasks, sets.clone());
            }
            if let Some(sets) = &brought_money {
                i.money = merged_money(&i.money, sets.clone());
            }
            if let Some(invoices) = &brought_invoices {
                if let Some(now) = &invoices.brought {
                    let read = if now.read == 0 { i.invoices.as_ref().map_or(0, |b| b.read) } else { now.read };
                    i.invoices = Some(BroughtInvoices { read, ..now.clone() });
                }
                i.wanted = invoices.wanted.clone();
                i.no_file = invoices.no_file.clone();
            }
            // A reply read (with or without a problem) says whether more is to hand; a stop says nothing more.
            i.more = if brought_invoices.is_some() || brought_tasks.is_some() { more_after(i.more, more) } else { 0 };
            if signed_out {
                i.signed_in = false;
            }
            i.note_problem(problem.clone(), &detail);
        }
    });
    // Not noted (a full disk, a folder read only): the run waits three hours
    // all the same (`ATTEMPTED`), and the problem is said.
    let problem = match noted {
        Ok(()) => problem,
        Err(why) => {
            eprintln!("sioul: extensions: {id}: its record: {why}");
            note(id, "this run could not be noted on this device; the next one waits three hours");
            Some("record".to_string())
        }
    };
    drop(running);
    // Turned off or removed meanwhile: its issues closed then, and none opens after.
    if state::load(&state::path()).get(id).is_some_and(|i| i.enabled && !i.leaving) {
        crate::issues::during("extension", |issues| {
            crate::issues::extension(issues, id, &installed.offer.version, problem.as_deref(), &detail);
            crate::issues::said_by(issues, id, &installed.offer.version, &outcome, problem.is_none());
        });
    }
    // The move from Sioul's own GitHub connector ends once the extension wrote its tasks here.
    if id == sioul_core::github::EXTENSION && brought_tasks.iter().flatten().any(|s| s.read == fetched && s.read > 0) {
        finish_move(qt);
    }
    if let Some(qt) = qt {
        if let Some(problem) = &problem {
            crate::backend::set_status(qt, problem_line(problem, &name_of(id)));
        } else if brought.iter().flatten().any(|b| b.problem.as_deref() == Some("choose")) {
            // Its agendas are known now: where their lessons go is the person's to choose.
            crate::backend::set_status(qt, say("extension-agendas-wait", &[("name", name_of(id))]));
        } else if brought_sets.iter().flatten().any(|s| s.problem.as_deref() == Some("choose")) {
            // Its sets of contacts likewise: where they go is the person's to choose.
            crate::backend::set_status(qt, say("extension-contacts-wait", &[("name", name_of(id))]));
        } else if brought_money.iter().flatten().any(|s| s.problem.as_deref() == Some("choose")) {
            // Its accounts likewise: the card each goes into is the person's to choose.
            crate::backend::set_status(qt, say("extension-money-wait", &[("name", name_of(id))]));
        }
        show(qt);
    }
}

/// Whether a run's problem ends this device's sign-in (`Installed::signed_in`
/// false: no run until the person signs in again): a sign-in problem with a
/// reply that brought nothing. One that brought an agenda or contacts (one
/// half of Planity still answering while its feed's link, or Firestore's
/// token, was refused) keeps running every three hours, its card asking for
/// a sign-in meanwhile.
fn signs_out(problem: Option<&str>, brought_any: bool) -> bool {
    problem == Some(ProblemKind::SignIn.word()) && !brought_any
}

/// A reply's memo kept on this device for the next refresh, once the reply
/// was taken in (settings that do not read keep the memo before it: the
/// extension asks again what it asked); its failure said in the terminal
/// alone (the next refresh then gets the memo before it).
fn keep_memo(id: &str, reply: &RefreshReply) {
    if let Err(why) = state::keep_memo(id, reply.memo.as_deref()) {
        eprintln!("sioul: extensions: {id}: its memo: {why}");
    }
}

/// A run of `id` begun at `at`, kept in this process whatever its record says.
fn note_attempt(id: &str, at: i64) {
    if let Ok(mut attempted) = ATTEMPTED.lock() {
        attempted.insert(id.to_string(), at);
    }
}

fn attempted() -> BTreeMap<String, i64> {
    ATTEMPTED.lock().map(|a| a.clone()).unwrap_or_default()
}

/// Sign in…: the extension's sign-in call, its page shown by the window; a
/// choice asked of the person first when the extension asks one
/// (`extension_choices`), then a first refresh once signed in.
pub(crate) fn sign_in(qt: &QtThread, id: &str, choice: Option<String>) {
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || {
        let Some(installed) = state::load(&state::path()).get(&id).cloned().filter(|i| i.enabled) else { return };
        let wants_credentials = installed.offer.credentials.clone();
        // One sign-in at a time: another extension's page or form is open.
        if page_shown() || form_shown() {
            crate::backend::set_status(&qt, say("extension-sign-in-busy", &[]));
            return;
        }
        // The move from Sioul's own GitHub connector, begun by an Enable whose sign-in did not
        // end well (offline, GitHub slow, Sioul quit meanwhile): the token it kept is handed
        // again, as at Enable, rather than asked; never one GitHub refused, whose next Sign
        // in… shows the form. It leaves the keyring after any good sign-in (`connector_forgotten`).
        if let Some(token) = kept_connector_token(&installed) {
            note(&id, "the sign-in given the token Sioul's own GitHub connector kept on this device");
            signing_in(&qt, &id, &installed, choice, &[(CredField::Token, token)]);
            return;
        }
        // A credentials sign-in collects the fields through Sioul's own form
        // before the call; Cancel runs nothing. What became of the form is in
        // the log (shown, sent with which fields filled, cancelled, or its wait
        // ended), never a value; a wait that ended is said on the card too.
        // A choice asked after the form (the bank, once the application's key is given) calls
        // again with the choice alone: the extension kept from the first call what it needs.
        let collected: Vec<(CredField, String)> = if wants_credentials.is_empty() || choice.is_some() {
            Vec::new()
        } else {
            let name = name_of(&id);
            let asked: Vec<&str> = wants_credentials.iter().map(|f| f.tag()).collect();
            note(&id, &format!("the sign-in form shown ({})", asked.join(", ")));
            match show_cred_form(&qt, &id, &name, &wants_credentials, &installed.offer.fields, installed.offer.make_token.as_deref()) {
                Form::Sent(values) => {
                    let (values, said) = tidy(values);
                    note(&id, &said);
                    values
                }
                Form::Cancelled => {
                    note(&id, "the sign-in form cancelled: nothing sent");
                    crate::backend::set_status(&qt, say("extension-sign-in-closed", &[("name", name)]));
                    return;
                }
                Form::WaitEnded => {
                    note(&id, &format!("the sign-in form closed by itself after waiting {} minutes: nothing sent", FORM_WAIT.as_secs() / 60));
                    let _ = state::change(&state::path(), |s| {
                        if let Some(i) = s.get_mut(&id) {
                            i.note_problem(Some("form-wait".into()), "");
                        }
                    });
                    crate::backend::set_status(&qt, problem_line("form-wait", &name));
                    show(&qt);
                    return;
                }
                Form::NotShown => {
                    note(&id, "the sign-in form could not be shown: another sign-in is open");
                    crate::backend::set_status(&qt, say("extension-sign-in-busy", &[]));
                    return;
                }
            }
        };
        signing_in(&qt, &id, &installed, choice, &collected);
    });
}

/// The `sign-in` call of `id` with what was collected (Sioul's form's
/// values, or, at the move from Sioul's own GitHub connector, the token it
/// kept), its page shown when it is a redirect one; then the state noted,
/// and a first refresh once signed in. Once GitHub's extension signed in,
/// the connector's token leaves this device's keyring (`connector_forgotten`).
/// Off the window's thread.
fn signing_in(qt: &QtThread, id: &str, installed: &Installed, choice: Option<String>, collected: &[(CredField, String)]) {
    let (qt, id) = (qt.clone(), id.to_string());
    {
        let Some(running) = start(&id) else { return };
        // A refresh of the background service holds it: the sign-in waits for none.
        let Some(held) = run_lock(&id) else { return };
        // A redirect sign-in shows a web page during the call, after the credentials form when
        // it has one too (a bank's consent); a credentials sign-in alone shows none.
        let shower: Option<store::SignInShower> = if installed.offer.sign_in.is_some() {
            show(&qt);
            let (shower_qt, shower_id) = (qt.clone(), id.clone());
            Some(Box::new(move |page| show_page(&shower_qt, &shower_id, page)))
        } else {
            None
        };
        let call = Call::SignIn { choice: choice.as_deref(), credentials: collected };
        let (outcome, _) = store::run(&installed.offer, call, french(), Real::new(&id, shower).removable());
        keep_log(&id, "sign-in", &outcome);
        drop(held);
        drop(running);
        let name = name_of(&id);
        let mut signed = false;
        let mut own: Option<String> = None;
        let problem: Option<String> = match &outcome.reply {
            Err(stop) => Some(stop.word().to_string()),
            Ok(text) => match reply::sign_in_reply(text) {
                Err(nonsense) => {
                    let said = format!("it replied nonsense: {}", nonsense.0);
                    note(&id, &format!("stopped: {said}"));
                    own = Some(said);
                    Some("stopped-nonsense".into())
                }
                Ok(SignInReply::SignedIn) => {
                    signed = true;
                    None
                }
                Ok(SignInReply::Choose(choices)) => {
                    let list = json!(choices.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>()).to_string();
                    let id_q = id.clone();
                    let _ = qt.queue(move |mut sioul| sioul.as_mut().extension_choices(QString::from(&id_q), QString::from(&list)));
                    None
                }
                Ok(SignInReply::Cancelled) => {
                    crate::backend::set_status(&qt, say("extension-sign-in-closed", &[("name", name.clone())]));
                    None
                }
                Ok(SignInReply::Problem(p)) => Some(p.kind.word().to_string()),
            },
        };
        let detail = detail_of(&outcome, own.as_deref());
        if !outcome.issues.0.is_empty() {
            crate::issues::during("extension", |issues| crate::issues::said_by(issues, &id, &installed.offer.version, &outcome, false));
        }
        let _ = state::change(&state::path(), |s| {
            if let Some(i) = s.get_mut(&id) {
                if signed {
                    i.signed_in = true;
                    i.note_problem(None, "");
                } else if problem.is_some() {
                    i.note_problem(problem.clone(), &detail);
                }
            }
        });
        // Any good sign-in of GitHub's extension forgets the old connector's token here, handed over or typed.
        if signed {
            connector_forgotten(&id);
        }
        if signed {
            crate::backend::set_status(&qt, say("extension-signed-in", &[("name", name)]));
            refresh(Some(&qt), &id);
        } else if let Some(problem) = &problem {
            crate::backend::set_status(&qt, problem_line(problem, &name));
        }
        show(&qt);
    }
}

/// Each minute of the window: the extensions enabled and signed in here
/// refreshed when Sioul started or three hours passed, and the manifest read
/// once a day while one is enabled.
pub(crate) fn tick(qt: &QtThread) {
    // A demo profile fetches nothing by itself: no extension runs there.
    if crate::backend::offline() {
        return;
    }
    let state = state::load(&state::path());
    let now = now();
    if state.extensions.iter().any(|i| i.leaving) {
        crate::spawn_named("extensions", move || forget_leaving(now));
    }
    if state.extensions.iter().all(|i| !i.enabled) {
        return;
    }
    // Once a day; after a failed read, again an hour later at the soonest.
    if now - state.checked >= DAILY && now - TRIED.load(std::sync::atomic::Ordering::Relaxed) >= 3600 {
        TRIED.store(now, std::sync::atomic::Ordering::Relaxed);
        read_list(Some(qt.clone()), false);
    }
    let started = started_here(&state, STARTED.lock().map(|s| s.clone()).unwrap_or_default());
    for installed in due(&state, now, &started, &attempted()) {
        let seen = state.get(&installed).map(|i| i.last_run);
        let (qt, id) = (qt.clone(), installed);
        crate::spawn_named("extensions", move || refresh_since(Some(&qt), &id, seen, Asked::Timer));
    }
}

/// The extensions due now: enabled here, signed in when they sign in, not
/// running, and not refreshed since Sioul started or for three hours. The
/// last run is the later of the record's and of this process's `attempted`.
fn due(state: &State, now: i64, started: &BTreeSet<String>, attempted: &BTreeMap<String, i64>) -> Vec<String> {
    let running = RUNNING.lock().map(|r| r.clone()).unwrap_or_default();
    state
        .extensions
        .iter()
        .filter(|i| i.enabled && may_run(i) && !running.contains(&i.offer.id))
        .filter(|i| {
            let last = i.last_run.max(attempted.get(&i.offer.id).copied().unwrap_or(0));
            // More to hand: again a minute after its last run (`Installed::more`).
            !started.contains(&i.offer.id) || now - last >= EVERY || (i.more > 0 && now - last >= MORE_WAIT)
        })
        .map(|i| i.offer.id.clone())
        .collect()
}

/// Whether an extension is enabled here: a refresh of everything has some to refresh.
pub(crate) fn any_enabled() -> bool {
    state::load(&state::path()).extensions.iter().any(|i| i.enabled && !i.leaving)
}

/// The extensions enabled here and passed over as not signed in, by name.
fn signed_out(state: &State, french: bool) -> Vec<String> {
    state.extensions.iter().filter(|i| i.enabled && !i.leaving && !may_run(i)).map(|i| i.offer.name.said(french).to_string()).collect()
}

/// Refresh (« Actualiser », everything again): each extension enabled here,
/// signed in when it signs in and not running, refreshed now at the person's
/// word (`Asked::Person`), each on a thread of its own; `part` answers once the
/// last has ended, and says those not signed in. Nothing in a demo profile.
pub(crate) fn refresh_all(qt: &QtThread, part: crate::refresh::Part) {
    if crate::backend::offline() {
        return;
    }
    let state = state::load(&state::path());
    let out = signed_out(&state, french());
    if !out.is_empty() {
        part.left_out(say("refresh-signed-out", &[("n", out.len().to_string()), ("names", out.join(", "))]));
    }
    let part = std::sync::Arc::new(part);
    let running = RUNNING.lock().map(|r| r.clone()).unwrap_or_default();
    for installed in state.extensions.iter().filter(|i| i.enabled && !i.leaving && may_run(i) && !running.contains(&i.offer.id)) {
        let (qt, id, part) = (qt.clone(), installed.offer.id.clone(), std::sync::Arc::clone(&part));
        crate::spawn_named("extensions", move || {
            let _part = part;
            refresh(Some(&qt), &id);
        });
    }
}

/// One extension refreshed at the person's word, asked outside the window (an
/// agent, the command line; `agentmail::Ask::Refresh`), on a thread of its own.
/// Nothing in a demo profile, nor for one not enabled here (`refresh_since`).
pub(crate) fn refresh_asked(qt: &QtThread, id: &str) {
    if crate::backend::offline() {
        return;
    }
    let (qt, id) = (qt.clone(), id.to_string());
    crate::spawn_named("extensions", move || refresh(Some(&qt), &id));
}

/// The phone's background step: the extensions due refreshed here, in the
/// service's process (no sign-in page there); never waited for long.
/// Whether one was due.
pub(crate) fn background_step() -> bool {
    let state = state::load(&state::path());
    let now = now();
    // In the service's process "started" means nothing: three hours, or never run.
    let attempted = attempted();
    let ids: Vec<String> = due(&state, now, &BTreeSet::new(), &attempted)
        .into_iter()
        .filter(|id| state.get(id).is_some_and(|i| now - i.last_run.max(attempted.get(id).copied().unwrap_or(0)) >= EVERY))
        .collect();
    let any = !ids.is_empty();
    for id in ids {
        let seen = state.get(&id).map(|i| i.last_run);
        refresh_since(None, &id, seen, Asked::Timer);
    }
    any
}

/// What counts as refreshed since Sioul started. On a phone the window's
/// process ends and starts again many times a day: an opening is no start
/// there, and the three hours alone decide (R4); on a computer, `started`.
fn started_here(state: &State, started: BTreeSet<String>) -> BTreeSet<String> {
    if cfg!(target_os = "android") { state.extensions.iter().map(|i| i.offer.id.clone()).collect() } else { started }
}

/// Whether another process ran an extension since its record said `seen`.
fn ran_meanwhile(seen: i64, now_recorded: i64) -> bool {
    now_recorded > seen
}

// ---------------------------------------------------------------- the sign-in page

/// A sign-in page waited for: its own slot (never cleared by another's end),
/// the extension that asked it, where its answer goes, and what it watches for.
struct Page {
    slot: u64,
    id: String,
    said: std::sync::mpsc::Sender<Option<String>>,
    watch: String,
}

/// The sign-in page shown now: one at a time (the window has room for one).
static PAGE: Mutex<Option<Page>> = Mutex::new(None);
static SLOTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Whether a sign-in page is shown now.
fn page_shown() -> bool {
    PAGE.lock().map(|p| p.is_some()).unwrap_or(false)
}

/// A sign-in page shown by the window (a computer's SignInWindow.qml, a
/// phone's SignIn.java), its answer waited for here,
/// `page.wait` at most. Refused while another extension's page is shown:
/// each page has its own slot, and its end clears its own alone.
fn show_page(qt: &QtThread, id: &str, page: &SignInPage) -> Result<Option<String>, &'static str> {
    let (said, answer) = std::sync::mpsc::channel();
    let slot = SLOTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    {
        let Ok(mut waiting) = PAGE.lock() else { return Err("not-now") };
        if waiting.is_some() {
            return Err("not-now");
        }
        *waiting = Some(Page { slot, id: id.to_string(), said, watch: page.watch.clone() });
    }
    let clear = || {
        if let Ok(mut waiting) = PAGE.lock()
            && waiting.as_ref().is_some_and(|p| p.slot == slot)
        {
            *waiting = None;
        }
    };
    // The screen's words in Sioul's language, not the phone's.
    let asked = json!({ "open": page.open, "watch": page.watch, "host": page.host, "french": french() }).to_string();
    #[cfg(target_os = "android")]
    {
        let _ = qt;
        if crate::steps::java("sign-in-open", &asked)["asked"] != true {
            clear();
            return Err("not-now");
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_sign_in_page(QString::from(&asked)));
    }
    let returned = match answer.recv_timeout(page.wait) {
        Ok(returned) => returned,
        Err(_) => {
            note(id, &format!("the sign-in page closed by itself after waiting {} minutes", page.wait.as_secs() / 60));
            None
        }
    };
    clear();
    #[cfg(target_os = "android")]
    crate::steps::java("sign-in-close", "{}");
    #[cfg(not(target_os = "android"))]
    {
        let _ = qt.queue(|mut sioul| sioul.as_mut().set_sign_in_page(QString::default()));
    }
    Ok(returned)
}

/// The sign-in page of `id` closed, when it is the one shown (Remove): its call is told "cancelled".
fn cancel_page(id: &str) {
    let waiting = PAGE.lock().ok().and_then(|mut w| if w.as_ref().is_some_and(|p| p.id == id) { w.take() } else { None });
    if let Some(page) = waiting {
        let _ = page.said.send(None);
    }
}

// ---------------------------------------------------------------- the credentials form

/// A credentials form waited for: the extension that asked it, the fields it
/// asked (so Sioul reads back only those, in that order), and where the
/// values go. One at a time, as the web page is (`page_shown`/`form_shown`).
struct CredForm {
    id: String,
    fields: Vec<CredField>,
    said: std::sync::mpsc::Sender<Option<Vec<(CredField, String)>>>,
}

static CRED_FORM: Mutex<Option<CredForm>> = Mutex::new(None);

/// The most time the person has at a credentials form (the web page's own).
const FORM_WAIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// Whether a credentials form is shown now.
fn form_shown() -> bool {
    CRED_FORM.lock().map(|f| f.is_some()).unwrap_or(false)
}

/// The form's fields as the window shows them: each kind's label, the
/// publisher's when the manifest gives one that fits
/// (`FieldWords::label_in`), else Sioul's own word for the kind; the
/// publisher's line of help under it, when given; whether it is masked.
fn form_fields(fields: &[CredField], words: &BTreeMap<String, FieldWords>, french: bool) -> Vec<Value> {
    fields
        .iter()
        .map(|f| {
            let given = words.get(f.tag());
            let label = given.and_then(|w| w.label_in(french)).unwrap_or_else(|| say(cred_label(*f), &[]));
            json!({ "kind": f.tag(), "label": label, "help": given.and_then(|w| w.help_in(french)).unwrap_or_default(), "masked": f.masked() })
        })
        .collect()
}

/// The fixed label Sioul shows for a credential field (its own words, never
/// the extension's): one fluent sentence a kind.
fn cred_label(field: CredField) -> &'static str {
    match field {
        CredField::Email => "extension-cred-email",
        CredField::Username => "extension-cred-username",
        CredField::Password => "extension-cred-password",
        CredField::Server => "extension-cred-server",
        CredField::OneTimeCode => "extension-cred-one-time-code",
        CredField::WebAddress => "extension-cred-web-address",
        CredField::Token => "extension-cred-token",
    }
}

/// What became of a credentials form.
#[derive(Debug, PartialEq, Eq)]
enum Form {
    /// Sign in: the values of the fields asked, in their order.
    Sent(Vec<(CredField, String)>),
    /// Cancel, or the extension removed meanwhile.
    Cancelled,
    /// Nobody answered within `FORM_WAIT`: the form closed by itself.
    WaitEnded,
    /// Another sign-in's form is open.
    NotShown,
}

/// The values a form sent, made ready for the extension: the spaces a
/// phone's keyboard adds around an address, a name or a pasted link taken
/// out, never the password's (a space may be part of it); and the log's line
/// saying which fields came filled, never a value.
fn tidy(values: Vec<(CredField, String)>) -> (Vec<(CredField, String)>, String) {
    let mut said = Vec::new();
    let values = values
        .into_iter()
        .map(|(field, value)| {
            let kept = if field == CredField::Password { value.clone() } else { value.trim().to_string() };
            let mut words = format!("{} {}", field.tag(), if kept.is_empty() { "empty" } else { "filled" });
            if kept.len() != value.len() && !kept.is_empty() {
                words.push_str(" (spaces around it taken out)");
            } else if field == CredField::Password && !value.is_empty() && value.trim().len() != value.len() {
                words.push_str(" (a space at one of its ends, kept as typed)");
            }
            said.push(words);
            (field, kept)
        })
        .collect();
    (values, format!("the sign-in form sent: {}", said.join(", ")))
}

/// Sioul's own credentials form shown (ExtensionSignIn.qml, a plain dialog in
/// Sioul's process on every device — no web view), its values waited for
/// here, `FORM_WAIT` at most: leaving Sioul for another app does not end it
/// (on a phone, only the system ending Sioul's window does, the form and its
/// wait with it). Framed entirely by Sioul: no text comes from the extension
/// itself; beside Sioul's own words, only the manifest's show: the
/// extension's name, and a field's label and line of help where its
/// publisher gave them (`Offer::fields`, `FieldWords::label_in`, each bounded
/// and on one line), else Sioul's fixed word for that kind. The values are
/// returned to the caller and kept nowhere else. A token's field may come
/// with a button that opens where the service makes one (`make_token`, from
/// the list alone).
fn show_cred_form(qt: &QtThread, id: &str, name: &str, fields: &[CredField], words: &BTreeMap<String, FieldWords>, make_token: Option<&str>) -> Form {
    let (said, answer) = std::sync::mpsc::channel();
    {
        let Ok(mut waiting) = CRED_FORM.lock() else { return Form::NotShown };
        if waiting.is_some() {
            return Form::NotShown;
        }
        *waiting = Some(CredForm { id: id.to_string(), fields: fields.to_vec(), said });
    }
    let clear = || {
        if let Ok(mut waiting) = CRED_FORM.lock()
            && waiting.as_ref().is_some_and(|f| f.id == id)
        {
            *waiting = None;
        }
    };
    let shown = form_fields(fields, words, french());
    // Where to make a token, from the list alone (`manifest::make_token_named`): the button's words are Sioul's, with the site's name.
    let make = make_token.filter(|_| fields.contains(&CredField::Token)).map(|url| json!({ "url": url, "label": say("extension-make-token", &[("site", sioul_core::extensions::manifest::make_token_site(url))]) }));
    let asked = json!({ "id": id, "name": name, "fields": shown, "french": french(), "make": make }).to_string();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_extension_sign_in_form(QString::from(&asked)));
    let answered = answer.recv_timeout(FORM_WAIT);
    clear();
    let _ = qt.queue(|mut sioul| sioul.as_mut().set_extension_sign_in_form(QString::default()));
    match answered {
        Ok(Some(values)) => Form::Sent(values),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Form::WaitEnded,
        Ok(None) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Form::Cancelled,
    }
}

/// The credentials form of `id` closed, when it is the one shown (Remove):
/// its sign-in is told the person cancelled.
fn cancel_form(id: &str) {
    let waiting = CRED_FORM.lock().ok().and_then(|mut f| if f.as_ref().is_some_and(|c| c.id == id) { f.take() } else { None });
    if let Some(form) = waiting {
        let _ = form.said.send(None);
    }
}

/// ExtensionSignIn.qml's word: the values typed, as a JSON object keyed by
/// the fields' kinds ({"email":…,"password":…}), or "" when cancelled. Sioul
/// reads back only the fields it asked, in the order it asked them, so the
/// form cannot add a field; the values reach the one sign-in that waits.
pub(crate) fn credentials_entered(id: &str, values: &str) {
    let waiting = CRED_FORM.lock().ok().and_then(|mut f| if f.as_ref().is_some_and(|c| c.id == id) { f.take() } else { None });
    let Some(form) = waiting else { return };
    let collected = match serde_json::from_str::<Value>(values) {
        Ok(Value::Object(map)) => Some(form.fields.iter().map(|field| (*field, map.get(field.tag()).and_then(Value::as_str).unwrap_or("").to_string())).collect()),
        _ => None,
    };
    let _ = form.said.send(collected);
}

/// The page's word: the address it returned to, or "" when the person
/// closed it. Only the address watched for is given back.
pub(crate) fn returned(address: &str) {
    let waiting = PAGE.lock().ok().and_then(|mut w| w.take());
    if let Some(page) = waiting {
        let _ = page.said.send(sioul_core::extensions::manifest::returns_to(address, &page.watch).then(|| address.to_string()));
    }
}

/// SignIn.java's word (android/main.cpp): {returned} or {cancelled}.
///
/// # Safety
/// `json` is null, or a zero-terminated UTF-8 text valid for the call.
#[cfg(target_os = "android")]
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_sign_in_returned(json: *const std::ffi::c_char) {
    // SAFETY: as the caller promises.
    let text = if json.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(json) }.to_string_lossy().into_owned() };
    let _ = std::panic::catch_unwind(|| {
        let answer: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        returned(answer["returned"].as_str().unwrap_or(""));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new card for a payment service is of its kind, a bank's otherwise.
    #[test]
    fn a_new_account_s_card_is_of_its_service_s_kind() {
        let of = |hosts: &[&str]| kind_of_card(&hosts.iter().map(|h| h.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["api-m.paypal.com"]), "paypal");
        assert_eq!(of(&["api.bank.example"]), "bank");
        assert_eq!(of(&["api.bank.example", "api-m.paypal.com"]), "bank");
        assert_eq!(of(&["api-m.paypal.com", "api.bank.example"]), "bank");
        assert_eq!(of(&["paypal.com.example", "notpaypal.com"]), "bank");
        assert_eq!(of(&[]), "bank");
    }

    /// A list an extension's sets go into says which extension and which sets,
    /// by the names this device keeps (a list made for an extension's
    /// four sets on 3 December 2026, said nowhere until 10 December); one this device does not hold is named by its id; another
    /// list says nothing.
    #[test]
    fn a_list_says_which_extension_fills_it() {
        let config: sioul_core::config::Config = toml::from_str(
            "[extensions.lists]\n\"github/assigned\" = \"cloud/assigned\"\n\"github/mentioned\" = \"cloud/assigned\"\n\"other/x\" = \"cloud/assigned\"\n\"github/authored\" = \"cloud/mine\"\n[extensions.calendars]\n\"school/p-1\" = \"cloud/school\"\n",
        )
        .unwrap();
        let installed: State = toml::from_str(
            "[[extension]]\nenabled = true\n[extension.offer]\nid = \"github\"\nversion = \"0.1.0\"\ninterface = 1\nbrings = [\"tasks\"]\nfile = \"github-0.1.0.wasm\"\nsha256 = \"00\"\n[extension.offer.name]\nen = \"GitHub issues\"\nfr = \"Tickets GitHub\"\n[extension.offer.about]\nen = \"\"\nfr = \"\"\n[[extension.tasks]]\nid = \"assigned\"\nname = \"Assigned to you\"\nlist = \"cloud/assigned\"\n[[extension.tasks]]\nid = \"mentioned\"\nname = \"Mentioning you\"\nlist = \"cloud/assigned\"\n",
        )
        .unwrap();
        assert!(installed.get("github").is_some(), "the record read");
        let said = filling(&config, &installed, "cloud/assigned", false);
        assert_eq!(said.len(), 2, "{said:?}");
        let github = said.iter().find(|s| s.contains("GitHub issues")).expect("GitHub named");
        assert!(github.contains("Assigned to you") && github.contains("Mentioning you"), "{github}");
        assert!(said.iter().any(|s| s.contains("other") && s.contains('x')), "an extension not held here: by its ids: {said:?}");
        assert!(filling(&config, &installed, "cloud/assigned", true).iter().any(|s| s.contains("Tickets GitHub")));
        assert!(filling(&config, &installed, "cloud/school", false)[0].contains("p-1"), "an agenda's set too");
        assert!(filling(&config, &installed, "cloud/other", false).is_empty());
    }

    /// A "new" choice made again takes the collection of that name on that
    /// account rather than making a second one (two address books of one
    /// name, 3 December 2026): its display name, trimmed, in any case; never
    /// one of another account, nor a name only alike; nothing for no name.
    /// A "new" choice carries the name the person typed, never one Sioul
    /// gives (the hard rule of 3 December 2026): without it, none.
    #[test]
    fn a_new_choice_carries_the_name_typed() {
        assert_eq!(typed_new("new:cloud/Lessons with Kim"), Some(("cloud", "Lessons with Kim")));
        assert_eq!(typed_new("new:local/  Club  "), Some(("local", "Club")));
        assert_eq!(typed_new("new:cloud/a/b"), Some(("cloud", "a/b")), "a name may hold a slash");
        for bare in ["new:cloud", "new:cloud/", "new:cloud/   ", "new:/Name", "place:cloud/work", ""] {
            assert_eq!(typed_new(bare), None, "{bare}");
        }
    }

    #[test]
    fn a_new_choice_made_again_takes_the_one_of_that_name() {
        use sioul_core::vdir::{Collection, Kind};
        let book = |account: &str, id: &str, name: &str| Collection { kind: Kind::Contacts, account: account.into(), id: id.into(), dir: std::path::PathBuf::from(id), name: name.into(), color: None, read_only: false, components: Vec::new() };
        let found = || vec![book("cloud", "clients", "Clients"), book("cloud", "les-personnes", "Les personnes de vos fils de discussion "), book("other", "people", "People in your threads")];
        assert_eq!(same_named(found(), "cloud", "les personnes de vos fils de discussion").map(|c| c.id), Some("les-personnes".to_string()));
        assert_eq!(same_named(found(), "other", "Les personnes de vos fils de discussion"), None, "another account's: a new one made");
        assert_eq!(same_named(found(), "cloud", "Les personnes"), None, "a name only alike: a new one made");
        assert_eq!(same_named(found(), "cloud", "  "), None);
    }

    /// Only a collection an earlier "new" made is taken again (the review of
    /// the batch of 3 December 2026, S1): empty, or holding only what
    /// extensions brought; never one holding the person's own items, nor one
    /// shared by someone else.
    #[test]
    fn a_new_choice_never_takes_a_collection_of_the_person_s_or_someone_else_s() {
        use sioul_core::vdir::{self, Collection, Kind};
        sioul_core::config::stand_ins_only();
        let account = format!("same-named-{}", std::process::id());
        let made = |id: &str, name: &str, files: &[(&str, &str)], owned: Option<bool>| {
            let _ = crate::files::remove_dir_all(Kind::Calendars.root().join(&account).join(id));
            vdir::prepare(Kind::Calendars, &account, id, name, None).unwrap();
            let dir = Kind::Calendars.root().join(&account).join(id);
            for (file, text) in files {
                crate::files::write(dir.join(file), text).unwrap();
            }
            let path = vdir::state_path(&account, Kind::Calendars, id);
            let mut state = vdir::State::load(&path);
            state.owned = owned;
            state.save(&path).unwrap();
            Collection { kind: Kind::Calendars, account: account.clone(), id: id.into(), dir, name: name.into(), color: None, read_only: false, components: Vec::new() }
        };
        let lesson = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:school.0123456789abcdef.0123456789abcdef0123456789abcdef\r\n @{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", sioul_core::extensions::UID_DOMAIN);
        let own = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:dentist-1\r\nSUMMARY:Dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let empty = made("empty", "Pupil", &[], Some(true));
        let lessons = made("lessons", "Pupil", &[("l.ics", &lesson)], None);
        let mine = made("mine", "Pupil", &[("l.ics", &lesson), ("d.ics", own)], Some(true));
        let theirs = made("theirs", "Pupil", &[], Some(false));
        assert!(made_for_a_set(&empty) && made_for_a_set(&lessons), "empty, or only what an extension brought (a folded UID too)");
        assert!(!made_for_a_set(&mine), "the person's own events in it");
        assert!(!made_for_a_set(&theirs), "someone else's, shared");
        assert_eq!(same_named(vec![mine.clone(), theirs.clone()], &account, "Pupil"), None, "a new one made");
        assert_eq!(same_named(vec![mine, theirs, lessons], &account, "pupil").map(|c| c.id), Some("lessons".to_string()));
        let _ = crate::files::remove_dir_all(Kind::Calendars.root().join(&account));
        let _ = crate::files::remove_dir_all(sioul_core::config::state_dir().join("dav").join(&account));
    }
    use sioul_core::extensions::reply::refresh_reply;
    use std::cell::RefCell;

    /// A door in memory: what it was handed, by agenda, with the calendar named.
    #[derive(Default)]
    struct Memory(RefCell<BTreeMap<String, (String, AgendaReply)>>);

    impl AgendaDoor for Memory {
        fn take(&self, _: &str, agenda: &AgendaReply, place: &str) -> Result<door::Done, door::Problem> {
            if place == "gone/calendar" {
                return Err(door::Problem::CalendarGone);
            }
            self.0.borrow_mut().insert(agenda.id.clone(), (place.to_string(), agenda.clone()));
            Ok(door::Done { lessons: agenda.events, written: agenda.events, ..door::Done::default() })
        }
        fn take_out(&self, _: &str) -> (usize, usize) {
            let taken = self.0.borrow().len();
            self.0.borrow_mut().clear();
            (taken, 0)
        }
    }

    fn calendar(events: &[(&str, &str)]) -> String {
        let body: String = events.iter().map(|(uid, start)| format!("BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:{start}\r\nDTSTART:{start}\r\nDTEND:{start}\r\nSUMMARY:Lesson\r\nEND:VEVENT\r\n")).collect();
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\n{body}END:VCALENDAR\r\n")
    }

    fn refreshed(events: &[(&str, &str)], unread: &[(&str, &str)]) -> RefreshReply {
        let unread: Vec<Value> = unread.iter().map(|(from, until)| json!({ "from": from, "until": until })).collect();
        refresh_reply(&json!({ "agendas": [{ "id": "pupil-1", "name": "Timetable: Alex", "calendar": calendar(events), "unread": unread }] }).to_string()).unwrap()
    }

    /// An agenda goes to the door whole, read and counted, into the calendar
    /// chosen for it; with none chosen, or the one chosen gone, nothing is
    /// written and the record says why; a device whose fetch is not the
    /// freshest hands nothing and says nothing brought (R3); the record keeps
    /// a pupil no longer named and when each was last read; the log holds
    /// fixed words and ids, never a name the extension gave.
    #[test]
    fn an_agenda_goes_into_the_calendar_chosen_for_it() {
        let door = Memory::default();
        let first = refreshed(&[("A", "20261119T080000Z"), ("B", "20261120T080000Z"), ("C", "20261123T080000Z")], &[]);
        let (brought, log) = take_in(&door, "timetable", &first, true, &|_| None, 100);
        assert_eq!(brought[0].problem.as_deref(), Some("choose"));
        assert_eq!((brought[0].read, brought[0].events), (0, 3));
        assert!(door.0.borrow().is_empty(), "no calendar chosen: nothing written");
        let kids = |agenda: &str| (agenda == "pupil-1").then(|| "local/kids".to_string());
        let (brought, log_written) = take_in(&door, "timetable", &first, true, &kids, 100);
        assert_eq!(brought, vec![Brought { id: "pupil-1".into(), name: "Timetable: Alex".into(), events: 3, calendar: "local/kids".into(), read: 100, problem: None, busy: false }]);
        let (place, handed) = door.0.borrow()["pupil-1"].clone();
        assert_eq!((place.as_str(), handed.events, handed.calendar.matches("BEGIN:VEVENT").count()), ("local/kids", 3, 3));
        // The 20th answered 500: the door is told, to leave B as it is.
        let second = refreshed(&[("A", "20261119T090000Z")], &[("2026-11-19T23:00:00Z", "2026-11-20T23:00:00Z")]);
        take_in(&door, "timetable", &second, true, &kids, 200);
        assert_eq!(door.0.borrow()["pupil-1"].1.unread, vec![(1_795_129_200, 1_795_215_600)]);
        // The calendar chosen is gone: said, nothing written.
        let (gone, log_gone) = take_in(&door, "timetable", &first, true, &|_| Some("gone/calendar".into()), 300);
        assert_eq!((gone[0].problem.as_deref(), gone[0].read), (Some("calendar-gone"), 0));
        // Another device's fetch is the fresher: nothing handed to the door, nothing said brought (R3).
        door.0.borrow_mut().clear();
        let (later, _) = take_in(&door, "timetable", &first, false, &kids, 400);
        assert!(door.0.borrow().is_empty());
        assert_eq!((later[0].read, later[0].calendar.as_str()), (0, "local/kids"));
        // The record: when each was read kept, a pupil no longer named kept with where its lessons went.
        let before = vec![Brought { id: "pupil-0".into(), name: "Timetable: Sam".into(), events: 9, calendar: "local/sam".into(), read: 50, problem: None, busy: false }, brought[0].clone()];
        let after = merged(&before, later);
        assert_eq!(after.iter().map(|b| (b.id.as_str(), b.read)).collect::<Vec<_>>(), vec![("pupil-1", 100), ("pupil-0", 50)]);
        // The log: ids and fixed words, never the agenda's name.
        for line in log.iter().chain(&log_written).chain(&log_gone) {
            assert!(!line.contains("Alex") && line.starts_with("agenda pupil-1: "), "{line}");
        }
    }

    /// A contacts' door in memory: what it was handed, by set, with the address book named.
    #[derive(Default)]
    struct MemoryBooks(RefCell<BTreeMap<String, (String, ContactSet)>>);

    impl ContactsDoor for MemoryBooks {
        fn take_contacts(&self, _: &str, set: &ContactSet, place: &str) -> Result<cards::Done, cards::Problem> {
            match place {
                "gone/book" => Err(cards::Problem::BookGone),
                "local/closed" => Ok(cards::Done { people: set.people.len(), held: set.people.len(), refused: 1, ..cards::Done::default() }),
                "local/trusted" => Ok(cards::Done { people: set.people.len(), held: set.people.len(), recognised: 2, bound: 2, made: set.people.len() - 2, ..cards::Done::default() }),
                _ => {
                    self.0.borrow_mut().insert(set.id.clone(), (place.to_string(), set.clone()));
                    Ok(cards::Done { people: set.people.len(), held: set.people.len(), made: set.people.len(), ..cards::Done::default() })
                }
            }
        }
    }

    fn with_contacts(people: usize) -> RefreshReply {
        let people: Vec<Value> = (0..people).map(|i| json!({ "id": format!("c-{i}"), "name": format!("Marie Exemple {i}") })).collect();
        refresh_reply(&json!({ "contacts": [{ "id": "clients", "name": "Clients of the salon", "people": people }] }).to_string()).unwrap()
    }

    /// A set of contacts goes to the door whole, into the address book chosen
    /// for it; none chosen, or the one chosen gone, nothing is written and the
    /// record says why; a card refused is said; a device whose fetch is not
    /// the freshest hands nothing and says nothing read; the record keeps a
    /// set no longer named; the log holds fixed words and ids, never a name.
    #[test]
    fn a_set_of_contacts_goes_into_the_book_chosen_for_it() {
        let door = MemoryBooks::default();
        let reply = with_contacts(3);
        let (brought, log_choose) = take_in_contacts(&door, "bookings", &reply, true, &|_| None, 100);
        assert_eq!((brought[0].problem.as_deref(), brought[0].people, brought[0].read), (Some("choose"), 3, 0));
        assert!(door.0.borrow().is_empty(), "no address book chosen: nothing written");
        let salon = |set: &str| (set == "clients").then(|| "cloud/clients".to_string());
        let (brought, log_written) = take_in_contacts(&door, "bookings", &reply, true, &salon, 100);
        assert_eq!(brought, vec![BroughtSet { id: "clients".into(), name: "Clients of the salon".into(), people: 3, book: "cloud/clients".into(), read: 100, problem: None, recognised: 0, clients: false }]);
        let (place, handed) = door.0.borrow()["clients"].clone();
        assert_eq!((place.as_str(), handed.people.len()), ("cloud/clients", 3));
        // The address book chosen is gone: said, nothing written.
        let (gone, log_gone) = take_in_contacts(&door, "bookings", &reply, true, &|_| Some("gone/book".into()), 200);
        assert_eq!((gone[0].problem.as_deref(), gone[0].read), (Some("book-gone"), 0));
        // A card the contacts' door refused: said, the others written.
        let (refused, _) = take_in_contacts(&door, "bookings", &reply, true, &|_| Some("local/closed".into()), 250);
        assert_eq!((refused[0].problem.as_deref(), refused[0].read), (Some("refused"), 250));
        // Cards recognised as those of people who reach the person in a special way: counted, and said.
        let (trusted, log_trusted) = take_in_contacts(&door, "bookings", &reply, true, &|_| Some("local/trusted".into()), 260);
        assert_eq!((trusted[0].recognised, trusted[0].problem.as_deref()), (2, None));
        assert!(log_trusted[0].contains("2 recognised and left as they are"), "{}", log_trusted[0]);
        let kept = merged_sets(&trusted, take_in_contacts(&door, "bookings", &reply, false, &salon, 270).0);
        assert_eq!((kept[0].recognised, kept[0].read), (2, 260), "not written here: the count of the last write stays");
        // Another device's fetch is the fresher: nothing handed to the door, nothing said read.
        door.0.borrow_mut().clear();
        let (later, _) = take_in_contacts(&door, "bookings", &reply, false, &salon, 300);
        assert!(door.0.borrow().is_empty());
        assert_eq!((later[0].read, later[0].book.as_str()), (0, "cloud/clients"));
        // The record: when each was read kept, a set no longer named kept with where its contacts went.
        let before = vec![BroughtSet { id: "staff".into(), name: "Staff".into(), people: 2, book: "cloud/staff".into(), read: 50, problem: None, recognised: 0, clients: false }, brought[0].clone()];
        let after = merged_sets(&before, later);
        assert_eq!(after.iter().map(|s| (s.id.as_str(), s.read)).collect::<Vec<_>>(), vec![("clients", 100), ("staff", 50)]);
        for line in log_choose.iter().chain(&log_written).chain(&log_gone) {
            assert!(!line.contains("salon") && !line.contains("Marie") && line.starts_with("contacts clients: "), "{line}");
        }
    }

    /// A tasks' door in memory: how many times it was asked, and what each set came to.
    #[derive(Default)]
    struct MemoryLists(RefCell<usize>);

    impl TasksDoor for MemoryLists {
        fn take_tasks(&self, _: &str, sets: &[reply::TaskSet], places: &BTreeMap<String, String>) -> listed_tasks::Taken {
            *self.0.borrow_mut() += 1;
            sets.iter()
                .filter_map(|set| {
                    let place = places.get(&set.id)?;
                    Some((set.id.clone(), if place == "gone/list" { Err(listed_tasks::Problem::ListGone) } else { Ok(listed_tasks::Done { items: set.items.len(), made: set.items.len(), ..listed_tasks::Done::default() }) }))
                })
                .collect()
        }
    }

    /// The call says the sets that have a list or an address book chosen,
    /// this extension's alone; a set with none is not among them.
    #[test]
    fn the_call_says_which_sets_are_brought() {
        let settings: sioul_core::config::Config = toml::from_str(
            "[extensions.lists]\n\"github/assigned\" = \"local/github\"\n\"github/reviews\" = \"local/github\"\n\"other/assigned\" = \"local/x\"\n[extensions.addressbooks]\n\"github/people\" = \"local/github\"\n",
        )
        .unwrap();
        let brought = brought_sets(&settings.extensions, "github");
        assert_eq!(brought, vec!["assigned".to_string(), "reviews".to_string(), "people".to_string()]);
        assert!(!brought.contains(&"mentioned".to_string()) && !brought.contains(&"authored".to_string()), "no list: not brought");
        assert!(brought_sets(&sioul_core::config::Config::default().extensions, "github").is_empty());
    }

    /// The sets of tasks: one not brought says so and asks nothing; one
    /// brought goes to the door once for the whole reply; a gone list is
    /// said; a device whose fetch is not the freshest hands nothing; the
    /// record keeps when it was read while the list stays the same.
    #[test]
    fn sets_of_tasks_go_into_their_lists_or_are_not_brought() {
        let reply = refresh_reply(&json!({ "tasks": [
            { "id": "assigned", "name": "Assigned to you", "items": [{ "id": "octo--org/project#1", "title": "T", "state": "open" }] },
            { "id": "mentioned", "name": "Mentioning you", "items": [] },
            { "id": "reviews", "name": "Reviews asked of you", "items": [] }
        ] }).to_string()).unwrap();
        let door = MemoryLists::default();
        let none = BTreeMap::new();
        let (brought, log) = take_in_tasks(&door, "github", &reply, true, &none, 100);
        assert_eq!(*door.0.borrow(), 0, "nothing brought: the door is not asked");
        assert!(brought.iter().all(|s| s.list.is_empty() && s.problem.is_none() && s.read == 0));
        assert!(log.iter().all(|l| l.ends_with("not brought")), "{log:?}");
        let chosen: BTreeMap<String, String> = [("assigned".to_string(), "local/github".to_string()), ("reviews".to_string(), "gone/list".to_string())].into();
        let (brought, _) = take_in_tasks(&door, "github", &reply, true, &chosen, 100);
        assert_eq!(*door.0.borrow(), 1, "once for the whole reply");
        assert_eq!((brought[0].list.as_str(), brought[0].read, brought[0].items), ("local/github", 100, 1));
        assert_eq!((brought[1].list.as_str(), brought[1].read), ("", 0));
        assert_eq!(brought[2].problem.as_deref(), Some("list-gone"));
        let (later, _) = take_in_tasks(&door, "github", &reply, false, &chosen, 200);
        assert_eq!(*door.0.borrow(), 1, "not the freshest fetch: nothing handed");
        assert_eq!(merged_tasks(&brought, later)[0].read, 100, "when it was last read here, kept");
    }

    /// Whether a set's people are clients is said as this device finds them: why some stay only where
    /// they were gone through, and the way back wherever some are out of the lists.
    #[test]
    fn a_set_s_line_says_who_its_clients_are_here() {
        use sioul_core::clients::extension::SetStands;
        let said = |refused: bool, listed: usize, away: usize| {
            let said = theirs_said(refused, SetStands { listed, away });
            (said["mine"].as_bool().unwrap(), said["line"].as_str().unwrap().to_string())
        };
        let (away, still, stay) = (say("clients-set-away", &[]), |n: u32| say("clients-set-still", &[("count", n.to_string())]), |n: u32| say("clients-set-stay", &[("count", n.to_string())]));
        assert_eq!(said(false, 40, 0), (false, say("clients-set-theirs", &[])));
        assert_eq!(said(true, 0, 0), (true, away.clone()));
        assert_eq!(said(true, 3, 37), (true, format!("{away} {}", stay(3))));
        // Another device, which went through none of them: no reason is given.
        assert_eq!(said(true, 40, 0), (true, format!("{away} {}", still(40))));
        // The setting gone with the extension, then installed again, or one person left out alone:
        // the way back is offered, and those listed are still said to be clients.
        for (listed, out) in [(2, 38), (39, 1)] {
            let line = said(false, listed, out);
            assert_eq!(line, (true, format!("{}. {}", say("clients-set-theirs", &[]), say("clients-set-out", &[("count", out.to_string())]))));
            assert!(!line.1.contains(&away));
        }
        assert_eq!(said(false, 0, 40), (true, away));
    }

    /// A set's line says where its contacts went and, when some cards were
    /// recognised as those of people who reach the person in a special way,
    /// how many were left as they are, and why.
    #[test]
    fn a_set_s_line_says_how_many_cards_were_recognised() {
        let books = Books {
            choices: Vec::new(),
            labels: [("cloud/clients".to_string(), "Clients · example.org".to_string())].into(),
            chosen: Some([("bookings/clients".to_string(), "cloud/clients".to_string())].into()),
        };
        let set = BroughtSet { id: "clients".into(), name: "Clients".into(), people: 128, book: "cloud/clients".into(), read: 1_795_000_000, problem: None, recognised: 3, clients: false };
        let said = say("extension-contacts-recognised", &[("count", "3".to_string())]);
        let line = set_json("bookings", &set, &books)["line"].as_str().unwrap().to_string();
        assert!(line.ends_with(&format!(" {said}")) && line.contains("Clients · example.org"), "{line}");
        let none = set_json("bookings", &BroughtSet { recognised: 0, ..set.clone() }, &books)["line"].as_str().unwrap().to_string();
        assert!(!none.contains(&said), "{none}");
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            let mut args = sioul_core::i18n::args();
            args.set("count", 3_i64);
            assert!(words.own("extension-contacts-recognised").is_some(), "{lang}");
            assert!(words.text("extension-contacts-recognised", Some(&args)).contains('3'), "{lang}");
        }
        assert_eq!(sioul_core::i18n::Translator::new("en").text("extension-contacts-recognised", Some(&{
            let mut args = sioul_core::i18n::args();
            args.set("count", 1_i64);
            args
        })), "One of them was recognised and left as it is: Sioul adds nothing by itself to the cards of people who reach you in a special way.");
    }

    /// What an offer brings is said for each kind its list names; Sioul's
    /// own words for the contacts, in both languages.
    #[test]
    fn what_an_offer_brings_is_said_kind_by_kind() {
        let offer = |brings: &[&str]| {
            let mut offer = manifest_of(&[("a", "1", &["api.example.org"], None)]).offers.remove(0);
            offer.brings = brings.iter().map(|b| b.to_string()).collect();
            offer
        };
        let (agenda, contacts) = (say("extension-brings-agenda", &[]), say("extension-brings-contacts", &[]));
        assert_eq!(brings_line(&offer(&["agenda"]), false), agenda);
        assert_eq!(brings_line(&offer(&["contacts"]), false), contacts);
        assert_eq!(brings_line(&offer(&["contacts", "agenda"]), false), format!("{agenda} {contacts}"));
        // A watch's readings are said; its tasks in the manifest's words, never as the service's tasks.
        let mut watch = offer(&["readings", "tasks"]);
        assert_eq!(brings_line(&watch, false), format!("{} {}", say("extension-brings-tasks", &[]), say("extension-brings-readings", &[])));
        watch.tasks_are = sioul_core::extensions::manifest::Words { en: "One reminder.".into(), fr: "Un rappel.".into() };
        for (fr, own) in [(false, "One reminder."), (true, "Un rappel.")] {
            let said = brings_line(&watch, fr);
            assert!(said.contains(own) && !said.contains(&say("extension-brings-tasks", &[])), "{said}");
        }
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extension-brings-contacts", "extension-brings-readings", "extension-brings-tasks-named", "extension-contacts-choose", "extension-contacts-gone", "extension-contacts-too-large", "extension-book-choose", "extension-book-new-here", "extension-remove-contacts-stay"] {
                assert!(words.own(key).is_some_and(|l| !l.is_empty()), "{key} in {lang}");
            }
        }
    }

    /// An invoices' door in memory: the files the host would fetch, by address; what it kept.
    #[derive(Default)]
    struct MemoryInvoices {
        files: BTreeMap<String, Result<Vec<u8>, store::files::Refusal>>,
        /// The items whose files are kept, by the service's id.
        kept_files: RefCell<BTreeSet<String>>,
        /// The invoices kept, with their file or not.
        held: RefCell<BTreeSet<String>>,
        asked: RefCell<Vec<String>>,
        refuse: bool,
    }

    impl InvoicesDoor for MemoryInvoices {
        fn wants(&self, _: &str, item: &InvoiceItem) -> bool {
            !item.draft && item.file.is_some() && !self.kept_files.borrow().contains(&item.id)
        }
        fn fetch(&self, url: &str, _: &BTreeSet<String>) -> Result<Vec<u8>, store::files::Refusal> {
            self.asked.borrow_mut().push(url.to_string());
            self.files.get(url).cloned().unwrap_or(Err(store::files::Refusal::Status(404)))
        }
        fn take_invoices(&self, _: &str, set: &InvoiceSet, files: &BTreeMap<String, Vec<u8>>) -> Result<sioul_core::invoice::external::Taken, String> {
            if self.refuse {
                return Err("the folder refused".into());
            }
            self.kept_files.borrow_mut().extend(files.keys().cloned());
            self.held.borrow_mut().extend(set.items.iter().filter(|i| !i.draft).map(|i| i.id.clone()));
            let wanted = set.items.iter().filter(|i| !i.draft && i.file.is_some() && !self.kept_files.borrow().contains(&i.id)).map(|i| i.id.clone()).collect();
            Ok(sioul_core::invoice::external::Taken { written: set.items.len(), files: files.len(), wanted, ..Default::default() })
        }
        fn without_file(&self, _: &str) -> Vec<String> {
            let mut ids: Vec<String> = self.held.borrow().difference(&self.kept_files.borrow()).cloned().collect();
            ids.sort_by(|a, b| sioul_core::invoice::external::id_order(a, b));
            ids
        }
        fn kept(&self, _: &str) -> usize {
            3
        }
    }

    /// A refresh's readings: each day kept, read by the extension; the
    /// morning weighed on today's file once (J.4: medium → haze); a device
    /// that may not write keeps nothing; settings that do not read set
    /// nothing; a day the person corrected stays as corrected.
    #[test]
    fn the_readings_are_kept_and_the_morning_weighed() {
        let base = std::env::temp_dir().join(format!("sioul-ext-readings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (dir, today_path) = (base.join("readings"), base.join("today.toml"));
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(1));
        let now = "2026-12-28T08:10".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone).unwrap();
        let reply = refresh_reply(&json!({ "readings": [
            { "day": "2026-12-27", "morning": 70, "covered": true, "read": "2026-12-27T07:00:00Z" },
            { "day": "2026-12-28", "morning": 40, "charged": 30, "covered": true, "read": "2026-12-28T07:00:00Z" }
        ] }).to_string()).unwrap();
        assert!(take_in_readings(&dir, &today_path, "watch", &reply, false, Some((true, true)), &now).is_empty(), "not the freshest: nothing kept");
        assert!(sioul_core::readings::all_in(&dir).is_empty());
        let lines = take_in_readings(&dir, &today_path, "watch", &reply, true, None, &now);
        assert_eq!(sioul_core::readings::all_in(&dir).len(), 2, "{lines:?}");
        assert_eq!(sioul_core::readings::get_in(&dir, "2026-12-28").unwrap().stored.source, "watch");
        assert_eq!(sioul_core::today::Today::load(&today_path, now.date()).weather_now(), sioul_core::today::Weather::Clear, "settings that do not read: nothing set");
        let lines = take_in_readings(&dir, &today_path, "watch", &reply, true, Some((true, true)), &now);
        let today = sioul_core::today::Today::load(&today_path, now.date());
        assert_eq!((today.weather_now(), today.tapped, today.watch.as_str()), (sioul_core::today::Weather::Haze, sioul_core::today::Weather::Clear, "2026-12-28 haze set"), "{lines:?}");
        assert!(lines.iter().all(|l| !l.contains("40")), "never a value in the log: {lines:?}");
        sioul_core::readings::change_in(&dir, "2026-12-28", "morning", "80").unwrap();
        take_in_readings(&dir, &today_path, "watch", &reply, true, Some((true, true)), &now);
        assert_eq!(sioul_core::readings::get_in(&dir, "2026-12-28").unwrap().stored.morning, Some(80), "the person's correction stays");
        let _ = std::fs::remove_dir_all(&base);
    }

    fn with_invoices(items: serde_json::Value) -> RefreshReply {
        refresh_reply(&json!({ "invoices": { "id": "invoices", "name": "Invoices", "items": items } }).to_string()).unwrap()
    }

    /// A refresh's invoices: each file still wanted fetched by the host, the
    /// set kept; a file not fetched wanted again, one wanted before kept wanted
    /// while it is still without its file; a device whose fetch is older
    /// writes nothing and fetches nothing.
    #[test]
    fn a_refresh_s_invoices_are_kept_with_their_files() {
        let reply = with_invoices(json!([
            { "id": "1", "number": "F-1", "file": { "url": "https://app.example.org/1.pdf" } },
            { "id": "2", "number": "F-2", "file": { "url": "https://app.example.org/2.pdf" } },
            { "id": "d", "draft": true }
        ]));
        let door = MemoryInvoices { files: [("https://app.example.org/1.pdf".to_string(), Ok(b"%PDF-1.7".to_vec()))].into(), held: RefCell::new(["0".to_string(), "9".to_string()].into()), ..Default::default() };
        let hosts = Grants { hosts: ["app.example.org".to_string()].into(), methods: sioul_core::extensions::manifest::every_method(), ..Grants::default() };
        let taken = take_in_invoices(&door, "ledger", &hosts, &reply, true, 1_795_000_000, &["0".to_string(), "9".to_string()], &NoFiles::new());
        let brought = taken.brought.unwrap();
        assert_eq!((brought.read, brought.kept, brought.problem), (1_795_000_000, 3, None));
        assert_eq!(door.asked.borrow().len(), 2, "the draft's file is never asked");
        assert_eq!(taken.wanted, vec!["0".to_string(), "2".to_string(), "9".to_string()], "every invoice without its file, the one refused among them");
        assert!(taken.more, "a file came, others are wanted: again a minute later");
        assert!(taken.log.iter().any(|l| l.contains("1 files not fetched: the service answered 404")), "{:?}", taken.log);
        assert!(taken.log.iter().all(|l| !l.contains("app.example.org")), "no address in the log");
        // Kept since: no longer wanted, never asked again.
        door.kept_files.borrow_mut().insert("0".into());
        door.asked.borrow_mut().clear();
        let again = take_in_invoices(&door, "ledger", &hosts, &reply, true, 1_795_000_100, &taken.wanted, &NoFiles::new());
        assert_eq!(again.wanted, vec!["2".to_string(), "9".to_string()]);
        assert!(!again.more, "nothing came: the ordinary rhythm");
        assert_eq!(door.asked.borrow().as_slice(), ["https://app.example.org/2.pdf"], "only the one still wanted");
        // Another device's fetch is fresher: nothing fetched nor written, the wanted kept.
        door.asked.borrow_mut().clear();
        let later = take_in_invoices(&door, "ledger", &hosts, &reply, false, 1_795_000_200, &again.wanted, &NoFiles::new());
        assert!(door.asked.borrow().is_empty());
        assert_eq!((later.brought.unwrap().read, later.wanted), (0, again.wanted.clone()));
        // No invoices in the reply: what was wanted stays wanted.
        let none = take_in_invoices(&door, "ledger", &hosts, &RefreshReply::default(), true, 1_795_000_300, &again.wanted, &NoFiles::new());
        assert_eq!((none.brought, none.wanted), (None, again.wanted.clone()));
        // The folder refused: said, every file of the reply wanted again.
        let refusing = MemoryInvoices { refuse: true, ..Default::default() };
        let refused = take_in_invoices(&refusing, "ledger", &hosts, &reply, true, 1_795_000_400, &[], &NoFiles::new());
        assert_eq!(refused.brought.unwrap().problem.as_deref(), Some("written"));
        assert_eq!(refused.wanted, vec!["1".to_string(), "2".to_string()]);
        // Accepted methods without GET (the review of 15 December 2026, B1): the host fetches nothing, each file wanted again.
        let posting = MemoryInvoices::default();
        let no_get = Grants { methods: ["POST".to_string()].into(), ..hosts.clone() };
        let held = take_in_invoices(&posting, "ledger", &no_get, &reply, true, 1_795_000_500, &[], &NoFiles::new());
        assert!(posting.asked.borrow().is_empty(), "nothing fetched");
        assert_eq!(held.wanted, vec!["1".to_string(), "2".to_string()]);
        assert!(held.log.iter().any(|l| l.contains("2 files not fetched: the methods accepted leave GET out")), "{:?}", held.log);
        let reading = Grants { methods: ["GET".to_string()].into(), ..hosts.clone() };
        let fetched = MemoryInvoices { files: [("https://app.example.org/1.pdf".to_string(), Ok(b"%PDF-1.7".to_vec()))].into(), ..Default::default() };
        take_in_invoices(&fetched, "ledger", &reading, &reply, true, 1_795_000_600, &[], &NoFiles::new());
        assert_eq!(fetched.asked.borrow().len(), 2, "reading alone: the files are fetched");
    }

    /// A long history's files (TODO, D8 of 29 December 2026): a hundred a
    /// refresh, a minute apart while some come, until every invoice has its
    /// own; those the service refuses asked again in turn, none left out,
    /// at the ordinary rhythm; and what an older Sioul forgot asked at last.
    #[test]
    fn a_long_history_s_files_all_come() {
        let hosts = Grants { hosts: ["app.example.org".to_string()].into(), methods: sioul_core::extensions::manifest::every_method(), ..Grants::default() };
        let handed = |ids: &[String]| with_invoices(ids.iter().map(|id| json!({ "id": id, "number": format!("F-{id}"), "file": { "url": format!("https://app.example.org/{id}.pdf") } })).collect());
        let all: Vec<String> = (1..=450).map(|n| n.to_string()).collect();
        let door = MemoryInvoices { files: all.iter().map(|id| (format!("https://app.example.org/{id}.pdf"), Ok(b"%PDF-1.7".to_vec()))).collect(), ..Default::default() };
        let mut taken = take_in_invoices(&door, "ledger", &hosts, &handed(&all), true, 1_795_000_000, &[], &NoFiles::new());
        assert_eq!((door.kept_files.borrow().len(), taken.wanted.len(), taken.more), (100, reply::MOST_WANTED, true));
        assert!(taken.log.iter().any(|l| l.contains("350 still wanted")), "{:?}", taken.log);
        let mut runs = 1;
        while taken.more {
            assert!(runs < 10, "it ends");
            taken = take_in_invoices(&door, "ledger", &hosts, &handed(&taken.wanted.clone()), true, 1_795_000_000 + runs * 60, &taken.wanted, &NoFiles::new());
            runs += 1;
        }
        assert_eq!((door.kept_files.borrow().len(), taken.wanted.len(), door.asked.borrow().len()), (450, 0, 450), "each file once");
        // Refused by the service, every one: each asked in turn, never a minute later.
        let refusing = MemoryInvoices { held: RefCell::new(all.iter().cloned().collect()), ..Default::default() };
        let mut wanted: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for _ in 0..6 {
            let turn = take_in_invoices(&refusing, "ledger", &hosts, &handed(&wanted), true, 1_795_000_000, &wanted, &NoFiles::new());
            assert!(!turn.more && turn.wanted.len() == reply::MOST_WANTED);
            seen.extend(turn.wanted.iter().cloned());
            wanted = turn.wanted;
        }
        assert_eq!(seen.len(), 450, "none left out");
        assert_eq!(refusing.asked.borrow().iter().collect::<BTreeSet<_>>().len(), 450, "each tried, not only asked for");
        // A hundred the service refuses never keep the others out.
        for (held, refused) in [(150, 100), (200, 100), (450, 150)] {
            let files = all[refused..held].iter().map(|id| (format!("https://app.example.org/{id}.pdf"), Ok(b"%PDF-1.7".to_vec()))).collect();
            let door = MemoryInvoices { held: RefCell::new(all[..held].iter().cloned().collect()), files, ..Default::default() };
            let mut wanted: Vec<String> = Vec::new();
            for _ in 0..12 {
                wanted = take_in_invoices(&door, "ledger", &hosts, &handed(&wanted), true, 1_795_000_000, &wanted, &NoFiles::new()).wanted;
            }
            assert_eq!(door.kept_files.borrow().len(), held - refused, "{held} without their file, {refused} refused");
        }
        // Those the service hands without a link are asked for no more once two days passed, the others still are.
        let door = MemoryInvoices { held: RefCell::new(all[..3].iter().cloned().collect()), ..Default::default() };
        let bare = with_invoices(json!([{ "id": "1", "number": "F-1" }, { "id": "2", "number": "F-2", "file": { "url": "https://app.example.org/2.pdf" } }]));
        let (start, mut taken) = (1_795_000_000, take_in_invoices(&door, "ledger", &hosts, &bare, true, 1_795_000_000, &[], &NoFiles::new()));
        assert_eq!(taken.wanted, ["1", "2", "3"]);
        taken = take_in_invoices(&door, "ledger", &hosts, &bare, true, start + 2 * 86_400, &taken.wanted, &taken.no_file);
        assert_eq!(taken.wanted, ["2", "3"], "{:?}", taken.no_file);
        let quiet = take_in_invoices(&door, "ledger", &hosts, &RefreshReply::default(), true, start + 3 * 86_400, &[], &taken.no_file);
        assert_eq!((quiet.wanted, quiet.no_file), (vec!["2".to_string(), "3".to_string()], taken.no_file.clone()), "nor by a refresh without invoices");
        taken = take_in_invoices(&door, "ledger", &hosts, &with_invoices(json!([])), true, start + 31 * 86_400, &taken.wanted, &taken.no_file);
        assert!(taken.wanted.contains(&"1".to_string()), "four weeks later: {:?}", taken.wanted);
        // Nothing handed and nothing wanted, invoices without their file all the same: asked at the next.
        let first = take_in_invoices(&refusing, "ledger", &hosts, &RefreshReply::default(), true, 1_795_000_000, &[], &NoFiles::new());
        assert_eq!((first.wanted.first().map(String::as_str), first.wanted.len(), first.more), (Some("1"), reply::MOST_WANTED, false));
    }

    /// More to hand: again a minute after the last run, twenty times in a row at most.
    #[test]
    fn more_to_hand_runs_again_a_minute_later_twenty_times_at_most() {
        assert_eq!(more_after(0, true), 1);
        assert_eq!(more_after(19, true), 20);
        assert_eq!(more_after(reply::MOST_MORE, true), 0, "the run ends: the next waits three hours");
        assert_eq!(more_after(7, false), 0);
        let offer = sioul_core::extensions::manifest::parse(&format!(
            "format = 1\nserial = 1\n[[extension]]\nid = \"t\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"T\", fr = \"T\" }}\nabout = {{ en = \"T\", fr = \"T\" }}\nbrings = [\"invoices\"]\nhosts = [\"api.example.org\"]\nfile = \"t.wasm\"\nsha256 = \"{}\"\n",
            "0".repeat(64)
        ))
        .unwrap()
        .offers
        .remove(0);
        let mut installed = Installed::new(offer);
        installed.last_run = 1000;
        installed.more = 1;
        let state = State { extensions: vec![installed], ..State::default() };
        let started: BTreeSet<String> = ["t".to_string()].into();
        let never = BTreeMap::new();
        assert!(due(&state, 1000 + MORE_WAIT - 1, &started, &never).is_empty());
        assert_eq!(due(&state, 1000 + MORE_WAIT, &started, &never), vec!["t".to_string()]);
        let mut rested = state.clone();
        rested.extensions[0].more = 0;
        assert!(due(&rested, 1000 + MORE_WAIT, &started, &never).is_empty(), "nothing more: three hours");
    }

    #[test]
    fn a_refresh_is_due_at_start_then_every_three_hours() {
        let offer = sioul_core::extensions::manifest::parse(&format!(
            "format = 1\nserial = 1\n[[extension]]\nid = \"t\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"T\", fr = \"T\" }}\nabout = {{ en = \"T\", fr = \"T\" }}\nbrings = [\"agenda\"]\nhosts = [\"api.example.org\"]\nsign_in = \"app://cb\"\nfile = \"t.wasm\"\nsha256 = \"{}\"\n",
            "0".repeat(64)
        ))
        .unwrap()
        .offers
        .remove(0);
        let mut installed = Installed::new(offer);
        installed.last_run = 1000;
        let mut state = State { extensions: vec![installed], ..State::default() };
        let (none, never) = (BTreeSet::new(), BTreeMap::new());
        assert!(due(&state, 2000, &none, &never).is_empty(), "not signed in: nothing to refresh");
        state.extensions[0].signed_in = true;
        assert_eq!(due(&state, 2000, &none, &never), vec!["t".to_string()], "Sioul started");
        let started: BTreeSet<String> = ["t".to_string()].into();
        assert!(due(&state, 2000, &started, &never).is_empty());
        assert_eq!(due(&state, 1000 + EVERY, &started, &never), vec!["t".to_string()]);
        // R1: it ran at 1000 + EVERY, and its record could not be written (a full disk):
        // the record still says 1000, yet a minute later it is not due, nor for three hours.
        let attempted: BTreeMap<String, i64> = [("t".to_string(), 1000 + EVERY)].into();
        assert!(due(&state, 1000 + EVERY + 60, &started, &attempted).is_empty(), "never a run every minute");
        assert!(due(&state, 1000 + 2 * EVERY - 1, &started, &attempted).is_empty());
        assert_eq!(due(&state, 1000 + 2 * EVERY, &started, &attempted), vec!["t".to_string()]);
        state.extensions[0].enabled = false;
        assert!(due(&state, 1000 + EVERY, &started, &never).is_empty());
    }

    /// A private list is trusted only once read for a look, never on its
    /// address being set in the settings alone (review R-RL-10).
    #[test]
    fn an_address_set_and_not_looked_at_is_not_trusted() {
        assert!(may_trust(true, false));
        assert!(!may_trust(false, false), "set, never looked at");
        assert!(!may_trust(true, true), "not a private list's address");
        let source = include_str!("extensions.rs");
        let body = &source[source.find("pub(crate) fn trust_list(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(!body.contains("private_lists.contains"), "never trusted on being set");
    }

    /// The main list's ids are known before it is read again after a start
    /// (review R-RL-9): kept with what was accepted, they count as the list
    /// read does; neither known, none is known, and a private list offers
    /// nothing new. An id installed here from a private list waits for it.
    #[test]
    fn the_main_list_s_ids_are_known_from_what_was_accepted() {
        let mut state = State::default();
        assert_eq!(claimed_from(None, &state), None, "unknown: nothing new taken");
        assert_eq!(claimed_from(Some(Vec::new()), &state), Some(BTreeSet::new()), "read, and empty");
        state.listed = vec!["planity".into(), "timetable".into()];
        assert_eq!(claimed_from(None, &state), Some(["planity".to_string(), "timetable".to_string()].into()));
        let offer = manifest_of(&[("timetable", "1", &["t.example.org"], None)]).offers.remove(0);
        state.extensions.push(Installed::from_list(offer, "https://shop.example.org/list.toml"));
        assert_eq!(claimed_from(Some(vec!["gift".into()]), &state), Some(["gift".to_string(), "planity".to_string()].into()));
        // A main list's ids, its entries this Sioul cannot use included.
        let read = sioul_core::extensions::manifest::parse("format = 1\nserial = 2\n[[extension]]\nid = \"broken\"\n").unwrap();
        assert_eq!(listed_ids(&read), vec!["broken".to_string()]);
        // Added to, never replaced: an id the list withdrew stays claimed (R103e-13).
        assert_eq!(listed_with(&["planity".to_string()], &read), vec!["broken".to_string(), "planity".to_string()]);
    }

    fn manifest_of(offers: &[(&str, &str, &[&str], Option<&str>)]) -> Manifest {
        let mut text = String::from("format = 1\nserial = 2\n");
        for (id, sha, hosts, sign_in) in offers {
            let hosts: Vec<String> = hosts.iter().map(|h| format!("\"{h}\"")).collect();
            let sign_in = sign_in.map(|s| format!("sign_in = \"{s}\"\n")).unwrap_or_default();
            text.push_str(&format!("[[extension]]\nid = \"{id}\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"T\", fr = \"T\" }}\nabout = {{ en = \"T\", fr = \"T\" }}\nbrings = [\"agenda\"]\nhosts = [{}]\n{sign_in}file = \"t.wasm\"\nsha256 = \"{}\"\n", hosts.join(", "), sha.repeat(64)));
        }
        sioul_core::extensions::manifest::parse(&text).unwrap()
    }

    /// M1: a newer manifest takes away as well as it adds. An
    /// extension it no longer lists stops; a narrower list of hosts, or no
    /// sign-in, applies at once, its file unchanged, without asking; more
    /// still waits for the person's yes.
    #[test]
    fn a_newer_manifest_withdraws_and_narrows_at_once() {
        let before = manifest_of(&[("a", "1", &["api.example.org", "sso.example.org"], Some("app://cb")), ("b", "2", &["b.example.org"], None)]);
        let state = State { extensions: before.offers.iter().cloned().map(Installed::new).collect(), ..State::default() };
        // b withdrawn; a keeps its file but loses a host.
        let after = manifest_of(&[("a", "1", &["api.example.org"], Some("app://cb"))]);
        let planned = plan(&state, &after);
        assert_eq!(planned.withdrawn, vec!["b".to_string()]);
        assert_eq!(planned.narrowed.len(), 1);
        assert_eq!(planned.narrowed[0].hosts, vec!["api.example.org".to_string()], "the host taken away is no longer given");
        assert!(planned.taken.is_empty() && planned.waiting.is_empty(), "{planned:?}");
        // A new file asking for a host more, and no sign-in: the sign-in goes at once, the host waits.
        let wider = manifest_of(&[("a", "9", &["api.example.org", "sso.example.org", "new.example.org"], None), ("b", "2", &["b.example.org"], None)]);
        let planned = plan(&state, &wider);
        assert!(planned.withdrawn.is_empty());
        assert_eq!(planned.narrowed.len(), 1);
        assert_eq!(planned.narrowed[0].sign_in, None, "no sign-in given once the list keeps none");
        assert_eq!(planned.narrowed[0].sha256, "1".repeat(64), "the file in use stays until the update is taken");
        assert_eq!(planned.waiting.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
        // Withdrawn already and still not listed: nothing more to do; listed again, it may be enabled again.
        let mut gone = state.clone();
        gone.extensions[1].enabled = false;
        gone.extensions[1].problem = Some("withdrawn".into());
        assert!(plan(&gone, &after).withdrawn.is_empty());
        assert_eq!(plan(&gone, &before).listed_again, vec!["b".to_string()]);
    }

    /// Private lists: a list withdraws and updates only the extensions
    /// enabled from it. The repository's list, which does not hold an
    /// extension of a private list, never stops it; the private list that no
    /// longer holds it does; an update comes from its own list alone.
    #[test]
    fn a_list_withdraws_and_updates_its_own_extensions_alone() {
        let shop = "https://shop.example.org/sioul/0123456789abcdef0123456789abcdef/manifest.toml";
        let public = manifest_of(&[("a", "1", &["api.example.org"], None)]);
        let private = manifest_of(&[("gifts", "2", &["shop.example.org"], None)]);
        let mut state = State { extensions: vec![Installed::new(public.offers[0].clone()), Installed::from_list(private.offers[0].clone(), shop)], ..State::default() };
        state.trust(shop, 1_795_000_000);
        let planned = plan(&state, &public);
        assert!(planned.withdrawn.is_empty(), "the repository's list never withdraws a private list's extension: {planned:?}");
        let planned = plan_of(&state, &manifest_of(&[]), shop);
        assert_eq!(planned.withdrawn, vec!["gifts".to_string()], "its own list withdraws it");
        let planned = plan_of(&state, &private, shop);
        assert!(planned.withdrawn.is_empty(), "the public extension is not this list's: {planned:?}");
        let mut newer = manifest_of(&[("gifts", "3", &["shop.example.org"], None)]);
        newer.offers[0].version = "2".into();
        assert_eq!(plan_of(&state, &newer, shop).taken.len(), 1, "its update comes from its list");
        assert!(plan(&state, &newer).taken.is_empty(), "never from another list, whatever id it holds");
        // The update offered on its card is its own list's.
        assert_eq!(update_of(&state.extensions[1], Some(&newer.offers[0])).map(|(o, _)| o.version), Some("2".to_string()));
    }

    /// M3, M4: never an older version; a waiting update the manifest no
    /// longer offers is dropped; nothing is fetched for one disabled here.
    #[test]
    fn versions_are_ordered_and_a_stale_wait_is_dropped() {
        assert_eq!(version_order("0.10.0", "0.9.1"), std::cmp::Ordering::Greater);
        assert_eq!(version_order("1.0.0", "1.0.0"), std::cmp::Ordering::Equal);
        let installed = |version: &str| {
            let mut offer = manifest_of(&[("a", "1", &["api.example.org"], None)]).offers.remove(0);
            offer.version = version.into();
            State { extensions: vec![Installed::new(offer)], ..State::default() }
        };
        let mut older = manifest_of(&[("a", "2", &["api.example.org"], None)]);
        older.offers[0].version = "0.0.1".into();
        let planned = plan(&installed("1"), &older);
        assert!(planned.taken.is_empty() && planned.waiting.is_empty(), "an older version never replaces the one in use: {planned:?}");
        // An update asking for more waits; the next manifest goes back to the file in use: the wait is dropped.
        let mut waiting = installed("1");
        waiting.extensions[0].waiting = Some(manifest_of(&[("a", "3", &["api.example.org", "more.example.org"], None)]).offers.remove(0));
        assert_eq!(plan(&waiting, &manifest_of(&[("a", "1", &["api.example.org"], None)])).unwaited, vec!["a".to_string()]);
        // Disabled here: no download.
        let mut disabled = installed("1");
        disabled.extensions[0].enabled = false;
        let mut newer = manifest_of(&[("a", "4", &["api.example.org"], None)]);
        newer.offers[0].version = "2".into();
        assert!(plan(&disabled, &newer).taken.is_empty());
        assert_eq!(plan(&installed("1"), &newer).taken.len(), 1);
    }

    /// A credentials extension (Planity's shape: a form, no redirect) not
    /// signed in on this device is never refreshed: before, it ran every three
    /// hours and at Enable, and each run wrote "sign in again" over the sign-in's
    /// own problem, whatever that was.
    #[test]
    fn a_credentials_extension_runs_only_once_signed_in() {
        let mut offer = manifest_of(&[("bookings", "1", &["api.example.org"], None)]).offers.remove(0);
        offer.credentials = vec![CredField::Email, CredField::Password, CredField::WebAddress];
        assert!(offer.signs_in());
        let mut state = State { extensions: vec![Installed::new(offer)], ..State::default() };
        let (none, never) = (BTreeSet::new(), BTreeMap::new());
        assert!(due(&state, 2000, &none, &never).is_empty(), "not signed in: nothing to refresh");
        let calendars: BTreeMap<String, String> = [("bookings/salon".to_string(), "cloud/salon".to_string())].into();
        assert!(split_rewritable(&calendars, "cloud/salon", &state).0.is_empty(), "not signed in: not rewritten from here");
        state.extensions[0].signed_in = true;
        assert_eq!(due(&state, 2000, &none, &never), vec!["bookings".to_string()]);
        assert_eq!(split_rewritable(&calendars, "cloud/salon", &state).0.len(), 1);
    }

    /// A sign-in problem ends this device's sign-in only when the reply
    /// brought nothing: a dead sign-in stops the runs; one half that still
    /// works (Planity's feed refused while Firestore answered) keeps coming.
    #[test]
    fn a_sign_in_problem_signs_out_only_when_nothing_came() {
        assert!(signs_out(Some("sign-in"), false), "nothing came: signed out, no run until a sign-in");
        assert!(!signs_out(Some("sign-in"), true), "one half came: still signed in, the card asking for a sign-in");
        assert!(!signs_out(Some("unreachable"), false) && !signs_out(None, false) && !signs_out(Some("stopped-time"), false));
    }

    /// An update waiting for a yes is said, with Take the update, only while
    /// the extension is enabled here: disabled or leaving, it takes none (M4).
    #[test]
    fn a_waiting_update_is_said_only_while_enabled() {
        let mut offer = manifest_of(&[("bookings", "1", &["api.example.org"], None)]).offers.remove(0);
        offer.version = "0.2.0".into();
        let mut wider = manifest_of(&[("bookings", "2", &["api.example.org", "new.example.org"], None)]).offers.remove(0);
        wider.version = "0.3.0".into();
        let mut installed = Installed::new(offer);
        assert_eq!(waiting_line(&installed), None, "nothing waiting");
        installed.waiting = Some(wider);
        let said = waiting_line(&installed).expect("said while enabled");
        assert_eq!(said, say("extension-update-asks", &[("version", "0.3.0".into()), ("sites", "new.example.org".into()), ("signin", "no".into())]));
        installed.enabled = false;
        assert_eq!(waiting_line(&installed), None, "disabled: no line, no button");
        installed.enabled = true;
        installed.leaving = true;
        assert_eq!(waiting_line(&installed), None);
    }

    /// The methods the person accepted (the review of 15 December 2026, B1):
    /// an offer accepted before the field gives GET and POST until the list
    /// says GET alone, which takes POST away at once, its file unchanged; a
    /// newer version that asks for POST again waits for the person's yes, its
    /// sentence saying it would write; one that reads alone is said so where
    /// the person accepts it; an unknown method in the list widens nothing.
    #[test]
    fn methods_narrow_at_once_and_a_wider_update_waits() {
        let methods = |offer: &mut Offer, named: Option<&[&str]>| offer.methods = named.map(|m| m.iter().map(|s| s.to_string()).collect());
        let state = State { extensions: manifest_of(&[("a", "1", &["api.example.org"], None)]).offers.into_iter().map(Installed::new).collect(), ..State::default() };
        assert_eq!(state.extensions[0].offer.grants().methods, sioul_core::extensions::manifest::every_method(), "accepted before the field: GET and POST");
        // The same file, the list now says GET alone: POST goes at once, nothing asked.
        let mut reading = manifest_of(&[("a", "1", &["api.example.org"], None)]);
        methods(&mut reading.offers[0], Some(&["GET"][..]));
        let planned = plan(&state, &reading);
        assert_eq!(planned.narrowed.len(), 1, "{planned:?}");
        assert!(planned.narrowed[0].only_reads());
        assert!(planned.taken.is_empty() && planned.waiting.is_empty(), "{planned:?}");
        // A new file whose list says GET alone: the file waits for nothing more, and POST goes at once.
        let mut newer_reading = manifest_of(&[("a", "2", &["api.example.org"], None)]);
        methods(&mut newer_reading.offers[0], Some(&["GET"][..]));
        newer_reading.offers[0].version = "2".into();
        let planned = plan(&state, &newer_reading);
        assert_eq!(planned.narrowed.len(), 1, "{planned:?}");
        assert!(planned.narrowed[0].only_reads(), "the file in use reads alone until the update is taken");
        assert_eq!(planned.taken.len(), 1, "reading alone asks for less: taken");
        assert!(planned.taken[0].only_reads());
        assert!(narrowed(&planned.taken[0], &state.extensions[0].offer).only_reads(), "reading alone stays reading alone under a list without methods");
        // Accepted as reading alone, a newer version that would post again waits for a yes, and says so.
        let mut accepted = Installed::new(planned.taken[0].clone());
        let mut posting = manifest_of(&[("a", "3", &["api.example.org"], None)]);
        posting.offers[0].version = "3".into();
        let planned = plan(&State { extensions: vec![accepted.clone()], ..State::default() }, &posting);
        assert_eq!(planned.waiting.len(), 1, "{planned:?}");
        assert!(planned.taken.is_empty() && planned.narrowed.is_empty(), "{planned:?}");
        accepted.waiting = Some(planned.waiting[0].clone());
        let said = waiting_line(&accepted).expect("said");
        assert!(said.ends_with(&say("extension-update-writes", &[])), "{said}");
        assert!(said.starts_with(&say("extension-update-asks", &[("version", "3".into()), ("sites", "none".into()), ("signin", "no".into())])), "{said}");
        // A method this Sioul does not send, in any case: no wider, nothing asked (DELETE is one
        // it sends since the extensions' acts, 28 December 2026: PATCH is not).
        let mut odd = posting.offers[0].clone();
        methods(&mut odd, Some(&["get", "PATCH"][..]));
        assert_eq!(odd.methods_given(), BTreeSet::from(["GET".to_string()]));
        assert!(!odd.grants().asks_more_than(&accepted.offer.grants()));
        // Where the person accepts it: it only reads, said after its sites; nothing more said otherwise.
        let sites = say("extension-sites", &[("count", "1".into()), ("sites", "api.example.org".into())]);
        assert_eq!(sites_line(&accepted.offer), format!("{sites} {}", say("extension-only-reads", &[])));
        assert_eq!(sites_line(&posting.offers[0]), sites);
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extension-only-reads", "extension-update-writes"] {
                assert!(words.own(key).is_some_and(|l| !l.is_empty()), "{key} in {lang}");
            }
        }
    }

    /// The form's values made ready for the extension: the spaces a phone's
    /// keyboard adds around an email or a pasted link taken out, never the
    /// password's; the log's line says which fields came filled, never a value.
    #[test]
    fn a_form_s_values_are_trimmed_but_the_password_and_said_without_a_value() {
        let (values, said) = tidy(vec![
            (CredField::Email, " alex@example.org ".to_string()),
            (CredField::Password, "hunter2 secret ".to_string()),
            (CredField::WebAddress, "\thttps://calendar.example.org/feed?key=k7f3a9e2b1c\n".to_string()),
            (CredField::OneTimeCode, "   ".to_string()),
        ]);
        assert_eq!(
            values,
            vec![
                (CredField::Email, "alex@example.org".to_string()),
                (CredField::Password, "hunter2 secret ".to_string()),
                (CredField::WebAddress, "https://calendar.example.org/feed?key=k7f3a9e2b1c".to_string()),
                (CredField::OneTimeCode, String::new()),
            ]
        );
        assert_eq!(said, "the sign-in form sent: email filled (spaces around it taken out), password filled (a space at one of its ends, kept as typed), web-address filled (spaces around it taken out), one-time-code empty");
        for secret in ["alex", "hunter2", "k7f3a9e2b1c", "calendar.example.org"] {
            assert!(!said.contains(secret), "{secret} in {said}");
        }
        let (_, plain) = tidy(vec![(CredField::Email, "alex@example.org".to_string()), (CredField::Password, String::new())]);
        assert_eq!(plain, "the sign-in form sent: email filled, password empty");
    }

    /// A problem's detail is shown under its sentence, in the extension's own
    /// words (scrubbed), only while there is a problem; the form's wait that
    /// ended, and Sioul's own panic, each have a full sentence in both languages.
    #[test]
    fn a_problem_s_detail_shows_under_its_sentence() {
        let offer = manifest_of(&[("bookings", "1", &["api.example.org"], None)]).offers.remove(0);
        let mut installed = Installed::new(offer);
        assert_eq!(detail_line(&installed), "");
        installed.note_problem(Some("sign-in".into()), "the feed https://calendar.example.org/feed?key=k7f3a9e2b1c answered HTTP 401");
        let line = detail_line(&installed);
        assert_eq!(line, say("extension-problem-detail", &[("detail", "the feed https://calendar.example.org/feed?[hidden] answered HTTP 401".to_string())]));
        assert!(!line.contains("k7f3a9e2b1c"), "{line}");
        installed.note_problem(None, "");
        assert_eq!(detail_line(&installed), "");
        assert!(problem_line("form-wait", "Bookings").contains(&(FORM_WAIT.as_secs() / 60).to_string()));
        assert_ne!(problem_line("stopped-panicked", "Bookings"), problem_line("other", "Bookings"));
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extension-stopped-panicked", "extension-problem-form-wait", "extension-problem-detail", "extension-details", "extension-log-title", "extension-log-about", "extension-log-empty"] {
                assert!(words.own(key).is_some_and(|l| !l.is_empty()), "{key} in {lang}");
            }
        }
    }

    /// Details…: the last lines of the log, the newest first, each one's time
    /// in this device's zone, scrubbed even when written before the scrubbing;
    /// an id that is not one reads nothing.
    #[test]
    fn details_show_the_log_s_last_lines_newest_first() {
        let id = "t-details-log";
        let path = state::log_path(id);
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "2026-11-26T09:00:00Z refresh\n2026-11-26T09:00:01Z sioul: GET api.example.org/feed?key=k7f3a9e2b1c answered 200 in 12 ms (4 bytes)\nno time here\n").unwrap();
        let view: Value = serde_json::from_str(&log_json(id)).unwrap();
        let lines: Vec<&str> = view["lines"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "no time here", "the newest first");
        let zone = sioul_core::zone::current();
        let local = |at: &str| at.parse::<jiff::Timestamp>().unwrap().to_zoned(zone.clone()).strftime("%Y-%m-%d %H:%M:%S").to_string();
        assert_eq!(lines[1], format!("{} sioul: GET api.example.org/feed?[hidden] answered 200 in 12 ms (4 bytes)", local("2026-11-26T09:00:01Z")));
        assert_eq!(lines[2], format!("{} refresh", local("2026-11-26T09:00:00Z")));
        assert_eq!(view["title"], say("extension-log-title", &[("name", id.to_string())]));
        let _ = std::fs::remove_file(&path);
        let nothing: Value = serde_json::from_str(&log_json("../elsewhere")).unwrap();
        assert!(nothing["lines"].as_array().unwrap().is_empty());
    }

    /// Part C: the version that runs here and the one offered, said in one
    /// sentence; an update that asks for no more has its own button, one that
    /// asks for more waits for its yes; none for an extension disabled here,
    /// nor for an older or the same file; the list in use and what reading
    /// it again found, each in one sentence in both languages.
    #[test]
    fn versions_updates_and_the_list_are_said() {
        let listed = |version: &str, sha: &str, hosts: &[&str]| {
            let mut offer = manifest_of(&[("bookings", sha, hosts, None)]).offers.remove(0);
            offer.version = version.into();
            offer
        };
        let running = listed("0.2.0", "1", &["api.example.org"]);
        let mut installed = Installed::new(running.clone());
        // Not installed: the version offered.
        assert_eq!(version_line(&running, None), say("extension-version-new", &[("version", "0.2.0".into())]));
        // The same version: it runs here, nothing to update.
        assert_eq!(version_line(&running, Some(&installed)), say("extension-version-runs", &[("version", "0.2.0".into())]));
        assert_eq!(update_of(&installed, Some(&running)), None);
        // A newer file asking for no more: offered, by its own button.
        let newer = listed("0.2.1", "2", &["api.example.org"]);
        assert_eq!(version_line(&newer, Some(&installed)), say("extension-version-offered", &[("version", "0.2.0".into()), ("offered", "0.2.1".into())]));
        assert_eq!(update_of(&installed, Some(&newer)), Some((newer.clone(), false)));
        // Older, or disabled here (M4): none.
        assert_eq!(update_of(&installed, Some(&listed("0.1.9", "3", &["api.example.org"]))), None);
        installed.enabled = false;
        assert_eq!(update_of(&installed, Some(&newer)), None);
        installed.enabled = true;
        // Asking for more: it waits for its yes (set by the manifest's read), said on the card.
        let wider = listed("0.3.0", "4", &["api.example.org", "new.example.org"]);
        assert_eq!(update_of(&installed, Some(&wider)), None, "asks for more: only once set waiting");
        installed.waiting = Some(wider.clone());
        assert_eq!(update_of(&installed, Some(&wider)), Some((wider.clone(), true)));
        // Disabled here: not even the update waiting (M4: nothing fetched for it, Update all included).
        installed.enabled = false;
        assert_eq!(update_of(&installed, Some(&wider)), None);
        installed.enabled = true;
        // A late update never replaces a newer version taken meanwhile (M3), nor one being removed.
        let mut state = State { extensions: vec![Installed { waiting: None, ..installed.clone() }], ..State::default() };
        let from = running.sha256.clone();
        state.extensions[0].offer = listed("0.3.1", "5", &["api.example.org"]);
        assert_eq!(take_over(&mut state, "bookings", &from, &newer), Err(false), "a newer version came meanwhile: the older file goes");
        assert_eq!(state.extensions[0].offer.version, "0.3.1");
        state.extensions[0].offer = running.clone();
        state.extensions[0].leaving = true;
        assert_eq!(take_over(&mut state, "bookings", &from, &newer), Err(false));
        state.extensions[0].leaving = false;
        assert_eq!(take_over(&mut state, "bookings", &from, &newer), Ok(running.clone()), "over the version it started from: taken");
        assert_eq!(state.extensions[0].offer, newer);
        assert_eq!(version_line(&wider, Some(&installed)), say("extension-version-offered", &[("version", "0.2.0".into()), ("offered", "0.3.0".into())]));
        // The list in use, and what reading it again found.
        assert_eq!(list_line(&State::default()), say("extensions-list-none", &[]));
        // What this Sioul cannot use of it is named; nothing otherwise.
        assert_eq!(left_out_line(&[]), "");
        let said = left_out_line(&["watch".to_string(), "bank".to_string()]);
        assert!(said.contains("watch, bank") && said.contains('2'), "{said}");
        let mut state = State::default();
        let floor = sioul_core::extensions::LOWEST_SERIAL;
        state.accept(floor, "abc").unwrap();
        state.checked = 1_795_000_000;
        assert_eq!(list_line(&state), say("extensions-list-in-use", &[("serial", floor.to_string()), ("when", when(1_795_000_000))]));
        let nothing = read_line(&Ok((2, Applied::default())), "", false);
        assert_eq!(nothing, say("extensions-list-read", &[("serial", "2".into()), ("what", say("extensions-list-nothing", &[]))]));
        let both = read_line(&Ok((3, Applied { taken: 1, waiting: 2 })), "", false);
        assert!(both.contains(&say("extensions-list-taken", &[("count", "1".into())])) && both.contains(&say("extensions-list-waiting", &[("count", "2".into())])), "{both}");
        assert_eq!(read_line(&Err(origin::Refusal::Elsewhere("example.org".into()).to_string()), "https://lists.example.org/manifest.toml", false), say("extensions-list-origin", &[]));
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extension-version-runs", "extension-version-offered", "extension-version-new", "extension-update", "extension-update-failed", "extensions-list-in-use", "extensions-list-none", "extensions-read-list", "extensions-list-read", "extensions-list-nothing", "extensions-list-taken", "extensions-list-waiting", "extensions-list-both", "extensions-update-all", "extensions-update-all-title", "extensions-update-all-asks", "extensions-update-all-now", "extensions-updated-all", "extensions-list-untrusted", "extensions-list-origin", "extensions-trust-ask", "extensions-trust", "extensions-trust-not-kept"] {
                assert!(words.own(key).is_some_and(|l| !l.is_empty()), "{key} in {lang}");
            }
        }
    }

    /// K2: a phone's window and its background service never run one
    /// extension at once; the second finds the lock held and lets the first
    /// run, then sees that it ran.
    #[test]
    fn one_call_of_an_extension_at_a_time_across_processes() {
        let id = "k2-lock-test";
        let first = run_lock(id).expect("free").expect("a lock file");
        assert!(run_lock(id).is_none(), "held by the other process (another open file here)");
        drop(first);
        let again = run_lock(id).expect("free again");
        drop(again);
        assert!(!ran_meanwhile(1000, 1000));
        assert!(ran_meanwhile(1000, 1000 + EVERY), "the other process ran it meanwhile: no second run");
        let _ = std::fs::remove_file(run_lock_path(id));
    }

    /// P3: the list's problem said in one of Sioul's sentences, never with the English detail.
    #[test]
    fn a_list_that_does_not_read_is_said_in_sioul_s_words() {
        assert_eq!(list_problem(&origin::Refusal::NotTrusted.to_string()), "extensions-list-untrusted");
        assert_eq!(list_problem(&origin::Refusal::Elsewhere("example.org".into()).to_string()), "extensions-list-origin");
        assert_eq!(list_problem(&origin::Refusal::NotHttps.to_string()), "extensions-list-origin");
        assert_eq!(list_problem(&origin::Refusal::TooManyHops.to_string()), "extensions-list-origin");
        // An older list's signature is never read: no sentence of its own any more.
        assert_eq!(list_problem("the manifest's signature: signed by another key"), "extensions-list-unread");
        assert_eq!(list_problem("an older manifest (serial 3, 5 at least)"), "extensions-list-older");
        assert_eq!(list_problem("another manifest under serial 5"), "extensions-list-older");
        assert_eq!(list_problem("https://example.org/manifest.toml: the server answered 404"), "extensions-list-unread");
    }

    /// A report of 29 December 2026: a trial's list in a folder that was
    /// emptied said only "could not be read". The page now says which list it
    /// reads when it is not Sioul's (a file by its name and its folder), and
    /// why it could not be read: the file is not there, a host has no list
    /// there, refuses it, cannot be reached, or what came is no list; never
    /// an error code. A missing file is read here as Sioul reads it.
    #[test]
    fn a_list_that_does_not_read_says_which_and_why() {
        let folder = std::env::temp_dir().join(format!("sioul-r7-trial-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let file = folder.join("manifest.toml");
        let address = file.display().to_string();
        let names = vec![("file", "manifest.toml".to_string()), ("folder", folder.display().to_string())];
        // Trusted, and not there: said by its file and its folder.
        let detail = store::read_manifest(&address, &address).unwrap_err();
        assert_eq!(list_why(&detail, &address, true), say("extensions-list-missing", &names));
        assert_eq!(read_line(&Err(detail.clone()), &address, true), say("extensions-list-missing", &names), "the status line says the same");
        // There, and not a list.
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&file, "not [ a list").unwrap();
        let detail = store::read_manifest(&address, &address).unwrap_err();
        assert_eq!(list_why(&detail, &address, false), say("extensions-list-garbled", &[]));
        // There, and not readable as a file.
        assert_eq!(list_why(&format!("{address}: permission denied"), &address, false), say("extensions-list-file-unread", &names));
        // Not trusted yet: the question at the page's head, nothing read.
        assert_eq!(list_why(&store::read_manifest(&address, "").unwrap_err(), &address, false), say("extensions-list-untrusted", &[]));
        // A site: no list there, a refusal, no answer; the host named, never the status.
        let site = "https://lists.example.org/sioul/manifest.toml";
        let host = vec![("host", "lists.example.org".to_string())];
        for (detail, key) in [(format!("{site}: the server answered 404"), "extensions-list-not-there"), (format!("{site}: the server answered 410"), "extensions-list-not-there"), (format!("{site}: the server answered 503"), "extensions-list-refused"), (format!("{site}: the server answered 302 without saying where"), "extensions-list-refused"), (format!("{site}: io: Connection refused"), "extensions-list-unreached")] {
            let said = list_why(&detail, site, false);
            assert_eq!(said, say(key, &host), "{detail}");
            assert!(!said.contains("404") && !said.contains("503") && !said.contains("io:"), "{said}");
        }
        assert_eq!(list_why("an older manifest (serial 3, 5 at least)", site, false), say("extensions-list-older", &[]));
        // Which list is read, when it is not Sioul's.
        assert_eq!(list_read_line(&address), say("extensions-list-read-file", &names));
        assert_eq!(list_read_line(&format!("file://{address}")), say("extensions-list-read-file", &names));
        assert_eq!(list_read_line(site), say("extensions-list-read-from", &[("address", site.to_string())]));
        let _ = std::fs::remove_dir_all(&folder);
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extensions-list-read-from", "extensions-list-read-file", "extensions-back", "extensions-back-done", "extensions-another", "extensions-another-address", "extensions-another-use", "extensions-another-set", "extensions-list-refused-address", "extensions-list-missing", "extensions-list-file-unread", "extensions-list-not-there", "extensions-list-refused", "extensions-list-unreached", "extensions-list-garbled"] {
                assert!(words.own(key).is_some_and(|l| !l.is_empty()), "{key} in {lang}");
            }
        }
    }

    /// « Back to Sioul's list » takes the address out of this device's
    /// settings, and Sioul's list is the one read, with nothing to trust;
    /// another address set (« Another list… », or by hand, or by an agent) is
    /// asked at the page's head before anything is read from it, then read
    /// once trusted.
    #[test]
    fn back_to_sioul_s_list_and_another_list_asked_first() {
        let file = std::env::temp_dir().join(format!("sioul-r7-list-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let set = || sioul_core::config::Config::load(&file).unwrap().extensions.manifest_address().to_string();
        let write = |typed: &str| sioul_core::settings::change(&file, LIST_KEY, None, &sioul_core::config::SettingValue::Text(typed.to_string()));
        let trial = "https://lists.example.org/trial/manifest.toml";
        write(trial).unwrap();
        assert_eq!(main_list(&set(), ""), (false, true), "set, not trusted: asked first");
        assert_eq!(store::read_manifest(&set(), "").unwrap_err(), origin::Refusal::NotTrusted.to_string(), "nothing read before the trust");
        assert_eq!(main_list(&set(), trial), (false, false), "trusted: read, and « List read » says which");
        write("").unwrap();
        assert_eq!(set(), sioul_core::config::EXTENSIONS_MANIFEST, "back: Sioul's list");
        assert_eq!(main_list(&set(), trial), (true, false), "Sioul's own: nothing to trust, nothing to go back from");
        assert!(write("http://lists.example.org/manifest.toml").is_err(), "refused before anything is written");
        assert_eq!(set(), sioul_core::config::EXTENSIONS_MANIFEST);
        let _ = std::fs::remove_file(&file);
    }

    /// « Back to Sioul's list » and « Another list… » are written by the
    /// settings' writer (`write_setting`), never on the window's thread, said
    /// with Undo, and the list read again from where it is set.
    #[test]
    fn the_list_s_address_is_written_by_the_settings_writer_with_undo() {
        let backend = include_str!("backend.rs");
        let written = backend.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(written.contains("(crate::extensions::LIST_KEY, config::SettingValue::Text(typed)) => crate::extensions::set_list(qt, shared, &typed),"), "on the settings' writer");
        let source = include_str!("extensions.rs");
        let set = source.split("pub(crate) fn set_list(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(set.contains("sioul_core::settings::change(") && set.contains("crate::mail::offer_back(") && set.contains("read_list(Some("), "{set}");
        let qml = include_str!("../qml/ExtensionsTab.qml");
        assert!(qml.contains("setSetting(\"extensions.manifest\", JSON.stringify(\"\"))") && qml.contains("setSetting(\"extensions.manifest\", JSON.stringify(anotherAddress.text.trim()))"), "the page asks the settings' writer");
    }

    /// A card says one short sentence by default (29 December 2026): the
    /// manifest's `summary` when the entry has one, in Sioul's language, else
    /// `about`'s first sentence, cut at a word with « … » past 140
    /// characters; the whole `about` is folded under it only when it says more.
    #[test]
    fn a_card_says_one_sentence_and_folds_the_rest() {
        let mut offer = manifest_of(&[("timetable", "a", &["api.example.org"], None)]).offers.remove(0);
        offer.about = sioul_core::extensions::manifest::Words { en: "Brings a pupil's timetable. Each lesson goes into a calendar of yours, e.g. the family's.".into(), fr: "Apporte l'emploi du temps d'un élève.\nChaque cours va dans un agenda à vous.".into() };
        assert_eq!(summary_of(&offer, false), "Brings a pupil's timetable.");
        assert_eq!(summary_of(&offer, true), "Apporte l'emploi du temps d'un élève.", "a line's end ends it too");
        offer.summary = sioul_core::extensions::manifest::Words { en: " A pupil's lessons, in your calendar. ".into(), fr: String::new() };
        assert_eq!(summary_of(&offer, false), "A pupil's lessons, in your calendar.", "the manifest's own wins");
        assert_eq!(summary_of(&offer, true), "A pupil's lessons, in your calendar.", "one language enough");
        assert_eq!(first_sentence("Lessons."), "Lessons.");
        assert_eq!(first_sentence("Version 1.2 of the lessons, no end"), "Version 1.2 of the lessons, no end", "a period inside a number ends nothing");
        let long = format!("{} end.", "word ".repeat(40));
        let cut = first_sentence(&long);
        assert!(cut.ends_with("word…") && cut.chars().count() <= SUMMARY_CHARS + 1, "{cut}");
        // One that says no more than its sentence has nothing folded.
        offer.summary = sioul_core::extensions::manifest::Words::default();
        offer.about = sioul_core::extensions::manifest::Words { en: "Lessons.".into(), fr: String::new() };
        assert_eq!(offer.about.said(false).trim(), summary_of(&offer, false));
        for lang in ["en", "fr"] {
            assert!(sioul_core::i18n::Translator::new(lang).own("extension-more-about").is_some_and(|l| !l.is_empty()), "{lang}");
        }
    }

    /// R5: a run whose thread panics is not left "running".
    #[test]
    fn a_run_that_panics_is_not_left_running() {
        let ran = std::thread::spawn(|| {
            let _running = start("r5-panics").expect("not running yet");
            assert!(start("r5-panics").is_none(), "never two at once");
            panic!("a run that panics");
        })
        .join();
        assert!(ran.is_err());
        assert!(!RUNNING.lock().unwrap().contains("r5-panics"));
        assert!(start("r5-panics").is_some(), "free again");
    }

    /// K1: Remove closes the sign-in page of the extension removed, and no other's.
    #[test]
    fn remove_closes_its_own_sign_in_page() {
        let (said, answer) = std::sync::mpsc::channel();
        *PAGE.lock().unwrap() = Some(Page { slot: 7, id: "other".into(), said, watch: "app://cb".into() });
        cancel_page("k1-removed");
        assert!(PAGE.lock().unwrap().is_some(), "another extension's page stays");
        cancel_page("other");
        assert_eq!(answer.recv().unwrap(), None, "its call is told cancelled");
        assert!(PAGE.lock().unwrap().is_none());
    }

    #[test]
    fn a_sign_in_page_gives_back_only_what_it_watched_for() {
        let page = |said| Some(Page { slot: 0, id: "t".into(), said, watch: "app://cb".into() });
        let (said, answer) = std::sync::mpsc::channel();
        *PAGE.lock().unwrap() = page(said);
        returned("https://elsewhere.example.org/?code=x");
        assert_eq!(answer.recv().unwrap(), None);
        // D3: what begins alike but names another host is not the address watched for.
        let (said, answer) = std::sync::mpsc::channel();
        *PAGE.lock().unwrap() = page(said);
        returned("app://cb.other.example/?code=x");
        assert_eq!(answer.recv().unwrap(), None);
        let (said, answer) = std::sync::mpsc::channel();
        *PAGE.lock().unwrap() = page(said);
        returned("app://cb?code=x");
        assert_eq!(answer.recv().unwrap().as_deref(), Some("app://cb?code=x"));
        returned("app://cb?code=again");
        assert!(PAGE.lock().unwrap().is_none(), "once");
    }

    /// Every credential kind has Sioul's own label in both languages; a web
    /// address reads "Web address" / « Adresse web », shown plain, and the
    /// form hands its value back under its own key.
    #[test]
    fn each_credential_kind_has_sioul_s_own_label_and_a_web_address_comes_back() {
        let kinds = [CredField::Email, CredField::Username, CredField::Password, CredField::Server, CredField::OneTimeCode, CredField::WebAddress];
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for kind in kinds {
                assert!(words.own(cred_label(kind)).is_some_and(|l| !l.is_empty()), "{kind:?} in {lang}");
            }
        }
        assert_eq!(sioul_core::i18n::Translator::new("en").own(cred_label(CredField::WebAddress)).as_deref(), Some("Web address"));
        assert_eq!(sioul_core::i18n::Translator::new("fr").own(cred_label(CredField::WebAddress)).as_deref(), Some("Adresse web"));
        assert!(!CredField::WebAddress.masked());
        let (said, answer) = std::sync::mpsc::channel();
        *CRED_FORM.lock().unwrap() = Some(CredForm { id: "feed".into(), fields: vec![CredField::Email, CredField::Password, CredField::WebAddress], said });
        credentials_entered("feed", r#"{"email":"alex@example.org","password":"p","web-address":"https://calendar.example.org/feed?key=k","extra":"dropped"}"#);
        assert_eq!(
            answer.recv().unwrap(),
            Some(vec![
                (CredField::Email, "alex@example.org".to_string()),
                (CredField::Password, "p".to_string()),
                (CredField::WebAddress, "https://calendar.example.org/feed?key=k".to_string()),
            ]),
            "only the fields asked, in their order"
        );
        assert!(CRED_FORM.lock().unwrap().is_none(), "once");
    }

    /// Two calendars of one name never read the same in the picker (26
    /// November 2026): each says how many events it holds, then, while two
    /// still read the same, its place; a name alone keeps its words.
    #[test]
    fn two_calendars_alike_are_told_apart_in_the_picker() {
        let root = std::env::temp_dir().join(format!("sioul-apart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = |name: &str, events: usize| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for i in 0..events {
                std::fs::write(dir.join(format!("{i}.ics")), "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
            }
            dir
        };
        let folders: BTreeMap<String, std::path::PathBuf> = [
            ("place:cloud/rdv", folder("rdv", 3)),
            ("place:cloud/rdv-2", folder("rdv-2", 1)),
            ("place:cloud/home", folder("home", 2)),
            ("place:other/twin", folder("twin", 1)),
            ("place:other/twin-2", folder("twin-2", 1)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let choice = |choice: &str, label: &str| json!({ "choice": choice, "label": label, "whose": "", "closed": false, "why": "" });
        let mut choices = vec![
            choice("new:cloud", "A new calendar on cloud.example.org"),
            choice("place:cloud/rdv", "Bookings · cloud.example.org"),
            choice("place:cloud/rdv-2", "Bookings · cloud.example.org"),
            choice("place:cloud/home", "Home · cloud.example.org"),
            choice("place:other/twin", "Twin · example.org"),
            choice("place:other/twin-2", "Twin · example.org"),
        ];
        apart(&mut choices, &folders);
        let labels: Vec<&str> = choices.iter().map(|c| c["label"].as_str().unwrap()).collect();
        let count = |n: usize| say("extension-calendar-count", &[("count", n.to_string())]);
        assert_eq!(labels[1], format!("Bookings · cloud.example.org · {}", count(3)));
        assert_eq!(labels[2], format!("Bookings · cloud.example.org · {}", count(1)));
        assert_eq!((labels[0], labels[3]), ("A new calendar on cloud.example.org", "Home · cloud.example.org"), "a name alone keeps its words");
        assert_eq!(labels[4], format!("Twin · example.org · {} · {}", count(1), say("extension-calendar-folder", &[("place", "other/twin".to_string())])));
        assert_eq!(labels.iter().collect::<BTreeSet<_>>().len(), labels.len(), "never two lines alike: {labels:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A field the manifest words (Planity's link: "iCal private link"
    /// and where Planity Pro shows it) shows its publisher's label and help,
    /// in the language asked; every other field, Sioul's own word and no help.
    #[test]
    fn a_field_the_manifest_words_shows_its_label_and_help() {
        use sioul_core::extensions::manifest::Words;
        let words: BTreeMap<String, FieldWords> = [(
            "web-address".to_string(),
            FieldWords {
                label: Words { en: "iCal private link".into(), fr: "Lien iCal privé".into() },
                help: Words { en: "In Planity Pro: the Admin tab, then « Paramètres Agenda ».".into(), fr: "Dans Planity Pro : l’onglet Admin, puis « Paramètres Agenda ».".into() },
            },
        )]
        .into();
        let fields = [CredField::Email, CredField::Password, CredField::WebAddress];
        for french in [false, true] {
            let shown = form_fields(&fields, &words, french);
            let link = &shown[2];
            assert_eq!(link["label"], if french { "Lien iCal privé" } else { "iCal private link" });
            assert!(link["help"].as_str().unwrap().contains("« Paramètres Agenda »"), "{link}");
            assert_eq!(link["masked"], false);
            assert_eq!(shown[0]["label"], say(cred_label(CredField::Email), &[]), "a field it does not word: Sioul's word");
            assert_eq!((shown[0]["help"].as_str(), shown[1]["help"].as_str()), (Some(""), Some("")));
            assert_eq!(shown[1]["masked"], true);
        }
        // None given: Sioul's words, as before.
        let bare = form_fields(&fields, &BTreeMap::new(), false);
        assert_eq!(bare[2]["label"], say(cred_label(CredField::WebAddress), &[]));
    }

    /// An extension's agenda line says whose its calendar is, in words, with
    /// no control (24 November 2026): yours, a person's by name, a role's
    /// without one, shared; another person's adds that its events tell the
    /// person nothing, and offers no busy choice (`busy_offered`).
    #[test]
    fn an_agenda_line_says_whose_its_calendar_is() {
        use sioul_core::agendas::{Agenda, Said};
        let collection = sioul_core::vdir::Collection { kind: sioul_core::vdir::Kind::Calendars, account: "cloud".into(), id: "lessons".into(), dir: std::path::PathBuf::from("/nowhere/cloud/lessons"), name: "Lessons".into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let config = sioul_core::config::Config::default();
        let of = |whose: &str, name: &str| Agenda::of(&collection, &Said { whose: Some(whose.into()), name: (!name.is_empty()).then(|| name.to_string()), ..Said::default() }, &config, false, &|| true);
        let calendar = || ("calendar", "Lessons".to_string());
        assert_eq!(whose_line(&of("yours", ""), "Lessons"), say("extension-agenda-whose", &[calendar(), ("whose", "yours".into())]));
        assert_eq!(whose_line(&of("shared", "Club"), "Lessons"), say("extension-agenda-whose", &[calendar(), ("whose", "shared".into())]));
        assert_eq!(whose_line(&of("child", "Tom"), "Lessons"), say("extension-agenda-whose-person", &[calendar(), ("person", "Tom".into())]));
        let partner = whose_line(&of("partner", "Sam"), "Lessons");
        assert_eq!(partner, format!("{} {}", say("extension-agenda-whose-person", &[calendar(), ("person", "Sam".into())]), say("extension-agenda-theirs", &[])));
        assert!(partner.contains("Sam") && partner.contains("Lessons"), "{partner}");
        assert!(whose_line(&of("parent", ""), "Lessons").starts_with(&say("extension-agenda-whose", &[calendar(), ("whose", "parent".into())])));
        // The busy mark (review of 3346ff96, 3): another person's agenda is free unless said, and no
        // choice is offered for it; the person's own keeps the extension's suggestion.
        let marked = |whose: &str| -> sioul_core::config::Config { toml::from_str(&format!("[agenda.calendars.\"cloud/lessons\"]\nwhose = \"{whose}\"\n")).unwrap() };
        assert!(!busy_offered(&collection, &marked("partner")) && !busy_offered(&collection, &marked("someone")) && busy_offered(&collection, &marked("yours")) && busy_offered(&collection, &marked("shared")));
        assert_eq!((busy_default(&collection, &marked("partner"), true), busy_default(&collection, &marked("yours"), true), busy_default(&collection, &marked("yours"), false)), (false, true, false));
        // Whose changed on a device that does not run the extension (second review, 1): nothing to take
        // out from here, its lessons left; one that runs it, signed in, rewrites them.
        let calendars: BTreeMap<String, String> = [("school/lessons".to_string(), "cloud/lessons".to_string()), ("school/other".to_string(), "cloud/elsewhere".to_string())].into();
        let (rewritten, left) = split_rewritable(&calendars, "cloud/lessons", &State::default());
        assert!(rewritten.is_empty(), "not installed here: nothing taken out");
        assert_eq!(left, [("school".to_string(), "lessons".to_string())]);
        let offer = sioul_core::extensions::manifest::parse(&format!(
            "format = 1\nserial = 1\n[[extension]]\nid = \"school\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"S\", fr = \"S\" }}\nabout = {{ en = \"S\", fr = \"S\" }}\nbrings = [\"agenda\"]\nhosts = [\"api.example.org\"]\nsign_in = \"app://cb\"\nfile = \"s.wasm\"\nsha256 = \"{}\"\n",
            "0".repeat(64)
        ))
        .unwrap()
        .offers
        .remove(0);
        let mut here = State { extensions: vec![Installed::new(offer)], ..State::default() };
        assert!(split_rewritable(&calendars, "cloud/lessons", &here).0.is_empty(), "installed but not signed in: nothing taken out");
        here.extensions[0].signed_in = true;
        assert_eq!(split_rewritable(&calendars, "cloud/lessons", &here), (vec![("school".to_string(), "lessons".to_string())], Vec::new()));
        here.extensions[0].enabled = false;
        assert!(split_rewritable(&calendars, "cloud/lessons", &here).0.is_empty(), "disabled: nothing taken out");
        let chosen: sioul_core::config::Config = toml::from_str("[agenda.calendars.\"cloud/lessons\"]\nwhose = \"partner\"\n[extensions.busy]\n\"school/lessons\" = true\n").unwrap();
        assert!(chosen.extensions.busy_for("school", "lessons", busy_default(&collection, &chosen, false)), "a choice the person made is honoured");
        for lang in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(lang);
            for key in ["extension-agenda-whose", "extension-agenda-whose-person", "extension-agenda-theirs", "event-remind-usual-free", "reminders-update-theirs", "reminders-update-server", "reminders-update-free"] {
                assert!(words.own(key).is_some(), "{lang}: {key}");
            }
        }
    }

    /// The move's token, kept by Sioul's own GitHub connector, is handed again
    /// at a Sign in… after an Enable whose sign-in did not end well, never
    /// after GitHub refused it, and only to GitHub's extension.
    /// Enable gives the move's lists before it records the extension enabled:
    /// a Sioul quit between the two leaves the lists given and the extension
    /// not enabled, so that the Porch still invites and the next Enable goes
    /// on, rather than an extension enabled with no list, whose refreshes
    /// wrote nothing and whose move never ended (the GitHub review of 3
    /// December 2026, M4). The lists chosen then stand; nothing is given when
    /// the connector was not on, or this device holds no list of it.
    #[test]
    fn a_move_cut_before_the_extension_is_enabled_has_its_lists_given_already() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("move-order-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n[github]\nenabled = true\nmentioned = true\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let order = std::cell::RefCell::new(Vec::new());
        let (recorded, handed) = enabled_after_move(
            true,
            || {
                order.borrow_mut().push("lists");
                assert_eq!(give_move_lists("local/github"), 3, "assigned, reviews and mentioned: the connector's switches");
                Some("kept".to_string())
            },
            || {
                order.borrow_mut().push("enabled");
                Err("Sioul quit".to_string())
            },
        );
        assert_eq!(*order.borrow(), ["lists", "enabled"]);
        assert!(recorded.is_err());
        assert_eq!(handed.as_deref(), Some("kept"), "the token goes on to the sign-in once enabled");
        let chosen = chosen_lists(sioul_core::github::EXTENSION).unwrap();
        assert_eq!(chosen.into_iter().collect::<Vec<_>>(), [("assigned".to_string(), "local/github".to_string()), ("mentioned".to_string(), "local/github".to_string()), ("reviews".to_string(), "local/github".to_string())]);
        // The next Enable: the lists chosen stand.
        assert_eq!(give_move_lists("local/other"), 0);
        assert_eq!(chosen_lists(sioul_core::github::EXTENSION).unwrap().get("assigned").map(String::as_str), Some("local/github"));
        // No move: nothing read, nothing given; a device without the connector's list gives none.
        let (recorded, handed) = enabled_after_move(false, || panic!("no move: the lists are not touched"), || Ok(()));
        assert_eq!((recorded, handed), (Ok(()), None));
        std::fs::write(&config, "language = \"en\"\n[github]\nenabled = true\n").unwrap();
        assert_eq!(give_move_lists(""), 0);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The page's choices run off the asking thread (the window's, in the
    /// window), one after the other in the order asked, on one thread, a
    /// choice that panics leaving the next free; asking returns at once (the
    /// GitHub review of 3 December 2026, M3).
    #[test]
    fn the_page_s_choices_run_off_the_window_s_thread_one_after_the_other() {
        use std::sync::mpsc;
        let choices = Choices::default();
        let here = std::thread::current().id();
        let (said, heard) = mpsc::channel::<(u32, std::thread::ThreadId)>();
        let (release, held) = mpsc::channel::<()>();
        // The first holds the line until released: the others wait behind it, never beside it.
        let first = said.clone();
        choices.ask(move || {
            held.recv().unwrap();
            first.send((1, std::thread::current().id())).unwrap();
        });
        for n in 2..=5u32 {
            let said = said.clone();
            choices.ask(move || {
                if n == 3 {
                    panic!("a choice on bad data");
                }
                said.send((n, std::thread::current().id())).unwrap();
            });
        }
        assert!(heard.try_recv().is_err(), "asking waited for no choice");
        release.send(()).unwrap();
        let got: Vec<(u32, std::thread::ThreadId)> = (0..4).map(|_| heard.recv_timeout(std::time::Duration::from_secs(60)).unwrap()).collect();
        assert_eq!(got.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [1, 2, 4, 5], "in the order asked; the one that panicked left the rest free");
        assert!(got.iter().all(|(_, thread)| *thread != here), "never on the asking thread");
        assert!(got.windows(2).all(|pair| pair[0].1 == pair[1].1), "one thread for them all");
        // Once the line is empty, a later choice starts it again.
        let later = said.clone();
        choices.ask(move || later.send((6, std::thread::current().id())).unwrap());
        assert_eq!(heard.recv_timeout(std::time::Duration::from_secs(60)).unwrap().0, 6);
    }

    #[test]
    fn the_connector_s_token_is_handed_again_unless_github_refused_it() {
        assert!(may_hand_kept(None), "Sioul quit during the sign-in: no problem noted");
        assert!(may_hand_kept(Some("unreachable")), "offline at Enable");
        assert!(may_hand_kept(Some("stopped-time")), "GitHub too slow");
        assert!(!may_hand_kept(Some("sign-in")), "refused: the form asks a new one");
        let other = sioul_core::extensions::manifest::parse(&format!(
            "format = 1\nserial = 1\n[[extension]]\nid = \"t\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"T\", fr = \"T\" }}\nabout = {{ en = \"T\", fr = \"T\" }}\nbrings = [\"tasks\"]\nhosts = [\"api.example.org\"]\ncredentials = [\"token\"]\nfile = \"t.wasm\"\nsha256 = \"{}\"\n",
            "0".repeat(64)
        ))
        .unwrap()
        .offers
        .remove(0);
        assert_eq!(kept_connector_token(&Installed::new(other)), None, "another extension never gets it, nor reads the keyring for it");
    }

    /// A mail from a sender that wakes an extension (GitHub's notifications)
    /// refreshes it at most once a quarter of an hour: at once when its last
    /// run is that old, else once it is, one waking waiting at most.
    #[test]
    fn a_mail_wakes_an_extension_at_most_every_fifteen_minutes() {
        let now = 1_000_000;
        assert_eq!(WOKEN_EVERY, 15 * 60);
        assert_eq!(wake_at(now - 3600, 0, 0, now), Some(now), "an hour since its last run: at once");
        assert_eq!(wake_at(now - 60, 0, 0, now), Some(now - 60 + WOKEN_EVERY), "a minute since: once fifteen are over");
        assert_eq!(wake_at(0, now - 120, 0, now), Some(now - 120 + WOKEN_EVERY), "a run begun in this process counts");
        assert_eq!(wake_at(now - 3600, 0, now + 300, now), None, "a waking waits already: no second one");
        assert_eq!(wake_at(now - 3600, 0, now - 300, now), Some(now - 300 + WOKEN_EVERY), "woken five minutes ago: ten more");
        // A burst of mail: each one after the first finds the waking set and adds none.
        let first = wake_at(now - 60, 0, 0, now).unwrap();
        for later in 1..20 {
            assert_eq!(wake_at(now - 60, 0, first, now + later), None);
        }
        assert!(wake_at(now - 60, 0, first, first).is_some_and(|at| at - first >= WOKEN_EVERY), "the next one, fifteen minutes after that waking");
    }
}
