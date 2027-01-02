// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The mail client behind the window: folders and their messages, what you do
//! to them, drafts and sending.
//!
//! Moving, archiving, deleting, junking, sending and discarding a draft wait
//! ten seconds with "Undo" before anything reaches the server or the disk;
//! meanwhile the message or the draft is hidden from the lists
//! (docs/client.md, "Calm first", rules 3 and 4). Reading and flagging happen
//! at once and show at once: undoing them is doing them again.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, config_path, json, load_config, say, set_status, show, tell, tr};
use cxx_qt_lib::QString;
use sioul_core::card::Card;
use sioul_core::compose::{self, Draft, DraftKind, OriginalGoes};
use sioul_core::config::{Account, Config};
use sioul_core::folders::{Folder, Role};
use sioul_core::mailsign::Block;
use sioul_core::mailsearch::ServerRef;
use sioul_core::{maildir, unsubscribe, view};
use sioul_sync::mailbox::{self, Action};
use sioul_sync::{SyncError, secret};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Seconds to change your mind (docs/client.md, rules 3 and 4).
const UNDO_SECONDS: u64 = 10;

/// The folder the mail page shows.
#[derive(Clone, Default)]
pub(crate) struct OpenFolder {
    pub account: String,
    pub folder: String,
    /// How many rows the list holds or wants: a page, then one more each time its end shows.
    pub rows: usize,
    pub query: String,
}

/// What waits for its ten seconds.
enum Work {
    Act { account: Account, file: PathBuf, action: Action },
    /// Into a folder of another account: copied there, then taken off here.
    Across { from: Account, file: PathBuf, to: Account, folder: String },
    /// Several messages of one account, kept here or seen on its server only
    /// (a search's), in one connection: moves, archiving, the trash.
    Batch { account: Account, files: Vec<PathBuf>, remote: Vec<ServerRef>, action: Action },
    /// A message seen on its server only, into a folder of another account.
    AcrossRemote { from: Account, place: ServerRef, to: Account, folder: String },
    /// Several messages at once, under one "Undo".
    Many(Vec<Work>),
    Send { draft: String },
    /// A message built at Send, signed with your security key: sent as built
    /// once its ten seconds are gone; "Undo" throws the signed copy away.
    SendSigned { draft: String, account: Account, outgoing: compose::Outgoing },
    Discard { draft: String },
    /// A contact or an event deleted here; the account's sync deletes it there.
    /// An event through the one rule when its ten seconds end (`vdir::remove_item`):
    /// one become a meeting with others meanwhile is not taken out.
    Remove { account: String, file: PathBuf },
    /// An invitation's event its organizer cancelled, taken out as your answer
    /// to it (`pim::answer`, the one path that writes a meeting with others):
    /// from a calendar that can be written only.
    RemoveCancelled { account: String, file: PathBuf, cancel: String },
    /// One occurrence of a repeating event left out (EXDATE).
    Skip { account: String, file: PathBuf, start: i64 },
    /// The day closed, already in effect: "Undo" puts the time back as it was.
    /// `previous` as before the act, `after` as the act left it: only what it changed is put back.
    Rest { previous: sioul_core::quiet::Overrides, after: sioul_core::quiet::Overrides },
    /// A note in the vault's trash already: "Undo" puts it back.
    Untrash { trashed: String, path: String },
    /// A change in effect already (a meal, an event or a step moved by a
    /// drag): "Undo" runs `back`, which puts back what was there and says
    /// what went wrong, else "".
    Back { back: Box<dyn Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync> },
    /// Leaving a list, in one click or by a message from `account`; the message stays where it is.
    /// `by_spam`: it came with your Spam (`leave_after_spam`), so your Not spam takes it back too.
    Unsubscribe { list: unsubscribe::List, sender: String, account: String, way: unsubscribe::Way, by_spam: bool },
    /// The lists of the mail you called spam (`leave`), by their keys, one after the other, under one "Undo".
    LeaveLists { keys: Vec<String> },
    /// Your mail filters run on the inboxes, as you asked after their preview:
    /// each account's messages in one connection (`filters::perform`).
    Filters { planned: Vec<(Account, Vec<sioul_sync::filters::Job>)> },
    /// What a side card's removal leaves to do once its ten seconds end, unless "Undo" came
    /// first (the owner's decision of 25 December 2026: nothing that reaches beyond the thing's
    /// own record goes before Undo's time is over): a phone's sign-in forgotten, a bookmark's
    /// files removed. `act` says what it did, or none. `hides`: the thing's address, left out
    /// of its list while it waits ("" for none: `hidden_later`).
    Later { hides: String, act: Box<dyn Fn(&Shared) -> Option<String> + Send + Sync> },
}

pub(crate) struct Pending {
    work: Work,
    /// "Moved to the trash.", shown with "Undo".
    line: String,
    /// Taken once, by whoever comes first: its timer, "Undo", or the window closing.
    taken: AtomicBool,
    /// The thread that offered it: a make's own offers are told apart from
    /// another act's by it (`fold_backs`, review 9 R9-2).
    by: std::thread::ThreadId,
}

/// What the mail page shows, computed off Qt's thread.
pub(crate) struct MailViews {
    pub accounts: String,
    pub folder: String,
    /// The mailbox's pages, when Mail shows it (`mailbox_pages`); none otherwise (left as it was).
    pub mailbox: Option<MailboxPages>,
    pub drafts: String,
}

/// The mailbox's chip and filter as chosen on this device (the agenda's view
/// is kept so): `$XDG_STATE_HOME/sioul/mailbox-view.toml`. Never shared: each
/// device keeps its own; an older Sioul reads the chip and leaves the rest.
#[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Clone, Debug)]
struct MailboxView {
    #[serde(default)]
    chip: sioul_core::mailbox::Chip,
    /// An older Sioul's "one address alone": still written, empty, never read.
    #[serde(default)]
    account: String,
    /// The addresses switched off in the filter, by id; every other is on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    off: Vec<String>,
    /// The areas you ticked, while they hold (`areafilter::AreaFilter`).
    #[serde(default, skip_serializing_if = "is_as_the_hours_say")]
    areas: sioul_core::areafilter::AreaFilter,
    /// The one topic an older Sioul kept here, by id: read with `topics`, never written again.
    #[serde(default, skip_serializing)]
    topic: String,
    /// The topics shown (TopicFilter.qml), by id: a message in any one of them; none for all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    topics: Vec<String>,
    /// Each list's "By conversation" switch, by list: "mailbox" (every
    /// address), "folder" (a folder of one address), "search" (9 December
    /// 2026). A list never switched: the mailbox and the search flat, a
    /// folder as Mail's older shared setting says (`config.mail.threads`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    threads: BTreeMap<String, bool>,
}

fn is_as_the_hours_say(filter: &sioul_core::areafilter::AreaFilter) -> bool {
    *filter == sioul_core::areafilter::AreaFilter::default()
}

fn mailbox_view_path() -> PathBuf {
    sioul_core::config::state_dir().join("mailbox-view.toml")
}

/// The chip last chosen, as JSON {chip, …}.
pub(crate) fn mailbox_view() -> String {
    // A folder never switched here: as Mail's older shared setting says.
    let mut view = kept_view(&mailbox_view_path());
    view.take_old_topic();
    view.threads.entry("folder".to_string()).or_insert_with(|| load_config().mail.threads);
    json(&view)
}

#[cfg(test)]
fn mailbox_view_in(path: &Path) -> String {
    let mut view = kept_view(path);
    view.take_old_topic();
    json(&view)
}

impl MailboxView {
    /// The one topic of an older Sioul's view moved into `topics`.
    fn take_old_topic(&mut self) {
        let old = std::mem::take(&mut self.topic);
        if !old.is_empty() && !self.topics.contains(&old) {
            self.topics.insert(0, old);
        }
    }
}

/// What this device keeps of the mailbox's view; nothing kept, or unreadable: the defaults.
fn kept_view(path: &Path) -> MailboxView {
    crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

/// The view written back, only when it changed.
fn write_view(path: &Path, view: &MailboxView) {
    if kept_view(path) != *view
        && let Ok(text) = toml::to_string(view)
    {
        // Its folder made first: on a new device nothing else may have made it yet.
        if let Some(dir) = path.parent() {
            let _ = crate::files::create_dir_all(dir);
        }
        let _ = sioul_core::filelock::replace(path, text.as_bytes());
    }
}

/// The chip asked, kept for the next time (written when it changes); the filter's own choices kept as they are.
pub(crate) fn keep_mailbox_view(ask: &sioul_core::mailbox::Ask) {
    keep_mailbox_view_in(&mailbox_view_path(), ask);
}

fn keep_mailbox_view_in(path: &Path, ask: &sioul_core::mailbox::Ask) {
    let view = MailboxView { chip: ask.chip, account: ask.account.clone(), topic: String::new(), topics: ask.topics_asked(), ..kept_view(path) };
    write_view(path, &view);
}

/// Mail's filter at `mode`, `now` in Unix seconds (docs/areas.md, "A page's
/// filter by area"): what the mailbox shows (the areas ticked, as the hours
/// say unless you ticked others; the addresses switched off), and what the
/// filter's button says.
pub(crate) fn mailbox_filter(mode: &sioul_core::quiet::Mode, now: i64) -> (sioul_core::mailbox::Filter, sioul_core::areafilter::Shown) {
    mailbox_filter_in(&mailbox_view_path(), mode, now)
}

/// What Mail's list shows when you ticked nothing (docs/areas.md, "A full
/// list never follows the hours"): every area, at any hour, the night
/// included; the hours' areas only once "Selon vos heures" is ticked in
/// Domaine (`viewdisplay`, `hours`), read beside the list's own file. What
/// reaches you (the Porch, notifications) keeps `mailbox::hours_say`.
fn list_says(path: &Path, mode: &sioul_core::quiet::Mode) -> sioul_core::areas::Area {
    let display = path.with_file_name("view-display.toml");
    if sioul_core::viewdisplay::of(&display, "mail").hours { sioul_core::mailbox::hours_say(mode) } else { sioul_core::areas::Area::ALL }
}

fn mailbox_filter_in(path: &Path, mode: &sioul_core::quiet::Mode, now: i64) -> (sioul_core::mailbox::Filter, sioul_core::areafilter::Shown) {
    let kept = kept_view(path);
    let said = list_says(path, mode);
    let shown = sioul_core::areafilter::shown(&kept.areas, said, now, tr()).on(tr(), mode);
    (sioul_core::mailbox::Filter { areas: kept.areas.shown(said, now), off: kept.off }, shown)
}

/// The areas you ticked in Mail's filter ("work+leisure", "" for none), at
/// `mode`: kept until the hours change, or a day at most.
pub(crate) fn tick_mailbox_areas(areas: &str, mode: &sioul_core::quiet::Mode, now: i64) {
    tick_mailbox_areas_in(&mailbox_view_path(), areas, mode, now);
}

fn tick_mailbox_areas_in(path: &Path, areas: &str, mode: &sioul_core::quiet::Mode, now: i64) {
    let mut view = kept_view(path);
    let ticked = sioul_core::areas::Area::parse(areas).unwrap_or_default();
    let said = list_says(path, mode);
    if said == sioul_core::areas::Area::ALL {
        // Held until you change them: a full list never follows the hours by itself.
        view.areas.hold(ticked, said);
    } else {
        view.areas.tick(ticked, said, mode.until.as_ref().map(|z| z.timestamp().as_second()), now);
    }
    write_view(path, &view);
}

/// "As the hours say": your ticks in Mail's filter forgotten.
pub(crate) fn mailbox_areas_as_hours() {
    let path = mailbox_view_path();
    let mut view = kept_view(&path);
    view.areas.as_hours();
    write_view(&path, &view);
}

/// A list's "By conversation" switch, as this device keeps it; none when never switched.
pub(crate) fn mail_threads(list: &str) -> Option<bool> {
    kept_view(&mailbox_view_path()).threads.get(list).copied()
}

/// A list's "By conversation" switch turned, kept on this device.
pub(crate) fn switch_mail_threads(list: &str, on: bool) {
    switch_mail_threads_in(&mailbox_view_path(), list, on);
}

fn switch_mail_threads_in(path: &Path, list: &str, on: bool) {
    if !matches!(list, "mailbox" | "folder" | "search") {
        return;
    }
    let mut view = kept_view(path);
    view.threads.insert(list.to_string(), on);
    write_view(path, &view);
}

/// An address switched on or off in Mail's filter.
pub(crate) fn switch_mailbox_address(id: &str, on: bool) {
    switch_mailbox_address_in(&mailbox_view_path(), id, on);
}

fn switch_mailbox_address_in(path: &Path, id: &str, on: bool) {
    let mut view = kept_view(path);
    view.off.retain(|a| a != id);
    if !on && !id.is_empty() {
        view.off.push(id.to_string());
    }
    write_view(path, &view);
}

/// Your ticks in Mail's filter forgotten once they no longer hold (the
/// window's minute), so that a later time saying the same never brings them
/// back; whether they were.
pub(crate) fn settle_mailbox_areas(mode: &sioul_core::quiet::Mode, now: i64) -> bool {
    settle_mailbox_areas_in(&mailbox_view_path(), mode, now)
}

fn settle_mailbox_areas_in(path: &Path, mode: &sioul_core::quiet::Mode, now: i64) -> bool {
    let path = path.to_path_buf();
    let mut view = kept_view(&path);
    let settled = view.areas.settle(list_says(&path, mode), now);
    if settled {
        write_view(&path, &view);
    }
    settled
}

/// The mailbox as the window takes it (§6): pages of `mailbox::PAGE` rows,
/// each its own JSON (`page_texts`), and whether messages still wait to be
/// read into their folders' indexes (another look then, while it shows).
pub(crate) struct MailboxPages {
    pub texts: Vec<String>,
    pub indexing: bool,
    /// How long it took to make (`sioul-perf`).
    pub made: Duration,
    /// The topics asked that are no longer yours, by id, dropped (`topic_still_there`).
    pub topics_dropped: Vec<String>,
}

/// The mailbox as `ask` asks it (`mailbox::page`), through this device's
/// filter (`mailbox_filter`): the addresses that sync, ranked as Mail's
/// column ranks them, their colours, the world read once, what you said
/// waiting for its Undo (`waiting`) as said; cut into the pages the window takes.
pub(crate) fn mailbox_pages(config: &Config, ask: &sioul_core::mailbox::Ask, hidden: &BTreeSet<PathBuf>, waiting: &BTreeMap<PathBuf, sioul_core::spam::labels::Label>, shared: &Shared) -> MailboxPages {
    let started = std::time::Instant::now();
    let now = sioul_core::zone::now();
    let mode = crate::hours::mode_at(&shared.hours, &now);
    let (filter, shown) = mailbox_filter(&mode, now.timestamp().as_second());
    // A topic kept that is no longer one of yours (removed here, on another device, by an
    // agent): never applied, forgotten where it was kept, and said once (0c, 13 December
    // 2026): the list showed nothing while the filter said "All topics".
    // Several topics ticked: a message in any one of them; each gone dropped alone.
    let asked = ask.topics_asked();
    let topics_dropped: Vec<String> = asked.iter().filter(|t| !topic_still_there(config, t)).map(|t| forget_topic(shared, t)).collect();
    let topics: Vec<String> = asked.into_iter().filter(|t| !topics_dropped.contains(t)).collect();
    // No horizon in the window's list: everything kept, read back as far as the rows asked for need.
    let ask = sioul_core::mailbox::Ask { filter: Some(filter), windows: 0, topic: String::new(), topics, ..ask.clone() };
    let mut parts = Parts::new();
    let mut page = mailbox_page(&shared.hours, config, &ask, hidden, waiting, &mode, &now, &mut parts);
    // Each row's picture; asked of the web only for mail neither spam, forged nor hostile.
    let faces = crate::faces::faces(shared);
    for row in &mut page.rows {
        let asks = crate::faces::asks(&row.spam, row.trust_level, row.hostile, row.role);
        row.face = crate::faces::row_picture(shared, &faces, &row.address, asks, &row.key, row.trust_level, row.borrowed);
    }
    parts.mark("pictures");
    let hidden = hidden_parts(config, &ask);
    let texts = page_texts(&page, &ask, &shown, &hidden, &topics_dropped);
    parts.mark("texts");
    if crate::timed() || parts.total() >= FELT {
        eprintln!("sioul-perf: mailbox: {} rows; {}", page.rows.len(), parts.said());
    }
    MailboxPages { texts, indexing: page.indexing, made: started.elapsed(), topics_dropped }
}

/// Whether `topic` (an id; "" for every topic) is still one of yours.
pub(crate) fn topic_still_there(config: &Config, topic: &str) -> bool {
    topic.is_empty() || config.topics.iter().any(|t| t.id == topic)
}

/// A topic gone, forgotten where the mailbox keeps it: the view kept on this
/// device and the ask of the list open; its id, for the page to drop it and say so.
fn forget_topic(shared: &Shared, topic: &str) -> String {
    forget_topic_in(&mailbox_view_path(), topic);
    if let Ok(mut open) = shared.open_mailbox.lock()
        && let Some(ask) = open.as_mut()
    {
        if ask.topic == topic {
            ask.topic.clear();
        }
        ask.topics.retain(|t| t != topic);
    }
    topic.to_string()
}

/// `forget_topic` in the view kept at `path`: its topic, when it is `topic`, forgotten.
fn forget_topic_in(path: &Path, topic: &str) {
    let mut view = kept_view(path);
    view.take_old_topic();
    if view.topics.iter().any(|t| t == topic) {
        view.topics.retain(|t| t != topic);
        write_view(path, &view);
    }
}

fn mailbox_page(hours: &crate::hours::Hours, config: &Config, ask: &sioul_core::mailbox::Ask, hidden: &BTreeSet<PathBuf>, waiting: &BTreeMap<PathBuf, sioul_core::spam::labels::Label>, mode: &sioul_core::quiet::Mode, now: &jiff::Zoned, parts: &mut Parts) -> sioul_core::mailbox::Page {
    let addresses = sioul_core::mailbox::addresses(config, mode, now, tr(), mailbox::folders);
    parts.mark("addresses");
    let mut world = sioul_core::mailbox::World::load(config, crate::hours::attention_at(hours, mode, now));
    world.waiting = waiting.clone();
    parts.mark("what decides");
    let page = sioul_core::mailbox::page(&addresses, &world, ask, hidden, tr(), now.timestamp().as_second(), &sioul_core::zone::current(), sioul_core::mailbox::STEP_FILL);
    parts.mark("rows");
    page
}

/// A mailbox row as it crosses to the window: its keys relative to the
/// page's `prefix`, the words it shows, and only the marks it has (a false
/// flag, an empty word, a single key left out; the window fills them back).
#[derive(serde::Serialize)]
struct RowOut<'a> {
    key: &'a str,
    /// Each address's copy when several, joined by a line end.
    #[serde(skip_serializing_if = "String::is_empty")]
    keys: String,
    uri: &'a str,
    account: &'a str,
    folder: &'a str,
    role: Role,
    who: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    address: &'a str,
    subject: &'a str,
    day: &'a str,
    time: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unread: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    read: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    flagged: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    answered: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    attachments: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hostile: bool,
    trust_level: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    trust: &'a str,
    /// What each check said, one per line: the shield's tip.
    #[serde(skip_serializing_if = "str::is_empty")]
    checks: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    spam: &'a str,
    /// Flagged probably not spam where it lies: its word (`mailbox::Row::flag`).
    #[serde(skip_serializing_if = "str::is_empty")]
    flag: &'a str,
    /// Its addresses, by their place in the page's `addresses`: "0,1".
    #[serde(skip_serializing_if = "String::is_empty")]
    marks: String,
    /// Its topic, its id, why, from what (`mailbox::Row::topic`): none for most rows.
    #[serde(skip_serializing_if = "str::is_empty")]
    topic: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    topic_id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    topic_why: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    topic_from: &'a str,
    /// By conversation (`mailbox::Row::thread`): its conversation's key, the
    /// head's size, and whether it sits folded under the head.
    #[serde(skip_serializing_if = "str::is_empty")]
    thread: &'a str,
    #[serde(skip_serializing_if = "is_one")]
    size: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    member: bool,
    /// Its picture (`faces`), as a file URL; none for its initials.
    #[serde(skip_serializing_if = "str::is_empty")]
    face: &'a str,
    /// Sent and not delivered: the delivery report's address, which its mark opens.
    #[serde(skip_serializing_if = "str::is_empty")]
    undelivered: &'a str,
    /// Usurped or spam (`mailbox::Row::standing`): its sign, or its struck name or subject; legitimate left out.
    #[serde(skip_serializing_if = "is_legitimate")]
    standing: &'a str,
    /// How far its origin is proven, for who's tooltip (`trust::Origin`).
    #[serde(skip_serializing_if = "str::is_empty")]
    origin: &'a str,
    /// The domain whose check failed on arrival: « Non confirmé » in who's tooltip.
    #[serde(skip_serializing_if = "str::is_empty")]
    unconfirmed: &'a str,
    /// It can wait: muted, never a dot.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    waits: bool,
    /// What it asks of you, as the rules marked it: "answer", "check", "use".
    #[serde(skip_serializing_if = "str::is_empty")]
    asks: &'a str,
}

fn is_legitimate(standing: &&str) -> bool {
    standing.is_empty() || *standing == "legitimate"
}

fn is_one(n: &usize) -> bool {
    *n <= 1
}

/// One page of the mailbox as it crosses: its rows from `start`, whether
/// more follow, and what the list's head shows: the filter (`filter`) and
/// each address's mark, switched on or off.
#[derive(serde::Serialize)]
struct PageOut<'a> {
    start: usize,
    rows: Vec<RowOut<'a>>,
    more: bool,
    sentence: &'a str,
    resting: &'a [sioul_core::mailbox::Resting],
    /// What the list does not show now, each with what brings it back (`hidden_parts`).
    hidden: &'a [Hidden],
    addresses: &'a [AddressOut<'a>],
    filter: &'a sioul_core::areafilter::Shown,
    chip: sioul_core::mailbox::Chip,
    account: &'a str,
    prefix: &'a str,
    /// The topics the list was asked for that are no longer yours, by id:
    /// the page drops them from its filter.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    topics_dropped: &'a [String],
}

/// One thing the mailbox does not show now, said at the head of its list,
/// with what brings it back: `act` `"tick:<area>"` (that area ticked too),
/// `"on:<account>"` (that address switched on).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Hidden {
    pub text: String,
    pub act: String,
    pub button: String,
}

/// What the mailbox hides now, in the list's own words: an address
/// switched off in this list (a view: its mail stays in its inbox), a
/// view's switch of this list alone. Never an area (8 November 2026): the
/// filter's button says already what it ticks, and ticking another is its
/// own act; never older mail: the list has no horizon.
pub(crate) fn hidden_parts(config: &Config, ask: &sioul_core::mailbox::Ask) -> Vec<Hidden> {
    let mut out = Vec::new();
    let syncing: Vec<&Account> = config.accounts.iter().filter(|a| a.syncs()).collect();
    let off: &[String] = ask.filter.as_ref().map_or(&[], |f| f.off.as_slice());
    for account in syncing.iter().filter(|a| off.contains(&a.id)) {
        let address = account.address.clone().unwrap_or_else(|| account.id.clone());
        out.push(Hidden { text: say("mailbox-hidden-off", &[("address", address)]), act: format!("on:{}", account.id), button: tr().text("mailbox-hidden-switch-on", None) });
    }
    out
}

/// An address's mark as the filter shows it: switched on or off.
#[derive(serde::Serialize)]
struct AddressOut<'a> {
    #[serde(flatten)]
    mark: &'a sioul_core::mailbox::Mark,
    on: bool,
}

/// The folder every key of the page lies under, its separator kept: what
/// each key leaves out as it crosses.
fn key_prefix(keys: &[&str]) -> String {
    let Some(first) = keys.first() else { return String::new() };
    let mut end = first.len();
    for key in &keys[1..] {
        end = end.min(first.bytes().zip(key.bytes()).take_while(|(a, b)| a == b).count());
    }
    first[..end].rfind(['/', '\\']).map_or_else(String::new, |at| first[..=at].to_string())
}

/// The page's rows cut into the pages the window takes, each published only
/// when it changed (`show_mail_here`); one page, empty, when nothing shows.
/// `ask` the page was made for (its filter's addresses switched off), `filter` its button.
fn page_texts(page: &sioul_core::mailbox::Page, ask: &sioul_core::mailbox::Ask, filter: &sioul_core::areafilter::Shown, hidden: &[Hidden], topics_dropped: &[String]) -> Vec<String> {
    use sioul_core::mailbox::PAGE;
    let off: &[String] = ask.filter.as_ref().map_or(&[], |f| f.off.as_slice());
    let addresses: Vec<AddressOut> = page.addresses.iter().map(|mark| AddressOut { mark, on: !off.contains(&mark.account) }).collect();
    let keys: Vec<&str> = page.rows.iter().flat_map(|r| r.keys.iter().map(String::as_str).chain(std::iter::once(r.key.as_str()))).collect();
    let prefix = key_prefix(&keys);
    let relative = |key: &'_ str| key.strip_prefix(prefix.as_str()).unwrap_or(key).to_string();
    let place = |account: &str| page.addresses.iter().position(|m| m.account == account).map(|i| i.to_string()).unwrap_or_default();
    let chunks: Vec<&[sioul_core::mailbox::Row]> = if page.rows.is_empty() { vec![&page.rows[..]] } else { page.rows.chunks(PAGE).collect() };
    let last = chunks.len() - 1;
    chunks
        .into_iter()
        .enumerate()
        .map(|(n, rows)| {
            let rows: Vec<RowOut> = rows
                .iter()
                .map(|r| RowOut {
                    key: r.key.strip_prefix(prefix.as_str()).unwrap_or(&r.key),
                    keys: if r.keys.len() > 1 { r.keys.iter().map(|k| relative(k)).collect::<Vec<_>>().join("\n") } else { String::new() },
                    uri: &r.uri,
                    account: &r.account,
                    folder: &r.folder,
                    role: r.role,
                    who: &r.who,
                    address: &r.address,
                    subject: &r.subject,
                    day: &r.day,
                    time: &r.time,
                    unread: r.unread,
                    read: r.read,
                    flagged: r.flagged,
                    answered: r.answered,
                    attachments: r.attachments,
                    hostile: r.hostile,
                    trust_level: r.trust_level,
                    trust: &r.trust,
                    checks: &r.checks,
                    spam: &r.spam,
                    flag: &r.flag,
                    marks: r.marks.iter().map(|m| place(&m.account)).collect::<Vec<_>>().join(","),
                    topic: &r.topic,
                    topic_id: &r.topic_id,
                    topic_why: r.topic_why,
                    topic_from: &r.topic_from,
                    face: &r.face,
                    undelivered: &r.undelivered,
                    thread: &r.thread,
                    size: r.size,
                    member: r.member,
                    standing: r.standing,
                    origin: r.origin,
                    unconfirmed: &r.unconfirmed,
                    waits: r.waits,
                    asks: &r.asks,
                })
                .collect();
            json(&PageOut {
                start: n * PAGE,
                rows,
                more: n < last || page.more,
                sentence: &page.sentence,
                resting: &page.resting,
                hidden,
                addresses: &addresses,
                filter,
                chip: page.chip,
                account: &page.account,
                prefix: &prefix,
                topics_dropped,
            })
        })
        .collect()
}

/// An ask from the window whose list holds nothing (`fresh`): every page is
/// new to it, what it was given forgotten (`held`). The ask kept without it.
pub(crate) fn asked_fresh(asked: &mut sioul_core::mailbox::Ask, held: &mut Vec<String>) {
    if std::mem::take(&mut asked.fresh) {
        held.clear();
    }
}

/// The pages to publish: those whose text differs from what the window was
/// last given at their place (`held`, then updated). A page fewer than
/// before shows itself by its `more`, which then changes.
pub(crate) fn changed_pages(held: &mut Vec<String>, texts: &[String]) -> Vec<String> {
    let changed = texts.iter().enumerate().filter(|(n, t)| held.get(*n) != Some(*t)).map(|(_, t)| t.clone()).collect();
    *held = texts.to_vec();
    changed
}

/// Your addresses: never answered to, never counted among the others.
pub(crate) fn own_addresses(config: &Config) -> Vec<String> {
    config.accounts.iter().filter_map(|a| a.address.clone()).collect()
}

fn moves(action: &Action) -> bool {
    !matches!(action, Action::Read(_) | Action::Flag(_))
}

/// Messages moved and drafts sent or discarded, while "Undo" is offered.
fn hidden(shared: &Shared) -> (BTreeSet<PathBuf>, BTreeSet<String>) {
    let (mut files, mut drafts) = (BTreeSet::new(), BTreeSet::new());
    fn add(work: &Work, files: &mut BTreeSet<PathBuf>, drafts: &mut BTreeSet<String>) {
        match work {
            Work::Act { file, action, .. } if moves(action) => {
                files.insert(file.clone());
            }
            Work::Across { file, .. } | Work::Remove { file, .. } | Work::RemoveCancelled { file, .. } => {
                files.insert(file.clone());
            }
            Work::Batch { files: batch, .. } => files.extend(batch.iter().cloned()),
            Work::Filters { planned } => files.extend(planned.iter().flat_map(|(_, jobs)| jobs.iter().filter(|j| j.plan.leaves()).map(|j| j.file.clone()))),
            Work::Send { draft } | Work::Discard { draft } | Work::SendSigned { draft, .. } => {
                drafts.insert(draft.clone());
            }
            Work::Many(works) => works.iter().for_each(|w| add(w, files, drafts)),
            // Leaving its list, a message stays in view where it is.
            Work::Act { .. } | Work::AcrossRemote { .. } | Work::Skip { .. } | Work::Rest { .. } | Work::Untrash { .. } | Work::Back { .. } | Work::Unsubscribe { .. } | Work::LeaveLists { .. } | Work::Later { .. } => {}
        }
    }
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        add(&pending.work, &mut files, &mut drafts);
    }
    (files, drafts)
}

/// The things whose removal waits for its ten seconds (`Work::Later`'s `hides`), by address:
/// their lists leave them out meanwhile, and show them again at "Undo". One taken by its timer
/// stays left out while its removal runs (`done` forgets it once done), so that a list read
/// meanwhile never shows it again (review 55–56 R56-3); one taken by "Undo" is forgotten first.
pub(crate) fn hidden_later(shared: &Shared) -> BTreeSet<String> {
    let mut hidden = BTreeSet::new();
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        later_hides(&pending.work, &mut hidden);
    }
    hidden
}

/// What a work's waiting removals leave out of their lists (`Work::Later`'s `hides`).
fn later_hides(work: &Work, hidden: &mut BTreeSet<String>) {
    match work {
        Work::Later { hides, .. } if !hides.is_empty() => {
            hidden.insert(hides.clone());
        }
        Work::Many(works) => works.iter().for_each(|w| later_hides(w, hidden)),
        _ => {}
    }
}

/// The type and the id a thing's address names (« sioul:bookmark/b1 »), for `thing_written`.
fn kind_and_id(address: &str) -> Option<(&str, &str)> {
    address.strip_prefix("sioul:")?.split_once('/').filter(|(kind, id)| !kind.is_empty() && !id.is_empty())
}

/// The window told that what a removal past its seconds left out is gone (`thing_written` for
/// its type): its list is read again without it, never left showing it (review 55–56 R56-3).
fn tell_gone(qt: &QtThread, work: &Work) {
    let mut gone = BTreeSet::new();
    later_hides(work, &mut gone);
    let mut persons = false;
    for address in gone {
        let Some((kind, id)) = kind_and_id(&address) else { continue };
        persons |= kind == "person";
        let answer = serde_json::json!({ "kind": kind, "id": id, "field": "", "problem": "" }).to_string();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
    }
    // A person no longer left out (« Proches », the choosers read them with the person hidden):
    // read again, whether the removal was done or failed and the person stays (review 84 R84-6).
    if persons {
        let _ = qt.queue(|mut sioul| sioul.as_mut().persons_changed());
    }
}

/// What you said of a message, spam or not, by the act that says it (Spam
/// and Junk; Not spam and Not junk); none for the other acts.
fn said_by(action: &Action) -> Option<sioul_core::spam::labels::Label> {
    use sioul_core::spam::labels::Label;
    match action {
        Action::Junk => Some(Label::Spam),
        Action::NotJunk | Action::NotSpam => Some(Label::Ham),
        _ => None,
    }
}

/// The messages you said spam or not, while "Undo" is offered: each one's
/// account, file, and the act. Mail shows them as said at once (part 1 of 4
/// November 2026): the mailbox's row changes kind, a folder's row its word.
fn waiting_words(shared: &Shared) -> Vec<(Account, PathBuf, Action)> {
    fn add(work: &Work, said: &mut Vec<(Account, PathBuf, Action)>) {
        match work {
            Work::Act { account, file, action } if said_by(action).is_some() => said.push((account.clone(), file.clone(), action.clone())),
            Work::Many(works) => works.iter().for_each(|w| add(w, said)),
            _ => {}
        }
    }
    let mut said = Vec::new();
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        add(&pending.work, &mut said);
    }
    said
}

/// What you said of messages as it stands now: every device's label log,
/// oldest first, then the words still waiting for their Undo, as they will be written.
pub(crate) fn said_now(shared: &Shared) -> Vec<sioul_core::spam::labels::Entry> {
    use sioul_core::spam::labels::{self, Source};
    let mut said = labels::read_all();
    for (account, file, action) in waiting_words(shared) {
        let source = match action {
            Action::Junk => Source::Junk,
            Action::NotJunk => Source::NotJunk,
            _ => Source::NotSpam,
        };
        let folder = mailbox::folder_of(&account, &file).map(|f| f.name).unwrap_or_default();
        said.extend(labels::Entry::of_file(&account.id, &folder, &file, source));
    }
    said
}

/// What `waiting` means for the mailbox: each file's word (`mailbox::World::waiting`),
/// and `hidden` less those files, which stay in view meanwhile.
fn mailbox_waiting(hidden: &BTreeSet<PathBuf>, waiting: &[(Account, PathBuf, Action)]) -> (BTreeSet<PathBuf>, BTreeMap<PathBuf, sioul_core::spam::labels::Label>) {
    let said: BTreeMap<PathBuf, sioul_core::spam::labels::Label> = waiting.iter().filter_map(|(_, file, action)| Some((file.clone(), said_by(action)?))).collect();
    (hidden.iter().filter(|f| !said.contains_key(*f)).cloned().collect(), said)
}

/// What `waiting` means for a folder's list: "Not spam" said of a message
/// where it lies (it stays there) shows at once, its flag gone, never hidden
/// meanwhile; the moves in or out of the junk leave the folder as before.
fn folder_waiting(hidden: &BTreeSet<PathBuf>, waiting: &[(Account, PathBuf, Action)], flags: &mut sioul_core::spam::labels::Flags) -> BTreeSet<PathBuf> {
    let mut shown = BTreeSet::new();
    for (account, file, action) in waiting {
        if *action != Action::NotSpam {
            continue;
        }
        let folder = mailbox::folder_of(account, file).map(|f| f.name).unwrap_or_default();
        if let Some(said) = sioul_core::spam::labels::Entry::of_file(&account.id, &folder, file, sioul_core::spam::labels::Source::NotSpam) {
            flags.said.push(said);
        }
        shown.insert(file.clone());
    }
    hidden.iter().filter(|f| !shown.contains(*f)).cloned().collect()
}

/// Contacts and events deleted, and occurrences left out, while "Undo" is offered.
/// A deletion of `file` waiting for its "Undo", as `delete_event` leaves it
/// (tests: what every producer leaves out meanwhile).
#[cfg(test)]
pub(crate) fn wait_to_remove(shared: &Shared, file: PathBuf) {
    if let Ok(mut pending) = shared.pending.lock() {
        pending.push(Arc::new(Pending { work: Work::Remove { account: String::new(), file }, line: String::new(), taken: AtomicBool::new(false), by: std::thread::current().id() }));
    }
}

/// The deletion of `file` waiting for its "Undo", on its own or among others.
pub(crate) fn pending_removal(shared: &Shared, file: &Path) -> Option<Arc<Pending>> {
    fn removes(work: &Work, file: &Path) -> bool {
        match work {
            Work::Remove { file: f, .. } | Work::RemoveCancelled { file: f, .. } => f == file,
            Work::Many(works) => works.iter().any(|w| removes(w, file)),
            _ => false,
        }
    }
    shared.pending.lock().ok()?.iter().find(|p| !p.taken.load(Ordering::Relaxed) && removes(&p.work, file)).cloned()
}

/// The deletion of `file` waiting for its "Undo" done now, its Undo gone (a
/// letter's task made again: Undo would give two tasks for one scan; review
/// of ab7daa4, later 16): taken at once, done on a thread of its own, as the
/// Undo timer's is, never the caller's, which may be the window's (review of
/// 8b57a35, L17: what it does may wait for a server, or for a fetch's lock).
/// Whether one waited.
pub(crate) fn remove_now(qt: &QtThread, shared: &Arc<Shared>, file: &Path) -> bool {
    let Some(pending) = pending_removal(shared, file) else { return false };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    take_off_thread(&pending, move |pending| done(&qt, &shared, &pending));
    true
}

/// `pending` taken now (its "Undo" gone at once), then `run` with it on a
/// thread of its own. False when someone took it first (its timer, "Undo").
fn take_off_thread(pending: &Arc<Pending>, run: impl FnOnce(Arc<Pending>) + Send + 'static) -> bool {
    if pending.taken.swap(true, Ordering::Relaxed) {
        return false;
    }
    let pending = Arc::clone(pending);
    crate::spawn_named("mail", move || run(pending));
    true
}

pub(crate) fn hidden_pim(shared: &Shared) -> (BTreeSet<PathBuf>, BTreeSet<(PathBuf, i64)>) {
    fn add(work: &Work, files: &mut BTreeSet<PathBuf>, skipped: &mut BTreeSet<(PathBuf, i64)>) {
        match work {
            Work::Remove { file, .. } | Work::RemoveCancelled { file, .. } => {
                files.insert(file.clone());
            }
            Work::Skip { file, start, .. } => {
                skipped.insert((file.clone(), *start));
            }
            // A task and its time blocks, under one "Undo".
            Work::Many(works) => works.iter().for_each(|w| add(w, files, skipped)),
            _ => {}
        }
    }
    let (mut files, mut skipped) = (BTreeSet::new(), BTreeSet::new());
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        add(&pending.work, &mut files, &mut skipped);
    }
    (files, skipped)
}

/// How many delayed works on calendars' and contacts' files ended (done or
/// undone): a page that keeps what it read of the calendars a while (Health's
/// week) reads them again once it changed (the check of 36002ea, low 23).
static PIM_ENDED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// `PIM_ENDED` now.
pub(crate) fn pim_ended() -> u64 {
    PIM_ENDED.load(Ordering::Relaxed)
}

/// Tests only: a delayed work on the calendars ended, as `forget` counts it.
#[cfg(test)]
pub(crate) fn pim_work_ended() {
    PIM_ENDED.fetch_add(1, Ordering::Relaxed);
}

/// Whether a work deletes a contact, an event or a task, or leaves an occurrence out: the pages follow at once.
fn touches_pim(work: &Work) -> bool {
    match work {
        Work::Remove { .. } | Work::RemoveCancelled { .. } | Work::Skip { .. } => true,
        Work::Many(works) => works.iter().any(touches_pim),
        _ => false,
    }
}

/// Deletes several files at once after ten seconds to undo, (account, file)
/// each: a task and its time blocks to come, or a task's blocks left to the
/// plan. `back` runs on "Undo", for what was changed at once (a task's link to
/// its block taken out): it says what went wrong, else "".
pub(crate) fn schedule_removals(qt: &QtThread, shared: &Arc<Shared>, files: Vec<(String, PathBuf)>, back: Option<Box<dyn Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync>>, line: String) {
    let mut works: Vec<Work> = files.into_iter().map(|(account, file)| Work::Remove { account, file }).collect();
    works.extend(back.map(|back| Work::Back { back }));
    schedule(qt, shared, Work::Many(works), line);
}

/// Deletes a contact or an event after ten seconds to undo.
pub(crate) fn schedule_removal(qt: &QtThread, shared: &Arc<Shared>, account: &str, file: PathBuf, line: String) {
    schedule(qt, shared, Work::Remove { account: account.to_string(), file }, line);
}

/// Takes out an invitation's event its organizer cancelled, as your answer
/// to the cancellation (`pim::answer`, `cancel` its message's calendar),
/// after ten seconds to undo.
pub(crate) fn schedule_cancelled_removal(qt: &QtThread, shared: &Arc<Shared>, account: &str, file: PathBuf, cancel: String, line: String) {
    schedule(qt, shared, Work::RemoveCancelled { account: account.to_string(), file, cancel }, line);
}

/// Runs your mail filters on the inboxes as their preview said, after ten
/// seconds to undo; what they move leaves the lists meanwhile.
pub(crate) fn schedule_filters(qt: &QtThread, shared: &Arc<Shared>, planned: Vec<(Account, Vec<sioul_sync::filters::Job>)>, line: String) {
    schedule(qt, shared, Work::Filters { planned }, line);
}

/// Leaves the lists named by `keys` (`leave`), after ten seconds to undo:
/// asked again while they wait, the line again, not a second run.
pub(crate) fn schedule_leave(qt: &QtThread, shared: &Arc<Shared>, keys: Vec<String>, line: String) {
    let waiting = shared.pending.lock().is_ok_and(|p| p.iter().any(|p| !p.taken.load(Ordering::Relaxed) && matches!(p.work, Work::LeaveLists { .. })));
    if waiting {
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_undo_line(QString::from(&line)));
        return;
    }
    schedule(qt, shared, Work::LeaveLists { keys }, line);
}

/// Leaves one occurrence of a repeating event out, after ten seconds to undo.
pub(crate) fn schedule_skip(qt: &QtThread, shared: &Arc<Shared>, account: &str, file: PathBuf, start: i64, line: String) {
    schedule(qt, shared, Work::Skip { account: account.to_string(), file, start }, line);
}

/// The messages the Porch should not show either.
pub(crate) fn hidden_files(shared: &Shared) -> BTreeSet<PathBuf> {
    hidden(shared).0
}

/// Messages seen on their server only (a search's), moved or deleted while "Undo" is offered: their keys.
pub(crate) fn hidden_keys(shared: &Shared) -> BTreeSet<String> {
    fn add(work: &Work, keys: &mut BTreeSet<String>) {
        match work {
            Work::Batch { remote, action, .. } if moves(action) => keys.extend(remote.iter().map(ServerRef::key)),
            Work::AcrossRemote { place, .. } => {
                keys.insert(place.key());
            }
            Work::Many(works) => works.iter().for_each(|w| add(w, keys)),
            _ => {}
        }
    }
    let mut keys = BTreeSet::new();
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        add(&pending.work, &mut keys);
    }
    keys
}

#[derive(serde::Serialize)]
struct DraftRow {
    id: String,
    subject: String,
    to: String,
    date: String,
}

fn draft_row(draft: &Draft) -> DraftRow {
    let saved = crate::files::metadata(draft.path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok());
    DraftRow {
        id: draft.id.clone(),
        subject: if draft.subject.trim().is_empty() { tr().text("mail-no-subject", None) } else { draft.subject.clone() },
        to: say("mail-to-whom", &[("names", names(&draft.to))]),
        date: view::date(tr(), saved),
    }
}

/// "Jane, paul@example.org", else "nobody yet".
fn names(entries: &[String]) -> String {
    let names: Vec<String> = entries
        .iter()
        .map(|e| match e.rfind('<') {
            Some(open) if open > 0 => e[..open].trim().trim_matches('"').to_string(),
            _ => e.trim().to_string(),
        })
        .collect();
    if names.is_empty() { tr().text("mail-nobody", None) } else { names.join(", ") }
}

pub(crate) fn views(shared: &Shared) -> MailViews {
    // Each part's time, said by `sioul-perf` (17 December 2026: the job took up to two
    // minutes on a real profile while its pages took a tenth of a second: which part?).
    let mut parts = Parts::new();
    let config = load_config();
    // The messages read here only, as this device's list says them now.
    load_read_here();
    parts.mark("config and read-here");
    let (files, drafts) = hidden(shared);
    let waiting = waiting_words(shared);
    parts.mark("waiting acts");
    let accounts: Vec<(Account, Vec<Folder>)> = config.accounts.iter().filter(|a| a.syncs()).map(|a| (a.clone(), mailbox::folders(&a.id))).collect();
    parts.mark("folders' lists");
    let open = shared.open_folder.lock().ok().and_then(|o| o.clone());
    let folder = open.and_then(|open| {
        let (account, folders) = accounts.iter().find(|(a, _)| a.id == open.account)?;
        let folder = folders.iter().find(|f| f.name == open.folder)?;
        let mut flags = sioul_core::spam::labels::Flags::load();
        let files = folder_waiting(&files, &waiting, &mut flags);
        let (cards, sent) = folder_cards(account, folders, folder, &files, mail_threads("folder").unwrap_or(config.mail.threads));
        let trusted = config.mail_sources().into_iter().find(|s| s.account.as_deref() == Some(account.id.as_str())).map(|s| s.trusted_ids).unwrap_or_default();
        // Each row's topic, as the mailbox's rows say it: read once a look, when there are topics.
        let topics = (!config.topics.is_empty()).then(|| sioul_core::topics::rules::Lookup::load(&config));
        // What the mailbox's rows read beside a message (usurped mail, a shielded address's hostile mail): once a look.
        let now = sioul_core::zone::now();
        let world = sioul_core::mailbox::World::load(&config, crate::hours::attention_at(&shared.hours, &crate::hours::mode_at(&shared.hours, &now), &now));
        // Usurped mail shows in its folder opened directly, never with a verified shield
        // (`World::usurped`, as the Porch and the mailbox judge it; your Sent folders read once, when asked).
        let sent_ids: std::cell::OnceCell<BTreeSet<String>> = std::cell::OnceCell::new();
        let usurped = |card: &Card| {
            let card = Card { account: Some(account.id.clone()), ..card.clone() };
            let wanted = card.path.as_deref().is_some_and(|p| maildir::flags_of(p).contains(maildir::NOT_JUNK)) || sioul_core::spam::labels::said_ham_in(&world.said, &card);
            let sent = || {
                sent_ids.get_or_init(|| {
                    let root = account.maildir_path();
                    folders.iter().filter(|f| f.role == Role::Sent).flat_map(|f| sioul_core::mailcache::folder(&account.id, &root, &f.local)).filter_map(|(_, line)| line.message_id.as_deref().map(sioul_core::mailindex::bare_id).filter(|id| !id.is_empty())).collect()
                })
            };
            world.usurped(&card, &trusted, wanted, folder.role == Role::Forged, sent)
        };
        let mut listed = view::folder(account, folder, cards, &trusted, &config.own_domains(), &sioul_core::words::Words::of(&config), open.rows, &open.query, tr(), sent, &flags, topics.as_ref(), &usurped);
        // A shielded address's hostile mail, as the mailbox's rows say it: its words kept
        // to itself, its text never asked for (review S5).
        if account.shield && matches!(listed.role, Role::Inbox | Role::Other | Role::Archive | Role::All) {
            for item in listed.items.iter_mut().filter(|i| i.trust_level != "own") {
                if let Some((who, subject)) = sioul_core::mailbox::hostile_row(&world, &account.id, Path::new(&item.key), tr()) {
                    (item.who, item.subject, item.address, item.hostile) = (who, subject, String::new(), true);
                }
            }
        }
        // Each row's picture; asked of the web only for mail neither spam, forged nor hostile.
        let faces = crate::faces::faces(shared);
        for item in &mut listed.items {
            let asks = crate::faces::asks(&item.spam, item.trust_level, item.hostile, listed.role);
            item.face = crate::faces::row_picture(shared, &faces, &item.address, asks, &item.key, item.trust_level, item.borrowed);
        }
        // Sent and not delivered: the report tied to it (`view::undelivered`).
        view::mark_undelivered(&mut listed.items, &view::undelivered(&sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path())));
        Some(json(&listed))
    });
    parts.mark("the folder open");
    let rows: Vec<DraftRow> = Draft::all().iter().filter(|d| !drafts.contains(&d.id)).map(draft_row).collect();
    parts.mark("drafts");
    let mode = crate::backend::mode_now(&shared.hours);
    let asked = shared.open_mailbox.lock().ok().and_then(|o| o.clone());
    let mailbox = asked.map(|ask| {
        let (files, said) = mailbox_waiting(&files, &waiting);
        mailbox_pages(&config, &ask, &files, &said, shared)
    });
    parts.mark("the mailbox");
    // Said with SIOUL_TIMING, and whenever the look was slow: the person's own log then says
    // which part held it (17 December 2026: the line never showed, SIOUL_TIMING being unset).
    if crate::timed() || parts.total() >= FELT {
        eprintln!("sioul-perf: mail views: {}", parts.said());
    }
    MailViews { accounts: json(&view::mail_accounts(&accounts, tr(), &mode)), folder: folder.unwrap_or_default(), mailbox, drafts: json(&rows) }
}

/// The Mail page's addresses and their folders alone (`views`' `accounts`): quick, sent
/// before the mailbox is made.
fn accounts_view(shared: &Shared) -> String {
    let config = load_config();
    let accounts: Vec<(Account, Vec<Folder>)> = config.accounts.iter().filter(|a| a.syncs()).map(|a| (a.clone(), mailbox::folders(&a.id))).collect();
    json(&view::mail_accounts(&accounts, tr(), &crate::backend::mode_now(&shared.hours)))
}

/// A look this long is felt on a click: its parts go to the log.
const FELT: Duration = Duration::from_millis(100);

/// The time of each part of a look, in the order they ran.
struct Parts {
    last: std::time::Instant,
    said: Vec<(&'static str, Duration)>,
}

impl Parts {
    fn new() -> Self {
        Self { last: std::time::Instant::now(), said: Vec::new() }
    }

    /// The part that just ended, by its name.
    fn mark(&mut self, name: &'static str) {
        let now = std::time::Instant::now();
        self.said.push((name, now - self.last));
        self.last = now;
    }

    /// The time of every part together.
    fn total(&self) -> Duration {
        self.said.iter().map(|(_, took)| *took).sum()
    }

    /// "name N ms, …".
    fn said(&self) -> String {
        self.said.iter().map(|(name, took)| format!("{name} {} ms", took.as_millis())).collect::<Vec<_>>().join(", ")
    }
}

/// A folder's messages as its list reads them, from the folder's index
/// (`mailcache::folder`): each message's line, never the message itself,
/// but for those the index does not know yet (read once, ever). `hidden`:
/// the files waiting for their Undo. With `threads`, your answers from Sent
/// come too, for the conversations. Gmail's "All Mail", shown as the
/// archive, leaves out what the inbox and Sent show, by their lines' ids.
pub(crate) fn folder_cards(account: &Account, folders: &[Folder], folder: &Folder, hidden: &BTreeSet<PathBuf>, threads: bool) -> (Vec<Card>, Option<Vec<Card>>) {
    let root = account.maildir_path();
    // Oldest first, as `maildir::read_messages` gives them.
    let cards_of = |local: &str| {
        let mut cards: Vec<Card> = sioul_core::mailcache::whole(&account.id, &root, local).iter().map(|(path, line)| line.card(path)).collect();
        cards.sort_by_key(|c| c.date.unwrap_or(0));
        cards
    };
    let sent_folders = || folders.iter().filter(|f| f.role == Role::Sent);
    let shown_elsewhere: BTreeSet<String> = if folder.role == Role::All {
        let mut ids: BTreeSet<String> = BTreeSet::new();
        for local in std::iter::once("").chain(sent_folders().map(|f| f.local.as_str())) {
            ids.extend(sioul_core::mailcache::whole(&account.id, &root, local).iter().filter_map(|(_, line)| line.message_id.clone()));
        }
        ids
    } else {
        BTreeSet::new()
    };
    let cards: Vec<Card> = cards_of(&folder.local)
        .into_iter()
        .filter(|c| c.path.as_ref().is_none_or(|p| !hidden.contains(p)))
        .filter(|c| c.message_id.as_ref().is_none_or(|id| !shown_elsewhere.contains(id)))
        .collect();
    // By conversation, when chosen: your answers come from Sent.
    let sent = (threads && !matches!(folder.role, Role::Sent | Role::Drafts)).then(|| sent_folders().flat_map(|f| cards_of(&f.local)).collect::<Vec<Card>>());
    (cards, sent)
}

/// The pause between two looks that read the first index in steps (§6):
/// the window's thread is left alone meanwhile.
const STEP_PAUSE: Duration = Duration::from_millis(150);

/// Computes the mail page on a thread and shows it, unless a newer one came first.
#[track_caller]
pub(crate) fn show_mail(qt: &QtThread, shared: &Arc<Shared>) {
    crate::mailsearch::changed(qt, shared);
    let qt = qt.clone();
    crate::backend::coalesced(shared, "mail", |s| &s.mail_job, move |shared| show_mail_here(&qt, shared));
}

/// The mail page computed on this thread, and shown unless a newer one came
/// first. `backend::show` runs it in the same look at the mail as the Porch;
/// the page reads its folder's index (`folder_cards`), never its messages.
pub(crate) fn show_mail_here(qt: &QtThread, shared: &Arc<Shared>) {
    let generation = shared.mail_generation.fetch_add(1, Ordering::Relaxed) + 1;
    let started = std::time::Instant::now();
    // Your addresses and their folders first, while the page lists none: the mailbox below can
    // take long on a large profile, and the page said "No mail address yet" meanwhile.
    let early = accounts_view(shared);
    let _ = qt.queue(move |mut sioul| {
        if sioul.mail_accounts().is_empty() || sioul.mail_accounts().to_string() == "[]" {
            sioul.as_mut().set_mail_accounts(QString::from(&early));
        }
    });
    let mut views = views(shared);
    let made = (started.elapsed(), views.mailbox.as_ref().map(|m| m.made));
    // Messages wait to be read into their indexes: another look a moment
    // later, while the mailbox shows (the job waits while Sioul is away and
    // runs when it is back; the background step never makes the mailbox).
    if views.mailbox.as_ref().is_some_and(|m| m.indexing) {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("mail", move || {
            std::thread::sleep(STEP_PAUSE);
            if shared.open_mailbox.lock().is_ok_and(|o| o.is_some()) {
                show_mail(&qt, &shared);
            }
        });
    }
    // The senders' pictures these rows wait for, asked now rather than at the next minute.
    crate::faces::tick(qt, shared);
    // A kept topic gone: said once, as the task list says a kept filter gone (0c).
    for dropped in views.mailbox.as_ref().map(|m| m.topics_dropped.clone()).unwrap_or_default() {
        tell(qt, shared, say("mailbox-topic-vanished", &[("name", dropped)]));
    }
    let pages = views.mailbox.take().map(|m| m.texts);
    let _ = qt.queue(move |mut sioul| {
        // Only the newest (see `backend::show`).
        if sioul.shared().mail_generation.load(Ordering::Relaxed) != generation || sioul.shared().mail_shown_generation.fetch_max(generation, Ordering::Relaxed) > generation {
            return;
        }
        sioul.as_mut().set_mail_accounts(QString::from(&views.accounts));
        sioul.as_mut().set_mail_folder(QString::from(&views.folder));
        if let Some(pages) = &pages {
            // Only the pages that changed cross (§6), each in its own signal.
            let changed = sioul.shared().mailbox_pages.lock().map(|mut held| changed_pages(&mut held, pages)).unwrap_or_default();
            let published = changed.len();
            for text in changed {
                sioul.as_mut().mailbox_page(QString::from(&text));
            }
            // From the job's start (a sync's report, an act, the page shown) to its pages published (§6).
            if crate::timed() {
                let (job, mailbox) = made;
                eprintln!("sioul-perf: mail job {} ms, the mailbox {} ms, {published} page(s) published {} ms after the job began", job.as_millis(), mailbox.map_or(0, |m| m.as_millis()), started.elapsed().as_millis());
            }
        }
        sioul.as_mut().set_drafts(QString::from(&views.drafts));
    });
}

/// The account a message belongs to, and where its file is now.
pub(crate) fn locate(key: &str) -> Option<(Account, PathBuf)> {
    let file = maildir::locate(Path::new(key))?;
    let account = load_config().account_of(&file)?.clone();
    Some((account, file))
}

/// "read", "unread", "flag", "unflag", "archive", "trash", "junk",
/// "not-junk", "spam", "not-spam", "move". "Spam" and "Not spam", from the
/// review queue or the Reader, as the message's folder asks: in a Junk
/// folder (your filter moved it there), "Spam" keeps it there marked, "Not
/// spam" brings it back to the inbox; elsewhere, "Spam" moves it into the
/// Junk folder, "Not spam" leaves it where it is, marked.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, key: &str, action: &str, target: &str) {
    if let Some(place) = ServerRef::parse(key) {
        return act_on_server(qt, shared, place, action, target);
    }
    let Some((account, file)) = locate(key) else {
        set_status(qt, tr().text("mail-message-gone", None));
        return;
    };
    let folder = mailbox::folder_of(&account, &file);
    // Forged mail (docs/porch.md, "Forged mail"): into the account's folder for it, or genuine.
    if action == "forged" || action == "genuine" {
        return forged_act(qt, shared, account, file, action == "genuine");
    }
    let in_junk = folder.as_ref().is_some_and(|f| f.role == Role::Junk);
    let Some(action) = action_of(action, target, in_junk) else { return };
    let line = match &action {
        Action::Read(_) | Action::Flag(_) => return act_now(qt, shared, account, file, action, true),
        Action::Archive => tr().text("undo-archived", None),
        Action::Trash if folder.as_ref().is_some_and(|f| f.role == Role::Trash) => tr().text("undo-deleted", None),
        Action::Trash => tr().text("undo-trashed", None),
        Action::Junk if in_junk => tr().text("undo-spam-kept", None),
        Action::Junk => tr().text("undo-junked", None),
        Action::NotJunk => tr().text("undo-not-junk", None),
        Action::NotSpam => tr().text("undo-not-spam", None),
        Action::Move(name) => {
            let title = mailbox::folders(&account.id).into_iter().find(|f| f.name == *name).map_or_else(|| name.clone(), |f| folder_title(&f));
            say("undo-moved", &[("folder", title)])
        }
        // Your filter's own move, and the row's bringing back, are never asked from the window;
        // "It is forged" goes through `forged_act`.
        Action::Filtered(_) | Action::BroughtBack | Action::Forged(_) | Action::Genuine => return,
    };
    // Not spam on proven mail: the same sender's other mail in a Junk folder comes back too, under
    // one Undo; looked for off the window's thread (`also_back` reads mail), then scheduled.
    if matches!(action, Action::NotJunk | Action::NotSpam) {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("mail", move || {
            let stays = stay_on_lists(&qt, &shared, std::slice::from_ref(&file));
            let (domain, others) = also_back(&[(account.clone(), file.clone())]);
            if others.is_empty() {
                return schedule(&qt, &shared, Work::Act { account, file, action }, line + &stays);
            }
            let line = say("undo-not-spam-and-others", &[("n", others.len().to_string()), ("domain", domain)]) + &stays;
            let mut works = vec![Work::Act { account, file, action }];
            works.extend(others.into_iter().map(|(account, file)| Work::Act { account, file, action: Action::BroughtBack }));
            schedule(&qt, &shared, Work::Many(works), line);
        });
        return;
    }
    let said_spam = action == Action::Junk;
    let spam_file = file.clone();
    schedule(qt, shared, Work::Act { account, file, action }, line);
    if said_spam {
        leave_after_spam(qt, shared, vec![spam_file]);
    }
}

/// "It is forged": the message moves into its account's folder for forged
/// mail, under ten seconds and Undo; with no folder chosen yet, the status
/// line says to choose one first (the reader's banner asks). Your word goes
/// into the label log, where it takes back an earlier "It is genuine" on
/// every device; when the sender's own domain proved the message, that
/// domain leaves the identities your words let it pass for
/// (`forged::unvouch_domain`), and Undo puts it back (review of the second
/// build, SF2). "It is genuine": its sender's domain joins the identity it
/// named in your words (`forged::vouch_for`, on every device), and a message
/// in the forged-mail folder goes back to the inbox, under ten seconds and
/// Undo.
fn forged_act(qt: &QtThread, shared: &Arc<Shared>, account: Account, file: PathBuf, genuine: bool) {
    if !genuine {
        let Some(folder) = account.forged_folder.clone().filter(|f| !f.trim().is_empty()) else {
            set_status(qt, tr().text("forged-folder-first", None));
            return;
        };
        // In that folder already, another word said otherwise (spam, genuine): your word alone, at once.
        if mailbox::folder_of(&account, &file).is_some_and(|f| f.name == folder) {
            let said = mailbox::label(&account, &file, sioul_core::spam::labels::Source::Forged);
            set_status(qt, said.map_or_else(|e| e.sentence(tr(), &account.id), |()| tr().text("standing-said-usurped", None)));
            show(qt, shared);
            return;
        }
        let title = mailbox::folders(&account.id).into_iter().find(|f| f.name == folder).map_or_else(|| folder.clone(), |f| f.display);
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("forged", move || {
            let config = load_config();
            let (trust, _, domain) = forged_sender(&config, &file);
            // The domain proved the message: no identity lets it pass on your word any more, on any
            // device, even one whose "It is genuine" has not come here yet (a line every device
            // settles its words by: third review, 2); Undo puts it back.
            let unvouched = sioul_core::forged::unvouches(&domain, trust);
            let left = if unvouched {
                match sioul_core::forged::unvouch_domain(&config_path(), &config, &domain) {
                    Ok(left) => left,
                    Err(e) => {
                        set_status(&qt, e);
                        return;
                    }
                }
            } else {
                Vec::new()
            };
            if unvouched {
                note_vouch(None, &domain, false);
            }
            let back = move |_: &QtThread, _: &Arc<Shared>| -> String {
                if unvouched {
                    note_vouch(None, &domain, true);
                }
                left.iter().find_map(|name| sioul_core::forged::vouch_for(&config_path(), &load_config(), name, &domain).err()).unwrap_or_default()
            };
            schedule(&qt, &shared, Work::Many(vec![Work::Act { account, file, action: Action::Forged(folder) }, Work::Back { back: Box::new(back) }]), say("undo-forged", &[("folder", title)]));
        });
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("forged", move || {
        let config = load_config();
        let (trust, claimed, _) = forged_sender(&config, &file);
        // The identity it named lets the sender's own domain pass from now on, when that domain
        // proved the message (`forged::vouches`): added now, taken out again by Undo.
        let shared_domains = sioul_core::words::Words::of(&config).brands.shared.clone();
        let vouched = match claimed.as_ref().filter(|(brand, domain)| sioul_core::forged::vouches(brand, domain, trust, &shared_domains)) {
            Some((brand, domain)) => match sioul_core::forged::vouch_for(&config_path(), &config, brand, domain) {
                Ok(added) => {
                    // Said for every device to settle its words by (third review, 2).
                    if added {
                        note_vouch(Some(brand.as_str()), domain, true);
                    }
                    added.then(|| (brand.clone(), domain.clone()))
                }
                Err(e) => {
                    set_status(&qt, if e.starts_with("forged-") { tr().text(&e, None) } else { e });
                    return;
                }
            },
            None => None,
        };
        // Back in the inbox only from the folder for forged mail; anywhere else it stays, said genuine (review of the second build, N2).
        let in_folder = mailbox::folder_of(&account, &file).is_some_and(|f| f.role == Role::Forged);
        let line = genuine_line(in_folder, vouched.as_ref());
        // Your word, when the ten seconds end: into the label log, which every device reads before
        // any forged verdict, and back into the inbox from the folder for forged mail. Undo takes
        // the identity's new domain out too (review of dde0aba0, B2, S2).
        let back = move |_: &QtThread, _: &Arc<Shared>| -> String {
            match &vouched {
                Some((brand, domain)) => {
                    note_vouch(Some(brand.as_str()), domain, false);
                    sioul_core::forged::unvouch(&config_path(), &load_config(), brand, domain).err().unwrap_or_default()
                }
                None => String::new(),
            }
        };
        schedule(&qt, &shared, Work::Many(vec![Work::Act { account, file, action: Action::Genuine }, Work::Back { back: Box::new(back) }]), line);
    });
}

/// What "It is genuine" says, its ten seconds running: back in the inbox
/// when it was in the folder for forged mail, else said genuine where it
/// is; and the identity its sender's domain now passes for, when it was let in.
fn genuine_line(in_folder: bool, vouched: Option<&(String, String)>) -> String {
    match (in_folder, vouched) {
        (true, Some((brand, domain))) => say("forged-genuine-done", &[("brand", brand.clone()), ("domain", domain.clone())]),
        (false, Some((brand, domain))) => say("forged-genuine-vouched", &[("brand", brand.clone()), ("domain", domain.clone())]),
        (true, None) => tr().text("undo-genuine", None),
        (false, None) => tr().text("forged-genuine-said", None),
    }
}

/// What "It is genuine" or "It is forged" did to your words, in this
/// device's label log for every device to settle its words by
/// (`labels::Vouch`; third review, 2). A log that cannot be written is said
/// on standard error: the words here are changed all the same.
fn note_vouch(brand: Option<&str>, domain: &str, passes: bool) {
    if let Err(e) = mailbox::note_vouch(&sioul_core::spam::labels::Vouch::now(brand, domain, passes)) {
        eprintln!("sioul: forged mail: {e:?}");
    }
}

/// The sender of the message stored at `file`, as the Porch judges it: how
/// far it is proven, the identity it borrows and from which domain, and the
/// domain it comes from.
fn forged_sender(config: &Config, file: &Path) -> (sioul_core::trust::Trust, Option<(String, String)>, String) {
    let senders = sioul_core::porch::Senders::load(config);
    let judged = sioul_core::porch::judge(&[file.to_path_buf()], &config.mail_sources(), None, &sioul_core::porch::KnownSenders::default(), &senders, jiff::Timestamp::now().as_second());
    let trust = judged.first().map_or(sioul_core::trust::Trust::Unverified, |t| t.trust);
    let claimed = judged.iter().flat_map(|t| &t.reasons).find_map(|r| match r {
        sioul_core::porch::Reason::Impersonation { brand, domain } => Some((brand.clone(), domain.clone())),
        _ => None,
    });
    let domain = judged.first().and_then(|t| t.card.sender_domain()).unwrap_or_default().to_ascii_lowercase();
    (trust, claimed, domain)
}

/// What a fetch moved into the folder for forged mail of `account`, in a
/// calm line: how many, and where.
pub(crate) fn forged_moved_line(account: &Account, moved: &[sioul_core::forged::Moved]) -> String {
    let folder = account.forged_folder.clone().unwrap_or_default();
    let title = mailbox::folders(&account.id).into_iter().find(|f| f.name == folder).map_or(folder, |f| f.display);
    say("forged-moved-by-itself", &[("n", moved.len().to_string()), ("folder", title)])
}

/// The folder for forged mail of the account `id`, chosen among its folders
/// (`name`, its server name or its name as read), or made under the name you
/// typed (`create`: under the inbox where the server keeps its folders
/// there): written in the account's settings, and the folders kept here
/// marked at once. Sioul never makes it by itself (docs/porch.md, "Forged mail").
pub(crate) fn forged_folder(qt: &QtThread, shared: &Arc<Shared>, id: String, name: String, create: bool, key: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("forged", move || {
        let config = load_config();
        let Some(account) = config.account(&id).filter(|a| a.syncs()).cloned() else { return };
        let listed = mailbox::folders(&account.id);
        let typed = name.trim().to_string();
        // As the command line chooses it (`forged::choose`): nothing made only to be refused.
        let chosen = match sioul_core::forged::choose(&listed, &typed, create) {
            Ok(sioul_core::forged::Choice::Use(name)) => name,
            Ok(sioul_core::forged::Choice::Make(on_server)) => {
                let made = secret::password(&account).and_then(|password| mailbox::create_folder(&account, &password, &on_server, ""));
                if let Err(e) = made {
                    set_status(&qt, e.sentence(tr(), &account.id));
                    return;
                }
                on_server
            }
            Err(why) => {
                set_status(&qt, say(why, &[("folder", typed.clone())]));
                return;
            }
        };
        if let Some(why) = sioul_core::forged::refused(&mailbox::folders(&account.id), &chosen) {
            set_status(&qt, say(why, &[("folder", typed)]));
            return;
        }
        if let Err(e) = sioul_core::config::set_value(&config_path(), &format!("account.{}.forged_folder", account.id), &sioul_core::config::SettingValue::Text(chosen.clone())) {
            set_status(&qt, e);
            return;
        }
        let mut marked = account.clone();
        marked.forged_folder = Some(chosen.clone());
        let _ = mailbox::mark_forged(&marked);
        let title = mailbox::folders(&account.id).into_iter().find(|f| f.name == chosen).map_or(chosen, |f| f.display);
        set_status(&qt, say("forged-folder-made", &[("account", account.address.clone().unwrap_or(account.id.clone())), ("folder", title)]));
        show(&qt, &shared);
        // Asked while choosing Usurped on a message (the words of 15 December 2026: the card did not show the
        // folder once made): its card read again, then the move chosen, with Undo.
        if key.is_empty() {
            return;
        }
        crate::backend::read_now(&qt, &shared, key.clone());
        if let Some((account, file)) = locate(&key) {
            forged_act(&qt, &shared, account, file, false);
        }
    });
}

/// What an AI agent asked of mail through `sioul mcp` (`sioul_core::agentmail`,
/// step 7 of the field plan, 14 December 2026), done as the person's own
/// act is: its line said with Undo for ten seconds, then done through the
/// same path (`mailbox::act`, `Draft::discard`), its topic written at once
/// in the person's word as Topic… writes it, which Undo writes back. Never
/// what the person's own Spam and Not spam do beside: no list left (an
/// unsubscribe is sending, which an agent never asks), no other message of
/// the sender brought back; a message in the trash already is deleted for
/// good only when the ask says the person opened that door to agents.
pub(crate) fn agent_asked(qt: &QtThread, shared: &Arc<Shared>, asked: sioul_core::agentmail::Asked) {
    let line = asked.line.clone();
    if let sioul_core::agentmail::Ask::Unsubscribe { file, .. } = &asked.ask {
        return agent_unsubscribe(qt, shared, file);
    }
    // Everything asked again, or one extension: its own line says how it ends.
    if let sioul_core::agentmail::Ask::Refresh { extension } = &asked.ask {
        if extension.is_empty() {
            return crate::backend::refresh_everything(qt);
        }
        tell(qt, shared, line);
        return crate::extensions::refresh_asked(qt, extension);
    }
    let (works, topic) = match agent_works(&load_config(), &asked.ask) {
        Ok(planned) => planned,
        Err(problem) => return tell(qt, shared, problem),
    };
    let mut works = works;
    if let Some((id, topic)) = topic {
        match crate::topics::agent_tag(&id, &topic) {
            Ok(undo) => works.insert(0, Work::Back { back: Box::new(move |qt: &QtThread, shared: &Arc<Shared>| crate::topics::agent_untag(qt, shared, &undo)) }),
            Err(problem) => return tell(qt, shared, problem),
        }
    }
    match works.len() {
        // Nothing left to do (in the trash already, say): its line alone.
        0 => tell(qt, shared, line),
        1 => schedule(qt, shared, works.remove(0), line),
        _ => schedule(qt, shared, Work::Many(works), line),
    }
}

/// What an agent's ask comes to: the works the window schedules, the marks
/// before what moves the message (one act at most moves it), and the topic
/// to give it now, by its Message-ID ("" for none). Its message found where
/// it is now: its file, renamed by a mark meanwhile, else again by its
/// address, in the same address alone.
fn agent_works(config: &Config, ask: &sioul_core::agentmail::Ask) -> Result<(Vec<Work>, Option<(String, String)>), String> {
    use sioul_core::agentmail::Ask;
    let (account, file, uri, acts, gone_for_good) = match ask {
        Ask::Discard { draft } => return Ok((vec![Work::Discard { draft: draft.clone() }], None)),
        // Taken before (`agent_unsubscribe`, a refresh), never here.
        Ask::Unsubscribe { .. } | Ask::Refresh { .. } => return Ok((Vec::new(), None)),
        Ask::Message { account, file, uri, acts, gone_for_good } => (account, file, uri, acts, *gone_for_good),
    };
    let gone = || tr().text("mail-message-gone", None);
    let file = maildir::locate(file)
        .or_else(|| match sioul_core::mailfind::find(&sioul_core::mailindex::MailIndex::roots_of(config), &sioul_core::mailfind::MailRef::of(uri)) {
            sioul_core::mailfind::Found::Here(here) => Some(here.path),
            _ => None,
        })
        .ok_or_else(gone)?;
    let account = config.account_of(&file).filter(|a| a.id == *account).cloned().ok_or_else(gone)?;
    let folder = mailbox::folder_of(&account, &file);
    let in_junk = folder.as_ref().is_some_and(|f| f.role == Role::Junk);
    let in_trash = folder.as_ref().is_some_and(|f| f.role == Role::Trash);
    let (mut marks, mut moves, mut topic) = (Vec::new(), Vec::new(), None);
    for act in acts {
        match act.act.as_str() {
            "topic" => {
                let id = maildir::read_one(&file).and_then(|card| card.message_id).map(|id| sioul_core::mailindex::bare_id(&id)).filter(|id| !id.is_empty()).ok_or_else(|| tr().text("topics-no-id", None))?;
                topic = Some((id, act.target.clone()));
            }
            // In the trash already: for good only where the person opened that door to agents.
            "trash" if in_trash && !gone_for_good => {}
            word => {
                let Some(action) = action_of(word, &act.target, in_junk) else { continue };
                // Legitimate, usurped or spam stays one state, where it lies (`standing::agent_move`):
                // into the folder for usurped mail "It is forged", out of it "It is genuine", out of
                // the junk or of that folder elsewhere Not spam first. The first move alone counts.
                let to = match &action {
                    Action::Move(name) => mailbox::folders(&account.id).into_iter().find(|f| f.name == *name).map(|f| f.role),
                    Action::Archive => Some(Role::Archive),
                    _ => None,
                };
                use sioul_core::standing::AgentMove;
                let action = match to.map(|to| sioul_core::standing::agent_move(folder.as_ref().map(|f| f.role), Some(to))) {
                    Some(AgentMove::Forged) => match action {
                        Action::Move(name) => Action::Forged(name),
                        other => other,
                    },
                    Some(AgentMove::Genuine) => Action::Genuine,
                    Some(AgentMove::NotSpamThen) if moves.is_empty() => {
                        marks.push(Work::Act { account: account.clone(), file: file.clone(), action: Action::NotSpam });
                        action
                    }
                    _ => action,
                };
                let work = Work::Act { account: account.clone(), file: file.clone(), action };
                if act.moves() { moves.push(work) } else { marks.push(work) }
            }
        }
    }
    // One move at most: the first asked.
    moves.truncate(1);
    marks.extend(moves);
    Ok((marks, topic))
}

/// An agent's ask to take the person off a mailing list
/// (`agentmail::Ask::Unsubscribe`): only while the person's special
/// permission "Unsubscribe from lists" is open (asked again here, whatever
/// the agents' server said: rule 4 of 15 December 2026), then exactly as the
/// Reader's "Unsubscribe" does it (`unsubscribe`): the message judged as the
/// Reader judges it, one click (RFC 8058) or a message to the list waiting
/// ten seconds with Undo, said in the window. A list that takes it only on
/// its web page is said to the person, never opened for an agent. Its files
/// are read off the window's thread (the owner's standing rule of 15
/// December 2026: every I/O on its own thread); the message is found on this
/// computer where the agent found it (renamed by a mark meanwhile, as
/// `maildir::locate` finds it), never asked of a server: one gone since is
/// said gone.
fn agent_unsubscribe(qt: &QtThread, shared: &Arc<Shared>, file: &Path) {
    let (qt, shared, file) = (qt.clone(), Arc::clone(shared), file.to_path_buf());
    crate::spawn_named("agent-unsubscribe", move || {
        let config = load_config();
        if !sioul_core::agents::Access::of(&config).opens(sioul_core::agents::Protection::Unsubscribe) {
            return tell(&qt, &shared, tr().text("agent-unsubscribe-closed", None));
        }
        let Some((config, senders, triaged)) = maildir::locate(&file).and_then(|here| crate::backend::judged_for_unsubscribe(&here)) else {
            return tell(&qt, &shared, tr().text("mail-message-gone", None));
        };
        let Some((offer, _)) = unsubscribe_offer(&config, &senders, &triaged) else {
            return tell(&qt, &shared, tr().text("agent-unsubscribe-none", None));
        };
        if matches!(offer.way, Ok(unsubscribe::Way::Page { .. })) {
            return tell(&qt, &shared, say("agent-unsubscribe-page", &[("list", offer.list.name.clone())]));
        }
        // The Reader's own path: what cannot be done said, a request already waiting not asked twice.
        let _ = unsubscribe(&qt, &shared, &config, &senders, Some(triaged));
    });
}

/// What saying Spam of `files` also leaves (docs/client.md, "Unsubscribing"),
/// the word itself waiting for its Undo: one `Work::Unsubscribe` per list,
/// with its sentence, for the lists that meet the rule (`spam_lists_here`), as
/// you can leave them by hand, unless you switched it off. Most spam offers
/// no one click from a proven sender, and nothing else is read then.
fn spam_leaves(config: &Config, shared: &Shared, files: &[PathBuf]) -> Vec<(Work, String)> {
    if !config.mail.leave_on_spam() {
        return Vec::new();
    }
    let only = sioul_sync::unsubscribe::one_click_among(config, files);
    if only.is_empty() {
        return Vec::new();
    }
    let record = unsubscribe::Record::load(&unsubscribe::Record::default_path());
    let found = sioul_sync::unsubscribe::spam_lists_here(config, &said_now(shared), &record, Some(&only));
    found
        .lists
        .into_iter()
        .filter(|l| !unsubscribe_waits(shared, &l.list.key))
        .map(|l| {
            let line = say("unsubscribe-pending", &[("list", l.list.name.clone())]);
            (Work::Unsubscribe { list: l.list, sender: l.address, account: String::new(), way: unsubscribe::Way::OneClick { url: l.url }, by_spam: true }, line)
        })
        .collect()
}

/// Spam said of `files`: the lists it also leaves, looked for off the
/// window's thread (it reads mail), each then under its own ten seconds and
/// Undo; nothing when your word was taken back meanwhile. A demo sends nothing.
fn leave_after_spam(qt: &QtThread, shared: &Arc<Shared>, files: Vec<PathBuf>) {
    if crate::backend::offline() {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("mail", move || {
        let works = spam_leaves(&load_config(), &shared, &files);
        let waiting = waiting_words(&shared);
        let still_said = |file: &PathBuf| waiting.iter().rev().find(|(_, f, _)| f == file).is_some_and(|(_, _, action)| *action == Action::Junk);
        if files.iter().any(still_said) {
            for (work, line) in works {
                schedule(&qt, &shared, work, line);
            }
        }
    });
}

/// The leaving your Spam scheduled for the lists `keys`, taken back so that
/// nothing is sent, with each list's name; never one you asked for with Unsubscribe.
fn take_back_leaving(shared: &Shared, keys: &BTreeSet<String>) -> Vec<(Arc<Pending>, String)> {
    let waiting = shared.pending.lock().map(|p| p.clone()).unwrap_or_default();
    waiting
        .into_iter()
        .filter_map(|pending| {
            let Work::Unsubscribe { list, by_spam: true, .. } = &pending.work else { return None };
            if !keys.contains(&list.key) || pending.taken.swap(true, Ordering::Relaxed) {
                return None;
            }
            let name = list.name.clone();
            Some((pending, name))
        })
        .collect()
}

/// Not spam said of `files`: the lists your Spam was about to leave stay. What
/// to say of it, after the line of your Not spam; "" when none was waiting.
fn stay_on_lists(qt: &QtThread, shared: &Arc<Shared>, files: &[PathBuf]) -> String {
    let keys: BTreeSet<String> = files.iter().filter_map(|file| maildir::read_one(file)).map(|card| unsubscribe::list_of(&card).key).collect();
    take_back_leaving(shared, &keys)
        .into_iter()
        .map(|(pending, name)| {
            forget(qt, shared, &pending);
            format!(" {}", say("leave-spam-stays", &[("list", name)]))
        })
        .collect()
}

/// How long ago proven mail may have arrived in a Junk folder to be brought
/// back by the matrix's row (`bring_back`, `also_back`): the mailbox's two
/// weeks; older, it stays there, shown among your mail as the row says.
const BRING_BACK_DAYS: i64 = sioul_core::mailbox::WINDOW_DAYS;

/// What the row asks of a message in a Junk folder before it brings it back:
/// that it lies there still, arrived in the last `BRING_BACK_DAYS`, has a
/// Message-ID (every device's log names it so), that nobody said anything of
/// it (`$Junk`, `$NotJunk`, the label log: `said`), that the row never did
/// anything with it (`backs`, every device's), that the Porch would not set it
/// aside before any spam verdict (a blocked sender, a borrowed name: the order
/// of words), and that it is proven mail from someone you deal with
/// (`spam::vouched`, with `account`'s trusted ids).
struct Bringing {
    said: Vec<sioul_core::spam::labels::Entry>,
    backs: Vec<sioul_core::spam::labels::Back>,
    sources: Vec<sioul_core::config::Source>,
    own_domains: Vec<String>,
    senders: sioul_core::porch::Senders,
    words: Arc<sioul_core::words::Words>,
    since: i64,
}

impl Bringing {
    fn load(config: &Config) -> Bringing {
        let root = sioul_core::spam::labels::state();
        Bringing {
            said: sioul_core::spam::labels::read_all_in(&root),
            backs: sioul_core::spam::labels::read_back_in(&root),
            sources: config.mail_sources(),
            own_domains: config.own_domains(),
            senders: sioul_core::porch::Senders::load(config),
            words: sioul_core::words::Words::of(config),
            since: jiff::Timestamp::now().as_second() - BRING_BACK_DAYS * 86_400,
        }
    }

    fn trusted(&self, account: &Account) -> &[String] {
        self.sources.iter().find(|s| s.account.as_deref() == Some(account.id.as_str())).map_or(&[][..], |s| s.trusted_ids.as_slice())
    }

    /// The message stored at `file`, when the row may bring it back but for
    /// its proof (its card, read here), with how far its sender is proven.
    fn may_take(&self, account: &Account, file: &Path) -> Option<(Card, sioul_core::trust::Trust)> {
        if !in_junk(account, file) {
            return None;
        }
        let arrived = crate::files::metadata(file).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
        let keywords = maildir::keywords_of(file);
        if arrived < self.since || keywords.junk || keywords.not_junk {
            return None;
        }
        let mut card = maildir::read_one(file)?;
        card.account = Some(account.id.clone());
        let id = sioul_core::mailindex::bare_id(card.message_id.as_deref()?);
        if id.is_empty() || sioul_core::spam::labels::said_in(&self.said, &card).is_some() || sioul_core::spam::labels::handled(&self.backs, &account.id, &id) {
            return None;
        }
        // Blocked, or a stranger borrowing a name: set aside before any word on spam.
        let who = self.senders.who_of(&card);
        let borrowed = || sioul_core::lookalike::impersonation(&self.words.brands, card.from_name.as_deref(), card.sender_domain(), &self.own_domains).is_some();
        if who == sioul_core::reach::Who::Blocked || (who == sioul_core::reach::Who::Stranger && borrowed()) {
            return None;
        }
        let trust = sioul_core::spam::vouched::judged(&card, self.trusted(account), &self.own_domains);
        Some((card, trust))
    }

    /// Whether the row brings back the message stored at `file`: proven mail
    /// from someone you deal with (`dealings`).
    fn takes(&self, account: &Account, file: &Path, dealings: &sioul_core::spam::vouched::Dealings) -> bool {
        self.may_take(account, file).is_some_and(|(card, trust)| sioul_core::spam::vouched::vouched(&card, trust, dealings))
    }
}

/// Proven mail your provider put in Spam, among `files` of `account` (just
/// fetched into a Junk folder, or checked again for its Subject's tag),
/// brought back into the inbox as the matrix's row "Proven mail your
/// provider called spam" says when it says "Bring back" (`spam::vouched`,
/// part 2 of 4 November 2026): those the row takes (`Bringing::takes`), with
/// "Undo" for ten seconds, as your own moves; "Undo" leaves them where they
/// are, for good, on every device (`mailbox::left_in_junk`). How many.
pub(crate) fn bring_back(qt: &QtThread, shared: &Arc<Shared>, account: &Account, files: &[PathBuf]) -> usize {
    if files.is_empty() {
        return 0;
    }
    let works: Vec<Work> = brought_back(&load_config(), sioul_core::spam::vouched::current(), account, files).into_iter().map(|file| Work::Act { account: account.clone(), file, action: Action::BroughtBack }).collect();
    let n = works.len();
    if n == 0 {
        return 0;
    }
    let line = say("undo-brought-back", &[("n", n.to_string())]);
    // An act of yours waiting for its Undo keeps it: brought back at once, its line without
    // Undo (Spam on it sends it back), never taking the Undo of what you did.
    if yours_waiting(shared) {
        let pending = Arc::new(Pending { work: Work::Many(works), line, taken: AtomicBool::new(true), by: std::thread::current().id() });
        done(qt, shared, &pending);
    } else {
        schedule(qt, shared, Work::Many(works), line);
    }
    n
}

/// Whether an act of yours waits for its Undo: any work waiting but the row's own bringing back.
fn yours_waiting(shared: &Shared) -> bool {
    shared.pending.lock().is_ok_and(|list| list.iter().any(|p| !p.taken.load(Ordering::Relaxed) && !brought_back_only(&p.work)))
}

/// Whether `work` is the row's bringing back alone, nobody's act (`bring_back`).
fn brought_back_only(work: &Work) -> bool {
    matches!(work, Work::Many(works) if !works.is_empty() && works.iter().all(|w| matches!(w, Work::Act { action: Action::BroughtBack, .. })))
}

/// The row's bringing back in `work` undone: each of its messages left where
/// your provider put it, for good, on every device (`mailbox::left_in_junk`),
/// whether it came by itself or with your Not spam; the first problem said.
fn leave_brought_back(work: &Work) -> Option<String> {
    let Work::Many(works) = work else { return None };
    works
        .iter()
        .filter_map(|w| match w {
            Work::Act { account, file, action: Action::BroughtBack } => mailbox::left_in_junk(account, file).err().map(|e| e.sentence(tr(), &account.id)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .into_iter()
        .next()
}

/// Those of `files` of `account` that the row brings back, as `config` says
/// it (`[spam] proven`) and with `dealings`: none unless it says "Bring back".
fn brought_back(config: &Config, dealings: Arc<sioul_core::spam::vouched::Dealings>, account: &Account, files: &[PathBuf]) -> Vec<PathBuf> {
    if config.spam.proven() != sioul_core::spam::vouched::Proven::BringBack {
        return Vec::new();
    }
    let bringing = Bringing::load(config);
    files.iter().filter(|file| bringing.takes(account, file, &dealings)).cloned().collect()
}

/// Every folder of every address that syncs, by its key (`account/folder`),
/// with its directory: what the passes made once on this device walk.
fn synced_folders(config: &Config) -> Vec<(String, PathBuf)> {
    let mut folders = Vec::new();
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let root = account.maildir_path();
        for local in sioul_core::mailcache::folders(&root) {
            folders.push((format!("{}/{local}", account.id), root.join(&local)));
        }
    }
    folders
}

/// The index lines of files written again in place (`written`, each with its
/// folder's key), forgotten: they are read again at the next look.
fn forget_lines(written: &[(String, PathBuf)]) {
    let mut by_folder: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (key, path) in written {
        let unique = path.file_name().map(|n| maildir::unique_part(&n.to_string_lossy()).to_string()).unwrap_or_default();
        by_folder.entry(key.clone()).or_default().push(unique);
    }
    for (key, uniques) in &by_folder {
        if let Some((account, local)) = key.split_once('/') {
            sioul_core::mailcache::forget(account, local, uniques);
        }
    }
}

/// Mail stored before Sioul knew your provider's subject tags (part 2 of 4
/// November 2026), checked again once on this device, in the background
/// (`verify::recheck_tagged_once`): every folder of every address that
/// syncs. The messages whose stamp was written again (a signature verified
/// once the tag was taken off) have their index lines forgotten, so that
/// their Subject reads as proven; those lying in a Junk folder are brought
/// back as on arrival (`bring_back`). How many were written again.
pub(crate) fn recheck_tagged(qt: &QtThread, shared: &Arc<Shared>, config: &Config) -> usize {
    let accounts: Vec<&Account> = config.accounts.iter().filter(|a| a.syncs()).collect();
    let written = sioul_sync::verify::recheck_tagged_once(&synced_folders(config));
    // Each folder's index forgets them: their lines are read again, Subjects restored.
    forget_lines(&written);
    for account in accounts {
        let files: Vec<PathBuf> = written.iter().filter(|(key, _)| key.split_once('/').is_some_and(|(id, _)| id == account.id)).map(|(_, path)| path.clone()).collect();
        bring_back(qt, shared, account, &files);
    }
    written.len()
}

/// Stamps an earlier Sioul wrote long after the message arrived, softened
/// once on this device (`verify::soften_late_once`, the owner's rule of 16
/// December 2026): their failures said something of today's keys and
/// servers, not of the message, and turned old mail into forgeries. Every
/// folder of every address that syncs; the index lines of the files written
/// again forgotten. No DNS asked. How many were written again.
pub(crate) fn soften_late(config: &Config) -> usize {
    let written = sioul_sync::verify::soften_late_once(&synced_folders(config));
    forget_lines(&written);
    written.len()
}

/// Not spam said of proven mail (`said`: each message's account and file):
/// its domain is one you deal with now (`spam::vouched`), so the row brings
/// back at once the other proven mail from there lying in a Junk folder of
/// any address, as it would on arrival (`Bringing::may_take`), when it says
/// "Bring back"; at a domain millions share, the same address's alone. Only what the
/// folders' indexes hold is looked at (the mailbox fills them), nothing
/// parsed but the messages taken. The domains, for the line
/// ("post.example"), and those messages.
fn also_back(said: &[(Account, PathBuf)]) -> (String, Vec<(Account, PathBuf)>) {
    also_back_in(&load_config(), said)
}

/// `also_back`, as `config` says it.
fn also_back_in(config: &Config, said: &[(Account, PathBuf)]) -> (String, Vec<(Account, PathBuf)>) {
    if config.spam.proven() != sioul_core::spam::vouched::Proven::BringBack {
        return (String::new(), Vec::new());
    }
    let bringing = Bringing::load(config);
    // The proven messages said, by what their sender is dealt with by: its
    // organisational domain, or at a domain millions share its address alone.
    let key_of = |from: &str| sioul_core::spam::vouched::sender_key(&bringing.words, from);
    let mut domains: Vec<String> = Vec::new();
    for (account, file) in said {
        let Some(mut card) = maildir::read_one(file) else { continue };
        card.account = Some(account.id.clone());
        let trust = sioul_core::spam::vouched::judged(&card, bringing.trusted(account), &bringing.own_domains);
        if let Some(key) = card.from_address.as_deref().and_then(key_of).filter(|k| trust == sioul_core::trust::Trust::Verified && !domains.contains(k)) {
            domains.push(key);
        }
    }
    if domains.is_empty() {
        return (String::new(), Vec::new());
    }
    let mut others = Vec::new();
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let root = account.maildir_path();
        for folder in mailbox::folders(&account.id).into_iter().filter(|f| f.role == Role::Junk) {
            let lines = sioul_core::mailcache::recent(&account.id, &root, &folder.local, bringing.since, 0).lines;
            for (path, line) in lines.iter() {
                if line.from_address.as_deref().and_then(key_of).is_none_or(|k| !domains.contains(&k)) || said.iter().any(|(_, f)| f == path) {
                    continue;
                }
                // Its domain dealt with by your Not spam, which waits for its Undo: the row's own checks, and its proof.
                if bringing.may_take(account, path).is_some_and(|(_, trust)| trust == sioul_core::trust::Trust::Verified) {
                    others.push((account.clone(), path.clone()));
                }
            }
        }
    }
    (domains.join(", "), others)
}

/// An act on a message seen on its server only (a search's): reading and
/// flags at once, moves, archiving and the trash with "Undo"; what teaches
/// the spam filter needs the message here first.
fn act_on_server(qt: &QtThread, shared: &Arc<Shared>, place: ServerRef, action: &str, target: &str) {
    let Some(account) = load_config().account(&place.account).filter(|a| a.syncs()).cloned() else {
        set_status(qt, say("account-unknown", &[("id", place.account.clone())]));
        return;
    };
    let Some(action) = action_of(action, target, false) else { return };
    let line = match &action {
        Action::Read(_) | Action::Flag(_) => return act_now_many(qt, shared, Vec::new(), vec![(account, place)], action),
        Action::Archive => tr().text("undo-archived", None),
        Action::Trash => tr().text("undo-trashed", None),
        Action::Move(name) => {
            let title = mailbox::folders(&account.id).into_iter().find(|f| f.name == *name).map_or_else(|| name.clone(), |f| folder_title(&f));
            say("undo-moved", &[("folder", title)])
        }
        _ => {
            set_status(qt, tr().text("search-open-first", None));
            return;
        }
    };
    schedule(qt, shared, Work::Batch { account, files: Vec::new(), remote: vec![place], action }, line);
}

/// A sender blocked from one of their messages: the message goes into the
/// spam filter's label log (`spam::labels`). Blocking does not wait on it.
pub(crate) fn label_blocked(key: &str) {
    if let Some((account, file)) = locate(key) {
        let _ = mailbox::label(&account, &file, sioul_core::spam::labels::Source::Block);
    }
}

fn folder_title(folder: &Folder) -> String {
    if folder.role == Role::Other { folder.display.clone() } else { tr().text(folder.role.message_id(), None) }
}

/// What a key names, as an act on its message (`in_junk`: it is in a Junk
/// folder); None for what is not a message here.
fn action_of(action: &str, target: &str, in_junk: bool) -> Option<Action> {
    Some(match action {
        "read" => Action::Read(true),
        "unread" => Action::Read(false),
        "flag" => Action::Flag(true),
        "unflag" => Action::Flag(false),
        "archive" => Action::Archive,
        "trash" => Action::Trash,
        "junk" | "spam" => Action::Junk,
        "not-junk" => Action::NotJunk,
        // Your filter moved it into the Junk folder: back to the inbox.
        "not-spam" if in_junk => Action::NotJunk,
        "not-spam" => Action::NotSpam,
        "move" if !target.is_empty() => Action::Move(target.to_string()),
        // An agent's "It is forged" (into `target`, the folder for usurped mail) and "It is genuine"
        // (`agent_works`); the window's own go through `forged_act`.
        "forged" if !target.is_empty() => Action::Forged(target.to_string()),
        "genuine" => Action::Genuine,
        _ => return None,
    })
}

/// Whether a stored message is in a Junk folder of its account.
fn in_junk(account: &Account, file: &Path) -> bool {
    mailbox::folder_of(account, file).is_some_and(|f| f.role == Role::Junk)
}

/// What the window hands to act on, as JSON: keys, each one message, or a
/// mailbox row's keys (each address's copy, `mailbox::Row::keys`), one
/// message: `["a", ["b", "c"]]` is two messages, three copies.
pub(crate) fn rows_of(json: &str) -> Vec<Vec<String>> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Keyed {
        One(String),
        Row(Vec<String>),
    }
    let keyed: Vec<Keyed> = serde_json::from_str(json).unwrap_or_default();
    keyed
        .into_iter()
        .map(|k| match k {
            Keyed::One(key) => vec![key],
            Keyed::Row(keys) => keys,
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// How many messages: the rows with a copy still here or on its server.
fn messages_in(rows: &[Vec<String>], here: impl Fn(&str) -> bool) -> usize {
    rows.iter().filter(|row| row.iter().any(|k| here(k))).count()
}

/// "3 messages archived.", or "Archived." for one.
fn undo_line(many: &str, n: usize) -> String {
    let one = match many {
        "undo-many-archived" => "undo-archived",
        "undo-many-trashed" => "undo-trashed",
        "undo-many-deleted" => "undo-deleted",
        "undo-many-junked" => "undo-junked",
        "undo-many-not-junk" => "undo-not-junk",
        "undo-many-not-spam" => "undo-not-spam",
        _ => "",
    };
    if n == 1 && !one.is_empty() { tr().text(one, None) } else { say(many, &[("n", n.to_string())]) }
}

/// The same act on several messages (a selection, the review queue's "for
/// all", a mailbox row held by several addresses): reading and flagging at
/// once, the rest under one "Undo"; "spam" and "not-spam" as each message's
/// folder asks (`act`). Each of a row's copies is acted on (`rows_of`); the
/// line counts messages.
pub(crate) fn act_many(qt: &QtThread, shared: &Arc<Shared>, rows: &[Vec<String>], action: &str) {
    let Some(first) = action_of(action, "", false) else { return };
    let config = load_config();
    let keys: Vec<&String> = rows.iter().flatten().collect();
    let n = messages_in(rows, |k| ServerRef::is_key(k) || locate(k).is_some());
    let found: Vec<(Account, PathBuf)> = keys.iter().filter(|k| !ServerRef::is_key(k)).filter_map(|k| locate(k)).collect();
    // Seen on their server only (a search's).
    let remote: Vec<(Account, ServerRef)> = keys.iter().filter_map(|k| ServerRef::parse(k)).filter_map(|p| Some((config.account(&p.account).filter(|a| a.syncs())?.clone(), p))).collect();
    if found.is_empty() && remote.is_empty() {
        set_status(qt, tr().text("mail-message-gone", None));
        return;
    }
    if !moves(&first) {
        act_now_many(qt, shared, found, remote, first);
        return;
    }
    // Moved to the trash with others: what is there already stays there, never deleted for good.
    let (found, remote, n) = if first == Action::Trash { not_in_trash(found, remote, n) } else { (found, remote, n) };
    // Archiving and the trash: one connection per account, the messages of a folder as one set.
    if matches!(first, Action::Archive | Action::Trash) {
        let in_trash = !found.is_empty() && remote.is_empty() && found.iter().all(|(account, file)| mailbox::folder_of(account, file).is_some_and(|f| f.role == Role::Trash));
        let id = match (&first, in_trash) {
            (Action::Archive, _) => "undo-many-archived",
            (_, true) => "undo-many-deleted",
            _ => "undo-many-trashed",
        };
        let works = batches(found, remote, &first);
        schedule(qt, shared, Work::Many(works), undo_line(id, n));
        return;
    }
    if found.is_empty() {
        set_status(qt, tr().text("search-open-first", None));
        return;
    }
    let in_trash = found.iter().all(|(account, file)| mailbox::folder_of(account, file).is_some_and(|f| f.role == Role::Trash));
    let id = match (action, &first) {
        ("spam", _) => "undo-review-all-spam",
        ("not-spam", _) => "undo-review-all-not-spam",
        (_, Action::Archive) => "undo-many-archived",
        (_, Action::Junk) => "undo-many-junked",
        (_, Action::NotJunk) => "undo-many-not-junk",
        (_, Action::NotSpam) => "undo-many-not-spam",
        _ if in_trash => "undo-many-deleted",
        _ => "undo-many-trashed",
    };
    let line = undo_line(id, n);
    let said = matches!(first, Action::NotJunk | Action::NotSpam);
    let works: Vec<Work> = found
        .iter()
        .cloned()
        .filter_map(|(account, file)| {
            let action = action_of(action, "", in_junk(&account, &file))?;
            Some(Work::Act { account, file, action })
        })
        .collect();
    if !said {
        schedule(qt, shared, Work::Many(works), line);
        if first == Action::Junk {
            leave_after_spam(qt, shared, found.into_iter().map(|(_, file)| file).collect());
        }
        return;
    }
    // Not spam on proven mail: the same senders' other mail in a Junk folder comes back too, under
    // the same Undo; looked for off the window's thread (`also_back`), then scheduled.
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("mail", move || {
        let files: Vec<PathBuf> = found.iter().map(|(_, file)| file.clone()).collect();
        let stays = stay_on_lists(&qt, &shared, &files);
        let (domain, others) = also_back(&found);
        let (mut works, mut line) = (works, line + &stays);
        if !others.is_empty() {
            line = format!("{line} {}", say("undo-many-others-back", &[("n", others.len().to_string()), ("domain", domain)]));
            works.extend(others.into_iter().map(|(account, file)| Work::Act { account, file, action: Action::BroughtBack }));
        }
        schedule(&qt, &shared, Work::Many(works), line);
    });
}

/// The messages put in the trash without those there already, which another delete would
/// remove for good, and how many are left of `n`; all of them when every one is in the trash
/// (« Delete for good » is then what was asked, and said).
fn not_in_trash(found: Found, remote: Remote, n: usize) -> (Found, Remote, usize) {
    let trash = |role: Role| role == Role::Trash;
    let (here, others): (Found, Found) = found.into_iter().partition(|(account, file)| mailbox::folder_of(account, file).is_some_and(|f| trash(f.role)));
    let (there, elsewhere): (Remote, Remote) = remote.into_iter().partition(|(account, place)| mailbox::folders(&account.id).iter().any(|f| f.name == place.folder && trash(f.role)));
    if others.is_empty() && elsewhere.is_empty() {
        return (here, there, n);
    }
    let left = n.saturating_sub(here.len() + there.len()).max(1);
    (others, elsewhere, left)
}

/// Messages kept here, and those seen on their server only.
type Found = Vec<(Account, PathBuf)>;
type Remote = Vec<(Account, ServerRef)>;

/// Messages of several accounts, kept here or seen on their server only, as
/// one batch per account (`Work::Batch`).
fn batches(found: Vec<(Account, PathBuf)>, remote: Vec<(Account, ServerRef)>, action: &Action) -> Vec<Work> {
    let mut by_account: BTreeMap<String, (Account, Vec<PathBuf>, Vec<ServerRef>)> = BTreeMap::new();
    for (account, file) in found {
        by_account.entry(account.id.clone()).or_insert_with(|| (account, Vec::new(), Vec::new())).1.push(file);
    }
    for (account, place) in remote {
        by_account.entry(account.id.clone()).or_insert_with(|| (account, Vec::new(), Vec::new())).2.push(place);
    }
    by_account.into_values().map(|(account, files, remote)| Work::Batch { account, files, remote, action: action.clone() }).collect()
}

/// Messages dropped on a folder, of their account or of another one: those
/// of its account in one connection, a folder's as one set (`UID MOVE`);
/// those of another one copied there first, then taken off theirs.
pub(crate) fn move_many(qt: &QtThread, shared: &Arc<Shared>, rows: &[Vec<String>], account: &str, folder: &str) {
    let config = load_config();
    let Some(to) = config.account(account).filter(|a| a.syncs()).cloned() else {
        set_status(qt, say("account-unknown", &[("id", account.to_string())]));
        return;
    };
    let keys = one_per_row(rows, &to.id, |k| ServerRef::parse(k).map(|p| p.account).or_else(|| locate(k).map(|(a, _)| a.id)));
    let (mut files, mut remote, mut across) = (Vec::new(), Vec::new(), Vec::new());
    for key in &keys {
        if let Some(place) = ServerRef::parse(key) {
            // Already there: nothing to do.
            if place.account == to.id {
                if place.folder != folder {
                    remote.push(place);
                }
            } else if let Some(from) = config.account(&place.account).filter(|a| a.syncs()) {
                across.push(Work::AcrossRemote { from: from.clone(), place, to: to.clone(), folder: folder.to_string() });
            }
        } else if let Some((from, file)) = locate(key) {
            if from.id != to.id {
                across.push(Work::Across { from, file, to: to.clone(), folder: folder.to_string() });
            } else if mailbox::folder_of(&from, &file).is_none_or(|f| f.name != folder) {
                files.push(file);
            }
        }
    }
    let count = files.len() + remote.len() + across.len();
    if count == 0 {
        return;
    }
    let crossing = !across.is_empty();
    let mut works = across;
    if !files.is_empty() || !remote.is_empty() {
        works.insert(0, Work::Batch { account: to.clone(), files, remote, action: Action::Move(folder.to_string()) });
    }
    let title = mailbox::folders(&to.id).into_iter().find(|f| f.name == folder).map_or_else(|| folder.to_string(), |f| folder_title(&f));
    let n = count.to_string();
    let line = if crossing {
        say("undo-moved-across", &[("n", n), ("folder", title), ("account", to.address.clone().unwrap_or_else(|| to.id.clone()))])
    } else if count > 1 {
        say("undo-many-moved", &[("n", n), ("folder", title)])
    } else {
        say("undo-moved", &[("folder", title)])
    };
    schedule(qt, shared, Work::Many(works), line);
}

/// The one copy of each row that moves into a folder of `to`: the copy `to`
/// holds, else the row's first. Never a second copy of one message, which
/// would land beside the first; another address's copy stays where it is.
fn one_per_row(rows: &[Vec<String>], to: &str, account_of: impl Fn(&str) -> Option<String>) -> Vec<String> {
    rows.iter().filter_map(|row| row.iter().find(|k| account_of(k).as_deref() == Some(to)).or(row.first()).cloned()).collect()
}

/// Whether a refusal is the account's own, not one message's or one folder's:
/// its sign-in or its certificate (`is_lasting`), its server out of reach, a
/// wait its server asked, the keyring. Those are on the account's card (and,
/// lasting, its warm dot), said again at its next sync. A folder read-only or
/// gone (`Server`), a message not fetched here, in no folder Sioul knows,
/// renumbered, gone from the server or seen there only (`Said`) concern that
/// message alone: no card keeps them (review 48, R48-4). Every other `Said`
/// of an act is the account's (Microsoft declining it, its mailbox closed to
/// IMAP), and so is an answer naming another server (`Elsewhere`; review 49,
/// R49-5).
fn account_wide(e: &SyncError) -> bool {
    use sioul_sync::said;
    const OWN: [&str; 5] = [said::NOT_FETCHED, said::UNKNOWN_FOLDER, said::RENUMBERED, said::GONE, said::OPEN_FIRST];
    e.is_lasting() || matches!(e, SyncError::Network(_) | SyncError::Wait { .. } | SyncError::Keyring(_) | SyncError::Elsewhere(_)) || matches!(e, SyncError::Said(id, _) if !OWN.contains(id))
}

/// Whether the read mark's refusal is said as a sync's line (`act_now`): the
/// account's own (`account_wide`), or a server's refusal (`Server`) while the
/// account's card already says a problem (`card_problem`): one that comes
/// before any folder (a greeting other than OK, STARTTLS refused, a token's
/// server failing) is the sync's own, which sioul-sync does not mark apart
/// (review 49, R49-5). A message's or a folder's own refusal is told.
fn folded(e: &SyncError, card_problem: bool) -> bool {
    account_wide(e) || (card_problem && matches!(e, SyncError::Server(_)))
}

/// Reading and flagging: shown at once, then told to the server; put back if it refuses.
/// `asked`: the person's own act (a button), whose refusal is their answer;
/// false for the read mark that opening a message sends by the way (`opened`).
fn act_now(qt: &QtThread, shared: &Arc<Shared>, account: Account, file: PathBuf, action: Action, asked: bool) {
    let before = maildir::flags_of(&file);
    let after = match &action {
        Action::Read(true) => format!("{before}S"),
        Action::Read(false) => before.replace('S', ""),
        Action::Flag(true) => format!("{before}F"),
        Action::Flag(false) => before.replace('F', ""),
        _ => return,
    };
    let file = maildir::set_flags(&file, &after).unwrap_or(file);
    show_mail(qt, shared);
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("mail", move || {
        if let Err(e) = secret::password(&account).and_then(|p| mailbox::act(&account, &p, &file, &action)) {
            if let Some(now) = maildir::locate(&file) {
                let _ = maildir::set_flags(&now, &before);
            }
            let line = e.sentence(tr(), &account.id);
            let card_problem = shared.statuses.lock().is_ok_and(|statuses| statuses.get(&account.id).is_some_and(|(_, problem, _)| *problem));
            if asked || !folded(&e, card_problem) {
                // The person's button, or a refusal of this message or its folder alone (read-only,
                // gone, not fetched): no card keeps it, so it is said with the bar, on a phone too
                // (review 48, R48-4).
                tell(&qt, &shared, line);
            } else {
                // The read mark of a message opened, not an act of the person's, refused for the
                // whole account (refused, offline, a wait, the keyring): on its card and its warm
                // dot. Said as a sync's line: a computer says it, a phone folds it, so that every
                // message opened does not raise a bar (review 47, R47-1).
                crate::backend::set_status_background(&qt, &shared, line);
            }
            show_mail(&qt, &shared);
        }
    });
}

/// Reading and flagging several messages: shown at once, then each
/// account's server told in one connection; put back where it refuses.
fn act_now_many(qt: &QtThread, shared: &Arc<Shared>, found: Vec<(Account, PathBuf)>, remote: Vec<(Account, ServerRef)>, action: Action) {
    let letters = |before: &str| match &action {
        Action::Read(true) => format!("{before}S"),
        Action::Read(false) => before.replace('S', ""),
        Action::Flag(true) => format!("{before}F"),
        Action::Flag(false) => before.replace('F', ""),
        _ => before.to_string(),
    };
    type Marks = (Account, Vec<(PathBuf, String)>, Vec<ServerRef>);
    let mut by_account: BTreeMap<String, Marks> = BTreeMap::new();
    for (account, file) in found {
        let before = maildir::flags_of(&file);
        let file = maildir::set_flags(&file, &letters(&before)).unwrap_or(file);
        by_account.entry(account.id.clone()).or_insert_with(|| (account, Vec::new(), Vec::new())).1.push((file, before));
    }
    for (account, place) in remote {
        by_account.entry(account.id.clone()).or_insert_with(|| (account, Vec::new(), Vec::new())).2.push(place);
    }
    let keys: Vec<String> = by_account.values().flat_map(|(_, _, remote)| remote.iter().map(ServerRef::key)).collect();
    crate::mailsearch::marked(&keys, letters);
    show_mail(qt, shared);
    for (account, files, remote) in by_account.into_values() {
        let (qt, shared, action) = (qt.clone(), Arc::clone(shared), action.clone());
        crate::spawn_named("mail", move || {
            let paths: Vec<PathBuf> = files.iter().map(|(file, _)| file.clone()).collect();
            let pairs: Vec<(String, sioul_core::card::ImapOrigin)> = remote.iter().map(|p| (p.folder.clone(), p.origin)).collect();
            if let Err(e) = secret::password(&account).and_then(|p| mailbox::act_many(&account, &p, &paths, &pairs, &action)) {
                for (file, before) in &files {
                    if let Some(now) = maildir::locate(file) {
                        let _ = maildir::set_flags(&now, before);
                    }
                }
                tell(&qt, &shared, e.sentence(tr(), &account.id));
                show_mail(&qt, &shared);
            }
        });
    }
}

/// Opening a message marks it read, except while the window takes its own
/// pictures; and except on a device that is not for its address, where it
/// was opened through a door (the filter's boxes, "Show all mail now"): it
/// is read here only (`read_here`), never on its server, so that it stays
/// new on the device it is for, as the research found mail read on the phone
/// forgotten at the office (docs/areas.md, "Opened elsewhere"; review of
/// phase 2, M5). "Mark as read" in the reader marks it read everywhere.
/// Whether it was read here only.
pub(crate) fn opened(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> bool {
    if std::env::var_os("SIOUL_GRAB").is_some() {
        return false;
    }
    let Some((account, file)) = locate(key) else { return false };
    if maildir::flags_of(&file).contains('S') {
        return false;
    }
    if read_here_only(&account, &crate::hours::mode_now(&shared.hours)) {
        mark_read_here(&file);
        show_mail(qt, shared);
        return true;
    }
    act_now(qt, shared, account, file, Action::Read(true), false);
    false
}

/// Whether a message to `account`, opened now (`mode`, this device's
/// time), is read here only: its address is another device's
/// (`Mode::for_another`), what it is for read as the fold reads it
/// (`mailbox::area_of`: an address nobody classified is work's; review of
/// phase 2, N4).
pub(crate) fn read_here_only(account: &Account, mode: &sioul_core::quiet::Mode) -> bool {
    mode.for_another(sioul_core::mailbox::area_of(account))
}

/// This device's own list of the messages read here only, never shared.
fn read_here_path() -> PathBuf {
    sioul_core::config::state_dir().join("read-here.txt")
}

/// How long a message read here only is remembered so: past it, it shows new here again if still unread.
const READ_HERE_KEPT: i64 = 60 * 86_400;

/// A message read here only, written into this device's list (its file's unique name and when).
fn mark_read_here(file: &Path) {
    let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let unique = maildir::unique_part(&name).to_string();
    let now = jiff::Timestamp::now().as_second();
    let path = read_here_path();
    let _ = sioul_core::filelock::with_lock(&path, || {
        let kept: Vec<String> = crate::files::read_to_string(&path).unwrap_or_default().lines().filter(|line| line.rsplit_once('\t').is_some_and(|(one, at)| one != unique && at.parse::<i64>().is_ok_and(|at| now - at < READ_HERE_KEPT))).map(str::to_string).collect();
        let text = kept.into_iter().chain([format!("{unique}\t{now}")]).collect::<Vec<_>>().join("\n") + "\n";
        if let Some(dir) = path.parent() {
            let _ = crate::files::create_dir_all(dir);
        }
        sioul_core::filelock::replace(&path, text.as_bytes()).map_err(|e| e.to_string())
    });
    load_read_here();
}

/// This device's list of the messages read here only, given to the mail's rows (`view::set_read_here`).
fn load_read_here() {
    let text = crate::files::read_to_string(read_here_path()).unwrap_or_default();
    sioul_core::view::set_read_here(text.lines().filter_map(|line| line.split_once('\t').map(|(one, _)| one.to_string())).collect());
}

fn schedule(qt: &QtThread, shared: &Arc<Shared>, work: Work, line: String) {
    let pending = Arc::new(Pending { work, line: line.clone(), taken: AtomicBool::new(false), by: std::thread::current().id() });
    if let Ok(mut list) = shared.pending.lock() {
        list.push(Arc::clone(&pending));
    }
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_undo_line(QString::from(&line)));
    show(qt, shared);
    // An event deleted or left out: gone from the day and the agenda at once.
    let events = touches_pim(&pending.work);
    if events {
        crate::work::show_work(qt, shared);
        crate::pim::show_pim(qt, shared);
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("mail", move || {
        std::thread::sleep(Duration::from_secs(UNDO_SECONDS));
        finish(&qt, &shared, &pending);
    });
}

/// What waited, done now if nobody did it yet: its timer ran out, or the app is put away.
fn finish(qt: &QtThread, shared: &Arc<Shared>, pending: &Arc<Pending>) {
    if pending.taken.swap(true, Ordering::Relaxed) {
        return;
    }
    done(qt, shared, pending);
}

/// What waited, taken already: done, its line said, the pages drawn again.
fn done(qt: &QtThread, shared: &Arc<Shared>, pending: &Arc<Pending>) {
    // Done: the line says it, without "Undo" now.
    let mut moved = Vec::new();
    let line = perform_moving(&pending.work, shared, &mut moved).or_else(|| Some(pending.line.clone()));
    tell_moved(qt, &moved);
    forget(qt, shared, pending);
    tell_gone(qt, &pending.work);
    if let Some(line) = line {
        tell(qt, shared, line);
    }
    show(qt, shared);
    // The agenda drawn again whatever the work did: refused by the rule, the
    // event it hid comes back at once, not at the next redraw (low 23).
    if touches_pim(&pending.work) {
        crate::pim::show_pim(qt, shared);
        crate::work::show_work(qt, shared);
    }
    if matches!(pending.work, Work::LeaveLists { .. }) {
        crate::leave::look(qt, shared, true);
    }
}

/// Put away on a phone, Sioul may be stopped any moment: what waits for its
/// ten seconds is done now rather than lost (an event deleted would come back).
pub(crate) fn finish_all(qt: &QtThread, shared: &Arc<Shared>) {
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default() {
        finish(qt, shared, &pending);
    }
}

/// What waits for its ten seconds and leaves `hides` out of its list
/// (`offer_back_then`), done now: an act that crosses it comes after it. One
/// its timer took already is waited for until it is done. Never on the window's thread.
pub(crate) fn finish_hiding(qt: &QtThread, shared: &Arc<Shared>, hides: &str) {
    let waits = |pending: &Arc<Pending>| {
        let mut hidden = BTreeSet::new();
        later_hides(&pending.work, &mut hidden);
        hidden.contains(hides)
    };
    for pending in shared.pending.lock().map(|p| p.clone()).unwrap_or_default().iter().filter(|p| waits(p)) {
        finish(qt, shared, pending);
        let there = || shared.pending.lock().is_ok_and(|list| list.iter().any(|p| Arc::ptr_eq(p, pending)));
        let until = Instant::now() + Duration::from_secs(UNDO_SECONDS);
        while there() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Every watcher: mail, calendars and contacts.
fn every_watcher(shared: &Shared) -> Vec<Arc<sioul_sync::Control>> {
    let mut all: Vec<Arc<sioul_sync::Control>> = shared.watchers.lock().map(|w| w.values().cloned().collect()).unwrap_or_default();
    all.extend(shared.dav_watchers.lock().map(|w| w.values().cloned().collect::<Vec<_>>()).unwrap_or_default());
    all
}

/// How seldom the mailbox asks for the other folders' round (decision 19).
const BRING_EVERY: Duration = Duration::from_secs(60);

/// Whether the other folders' round may be asked now (`asked`: when it last
/// was, updated when it may): once a minute at most.
pub(crate) fn bring_due(asked: &mut Option<std::time::Instant>, now: std::time::Instant) -> bool {
    let due = asked.is_none_or(|at| now.saturating_duration_since(at) >= BRING_EVERY);
    if due {
        *asked = Some(now);
    }
    due
}

/// The mailbox shows on a phone (decision 19): every mail watcher fetches
/// now, its other folders with it (a nudge makes the round bring them), as
/// "Sync now" does but saying nothing; a watcher put away stays as it is.
pub(crate) fn bring_folders(shared: &Shared) {
    for control in shared.watchers.lock().map(|w| w.values().cloned().collect::<Vec<_>>()).unwrap_or_default() {
        control.nudge();
    }
}

/// Put away on a phone: the watchers keep only what notices new mail (the
/// inbox's IDLE); the other folders, calendars and GitHub wait for its return.
pub(crate) fn quiet_watchers(shared: &Shared) {
    for control in every_watcher(shared) {
        control.set_quiet(true);
    }
}

/// Back on a phone's screen, where pauses may have slept through hours: every
/// watcher fetches now (leaving quiet wakes it).
pub(crate) fn wake_watchers(shared: &Shared) {
    for control in every_watcher(shared) {
        control.set_quiet(false);
        control.nudge();
    }
}

/// A note in the trash: "Undo" stays offered for a moment, as for mail.
pub(crate) fn offer_untrash(qt: &QtThread, shared: &Arc<Shared>, trashed: String, path: String, line: String) {
    schedule(qt, shared, Work::Untrash { trashed, path }, line);
}

/// The day closed: "Undo" stays offered for a moment, as for mail.
pub(crate) fn rest(qt: &QtThread, shared: &Arc<Shared>, previous: sioul_core::quiet::Overrides, after: sioul_core::quiet::Overrides, line: String) {
    schedule(qt, shared, Work::Rest { previous, after }, line);
}

/// A change made already (a drag): "Undo" stays offered for a moment, as for
/// mail, and `back` puts back what was there.
pub(crate) fn offer_back(qt: &QtThread, shared: &Arc<Shared>, line: String, back: impl Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync + 'static) {
    schedule(qt, shared, Work::Back { back: Box::new(back) }, line);
}

/// What an `offer_back` closure returns when its putting back reads or writes
/// files: `work`'s problem, "" for none. Every Undo's putting back runs on the
/// Undo's own worker (`undo`, `Shared::undo_writes`), never on the window's
/// thread (the rule of 15 December; review 92 R92-16 first gave each such
/// closure a thread of its own, when `undo` ran them on the window's thread);
/// `work` runs here, in the order of the Undos pressed, and its problem is
/// the line `undo` says, never « Undone ». `_name` names the work for whoever
/// reads the code.
pub(crate) fn back_on_its_thread(qt: &QtThread, shared: &Arc<Shared>, _name: &str, work: impl FnOnce(&QtThread, &Arc<Shared>) -> String + Send + 'static) -> String {
    work(qt, shared)
}

/// `offer_back` for a change in effect already (`back` puts it back) that leaves `later` to do
/// once its ten seconds end: one line, one "Undo", which runs `back` and drops `later`; past
/// them, `later` is done on the timer's thread and says its own line, if any. `hides`: the
/// thing's address, left out of its list meanwhile (`hidden_later`), "" for none.
pub(crate) fn offer_back_then(
    qt: &QtThread,
    shared: &Arc<Shared>,
    line: String,
    hides: String,
    back: impl Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync + 'static,
    later: impl Fn(&Shared) -> Option<String> + Send + Sync + 'static,
) {
    schedule(qt, shared, later_work(hides, Box::new(back), Box::new(later)), line);
}

/// `offer_back_then`'s work: what is put back at "Undo", then what waits for the time.
fn later_work(hides: String, back: Box<dyn Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync>, later: Box<dyn Fn(&Shared) -> Option<String> + Send + Sync>) -> Work {
    Work::Many(vec![Work::Back { back }, Work::Later { hides, act: later }])
}

/// Where a make begins (`pending_mark`): the acts waiting for Undo then, and
/// the thread that makes. `fold_backs` folds what this thread offered since,
/// by identity: the list shrinks when an earlier act's ten seconds end, and
/// grows with another thread's acts (a box ticked, a message moved) during
/// the make (review 9 R9-2: a mark by the list's length took them in, or left
/// the make's own save out).
pub(crate) struct Mark {
    before: Vec<Arc<Pending>>,
    by: std::thread::ThreadId,
}

/// The mark a make folds from (`fold_backs`), taken on the thread that makes.
pub(crate) fn pending_mark(shared: &Shared) -> Mark {
    Mark { before: shared.pending.lock().map(|list| list.clone()).unwrap_or_default(), by: std::thread::current().id() }
}

/// The changes this thread offered back since `mark` (`offer_back`, each with
/// its own Undo), folded into one, said by `line`: one change made of several
/// writes (a new event and what its card held, creation design §8 row 6) is
/// undone whole by one Undo, which runs each of their backs, the last first,
/// and says what went wrong in any. Acts of another kind than a change in
/// effect (a message moved, a list left), and another thread's, are left as
/// they are. Nothing folded when fewer than two were offered.
pub(crate) fn fold_backs(qt: &QtThread, shared: &Arc<Shared>, mark: &Mark, line: String) {
    let folded = {
        let Ok(mut list) = shared.pending.lock() else { return };
        folded_since(&mut list, mark)
    };
    if folded.is_empty() {
        return;
    }
    offer_back(qt, shared, line, move |qt, shared| {
        let problems: Vec<String> = folded
            .iter()
            .filter_map(|pending| match &pending.work {
                Work::Back { back } => Some(back(qt, shared)),
                _ => None,
            })
            .filter(|problem| !problem.is_empty())
            .collect();
        problems.join(" ")
    });
}

/// `fold_backs`' choice: the changes in effect the mark's thread offered back
/// since the mark (not among `mark.before`), still waiting, taken off `list`
/// and marked taken (their own timers then end without a word), the last
/// first; none when fewer than two.
fn folded_since(list: &mut Vec<Arc<Pending>>, mark: &Mark) -> Vec<Arc<Pending>> {
    let ours = |p: &Arc<Pending>| p.by == mark.by && matches!(p.work, Work::Back { .. }) && !p.taken.load(Ordering::Relaxed) && !mark.before.iter().any(|b| Arc::ptr_eq(b, p));
    let since: Vec<usize> = (0..list.len()).filter(|&i| ours(&list[i])).collect();
    if since.len() < 2 {
        return Vec::new();
    }
    let mut folded = Vec::new();
    for &i in since.iter().rev() {
        let pending = list.remove(i);
        if !pending.taken.swap(true, Ordering::Relaxed) {
            folded.push(pending);
        }
    }
    folded
}

/// `offer_back` for a change that no list or page shows, a box of a task's
/// notes ticked (`work::check_said`): its line with Undo, and nothing made
/// again, neither as it is offered nor when its ten seconds end, where
/// `schedule` makes the Porch, the budgets, the accounts and the mailbox
/// again for the acts that move mail. Undo itself goes through `undo`. Returned for `offer_again`.
pub(crate) fn offer_back_quietly(qt: &QtThread, shared: &Arc<Shared>, line: String, back: impl Fn(&QtThread, &Arc<Shared>) -> String + Send + Sync + 'static) -> Arc<Pending> {
    let pending = Arc::new(Pending { work: Work::Back { back: Box::new(back) }, line: line.clone(), taken: AtomicBool::new(false), by: std::thread::current().id() });
    if let Ok(mut list) = shared.pending.lock() {
        list.push(Arc::clone(&pending));
    }
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_undo_line(QString::from(&line)));
    let (qt, shared, offered) = (qt.clone(), Arc::clone(shared), Arc::clone(&pending));
    crate::spawn_named("undo-quiet", move || {
        std::thread::sleep(Duration::from_secs(UNDO_SECONDS));
        // Its time over: the line said without Undo, nothing done or drawn again.
        if !pending.taken.swap(true, Ordering::Relaxed) {
            forget(&qt, &shared, &pending);
            tell(&qt, &shared, pending.line.clone());
        }
    });
    offered
}

/// `line` said in the place of what `offered` said (`offer_back_quietly`), with the same Undo and
/// its ten seconds anew: why a second press changed nothing shows, where the first one's line hid
/// it. None when that Undo is over, or is not the last one offered: nothing is said then.
pub(crate) fn offer_again(qt: &QtThread, shared: &Arc<Shared>, offered: &Arc<Pending>, line: String) -> Option<Arc<Pending>> {
    {
        let mut list = shared.pending.lock().ok()?;
        if !list.iter().rev().find(|p| !p.taken.load(Ordering::Relaxed)).is_some_and(|p| Arc::ptr_eq(p, offered)) || offered.taken.swap(true, Ordering::Relaxed) {
            return None;
        }
        list.retain(|p| !Arc::ptr_eq(p, offered));
    }
    let offered = Arc::clone(offered);
    Some(offer_back_quietly(qt, shared, line, move |qt, shared| match &offered.work {
        Work::Back { back } => back(qt, shared),
        _ => String::new(),
    }))
}

/// Takes a pending act off the list; the one before it, if any, can still be undone.
fn forget(qt: &QtThread, shared: &Shared, pending: &Arc<Pending>) {
    if touches_pim(&pending.work) {
        PIM_ENDED.fetch_add(1, Ordering::Relaxed);
    }
    let next = shared
        .pending
        .lock()
        .map(|mut list| {
            list.retain(|p| !Arc::ptr_eq(p, pending));
            list.iter().rev().find(|p| !p.taken.load(Ordering::Relaxed)).map(|p| p.line.clone()).unwrap_or_default()
        })
        .unwrap_or_default();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_undo_line(QString::from(&next)));
}

/// The window told where moved messages' files went (`mail_moved`): a
/// message open there follows its file.
fn tell_moved(qt: &QtThread, moved: &[(PathBuf, PathBuf)]) {
    if moved.is_empty() {
        return;
    }
    let pairs: Vec<[String; 2]> = moved.iter().map(|(before, after)| [before.display().to_string(), after.display().to_string()]).collect();
    let json = serde_json::to_string(&pairs).unwrap_or_default();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().mail_moved(QString::from(&json)));
}

/// Does what waited; returns what the status line says about it, if anything.
fn perform(work: &Work, shared: &Shared) -> Option<String> {
    perform_moving(work, shared, &mut Vec::new())
}

/// `perform`, where moved messages' files went added to `moved`.
fn perform_moving(work: &Work, shared: &Shared, moved: &mut Vec<(PathBuf, PathBuf)>) -> Option<String> {
    match work {
        // The file as it is now: a mark of the same ask renamed it meanwhile (an agent's "read, then archive").
        Work::Act { account, file, action } => match secret::password(account).and_then(|p| mailbox::act(account, &p, &maildir::locate(file).unwrap_or_else(|| file.clone()), action)) {
            Ok(followed) => {
                moved.extend(followed);
                nudge(shared, &account.id);
                // Your word changes whom you deal with (`spam::vouched`): gathered again at the next ask.
                if said_by(action).is_some() {
                    sioul_core::spam::vouched::forget();
                }
                None
            }
            Err(e) => Some(e.sentence(tr(), &account.id)),
        },
        Work::Across { from, file, to, folder } => {
            let done = secret::password(from).and_then(|p| secret::password(to).and_then(|q| mailbox::move_across(from, &p, file, to, &q, folder)));
            match done {
                Ok(followed) => {
                    moved.extend(followed);
                    nudge(shared, &from.id);
                    nudge(shared, &to.id);
                    None
                }
                Err(e) => Some(e.sentence(tr(), &from.id)),
            }
        }
        Work::Batch { account, files, remote, action } => {
            let pairs: Vec<(String, sioul_core::card::ImapOrigin)> = remote.iter().map(|p| (p.folder.clone(), p.origin)).collect();
            match secret::password(account).map(|p| mailbox::act_many_told(account, &p, files, &pairs, action)) {
                Ok(acted) => {
                    // What moved before a refusal is followed all the same: an open message keeps its file.
                    let some = !acted.done.is_empty();
                    moved.extend(acted.moved);
                    if some || acted.problem.is_none() {
                        nudge(shared, &account.id);
                    }
                    if acted.problem.is_none() {
                        crate::mailsearch::forget(&remote.iter().map(ServerRef::key).collect::<Vec<_>>());
                    }
                    acted.problem.map(|e| e.sentence(tr(), &account.id))
                }
                Err(e) => Some(e.sentence(tr(), &account.id)),
            }
        }
        Work::AcrossRemote { from, place, to, folder } => {
            let moved = secret::password(from).and_then(|p| secret::password(to).and_then(|q| mailbox::move_across_from_server(from, &p, &place.folder, place.origin, to, &q, folder)));
            match moved {
                Ok(()) => {
                    nudge(shared, &from.id);
                    nudge(shared, &to.id);
                    crate::mailsearch::forget(&[place.key()]);
                    None
                }
                Err(e) => Some(e.sentence(tr(), &from.id)),
            }
        }
        // Each in turn; the first problem is said, the others are still done.
        Work::Many(works) => works.iter().filter_map(|w| perform_moving(w, shared, moved)).collect::<Vec<_>>().into_iter().next(),
        Work::Send { draft } => Some(send_now(draft, shared)),
        Work::SendSigned { draft, account, outgoing } => Some(send_signed_now(draft, account, outgoing, shared)),
        Work::Discard { draft } => {
            if let Some(draft) = Draft::by_id(draft) {
                draft.discard();
            }
            None
        }
        // Through the one rule, on the file as it is now: one become a meeting with others meanwhile stays.
        Work::Remove { account, file } => {
            // A task taken out: the letters it stood for are free again (review of e5bd27b, later 6),
            // by the task's own UID (`letters::untie_removed`), read before the file goes.
            let before = crate::files::read_to_string(file).ok();
            match sioul_core::vdir::remove_item(file) {
                Ok(()) => {
                    crate::pim::nudge(shared, account);
                    let config = load_config();
                    // A card of a set that lets go of deleted cards (GitHub's people): never made again.
                    if let Some(text) = &before {
                        crate::extensions::let_go_removed(text);
                    }
                    if let (Some(text), Some(root)) = (before, config.records_root()) {
                        crate::letters::untie_removed(&root, &text);
                    }
                    None
                }
                Err(e) => Some(e),
            }
        }
        Work::RemoveCancelled { account, file, cancel } => {
            if sioul_core::vdir::calendar_read_only(file) == Some(true) {
                return Some(tr().text("agenda-read-only", None));
            }
            // The file as it is now, read again: still the meeting its organizer
            // cancelled whole, or nothing is taken out (the check of ef8c0ca, low 27).
            let now = match crate::files::read_to_string(file) {
                Ok(now) => now,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
                Err(e) => return Some(format!("{}: {e}", file.display())),
            };
            if !matches!(sioul_core::agenda::cancellation(&now, cancel, &sioul_core::agenda::own_for(file, &now, &sioul_core::agenda::own_addresses())), sioul_core::agenda::Cancellation::Whole) {
                return Some(tr().text("invitation-cancel-changed", None));
            }
            match crate::files::remove_file(file) {
                Ok(()) => {
                    crate::pim::nudge(shared, account);
                    None
                }
                Err(e) => Some(format!("{}: {e}", file.display())),
            }
        }
        Work::Rest { .. } | Work::Untrash { .. } | Work::Back { .. } => None,
        Work::Later { act, .. } => act(shared),
        Work::Unsubscribe { list, sender, account, way, .. } => Some(unsubscribe_now(list, sender, account, way, shared)),
        Work::LeaveLists { keys } => Some(crate::leave::perform(keys, shared)),
        Work::Filters { planned } => {
            let said = crate::filters::perform(planned);
            for (account, _) in planned {
                nudge(shared, &account.id);
            }
            said
        }
        Work::Skip { account, file, start } => {
            // One time left out is a deletion of it: never of a meeting with others, nor in a calendar you only read.
            let change = sioul_core::agenda::Change::Delete;
            if let Err(refusal) = sioul_core::agenda::guard(file, change) {
                return Some(tr().text(refusal.word(&change), None));
            }
            let skipped = crate::files::read_to_string(file).ok().and_then(|text| sioul_core::agenda::skip_occurrence(&text, *start));
            match skipped.map(|text| sioul_core::vdir::write_item(file, &text)) {
                Some(Ok(())) => {
                    crate::pim::nudge(shared, account);
                    None
                }
                Some(Err(e)) => Some(e),
                None => Some(tr().text("agenda-gone", None)),
            }
        }
    }
}

/// The account's watcher fetches now: a moved message shows in its new folder,
/// a sent one in Sent.
fn nudge(shared: &Shared, account: &str) {
    if let Some(control) = shared.watchers.lock().ok().and_then(|w| w.get(account).cloned()) {
        control.nudge();
    }
}

fn send_now(id: &str, shared: &Shared) -> String {
    let Some(draft) = Draft::by_id(id) else { return tr().text("mail-draft-gone", None) };
    let config = load_config();
    let Some(account) = config.account(&draft.account).filter(|a| a.syncs()).cloned() else {
        return say("account-unknown", &[("id", draft.account.clone())]);
    };
    let mut moved = None;
    let mut message_id = None;
    let sent = secret::password(&account).and_then(|p| sioul_sync::send::send_draft_as(&config_path(), &account, &p, &draft, tr(), &mut moved, &mut message_id));
    // Gone out to everyone (a part refused: not done): tied to the task its draft was written for.
    if matches!(sent, Ok(()) | Err(SyncError::NotFiled(_))) {
        sent_for_tasks(&draft, message_id.as_deref());
    }
    with_move(&moved, &account.id, match sent {
        Ok(()) => {
            // An invoice's mail ("Write the mail") left: the invoice is marked sent, when it carried it to its client.
            crate::invoices::sent_with(shared, &draft, &[]);
            draft.discard();
            nudge(shared, &account.id);
            tr().text("mail-sent", None)
        }
        Err(e @ SyncError::NotFiled(_)) => {
            crate::invoices::sent_with(shared, &draft, &[]);
            draft.discard();
            e.sentence(tr(), &account.id)
        }
        Err(e @ SyncError::PartlySent { .. }) => {
            crate::invoices::sent_with(shared, &draft, missed_of(&e));
            keep_for_those_missed(draft, &e);
            e.sentence(tr(), &account.id)
        }
        // It may have left: never said « not sent »; the draft stays.
        Err(e) if e.may_have_left() => e.sentence(tr(), &account.id),
        Err(e) => say("mail-not-sent", &[("detail", e.sentence(tr(), &account.id))]),
    })
}

/// A message sent from a draft its task's own "Write…" made (`Draft::for_task`):
/// the tie written in `links.toml` as Send's (`wiring::engine::SENT_FOR`: the
/// message sent, made from the task), so that the rules that follow what you
/// send ("Send marks the task done") find the task, on every device, once the
/// sent copy is fetched. Nothing for a draft only tied to tasks (context, an
/// agent's links): sending it does no task. A project its draft is tied to is
/// tied to the message as the person's own tie would be. A draft letter whose
/// PDF it carried (`wiring::handed::carried`) is tied as the task is: the
/// rules mark it sent. An invoice its draft is tied to (« Write the mail ») is
/// tied to the message too: what an invoice is kept from, its mail is, whoever
/// it went to (`Consent::keep_addresses`).
fn sent_for_tasks(draft: &Draft, message_id: Option<&str>) {
    let Some(id) = message_id.filter(|id| !id.is_empty()) else { return };
    let edges = edges_sent(draft, id, letters_carried(draft));
    if !edges.is_empty()
        && let Err(e) = sioul_core::links::LocalLinks::add_all(&sioul_core::links::LocalLinks::default_path(), &edges)
    {
        eprintln!("sioul: a message sent, its tasks: {e}");
    }
}

/// The ties a message sent takes from its draft (`sent_for_tasks`), `letters` those it carried.
fn edges_sent(draft: &Draft, id: &str, letters: Vec<String>) -> Vec<sioul_core::links::Edge> {
    use sioul_core::links::Kind;
    let message = sioul_core::links::mail_uri(id);
    Some(draft.for_task.trim())
        .filter(|uid| !uid.is_empty())
        .map(|uid| sioul_core::links::Edge { from: message.clone(), to: sioul_core::links::task_uri(uid), how: sioul_core::wiring::engine::SENT_FOR.into() })
        .into_iter()
        // The projects its draft is tied to (« Hand over… »): its answer joins them with it. And the invoices.
        .chain(draft.links.iter().filter(|uri| matches!(sioul_core::links::kind_of(uri), Kind::Project | Kind::Invoice)).map(|uri| sioul_core::links::Edge { from: message.clone(), to: uri.clone(), how: "link".into() }))
        .chain(letters.into_iter().map(|uri| sioul_core::links::Edge { from: message.clone(), to: uri, how: sioul_core::wiring::engine::SENT_FOR.into() }))
        .collect()
}

/// The draft letters whose PDF the draft carries, read before it goes.
fn letters_carried(draft: &Draft) -> Vec<String> {
    if !draft.links.iter().any(|uri| sioul_core::links::kind_of(uri) == sioul_core::links::Kind::Letter) {
        return Vec::new();
    }
    let Some(places) = load_config().places() else { return Vec::new() };
    sioul_core::letters::Letters::load_at(&places).map(|letters| sioul_core::wiring::handed::carried(&letters, &draft.links, &draft.attachments)).unwrap_or_default()
}

/// What the status line says of a message sent, and then, once, of the
/// sending server it moved to on the way (`sioul_sync::send::Moved`).
pub(crate) fn with_move(moved: &Option<sioul_sync::send::Moved>, account: &str, said: String) -> String {
    match moved {
        Some(moved) => format!("{said} {}", moved.sentence(tr(), account)),
        None => said,
    }
}

/// The recipients a send's server refused: an invoice is not sent to a client among them.
fn missed_of(sent: &SyncError) -> &[String] {
    match sent {
        SyncError::PartlySent { missed, .. } => missed,
        _ => &[],
    }
}

/// Sent to everyone but some Bcc recipients: the draft stays, addressed to
/// them alone (`Draft::to_those_missed`), its text kept for them.
fn keep_for_those_missed(mut draft: Draft, sent: &SyncError) {
    if let SyncError::PartlySent { missed, .. } = sent {
        draft.to_those_missed(missed);
        let _ = draft.save();
    }
}

/// Sends what was built and signed at Send, as built; then the draft goes.
fn send_signed_now(id: &str, account: &Account, outgoing: &compose::Outgoing, shared: &Shared) -> String {
    let mut moved = None;
    let sent = secret::password(account).and_then(|p| sioul_sync::send::send_built(&config_path(), account, &p, outgoing, &mut moved));
    if matches!(sent, Ok(()) | Err(SyncError::NotFiled(_)))
        && let Some(draft) = Draft::by_id(id)
    {
        sent_for_tasks(&draft, sioul_core::compose::message_id_of(&outgoing.raw).as_deref());
    }
    // An invoice's mail ("Write the mail") left: the invoice is marked sent, then the draft goes.
    let discard = || {
        if let Some(draft) = Draft::by_id(id) {
            crate::invoices::sent_with(shared, &draft, &[]);
            draft.discard();
        }
    };
    with_move(&moved, &account.id, match sent {
        Ok(()) => {
            discard();
            nudge(shared, &account.id);
            tr().text("mail-sent", None)
        }
        Err(e @ SyncError::NotFiled(_)) => {
            discard();
            e.sentence(tr(), &account.id)
        }
        Err(e @ SyncError::PartlySent { .. }) => {
            if let Some(draft) = Draft::by_id(id) {
                crate::invoices::sent_with(shared, &draft, missed_of(&e));
                keep_for_those_missed(draft, &e);
            }
            e.sentence(tr(), &account.id)
        }
        // It may have left: never said « not sent »; the draft stays.
        Err(e) if e.may_have_left() => e.sentence(tr(), &account.id),
        Err(e) => say("mail-not-sent", &[("detail", e.sentence(tr(), &account.id))]),
    })
}

/// What a message offers to leave its list (docs/client.md, "Unsubscribing"),
/// judged as the Reader judges it, and the account a request by mail goes
/// out from: the one the message came to, when it sends.
fn unsubscribe_offer(config: &Config, senders: &sioul_core::porch::Senders, triaged: &sioul_core::porch::Triaged) -> Option<(unsubscribe::Offer, Option<Account>)> {
    let offer = sioul_sync::unsubscribe::offer_of(config, senders, triaged)?;
    let sender = triaged.card.account.as_deref().and_then(|id| config.account(id)).filter(|a| a.syncs() && a.address.is_some()).cloned();
    Some((offer, sender))
}

/// Whether leaving the list `key` already waits for its Undo.
fn unsubscribe_waits(shared: &Shared, key: &str) -> bool {
    shared.pending.lock().is_ok_and(|p| p.iter().any(|p| !p.taken.load(Ordering::Relaxed) && matches!(&p.work, Work::Unsubscribe { list, .. } if list.key == key)))
}

/// The Reader's button for a message: none when it names no way out of a list.
pub(crate) fn unsubscribe_view(config: &Config, senders: &sioul_core::porch::Senders, triaged: &sioul_core::porch::Triaged) -> Option<unsubscribe::UnsubscribeView> {
    let (offer, sender) = unsubscribe_offer(config, senders, triaged)?;
    let record = unsubscribe::Record::load(&unsubscribe::Record::default_path());
    let from = sender.as_ref().and_then(|a| a.address.as_deref());
    Some(unsubscribe::view(&offer, &record, from, tr(), sioul_core::zone::now().date()))
}

/// One click on "Unsubscribe": one click (RFC 8058) or a message to the list
/// waits ten seconds with "Undo", as sending does; a list that takes it only
/// on its web page has the page returned, to open in the browser, at once.
/// What cannot be done is said in the status line, the button's tip.
pub(crate) fn unsubscribe(qt: &QtThread, shared: &Arc<Shared>, config: &Config, senders: &sioul_core::porch::Senders, triaged: Option<sioul_core::porch::Triaged>) -> String {
    let Some(triaged) = triaged else {
        set_status(qt, tr().text("mail-message-gone", None));
        return String::new();
    };
    let Some((offer, sender)) = unsubscribe_offer(config, senders, &triaged) else { return String::new() };
    let record = unsubscribe::Record::default_path();
    let shown = unsubscribe::view(&offer, &unsubscribe::Record::load(&record), sender.as_ref().and_then(|a| a.address.as_deref()), tr(), sioul_core::zone::now().date());
    if !shown.offered {
        tell(qt, shared, shown.tip);
        return String::new();
    }
    // A demo profile stays off the network.
    if crate::backend::offline() {
        tell(qt, shared, tr().text("unsubscribe-demo", None));
        return String::new();
    }
    let list = offer.list.clone();
    let address = triaged.card.from_address.clone().unwrap_or_default();
    match offer.way {
        Ok(unsubscribe::Way::Page { url }) => {
            let left = unsubscribe::Left { key: list.key.clone(), name: list.name.clone(), address, way: "page".into(), at: sioul_core::zone::now().timestamp().as_second() };
            if let Err(e) = unsubscribe::Record::add(&record, left) {
                set_status(qt, e);
            }
            tell(qt, shared, say("unsubscribe-page-open", &[("list", list.name)]));
            url
        }
        Ok(way) => {
            let line = say("unsubscribe-pending", &[("list", list.name.clone())]);
            // Asked already, still waiting: its line again, not a second request.
            if unsubscribe_waits(shared, &list.key) {
                let _ = qt.queue(move |mut sioul| sioul.as_mut().set_undo_line(QString::from(&line)));
                return String::new();
            }
            let account = sender.map(|a| a.id).unwrap_or_default();
            schedule(qt, shared, Work::Unsubscribe { list, sender: address, account, way, by_spam: false }, line);
            String::new()
        }
        Err(_) => String::new(),
    }
}

/// Leaves a list, its ten seconds gone: posts the one click, or sends the
/// message from `account` as any message is sent (a copy in Sent, which
/// Gmail files itself). Done, it is kept in the record. Returns what the
/// status line says.
fn unsubscribe_now(list: &unsubscribe::List, sender: &str, account: &str, way: &unsubscribe::Way, shared: &Shared) -> String {
    let failed = |why: String| say("unsubscribe-failed", &[("list", list.name.clone()), ("why", why)]);
    let done = |way: &str| {
        let left = unsubscribe::Left { key: list.key.clone(), name: list.name.clone(), address: sender.to_string(), way: way.to_string(), at: sioul_core::zone::now().timestamp().as_second() };
        unsubscribe::Record::add(&unsubscribe::Record::default_path(), left).err()
    };
    match way {
        unsubscribe::Way::OneClick { url } => {
            let outcome = sioul_sync::unsubscribe::one_click(url);
            let unwritten = matches!(outcome, Ok(sioul_sync::unsubscribe::Outcome::Done)).then(|| done("one-click")).flatten();
            unwritten.unwrap_or_else(|| sioul_sync::unsubscribe::sentence(&list.name, &outcome, tr()))
        }
        unsubscribe::Way::Mail { to, subject, body } => {
            let config = load_config();
            let Some(account) = config.account(account).filter(|a| a.syncs()).cloned() else {
                return failed(say("account-unknown", &[("id", account.to_string())]));
            };
            let me = account.address.clone().unwrap_or_default();
            let name = sioul_core::persons::from_name(account.name.as_deref(), &sioul_core::persons::here());
            let mut moved = None;
            let sent = unsubscribe::request((&name, &me), to, subject, body, sioul_core::zone::now().timestamp().as_second()).and_then(|outgoing| {
                let password = secret::password(&account).map_err(|e| e.sentence(tr(), &account.id))?;
                match sioul_sync::send::send_built(&config_path(), &account, &password, &outgoing, &mut moved) {
                    // Sent; a copy not filed in Sent changes nothing for the list.
                    Ok(()) | Err(SyncError::NotFiled(_)) => Ok(()),
                    Err(e) => Err(e.sentence(tr(), &account.id)),
                }
            });
            let said = match sent {
                Ok(()) => {
                    nudge(shared, &account.id);
                    done("mail").unwrap_or_else(|| say("unsubscribe-done-mail", &[("list", list.name.clone()), ("to", to.clone())]))
                }
                Err(why) => failed(why),
            };
            with_move(&moved, &account.id, said)
        }
        unsubscribe::Way::Page { .. } => String::new(),
    }
}

/// Cancels the newest act still waiting; a send or a discard gives back its
/// draft, whose window opens again. On the window's thread only what is in
/// memory: the act taken off the list (shown again at once), a draft given
/// back, what waited simply never done. Whatever puts files back (`puts_back`)
/// goes to the Undo's own worker (`Shared::undo_writes`), one Undo after the
/// other in the order pressed, never on the window's thread (the owner's rule
/// of 15 December 2026); the status line says « Undone », or what went wrong,
/// once it is done.
pub(crate) fn undo(qt: &QtThread, shared: &Arc<Shared>) -> Option<String> {
    let pending = shared.pending.lock().ok()?.iter().rev().find(|p| !p.taken.load(Ordering::Relaxed)).cloned()?;
    if pending.taken.swap(true, Ordering::Relaxed) {
        set_status(qt, tr().text("undo-too-late", None));
        return None;
    }
    forget(qt, shared, &pending);
    show(qt, shared);
    if puts_back(&pending.work) {
        let (worker_qt, worker_shared) = (qt.clone(), Arc::clone(shared));
        shared.undo_writes.put(
            "undo",
            Box::new(move || {
                let line = put_back(&worker_qt, &worker_shared, &pending.work);
                tell(&worker_qt, &worker_shared, line);
            }),
        );
        return None;
    }
    let (line, draft) = match &pending.work {
        Work::Send { draft } | Work::SendSigned { draft, .. } => (tr().text("undo-send-undone", None), Some(draft.clone())),
        Work::Discard { draft } => (tr().text("undo-done", None), Some(draft.clone())),
        // A task or an event deleted, an occurrence left out: back in the plan and the agenda at once.
        Work::Remove { .. } | Work::RemoveCancelled { .. } | Work::Skip { .. } => {
            if let Ok(mut cache) = shared.loaded.lock() {
                *cache = None;
            }
            crate::work::show_work(qt, shared);
            crate::pim::show_pim(qt, shared);
            (tr().text("undo-done", None), None)
        }
        // What waited for its time is simply never done.
        _ => (tr().text("undo-done", None), None),
    };
    tell(qt, shared, line);
    draft
}

/// Whether undoing `work` reads or writes files (a note out of the trash, the
/// day's state, a change in effect put back, mail brought back left where it
/// is): `undo` hands it to the Undo's worker.
fn puts_back(work: &Work) -> bool {
    match work {
        Work::Untrash { .. } | Work::Rest { .. } | Work::Back { .. } => true,
        Work::Many(works) => works.iter().any(|w| matches!(w, Work::Back { .. } | Work::Act { action: Action::BroughtBack, .. })) || touches_pim(work),
        _ => false,
    }
}

/// What `undo` does for a `work` that puts files back, on the Undo's worker:
/// the line to say, « Undone » or what went wrong.
fn put_back(qt: &QtThread, shared: &Arc<Shared>, work: &Work) -> String {
    match work {
        Work::Untrash { trashed, path } => {
            let root = load_config().notes_root_path();
            let back = root.ok_or_else(|| tr().text("error-no-store", None)).and_then(|root| sioul_core::notes::untrash(&root, trashed, path));
            crate::work::show_work(qt, shared);
            back.err().unwrap_or_else(|| tr().text("undo-done", None))
        }
        Work::Rest { previous, after } => {
            // What the act changed put back as it was, over the file as it is now
            // (`Overrides::put_back`: `save_merged` then writes what differs from this read).
            let path = sioul_core::quiet::Overrides::default_path();
            // Not saved (its lock refused, the file there not read), its sentence says so, never "Undone".
            let saved = sioul_core::quiet::Overrides::load(&path).put_back(previous, after).save(&path);
            crate::nowkept::ask(qt, shared);
            show(qt, shared);
            crate::work::show_work(qt, shared);
            crate::backend::state_saved(&path, saved, tr().text("undo-done", None))
        }
        Work::Back { back } => {
            let problem = back(qt, shared);
            if problem.is_empty() { tr().text("undo-done", None) } else { problem }
        }
        // A task and its time blocks: what was changed at once put back, what waited kept.
        Work::Many(works) if works.iter().any(|w| matches!(w, Work::Back { .. })) || touches_pim(work) => {
            // Each put back, the first problem said.
            let problems: Vec<String> = works.iter().filter_map(|w| if let Work::Back { back } = w { Some(back(qt, shared)) } else { None }).collect();
            let problem = problems.into_iter().find(|p| !p.is_empty());
            if let Ok(mut cache) = shared.loaded.lock() {
                *cache = None;
            }
            crate::work::show_work(qt, shared);
            crate::pim::show_pim(qt, shared);
            problem.unwrap_or_else(|| tr().text("undo-done", None))
        }
        // Proven mail the row was bringing back, by itself or with your Not spam: left where your
        // provider put it, for good, on every device (none brings it back again).
        Work::Many(works) if works.iter().any(|w| matches!(w, Work::Act { action: Action::BroughtBack, .. })) => {
            let problem = leave_brought_back(work);
            show(qt, shared);
            problem.unwrap_or_else(|| tr().text("undo-done", None))
        }
        _ => tr().text("undo-done", None),
    }
}

/// The window closes: what waits is done now rather than lost. But for the
/// lists of the mail you called spam: many servers, up to fifteen seconds
/// each, would hold the window open; they are offered again next time.
pub(crate) fn flush(shared: &Arc<Shared>) {
    let waiting: Vec<Arc<Pending>> = shared.pending.lock().map(|p| p.clone()).unwrap_or_default();
    for pending in waiting {
        if !matches!(pending.work, Work::LeaveLists { .. }) && !pending.taken.swap(true, Ordering::Relaxed) {
            let _ = perform(&pending.work, shared);
        }
    }
}

/// The account a new message goes out from: the one asked, else the first by priority.
fn sender<'a>(config: &'a Config, asked: &str) -> Option<&'a Account> {
    config.account(asked).filter(|a| a.syncs()).or_else(|| config.accounts.iter().filter(|a| a.syncs()).min_by_key(|a| a.priority))
}

/// A new draft: "new", "reply", "reply-all", "forward" (the last three from the message `key`).
pub(crate) fn compose(kind: &str, key: &str, account: &str) -> Result<String, String> {
    let config = load_config();
    let mut draft = match kind {
        "new" => {
            let account = sender(&config, account).ok_or_else(|| tr().text("mail-no-account", None))?;
            Draft::new(&account.id)
        }
        _ => {
            let kind = match kind {
                "reply" => DraftKind::Reply,
                "reply-all" => DraftKind::ReplyAll,
                "forward" => DraftKind::Forward,
                _ => return Err(String::new()),
            };
            let file = maildir::locate(Path::new(key)).ok_or_else(|| tr().text("mail-message-gone", None))?;
            let account = config.account_of(&file).or_else(|| sender(&config, account)).ok_or_else(|| tr().text("mail-no-account", None))?;
            let mut draft = compose::answer(&file, kind, &account.id, &own_addresses(&config)).ok_or_else(|| tr().text("mail-message-gone", None))?;
            draft.keep_original()?;
            // Usurped mail and spam are quoted in their plain form, never with their look.
            draft.quote_plain = crate::backend::judged_for_unsubscribe(&file).is_some_and(|(_, _, triaged)| {
                let role = sioul_sync::mailbox::folder_of(account, &file).map(|f| f.role);
                sioul_core::standing::plain_when_quoted(sioul_core::spam::labels::said_word(&triaged.card), role, &triaged.lane)
            });
            crate::crypto::protect_answer(&mut draft);
            draft
        }
    };
    draft.signature_below = true;
    draft.save()?;
    Ok(draft.id)
}

#[derive(serde::Serialize)]
struct SenderView {
    id: String,
    label: String,
    /// Its signature as typed in a text, in Markdown: for a draft that holds
    /// it so when « From » changes (`Draft::signature_swapped`), and for « Write it in the text ».
    signature: String,
    /// It adds something below the text of this message.
    has_signature: bool,
    /// A picture of it that would leave with this message has not reached this device yet.
    signature_missing: bool,
}

#[derive(serde::Serialize)]
struct AttachedView {
    index: usize,
    name: String,
    size: String,
}

#[derive(serde::Serialize)]
struct DraftView {
    id: String,
    /// "new", "reply", "reply-all", "forward".
    kind: DraftKind,
    account: String,
    accounts: Vec<SenderView>,
    to: String,
    cc: String,
    bcc: String,
    subject: String,
    body: String,
    attachments: Vec<AttachedView>,
    /// A forward's attachments, by their index in the original.
    forwarded: Vec<AttachedView>,
    /// "Reply to Jane", "New message"…
    title: String,
    /// What goes below your text when it is sent: "Below your text: Jane's message of …, quoted."
    below: String,
    /// The same, said after the signature: "then Jane's message of …, quoted."
    then: String,
    /// The same, once its words are in the text, and once it goes attached whole.
    in_text: String,
    attached: String,
    /// Where it goes (`compose::OriginalGoes`): "below", "in-text", "attached"; a forward past what a text holds is "attached".
    original_goes: &'static str,
    /// It may go elsewhere: its copy here is not encrypted, and not too long for a text.
    original_moves: bool,
    /// The signature of the address it leaves from goes below the text (`Draft::signature_below`).
    signature_below: bool,
    sign: bool,
    encrypt: bool,
    protection: crate::crypto::DraftProtection,
    /// "Attaching 2 files…" while files shared from another application are copied (`outside`), else "".
    attaching: String,
}

/// A draft as the writing window shows it.
pub(crate) fn draft(id: &str) -> Option<String> {
    let draft = Draft::by_id(id)?;
    let config = load_config();
    let size = |bytes: u64| view::size(tr(), usize::try_from(bytes).unwrap_or(usize::MAX));
    let title = match draft.kind {
        DraftKind::New => tr().text("compose-title-new", None),
        DraftKind::Reply | DraftKind::ReplyAll => say("compose-title-reply", &[("names", names(&draft.to))]),
        DraftKind::Forward => tr().text("compose-title-forward", None),
    };
    // Its copy here (the path saved may be another device's), read once and
    // whole (`crypto::copy_of`); who wrote it and when, from its headers,
    // which an encrypted message keeps in clear.
    let copy = crate::crypto::copy_of(&draft);
    let original = copy.as_deref().and_then(Card::from_bytes);
    let quoted = |forward: &str, quote: &str| match (draft.kind, &original) {
        (DraftKind::New, _) | (_, None) => String::new(),
        (kind, Some(card)) => say(if kind == DraftKind::Forward { forward } else { quote }, &[("name", card.sender().to_string()), ("date", view::date(tr(), card.date))]),
    };
    // Its copy encrypted: it stays so, and the window says where it opens; its
    // attachments are listed only from what opens here, in memory.
    let answered = crate::crypto::answered(copy.as_deref());
    let sealed = match (&answered, draft.kind) {
        (crate::crypto::Answered::Clear, _) | (_, DraftKind::New) => None,
        (crate::crypto::Answered::Opens(_), _) => Some(tr().text("compose-below-sealed", None)),
        (crate::crypto::Answered::AtSend, _) => Some(tr().text("compose-below-sealed-card", None)),
        (crate::crypto::Answered::Elsewhere, DraftKind::Forward) => Some(tr().text("compose-forward-sealed-not-here", None)),
        (crate::crypto::Answered::Elsewhere, _) => Some(tr().text("compose-below-sealed-not-here", None)),
        // No key of yours known here opens it: never quoted nor forwarded from here (F16).
        (crate::crypto::Answered::NoKey, DraftKind::Forward) => Some(tr().text("compose-forward-sealed-no-key", None)),
        (crate::crypto::Answered::NoKey, _) => Some(tr().text("compose-below-sealed-no-key", None)),
    };
    let with_sealed = |line: String| match &sealed {
        Some(sealed) if !line.is_empty() => format!("{line} {sealed}"),
        _ => line,
    };
    let below = with_sealed(quoted("compose-below-forward", "compose-below-quote"));
    let then = with_sealed(quoted("compose-then-forward", "compose-then-quote"));
    let whole = match &answered {
        crate::crypto::Answered::Clear => copy.as_deref().is_some_and(|raw| compose::goes_whole(&draft, raw)),
        crate::crypto::Answered::Opens(opened) => compose::goes_whole(&draft, opened),
        _ => draft.kind == DraftKind::Forward && draft.original_goes == OriginalGoes::Attached,
    };
    let too_long = whole && draft.original_goes != OriginalGoes::Attached;
    // An encrypted original stays below: its words typed in the text would be kept in clear.
    let original_moves = matches!(answered, crate::crypto::Answered::Clear) && original.is_some() && draft.kind != DraftKind::New && !too_long;
    let in_text = quoted("compose-in-text", "compose-in-text");
    let attached = with_sealed(quoted(if too_long { "compose-attached-long" } else { "compose-attached" }, "compose-attached"));
    let forwarded = match &answered {
        crate::crypto::Answered::Clear => draft.forwarded(),
        crate::crypto::Answered::Opens(opened) => draft.forwarded_from(Some(opened)),
        _ => Vec::new(),
    };
    Some(json(&DraftView {
        id: draft.id.clone(),
        kind: draft.kind,
        account: draft.account.clone(),
        accounts: config
            .accounts
            .iter()
            .filter(|a| a.syncs())
            .map(|a| {
                let (has_signature, signature_missing) = Block::told(a, &sioul_core::mailsign::folder(), &draft);
                SenderView {
                    id: a.id.clone(),
                    label: a.address.clone().unwrap_or_else(|| a.id.clone()),
                    signature: sioul_core::mailsign::typed_in(&draft.body, a),
                    has_signature,
                    signature_missing,
                }
            })
            .collect(),
        to: draft.to.join(", "),
        cc: draft.cc.join(", "),
        bcc: draft.bcc.join(", "),
        subject: draft.subject.clone(),
        body: draft.body.clone(),
        attachments: draft
            .attachments
            .iter()
            .enumerate()
            .map(|(index, path)| AttachedView {
                index,
                name: path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string()),
                size: crate::files::metadata(path).map(|m| size(m.len())).unwrap_or_default(),
            })
            .collect(),
        forwarded: forwarded.into_iter().map(|(index, name)| AttachedView { index: index as usize, name, size: String::new() }).collect(),
        title,
        below,
        then,
        in_text,
        attached,
        original_goes: match draft.original_goes {
            _ if whole => "attached",
            OriginalGoes::InText => "in-text",
            _ => "below",
        },
        original_moves,
        signature_below: draft.signature_below,
        sign: draft.sign,
        encrypt: draft.encrypt,
        protection: crate::crypto::draft_protection(&draft),
        attaching: crate::outside::attaching(&draft.id),
    }))
}

/// The signature of `account` as it leaves below the text of the draft `id`,
/// for the writing window's Preview: HTML, its pictures written in.
pub(crate) fn signature_below(id: &str, account: &str) -> String {
    let (Some(draft), config) = (Draft::by_id(id), load_config()) else { return String::new() };
    config.account(account).map(Block::of).map(|block| block.preview(block.pictured(&draft))).unwrap_or_default()
}

/// The original as it leaves below the text of the draft `id`, for the
/// writing window's Preview (`compose::quote_preview`): HTML, "" when none
/// goes there or no key opens it here.
pub(crate) fn quote_below(id: &str) -> String {
    let Some(draft) = Draft::by_id(id).filter(|d| d.kind != DraftKind::New) else { return String::new() };
    let Some(copy) = crate::crypto::copy_of(&draft) else { return String::new() };
    match crate::crypto::answered(Some(&copy)) {
        crate::crypto::Answered::Clear => compose::quote_preview(&draft, &copy, tr()),
        crate::crypto::Answered::Opens(opened) => compose::quote_preview(&draft, &opened, tr()),
        _ => String::new(),
    }
}

/// The original of the draft `id` in Markdown quote lines, for « Quote in
/// the text » (`compose::quoted_in_text`); "" when it is too long, or encrypted.
pub(crate) fn quote_in_text(id: &str) -> String {
    let Some(draft) = Draft::by_id(id).filter(|d| d.kind != DraftKind::New) else { return String::new() };
    let copy = crate::crypto::copy_of(&draft);
    match (crate::crypto::answered(copy.as_deref()), &copy) {
        (crate::crypto::Answered::Clear, Some(copy)) => compose::quoted_in_text(&draft, copy, tr()).unwrap_or_default(),
        _ => String::new(),
    }
}

#[derive(serde::Deserialize)]
struct DraftEdit {
    id: String,
    account: String,
    to: String,
    cc: String,
    bcc: String,
    subject: String,
    body: String,
    #[serde(default)]
    sign: bool,
    #[serde(default)]
    encrypt: bool,
    /// Left out: as the draft has it.
    #[serde(default)]
    signature_below: Option<bool>,
    /// Left out: as the draft has it.
    #[serde(default)]
    original_goes: Option<OriginalGoes>,
}

/// The draft a save is for (its `id`), read on the window's thread before
/// the save goes to the drafts' writer; None when the text is not a save.
pub(crate) fn draft_edit_id(text: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Named {
        id: String,
    }
    serde_json::from_str::<Named>(text).ok().map(|n| n.id).filter(|id| !id.is_empty())
}

/// Saves what the writing window holds; returns "Saved at 14:02". On the
/// drafts' writer's thread (`draftswriter`), never the window's.
pub(crate) fn save_draft(text: &str) -> Result<String, String> {
    let edit: DraftEdit = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut draft = Draft::by_id(&edit.id).ok_or_else(|| tr().text("mail-draft-gone", None))?;
    if load_config().account(&edit.account).is_some_and(Account::syncs) {
        draft.account = edit.account;
    }
    draft.to = compose::split_addresses(&edit.to);
    draft.cc = compose::split_addresses(&edit.cc);
    draft.bcc = compose::split_addresses(&edit.bcc);
    draft.subject = edit.subject;
    draft.body = edit.body;
    draft.sign = edit.sign;
    draft.encrypt = edit.encrypt;
    draft.signature_below = edit.signature_below.unwrap_or(draft.signature_below);
    draft.original_goes = edit.original_goes.unwrap_or(draft.original_goes);
    draft.save()?;
    Ok(say("compose-saved", &[("time", sioul_core::zone::now().strftime("%H:%M").to_string())]))
}

/// Adds a file, from the file dialog or dropped on the window (`file://` URLs).
/// A phone's dialog names a document Android reads: copied for it
/// (`chosen`), that copy kept beside the files shared to Sioul for drafts
/// (`handed/files/`), which go with their draft as a share's do.
/// The draft is read again once the file is copied (seconds for a large one on a phone): sent
/// or discarded meanwhile, it is never written back (review 11 R11-1), the copy taken away.
pub(crate) fn attach(id: &str, url: &str) -> Result<(), String> {
    let gone = || tr().text("mail-draft-gone", None);
    if Draft::by_id(id).is_none() {
        return Err(gone());
    }
    let chosen = crate::chosen::take(url)?;
    if !chosen.path().present_file() {
        return Err(say("compose-not-a-file", &[("path", chosen.path().display().to_string())]));
    }
    let path = chosen.keep_in(&sioul_core::handed::Incoming::here().files_of(&dialog_copies()))?;
    let Some(mut draft) = Draft::by_id(id) else {
        compose::remove_own_copy(&path);
        return Err(gone());
    };
    if !draft.attachments.contains(&path) {
        draft.attachments.push(path);
    }
    draft.save().map(|_| ())
}

/// A picture for the text of a draft, dropped (`url`, a `file://` one) or
/// pasted (`bytes`): kept beside it (`textpictures`); the Markdown that names
/// it, its words the file's name, else « picture ».
pub(crate) fn text_picture(id: &str, url: &str, bytes: Vec<u8>) -> Result<String, String> {
    use sioul_core::mailsign::pictures::{LARGEST_FILE, Refused};
    let gone = || tr().text("mail-draft-gone", None);
    let refused = |why: Refused| if why == Refused::TooLarge { tr().text("compose-picture-too-large", None) } else { tr().text(why.message(), None) };
    if Draft::by_id(id).is_none() {
        return Err(gone());
    }
    let (words, bytes) = if url.is_empty() {
        (String::new(), bytes)
    } else {
        let chosen = crate::chosen::take(url)?;
        let path = chosen.path();
        if crate::files::metadata(path).is_ok_and(|m| m.len() > LARGEST_FILE) {
            return Err(refused(Refused::TooLarge));
        }
        let words = path.file_stem().map(|stem| stem.to_string_lossy().replace(['[', ']', '\\', '`', '*', '_', '<'], " ").trim().to_string()).unwrap_or_default();
        (words, crate::files::read(path).map_err(|e| format!("{}: {e}", path.display()))?)
    };
    let name = sioul_core::textpictures::keep(&Draft::folder(), id, &bytes).map_err(refused)?;
    // Sent or discarded meanwhile: its pictures went with it, this one too.
    if Draft::by_id(id).is_none() {
        sioul_core::textpictures::remove_all(&Draft::folder(), id);
        return Err(gone());
    }
    let words = if words.is_empty() { tr().text("compose-picture-words", None) } else { words };
    Ok(format!("![{words}]({name})"))
}

/// A folder's name of its own among those the files shared to Sioul are
/// copied in (`sioul_core::handed`), for a file a phone's dialog chose:
/// apart from the requests' names, and one `handed::valid_id` takes, so that
/// the start's tidying removes it a day after no draft holds it.
fn dialog_copies() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!("chosen-{:x}-{:x}-{:x}", jiff::Timestamp::now().as_millisecond(), std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// Takes an attachment off: one you added, by position, or one a forward carries, by index.
pub(crate) fn detach(id: &str, index: usize, forwarded: bool) -> Result<(), String> {
    let mut draft = Draft::by_id(id).ok_or_else(|| tr().text("mail-draft-gone", None))?;
    if forwarded {
        draft.dropped.push(u32::try_from(index).unwrap_or(u32::MAX));
    } else if index < draft.attachments.len() {
        let taken = draft.attachments.remove(index);
        draft.save()?;
        // A copy Sioul made of a file another application shared goes with it.
        compose::remove_own_copy(&taken);
        return Ok(());
    }
    draft.save().map(|_| ())
}

/// Sends after ten seconds; the window closes, "Undo" opens it again.
/// Returns what stops it now (no recipient), else nothing.
pub(crate) fn send(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> Option<String> {
    let Some(draft) = Draft::by_id(id) else { return Some(tr().text("mail-draft-gone", None)) };
    // Files shared from another application still being copied: not without them.
    if crate::outside::coming(id) {
        return Some(tr().text("compose-wait-files", None));
    }
    if draft.recipients().is_empty() {
        return Some(tr().text("compose-no-recipient", None));
    }
    let unknown: Vec<&String> = draft.to.iter().chain(&draft.cc).chain(&draft.bcc).filter(|e| compose::address_of(e).is_none()).collect();
    if let Some(entry) = unknown.first() {
        return Some(say("compose-bad-address", &[("entry", entry.to_string())]));
    }
    schedule(qt, shared, Work::Send { draft: id.to_string() }, tr().text("undo-sending", None));
    None
}

/// Deletes a draft after ten seconds; "Undo" opens it again.
pub(crate) fn discard(qt: &QtThread, shared: &Arc<Shared>, id: &str) {
    schedule(qt, shared, Work::Discard { draft: id.to_string() }, tr().text("undo-discarded", None));
}

/// Sends after ten seconds a message built and signed at Send with your
/// security key; "Undo" throws it away and opens the draft again.
pub(crate) fn send_signed(qt: &QtThread, shared: &Arc<Shared>, id: &str, account: Account, outgoing: compose::Outgoing) {
    schedule(qt, shared, Work::SendSigned { draft: id.to_string(), account, outgoing }, tr().text("undo-sending", None));
}

/// The writing window closed: an untouched draft goes, a written one stays in Drafts.
pub(crate) fn closed(qt: &QtThread, shared: &Arc<Shared>, id: &str) {
    let Some(draft) = Draft::by_id(id) else { return };
    let signature = load_config().account(&draft.account).map(|a| sioul_core::mailsign::typed_in(&draft.body, a));
    let pending = hidden(shared).1.contains(id);
    if draft.is_empty(signature.as_deref()) && !crate::outside::coming(id) {
        draft.discard();
    } else if !pending {
        set_status(qt, tr().text("compose-kept", None));
    }
    crate::mail::show_mail(qt, shared);
}

#[derive(serde::Serialize)]
struct Place {
    account: String,
    folder: String,
}

/// Where a message is: its account and its folder's server name.
pub(crate) fn place(key: &str) -> String {
    let Some((account, file)) = locate(key) else { return "{}".into() };
    let folder = mailbox::folder_of(&account, &file).map(|f| f.name).unwrap_or_default();
    json(&Place { account: account.id, folder })
}

/// The message as it came, headers and all, for "Show the source"; cut after 512 KB.
pub(crate) fn source(key: &str) -> String {
    let Some((_, file)) = locate(key) else { return String::new() };
    let raw = crate::files::read(&file).unwrap_or_default();
    let cut = raw.len().min(512 * 1024);
    String::from_utf8_lossy(&raw[..cut]).into_owned()
}

/// The names an address's settings keep of its folders (those not kept here,
/// the folder for forged mail), followed once `from` became `to` on its
/// server (`mailbox::follow_name`): what the configuration should say now,
/// or None when nothing names it.
pub(crate) fn names_after_rename(account: &Account, from: &str, to: &str) -> Option<(Vec<String>, Option<String>)> {
    let follow = |name: &str| mailbox::follow_name(name, from, to).unwrap_or_else(|| name.to_string());
    let skipped: Vec<String> = account.skip_folders.iter().map(|f| follow(f)).collect();
    let forged = account.forged_folder.as_deref().map(follow);
    (skipped != account.skip_folders || forged != account.forged_folder).then_some((skipped, forged))
}

/// A folder of an address renamed (`moving` false: `value` its new name) or
/// moved into another (`moving` true: `value` that folder's server name, ""
/// for the first level) on its server, from the tree, on a thread of its
/// own (`mailbox::rename_folder`); the address's settings follow its new
/// name (`names_after_rename`). A server that cannot be reached or refuses
/// changes nothing, said in the status line.
pub(crate) fn rename_folder(qt: &QtThread, shared: &Arc<Shared>, account: &str, folder: &str, value: &str, moving: bool) {
    let (qt, shared, id, folder, value) = (qt.clone(), Arc::clone(shared), account.to_string(), folder.to_string(), value.to_string());
    crate::spawn_named("mail", move || {
        let Some(account) = load_config().account(&id).cloned() else { return };
        let shown = mailbox::folders(&id).into_iter().find(|f| f.name == folder).map_or_else(|| folder.clone(), |f| f.display);
        let place = if moving { mailbox::Place::Into(&value) } else { mailbox::Place::Named(&value) };
        let done = secret::password(&account).and_then(|p| mailbox::rename_folder(&account, &p, &folder, place));
        let new_name = match done {
            Ok(new_name) => new_name,
            Err(e) => {
                tell(&qt, &shared, e.sentence(tr(), &account.id));
                return;
            }
        };
        // The settings naming it, read and written under the configuration's lock, which the sharing takes too.
        let path = config_path();
        let _ = sioul_core::filelock::with_lock(&path, || {
            let config = Config::load(&path)?;
            let Some(account) = config.account(&id) else { return Ok(()) };
            if let Some((skipped, forged)) = names_after_rename(account, &folder, &new_name) {
                sioul_core::config::set_value(&path, &format!("account.{id}.skip_folders"), &sioul_core::config::SettingValue::Texts(skipped))?;
                if let Some(forged) = forged {
                    sioul_core::config::set_value(&path, &format!("account.{id}.forged_folder"), &sioul_core::config::SettingValue::Text(forged))?;
                }
            }
            Ok::<(), String>(())
        });
        let said = if moving { say("tree-folder-moved", &[("name", shown)]) } else { say("tree-folder-renamed", &[("from", shown), ("to", value.clone())]) };
        tell(&qt, &shared, said);
        show_mail(&qt, &shared);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message sent is linked to the invoices its draft names, as « Write the mail » makes it: an
    /// invoice kept from agents keeps its message too, whoever it went to.
    #[test]
    fn a_message_sent_with_an_invoice_is_linked_to_it() {
        use sioul_core::links::{Edge, contact_uri, invoice_uri, mail_uri, task_uri};
        let draft = Draft { links: vec![invoice_uri("2026-7"), contact_uri("c-1")], for_task: "t-1".into(), ..Draft::default() };
        let edges = edges_sent(&draft, "<sent@x>", vec![]);
        let linked = |to: String, how: &str| Edge { from: mail_uri("<sent@x>"), to, how: how.into() };
        assert_eq!(edges, [linked(task_uri("t-1"), sioul_core::wiring::engine::SENT_FOR), linked(invoice_uri("2026-7"), "link")]);
        let loaded = sioul_core::links::Loaded { local: sioul_core::links::LocalLinks { links: edges, ..sioul_core::links::LocalLinks::default() }, ..Default::default() };
        let mut consent = sioul_core::consent::Consent::of(&loaded, true, None);
        assert!(consent.allows(&mail_uri("sent@x")));
        consent.keep_persons([invoice_uri("2026-7")]);
        consent.keep_addresses([], &loaded);
        assert!(!consent.allows(&mail_uri("sent@x")));
    }

    /// A removal whose effect waits for its ten seconds (`offer_back_then`): while it waits, the
    /// thing is left out of its list; past them, its act is done once and says its words, and
    /// what "Undo" would put back is never run by the timer; an Undo taken leaves it undone and
    /// the thing shown again (review 51–53 R5153-7 and R5153-10).
    #[test]
    fn what_waits_for_its_ten_seconds_is_done_once_past_them() {
        use std::sync::atomic::AtomicUsize;
        let shared = Shared::default();
        let (acts, backs) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (a, b) = (Arc::clone(&acts), Arc::clone(&backs));
        let work = later_work(
            "sioul:bookmark/b1".into(),
            Box::new(move |_: &QtThread, _: &Arc<Shared>| {
                b.fetch_add(1, Ordering::Relaxed);
                String::new()
            }),
            Box::new(move |_: &Shared| {
                a.fetch_add(1, Ordering::Relaxed);
                Some("forgotten".to_string())
            }),
        );
        let pending = Arc::new(Pending { work, line: "Removed.".into(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        shared.pending.lock().unwrap().push(Arc::clone(&pending));
        assert_eq!(hidden_later(&shared).into_iter().collect::<Vec<_>>(), ["sioul:bookmark/b1"], "left out while it waits");
        assert_eq!(acts.load(Ordering::Relaxed), 0, "nothing done before its time");
        assert_eq!(perform(&pending.work, &shared).as_deref(), Some("forgotten"));
        assert_eq!((acts.load(Ordering::Relaxed), backs.load(Ordering::Relaxed)), (1, 0), "done once, nothing put back");
        // Taken by its timer, its removal running: still left out, so that a list read
        // meanwhile never shows it again (review 55–56 R56-3).
        pending.taken.store(true, Ordering::Relaxed);
        assert_eq!(hidden_later(&shared).into_iter().collect::<Vec<_>>(), ["sioul:bookmark/b1"], "left out while its removal runs");
        // Forgotten (done, or "Undo"), it hides nothing any more.
        shared.pending.lock().unwrap().clear();
        assert!(hidden_later(&shared).is_empty());
        let code = include_str!("mail.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let undo = code.split("pub(crate) fn undo(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!undo.contains("act("), "Undo never does what waited: {undo}");
        assert!(undo.find("forget(qt, shared, &pending)").unwrap() < undo.find("undo_writes.put(").unwrap(), "Undo forgets before it puts back: shown again at once");
        let put_back = code.split("\nfn put_back(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(put_back.contains("back(qt, shared)") && !put_back.contains("act("), "the putting back on the Undo's worker: {put_back}");
        let done = code.split("\nfn done(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (performed, forgotten, told) = (done.find("perform_moving(").unwrap(), done.find("forget(qt, shared, pending)").unwrap(), done.find("tell_gone(qt, &pending.work)").unwrap());
        assert!(performed < forgotten && forgotten < told, "left out until done, then its list read again: {done}");
        assert_eq!(kind_and_id("sioul:bookmark/b1"), Some(("bookmark", "b1")));
        // Review 84 R84-6: a person's removal done or failed, « Proches » and the choosers read again.
        let gone = code.split("\nfn tell_gone(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(gone.contains("persons |= kind == \"person\";") && gone.contains("sioul.as_mut().persons_changed()"), "{gone}");
        assert_eq!(kind_and_id(&sioul_core::persons::uri("p1")).map(|(kind, _)| kind), Some("person"), "a person's address read as a person's");

        assert_eq!((kind_and_id("mid:x@example.org"), kind_and_id("sioul:bookmark/"), kind_and_id("")), (None, None, None));
    }

    /// The read mark of a message opened is folded on a phone only when its refusal is the
    /// account's own, on its card and its dot (review 47, R47-1). A refusal of that message or
    /// its folder alone (a read-only or deleted folder, a message not fetched, a folder Sioul
    /// does not know) is kept by no card: said with the bar, so that a message going back to
    /// unread on a phone is never silent (review 48, R48-4).
    #[test]
    fn a_read_mark_refused_for_its_message_alone_is_said() {
        use sioul_sync::{AppPasswords, said};
        for told in [
            SyncError::Server("NO [READ-ONLY] Mailbox is read-only".into()),
            SyncError::Server("NO Mailbox doesn't exist: Shared".into()),
            SyncError::Said(said::NOT_FETCHED, String::new()),
            SyncError::Said(said::UNKNOWN_FOLDER, String::new()),
            SyncError::Said(said::RENUMBERED, String::new()),
            SyncError::Said(said::GONE, String::new()),
            SyncError::Said(said::OPEN_FIRST, String::new()),
            SyncError::Disk("No space left on device".into()),
        ] {
            assert!(!account_wide(&told), "said with the bar: {told:?}");
            assert!(!folded(&told, false), "said with the bar: {told:?}");
        }
        // R49-5: the account's own refusals that came as `Said` or `Elsewhere`; a server's
        // refusal while the card already says a problem (before any folder: the sync's own).
        for folded_too in [
            SyncError::Said(sioul_sync::microsoft::DECLINED, String::new()),
            SyncError::Said(sioul_sync::microsoft::NOT_CONNECTED_PERSONAL, "User is authenticated but not connected.".into()),
            SyncError::Elsewhere("https://other.example.org/".into()),
        ] {
            assert!(account_wide(&folded_too) && folded(&folded_too, false), "the account's own: {folded_too:?}");
        }
        let greeting = SyncError::Server("BYE server unavailable".into());
        assert!(folded(&greeting, true) && !folded(&greeting, false), "a server's refusal: folded only while the card says a problem");
        assert!(!folded(&SyncError::Said(said::NOT_FETCHED, String::new()), true), "a message's own refusal: told whatever the card says");
        for folded in [
            SyncError::AppPassword(AppPasswords::Google, "Application-specific password required".into()),
            SyncError::Login("Invalid credentials".into()),
            SyncError::NoPassword,
            SyncError::Tls("unknown issuer".into()),
            SyncError::Network("timed out".into()),
            SyncError::Wait { host: "imap.example.org".into(), until: 0, status: 0 },
            SyncError::Keyring("no answer".into()),
        ] {
            assert!(account_wide(&folded), "on the account's card, folded on a phone: {folded:?}");
        }
        let source = include_str!("mail.rs");
        let act = source.split("\nfn act_now(qt: &QtThread, shared: &Arc<Shared>, account: Account, file: PathBuf, action: Action, asked: bool) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (told, background) = (act.find("if asked || !folded(&e, card_problem) {").expect("the message's own refusal told"), act.find("crate::backend::set_status_background(&qt, &shared, line);").unwrap());
        assert!(told < background && act[told..background].contains("tell(&qt, &shared, line);"), "told, else folded");
        assert!(act.contains("statuses.get(&account.id).is_some_and(|(_, problem, _)| *problem)"), "the card's problem read");
    }

    /// The window reads only a save's draft name before the drafts' writer takes it; a text
    /// that is not a save names none (and is said refused at once).
    #[test]
    fn a_save_names_its_draft_before_it_is_written() {
        assert_eq!(draft_edit_id(r#"{"id":"d1","account":"a","to":"","cc":"","bcc":"","subject":"","body":"x"}"#), Some("d1".into()));
        assert_eq!(draft_edit_id(r#"{"id":""}"#), None);
        assert_eq!(draft_edit_id("not a save"), None);
    }

    /// One change of several writes is undone whole: the changes in effect this thread offered
    /// since the mark are folded (the last first), what came before stays apart, an act of
    /// another kind is left, and a single change is never folded (a new event, review 8 R8-4).
    /// By identity, never by the list's length (review 9 R9-2, R9-12): an earlier act's time
    /// ending during the make never shifts the make's own save out, and another thread's
    /// change offered meanwhile (a box ticked) keeps its own Undo.
    #[test]
    fn the_changes_since_a_mark_fold_into_one_undo() {
        let back = |n: usize| Arc::new(Pending { work: Work::Back { back: Box::new(move |_: &QtThread, _: &Arc<Shared>| n.to_string()) }, line: n.to_string(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        let other = Arc::new(Pending { work: Work::Remove { account: String::new(), file: PathBuf::from("/x.ics") }, line: "other".into(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        let mark_of = |list: &Vec<Arc<Pending>>| Mark { before: list.clone(), by: std::thread::current().id() };
        let mut list = vec![back(0)];
        let mark = mark_of(&list);
        list.extend([back(1), Arc::clone(&other), back(2), back(3)]);
        let folded = folded_since(&mut list, &mark);
        assert_eq!(folded.iter().map(|p| p.line.as_str()).collect::<Vec<_>>(), ["3", "2", "1"], "the last first");
        assert!(folded.iter().all(|p| p.taken.load(Ordering::Relaxed)), "their own timers say nothing");
        assert_eq!(list.iter().map(|p| p.line.as_str()).collect::<Vec<_>>(), ["0", "other"]);
        let mut one = vec![back(5)];
        let empty = Mark { before: Vec::new(), by: std::thread::current().id() };
        assert!(folded_since(&mut one, &empty).is_empty(), "a single change keeps its own Undo");
        assert_eq!(one.len(), 1);
        // Shrink: an act before the mark ends during the make; the make's two changes still fold.
        let (early, earlier) = (back(10), back(11));
        let mut list = vec![Arc::clone(&early), Arc::clone(&earlier)];
        let mark = mark_of(&list);
        list.push(back(12));
        list.retain(|p| !Arc::ptr_eq(p, &early));
        list.push(back(13));
        assert_eq!(folded_since(&mut list, &mark).iter().map(|p| p.line.as_str()).collect::<Vec<_>>(), ["13", "12"], "the save is never shifted out");
        // Growth: another thread's change offered during the make keeps its own Undo.
        let elsewhere = std::thread::spawn(|| std::thread::current().id()).join().unwrap();
        let ticked = Arc::new(Pending { work: Work::Back { back: Box::new(|_: &QtThread, _: &Arc<Shared>| String::new()) }, line: "ticked".into(), taken: AtomicBool::new(false), by: elsewhere });
        let mut list: Vec<Arc<Pending>> = Vec::new();
        let mark = mark_of(&list);
        list.extend([back(20), Arc::clone(&ticked), back(21)]);
        assert_eq!(folded_since(&mut list, &mark).iter().map(|p| p.line.as_str()).collect::<Vec<_>>(), ["21", "20"]);
        assert_eq!(list.iter().map(|p| p.line.as_str()).collect::<Vec<_>>(), ["ticked"], "the box's own Undo stays");
    }

    /// The look's parts said in the order they ran, each by its name and time.
    #[test]
    fn a_look_says_its_parts_in_order() {
        let mut parts = Parts::new();
        parts.mark("drafts");
        parts.mark("the mailbox");
        let said = parts.said();
        let (first, second) = (said.find("drafts ").unwrap(), said.find("the mailbox ").unwrap());
        assert!(first < second && said.ends_with(" ms"), "{said}");
        assert_eq!(said.matches(" ms").count(), 2, "{said}");
    }

    /// A folder renamed on its server: the address's settings that name it
    /// follow, its folders inside too (one not kept here, the folder for
    /// forged mail), a sibling whose name only starts alike stays; nothing
    /// to write when nothing names it.
    #[test]
    fn a_renamed_folder_s_names_follow_in_the_settings() {
        let mut account = Account::imap("rename-names", "me@example.org", "imap.example.org", 993, sioul_core::config::Security::Tls, None);
        account.skip_folders = vec!["Work/Old".into(), "Work2".into()];
        account.forged_folder = Some("Work".into());
        assert_eq!(names_after_rename(&account, "Work", "Job"), Some((vec!["Job/Old".to_string(), "Work2".to_string()], Some("Job".to_string()))));
        assert_eq!(names_after_rename(&account, "Elsewhere", "Else"), None);
    }

    /// 0c (13 December 2026): a topic the mailbox's filter keeps that is no
    /// longer one of yours (removed here, on another device, by an agent) is
    /// never applied: the list showed nothing while the filter said "All
    /// topics". It is forgotten where the view keeps it; another topic kept stays.
    #[test]
    fn a_kept_topic_gone_is_forgotten() {
        let config: Config = toml::from_str("[[topic]]\nid = \"choir\"\nname = \"Choir\"\n").unwrap();
        assert!(topic_still_there(&config, "choir") && topic_still_there(&config, ""), "a topic of yours, or every topic");
        assert!(!topic_still_there(&config, "tax"), "a topic removed");
        let dir = std::env::temp_dir().join(format!("sioul-topic-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("mailbox-view.toml");
        write_view(&path, &MailboxView { topics: vec!["tax".into(), "choir".into()], ..MailboxView::default() });
        forget_topic_in(&path, "other");
        assert_eq!(kept_view(&path).topics, ["tax", "choir"], "another topic gone: the kept ones stay");
        forget_topic_in(&path, "tax");
        assert_eq!(kept_view(&path).topics, ["choir"], "gone: forgotten, the other ticked one kept");
        // An older Sioul's one topic is read into the list, and never written again.
        std::fs::write(&path, "topic = \"tax\"\n").unwrap();
        assert!(mailbox_view_in(&path).contains("\"topics\":[\"tax\"]"), "{}", mailbox_view_in(&path));
        forget_topic_in(&path, "tax");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("tax"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "It is genuine" says where the message is: back in the inbox only
    /// from the folder for forged mail (review of the second build, N2).
    #[test]
    fn it_is_genuine_says_where_the_message_is() {
        let vouched = ("Exemple".to_string(), "survey.example".to_string());
        assert_eq!(genuine_line(true, None), tr().text("undo-genuine", None));
        assert_eq!(genuine_line(false, None), tr().text("forged-genuine-said", None));
        assert_eq!(genuine_line(true, Some(&vouched)), say("forged-genuine-done", &[("brand", "Exemple".into()), ("domain", "survey.example".into())]));
        assert_eq!(genuine_line(false, Some(&vouched)), say("forged-genuine-vouched", &[("brand", "Exemple".into()), ("domain", "survey.example".into())]));
        assert_ne!(genuine_line(false, None), genuine_line(true, None));
    }

    /// What "It is forged" and "It is genuine" read of a message before they
    /// say anything (review of the second build, SF7): how far its sender is
    /// proven, the identity it borrows, its domain; a sender whose own
    /// domain proved it lets that domain pass on "It is genuine" and takes
    /// it out on "It is forged"; an address anyone may write does neither.
    #[test]
    fn what_your_word_on_forged_mail_reads_of_its_sender() {
        sioul_core::config::stand_ins_only();
        let id = format!("forged-sender-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("new")).unwrap();
        let config_file = std::env::temp_dir().join(format!("sioul-{id}.toml"));
        std::fs::write(
            &config_file,
            format!(
                "[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"me@home.example\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\ntrusted_authserv_ids = [\"mx.example.org\"]\n\n[words]\nlanguages = [\"fr\"]\ncountries = []\n\n[words.brands.brands]\nadd = {{ Exemple = [\"exemple.example\"] }}\n",
                root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config_file.clone()));
        let store = |uid: u32, proof: &str| -> PathBuf {
            let file = root.join("new").join(format!("1791360000.U1-{uid}.sioul"));
            std::fs::write(&file, format!("Authentication-Results: mx.example.org; spf={proof} smtp.mailfrom=survey.example; dkim={proof} header.d=survey.example; dmarc={proof} header.from=survey.example\r\nFrom: service client <client@survey.example>\r\nMessage-ID: <m{uid}@survey.example>\r\nSubject: [SAS-EXEMPLE] Votre avis\r\n\r\nx\r\n")).unwrap();
            file
        };
        let config = load_config();
        let shared = sioul_core::words::Words::of(&config).brands.shared.clone();
        let (trust, claimed, domain) = forged_sender(&config, &store(1, "pass"));
        assert_eq!((trust, claimed.clone(), domain.as_str()), (sioul_core::trust::Trust::Verified, Some(("Exemple".to_string(), "survey.example".to_string())), "survey.example"));
        let (brand, from) = claimed.unwrap();
        assert!(sioul_core::forged::vouches(&brand, &from, trust, &shared) && sioul_core::forged::unvouches(&domain, trust));
        let (trust, claimed, domain) = forged_sender(&config, &store(2, "none"));
        assert_ne!(trust, sioul_core::trust::Trust::Verified);
        let (brand, from) = claimed.unwrap();
        assert!(!sioul_core::forged::vouches(&brand, &from, trust, &shared) && !sioul_core::forged::unvouches(&domain, trust), "an address anyone may write");
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_file(&config_file);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What an AI agent asked of mail (`sioul_core::agentmail`, step 7 of
    /// the field plan, 14 December 2026) comes to the window's own acts:
    /// its marks before what moves it, one move at most; its message found
    /// by its file once a mark renamed it, again by its address once it
    /// moved; in the trash already, nothing unless the ask says that door
    /// was open; Spam alone on a list's message (no list left: an
    /// unsubscribe is sending), Not spam in the junk back to the inbox; a
    /// topic given apart, by the message's id; a draft deleted as the
    /// window's Delete; another address's copy never acted on.
    #[test]
    fn what_an_agent_asked_of_mail_is_the_window_s_own_acts() {
        sioul_core::config::stand_ins_only();
        use sioul_core::agentmail::{Act, Ask};
        use sioul_core::folders::folder;
        let id = format!("agent-asks-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let config: Config = toml::from_str(&format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"noa@home.example\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\n", root.display().to_string().replace('\\', "\\\\"))).unwrap();
        let folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("Archive", Some("/"), Some(Role::Archive)), folder("Trash", Some("/"), Some(Role::Trash)), folder("Junk", Some("/"), Some(Role::Junk)), folder("Usurpations", Some("/"), Some(Role::Forged))];
        let saved: String = folders.iter().map(|f| format!("[[folder]]\nname = \"{}\"\ndisplay = \"{}\"\nrole = \"{}\"\nlocal = \"{}\"\n", f.name, f.display, serde_json::to_value(f.role).unwrap().as_str().unwrap(), f.local)).collect();
        std::fs::create_dir_all(sioul_core::folders::saved_path(&id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&id), saved).unwrap();
        for f in &folders {
            for sub in ["tmp", "new", "cur"] {
                std::fs::create_dir_all(root.join(&f.local).join(sub)).unwrap();
            }
        }
        let put = |at: usize, uid: u32, flags: &str, message_id: &str| {
            let file = root.join(&folders[at].local).join("cur").join(format!("17770000{uid:02}.U7-{uid}.sioul{}2,{flags}", maildir::INFO));
            std::fs::write(&file, format!("Message-ID: <{message_id}>\r\nFrom: News <news@news.example.org>\r\nTo: noa@home.example\r\nDate: Tue, 27 Oct 2026 09:00:00 +0100\r\nSubject: This week\r\nList-Id: news <news.example.org>\r\nList-Unsubscribe: <https://news.example.org/u/{uid}>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nThe news.\r\n")).unwrap();
            file
        };
        let ask = |file: &Path, uri: &str, acts: Vec<Act>, gone_for_good: bool| Ask::Message { account: id.clone(), file: file.to_path_buf(), uri: uri.to_string(), acts, gone_for_good };
        // Read, then archived, whatever order they were asked in.
        let lunch = put(0, 1, "", "lunch@example.org");
        let (works, topic) = agent_works(&config, &ask(&lunch, "mid:lunch@example.org", vec![Act::of("archive", ""), Act::of("read", "")], false)).unwrap();
        assert!(topic.is_none());
        assert!(matches!(works.as_slice(), [Work::Act { action: Action::Read(true), .. }, Work::Act { action: Action::Archive, .. }]), "the mark first, then the move");
        // Renamed by a mark meanwhile: found by its file.
        let seen = maildir::set_flags(&lunch, "S").unwrap();
        let (works, _) = agent_works(&config, &ask(&lunch, "mid:lunch@example.org", vec![Act::of("flag", "")], false)).unwrap();
        assert!(matches!(works.as_slice(), [Work::Act { file, action: Action::Flag(true), .. }] if *file == seen), "found by its file");
        // Moved to the archive meanwhile: found again by its address.
        std::fs::remove_file(&seen).unwrap();
        let moved = put(1, 2, "S", "lunch@example.org");
        let (works, _) = agent_works(&config, &ask(&lunch, "mid:lunch@example.org", vec![Act::of("unread", "")], false)).unwrap();
        assert!(matches!(works.as_slice(), [Work::Act { file, action: Action::Read(false), .. }] if *file == moved), "found again by its address");
        // Two moves asked: the first alone.
        let (works, _) = agent_works(&config, &ask(&moved, "mid:lunch@example.org", vec![Act::of("move", "INBOX"), Act::of("trash", "")], false)).unwrap();
        assert!(matches!(works.as_slice(), [Work::Act { action: Action::Move(name), .. }] if name == "INBOX"), "one move at most");
        // In the trash already: nothing, unless the door to deleting for good was open.
        let binned = put(2, 3, "S", "old@example.org");
        assert!(agent_works(&config, &ask(&binned, "mid:old@example.org", vec![Act::of("trash", "")], false)).unwrap().0.is_empty(), "in the trash already: nothing");
        assert!(matches!(agent_works(&config, &ask(&binned, "mid:old@example.org", vec![Act::of("trash", "")], true)).unwrap().0.as_slice(), [Work::Act { action: Action::Trash, .. }]));
        // Spam on a list's message: its act alone, never a list left; Not spam in the junk: back to the inbox.
        let news = put(0, 4, "S", "news-4@example.org");
        assert!(matches!(agent_works(&config, &ask(&news, "mid:news-4@example.org", vec![Act::of("junk", "")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::Junk, .. }]), "Spam alone: no list left");
        let junked = put(3, 5, "S", "news-5@example.org");
        assert!(matches!(agent_works(&config, &ask(&junked, "mid:news-5@example.org", vec![Act::of("not-spam", "")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::NotJunk, .. }]), "not spam in the junk: back to the inbox");
        // Legitimate, usurped or spam stays one state where it lies (15 December 2026): out of the junk
        // into the archive, Not spam first; into the folder for usurped mail, "It is forged"; out of it
        // into the inbox, "It is genuine"; out of it elsewhere, Not spam first.
        let spam = put(3, 6, "S", "news-6@example.org");
        assert!(matches!(agent_works(&config, &ask(&spam, "mid:news-6@example.org", vec![Act::of("archive", "")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::NotSpam, .. }, Work::Act { action: Action::Archive, .. }]), "out of the junk: said not spam");
        assert!(matches!(agent_works(&config, &ask(&spam, "mid:news-6@example.org", vec![Act::of("move", "Usurpations")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::Forged(name), .. }] if name == "Usurpations"), "out of the junk into the folder for usurped mail");
        assert!(matches!(agent_works(&config, &ask(&spam, "mid:news-6@example.org", vec![Act::of("trash", "")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::Trash, .. }]), "deleted spam: nothing more said");
        let fake = put(4, 7, "S", "fake-7@example.org");
        assert!(matches!(agent_works(&config, &ask(&fake, "mid:fake-7@example.org", vec![Act::of("move", "INBOX")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::Genuine, .. }]), "back in the inbox: genuine");
        assert!(matches!(agent_works(&config, &ask(&fake, "mid:fake-7@example.org", vec![Act::of("archive", "")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::NotSpam, .. }, Work::Act { action: Action::Archive, .. }]));
        assert!(matches!(agent_works(&config, &ask(&news, "mid:news-4@example.org", vec![Act::of("move", "Usurpations")], false)).unwrap().0.as_slice(), [Work::Act { action: Action::Forged(_), .. }]), "from the inbox: it is forged");
        // A topic: given apart, by the message's id.
        let (works, topic) = agent_works(&config, &ask(&news, "mid:news-4@example.org", vec![Act::of("topic", "choir")], false)).unwrap();
        assert!(works.is_empty() && topic == Some(("news-4@example.org".to_string(), "choir".to_string())));
        // Another address's ask, and a message gone: refused.
        let other = Ask::Message { account: "someone-else".into(), file: news.clone(), uri: "mid:news-4@example.org".into(), acts: vec![Act::of("read", "")], gone_for_good: false };
        assert!(agent_works(&config, &other).is_err(), "another address's copy");
        assert!(agent_works(&config, &ask(&root.join("cur/nothing.sioul"), "mid:nowhere@example.org", vec![Act::of("read", "")], false)).is_err(), "gone");
        // A draft: deleted as the window's Delete.
        assert!(matches!(agent_works(&config, &Ask::Discard { draft: "d1".into() }).unwrap().0.as_slice(), [Work::Discard { draft }] if draft == "d1"));
        let _ = std::fs::remove_file(sioul_core::folders::saved_path(&id));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// New mail's notice on a computer (the notifications' phase 2): a click
    /// on it opens its first message, never the mailbox's top; a button for
    /// each message it names, its file the hint; the mailbox only when no
    /// message named has an address.
    #[test]
    fn a_batch_of_two_opens_each_message() {
        use sioul_core::mailnote::{Letter, openers};
        use sioul_core::notice::{Act, address};
        let letter = |i: usize, sender: &str, subject: &str| Letter { key: i.to_string(), sender: sender.into(), subject: subject.into(), through: false, address: format!("mid:letter-{i}@example.org"), notice: String::new(), file: format!("/mail/home/cur/{i}.sioul"), arrived: 0, message: format!("id:{i}") };
        let two = [letter(1, "Ana", "Lunch"), letter(2, "Noa", "The lease")];
        let notice = crate::mailnote::mail_notice("Two e-mails", "Ana, Lunch · Noa, The lease", &openers(&sioul_core::i18n::Translator::new("en"), &two), "Open");
        assert_eq!((notice.about.as_str(), notice.hint.as_str()), ("mid:letter-1@example.org", "/mail/home/cur/1.sioul"), "a click opens the first");
        let buttons: Vec<(&str, &Act)> = notice.actions.iter().map(|a| (a.label.as_str(), &a.act)).collect();
        assert_eq!(buttons, [("Ana, Lunch", &Act::Open { address: "mid:letter-1@example.org".into(), hint: "/mail/home/cur/1.sioul".into() }), ("Noa, The lease", &Act::Open { address: "mid:letter-2@example.org".into(), hint: "/mail/home/cur/2.sioul".into() })]);
        // Two notices of two batches are two notices, each about its first message.
        let other = crate::mailnote::mail_notice("One e-mail", "Lou, Tea", &openers(&sioul_core::i18n::Translator::new("en"), &[letter(3, "Lou", "Tea")]), "Open");
        assert_ne!(notice.key(), other.key());
        assert_eq!(other.actions.iter().map(|a| a.label.as_str()).collect::<Vec<_>>(), ["Open"]);
        // No message named has an address: the mailbox at its top.
        let none = crate::mailnote::mail_notice("Two e-mails", "", &[], "Open");
        assert_eq!((none.about.as_str(), none.actions.len()), (address::MAILBOX, 1));
    }

    /// A mailbox row is one message however many addresses hold it (review
    /// of 863e4c4, M1): its keys come as one, each copy acted on, the line
    /// counting it once; moved into a folder, only the copy of that folder's
    /// address moves (else the first), never a second beside it.
    #[test]
    fn a_row_s_copies_act_as_one_message() {
        let row = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<String>>();
        assert_eq!(rows_of(r#"["/a", ["/b", "/c"]]"#), [row(&["/a"]), row(&["/b", "/c"])]);
        assert_eq!(rows_of(r#"["/a", "/b"]"#), [row(&["/a"]), row(&["/b"])]);
        assert!(rows_of("not json").is_empty() && rows_of("[[]]").is_empty());
        let rows = [row(&["/work/1", "/home/1"]), row(&["/home/2"])];
        assert_eq!(messages_in(&rows, |_| true), 2);
        assert_eq!(messages_in(&rows, |k| k.starts_with("/home/2")), 1);
        let account_of = |k: &str| Some(k.split('/').nth(1).unwrap_or_default().to_string());
        assert_eq!(one_per_row(&rows, "work", account_of), ["/work/1", "/home/2"]);
        assert_eq!(one_per_row(&rows, "home", account_of), ["/home/1", "/home/2"]);
        assert_eq!(undo_line("undo-many-archived", 1), tr().text("undo-archived", None));
        assert_eq!(undo_line("undo-many-trashed", 2), say("undo-many-trashed", &[("n", "2".to_string())]));
    }

    /// The mailbox crosses by pages (the unified mailbox's part 5, §6): sixty
    /// rows a page from its place, keys relative to the folder they share,
    /// false flags and empty words left out; only a page that changed crosses
    /// again, and a page fewer shows itself by its last page's `more`.
    #[test]
    fn the_mailbox_crosses_by_pages() {
        use sioul_core::mailbox::{Chip, Mark, PAGE, Page, Row};
        let row = |n: usize, accounts: &[&str]| Row {
            key: format!("/stand-in/mail/{}/cur/1777{n:06}.U7-{n}.sioul:2,S", accounts[0]),
            keys: accounts.iter().map(|a| format!("/stand-in/mail/{a}/cur/1777{n:06}.U7-{n}.sioul:2,S")).collect(),
            uri: format!("mid:m{n}@example.org"),
            account: accounts[0].into(),
            folder: "INBOX".into(),
            role: Role::Inbox,
            who: "Ana".into(),
            address: "ana@example.org".into(),
            subject: format!("Note {n}"),
            day: "Today".into(),
            time: "09:41".into(),
            unread: n == 0,
            read: n != 0,
            flagged: false,
            answered: false,
            attachments: false,
            trust_level: "verified",
            trust: "Signed by example.org".into(),
            checks: String::new(),
            spam: String::new(),
            flag: String::new(),
            hostile: false,
            marks: accounts.iter().map(|a| Mark { account: a.to_string(), letter: "N".into(), tint: 0, title: format!("noa@{a}.example.org") }).collect(),
            kinds: vec!["received"],
            server: false,
            topic: String::new(),
            topic_id: String::new(),
            topic_why: "",
            topic_from: String::new(),
            sent: 0,
            thread: String::new(),
            size: 1,
            member: false,
            face: String::new(),
            undelivered: String::new(),
            borrowed: false,
            standing: "legitimate",
            origin: "unknown",
            unconfirmed: String::new(),
            waits: false,
            asks: String::new(),
        };
        let marks = vec![Mark { account: "work".into(), letter: "N".into(), tint: 0, title: "noa@work.example.org".into() }, Mark { account: "home".into(), letter: "H".into(), tint: 1, title: "noa@home.example.org".into() }];
        let (ask, shown) = (sioul_core::mailbox::Ask::default(), sioul_core::areafilter::Shown { work: true, admin: false, household: false, leisure: false, label: "Work".into(), own: false, device: String::new() });
        let texts_of = |page: &Page| page_texts(page, &ask, &shown, &[], &[]);
        let page_of = |rows: Vec<Row>, more: bool| Page { rows, resting: Vec::new(), addresses: marks.clone(), earlier: true, more, indexing: false, closed: 0, blocked: 0, sentence: String::new(), chip: Chip::All, account: String::new(), windows: 1 };
        let rows: Vec<Row> = (0..PAGE * 2 + 10).map(|n| row(n, if n == 1 { &["work", "home"] } else { &["work"] })).collect();
        let texts = texts_of(&page_of(rows.clone(), false));
        assert_eq!(texts.len(), 3);
        let pages: Vec<serde_json::Value> = texts.iter().map(|t| serde_json::from_str(t).unwrap()).collect();
        assert_eq!(pages.iter().map(|p| (p["start"].as_u64().unwrap(), p["rows"].as_array().unwrap().len(), p["more"].as_bool().unwrap())).collect::<Vec<_>>(), [(0, PAGE, true), (PAGE as u64, PAGE, true), (2 * PAGE as u64, 10, false)]);
        assert_eq!(pages[0]["prefix"], "/stand-in/mail/");
        let first = &pages[0]["rows"][0];
        assert_eq!((first["key"].as_str(), first["unread"].as_bool(), first.get("read"), first.get("flagged"), first.get("keys"), first["marks"].as_str()), (Some("work/cur/1777000000.U7-0.sioul:2,S"), Some(true), None, None, None, Some("0")));
        assert_eq!((pages[0]["rows"][1]["keys"].as_str(), pages[0]["rows"][1]["marks"].as_str()), (Some("work/cur/1777000001.U7-1.sioul:2,S\nhome/cur/1777000001.U7-1.sioul:2,S"), Some("0,1")));
        // The mail rows' fields (16 December 2026): only what a row has crosses; a usurped row says so.
        assert!(first.get("standing").is_none() && first.get("waits").is_none() && first.get("asks").is_none(), "{first}");
        let marked = Row { standing: "usurped", unconfirmed: "letters.example".into(), waits: true, asks: "check".into(), ..row(7, &["work"]) };
        let crossed: serde_json::Value = serde_json::from_str(&texts_of(&page_of(vec![marked], false))[0]).unwrap();
        let one = &crossed["rows"][0];
        assert_eq!((one["standing"].as_str(), one["unconfirmed"].as_str(), one["waits"].as_bool(), one["asks"].as_str(), one["origin"].as_str()), (Some("usurped"), Some("letters.example"), Some(true), Some("check"), Some("unknown")));
        // Published only when changed: the same pages, nothing; a new message at the top, every page.
        let mut held = Vec::new();
        assert_eq!(changed_pages(&mut held, &texts).len(), 3, "new to the window: every page");
        assert!(changed_pages(&mut held, &texts).is_empty(), "nothing changed: nothing crosses");
        let mut shifted = vec![row(999, &["work"])];
        shifted.extend(rows.iter().cloned());
        assert_eq!(changed_pages(&mut held, &texts_of(&page_of(shifted, false))).len(), 3, "a new message at the top shifts every page");
        // A page fewer: the last one left says no more follow.
        let fewer = texts_of(&page_of(rows[..PAGE + 5].to_vec(), false));
        let changed = changed_pages(&mut held, &fewer);
        assert_eq!(serde_json::from_str::<serde_json::Value>(changed.last().unwrap()).unwrap()["more"], false);
        // The window's list emptied (another chip): every page new to it again.
        let mut asked = sioul_core::mailbox::Ask { fresh: true, ..sioul_core::mailbox::Ask::default() };
        asked_fresh(&mut asked, &mut held);
        assert!(held.is_empty() && !asked.fresh);
        assert_eq!(changed_pages(&mut held, &fewer).len(), fewer.len(), "fresh: every page crosses");
        let mut again = sioul_core::mailbox::Ask::default();
        asked_fresh(&mut again, &mut held);
        assert_eq!(held.len(), fewer.len(), "not fresh: what it holds is kept");
        // Nothing shows: one empty page all the same.
        assert_eq!(texts_of(&page_of(Vec::new(), false)).len(), 1);
        // Each page within its budget (§6), these rows' keys as long as a phone's.
        let long: Vec<Row> = (0..PAGE).map(|n| Row { key: format!("/data/user/0/com.aurelienpierre.sioul/files/mail/a-long-account-id/cur/1777000000.U7-{n}.sioul:2,S"), keys: vec![format!("/data/user/0/com.aurelienpierre.sioul/files/mail/a-long-account-id/cur/1777000000.U7-{n}.sioul:2,S")], subject: "A subject of an ordinary length, about the matter at hand".into(), who: "Someone Sending".into(), ..row(n, &["work"]) }).collect();
        let text = &texts_of(&page_of(long, false))[0];
        assert!(text.len() <= 32 * 1024 && text.len() / PAGE <= 450, "{} bytes, {} a row", text.len(), text.len() / PAGE);
        assert_eq!(key_prefix(&["/a/b/c", "/a/b/d", "/a/x"]), "/a/");
        assert_eq!(key_prefix(&["C:\\mail\\a\\1", "C:\\mail\\b\\2"]), "C:\\mail\\");
    }

    /// The other folders' round, asked when the mailbox shows on a phone
    /// (decision 19): at once, then not again within the minute.
    #[test]
    fn the_other_folders_are_asked_once_a_minute() {
        let start = std::time::Instant::now();
        let mut asked = None;
        assert!(bring_due(&mut asked, start));
        assert!(!bring_due(&mut asked, start + Duration::from_secs(30)));
        assert!(bring_due(&mut asked, start + Duration::from_secs(61)));
        assert!(!bring_due(&mut asked, start + Duration::from_secs(62)));
    }

    /// The mailbox's chip and address, kept on this device and read back;
    /// what else it was asked (the search, the windows) is not kept.
    #[test]
    fn the_mailbox_s_chip_and_address_are_kept() {
        sioul_core::config::stand_ins_only();
        assert!(mailbox_view_path().starts_with(sioul_core::config::state_dir()));
        // A new device: its state folder not made yet.
        let fresh = sioul_core::config::state_dir().join(format!("mailbox-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fresh);
        let path = fresh.join("sioul").join("mailbox-view.toml");
        assert_eq!(mailbox_view_in(&path), r#"{"chip":"all","account":""}"#);
        keep_mailbox_view_in(&path, &sioul_core::mailbox::Ask { chip: sioul_core::mailbox::Chip::Spam, account: "work".into(), windows: 3, query: "x".into(), shown_resting: vec!["home".into()], ..sioul_core::mailbox::Ask::default() });
        assert_eq!(mailbox_view_in(&path), r#"{"chip":"spam","account":"work"}"#);
        // Each list's "By conversation", its own; a list Mail has not got, never kept.
        switch_mail_threads_in(&path, "mailbox", true);
        switch_mail_threads_in(&path, "folder", false);
        switch_mail_threads_in(&path, "elsewhere", true);
        assert_eq!(mailbox_view_in(&path), r#"{"chip":"spam","account":"work","threads":{"folder":false,"mailbox":true}}"#);
        keep_mailbox_view_in(&path, &sioul_core::mailbox::Ask::default());
        assert!(mailbox_view_in(&path).contains(r#""threads":{"folder":false,"mailbox":true}"#), "a chip chosen keeps them");
        let _ = std::fs::remove_dir_all(&fresh);
    }

    /// Mail's filter, kept on this device (part 1 of 4 November 2026; the
    /// views' one head, 16 December 2026): an older Sioul's file read (its
    /// chip kept, its one address never used); with nothing ticked the list
    /// shows every area at work, in the evening and at night (it was empty
    /// while you slept); an address switched off, then on again; the areas
    /// ticked held at any hour, never expiring; ticked as they show by
    /// themselves, nothing of the filter left in the file; "Selon vos heures"
    /// ticked, the hours' areas again.
    #[test]
    fn mail_s_filter_is_kept_on_this_device() {
        use sioul_core::areas::{Area, Time, Week};
        use sioul_core::quiet::{Mode, Reason};
        sioul_core::config::stand_ins_only();
        let fresh = sioul_core::config::state_dir().join(format!("mailbox-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fresh);
        let path = fresh.join("sioul").join("mailbox-view.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "chip = \"spam\"\naccount = \"work\"\n").unwrap();
        let now = 1_800_000_000;
        let end = jiff::Timestamp::from_second(now + 3600).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
        let week = Week { work_hours: true, admin_hours: true, ..Week::default() };
        let at_work = Mode { quiet: false, time: Time::Work, week, reason: Reason::Working, until: Some(end), back: None, label: String::new(), here: sioul_core::areas::Here::default() };
        let evening = Mode { quiet: true, time: Time::Leisure, reason: Reason::Evening, until: None, ..at_work.clone() };
        let night = Mode { time: Time::Sleep, ..evening.clone() };
        assert!(night.sleeps() && sioul_core::mailbox::hours_say(&night) == Area::default(), "what reaches you rests at night");
        let (filter, shown) = mailbox_filter_in(&path, &at_work, now);
        assert_eq!(filter, sioul_core::mailbox::Filter { areas: Area::ALL, off: Vec::new() }, "the older file's address is no filter; every area");
        assert!(!shown.own && shown.work && shown.admin && shown.leisure);
        assert_eq!(kept_view(&path).chip, sioul_core::mailbox::Chip::Spam);
        // Regression: the list was empty at night until the person ticked every area again.
        assert_eq!(mailbox_filter_in(&path, &night, now).0.areas, Area::ALL, "the night shows every area");
        assert_eq!(mailbox_filter_in(&path, &evening, now).0.areas, Area::ALL);
        // Home off, work and leisure ticked at work.
        switch_mailbox_address_in(&path, "home", false);
        tick_mailbox_areas_in(&path, "work+leisure", &at_work, now);
        let (filter, shown) = mailbox_filter_in(&path, &at_work, now + 60);
        assert_eq!(filter, sioul_core::mailbox::Filter { areas: Area { leisure: true, ..Area::WORK }, off: vec!["home".into()] });
        assert!(shown.own && shown.leisure);
        // The chip changed beside: the filter kept.
        keep_mailbox_view_in(&path, &sioul_core::mailbox::Ask::default());
        let kept = kept_view(&path);
        assert_eq!((kept.chip, kept.off.clone(), kept.areas.ticked.clone()), (sioul_core::mailbox::Chip::All, vec!["home".to_string()], Some("work+leisure".into())));
        // Work ends, a week passes: the ticks hold, never brought back by the hours.
        assert_eq!(mailbox_filter_in(&path, &evening, now + 3600).0.areas, Area { leisure: true, ..Area::WORK });
        assert_eq!(mailbox_filter_in(&path, &night, now + 7 * 86_400).0.areas, Area { leisure: true, ..Area::WORK });
        assert!(!settle_mailbox_areas_in(&path, &night, now + 7 * 86_400), "nothing settles them");
        // "Selon vos heures" ticked in Domaine: the hours' areas, your ticks aside.
        sioul_core::viewdisplay::set_field_in(&path.with_file_name("view-display.toml"), "mail", "areas", "all").unwrap();
        switch_mailbox_address_in(&path, "home", true);
        tick_mailbox_areas_in(&path, "work+admin+household+leisure", &at_work, now + 120);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "chip = \"all\"\naccount = \"\"\n", "ticked as it shows by itself: nothing kept");
        sioul_core::viewdisplay::set_field_in(&path.with_file_name("view-display.toml"), "mail", "hours", "yes").unwrap();
        // « Ménage » with no hours of its own comes at any hour (`areas::brought`, M1).
        assert_eq!(mailbox_filter_in(&path, &at_work, now + 180).0.areas, Area::WORK.with(Area::HOUSEHOLD));
        assert_eq!(mailbox_filter_in(&path, &night, now + 180).0.areas, Area::default());
        let _ = std::fs::remove_dir_all(&fresh);
    }

    /// Spam and Not spam waiting for their Undo (part 1 of 4 November 2026):
    /// said at once in the mailbox (its files in view, their words given);
    /// in a folder, Not spam where it lies stays in view, the moves in and
    /// out of the junk leave the folder as before.
    #[test]
    fn what_you_said_waiting_for_its_undo_shows_at_once() {
        use sioul_core::spam::labels::Label;
        let account = Account::imap("work", "noa@work.example.org", "imap.example.org", 993, sioul_core::config::Security::Tls, None);
        let junked = PathBuf::from("/stand-in/INBOX/cur/1.U7-1.sioul:2,S");
        let unjunked = PathBuf::from("/stand-in/.Junk/cur/2.U7-2.sioul:2,S");
        let kept = PathBuf::from("/stand-in/INBOX/cur/3.U7-3.sioul:2,S");
        let archived = PathBuf::from("/stand-in/INBOX/cur/4.U7-4.sioul:2,S");
        let waiting = vec![(account.clone(), junked.clone(), Action::Junk), (account.clone(), unjunked.clone(), Action::NotJunk), (account.clone(), kept.clone(), Action::NotSpam)];
        let hidden: BTreeSet<PathBuf> = [&junked, &unjunked, &kept, &archived].into_iter().cloned().collect();
        let (left, said) = mailbox_waiting(&hidden, &waiting);
        assert_eq!(left, BTreeSet::from([archived.clone()]), "only what is no word of yours leaves the mailbox");
        assert_eq!(said, BTreeMap::from([(junked.clone(), Label::Spam), (unjunked.clone(), Label::Ham), (kept.clone(), Label::Ham)]));
        let mut flags = sioul_core::spam::labels::Flags::default();
        let left = folder_waiting(&hidden, &waiting, &mut flags);
        assert_eq!(left, BTreeSet::from([junked, unjunked, archived]), "a folder: only Not spam where it lies stays");
        assert_eq!([Action::Junk, Action::NotJunk, Action::NotSpam, Action::Archive].map(|a| said_by(&a)), [Some(Label::Spam), Some(Label::Ham), Some(Label::Ham), None]);
    }

    /// The Reader's button reads who you blocked, as the batch does, though
    /// its verdict is made without them: a proven sender's one click rests,
    /// and says why; let out of the list, it is back.
    #[test]
    fn the_readers_button_rests_for_a_blocked_sender() {
        sioul_core::config::stand_ins_only();
        let id = format!("reader-blocked-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let blocked = sioul_core::config::config_dir().join(format!("{id}.txt"));
        std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
        std::fs::write(&blocked, "*@pest.example\n").unwrap();
        let config: Config = toml::from_str(&format!("blocked_senders = '{}'\n[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"noa@home.example\"\nhost = \"imap.example.org\"\nmaildir = '{}'\ntrusted_authserv_ids = [\"mx.example.org\"]\n", blocked.display(), root.display())).unwrap();
        let file = root.join("cur").join(format!("1777000001.U7-1.sioul{}2,S", maildir::INFO));
        std::fs::write(&file, "Authentication-Results: mx.example.org; dkim=pass header.d=pest.example header.s=s1 header.b=QUJD; dmarc=pass header.from=pest.example\r\nDKIM-Signature: v=1; d=pest.example; s=s1; h=from:to:list-unsubscribe:list-unsubscribe-post; bh=Zm9v; b=QUJDREVG\r\nMessage-ID: <1@pest.example>\r\nFrom: Pest <news@pest.example>\r\nTo: noa@home.example\r\nDate: Tue, 27 Oct 2026 09:00:00 +0100\r\nSubject: Issue\r\nList-Id: Pest <pest.example>\r\nList-Unsubscribe: <https://pest.example/u/1>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nThis week.\r\n").unwrap();
        let sources: Vec<sioul_core::config::Source> = config.mail_sources().into_iter().map(|mut s| {
            s.folder = s.folder.canonicalize().unwrap();
            s
        }).collect();
        // As the Reader judges it (`World::judge`): nobody is blocked in its verdict.
        let path = file.canonicalize().unwrap();
        let judged = sioul_core::porch::judge(std::slice::from_ref(&path), &sources, None, &sioul_core::porch::KnownSenders::default(), &sioul_core::porch::Senders::default(), 1_790_000_000);
        let triaged = judged.into_iter().next().unwrap();
        assert_eq!(triaged.trust, sioul_core::trust::Trust::Verified);
        let shown = unsubscribe_view(&config, &sioul_core::porch::Senders::load(&config), &triaged).unwrap();
        assert!(!shown.offered && shown.way.is_empty(), "{shown:?}");
        assert_eq!(shown.tip, tr().text("unsubscribe-not-blocked", None));
        // Off the list: its one click is back.
        std::fs::write(&blocked, "").unwrap();
        let shown = unsubscribe_view(&config, &sioul_core::porch::Senders::load(&config), &triaged).unwrap();
        assert!(shown.offered && shown.way == "one-click", "{shown:?}");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(blocked);
    }

    /// A Spam click schedules the same leaving as Unsubscribe, one per list,
    /// only for what meets the rule and only while the switch is on; Not spam
    /// takes back what your Spam scheduled, never what you asked for by hand.
    #[test]
    fn saying_spam_leaves_the_list_and_not_spam_takes_it_back() {
        sioul_core::config::stand_ins_only();
        use sioul_core::folders::folder;
        let id = format!("leave-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let mut config: Config = toml::from_str(&format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"noa@home.example\"\nhost = \"imap.example.org\"\nmaildir = '{}'\ntrusted_authserv_ids = [\"mx.example.org\"]\n", root.display())).unwrap();
        let account = config.accounts[0].clone();
        let folders = [folder("INBOX", Some("/"), Some(Role::Inbox))];
        let saved: String = folders.iter().map(|f| format!("[[folder]]\nname = \"{}\"\ndisplay = \"{}\"\nrole = \"{}\"\nlocal = \"{}\"\n", f.name, f.display, serde_json::to_value(f.role).unwrap().as_str().unwrap(), f.local)).collect();
        std::fs::create_dir_all(sioul_core::folders::saved_path(&id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&id), saved).unwrap();
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let letter = |uid: u32, list: &str, dmarc: &str| {
            let raw = format!("Authentication-Results: mx.example.org; dkim=pass header.d={list}.example header.s=s1 header.b=QUJD; dmarc={dmarc} header.from={list}.example\r\nDKIM-Signature: v=1; d={list}.example; s=s1; h=from:to:list-unsubscribe:list-unsubscribe-post; bh=Zm9v; b=QUJDREVG\r\nMessage-ID: <{uid}@{list}.example>\r\nFrom: Letters <news@{list}.example>\r\nTo: noa@home.example\r\nDate: Tue, 27 Oct 2026 09:00:00 +0100\r\nSubject: Issue {uid}\r\nList-Id: {list} <{list}.example>\r\nList-Unsubscribe: <https://{list}.example/u/{uid}>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nThis week.\r\n");
            let file = root.join("cur").join(format!("17770000{uid:02}.U7-{uid}.sioul{}2,S", maildir::INFO));
            std::fs::write(&file, raw).unwrap();
            file
        };
        let (one, two, other, forged) = (letter(1, "alpha", "pass"), letter(2, "alpha", "pass"), letter(3, "beta", "pass"), letter(4, "gamma", "fail"));
        let shared = Shared::default();
        let wait = |work: Work| {
            let pending = Arc::new(Pending { work, line: String::new(), taken: AtomicBool::new(false), by: std::thread::current().id() });
            shared.pending.lock().unwrap().push(Arc::clone(&pending));
            pending
        };
        // Spam said of four messages of three lists, one of them forged: its word waits for its Undo.
        let files = vec![one.clone(), two.clone(), other.clone(), forged.clone()];
        let word = wait(Work::Many(files.iter().map(|file| Work::Act { account: account.clone(), file: file.clone(), action: Action::Junk }).collect()));
        let works = spam_leaves(&config, &shared, &files);
        let shown: Vec<(String, String)> = works.iter().map(|(work, _)| match work {
            Work::Unsubscribe { list, way: unsubscribe::Way::OneClick { url }, by_spam: true, .. } => (list.key.clone(), url.clone()),
            _ => panic!("the same pending work"),
        }).collect();
        // One per list, the newest of a list: its two messages have one Date, the later Message-ID wins.
        assert_eq!(shown, [("list-id:alpha.example".to_string(), "https://alpha.example/u/2".to_string()), ("list-id:beta.example".to_string(), "https://beta.example/u/3".to_string())]);
        assert_eq!(works[0].1, say("unsubscribe-pending", &[("list", "alpha".to_string())]), "its usual sentence");
        // The switch off: nothing.
        config.mail.leave_on_spam = Some(false);
        assert!(spam_leaves(&config, &shared, &files).is_empty());
        config.mail.leave_on_spam = None;
        // Their leaving waits, one by your Spam, one by your own click on Unsubscribe.
        let mut scheduled: Vec<Arc<Pending>> = Vec::new();
        for (work, _) in works {
            scheduled.push(wait(work));
        }
        assert!(spam_leaves(&config, &shared, &files).is_empty(), "never asked twice while it waits");
        let by_hand = wait(Work::Unsubscribe { list: unsubscribe::List { key: "list-id:hand.example".into(), name: "Hand".into() }, sender: String::new(), account: String::new(), way: unsubscribe::Way::OneClick { url: "https://hand.example/u".into() }, by_spam: false });
        // Not spam within the ten seconds: that list's leaving taken back, the others' still waiting.
        let taken = take_back_leaving(&shared, &BTreeSet::from(["list-id:alpha.example".to_string(), "list-id:hand.example".to_string()]));
        assert_eq!(taken.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(), ["alpha"]);
        assert!(scheduled[0].taken.load(Ordering::Relaxed), "its timer now finds it taken: nothing is sent");
        assert!(!scheduled[1].taken.load(Ordering::Relaxed) && !by_hand.taken.load(Ordering::Relaxed));
        // Your Undo of the word itself: asked again, no word, nothing to leave.
        word.taken.store(true, Ordering::Relaxed);
        shared.pending.lock().unwrap().clear();
        assert!(spam_leaves(&config, &shared, &files).is_empty(), "no word of yours: nothing");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Proven mail your provider put in Spam (part 2 of 4 November 2026): the
    /// row brings back what came in the last two weeks from a domain you deal
    /// with, proven, nobody's word on it, never handled on any device; nothing
    /// when it says "Mark only"; Undo leaves it for good (`left_in_junk`); Not
    /// spam on proven mail finds the same domain's other proven mail in a
    /// Junk folder, never an unproven one.
    #[test]
    fn proven_mail_is_brought_back_as_the_row_says() {
        sioul_core::config::stand_ins_only();
        use sioul_core::folders::folder;
        let id = format!("proven-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let mut config: Config = toml::from_str(&format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"noa@home.example\"\nhost = \"imap.example.org\"\nmaildir = '{}'\ntrusted_authserv_ids = [\"mx.example.org\"]\n", root.display())).unwrap();
        let account = config.accounts[0].clone();
        let folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("Junk", Some("/"), Some(Role::Junk))];
        let saved: String = folders.iter().map(|f| format!("[[folder]]\nname = \"{}\"\ndisplay = \"{}\"\nrole = \"{}\"\nlocal = \"{}\"\n", f.name, f.display, serde_json::to_value(f.role).unwrap().as_str().unwrap(), f.local)).collect();
        std::fs::create_dir_all(sioul_core::folders::saved_path(&id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&id), saved).unwrap();
        for f in &folders {
            for sub in ["tmp", "new", "cur"] {
                std::fs::create_dir_all(root.join(&f.local).join(sub)).unwrap();
            }
        }
        let junk = folders[1].local.clone();
        let now = jiff::Timestamp::now().as_second();
        let put = |local: &str, uid: u32, from: &str, proof: &str, flags: &str, arrived: i64| -> PathBuf {
            let path = root.join(local).join("cur").join(format!("{arrived}.U7-{uid}.sioul{}2,{flags}", maildir::INFO));
            let domain = from.rsplit_once('@').unwrap().1.trim_end_matches('>');
            // Sent when it arrived: the mailbox's window reads the Date (`mailcache::sent_at`), so a
            // Date written once ran out of it two weeks later, whatever the code (18 November 2026, 09:00).
            let date = jiff::Timestamp::from_second(arrived).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000");
            let raw = format!("Authentication-Results: mx.example.org; spf=pass smtp.mailfrom={domain}; dkim={proof} header.d={domain}; dmarc={proof} header.from={domain}\r\nMessage-ID: <m{uid}@{domain}>\r\nFrom: {from}\r\nTo: noa@home.example\r\nSubject: Notice {uid}\r\nDate: {date}\r\n\r\nText.\r\n");
            std::fs::write(&path, raw).unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(arrived as u64)).unwrap();
            path
        };
        let (hour, notice) = (3600, "Notices <notification@notif.post.example>");
        // Read in the inbox: post.example is a domain you deal with.
        put("", 1, "Orders <commande@shop.post.example>", "pass", "S", now - 48 * hour);
        let fresh = put(&junk, 2, notice, "pass", "S", now - hour);
        let old = put(&junk, 3, notice, "pass", "S", now - 20 * 86_400);
        let said_junk = put(&junk, 4, notice, "pass", &format!("S{}", maildir::JUNK), now - hour);
        let unproven = put(&junk, 5, notice, "fail", "S", now - hour);
        let stranger = put(&junk, 6, "Prize <prize@lottery.example>", "pass", "S", now - hour);
        let handled = put(&junk, 7, notice, "pass", "S", now - hour);
        let state = sioul_core::spam::labels::state();
        let back = sioul_core::spam::labels::Back { at: now, account: id.clone(), folder: "Junk".into(), uidvalidity: 7, uid: 7, message_id: Some("m7@notif.post.example".into()), back: sioul_core::spam::labels::BackKind::Brought };
        // Another device's log of this test's own: the other tests' logs beside it are left as they are.
        let phone_log = sioul_core::spam::labels::own_moved_log(&state, &format!("{id}-phone"));
        sioul_core::spam::labels::append_to(&phone_log, &back).unwrap();
        let dealings = Arc::new(sioul_core::spam::vouched::Dealings::gather(&config));
        assert!(dealings.of("notification@notif.post.example").is_some(), "read in the inbox: dealt with");
        let all = [fresh.clone(), old, said_junk, unproven, stranger, handled];
        assert_eq!(brought_back(&config, Arc::clone(&dealings), &account, &all), [fresh.clone()], "only the fresh proven one, unsaid, never handled");
        config.spam.proven = Some("mark".into());
        assert!(brought_back(&config, Arc::clone(&dealings), &account, &all).is_empty(), "Mark only: nothing moves");
        config.spam.proven = None;
        // Undo: left where it is, for good, on every device.
        sioul_sync::mailbox::left_in_junk(&account, &fresh).unwrap();
        assert!(brought_back(&config, Arc::clone(&dealings), &account, &all).is_empty());
        // Not spam on proven mail from a domain not dealt with yet: its other proven mail in a Junk folder, under the same Undo.
        let said = put(&junk, 8, "Club <news@club.example>", "pass", "S", now - hour);
        let other = put(&junk, 9, "Club <events@mail.club.example>", "pass", "S", now - hour);
        put(&junk, 10, "Club <x@club.example>", "fail", "S", now - hour);
        // As the mailbox has them: the Junk folder's index filled.
        sioul_core::mailcache::folder(&id, &root, &junk);
        let (domain, others) = also_back_in(&config, &[(account.clone(), said.clone())]);
        assert_eq!((domain.as_str(), others.into_iter().map(|(_, f)| f).collect::<Vec<_>>()), ("club.example", vec![other]));
        // Not spam on an unproven message: nothing else comes back.
        let (_, none) = also_back_in(&config, &[(account.clone(), all[3].clone())]);
        assert!(none.is_empty());
        drop(dealings);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(sioul_core::folders::saved_path(&id));
        // Its own log alone: the folder of every device's logs holds the other tests' too, which
        // read their lines back (its Undo's line in this device's log names its own account).
        let _ = std::fs::remove_file(&phone_log);
        if let Some(dir) = sioul_core::mailcache::account_dir(&id) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// The row never takes the Undo of an act of yours still waiting (review of
    /// part 2): yours waits, its own bringing back does not count; undone, its
    /// messages are left for good, with your Not spam too, your act's alone
    /// writing nothing.
    #[test]
    fn a_bring_back_leaves_your_undo_alone_and_its_undo_is_for_good() {
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        let account = Account::imap("home-undo", "noa@home.example", "imap.example.org", 993, sioul_core::config::Security::Tls, None);
        let brought = |file: &str| Work::Act { account: account.clone(), file: PathBuf::from(file), action: Action::BroughtBack };
        let waiting = |work: Work| Arc::new(Pending { work, line: String::new(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        assert!(!yours_waiting(&shared), "nothing waits");
        shared.pending.lock().unwrap().push(waiting(Work::Many(vec![brought("/x/.Junk/cur/1.U7-1.sioul:2,S")])));
        assert!(!yours_waiting(&shared), "the row's own bringing back is nobody's act");
        wait_to_remove(&shared, PathBuf::from("/lists/task.ics"));
        assert!(yours_waiting(&shared), "your deletion waits for its Undo");
        // Undone: left for good. A stand-in account's folders, its Junk message, Sioul's own file name.
        let root = sioul_core::config::data_dir().join(format!("undo-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut account = account.clone();
        account.maildir = Some(root.display().to_string());
        let folders = [sioul_core::folders::folder("INBOX", Some("/"), Some(Role::Inbox)), sioul_core::folders::folder("Junk", Some("/"), Some(Role::Junk))];
        let saved: String = folders.iter().map(|f| format!("[[folder]]\nname = \"{}\"\ndisplay = \"{}\"\nrole = \"{}\"\nlocal = \"{}\"\n", f.name, f.display, serde_json::to_value(f.role).unwrap().as_str().unwrap(), f.local)).collect();
        std::fs::create_dir_all(sioul_core::folders::saved_path(&account.id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&account.id), saved).unwrap();
        let junk = root.join(&folders[1].local).join("cur");
        std::fs::create_dir_all(&junk).unwrap();
        let file = junk.join(format!("1793700000.U7-5.sioul{}2,S", maildir::INFO));
        std::fs::write(&file, "Message-ID: <undo-5@notif.post.example>\r\nFrom: Notices <notification@notif.post.example>\r\nSubject: Notice\r\n\r\nText.\r\n").unwrap();
        let said = Work::Act { account: account.clone(), file: file.clone(), action: Action::NotJunk };
        let cascade = Work::Many(vec![said, Work::Act { account: account.clone(), file: file.clone(), action: Action::BroughtBack }]);
        assert_eq!(leave_brought_back(&cascade), None);
        let backs = sioul_core::spam::labels::read_back_in(&sioul_core::spam::labels::state());
        assert!(backs.iter().any(|b| b.back == sioul_core::spam::labels::BackKind::Left && b.message_id.as_deref() == Some("undo-5@notif.post.example")), "{backs:?}");
        assert_eq!(leave_brought_back(&Work::Act { account: account.clone(), file, action: Action::NotJunk }), None, "your act alone writes nothing");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(sioul_core::folders::saved_path(&account.id));
    }

    /// A removal done now (a letter's task made again, `remove_now`): its
    /// "Undo" gone at once, the work done on a thread of its own, never the
    /// caller's (review of 8b57a35, L17), and only once.
    #[test]
    fn a_removal_done_now_runs_off_the_caller_s_thread() {
        let pending = Arc::new(Pending { work: Work::Skip { account: String::new(), file: PathBuf::from("/stand-in/task.ics"), start: 0 }, line: String::new(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        let (tell, heard) = std::sync::mpsc::channel();
        assert!(take_off_thread(&pending, move |_| tell.send(std::thread::current().id()).unwrap()));
        assert!(pending.taken.load(Ordering::Relaxed), "its Undo gone at once");
        let ran_on = heard.recv_timeout(Duration::from_secs(5)).expect("done");
        assert_ne!(ran_on, std::thread::current().id(), "never on the caller's thread");
        assert!(!take_off_thread(&pending, |_| panic!("done twice")), "taken once");
    }

    #[test]
    fn a_task_and_its_blocks_go_together_or_stay_together() {
        // A task deleted with its time block to come (`work::delete`, `blocks::with_task`): one "Undo" for both.
        let dir = std::env::temp_dir().join(format!("sioul-removals-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (task, block, gone) = (dir.join("task.ics"), dir.join("block.ics"), dir.join("gone.ics"));
        std::fs::write(&task, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        std::fs::write(&block, "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:b\r\nX-SIOUL-TASK:t\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = Shared::default();
        let work = Work::Many(vec![Work::Remove { account: String::new(), file: task.clone() }, Work::Remove { account: String::new(), file: block.clone() }]);
        let pending = Arc::new(Pending { work, line: String::new(), taken: AtomicBool::new(false), by: std::thread::current().id() });
        shared.pending.lock().unwrap().push(Arc::clone(&pending));
        // While "Undo" is offered: both out of view, both still there.
        let (hidden, _) = hidden_pim(&shared);
        assert!(hidden.contains(&task) && hidden.contains(&block), "{hidden:?}");
        assert!(touches_pim(&pending.work) && task.exists() && block.exists());
        // Undone (taken off the list, never done): both back, untouched.
        assert!(!pending.taken.swap(true, Ordering::Relaxed));
        shared.pending.lock().unwrap().clear();
        assert!(hidden_pim(&shared).0.is_empty() && task.exists() && block.exists());
        // Left to its ten seconds: both deleted; one gone already is said, the other still deleted.
        let late = Work::Many(vec![Work::Remove { account: String::new(), file: gone.clone() }, Work::Remove { account: String::new(), file: task.clone() }, Work::Remove { account: String::new(), file: block.clone() }]);
        let said = perform(&late, &shared);
        assert!(said.is_some_and(|line| line.contains("gone.ics")));
        assert!(!task.exists() && !block.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A deletion waits its ten seconds; meanwhile its event gained a guest
    /// (a sync brought its organizer's invitation): neither it nor one time of
    /// it is taken out, and what stopped it is said; your own event with an
    /// email alarm still is (`agenda::may_change`, on the file as it is then).
    #[test]
    fn a_removal_never_takes_out_the_meeting_its_event_became() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Removals meanwhile", None, &["VEVENT"]).unwrap();
        let shared = Shared::default();
        let event = |extra: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:removal-1\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:20991028T090000Z\r\nDTEND:20991028T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Review\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let file = calendar.dir.join("review.ics");
        std::fs::write(&file, event("")).unwrap();
        // Asked while it was your own; a guest came before its ten seconds ended.
        let meeting = event("ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n");
        std::fs::write(&file, &meeting).unwrap();
        let said = perform(&Work::Remove { account: String::new(), file: file.clone() }, &shared);
        assert!(said.is_some() && std::fs::read_to_string(&file).unwrap() == meeting, "{said:?}");
        let first = "2099-10-28T09:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let said = perform(&Work::Skip { account: String::new(), file: file.clone(), start: first }, &shared);
        assert!(said.is_some() && std::fs::read_to_string(&file).unwrap() == meeting, "{said:?}");
        // Your own, an email alarm's recipient in it: taken out.
        std::fs::write(&file, event("BEGIN:VALARM\r\nACTION:EMAIL\r\nATTENDEE:mailto:paul@example.org\r\nSUMMARY:Soon\r\nDESCRIPTION:Soon\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n")).unwrap();
        assert_eq!(perform(&Work::Remove { account: String::new(), file: file.clone() }, &shared), None);
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A stand-in address, its Maildir under the test's own folders: an
    /// inbox, Sent and Gmail's "All Mail", with the messages a list must show
    /// alike whether it reads lines or parses: verified, from a list with a
    /// failed DMARC and a code in its text only, an answer with folded ids,
    /// one without a Message-ID, an attachment, one unread, one flagged.
    fn lines_account(name: &str) -> (Account, Vec<Folder>, PathBuf) {
        sioul_core::config::stand_ins_only();
        use sioul_core::folders::folder;
        let id = format!("lines-{name}-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let config: Config = toml::from_str(&format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"me@example.org\"\nhost = \"imap.example.org\"\nmaildir = '{}'\n", root.display())).unwrap();
        let folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("[Gmail]/Sent Mail", Some("/"), Some(Role::Sent)), folder("[Gmail]/All Mail", Some("/"), Some(Role::All))];
        for f in &folders {
            for sub in ["tmp", "new", "cur"] {
                std::fs::create_dir_all(root.join(&f.local).join(sub)).unwrap();
            }
        }
        let put = |local: &str, uid: u32, flags: Option<&str>, raw: &str| {
            let (sub, name) = match flags {
                Some(flags) => ("cur", format!("17770000{uid:02}.U7-{uid}.sioul{}2,{flags}", maildir::INFO)),
                None => ("new", format!("17770000{uid:02}.U7-{uid}.sioul")),
            };
            std::fs::write(root.join(local).join(sub).join(name), raw.replace('\n', "\r\n")).unwrap();
        };
        let pass = "Authentication-Results: mx.example.org; dkim=pass header.d=example.org; spf=pass smtp.mailfrom=example.org; dmarc=pass header.from=example.org\n";
        let lunch = format!("{pass}Message-ID: <a1@example.org>\nFrom: Ana <ana@example.org>\nTo: Me <me@example.org>\nDate: Mon, 26 Oct 2026 09:00:00 +0100\nSubject: Lunch\nMIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/plain\n\nThe menu.\n--b\nContent-Type: application/pdf; name=menu.pdf\nContent-Disposition: attachment; filename=menu.pdf\nContent-Transfer-Encoding: base64\n\nJVBERi0=\n--b--\n");
        put("", 1, Some("S"), &lunch);
        put("", 2, Some("S"), "Authentication-Results: mx.example.org; dkim=fail header.d=service.example; dmarc=fail header.from=service.example\nMessage-ID: <c2@service.example>\nFrom: Service <no-reply@service.example>\nTo: me@example.org\nDate: Tue, 27 Oct 2026 10:00:00 +0100\nSubject: Your account\nList-Unsubscribe: <mailto:unsubscribe@service.example>\nPrecedence: bulk\n\nYour verification code is 482913. It expires in 10 minutes.\n");
        put("", 3, None, "Authentication-Results: mx.example.org;\n dkim=pass header.d=example.org;\n dmarc=pass header.from=example.org\nMessage-ID: <a3@example.org>\nFrom: Ana <ana@example.org>\nTo: Me <me@example.org>\nDate: Wed, 28 Oct 2026 11:00:00 +0100\nIn-Reply-To: <s1@example.org>\nReferences: <a1@example.org>\n <s1@example.org>\nSubject: Re: Lunch\n\nSee you.\n");
        put("", 4, Some("FS"), "From: =?UTF-8?Q?L=C3=A9a?= <lea@example.net>\nTo: me@example.org\nDate: Thu, 29 Oct 2026 12:00:00 +0100\nSubject: =?UTF-8?Q?R=C3=A9union?=\n\nNo id.\n");
        let sent = "Message-ID: <s1@example.org>\nFrom: Me <me@example.org>\nTo: Ana <ana@example.org>\nDate: Mon, 26 Oct 2026 13:00:00 +0100\nIn-Reply-To: <a1@example.org>\nReferences: <a1@example.org>\nSubject: Re: Lunch\n\nYes.\n";
        put(&folders[1].local, 5, Some("S"), sent);
        // "All Mail": the inbox's and Sent's copies, and one archived.
        put(&folders[2].local, 6, Some("S"), &lunch);
        put(&folders[2].local, 7, Some("S"), sent);
        put(&folders[2].local, 8, Some("S"), "Message-ID: <x8@example.org>\nFrom: Bo <bo@example.org>\nTo: me@example.org\nDate: Fri, 23 Oct 2026 08:00:00 +0100\nSubject: Archived\n\nOld.\n");
        (config.accounts[0].clone(), folders, root)
    }

    /// The same folder's list, read as Mail read it before its index: every
    /// message parsed, Gmail's archive by the ids parsed from the inbox and Sent.
    fn parsed_cards(account: &Account, folders: &[Folder], folder: &Folder, hidden: &BTreeSet<PathBuf>, threads: bool) -> (Vec<Card>, Option<Vec<Card>>) {
        let root = account.maildir_path();
        let mut elsewhere = BTreeSet::new();
        if folder.role == Role::All {
            elsewhere.extend(maildir::message_ids(&root));
            for sent in folders.iter().filter(|f| f.role == Role::Sent) {
                elsewhere.extend(maildir::message_ids(&root.join(&sent.local)));
            }
        }
        let cards = maildir::read_messages(&root.join(&folder.local))
            .into_iter()
            .filter(|c| c.path.as_ref().is_none_or(|p| !hidden.contains(p)))
            .filter(|c| c.message_id.as_ref().is_none_or(|id| !elsewhere.contains(id)))
            .collect();
        let sent = (threads && !matches!(folder.role, Role::Sent | Role::Drafts)).then(|| folders.iter().filter(|f| f.role == Role::Sent).flat_map(|f| maildir::read_messages(&root.join(&f.local))).collect());
        (cards, sent)
    }

    /// A folder's list made from its lines equals the one made by parsing
    /// every message: the inbox alone and by conversation, Sent, Gmail's
    /// archive alone and by conversation, a message waiting for its Undo left out.
    #[test]
    fn a_folder_list_from_lines_equals_the_one_parsed() {
        let (account, folders, root) = lines_account("equal");
        let words = sioul_core::words::current();
        let trusted = vec!["mx.example.org".to_string()];
        let hidden: BTreeSet<PathBuf> = [root.join("cur").join(format!("1777000004.U7-4.sioul{}2,FS", maildir::INFO))].into();
        let list = |folder: &Folder, (cards, sent): (Vec<Card>, Option<Vec<Card>>)| json(&view::folder(&account, folder, cards, &trusted, &[], &words, usize::MAX, "", tr(), sent, &Default::default(), None, &|_| None));
        for _ in 0..2 {
            // Made, then read from the index.
            for (folder, threads) in [(&folders[0], false), (&folders[0], true), (&folders[1], false), (&folders[1], true), (&folders[2], false), (&folders[2], true)] {
                for hidden in [&BTreeSet::new(), &hidden] {
                    let lines = list(folder, folder_cards(&account, &folders, folder, hidden, threads));
                    let parsed = list(folder, parsed_cards(&account, &folders, folder, hidden, threads));
                    assert_eq!(lines, parsed, "{} by conversation: {threads}", folder.name);
                }
            }
        }
        // The list mail with its code in its text only: forged, as the Porch judges it, from its line too.
        let inbox = list(&folders[0], folder_cards(&account, &folders, &folders[0], &BTreeSet::new(), false));
        let view: serde_json::Value = serde_json::from_str(&inbox).unwrap();
        let service = view["items"].as_array().unwrap().iter().find(|i| i["address"] == "no-reply@service.example").unwrap();
        assert_eq!(service["trust_level"], "forged", "{service}");
        // Gmail's archive: only the message the inbox and Sent do not show.
        let archive: serde_json::Value = serde_json::from_str(&list(&folders[2], folder_cards(&account, &folders, &folders[2], &BTreeSet::new(), false))).unwrap();
        assert_eq!(archive["items"].as_array().unwrap().iter().map(|i| i["subject"].as_str().unwrap()).collect::<Vec<_>>(), ["Archived"]);
        let _ = std::fs::remove_dir_all(&root);
        if let Some(dir) = sioul_core::mailcache::account_dir(&account.id) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A refresh of Mail parses no message: the folder's list, Gmail's
    /// archive and the conversations' answers come from the lines; a new
    /// message is read once, the one opened is read whole by the Reader only.
    #[test]
    fn a_refresh_of_mail_parses_no_message() {
        let (account, folders, root) = lines_account("refresh");
        let cases = [(&folders[0], true), (&folders[1], false), (&folders[2], true)];
        for (folder, threads) in cases {
            folder_cards(&account, &folders, folder, &BTreeSet::new(), threads);
        }
        maildir::parses_reset();
        for (folder, threads) in cases {
            let (cards, _) = folder_cards(&account, &folders, folder, &BTreeSet::new(), threads);
            assert!(!cards.is_empty());
        }
        assert_eq!(maildir::parses(), 0, "a refresh parses nothing");
        std::fs::write(root.join("new").join("1777000099.U7-99.sioul"), "Message-ID: <n9@example.org>\r\nFrom: bo@example.org\r\nSubject: New\r\n\r\nHi\r\n").unwrap();
        for (folder, threads) in cases {
            folder_cards(&account, &folders, folder, &BTreeSet::new(), threads);
        }
        assert_eq!(maildir::parses(), 1, "a new message read once");
        let _ = std::fs::remove_dir_all(&root);
        if let Some(dir) = sioul_core::mailcache::account_dir(&account.id) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// A measure, run by hand (`cargo test --release -p sioul-app
    /// measure_the_folders_on_a_large_stand_in -- --ignored --nocapture`, in
    /// folders made for tests): a stand-in Maildir of 20,000 invented
    /// messages over 20 folders (`SIOUL_MEASURE_MAILDIR`, else under
    /// /var/tmp), made once; then a refresh of Mail as before the folders'
    /// indexes (every message of the folder parsed, Gmail's archive parsing
    /// the inbox and Sent for their ids), the first index of every folder,
    /// and a refresh now: times and parses, and the look at everything links
    /// make (`MailIndex::build_ranked`).
    #[test]
    #[ignore]
    fn measure_the_folders_on_a_large_stand_in() {
        sioul_core::config::stand_ins_only();
        use sioul_core::folders::folder;
        let root = std::env::var_os("SIOUL_MEASURE_MAILDIR").map_or_else(|| PathBuf::from(format!("/var/tmp/sioul-measure-maildir-{}", std::process::id())), PathBuf::from);
        let mut folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("Sent", Some("/"), Some(Role::Sent)), folder("Archive", Some("/"), Some(Role::Archive)), folder("[Gmail]/All Mail", Some("/"), Some(Role::All))];
        for n in 1..=16 {
            folders.push(folder(&format!("Projects/Project {n:02}"), Some("/"), None));
        }
        let config: Config = toml::from_str(&format!("[[account]]\nid = \"measure\"\nkind = \"imap\"\naddress = \"me@example.org\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\n", root.display())).unwrap();
        let account = config.accounts[0].clone();
        let per = 1000;
        if !root.join("made").exists() {
            let body = |n: usize| -> String {
                match n % 20 {
                    // A newsletter: HTML, list headers, sometimes a code in its text.
                    0..=4 => format!("List-Id: <news{}.example.org>\r\nList-Unsubscribe: <mailto:u@example.org>\r\nContent-Type: text/html; charset=UTF-8\r\n\r\n<html><body>{}<p>Your code is {}.</p></body></html>\r\n", n % 7, "<p>News of the week, and more news.</p>".repeat(400), 100_000 + n),
                    // With a PDF attached.
                    5 => format!("MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nThe invoice.\r\n--b\r\nContent-Type: application/pdf; name=f.pdf\r\nContent-Disposition: attachment; filename=f.pdf\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--b--\r\n", "JVBERi0xLjQK".repeat(8000)),
                    _ => format!("Content-Type: text/plain; charset=UTF-8\r\n\r\n{}\r\n", "A line of an ordinary message, about nothing in particular.\r\n".repeat(30)),
                }
            };
            for (f, folder) in folders.iter().enumerate() {
                for sub in ["tmp", "new", "cur"] {
                    std::fs::create_dir_all(root.join(&folder.local).join(sub)).unwrap();
                }
                for i in 0..per {
                    let n = f * per + i;
                    // "All Mail" holds the inbox's and Sent's ids again, and its own.
                    let id = if folder.role == Role::All && i < 600 { if i < 300 { i } else { per + i - 300 } } else { n };
                    let reply = if n % 3 == 0 && n > 0 { format!("In-Reply-To: <m{}@example.org>\r\n", n - 1) } else { String::new() };
                    let raw = format!("Authentication-Results: mx.example.org; dkim=pass header.d=example.org; dmarc=pass header.from=example.org\r\nMessage-ID: <m{id}@example.org>\r\nFrom: Sender {} <s{}@example.org>\r\nTo: me@example.org\r\nDate: Mon, {:02} Oct 2026 {:02}:{:02}:00 +0100\r\nSubject: Message {n} about the matter {}\r\n{reply}{}", n % 300, n % 300, 1 + n % 28, n % 24, n % 60, n % 50, body(n));
                    let flags = if i % 4 == 0 { "" } else { "S" };
                    std::fs::write(root.join(&folder.local).join("cur").join(format!("17700{n:05}.U7-{}.sioul{}2,{flags}", i + 1, maildir::INFO)), raw).unwrap();
                }
            }
            std::fs::write(root.join("made"), "").unwrap();
        }
        let size: u64 = folders.iter().flat_map(|f| std::fs::read_dir(root.join(&f.local).join("cur")).unwrap().filter_map(Result::ok)).map(|e| e.metadata().map_or(0, |m| m.len())).sum();
        println!("measure: {} messages over {} folders, {} MB", per * folders.len(), folders.len(), size / 1_000_000);
        let timed = |what: &str, run: &mut dyn FnMut() -> usize| {
            maildir::parses_reset();
            let at = std::time::Instant::now();
            let n = run();
            println!("measure: {what}: {:.0} ms, {} parses, {n} cards", at.elapsed().as_secs_f64() * 1000.0, maildir::parses());
        };
        let none = BTreeSet::new();
        let (inbox, all) = (&folders[0], &folders[3]);
        // Before: every refresh parses the folder whole (as at 4d81220).
        timed("before, a refresh of the inbox by conversation", &mut || parsed_cards(&account, &folders, inbox, &none, true).0.len());
        timed("before, a refresh of Gmail's archive", &mut || parsed_cards(&account, &folders, all, &none, false).0.len());
        timed("before, a refresh of a project folder", &mut || parsed_cards(&account, &folders, &folders[10], &none, false).0.len());
        // The first index of every folder: each message parsed once.
        let at = std::time::Instant::now();
        maildir::parses_reset();
        for f in &folders {
            sioul_core::mailcache::folder(&account.id, &root, &f.local);
        }
        let first = at.elapsed().as_secs_f64();
        println!("measure: the first index of every folder: {:.0} ms, {} parses, {:.0} ms per 1000 messages", first * 1000.0, maildir::parses(), first * 1000.0 * 1000.0 / (per * folders.len()) as f64);
        timed("now, a refresh of the inbox by conversation", &mut || folder_cards(&account, &folders, inbox, &none, true).0.len());
        timed("now, a refresh of Gmail's archive", &mut || folder_cards(&account, &folders, all, &none, false).0.len());
        timed("now, a refresh of a project folder", &mut || folder_cards(&account, &folders, &folders[10], &none, false).0.len());
        let roots = [sioul_core::mailindex::Root { account: account.id.clone(), path: root.clone(), folders: folders.clone() }];
        timed("now, the look at everything (MailIndex)", &mut || sioul_core::mailindex::MailIndex::build_ranked(&roots).len());
        let index: u64 = std::fs::read_dir(sioul_core::mailcache::account_dir(&account.id).unwrap()).unwrap().filter_map(Result::ok).map(|e| e.metadata().map_or(0, |m| m.len())).sum();
        println!("measure: the indexes hold {} KB", index / 1000);
        if std::env::var_os("SIOUL_MEASURE_MAILDIR").is_none() {
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// The mailbox (the unified mailbox's part 4) measured on a large
    /// stand-in: 20,000 invented messages over 20 folders of two addresses
    /// (10 each: the inbox, Sent, the archive, the junk, six of projects),
    /// sent over the last eight weeks, made under `SIOUL_MEASURE_MAILBOX`
    /// (else /var/tmp) and removed after. Said: the first index of every
    /// folder; the mailbox's page (two weeks, eight weeks, the Unread chip,
    /// a search), each made again warm, and its JSON; the first inbox's list
    /// as Mail shows a folder (`folder_cards`, `view::folder`).
    #[test]
    #[ignore]
    fn measure_the_mailbox_on_a_large_stand_in() {
        sioul_core::config::stand_ins_only();
        use sioul_core::folders::folder;
        let base = std::env::var_os("SIOUL_MEASURE_MAILBOX").map_or_else(|| PathBuf::from(format!("/var/tmp/sioul-measure-mailbox-{}", std::process::id())), PathBuf::from);
        let mut folders = vec![folder("INBOX", Some("/"), Some(Role::Inbox)), folder("Sent", Some("/"), Some(Role::Sent)), folder("Archive", Some("/"), Some(Role::Archive)), folder("Junk", Some("/"), Some(Role::Junk))];
        for n in 1..=6 {
            folders.push(folder(&format!("Project {n:02}"), Some("/"), None));
        }
        let ids = [format!("measure-a-{}", std::process::id()), format!("measure-b-{}", std::process::id())];
        let config: Config = toml::from_str(&ids.iter().enumerate().map(|(i, id)| format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"me{i}@example.org\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\n", base.join(id).display())).collect::<String>()).unwrap();
        let now = jiff::Timestamp::now().as_second();
        let per = 1000;
        if !base.join("made").exists() {
            for (a, account) in config.accounts.iter().enumerate() {
                let root = account.maildir_path();
                for (f, folder) in folders.iter().enumerate() {
                    for sub in ["tmp", "new", "cur"] {
                        std::fs::create_dir_all(root.join(&folder.local).join(sub)).unwrap();
                    }
                    for i in 0..per {
                        let n = (a * folders.len() + f) * per + i;
                        let sent = now - ((n as i64 * 241) % (56 * 86_400));
                        let date = jiff::Timestamp::from_second(sent).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
                        let (from, to) = if folder.role == Role::Sent { (format!("Me <me{a}@example.org>"), format!("s{}@example.org", n % 300)) } else { (format!("Sender {} <s{}@example.org>", n % 300, n % 300), format!("me{a}@example.org")) };
                        let list = if n % 5 == 0 { "List-Id: <news.example.org>\r\n" } else { "" };
                        let raw = format!("Authentication-Results: mx.example.org; dkim=pass header.d=example.org; dmarc=pass header.from=example.org\r\nMessage-ID: <m{n}@example.org>\r\nFrom: {from}\r\nTo: {to}\r\nDate: {date}\r\nSubject: Message {n} about the matter {}\r\n{list}Content-Type: text/plain; charset=UTF-8\r\n\r\n{}\r\n", n % 50, "A line of an ordinary message, about nothing in particular.\r\n".repeat(20));
                        let flags = if i % 4 == 0 { "" } else { "S" };
                        let path = root.join(&folder.local).join("cur").join(format!("{sent}.U7-{}.sioul{}2,{flags}", i + 1, maildir::INFO));
                        std::fs::write(&path, raw).unwrap();
                        std::fs::File::options().write(true).open(&path).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(sent as u64)).unwrap();
                    }
                }
            }
            std::fs::write(base.join("made"), "").unwrap();
        }
        println!("measure: {} messages over {} folders of {} addresses", per * folders.len() * ids.len(), folders.len() * ids.len(), ids.len());
        for id in &ids {
            if let Some(dir) = sioul_core::mailcache::account_dir(id) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        let addresses: Vec<sioul_core::mailbox::Address> = config.accounts.iter().enumerate().map(|(i, account)| sioul_core::mailbox::Address { account: account.clone(), folders: folders.clone(), trusted: vec!["mx.example.org".into()], tint: i as u8, resting: None }).collect();
        let mode = sioul_core::quiet::Mode { quiet: false, time: sioul_core::areas::Time::Work, week: sioul_core::areas::Week::default(), reason: sioul_core::quiet::Reason::Working, until: None, back: None, label: String::new(), here: sioul_core::areas::Here::default() };
        let zone = sioul_core::zone::current();
        let none = BTreeSet::new();
        let make = |ask: &sioul_core::mailbox::Ask| {
            let world = sioul_core::mailbox::World::load(&config, sioul_core::attention::Now::of(&mode));
            sioul_core::mailbox::page(&addresses, &world, ask, &none, tr(), now, &zone, sioul_core::mailbox::STEP_FILL)
        };
        use sioul_core::mailbox::{Ask, Chip};
        let shown = sioul_core::areafilter::Shown { work: true, admin: true, household: true, leisure: true, label: String::new(), own: false, device: String::new() };
        let page_texts = |page: &sioul_core::mailbox::Page| page_texts(page, &Ask::default(), &shown, &[], &[]);
        // The first index: the newest of each folder at once, then steps while the page shows.
        let at = std::time::Instant::now();
        let first = make(&Ask::default());
        println!("measure: the first page, no index yet: {:.0} ms, {} rows, still indexing: {}", at.elapsed().as_secs_f64() * 1000.0, first.rows.len(), first.indexing);
        let (at, mut steps) = (std::time::Instant::now(), 0);
        while make(&Ask::default()).indexing {
            steps += 1;
        }
        println!("measure: the rest of the first index: {steps} steps, {:.0} ms in all, {:.1} ms per step", at.elapsed().as_secs_f64() * 1000.0, at.elapsed().as_secs_f64() * 1000.0 / f64::from(steps.max(1)));
        let timed = |what: &str, ask: Ask| {
            let at = std::time::Instant::now();
            let page = make(&ask);
            let texts = page_texts(&page);
            let biggest = texts.iter().map(String::len).max().unwrap_or(0);
            let per_row = texts.iter().map(String::len).sum::<usize>() / page.rows.len().max(1);
            println!("measure: the mailbox, {what}: {:.1} ms, {} rows in {} pages, the biggest page {} KB, {} bytes a row", at.elapsed().as_secs_f64() * 1000.0, page.rows.len(), texts.len(), biggest / 1000, per_row);
            assert!(biggest <= 32 * 1024, "a page within 32 KB: {biggest}");
        };
        timed("two weeks, a page, kept", Ask::default());
        timed("two weeks, a page, kept again", Ask::default());
        timed("two weeks, three pages", Ask { rows: 3 * sioul_core::mailbox::PAGE, ..Ask::default() });
        timed("eight weeks", Ask { windows: 4, ..Ask::default() });
        timed("no horizon, a page", Ask { windows: 0, ..Ask::default() });
        timed("no horizon, five pages", Ask { windows: 0, rows: 5 * sioul_core::mailbox::PAGE, ..Ask::default() });
        timed("the Unread chip", Ask { chip: Chip::Unread, ..Ask::default() });
        timed("a search", Ask { query: "matter 7".into(), ..Ask::default() });
        // A sync's report: a new message in the first inbox, then the page made and its changed pages found.
        let mut held = page_texts(&make(&Ask::default()));
        let inbox = config.accounts[0].maildir_path().join("cur").join(format!("{now}.U7-99999.sioul{}2,", maildir::INFO));
        std::fs::write(&inbox, format!("Message-ID: <new@example.org>\r\nFrom: Ana <ana@example.org>\r\nTo: me0@example.org\r\nSubject: Just in\r\nDate: {}\r\n\r\nHello.\r\n", jiff::Timestamp::from_second(now).unwrap().strftime("%a, %d %b %Y %H:%M:%S +0000"))).unwrap();
        let at = std::time::Instant::now();
        let texts = page_texts(&make(&Ask::default()));
        let changed = changed_pages(&mut held, &texts);
        println!("measure: a sync's report to the page published (Rust's part): {:.1} ms, {} page(s) changed", at.elapsed().as_secs_f64() * 1000.0, changed.len());
        let _ = std::fs::remove_file(&inbox);
        let account = &config.accounts[0];
        let at = std::time::Instant::now();
        let (cards, sent) = folder_cards(account, &folders, &folders[0], &none, false);
        let shown = view::folder(account, &folders[0], cards, &[], &[], &sioul_core::words::Words::of(&config), view::FOLDER_PAGE, "", tr(), sent, &Default::default(), None, &|_| None);
        let text = json(&shown);
        println!("measure: Mail's first inbox, as a folder shows it: {:.0} ms, {} rows, {} KB of JSON", at.elapsed().as_secs_f64() * 1000.0, shown.items.len(), text.len() / 1000);
        if std::env::var_os("SIOUL_MEASURE_MAILBOX").is_none() {
            let _ = std::fs::remove_dir_all(&base);
        }
        for id in &ids {
            if let Some(dir) = sioul_core::mailcache::account_dir(id) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }

    /// A message is looked up by `mailfind`, and its servers asked, only by the
    /// window's one opener (openmail.rs, `Sioul::find_message`, off the
    /// window's thread: the unified mailbox's part 2), the command line and
    /// agents; never by the phone's background step, nor by what it runs (the
    /// new mail's notices, the reminders, the alarms, the home card), which
    /// never reach the opener. One place beside the opener looks a message up
    /// on the disk alone, never at a server: what an agent asked of a message
    /// (`agent_works`), from the thread that watches the files.
    #[test]
    fn only_the_window_s_opener_asks_the_servers_for_a_message() {
        // Its own search's `ask_servers` (mailsearch.rs) is no lookup by address: only mailfind's are named.
        let needles = [["mailfind::", "find"].concat(), ["mailfind::", "ask_servers"].concat(), ["find_or", "_ask"].concat()];
        let opener = ["openmail", "::"].concat();
        // The background step and what it runs, without the window.
        let background = ["steps.rs", "mailnote.rs", "eventalarms.rs", "alarms.rs", "remind.rs", "homecard.rs", "spam.rs", "filters.rs"];
        let mut sources = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
        let (mut read, mut calls) = (0, Vec::new());
        while let Some(dir) = sources.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    sources.push(path);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let name = path.file_name().unwrap().to_string_lossy().to_string();
                    read += 1;
                    if name != "openmail.rs" {
                        // The disk's lookup of an agent's ask (`agent_works`), the one there is: taken out, then nothing else is left.
                        let mut rest = text.clone();
                        if name == "mail.rs" {
                            let start = text.find("\nfn agent_works(").expect("what an agent asked of a message");
                            let end = start + text[start..].find("\n}\n").expect("its end");
                            let here = [needles[0].as_str(), "("].concat();
                            assert_eq!(text[start..end].matches(here.as_str()).count(), 1, "one lookup, on the disk");
                            rest = [&text[..start], &text[start..end].replacen(here.as_str(), "", 1), &text[end..]].concat();
                        }
                        for needle in &needles {
                            assert!(!rest.contains(needle.as_str()), "{} calls {needle}", path.display());
                        }
                    }
                    if text.contains(&opener) {
                        calls.push(name.clone());
                    }
                    if background.contains(&name.as_str()) {
                        assert!(!text.contains(&opener), "{name}, which the background step runs, reaches the opener");
                    }
                }
            }
        }
        assert!(read > 20, "{read} files read");
        calls.sort();
        assert_eq!(calls, ["backend.rs"], "the opener is the window's alone: called from its invokable");
        let backend = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        let invokable = backend.find("fn find_message(self: Pin<&mut Self>").expect("the window's invokable");
        let spawned = ["std::thread::spawn", "spawn_named("].iter().filter_map(|t| backend[invokable..].find(t)).min().expect("a thread of its own");
        let found = backend[invokable..].find(&[opener.as_str(), "find(&asked"].concat()).expect("the opener called");
        assert!(spawned < found, "the finding runs off the window's thread");
    }

    #[test]
    fn dropped_files_keep_their_names() {
        use crate::backend::local_path;
        assert_eq!(local_path("file:///home/me/Re%C3%A7u%20final.pdf"), PathBuf::from("/home/me/Reçu final.pdf"));
        assert_eq!(local_path("file:///tmp/100%"), PathBuf::from("/tmp/100%"));
    }

    /// What the mailbox does not show now, said with what brings it back:
    /// an address switched off in this list; never an area, resting as the
    /// hours say or left unticked (8 November 2026: the filter's button says
    /// it); never older mail (no horizon), and no line at the list's end.
    #[test]
    fn what_the_mailbox_hides_is_said_with_its_way_back() {
        use sioul_core::config::{Security, Config};
        use sioul_core::mailbox::{Ask, Chip, Filter, Page};
        let mut home = Account::imap("home", "noa@home.example.org", "imap.example.org", 993, Security::Tls, None);
        home.area = Some("leisure".into());
        let work = Account::imap("work", "noa@work.example.org", "imap.example.org", 993, Security::Tls, None);
        let config = Config { accounts: vec![work, home], ..Config::default() };
        let page = Page { rows: Vec::new(), resting: Vec::new(), addresses: Vec::new(), earlier: true, more: false, indexing: false, closed: 0, blocked: 0, sentence: String::new(), chip: Chip::All, account: String::new(), windows: 1 };
        let ask = Ask { filter: Some(Filter { areas: sioul_core::areas::Area::WORK, off: vec!["home".into()] }), ..Ask::default() };
        let shown = sioul_core::areafilter::Shown { work: true, admin: false, household: false, leisure: false, label: String::new(), own: false, device: String::new() };
        let parts = hidden_parts(&config, &ask);
        assert_eq!(parts.iter().map(|p| p.act.as_str()).collect::<Vec<_>>(), ["on:home"], "leisure's resting mail never said: {parts:?}");
        assert!(parts[0].text.contains("noa@home.example.org"), "the address by its name: {}", parts[0].text);
        let only_areas = Ask { filter: Some(Filter { areas: sioul_core::areas::Area::WORK, off: Vec::new() }), ..Ask::default() };
        assert!(hidden_parts(&config, &only_areas).is_empty(), "an area left out by the hours or by you: nothing said");
        let head: serde_json::Value = serde_json::from_str(&page_texts(&page, &ask, &shown, &parts, &[])[0]).unwrap();
        assert!(head.get("end").is_none() && head.get("earlier").is_none() && head.get("windows").is_none(), "no line at the list's end: {head}");
    }

    /// A message opened through a door on a phone not for work is read
    /// there only, whether its address says it is work's or says nothing
    /// (the fold reads that as work's too; review of phase 2, N4). On the
    /// computer for work, or on a phone nothing is said of, it is read as
    /// before; a personal address on the phone, as before too.
    #[test]
    fn an_address_nobody_classified_is_read_here_only_on_a_device_not_for_work() {
        use sioul_core::areas::{Area, Line, Lines, Time, Week};
        use sioul_core::quiet::{Mode, Reason};
        let week = Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        let at = |time: Time, lines: &Lines| Mode { quiet: time != Time::Work, time, week, reason: if time == Time::Work { Reason::Working } else { Reason::Evening }, until: None, back: None, label: String::new(), here: Default::default() }.on(lines);
        let (desk, phone) = (Line::for_area(Area::WORK), Line::for_area(Area::PERSONAL));
        let account = |area: Option<&str>| {
            let said = area.map(|area| format!("area = \"{area}\"\n")).unwrap_or_default();
            let config: Config = toml::from_str(&format!("[[account]]\nid = \"office\"\nkind = \"imap\"\naddress = \"ana@work.example\"\nhost = \"imap.example.org\"\n{said}")).unwrap();
            config.accounts[0].clone()
        };
        let (unsaid, work, home) = (account(None), account(Some("work")), account(Some("admin+leisure")));
        for time in [Time::Work, Time::Leisure] {
            let on_phone = at(time, &Lines::of(phone, &[desk]));
            assert!(read_here_only(&unsaid, &on_phone) && read_here_only(&work, &on_phone), "{time:?}: read on the phone only");
            assert!(!read_here_only(&home, &on_phone), "{time:?}");
            let on_desk = at(time, &Lines::of(desk, &[phone]));
            assert!(!read_here_only(&unsaid, &on_desk) && !read_here_only(&work, &on_desk), "{time:?}: the desk is for it");
            assert!(!read_here_only(&unsaid, &at(time, &Lines::default())), "{time:?}: nothing said, as before");
        }
    }

    /// Every Undo that puts files back goes to the Undo's own worker
    /// (`Shared::undo_writes`), one after the other; what only forgets a
    /// waiting act or gives a draft back stays in memory on the window's
    /// thread (the owner's rule of 15 December 2026).
    #[test]
    fn an_undo_that_puts_files_back_goes_to_its_worker() {
        let back = || Work::Back { back: Box::new(|_: &QtThread, _: &Arc<Shared>| String::new()) };
        assert!(puts_back(&back()));
        assert!(puts_back(&Work::Untrash { trashed: "t".into(), path: "p".into() }));
        assert!(puts_back(&Work::Rest { previous: Default::default(), after: Default::default() }));
        assert!(puts_back(&Work::Many(vec![Work::LeaveLists { keys: Vec::new() }, back()])));
        assert!(puts_back(&Work::Many(vec![Work::Remove { account: "a".into(), file: PathBuf::from("x.ics") }])), "a task and its blocks: the plan read again there");
        assert!(!puts_back(&Work::Discard { draft: "d".into() }));
        assert!(!puts_back(&Work::Send { draft: "d".into() }));
        assert!(!puts_back(&Work::Remove { account: "a".into(), file: PathBuf::from("x.ics") }));
        assert!(!puts_back(&Work::LeaveLists { keys: Vec::new() }));
        assert!(!puts_back(&Work::Many(vec![Work::LeaveLists { keys: Vec::new() }])));
        // The window's part of `undo`: memory only, the putting back queued.
        let code = include_str!("mail.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let undo = code.split("pub(crate) fn undo(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for io in ["load_config(", "Overrides::load(", "untrash(", "leave_brought_back(", "back(qt, shared)", "back_on_its_thread("] {
            assert!(!undo.contains(io), "{io} on the window's thread");
        }
        assert!(undo.find("if puts_back(&pending.work)").unwrap() < undo.find("shared.undo_writes.put(").unwrap());
        let put_back = code.split("\nfn put_back(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for io in ["untrash(", "Overrides::load(", "back(qt, shared)", "leave_brought_back("] {
            assert!(put_back.contains(io), "{io} on the Undo's worker");
        }
        // A contact's merge or cleaning undone goes to the same worker.
        let dup = include_str!("duplicates.rs").split("pub(crate) fn undo(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(dup.find("undo_writes.put(").unwrap() < dup.find("put_back(").unwrap(), "{dup}");
        // The worker: two Undos queued run in the order pressed, on a thread that is not this one.
        let shared = Arc::new(Shared::default());
        let (seen, ran) = std::sync::mpsc::channel();
        for n in 0..2 {
            let seen = seen.clone();
            shared.undo_writes.put("undo", Box::new(move || {
                let _ = seen.send((n, std::thread::current().id()));
            }));
        }
        assert!(shared.undo_writes.wait_idle(Duration::from_secs(30)));
        let order: Vec<(i32, std::thread::ThreadId)> = ran.try_iter().collect();
        assert_eq!(order.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [0, 1]);
        assert!(order.iter().all(|(_, by)| *by != std::thread::current().id()));
    }
}
