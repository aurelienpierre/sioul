// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! This device's sessions, as your other devices learn them through the
//! sharing folder (docs/database.md, "Devices"; `sioul_sync::devices`): its
//! start, its clean close, and between them `working`, up.
//!
//! - On a computer, a session is the window's life: up when Sioul starts,
//!   down as the last step of a clean close (the window closed, or the stop
//!   signal: cpp/signals.cpp quits Qt), after the final export (`share::closing`).
//! - On a phone, a session is the time on the screen: up when Sioul comes
//!   back, down when it goes to the background, after its export (Android may
//!   end a process in the background without a word, so it goes down then).
//! - A reminder handled while no session is open here (a dose's alarm,
//!   "Taken" pressed on its notification) is a session of its own: up, what
//!   it records, its export, down (`receiver`). Only when the last one ends,
//!   the window's or a receiver's, does it go down.
//! - Each exchange says what it read and wrote (`exported`), never touching
//!   the session: a phone's background service exporting in its own process
//!   never undoes the window's.
//!
//! - A computer also says whether a person is at it (`active`): input within
//!   ten minutes and its session unlocked, as its system says, or a press in
//!   Sioul's window or of do-not-disturb's switch, which counts at once. A
//!   phone's background steps slow down while nobody is at any computer
//!   (`others_in_use`); where the system says nothing of it, Sioul running
//!   counts, as before.
//!
//! A crash leaves it up: your other devices then say they cannot tell what
//! was marked here, until it starts again or you say it is off.

use sioul_sync::devices::{COMPUTER, Entry, PHONE};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};

/// The sessions open in this process: the window's, and receivers at work.
struct Sessions {
    window: bool,
    receivers: u32,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions { window: false, receivers: 0 });

/// When this process last recorded something of the doses (a mark, a record,
/// a reminder), and when its last export read the files (milliseconds, this
/// device's clock). A session goes down only once an export read the files
/// after the last of them: else an answer captured here may not have gone
/// out, and saying "closed" would make the others sure of what they lack.
static RECORDED: AtomicI64 = AtomicI64::new(0);
static EXPORTED: AtomicI64 = AtomicI64::new(0);

/// Something of the doses recorded here (`health::change`, `change_records`):
/// owed to the others until an export reads it.
pub(crate) fn recorded() {
    RECORDED.fetch_max(jiff::Timestamp::now().as_millisecond(), Ordering::SeqCst);
}

/// Whether everything recorded here went out with an export since.
fn all_out() -> bool {
    went_out(RECORDED.load(Ordering::SeqCst), EXPORTED.load(Ordering::SeqCst))
}

/// Whether what was recorded (`RECORDED`) went out with an export since
/// (`EXPORTED`): both 0 in a process just started, which knows nothing of an
/// earlier one's.
fn went_out(recorded: i64, exported: i64) -> bool {
    recorded < exported || recorded == 0
}

fn sessions() -> std::sync::MutexGuard<'static, Sessions> {
    SESSIONS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// This device's name, to say where: a computer's host name; a phone's
/// model (its host name is "localhost"), said "the phone" by the others.
pub(crate) fn name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        if cfg!(target_os = "android") {
            let model = std::process::Command::new("/system/bin/getprop").arg("ro.product.model").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            model.filter(|m| !m.is_empty()).unwrap_or_else(|| PHONE.to_string())
        } else {
            sioul_sync::lease::host_name()
        }
    })
    .clone()
}

/// A phone, or a computer: the system's word, "phone" on every Android, a
/// tablet's too. The doses read it (`health`); what follows the person reads
/// `devicekind::kind`, written beside it as the entry's `form`.
pub(crate) fn kind() -> &'static str {
    if cfg!(target_os = "android") { PHONE } else { COMPUTER }
}

/// This process's opening, its entry's `started`, once written into the
/// folder (Unix seconds); 0 while not (sharing off, the key not read, the
/// folder not writable). Until every phone said it read it, this computer
/// is never a dose's first reminder (`health::first_here`).
static PUBLISHED: AtomicI64 = AtomicI64::new(0);

/// This process's opening as written into the folder; 0 while it is not.
pub(crate) fn published_start() -> i64 {
    PUBLISHED.load(Ordering::SeqCst)
}

/// This device's entry changed by `change`, its identity set: written here,
/// and into the folder when sharing is on. Never fails loudly: the doses of
/// the others say what they cannot know when it is not written. Whether it
/// went into the folder.
fn write(hours: &crate::hours::Hours, change: impl FnOnce(&mut Entry)) -> bool {
    let Some((id, vault)) = crate::share::vault() else { return false };
    let path = sioul_sync::devices::own_path(&sioul_core::config::state_dir());
    // Its doses said known only while their part travels: held under a newer
    // format (`share::holds`), they are not, whatever this process recorded.
    let doses = doses_said(crate::share::shares("health"), crate::share::holds_doses());
    // A phone's notification access, as Android says it now: what it may hold of other apps.
    let notifications = crate::appnotes::access_here();
    // A phone's word on each computer's opening it read (none on a computer: `health::acknowledged_openings`).
    let acked = crate::health::acknowledged_openings();
    // Its own cells and the cells it acts on of each other device, read before the entry's lock.
    let cells = crate::dispatch::said_in_entry(hours);
    // The parts it shares, for the others to show (Settings ▸ Devices); none while it does not share.
    let parts = if vault.is_some() { crate::share::parts_shared() } else { Vec::new() };
    // A phone's own number as Android gives it, asked before the entry's lock (`calls::own_number`).
    let own_number = crate::calls::own_number();
    // Whether it holds clients' files (its files sealed, the part on), asked before the entry's lock.
    let client_files = crate::clientfiles::said_in_entry();
    // What a phone's apps send to the computers, as it applies it now, while it shares its messages.
    let apps = crate::phonemsgs::said_in_entry(&parts);
    // Whether what Sioul keeps here is sealed (a profile with its store, open or still waiting
    // for its keyring), for every device's card to say (Settings ▸ Devices).
    let sealed = !matches!(crate::files::profile_store(), Ok(None));
    // What does not work here, read before the entry's lock, once an hour at most (docs/issues.md, "The other devices").
    let now = jiff::Timestamp::now().as_second();
    let issues = sioul_sync::issues::due_in_entry(&sioul_sync::devices::own(&path), now).then(|| sioul_sync::issues::said(&sioul_sync::issues::here(&sioul_core::config::state_dir(), &crate::backend::load_config(), now)));
    let written = sioul_sync::devices::change(&path, vault.as_ref().map(|(folder, key)| (folder.as_path(), key)), |entry| {
        entry.id = id;
        entry.name = name();
        entry.kind = kind().into();
        // A phone, a tablet or a computer, for what follows the person: how the others name it.
        entry.form = crate::devicekind::kind().word().into();
        entry.sealed = Some(sealed);
        if let Some(issues) = issues {
            sioul_sync::issues::say_in_entry(entry, issues, now);
        }
        // The build that writes it (docs/database.md, "Devices"): which code each device runs.
        entry.version = sioul_core::build::VERSION.into();
        entry.commit = sioul_core::build::COMMIT.into();
        entry.format = sioul_sync::share::FORMAT;
        // The parts it reads in a later format (the settings' 3): written in it once every device says so.
        entry.part_formats = sioul_sync::share::part_formats();
        // How it keeps the sealed files no record points to any more: the others keep theirs two weeks once every device says so.
        entry.keeping = sioul_sync::blobs::KEEPING;
        // It has the store of your own time around meetings: it travels once every device says so.
        entry.own_time = sioul_sync::share::OWN_TIME_SHARED;
        // It shares Sioul's own lines of meetings with others: they travel once every device says so.
        entry.meeting_lines = sioul_sync::share::MEETING_LINES_SHARED;
        // It has the notices' store: their words travel once every device says so.
        entry.notices = sioul_sync::share::NOTICES_SHARED;
        // It keeps a leg that is a step's time: offered once every device says so (part 7).
        entry.legs = sioul_sync::share::LEGS_AS_STEPS;
        // It has the store of money movements: it travels once every device says so.
        entry.movements = sioul_sync::share::MOVEMENTS_SHARED;
        // It has the persons' store: it travels once every device says so.
        entry.persons = sioul_sync::share::PERSONS_SHARED;
        // It has the client profiles' store: it travels once every device says so.
        entry.clients = sioul_sync::share::CLIENTS_SHARED;
        // It knows clients' files, and holds them where its files are sealed and the part is on:
        // they travel once every device knows them, drafts and profiles move once every device holds them.
        entry.client_files = client_files;
        // It has the supplies' list and movements: they travel once every device says so.
        entry.supplies = sioul_sync::share::SUPPLIES_SHARED;
        // Where its lists are (docs/notes-folder.md, "What lives where"): it knows the new
        // places, or it moved; nothing moves anywhere until every device knows them.
        entry.storage = if sioul_core::storage::Storage::here().is_moved() { sioul_sync::devices::STORAGE_MOVED } else { sioul_sync::devices::STORAGE_KNOWS };
        // It has the store of your word on topics: it travels once every device says so.
        entry.topics = sioul_sync::share::TOPICS_SHARED;
        // It has your rules' list and their record of acts: they travel once every device says so.
        entry.rules = sioul_sync::share::RULES_SHARED;
        // It runs the rules' phase 7, where mail's filters are rules: they fold once every device says so.
        entry.wiring = u32::from(sioul_core::wiring::declare::PHASE);
        // It has the store of cards not one person: the pairs travel once every device says so.
        entry.apart = sioul_sync::share::APART_SHARED;
        // It has the store of tasks in the background: it travels once every device says so.
        entry.background = sioul_sync::share::BACKGROUND_SHARED;
        // It has the store of turns that ended: they travel once every device says so.
        entry.turns = sioul_sync::share::TURNS_MINUTES;
        // It reads the record of sleep: it travels once every device says so (`share::all_read`).
        entry.reads.insert(sioul_sync::share::SLEEP_READS.to_string(), sioul_sync::share::SLEEP_SHARED);
        // It reads the readings of the body's charge: they travel once every device says so.
        entry.reads.insert(sioul_sync::share::READINGS_READS.to_string(), sioul_sync::share::READINGS_SHARED);
        // It keeps your contacts' places in its state folder: they travel once every device says so.
        entry.reads.insert(sioul_sync::share::PLACES_READS.to_string(), sioul_sync::share::PLACES_SHARED);
        // It reads how long your own ways take: that travels once every device says so.
        entry.reads.insert(sioul_sync::share::TRAVEL_READS.to_string(), sioul_sync::share::TRAVEL_SHARED);
        // It reads where the person is now: that travels once every device says so.
        entry.reads.insert(sioul_sync::share::WHERE_READS.to_string(), sioul_sync::share::WHERE_SHARED);
        // It reads the gestures of the day: they travel once every device says so.
        entry.reads.insert(sioul_sync::share::GESTURES_READS.to_string(), sioul_sync::share::GESTURES_SHARED);
        // It reads the medicines' settings and the health supplies: they travel once every device says so.
        sioul_sync::share::medicines_read(&mut entry.reads);
        // It reads the bookmarks: they travel once every device says so.
        sioul_sync::share::bookmarks_read(&mut entry.reads);
        // It has the stores of the lists you left and the conflicts set aside: they travel once every device says so.
        entry.answers = sioul_sync::share::ANSWERS_SHARED;
        // It reads the others' notes sealed: theirs go without their plain fields once every device says so.
        entry.sealed_notes = sioul_sync::share::NOTES_SEALED;
        // It follows what you said each device is for, and says its own cells and the cells it
        // acts on of each other device (docs/areas.md, "Which device tells"): the keeper of the
        // notices reads them, never the settings this device may not share. No word of the doses'.
        entry.areas = sioul_sync::devices::AREAS;
        (entry.cells, entry.known) = cells.clone();
        // It keeps its own table whatever comes, and says whether it learns now
        // (`spam::learns_level`): the tables travel while any device does not.
        entry.learns = crate::spam::learns_level();
        // It reads a phone's own calls' table: the card of a phone that does not says so (M12).
        entry.calls_lines = sioul_sync::devices::CALLS_LINES;
        // It reads what a phone's apps send from the phone's line of the settings; a phone says what it applies.
        entry.messages_line = sioul_sync::devices::MESSAGES_LINE;
        (entry.apps, entry.sms_app, entry.asks_on_phone) = apps;
        // It knows the circle Your people: the card of a phone that does not shows no row of theirs (M8).
        entry.circle = sioul_sync::devices::CIRCLE;
        // It rings an alarm of yours on one device only, and says which it rings (`sioul_sync::ringer`).
        entry.ringer = sioul_sync::devices::RINGER;
        entry.doses = doses;
        if notifications.is_some() {
            entry.notifications = notifications;
        }
        entry.acked = acked;
        entry.parts = Some(parts);
        // A phone's own number, for the lists of calls on every device (`Entry::number`): an
        // answer that gives nothing changes nothing; SIMs that do not give one number, none.
        if let Some(number) = own_number {
            entry.number = number;
        }
        change(entry);
    });
    match written {
        Ok(entry) if vault.is_some() => {
            // Its opening, as the folder now says it: up since then, or down.
            PUBLISHED.store(if entry.working { entry.started } else { 0 }, Ordering::SeqCst);
            true
        }
        Ok(_) => false,
        Err(e) => {
            eprintln!("sioul: devices: {e}");
            false
        }
    }
}

/// What this device's entry tells the others of the tables, written again
/// when it changed (`spam::learns_level`): a training made a table here, the
/// guard stopped one, "Train here" turned, a table came from elsewhere.
pub(crate) fn learns_now(hours: &crate::hours::Hours) {
    let path = sioul_sync::devices::own_path(&sioul_core::config::state_dir());
    if sioul_sync::devices::own(&path).learns != crate::spam::learns_level() {
        let _ = write(hours, |_| {});
    }
}

/// This device's lists moved (`sioul_core::storage`): its entry says so now (`Entry::storage`).
pub(crate) fn storage_now(hours: &crate::hours::Hours) {
    let _ = write(hours, |_| {});
}

/// This device's kind changed (Settings ▸ This device): its entry says so
/// now, for the others to name it (`Entry::form`).
pub(crate) fn form_changed(hours: &crate::hours::Hours) {
    let _ = write(hours, |_| {});
}

/// What this device shares may have changed (a part switched, the notes
/// folder said carried by a sync app, the notes folder moved): its entry
/// says it now, for the others to show it (`Entry::parts`), when it differs
/// from what the entry last said; nothing written otherwise. Every exchange
/// says it too (`write`), whatever path changed it.
/// What this device says of its cells, or of the cells it acts on of the
/// others, may have changed (a line said in Settings ▸ Devices, the settings
/// brought by the sharing, the hours, another device's entry learned): its
/// entry says it now when it differs from what it last said; nothing
/// written otherwise. Every exchange says it too (`write`).
pub(crate) fn cells_now(hours: &crate::hours::Hours) {
    let Some((_, Some(_))) = crate::share::vault() else { return };
    let said = sioul_sync::devices::own(&sioul_sync::devices::own_path(&sioul_core::config::state_dir()));
    // A phone says as soon what it applies of its apps' messages, said for it elsewhere.
    let apps = crate::phonemsgs::said_in_entry(&crate::share::parts_shared());
    if (said.apps, said.sms_app, said.asks_on_phone) != apps || (said.cells, said.known) != crate::dispatch::said_in_entry(hours) {
        let _ = write(hours, |_| {});
    }
}

/// What this device's entry says of its parts (`parts_now`'s comment below).
pub(crate) fn parts_now(hours: &crate::hours::Hours) {
    let Some((_, Some(_))) = crate::share::vault() else { return };
    let said = sioul_sync::devices::own(&sioul_sync::devices::own_path(&sioul_core::config::state_dir())).parts;
    if said.as_deref() != Some(crate::share::parts_shared().as_slice()) {
        let _ = write(hours, |_| {});
    }
}

/// This device, for the table of your devices (`health::device_table`).
pub(crate) struct Here {
    /// Its id in the sharing; "" while it has none.
    pub(crate) id: String,
    /// Its own entry as kept here, named and said as it is now.
    pub(crate) own: Entry,
    /// Sharing is on here: a folder set, its key held.
    pub(crate) sharing: bool,
    /// The parts it shares now; none while it does not share.
    pub(crate) parts: Vec<String>,
}

/// `Here`, read now: this device's entry as it last wrote it
/// (`share/device.toml`), with its name, its kind and its form as they are
/// at this moment, whatever was last written.
pub(crate) fn here() -> Here {
    let (id, vault) = crate::share::vault().unwrap_or_default();
    let mut own = sioul_sync::devices::own(&sioul_sync::devices::own_path(&sioul_core::config::state_dir()));
    own.id = id.clone();
    own.name = name();
    own.kind = kind().into();
    own.form = crate::devicekind::kind().word().into();
    let sharing = vault.is_some();
    let parts = if sharing { crate::share::parts_shared() } else { Vec::new() };
    Here { id, own, sharing, parts }
}

/// The window opened, or a phone's Sioul back on the screen: up. Found up
/// already (the last session ended without closing: a crash), what it left
/// is owed an export before the next close.
pub(crate) fn window_opened(hours: &crate::hours::Hours) {
    let mut open = sessions();
    open.window = true;
    raise_opened(hours);
}

/// Up, said; a session found up already owes an export. A computer says
/// too whether someone is at it (`active_here`).
fn raise(hours: &crate::hours::Hours) {
    raise_with(hours, false);
}

/// Up as Sioul's window comes on the screen: the day said among the days
/// of use too (`Entry::days`), which choose the device that rings your
/// alarms (`sioul_sync::ringer`).
fn raise_opened(hours: &crate::hours::Hours) {
    raise_with(hours, true);
}

fn raise_with(hours: &crate::hours::Hours, opened: bool) {
    let active = active_here();
    let today = sioul_core::zone::now().date();
    // Not written into the folder: no opening of this process said there yet.
    if !write(hours, |entry| {
        if entry.working {
            recorded();
        }
        entry.start(now());
        entry.active = active;
        if opened {
            entry.days = sioul_sync::ringer::with_day(&entry.days, today);
        }
    }) {
        PUBLISHED.store(0, Ordering::SeqCst);
    }
}

/// The alarms this device rings as the one chosen (`sioul_sync::ringer::claims`),
/// said in its entry when they changed, for your other devices to show them
/// silently: nothing written while sharing is off or they are the same.
pub(crate) fn claim_rings(hours: &crate::hours::Hours, rings: Vec<i64>) {
    let Some((_, Some(_))) = crate::share::vault() else { return };
    let said = sioul_sync::devices::own(&sioul_sync::devices::own_path(&sioul_core::config::state_dir()));
    if said.rings != rings {
        let _ = write(hours, |entry| entry.rings = rings);
    }
}

/// This computer came back after a gap in its own running (asleep, the
/// machine frozen): a new opening, as a start, so that every phone's word on
/// it is asked anew before it is a dose's first (`health::tick`; the seventh
/// review's C1).
pub(crate) fn resumed(hours: &crate::hours::Hours) {
    raise(hours);
}

/// When a press was last made in Sioul on this computer: in its window, or
/// of do-not-disturb's switch (Unix seconds; 0, none in this process).
static PRESSED: AtomicI64 = AtomicI64::new(0);

/// A press in Sioul's window (cpp/application.cpp), or of do-not-disturb's
/// switch (`everywhere::press`), on this computer: a person is at it, whatever
/// its system says of input, for ten minutes, and whatever the session's
/// last reading said of its lock when the press is newer than it
/// (`sioul_sync::power::present_since`). Kept for the next export, at the
/// minute's cadence: never an exchange of its own, which would tell the
/// server when someone came back to this computer (review of battery part C, G2).
pub(crate) fn pressed() {
    PRESSED.fetch_max(now(), Ordering::SeqCst);
}

/// A press in Sioul's window, from its event filter (cpp/application.cpp),
/// a few seconds apart at most: `pressed`.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_window_pressed() {
    let _ = std::panic::catch_unwind(pressed);
}

/// Whether a person is at this device now, for its entry (`Entry::active`):
/// on a phone, unsaid (in use only while Sioul is on its screen); on a
/// computer, as `active_of` reads the session's last reading and the last
/// press in Sioul. The system is read on a thread of its own every thirty
/// seconds (`watch_system`): an exchange, a start or a close only read the
/// value kept, and never wait on the system's bus (a bus that never answers
/// once held the exchanges for good: review of battery part C, F3 and G1).
/// No reading yet, or one two minutes old: unsaid (Sioul running counts), a
/// recent press aside.
fn active_here() -> Option<bool> {
    if cfg!(target_os = "android") {
        return None;
    }
    watch_system();
    active_of(false, sioul_sync::power::kept_session(), PRESSED.load(Ordering::SeqCst), now())
}

/// Whether someone is at this device now, for its notices
/// (docs/notifications.md): as its entry says (`active_here`), unknown
/// counting as someone, as Sioul running always did.
pub(crate) fn someone_here() -> bool {
    active_here().unwrap_or(true)
}

/// Whether someone is surely at this computer now (`active_here`: input
/// lately with its session unlocked, or a press in Sioul): its pulls of the
/// others' news stay at a minute (`remote::Pace::here`). Unknown, or a phone: no.
pub(crate) fn someone_surely_here() -> bool {
    active_here() == Some(true)
}

/// The system's reading thread started and asked for readings
/// (`sioul_sync::power::watch`): this computer's session, its power supply,
/// its connection's cost, read on connections of its own and kept; the one
/// way this program has them read. In this crate's tests, on a stand-in bus
/// of their own that never answers (`tests::stand_in_bus`): never the
/// session or the system of whoever runs them.
pub(crate) fn watch_system() {
    #[cfg(not(test))]
    sioul_sync::power::each_reading(where_here);
    #[cfg(test)]
    tests::stand_in_bus();
    sioul_sync::power::watch();
}

/// When `where_here` last looked, Unix seconds.
#[cfg_attr(test, allow(dead_code))]
static LOOKED: AtomicI64 = AtomicI64::new(0);

/// After each reading of the system, on its thread: where the person is, by this computer's
/// wireless network (`sioul_core::whereabouts::look`), once a minute at most, while someone is
/// surely at it. The network's name is asked only once a place has one, compared, and dropped.
#[cfg_attr(test, allow(dead_code))]
fn where_here(session: sioul_sync::power::Session, network: &mut dyn FnMut() -> Option<String>) {
    let now = now();
    let here = active_of(false, Some((session, std::time::Duration::ZERO)), PRESSED.load(Ordering::SeqCst), now);
    if here != Some(true) || (0..60).contains(&(now - LOOKED.load(Ordering::SeqCst))) {
        return;
    }
    LOOKED.store(now, Ordering::SeqCst);
    // Places that cannot be read now say nothing: what was seen stays as it was.
    let Ok(persons) = sioul_core::persons::Persons::read(&sioul_core::persons::Persons::default_path()) else { return };
    let book = sioul_core::whereabouts::Book::of(&persons.me);
    if sioul_core::whereabouts::look(&sioul_core::whereabouts::File::default_path(), &book, &sioul_core::everywhere::own_id(), network, None, now).is_err() {
        eprintln!("sioul: where this computer is could not be written");
    }
}

/// Every fact of this computer's (`sioul_sync::power::read`, through
/// `watch_system`): may wait for a fresh reading ten seconds at most, so only
/// on a thread of its own (the spam filter's training by itself), never in
/// an exchange (`share::metered` reads what is kept). A phone's from Android
/// itself (`spam::phone_power`, StepService's "learn-power").
pub(crate) fn power_now() -> sioul_sync::power::Power {
    #[cfg(target_os = "android")]
    {
        crate::spam::phone_power()
    }
    #[cfg(not(target_os = "android"))]
    {
        watch_system();
        sioul_sync::power::read()
    }
}

/// `active_here`, from what was read: a phone; the session's last reading
/// and how long ago it was made (none: none fresh); when Sioul was last
/// pressed here (Unix seconds, 0 never); now.
fn active_of(phone: bool, reading: Option<(sioul_sync::power::Session, std::time::Duration)>, pressed: i64, now: i64) -> Option<bool> {
    if phone {
        return None;
    }
    let ago = (pressed > 0).then(|| std::time::Duration::from_secs(now.saturating_sub(pressed).max(0) as u64));
    sioul_sync::power::present_since(reading, ago)
}

/// Down, said, the last step of a session, once all it recorded went out;
/// else it stays up, and the others say what they cannot know until the
/// next session's export.
fn lower(hours: &crate::hours::Hours) -> bool {
    if !may_lower(all_out(), crate::share::holds_doses()) {
        eprintln!("sioul: devices: what was recorded here has not gone out; this device stays up");
        return false;
    }
    write(hours, |entry| entry.close(now()));
    true
}

/// Whether this device's entry may say it shares its doses: it shares the
/// health part, and that part is not held here under a newer format (its
/// answers then wait unsent, and the others must not count them as known).
fn doses_said(shares: bool, held: bool) -> bool {
    shares && !held
}

/// Whether a session may go down (closed: everything it captured went out):
/// all it recorded went out, and the doses' part is not held here, which
/// this process's own counts cannot tell after a restart.
fn may_lower(all_out: bool, held: bool) -> bool {
    all_out && !held
}

/// The window's session ended, its final export done (`share::closing`):
/// down, unless a receiver is still at work, or `ended` says it is not over
/// after all (a phone's Sioul brought back meanwhile).
pub(crate) fn window_closed(hours: &crate::hours::Hours, ended: impl Fn() -> bool) {
    let mut open = sessions();
    if !ended() {
        return;
    }
    open.window = false;
    if open.receivers == 0 {
        lower(hours);
    }
}

/// `work` (what a reminder records, then its export) as a session of its own
/// when none is open here: up first, so that a process ended in its midst
/// leaves the others in doubt rather than sure; down after, then the sync app
/// asked to carry it (`share::nudge_carriers`): the lowered entry goes up,
/// not the raised one.
pub(crate) fn receiver<T>(hours: &crate::hours::Hours, work: impl FnOnce() -> T) -> T {
    {
        let mut open = sessions();
        if !open.window && open.receivers == 0 {
            raise(hours);
        }
        open.receivers += 1;
    }
    let out = work();
    let lowered = {
        let mut open = sessions();
        open.receivers = open.receivers.saturating_sub(1);
        !open.window && open.receivers == 0 && lower(hours)
    };
    if lowered {
        crate::share::nudge_carriers();
    }
    out
}

/// Whether a reminder's own session is at work in this process (no window open):
/// the sync app is then asked once it is down, not by each exchange inside it.
pub(crate) fn in_receiver() -> bool {
    let open = sessions();
    !open.window && open.receivers > 0
}

/// An exchange done: what it read and wrote, said; the session as it is.
/// The first export of a session is carried at once (a phone's sync app
/// asked to look): the others see this device in use with fresh news, not
/// with what it last shared before it was put away.
pub(crate) fn exported(hours: &crate::hours::Hours, outcome: &sioul_sync::share::Outcome) {
    if outcome.looked <= 0 {
        return;
    }
    EXPORTED.fetch_max(outcome.looked, Ordering::SeqCst);
    // A computer says whether someone is at it now (sealed in its entry, written at
    // the same cadence either way): while you sleep, a phone steps slower when nobody is.
    let active = active_here();
    let first = std::sync::atomic::AtomicBool::new(false);
    write(hours, |entry| {
        first.store(entry.working && entry.exported < entry.started, std::sync::atomic::Ordering::Relaxed);
        entry.exported(outcome.looked, outcome.wrote, now());
        entry.active = active;
    });
    if first.load(std::sync::atomic::Ordering::Relaxed) && !in_receiver() {
        crate::share::nudge_carriers();
    }
}

/// This device replaces another (a phone that will never share again: dead,
/// lost), as you said when it joined (`join::replace`): written into its
/// entry, sealed, for every device to read (`Entry::replaces`), what that
/// one last said with it. Whether it went into the folder.
pub(crate) fn replace(hours: &crate::hours::Hours, replaced: sioul_sync::devices::Replaced) -> bool {
    write(hours, |entry| {
        entry.replaces.retain(|r| r.id != replaced.id);
        entry.replaces.push(replaced);
    })
}

/// Sharing stopped here: down, and said to count no more.
pub(crate) fn left(hours: &crate::hours::Hours) {
    write(hours, |entry| {
        entry.close(now());
        entry.left = true;
    });
}

/// This device's id and every device's entry, as the folder and the last
/// pull's copy hold them (`sioul_sync::devices::all`); none while sharing is off.
pub(crate) fn entries() -> Option<(String, Vec<Entry>)> {
    let Some((id, Some((folder, key)))) = crate::share::vault() else { return None };
    Some((id, sioul_sync::devices::all(&folder, &key).0))
}

/// Whether another device says it is in use, with an export dated lately
/// (`FRESH` and `SKEW`), and, while you sleep (`asleep`), a computer only with
/// someone at it (`sioul_sync::devices::others_in_use`): for the rhythm of a
/// phone's background service only; the doses' knowing is `health::know`'s.
pub(crate) fn others_in_use(asleep: bool) -> bool {
    entries().is_some_and(|(id, entries)| sioul_sync::devices::others_in_use(&entries, &id, now(), asleep))
}

/// Whether a person is at one of their computers now, as this phone reads
/// the devices' entries (`sioul_sync::devices::computer_in_use`: one saying
/// someone is at it; one that cannot say is not counted): the meals, the
/// night's notice and the end of work come there then, and this phone says
/// nothing, asking again a few minutes on while each may still come
/// (docs/notifications.md, "The device you are at tells"); sharing off,
/// none, and this phone tells them. Read by a phone's alarms
/// (`reviews::decide_work`, `health::decide_night`, `health::decide_need`).
pub(crate) fn computer_in_use() -> bool {
    entries().is_some_and(|(id, entries)| sioul_sync::devices::computer_in_use(&entries, &id, now()))
}

/// A device's kind ("phone", "computer") and name, from its entry in the
/// folder; none when it has none (an older Sioul, or not arrived yet).
pub(crate) fn kind_and_name(id: &str) -> Option<(String, String)> {
    let (_, Some((folder, key))) = crate::share::vault()? else { return None };
    sioul_sync::devices::all(&folder, &key).0.into_iter().find(|e| e.id == id).map(|e| (e.kind, e.name))
}

/// What a device is for what follows the person ("phone", "tablet",
/// "computer"), from its entry in the folder (`Entry::form_or_kind`); none
/// when it has none.
pub(crate) fn form_of(id: &str) -> Option<String> {
    let (_, Some((folder, key))) = crate::share::vault()? else { return None };
    sioul_sync::devices::all(&folder, &key).0.into_iter().find(|e| e.id == id).map(|e| e.form_or_kind().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A process started anew (an app restart; on Android, the background
    /// process killed and started again) knows nothing of what an earlier one
    /// recorded: its counts say all went out. While the doses' part is held
    /// under a newer format (`share::holds`, read from the disk), its entry
    /// still says its doses are not known, and its session never goes down as
    /// if they were: the others doubt, never take a dose as not taken
    /// (docs/health.md, "A newer Sioul's doses").
    #[test]
    fn a_held_doses_part_claims_no_knowledge_after_a_restart() {
        // The statics as a new process has them: nothing recorded, nothing exported.
        let (recorded, exported) = (0, 0);
        assert!(went_out(recorded, exported), "a new process: all went out, by its own counts");
        assert!(!may_lower(went_out(recorded, exported), true), "held: never down as if all went out");
        assert!(!doses_said(true, true), "held: its doses said not shared");
        assert!(may_lower(went_out(recorded, exported), false) && doses_said(true, false), "not held: as before");
        assert!(!may_lower(went_out(5, 3), false), "an answer recorded and not exported keeps it up, as before");
    }

    /// A press in Sioul (its window, do-not-disturb's switch) makes this
    /// computer active at once, whatever its system says of input, for ten
    /// minutes; its session locked, nobody; its system saying nothing,
    /// unsaid (Sioul running counts, as before); a phone says nothing of it.
    #[test]
    fn a_press_makes_this_computer_active_at_once() {
        use sioul_sync::power::Session;
        use std::time::Duration;
        let now = 1_800_000_000;
        // The session as read on its own thread, ten seconds ago.
        let read = |session: Session| Some((session, Duration::from_secs(10)));
        let idle = Session { since_input: Some(Duration::from_secs(2 * 3600)), locked: false, disputed: false };
        assert_eq!(active_of(false, read(idle), 0, now), Some(false), "two hours without input: nobody");
        assert_eq!(active_of(false, read(idle), now - 2, now), Some(true), "a press two seconds ago: someone, at once");
        assert_eq!(active_of(false, read(idle), now - 600, now), Some(false), "ten minutes on: the system's word again");
        assert_eq!(active_of(false, read(Session { since_input: Some(Duration::from_secs(30)), ..idle }), 0, now), Some(true));
        // Locked when read: nobody; a press made since the reading wins over its lock (review of
        // battery part C, F4: someone unlocked the computer to make it).
        let locked = Session { locked: true, ..idle };
        assert_eq!(active_of(false, read(locked), now - 60, now), Some(false), "pressed before the reading that says locked");
        assert_eq!(active_of(false, read(locked), now - 2, now), Some(true), "pressed after it: someone");
        // No reading kept (none yet, or it stopped coming): unsaid, Sioul running counts; a recent press still says someone.
        assert_eq!(active_of(false, None, 0, now), None, "nothing read: unsaid");
        assert_eq!(active_of(false, None, now - 30, now), Some(true));
        assert_eq!(active_of(false, read(Session::default()), 0, now), None, "the system says nothing: unsaid");
        assert_eq!(active_of(true, read(idle), now, now), None, "a phone says nothing of it");
        // `pressed` keeps the time, nothing else: no exchange of its own, which
        // would tell the server when someone came back (review of battery part C, G2).
        pressed();
        assert!(super::now() - PRESSED.load(Ordering::SeqCst) < 5);
        let source = |path: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
        let devices = source("src/devices.rs");
        let press = devices.split("pub(crate) fn pressed() {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert_eq!(press.trim(), "PRESSED.fetch_max(now(), Ordering::SeqCst);", "a press asks no exchange");
        assert!(!source("src/share.rs").contains("fn exchange_soon"), "nothing left to ask one");
        // Do-not-disturb's switch and the window's presses both say it (read from the sources).
        let everywhere = source("src/everywhere.rs");
        let press_via = everywhere.split("fn press_via(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(press_via.contains("crate::devices::pressed();"), "a press of the switch counts at once");
        let application = source("cpp/application.cpp");
        assert!(application.contains("installEventFilter(new Presses(application))") && application.contains("sioul_window_pressed();"), "a press in the window counts at once");
    }

    /// A bus for this crate's tests that takes connections and never answers
    /// (a Linux abstract socket of their own, its listener holding each
    /// connection, nothing written to disk): the system's reading thread,
    /// started on it for both buses (`watch_system`), is held in its first
    /// connection, as by a wedged bus, and never reads the session or the
    /// system of whoever runs the tests. Elsewhere, no bus at all (Windows and
    /// macOS read no D-Bus).
    pub(super) fn stand_in_bus() {
        static MADE: std::sync::Once = std::sync::Once::new();
        MADE.call_once(|| {
            let address = silent_bus();
            sioul_sync::power::watch_on(address.clone(), address);
        });
    }

    /// `stand_in_bus`'s socket: its D-Bus address, none where there is none.
    fn silent_bus() -> Option<String> {
        #[cfg(target_os = "linux")]
        {
            use std::os::linux::net::SocketAddrExt;
            let name = format!("sioul-app-tests-{}", std::process::id());
            let address = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).ok()?;
            let listener = std::os::unix::net::UnixListener::bind_addr(&address).ok()?;
            std::thread::spawn(move || {
                let mut held = Vec::new();
                for stream in listener.incoming().flatten() {
                    held.push(stream);
                }
            });
            Some(format!("unix:abstract={name}"))
        }
        #[cfg(not(target_os = "linux"))]
        None
    }

    /// An exchange, a start or a close never wait on the system's bus: this
    /// computer's activity is read from the value the system's own thread
    /// keeps, at once, whatever the bus does (review of battery part C, F3
    /// and G1: a bus that never answered once held the exchanges for good).
    /// Here that thread is held for good by a stand-in bus that never answers
    /// (`stand_in_bus`), as by a wedged one, and the activity comes at once,
    /// unsaid; never read from the real session or system of whoever runs it.
    /// Linux only: the stand-in is a bus (`stand_in_bus`); Windows and macOS read
    /// their own power state, which no stand-in holds.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_activity_is_read_without_waiting_on_the_bus() {
        let _ = active_here();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let start = std::time::Instant::now();
        for _ in 0..100 {
            let _ = active_here();
        }
        assert!(start.elapsed() < std::time::Duration::from_millis(200), "{:?}", start.elapsed());
        assert!(sioul_sync::power::kept_session().is_none(), "the stand-in never answers: nothing read");
        let source = |path: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
        let devices = source("src/devices.rs");
        let body = devices.split("fn active_here() -> Option<bool> {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(body.contains("watch_system();") && body.contains("kept_session()"), "the kept reading, never one of its own");
        let watch = devices.split("pub(crate) fn watch_system() {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(watch.contains("#[cfg(test)]\n    tests::stand_in_bus();\n    sioul_sync::power::watch();"), "tests start it on their stand-in first");
        // The system read through `watch_system` alone, and an exchange reads what is kept.
        for file in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("devices.rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for direct in ["power::read(", "power::supply(", "power::watch(", "power::watch_on("] {
                    assert!(!text.contains(direct), "{}: {direct} (through devices::watch_system)", path.display());
                }
            }
        }
        let share = source("src/share.rs");
        let metered = share.split("fn metered() -> bool {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(metered.contains("kept_power()") && metered.contains("watch_system()"), "the cost of the connection as kept");
    }
}
