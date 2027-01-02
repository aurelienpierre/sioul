// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul-app`: Sioul's window. The Porch, budgets and accounts, over the same
//! core as the command line; the window only lays out what the core decided.
//! A library: the desktop program (main.rs) runs it, and so does Android's
//! (android/main.cpp, docs/android.md).
//!
//! The window is made of QML pages, in `crates/sioul-app/qml/` (each one is
//! described in the QML reference:
//! <https://sioul.aurelienpierre.com/dev/qml.html>), and of this crate's
//! Rust. CXX-Qt joins the two: [`backend`] declares the
//! QML type `Sioul`, whose properties the pages read and whose functions they
//! call, and [`desktop`] a second one, `Desktop`, for the
//! desktop's icons and title bar.
//! What the pages show comes from [sioul-core](../sioul_core/index.html), as
//! JSON with every sentence already in your language; what comes from servers
//! is fetched with [sioul-sync](../sioul_sync/index.html) on other threads,
//! so that the window never waits.
//!
//! Every module here is private: only the window uses them. This reference
//! shows them all.
//!
//! # Where to start reading
//!
//! - [`run`]: the window, from the program's start to its end.
//! - [`backend`]: the object `Sioul`. In its bridge, the
//!   module `qobject`, each `#[qproperty]` is a value the pages read, and are
//!   told about when it changes; each `#[qinvokable]` is a function a page
//!   calls, its name in camelCase in QML (`text_with` is
//!   `sioul.textWith(…)`). `SioulRust` holds what the object keeps.
//! - [`work`] (tasks, notes, links, focus),
//!   [`mail`] and [`pim`] (contacts and
//!   calendars): the same pattern, one area at a time. Most functions there
//!   return JSON for a page, or run their work off the window's thread and
//!   hand the result back to it.
//!
//! Names such as docs/android.md are the design notes in the repository's
//! `docs/` folder. The website shows them too, under the same name:
//! <https://sioul.aurelienpierre.com/dev/android.html>.
//!
//! # Modules, by theme
//!
//! ## The window's objects
//!
//! - [`backend`]: the object behind the window, `Sioul`, and the work it runs off the window's thread.
//! - [`desktop`]: the desktop's icon theme, and where the desktop puts a window's buttons.
//! - [`hours`]: what now is for (work, admin, leisure, a meal, sleep), as the pages and notifications ask it.
//! - [`colour`]: the sites in the screen's own colours, and calmer colours (on computers).
//!
//! ## Mail
//!
//! - [`mail`]: the mail client: folders and their messages, what you do to them, drafts and sending.
//! - [`mailsearch`]: searching the mail by conditions, here and on the servers.
//! - [`gmail`]: Google's mail, signed in on Google's page.
//! - [`crypto`]: OpenPGP: protected messages opened for the reader, drafts signed or encrypted, your keys.
//! - [`securitykey`]: your security key: signing at Send, opening on request, its PIN held a while, its setup.
//! - [`senders`]: who someone is to you: where they stand, and why.
//! - [`mailnote`]: new mail told as a notification, at the times it may come.
//! - [`letters`]: paper letters: scans read in the background, each a card in the Porch.
//! - [`outside`]: writing from other applications: shared files and text, `mailto:` links.
//! - [`sites`]: sites kept in Sioul: the list, their notifications, logins filled from Bitwarden.
//! - [`spam`]: Sioul's own spam filter in the mail settings, and on a computer "Train now" (docs/spam-filter.md).
//! - [`topics`]: mail's topics: a message's topic, several at once, a sender's rule, each with Undo; Mail ▸ ⚙ ▸ Topics and, on a computer, the groups Sioul noticed (docs/topics.md).
//!
//! ## Tasks, projects and time
//!
//! - [`work`]: tasks, notes, links and focus.
//! - [`blocks`]: time blocks: a task pinned to a time, as an event in a calendar.
//! - [`capacity`]: what a day holds, as the window uses it.
//! - [`projects`]: projects, time, and a project's invoices.
//! - [`invoices`]: Money ▸ Invoices: the list, the editor, issuing, Paid…, credit notes and deposits, Write the mail, Settings ▸ Invoices, client profiles, Declared.
//! - [`github`]: GitHub's notification mail, tied to its issue's task (the issues come through the GitHub extension).
//! - [`reviews`]: the two rituals: closing the work day, and closing the day before sleep.
//! - [`remind`]: reminders before dates, each a quiet notification.
//! - [`timenote`]: the time running, in the system's notifications.
//!
//! ## Contacts and calendars
//!
//! - [`pim`]: contacts and calendars.
//! - [`calendarfile`]: a calendar file (`.ics`) opened in Sioul, recorded into the agenda.
//! - [`duplicates`]: duplicates in the contacts, found and cleaned when you ask.
//! - [`map`]: contacts on a map.
//!
//! ## Money and papers
//!
//! - [`bank`]: the money watch: bank accounts, where each movement went, what passed and what did not.
//! - [`ledger`]: the Budgets page's Movements and From mail tabs and the declaration: the ledger by its filters, each act with Undo, every money mail and what became of it, the receipts register.
//! - [`contracts`]: contracts and subscriptions.
//! - [`papers`]: the papers wallet.
//! - [`pdfforms`]: PDF forms filled in the window, and a signature drawn or taken from a scan.
//!
//! ## Pauses, do-not-disturb and health
//!
//! - [`pauses`]: the two pauses, Free time and Pause.
//! - [`dnd`]: the system's do-not-disturb, during the pauses and Sioul's own, where the system lets an app set it.
//! - [`everywhere`]: do-not-disturb on every device, as this device applies it.
//! - [`health`]: the Health page, its settings, and the minute that reminds a dose.
//!
//! ## Your devices
//!
//! - [`share`]: sharing with your other devices: set up, one exchange a minute, versions put back.
//! - [`join`]: a device joining the others through your Nextcloud's own sign-in, a phone in another's place.
//! - [`devices`]: this device's sessions, as your other devices learn them.
//!
//! ## On a phone
//!
//! - [`alarms`]: doses reminded by Android's alarm clock while Sioul is away.
//! - [`eventalarms`]: reminders before events, by Android's alarm clock.
//! - [`wake`]: the alarm at waking.
//! - [`steps`]: the phone in the background: a service that keeps your devices in step.
//! - [`homecard`]: the card on the phone's home screen.
//! - [`calls`]: calls screened on a phone.
//! - [`attachments`]: mail attachments opened in the app you choose and saved where you choose, without an antivirus to call.
//! - [`appnotes`]: other apps' notifications on a phone: now, or how long they wait.
//! - [`reaches`]: Settings ▸ What reaches you in words, and a person's sheet.
//! - [`access`]: what Android withholds from Sioul on a phone, said where you look.
//! - [`agents`]: what an AI agent changed, said in the status line with Undo.
//! - [`crash`]: the crash log, and the last stop's report named on the Porch, on every system.
//! - [`appointments`]: a task made an appointment and an appointment a task, from the agenda.

// The links above name this crate's modules, all private: they are documented
// (`cargo doc --document-private-items`), so the links resolve.
#![allow(rustdoc::private_intra_doc_links)]

/// Every line on the error output cleared of what could be the person's (`sioul_core::logline`).
macro_rules! eprintln {
    () => { sioul_core::logline::said(::std::format_args!("")) };
    ($($words:tt)*) => { sioul_core::logline::said(::std::format_args!($($words)*)) };
}

/// Every file call goes through the sealed store's door through paths (docs/store.md, "Paths").
pub(crate) use sioul_core::sealed::files;
// What Android withholds from Sioul on a phone, said in the join's result and on the Porch (docs/android.md).
mod access;
mod storegate;
mod addressbooks;
mod agenda;
mod agents;
mod asked;
mod alarms;
mod appnotes;
mod appointments;
// Mail attachments on a phone: opened in the app you choose, saved where you choose (docs/client.md, "Antivirus").
// texts: what a computer attaches, made fit for a multimedia message (pictures with Qt: cpp/pictures.cpp).
#[cfg(not(target_os = "android"))]
mod attach;
mod arrivals;
mod attachments;
mod backend;
mod bank;
mod batch;
mod blocks;
mod books;
mod boxesread;
mod busytime;
mod calendarfile;
mod calls;
mod capacity;
mod changes;
mod children;
mod chosen;
// A client on the one side card: its record, its writes where it lives, its Delete (card-unity step 13c).
mod clientcard;
// The Clients page: what it reads and does (docs/clients.md, "The view").
mod clientsview;
mod contactcard;
// Clients' files once the store is open: the move, clients erased elsewhere (docs/clients.md).
mod clientfiles;
// colour: the sites in the screen's own colours, and calmer colours (docs/colour.md); computers only.
#[cfg(not(target_os = "android"))]
mod colour;
mod contactbatch;
mod contactexport;
mod contactimport;
mod contracts;
// The crash log: begun at the start, the last stop named on the Porch (docs/crash-log.md).
mod crash;
mod crypto;
mod dated;
mod daypage;
mod desktop;
mod devicekind;
mod devices;
mod dispatch;
mod dnd;
mod door;
// A file a site offers: asked where, then placed (docs/sites.md, "Downloads").
mod downloads;
mod eventalarms;
mod eventplace;
mod eventwrites;
mod duplicates;
// Do-not-disturb on every device, and the phone in the background (docs/do-not-disturb.md).
mod everywhere;
mod extensions;
// The people's pictures beside their mail (docs/client.md, "Pictures").
mod faces;
mod filters;
mod github;
// Google's mail signed in on Google's page (docs/google.md, "Mail").
mod gmail;
#[allow(dead_code, clippy::needless_borrows_for_generic_args)]
mod health;
// The record of sleep in the window: what statements said, the view, a line's card (docs/health.md).
mod sleepnoted;
mod foryou;
mod homecard;
mod listcard;
mod invoices;
mod issues;
mod hours;
mod nowkept;
// A device joining the others through your Nextcloud's sign-in (docs/database.md).
mod join;
mod kept;
mod languages;
// The last view this device showed, shown with the next start's first frame until the fresh views replace it.
mod lastview;
mod mail;
mod medicine_returns;
mod mailsearch;
mod mailnote;
mod mirrors;
mod openmail;
mod organized;
mod outbox;
#[cfg(target_os = "android")]
mod nfc;
mod notesview;
mod notices;
mod offices;
// « Chercher un lieu » on the map, and the card a pick makes (places design §4).
mod placesearch;
mod publichours;
mod ledger;
mod leave;
mod letters;
mod writing;
mod handover;
mod writtenkit;
mod livesound;
mod manual;
mod map;
// Microsoft's mail signed in on Microsoft's page (docs/microsoft.md).
mod outlook;
mod outside;
mod papers;
mod pdfforms;
// A person of the household, and you, on the one side card: their record, each field written alone, their Delete (card-unity step 13d).
mod personcard;
mod persons;
mod payments;
// What the person waits for at the start, measured: the first page's views and the jobs' runs (`sioul-perf` lines).
mod perf;
mod pauses;
mod phonecard;
mod phonemsgs;
mod phonestore;
mod storesettings;
// texts: SMS phase (b).
mod texts;
// The one side card's reads and writes for every type moved to it (side cards, step 2).
mod things;
mod thingsearch;
// Shared availability: « Temps libre commun » in the Day and the Week.
mod rotations;
mod together;
mod wiring;
mod pim;
// The Porch's triages kept for the next start: its first making triages only what changed.
mod porchcopy;
// Notes, papers and letters as plain files on your server (docs/database.md, "Plain files on your server").
mod plainsync;
mod projects;
// Settings ▸ What reaches you, in words, and a person's sheet (docs/attention.md).
mod reaches;
// « Refresh everything »: every source of every server asked at once, until all have answered.
mod refresh;
// What did not reach its server, item by item: its log and each line's card (docs/client.md).
mod refused;
mod remind;
mod replies;
mod reviews;
// Routes that make a task of each message they take (docs/notes-folder.md, "Routes that make tasks").
mod routetasks;
mod securitykey;
mod sendercard;
mod senders;
mod series;
mod servers;
mod share;
mod signatures;
// A site's login filled from Bitwarden on a phone, through the window's vault (docs/android.md, "Sites").
mod sitefill;
mod sites;
// A site opened inside Sioul on Android, in a screen of its own around the system's web view (docs/android.md, "Sites").
mod siteview;
mod sorting;
mod spam;
mod stars;
// stagewatch: a step that lasts said in the log (sioul_core::stages).
mod stagewatch;
mod storage;
mod steps;
mod subscriptions;
mod bookmarks;
#[allow(clippy::manual_is_multiple_of, clippy::double_ended_iterator_last)]
mod supplies;
// tell: the window's notices, one call about one thing (docs/notifications.md).
mod tell;
mod timenote;
// The needs' card on a phone, and its presses without the window (health in the plan H5).
mod neednote;
mod topics;
mod wake;
mod ways;
mod work;
mod taskhead;
mod taskwrites;
// settingswriter: the settings written by one thread of their own, in order (io-threads #5).
mod draftswriter;
mod settingswriter;
// viewstate: how pages are left, written off the window's thread (docs/store.md, "Threads").
mod viewdisplays;
mod viewstate;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

// SAFETY: declared as the C++ files of cpp/ (and, for a phone, android/main.cpp) define them: extern "C", the same types.
unsafe extern "C" {
    /// Qt Quick drawn as Qt WebEngine (the Sites page) needs; before the application is
    /// made (cpp/webengine.cpp). Android has no Qt WebEngine: its Sites page opens sites in the browser.
    #[cfg(not(target_os = "android"))]
    fn sioul_start_web_engine();
    /// On a computer, Sioul's application, a widgets application (cpp/application.cpp):
    /// the system tray's menu is made of widgets on Plasma. `values` holds `count` C
    /// strings, the program's arguments, which it copies; made with `new`.
    #[cfg(not(target_os = "android"))]
    fn sioul_new_application(count: i32, values: *const *const std::ffi::c_char) -> *mut std::ffi::c_void;
    /// On Windows, the error output and Qt's messages written to `path`, a
    /// UTF-16 file name ending with a zero (cpp/windowslog.cpp); null: Qt's
    /// messages written to the error output as it is; true when done.
    #[cfg(windows)]
    fn sioul_log_to_file(path: *const u16) -> bool;
    /// On Windows, the file behind `handle` begun with UTF-8's byte order
    /// mark when it is a file on a disk with nothing in it yet, at its start
    /// (cpp/windowslog.cpp); true when marked.
    #[cfg(windows)]
    fn sioul_begin_utf8(handle: *mut std::ffi::c_void) -> bool;
    /// Sioul's own icon on its windows (cpp/appicon.cpp); once the application is made.
    #[cfg(not(target_os = "android"))]
    fn sioul_set_window_icon();
    /// The activation token a second Sioul handed on, for the next window
    /// brought forward on Wayland (cpp/application.cpp; `outside::activate_with_token`).
    /// `token` is a C string, copied.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn sioul_set_activation_token(token: *const std::ffi::c_char);
    /// SIGTERM, SIGINT and SIGHUP end Sioul as its window's close does
    /// (cpp/signals.cpp); once the application is made.
    #[cfg(not(target_os = "android"))]
    fn sioul_quit_on_signals();
    /// Sioul has quit: the sites' pages closed as a browser closes its tabs,
    /// before Qt WebEngine shuts down (cpp/webengine.cpp). `engine` is the
    /// QQmlApplicationEngine.
    #[cfg(not(target_os = "android"))]
    fn sioul_close_sites(engine: *mut std::ffi::c_void);
    /// On a phone, what the window draws with given back while Sioul is away
    /// (android/main.cpp); once the window is made.
    #[cfg(target_os = "android")]
    fn sioul_android_lean_window();
    /// Sioul's symbols font, and the system's fonts and image formats read on
    /// a thread of their own (cpp/warmup.cpp); once the application is made.
    fn sioul_warm_up();
    /// One of the fonts Sioul carries added to those the window may draw in:
    /// `family` as its files name it, `files` one per line, in the window's
    /// resources (cpp/warmup.cpp). `again` false at the start, before the
    /// warm-up; true when the setting changes, off the window's thread.
    fn sioul_add_face(family: *const std::ffi::c_char, files: *const std::ffi::c_char, again: bool) -> bool;
    /// Emoji in black and white (the bundled Noto Emoji among the fonts asked
    /// for what the text's font lacks) or in the system's colour font
    /// (cpp/warmup.cpp); those fonts then written into `families`, one per
    /// line, their length returned. On the window's thread.
    fn sioul_emoji_font(mono: bool, families: *mut std::ffi::c_char, size: i32) -> i32;
    /// For the fonts' test: a text drawn black on white, the strongest
    /// saturation of its pixels (cpp/warmup.cpp).
    fn sioul_text_saturation(text: *const std::ffi::c_char) -> i32;
    /// For the fonts' test: the same text drawn, how many of its pixels are not white.
    fn sioul_text_ink(text: *const std::ffi::c_char) -> i32;
    /// A variable set under Qt's own lock, where Qt reads it on every system (`qputenv`, cpp/warmup.cpp).
    fn sioul_setenv(name: *const std::ffi::c_char, value: *const std::ffi::c_char);
    /// A variable taken out of the environment under Qt's own lock (`qunsetenv`, cpp/warmup.cpp).
    #[cfg(not(target_os = "android"))]
    fn sioul_unsetenv(name: *const std::ffi::c_char);
    /// Whether the window's C++ was compiled with its text read as UTF-8
    /// (cpp/sourcetext.cpp): qmlcachegen's C++, which carries the QML's
    /// strings, is compiled beside it with the same options.
    fn sioul_source_text_kept() -> bool;
    /// Sioul's overrides of the Basic style (cpp/style.cpp): Sioul's own
    /// Button, TextField and TextArea (qml/style/) wherever the engine would load
    /// the Basic style's. `engine` is the QQmlApplicationEngine; before its first load.
    fn sioul_style_overrides(engine: *mut std::ffi::c_void);
    /// CXX-Qt's registration of the window's QML module, resources and types
    /// (cxx-qt-build); runs once however often it is called.
    fn cxx_qt_init_crate_sioul_app() -> bool;
    /// `PdfWriter::write` without QML (cpp/pdfwriter.cpp): `html` written as a
    /// PDF into `path`, both C strings; 0 when it was.
    fn sioul_pdf_write(html: *const std::ffi::c_char, path: *const std::ffi::c_char) -> i32;
    /// `length` bytes of UTF-8 at `text` put on the system's clipboard
    /// (cpp/clipboard.cpp), on the window's thread; whether it holds them then.
    pub(crate) fn sioul_copy_text(text: *const std::ffi::c_char, length: usize) -> bool;
    /// The clipboard's HTML given to `take`, once, as UTF-8 that lives through
    /// that call (cpp/clipboard.cpp), on the window's thread; `take` is not
    /// called when there is none, or more than `longest` characters.
    fn sioul_clipboard_html(longest: usize, take: TakeBytes, into: *mut std::ffi::c_void);
    /// The same for the clipboard's picture, as a PNG or the file's own
    /// bytes, when it holds one and no words.
    fn sioul_clipboard_picture(take: TakeBytes, into: *mut std::ffi::c_void);
}

/// What the clipboard's readers call with what they found: `length` bytes at `bytes`, alive through the call.
type TakeBytes = extern "C" fn(into: *mut std::ffi::c_void, bytes: *const std::ffi::c_char, length: usize);

/// What a clipboard's reader (`read`) gives, copied.
fn taken_from(read: impl FnOnce(TakeBytes, *mut std::ffi::c_void)) -> Option<Vec<u8>> {
    extern "C" fn take(into: *mut std::ffi::c_void, bytes: *const std::ffi::c_char, length: usize) {
        if bytes.is_null() || length == 0 {
            return;
        }
        // SAFETY: `into` is the `Option<Vec<u8>>` below, alive through the call; `length` bytes at `bytes` live through it too.
        unsafe { *into.cast::<Option<Vec<u8>>>() = Some(std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec()) };
    }
    let mut found: Option<Vec<u8>> = None;
    read(take, std::ptr::from_mut(&mut found).cast());
    found
}

/// The HTML another application put on the clipboard, if any (on the window's
/// thread); none past what `frommarkup` reads.
pub(crate) fn clipboard_html() -> Option<String> {
    // SAFETY: cpp/clipboard.cpp calls `take` at most once, before it returns, with the pointer given here.
    let bytes = taken_from(|take, into| unsafe { sioul_clipboard_html(sioul_core::frommarkup::LONGEST, take, into) })?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The picture on the clipboard, when it holds one and no words (on the window's thread).
pub(crate) fn clipboard_picture() -> Option<Vec<u8>> {
    // SAFETY: as `clipboard_html`.
    taken_from(|take, into| unsafe { sioul_clipboard_picture(take, into) })
}

/// When Sioul started, for `timing`.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// How long since Sioul started (`STARTED`); nothing before it is set.
pub(crate) fn since_start() -> std::time::Duration {
    STARTED.get().map_or(std::time::Duration::ZERO, std::time::Instant::elapsed)
}

/// How long the start has taken so far, written to stderr (logcat on Android)
/// on Android and when SIOUL_TIMING is set: what to make faster, measured.
pub(crate) fn timing(what: &str) {
    if timed() {
        let ms = STARTED.get().map_or(0, |start| start.elapsed().as_millis());
        eprintln!("Sioul: {what} after {ms} ms");
    }
}

/// A thread that lives long (a watcher, a worker waiting for its next job),
/// named so that the system's list of a process's threads (`top -H`,
/// `/proc/<pid>/task/*/comm`, which keeps 15 bytes of a name) says whose it
/// is: an unnamed thread shows as the program's name, and at rest 18 of 76
/// did (docs/research/idle-cpu-2026-12-08.md). As `std::thread::spawn`, it
/// panics when the system refuses a thread. Every thread of the window is
/// started so, or through `sioul_core::thread_names` (whose test refuses a
/// thread without a name).
pub(crate) fn spawn_named<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    sioul_core::thread_names::spawn_named(name, work)
}

/// The window's log file on Windows: `%LOCALAPPDATA%\state\sioul\log\sioul.log`.
#[cfg(windows)]
const LOG_NAME: &str = "sioul.log";

/// Past this size, the log is kept as `sioul.old.log` at the next start and a new one begun.
#[cfg(windows)]
const LOG_MOST: u64 = 1024 * 1024;

/// On Windows, what Sioul writes on its error output (each program's own
/// lines: what it could not do, the times of its start with SIOUL_TIMING,
/// locks waited for, never a message's text, a password or a key) and Qt's
/// messages (the graphics backend chosen at the start among them) go to a
/// plain text file in the state folder's `log` (kept in clear by rule,
/// `files::stays_plain`, so that it can be read after a hang without Sioul):
/// Sioul is a window program there, and what it said went nowhere (issue
/// #4, 8 December 2026). Started from a terminal that keeps its error output
/// (`2> file`), it stays there. Two files at most: past a megabyte, the last
/// one is kept as `sioul.old.log`.
#[cfg(windows)]
fn windows_log() {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    if !std::io::stderr().as_raw_handle().is_null() {
        // Started with its error output kept (`2> file`, PowerShell's
        // `-RedirectStandardError`): it stays there, and Qt's messages go there
        // too, QML's `qml:` lines among them (never web pages' `js:`); Qt sent them to the
        // debugger's channel alone, a window program having no console (issue
        // #5: none reached the file). A file begun for it is marked as UTF-8,
        // as the log is (cpp/windowslog.cpp, `sioul_begin_utf8`).
        // SAFETY: null asks for no file; before any thread writes.
        unsafe { sioul_log_to_file(std::ptr::null()) };
        return;
    }
    // In clear by rule (`log/`): the door leaves it the system's file.
    let folder = sioul_core::config::state_dir().join("log");
    if crate::files::create_dir_all(&folder).is_err() {
        return;
    }
    let path = folder.join(LOG_NAME);
    if crate::files::metadata(&path).is_ok_and(|m| m.len() > LOG_MOST) {
        let _ = crate::files::rename(&path, folder.join("sioul.old.log"));
    }
    let _ = begin_log(&path);
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: a zero-terminated UTF-16 name alive for the call, which only reads it; before any thread writes.
    if unsafe { sioul_log_to_file(wide.as_ptr()) } {
        std::eprintln!("Sioul {} started at {} (process {})", sioul_core::build::DESCRIBED, jiff::Timestamp::now(), std::process::id());
    }
}

/// The log file begun with UTF-8's byte order mark when it is new or empty:
/// Windows' own tools (Notepad, PowerShell 5's `Get-Content`) then read its
/// lines as UTF-8, where they took them for Windows-1252 and showed a folder
/// named "Messages envoyés" as "Messages envoyÃ©s" (issue #5). A file that
/// holds lines already is left as it is.
#[cfg(any(windows, test))]
fn begin_log(path: &std::path::Path) -> std::io::Result<()> {
    if crate::files::metadata(path).is_ok_and(|m| !m.is_empty()) {
        return Ok(());
    }
    crate::files::write(path, "\u{feff}")
}

/// Whether the start is timed: always on Android, else with SIOUL_TIMING.
pub(crate) fn timed() -> bool {
    cfg!(target_os = "android") || std::env::var_os("SIOUL_TIMING").is_some()
}

/// Freed memory given back to the system as it is freed (glibc, Linux). By
/// default glibc raises its thresholds after a large block is freed: blocks
/// as large come from its heaps from then on, and each thread's heap keeps
/// up to twice that free for itself. Sioul's threads read files of several
/// megabytes, and Chromium's run in this process: the window held some 15 MB
/// free and unreturned with every page opened, 18 MB more with sites. Fixed
/// thresholds (a block of a quarter of a megabyte or more mapped on its own,
/// at most an eighth kept free at a heap's end) cost a system call or two for
/// each such block, which Sioul makes a few times a minute.
fn steady_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: glibc's mallopt, as malloc.h declares it.
        unsafe extern "C" {
            fn mallopt(param: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
        }
        // glibc's malloc.h.
        const M_TRIM_THRESHOLD: std::ffi::c_int = -1;
        const M_MMAP_THRESHOLD: std::ffi::c_int = -3;
        // SAFETY: glibc's own settings, made before Sioul's threads start; nothing of Rust's is touched.
        unsafe {
            mallopt(M_MMAP_THRESHOLD, 256 * 1024);
            mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        }
    }
}

/// How long ago the process started (Linux, Android): what came before
/// [`run`], the libraries loaded above all, for `timing`.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn process_age() -> Option<std::time::Duration> {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanoseconds: i64,
    }
    // SAFETY: the C library's clock_gettime, as time.h declares it; `Timespec` is its struct timespec where Sioul runs (64-bit Linux and Android: two 64-bit fields).
    unsafe extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    // CLOCK_BOOTTIME: since the system started, its sleep included, as /proc counts.
    const BOOT_TIME: i32 = 7;
    let stat = crate::files::read_to_string("/proc/self/stat").ok()?;
    // The fields after the program's name, which ends at the last ")": the
    // 22nd, when the process started, in hundredths of a second since boot.
    let started: f64 = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()?;
    let mut now = Timespec { seconds: 0, nanoseconds: 0 };
    // SAFETY: `now` is a timespec, which clock_gettime fills.
    if unsafe { clock_gettime(BOOT_TIME, &mut now) } != 0 {
        return None;
    }
    let uptime = now.seconds as f64 + now.nanoseconds as f64 / 1e9;
    Some(std::time::Duration::from_secs_f64((uptime - started / 100.0).max(0.0)))
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn process_age() -> Option<std::time::Duration> {
    None
}

/// How many files the move left in clear where they are at this start (usize::MAX: it stopped), said once by the window.
pub(crate) static LEFT_PLAIN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many plain files written beside what Sioul keeps (an older Sioul,
/// another program, a backup put back by hand) were set aside at this start,
/// never read as current (said once by the window, with `ASIDE_FOLDER`).
pub(crate) static SET_ASIDE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Where they were set aside (`data/set-aside/<day>`).
pub(crate) static ASIDE_FOLDER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Why what Sioul keeps here could not be sealed at this start (the keyring
/// refused the store's new key), said once on this device by the window
/// (`store-not-sealed`); empty when nothing failed.
pub(crate) static NOT_SEALED: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The `qml-from-folder` feature (cpp/style.cpp), its mark kept in the binary for the shipping check to find.
#[cfg(feature = "qml-from-folder")]
fn qml_from_folder() -> bool {
    !std::hint::black_box("SIOUL_TEST_BUILD_QML_FROM_FOLDER: this build reads its pages from a folder").is_empty()
}

/// The screen before the window, as a process of its own (`sioul-app
/// --store-gate [--first]`): its window until the store is open (0) or it is
/// closed before (1). Two top-level windows one after the other in one
/// application left the second undrawn on some platforms (the sandbox's).
#[cfg(not(target_os = "android"))]
fn run_gate() -> i32 {
    // Its standard output is the window's pipe for the word it hands at its end (the key, never on the disk).
    storegate::keep_hand_over();
    // SAFETY: CXX-Qt's own initializer, which does its work once (std::call_once).
    unsafe { cxx_qt_init_crate_sioul_app() };
    sioul_core::config::make_private_dirs();
    let first = std::env::args().any(|a| a == "--first");
    storegate::set(match sioul_sync::storekey::begin("window") {
        sioul_sync::storekey::Begin::Move { made } => sioul_sync::storekey::Begin::Move { made: made || first },
        other => other,
    });
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        // SAFETY: no other thread reads the environment yet.
        unsafe { std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic") };
    }
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    // SAFETY: the engine exists and outlives the call.
    unsafe { sioul_style_overrides(engine.as_mut_ptr().cast()) };
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/aurelienpierre/sioul/qml/StoreGateWindow.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    drop(engine);
    storegate::leave_word();
    if storegate::opened() { 0 } else { 1 }
}

/// The screen before the window run as a process of its own, waited for:
/// whether the store is open in this process now, with the key the screen
/// handed on its pipe (none when the window may not open: the screen closed
/// before, or the key not had).
#[cfg(not(target_os = "android"))]
fn gate(made: bool) -> bool {
    let mut gate = std::process::Command::new(std::env::current_exe().unwrap_or_else(|_| "sioul-app".into()));
    gate.arg("--store-gate");
    if made {
        gate.arg("--first");
    }
    // The screen's word (the store's key among it) comes back on a pipe of this
    // process's own, whose end the screen gets as its descriptor 3: never its
    // standard output, which a terminal or a log may show (third check).
    #[cfg(target_os = "linux")]
    let pipe = {
        let mut fds = [-1i32; 2];
        // SAFETY: a new pipe, both ends this process's, closed on exec in any program it starts.
        (unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } == 0).then_some(fds)
    };
    #[cfg(target_os = "linux")]
    if let Some([_, write]) = pipe {
        use std::os::unix::process::CommandExt;
        gate.env(storegate::HAND_OVER_VAR, "3");
        // SAFETY: between fork and exec, only dup2 and fcntl, which are async-signal-safe.
        unsafe {
            gate.pre_exec(move || {
                if write == 3 {
                    if libc::fcntl(3, libc::F_SETFD, 0) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                } else if libc::dup2(write, 3) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    let mut child = match gate.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Sioul: the screen before the window could not start: {e}");
            return false;
        }
    };
    #[allow(unused_mut)]
    let mut word = zeroize::Zeroizing::new(Vec::new());
    #[cfg(target_os = "linux")]
    if let Some([read, write]) = pipe {
        // SAFETY: this process's own descriptors: its writing end goes, so that the end of the screen ends the reading.
        unsafe { libc::close(write) };
        let mut buffer = [0u8; 512];
        loop {
            // SAFETY: `read` is this process's own descriptor; the buffer is alive for the call.
            let n = unsafe { libc::read(read, buffer.as_mut_ptr().cast(), buffer.len()) };
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            if n <= 0 {
                break;
            }
            word.extend_from_slice(&buffer[..n as usize]);
        }
        zeroize::Zeroize::zeroize(&mut buffer);
        // SAFETY: as above.
        unsafe { libc::close(read) };
    }
    match child.wait() {
        Ok(status) if status.success() => {}
        _ => return false,
    }
    let folders = sioul_core::sealed::Folders::of_profile();
    let handed = storegate::told_from_gate(&String::from_utf8_lossy(&word));
    let opened = match handed {
        Some(key) => sioul_sync::storekey::opened_with(&folders, &key, "window").map(|_| ()),
        // No key handed (an older screen, a profile left in clear): what the keyring gives.
        None => match sioul_sync::storekey::begin("window") {
            sioul_sync::storekey::Begin::NeedsKey(e) => Err(e),
            _ => Ok(()),
        },
    };
    match opened {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Sioul: what Sioul keeps here is still not open: {e}");
            false
        }
    }
}

/// The AppImage's hand-over (Linux): `sioul-app remind …` is `sioul remind
/// …`, the program beside this one, with the same arguments, and `sioul-app
/// mcp` is `sioul mcp`, the agents' door (`agents::connection`). linuxdeploy's
/// AppRun starts `sioul-app` alone, and the session's entry for the
/// reminders' watcher names the AppImage itself
/// (`reminders::watcher_place`), never the program inside its mount, gone
/// once it ends. From the arguments given (`args`, the program's own name
/// left out) and where this program is (`exe`): what runs in its place, and
/// with which arguments; None for the window.
#[doc(hidden)]
pub fn remind_handover(exe: &std::path::Path, args: &[std::ffi::OsString]) -> Option<(std::path::PathBuf, Vec<std::ffi::OsString>)> {
    if !matches!(args.first().and_then(|a| a.to_str()), Some("remind" | "mcp")) {
        return None;
    }
    Some((exe.parent()?.join(format!("sioul{}", std::env::consts::EXE_SUFFIX)), args.to_vec()))
}

/// The window, until it is closed; returns what the program returns.
pub fn run() -> i32 {
    // The store's counts (SIOUL_STORE_COUNTS, docs/store.md, "Bench"), the variable read here
    // once: given to the window's thread and, as the zone's keeper (below), to every thread
    // started from it (`thread_names::spawn_named`).
    sioul_core::sealed::Counts::install(sioul_core::sealed::Counts::of_environment());
    #[cfg(not(target_os = "android"))]
    if std::env::args().any(|a| a == "--store-gate") {
        return run_gate();
    }
    // What the hours keep, for what this function asks of them itself (an
    // older window handed files, the read ahead, the close): the window's own
    // threads use the window's (`Shared::hours`).
    let hours = crate::hours::Hours::default();
    // Before anything else: no crate logs above "info", a security key's PIN never (securitykey.rs).
    sioul_sync::securitykey::cap_logging();
    // Nor a core file of a crash, which would hold them (SIOUL_CORE_DUMP=1 to debug one).
    if let Err(e) = sioul_core::coredump::no_core_file() {
        eprintln!("Sioul: a crash may leave a core file: {e}");
    }
    steady_heap();
    STARTED.get_or_init(std::time::Instant::now);
    // The time zone's keeper, given to the window's thread and to every thread
    // started from it (`sioul_core::zone`, docs/architecture.md, "Threads and
    // I/O"): they read the zone it shows and no file. It follows once what
    // Sioul keeps is open (below); until its first look, each thread reads the
    // zone itself.
    let zone = sioul_core::zone::Zone::new();
    sioul_core::zone::install(Some(zone.clone()));
    if let Some(age) = process_age().filter(|_| timed()) {
        eprintln!("Sioul: the process started {} ms before Sioul did", age.as_millis());
    }
    // Done as the program starts already; asked for by name too, so that a
    // linker reading each library once (GNU gold and ld) keeps it with the
    // window, which is a library.
    // SAFETY: CXX-Qt's own initializer, which does its work once (std::call_once).
    unsafe { cxx_qt_init_crate_sioul_app() };
    // Mail, keys, drafts and caches are kept in folders that are yours alone.
    sioul_core::config::make_private_dirs();
    // On Windows, what Sioul says of its own working goes to a log file (no terminal there).
    #[cfg(windows)]
    windows_log();
    // A phone's notes folder written down once, at its first start: its own storage,
    // never derived again; a blank phone's lists kept private (docs/notes-folder.md, "On a phone").
    if let Some(phone) = sioul_core::config::Phone::here()
        && let Err(e) = sioul_core::config::settle_phone_notes(&backend::config_path(), &sioul_core::config::state_dir(), &phone)
    {
        eprintln!("Sioul: the notes folder could not be written down: {e}");
    }
    // What Sioul keeps on this device, sealed (docs/store.md), opened before
    // any other file is read: at once when the keyring gives its key; else,
    // and for the move of a profile's plain files, by the screen shown before
    // the window (storegate.rs), once the application exists. A sealed profile
    // whose key is not had never starts as an empty one beside it.
    // The window's acts are yours: the meetings you organize are written
    // through their own door here alone (`sioul` and `sioul mcp` never open it).
    sioul_core::agenda::open_organizer_door();
    // A mail link clicked (`sioul-app mailto:…`), or Sioul started again:
    // handed to the Sioul of this profile already open, if one is, which
    // opens the draft or comes forward; else this one opens, and listens for
    // the next (docs/client.md, "Writing from other applications").
    // A calendar file opened (`sioul-app <file>`) takes the same road.
    let addresses = outside::addresses();
    let calendar_files = calendarfile::files();
    match outside::hand_over(&addresses, &calendar_files) {
        outside::HandOver::Taken => return 0,
        // An older Sioul open, which does not know calendar files: never a second
        // window beside it; the files wait for this version, and that is said.
        outside::HandOver::Older if addresses.is_empty() && !calendar_files.is_empty() => {
            outside::to_older(&hours, &calendar_files);
            return 0;
        }
        _ => {}
    }
    // This Sioul listens at once, before what Sioul keeps is opened: a start
    // made while the screen before the window shows (the icon clicked again, a
    // mail link) hands over to this one, never a second screen, a second store
    // made or a second window (review-finish G7). What it hands waits in
    // memory until the store is open. Two starts at the same instant: the one
    // that finds the other listening hands over to it.
    outside::hold();
    if !outside::listen() && outside::hand_over(&addresses, &calendar_files) == outside::HandOver::Taken {
        return 0;
    }
    // The crash log, this window's alone: a report of the last stop kept to be
    // named on the Porch, the handlers armed (docs/crash-log.md).
    crash::begin();
    crash::step("store");
    // After the hand-over: a window already open takes the request, and nothing
    // is sealed by a start that leaves at once (review-finish F2).
    let begin = sioul_sync::storekey::begin("window");
    let resumes = matches!(begin, sioul_sync::storekey::Begin::Move { made } if phonestore::resumes_here(made));
    match &begin {
        sioul_sync::storekey::Begin::Plain(why) => eprintln!("Sioul: what Sioul keeps here stays in clear this time: {why}"),
        // A failure, not a choice: the window says it once, with why (`store-not-sealed`).
        sioul_sync::storekey::Begin::Unsealed(why) => {
            eprintln!("Sioul: what Sioul keeps here stays in clear this time: {why}");
            *NOT_SEALED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = why.clone();
        }
        // A phone's sealing stopped half way: gone on with where it stopped, off the window's
        // thread, its progress on the card; the window opens meanwhile (phonestore.rs).
        // A first sealing without its recovery code kept goes to the screen before the window instead.
        sioul_sync::storekey::Begin::Move { .. } if resumes => phonestore::resume(),
        // A phone has no screen before the window: what Sioul keeps stays closed, never read
        // nor written in clear beside it, and the window says why on its card.
        sioul_sync::storekey::Begin::NeedsKey(e) if cfg!(target_os = "android") => {
            eprintln!("Sioul: what Sioul keeps here is not open: {e}");
            phonestore::stayed_shut(e);
        }
        _ => {}
    }
    // The screen before the window, when the keyring has not given the key yet
    // or plain files wait to be sealed: a process of its own (`--store-gate`),
    // whose window waits, offers the ways back and shows the move's progress;
    // this window starts once it ended with the store open, with the key it
    // hands on its pipe (storegate.rs): a way back opens Sioul whatever the
    // keyring does (G5), and the window opens whatever the move left in clear,
    // said once (G1).
    #[cfg(not(target_os = "android"))]
    if matches!(begin, sioul_sync::storekey::Begin::NeedsKey(_)) || (matches!(begin, sioul_sync::storekey::Begin::Move { .. }) && !resumes) {
        crash::step("gate");
        let made = matches!(begin, sioul_sync::storekey::Begin::Move { made: true });
        if !gate(made) {
            return 1;
        }
    }
    outside::release();
    // What Sioul keeps is open: the configuration's setting can be read, on the keeper's own thread.
    zone.follow();
    // Emoji as Settings ▸ Display says, from the window's first text: in black and white, Qt is
    // told before its application is made (cpp/warmup.cpp).
    let looks_read = backend::load_config().reading;
    let mono_emoji = looks_read.emoji() == "mono";
    // The variables set here for Qt alone, taken out once Qt has read them (`forget_own_environment`).
    let mut own_variables: Vec<&'static str> = Vec::new();
    if mono_emoji && std::env::var_os(EMOJI_VARIABLE).is_none() {
        own_variables.push(EMOJI_VARIABLE);
    }
    emoji_before_application(mono_emoji);
    if !addresses.is_empty() {
        outside::hand(&addresses);
    }
    if !calendar_files.is_empty() {
        calendarfile::hand(&calendar_files);
    }
    // Qt's QML engine looks, for each file it loads, for variants of it in
    // folders named after the language, the system and the style ("+fr_FR/",
    // "+android/", "+Material/"). Sioul has none, and on a phone the looking
    // took a fifth of the start. Qt's own dialogs, drawn where the system has
    // none, keep their plain look.
    // SAFETY: on the main thread. Some threads run by now (the outside listener, the crash
    // handlers, the zone keeper): Rust's own readers take std's lock, so the one risk is a
    // C `getenv` on one of them at this very moment (review 5, R5-6).
    unsafe { std::env::set_var("QT_NO_BUILTIN_SELECTORS", "1") };
    // Qt makes the tip shown on hover from "import QtQuick.Controls", in the
    // system's style: KDE's Breeze and its Kirigami loaded at the first tip,
    // Material on Android, for one tip drawn unlike the rest of Sioul, which
    // is all in the Basic style. Basic, unless you chose another.
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        // SAFETY: as above.
        unsafe { std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic") };
        own_variables.push("QT_QUICK_CONTROLS_STYLE");
    }
    // Where the system puts a window's buttons, read meanwhile for Sioul's own
    // title bar (desktop.rs); after the environment is set, which it reads.
    #[cfg(not(target_os = "android"))]
    desktop::warm_up();
    // SAFETY: called once, before any Qt object exists, as Qt WebEngine asks.
    #[cfg(not(target_os = "android"))]
    unsafe {
        sioul_start_web_engine()
    };
    crash::step("application");
    // On a computer, a widgets application: Plasma's system tray makes its menu
    // of widgets, and aborted Sioul without one. A phone has no tray.
    #[cfg(not(target_os = "android"))]
    let mut app = widgets_application();
    #[cfg(target_os = "android")]
    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("Sioul"));
        app.as_mut().set_application_version(&QString::from(sioul_core::build::DESCRIBED));
    }
    // Before the warm-up's thread reads the fonts, and before the window's first text: the
    // emoji's font comes after Sioul Symbols whatever the order (cpp/warmup.cpp).
    emoji_font(mono_emoji);
    // Read by Qt now (a text laid out): out of the environment of what Sioul starts.
    forget_own_environment(&own_variables.iter().copied().filter(|v| *v == EMOJI_VARIABLE).collect::<Vec<_>>());
    // The window's font, when Settings ▸ Display names one Sioul carries: added before the
    // warm-up's thread reads the fonts, so that they are read once, there (`add_face`).
    add_face(looks_read.face(), false);
    warm_up();
    timing("the application made");
    // Lets the desktop match the window with its desktop file, com.aurelienpierre.Sioul.desktop
    // (the Flatpak's id too): its name and icon in the taskbar, under Wayland above all.
    QGuiApplication::set_desktop_file_name(&QString::from("com.aurelienpierre.Sioul"));
    // Android's windows have no icon.
    #[cfg(not(target_os = "android"))]
    // SAFETY: the application exists; called once, on the main thread.
    unsafe {
        sioul_set_window_icon()
    };
    // The session ending (SIGTERM), Ctrl+C, the terminal closed: Sioul quits as by its window.
    #[cfg(not(target_os = "android"))]
    // SAFETY: the application exists; called once, on the main thread.
    unsafe {
        sioul_quit_on_signals()
    };
    desktop::icons();
    timing("the icons set");
    // This thread is the window's from here: each read of what Sioul keeps
    // that it still makes is counted (docs/store.md, "Threads"), and said
    // with SIOUL_STORE_WINDOW=1, so that none is left on it.
    sioul_core::sealed::mark_window_thread();
    after_store();
    timing("the store's upkeep at start done");
    let hours_ahead = hours.clone();
    crate::spawn_named("sioul-app", move || read_ahead(&hours_ahead));
    crash::step("window");
    #[cfg(feature = "qml-from-folder")]
    if qml_from_folder() {
        eprintln!("sioul: a trial's build: its pages read from {}", std::env::var("SIOUL_QML").unwrap_or_else(|_| "the program (SIOUL_QML names no folder)".into()));
    }
    let mut engine = QQmlApplicationEngine::new();
    // SAFETY: the engine exists and outlives the call, which gives it an interceptor that lives as long as the program.
    unsafe { sioul_style_overrides(engine.as_mut_ptr().cast()) };
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/aurelienpierre/sioul/qml/main.qml"));
    }
    #[cfg(target_os = "android")]
    // SAFETY: the window is made (above); called once, on the main thread.
    unsafe {
        sioul_android_lean_window()
    };
    timing("the window loaded");
    // The controls' style read as the window's first file imported them: out of the
    // environment of what Sioul starts too.
    forget_own_environment(&own_variables);
    crash::step("running");
    // A session begins: your other devices learn this one is working (docs/database.md,
    // "Devices"). Off the window's thread: the keyring may take a moment the first time.
    let hours_opened = hours.clone();
    crate::spawn_named("sioul-app", move || devices::window_opened(&hours_opened));
    // With SIOUL_STORE_COUNTS: what the disk was asked through the profile's store, by the code
    // that asked and its thread, said each minute and at the close (`Store::asks_line`).
    if sioul_core::sealed::counting() {
        crate::spawn_named("store-asks", || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                say_store_asks();
            }
        });
    }
    // While this window runs, the reminders' watcher (there for the window closed) waits:
    // its lock held on a thread of its own, let go as `run` ends (`reminders::WindowHeld`).
    #[cfg(not(target_os = "android"))]
    let _window_held = sioul_core::reminders::WindowHeld::take(sioul_core::reminders::window_lock());
    let code = match app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    };
    crash::step("closing");
    sioul_core::sealed::say_window_places();
    // The sites' pages closed before Qt WebEngine shuts down with the
    // application: some sites write their login back only then (docs/sites.md, "Closing").
    #[cfg(not(target_os = "android"))]
    if !engine.is_null() {
        // SAFETY: the engine lives until this function ends; on the main thread, the windows gone.
        unsafe { sioul_close_sites(engine.as_mut_ptr().cast()) };
    }
    // The time running's notification goes with the window (a phone's stays).
    timenote::closing();
    // On a computer, do-not-disturb's table as it holds without Sioul (its
    // inhibition ended with it): sent by the exchange that follows.
    everywhere::closing();
    // What was marked goes out, and your other devices learn this one closed: on a thread of its
    // own, waited for `CLOSING_MOST` at most (I/O audit #15), as a phone's going away runs it; an
    // exchange held by a slow server no longer keeps Sioul from quitting, and what did not go out
    // goes at the next start.
    let hours_closing = hours.clone();
    match done_within("closing", CLOSING_MOST, move || share::closing(&hours_closing)) {
        Ended::Done => {}
        // Its panic is in the crash log already (the panic hook), kept with this close's report:
        // said as what it was, never as « still running » (review 98 R98-6).
        Ended::Panicked => eprintln!("sioul: closing: the sharing's last exchange stopped on an error; what is left goes at the next start"),
        Ended::Running => {
            eprintln!("sioul: closing: the sharing's last exchange still running after {} s; what is left goes at the next start", CLOSING_MOST.as_secs());
            // Kept in this close's report (R98-6), which `crash::finish` keeps and never names: the
            // close itself ends as it should, and the next start's exchange takes up what was cut.
            crash::error("closing: the sharing's last exchange cut at its bound; what is left goes at the next start");
        }
    }
    if sioul_core::sealed::counting() {
        say_store_asks();
    }
    // Attachments opened a day ago or more leave the cache, overwritten.
    backend::forget_opened_attachments();
    // The next Sioul started opens by itself rather than knocking here.
    outside::stop_listening();
    // Closed as it should: nothing to name at the next start. After a cut exchange too (R98-6):
    // the window, the store and the listening are closed, only a network exchange was left, and
    // the next start's own exchange takes it up; naming « Sioul stopped » on the Porch for it
    // would be a false alarm. Its line stays in the report kept (`crash::error` above).
    crash::finish();
    code
}

/// How long the window's close waits for the sharing's last exchange (`share::closing`): the
/// exchange running let finish, then one of its own, with a slow server.
const CLOSING_MOST: std::time::Duration = std::time::Duration::from_secs(30);

/// How a work waited for a bounded time ended (`done_within`).
#[derive(Debug, PartialEq, Eq)]
enum Ended {
    /// Within its bound.
    Done,
    /// On a panic, within its bound: its thread gone without a word (the crash log holds it).
    Panicked,
    /// Still running at its bound: its thread left running.
    Running,
}

/// `work` run on a thread of its own named `name`, waited for `most` at most: how it ended.
/// Past it, its thread is left running (the process may end with it). A panic drops the
/// sender unsent, which the wait hears at once: never taken for a work still running.
fn done_within(name: &str, most: std::time::Duration, work: impl FnOnce() + Send + 'static) -> Ended {
    let (told, heard) = std::sync::mpsc::channel();
    crate::spawn_named(name, move || {
        work();
        let _ = told.send(());
    });
    match heard.recv_timeout(most) {
        Ok(()) => Ended::Done,
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Ended::Panicked,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ended::Running,
    }
}

/// The profile's store's asks of the disk by caller since the last line
/// (`Store::asks_line`), on the error output; nothing when none.
fn say_store_asks() {
    if let Ok(Some(store)) = sioul_core::sealed::files::profile_store()
        && let Some(line) = store.asks_line()
    {
        eprintln!("{line}");
    }
}

/// For the test of the bundled icons (tests/icons.rs): Sioul's icons set up
/// as at its start (`desktop::icons`), then for colours chosen `dark` or
/// light, as the window asks when its colours change (`desktop::follow`);
/// returns the names among `names` that the icon theme then in use lacks,
/// each by its very name. The application must be made first, on this
/// thread; with SIOUL_THEME set, nothing of yours is read.
#[doc(hidden)]
pub fn icons_lacking(names: &[String], dark: bool) -> Vec<String> {
    // SAFETY: CXX-Qt's own initializer (resources, types), which does its work once (std::call_once).
    unsafe { cxx_qt_init_crate_sioul_app() };
    desktop::icons();
    desktop::follow(dark, true);
    names.iter().filter(|name| !desktop::has_icon(name)).cloned().collect()
}

/// For the test of "What Sioul keeps about…" (tests/pdf.rs): a person's page
/// as `persons::page` gives it (JSON) written as the window writes it, a PDF
/// at `path` (`PdfWriter`). The application must be made first. Returns
/// what went wrong, else "".
#[doc(hidden)]
pub fn keeps_pdf(shown: &str, path: &std::path::Path) -> String {
    let shown: serde_json::Value = match serde_json::from_str(shown) {
        Ok(shown) => shown,
        Err(e) => return e.to_string(),
    };
    let html = persons::keeps_html(&shown);
    let (Ok(html), Ok(path)) = (std::ffi::CString::new(html), std::ffi::CString::new(path.display().to_string())) else { return "a nul byte".into() };
    // SAFETY: two C strings that live through the call; the C++ side copies them.
    if unsafe { sioul_pdf_write(html.as_ptr(), path.as_ptr()) } == 0 { String::new() } else { "not written".into() }
}

/// Sioul Symbols first among the fonts asked for what the text's font lacks,
/// and the system's fonts and image formats read on a thread of their own
/// (cpp/warmup.cpp). Once, the application made, on its thread.
#[doc(hidden)]
pub fn warm_up() {
    // SAFETY: the application exists (the caller's word); the C++ side adds a font and starts a thread.
    unsafe { sioul_warm_up() };
}

/// The fonts Sioul carries for the whole window (Settings ▸ Display ▸
/// « Police », `config::Reading::face`), both under the SIL Open Font
/// License 1.1 (NOTICES.md): each face's word, its family as its files name
/// it, and its files in the window's resources (fonts/fonts.qrc): regular,
/// bold and italic, which the window draws in (bold italic made from them).
pub const FACES: [(&str, &str, &[&str]); 2] = [
    ("atkinson", "Atkinson Hyperlegible Next", &["AtkinsonHyperlegibleNext-Regular.ttf", "AtkinsonHyperlegibleNext-Bold.ttf", "AtkinsonHyperlegibleNext-Italic.ttf"]),
    ("opendyslexic", "OpenDyslexic", &["OpenDyslexic-Regular.otf", "OpenDyslexic-Bold.otf", "OpenDyslexic-Italic.otf"]),
];

/// The family the window draws in for a face (`FACES`): "" for the
/// system's, and for any word that names none.
pub fn face_family(face: &str) -> &'static str {
    FACES.iter().find(|(word, _, _)| *word == face).map_or("", |(_, family, _)| *family)
}

/// A face's files added to the fonts the window may draw in (`FACES`,
/// cpp/warmup.cpp `sioul_add_face`); nothing for the system's. `again`
/// false once, at the start, before `warm_up`: returns whether a file was
/// added. True when the setting changes, off the window's thread, before the
/// window is told (`backend::face_ready`): added only when the family is not
/// known yet; returns whether it is known now. The application made.
#[doc(hidden)]
pub fn add_face(face: &str, again: bool) -> bool {
    let Some((_, family, files)) = FACES.iter().find(|(word, _, _)| *word == face) else { return false };
    let (Ok(family), Ok(files)) = (std::ffi::CString::new(*family), std::ffi::CString::new(files.join("\n"))) else { return false };
    // SAFETY: two C strings that live through the call; the C++ side reads them only.
    unsafe { sioul_add_face(family.as_ptr(), files.as_ptr(), again) }
}

/// Emoji in black and white, the first half, before Qt's application is
/// made (Settings ▸ Display, `reading.emoji` "mono"): Qt is asked not to look
/// for emoji sequences in the text, which it would draw with a colour font
/// whatever the program asks (cpp/warmup.cpp). Qt reads this once, at the
/// first text it lays out: a change of the setting takes effect at the next
/// start. In colour, nothing is set.
#[doc(hidden)]
pub fn emoji_before_application(mono: bool) {
    if mono {
        // SAFETY: before Qt's application, on the main thread. Some threads run by now (the
        // outside listener, the crash handlers, the zone keeper, perhaps the phone store's):
        // Rust's own readers take std's lock, so the one risk is a C `getenv` on one of them
        // at this very moment, as for QT_NO_BUILTIN_SELECTORS in `run` (review 5, R5-6).
        // Through Qt's qputenv: on Windows Qt reads the C runtime's copy of the environment,
        // which `std::env::set_var` never reaches (CI 51356874484: colour emoji, and the
        // variable left behind by `qunsetenv`).
        let (name, value) = (std::ffi::CString::new(EMOJI_VARIABLE).unwrap_or_default(), c"1");
        // SAFETY: two C strings that live through the call; qputenv takes Qt's environment lock.
        unsafe { sioul_setenv(name.as_ptr(), value.as_ptr()) };
    }
}

/// The variable that asks Qt not to look for emoji sequences (`emoji_before_application`).
const EMOJI_VARIABLE: &str = "QT_DISABLE_EMOJI_SEGMENTER";

/// The variables Sioul set for Qt alone, taken out of its environment once Qt
/// has read them, so that the programs it starts (xdg-open and the viewer it
/// opens, a browser, a helper) do not inherit them: a Qt program started with
/// QT_DISABLE_EMOJI_SEGMENTER draws flags as two letters and families as
/// separate people; with QT_QUICK_CONTROLS_STYLE, Basic's look (review 5,
/// R5-5). Qt reads the first once, at the first text laid out (`emoji_font`
/// lays one out), the second once, as the window's first file imports its
/// controls: checked against Qt 6.11.2, where a text laid out and a control
/// made after the removal kept what was read. QT_NO_BUILTIN_SELECTORS stays:
/// Qt reads it again for each new set of file selectors, so the window's later
/// files would look for variants again. A variable you set yourself is never
/// in the list.
#[doc(hidden)]
///
/// Through Qt's own `qunsetenv` (cpp/warmup.cpp), which holds the lock Qt's
/// readers (`qgetenv`) take, never Rust's alone: Qt's threads run by then
/// (review 6, R6-8). On a phone nothing Sioul starts inherits them, so they
/// stay: removing them there would add the risk for no gain.
pub fn forget_own_environment(names: &[&str]) {
    #[cfg(target_os = "android")]
    let _ = names;
    #[cfg(not(target_os = "android"))]
    for name in names {
        let Ok(name) = std::ffi::CString::new(*name) else { continue };
        // SAFETY: a C string that lives through the call; Qt's application exists (it was
        // made before either call), and `qunsetenv` takes Qt's environment lock.
        unsafe { sioul_unsetenv(name.as_ptr()) };
    }
}

/// Emoji in black and white, the second half, the application made and
/// before the window's first text: the bundled Noto Emoji among the fonts
/// asked for a character the text's own font lacks, so that every emoji of
/// the window is drawn from it; in colour, taken out of them (the system's
/// colour font). Returns the fonts then asked for such characters
/// (cpp/warmup.cpp). On the window's thread.
#[doc(hidden)]
pub fn emoji_font(mono: bool) -> Vec<String> {
    // SAFETY: CXX-Qt's own initializer (resources, types), which does its work once (std::call_once).
    unsafe { cxx_qt_init_crate_sioul_app() };
    let mut families = vec![0u8; 512];
    // SAFETY: a buffer of its stated size that lives through the call; the C++ side writes within it.
    let length = unsafe { sioul_emoji_font(mono, families.as_mut_ptr().cast(), families.len() as i32) };
    families.truncate(usize::try_from(length).unwrap_or(0).min(511));
    String::from_utf8_lossy(&families).lines().map(str::to_string).filter(|f| !f.is_empty()).collect()
}

/// For the test of the bundled fonts (tests/icons.rs): `text` drawn black on
/// white as the window draws text, and the strongest saturation of its
/// pixels, 0 to 255 (0: nothing of it in colour). The application made.
#[doc(hidden)]
pub fn text_saturation(text: &str) -> i32 {
    let Ok(text) = std::ffi::CString::new(text) else { return -1 };
    // SAFETY: a C string that lives through the call; the C++ side reads it only.
    unsafe { sioul_text_saturation(text.as_ptr()) }
}

/// For the same test: how many pixels of `text`, drawn as `text_saturation`
/// draws it, are not white (0: nothing drawn, and a saturation of 0 means nothing).
#[doc(hidden)]
pub fn text_ink(text: &str) -> i32 {
    let Ok(text) = std::ffi::CString::new(text) else { return -1 };
    // SAFETY: a C string that lives through the call; the C++ side reads it only.
    unsafe { sioul_text_ink(text.as_ptr()) }
}

/// For the test of the bundled icons: the icon theme in use, as Qt names it
/// ("sioul" for light colours, "sioul-dark" for dark ones).
#[doc(hidden)]
pub fn icon_theme() -> String {
    desktop::theme_in_use()
}

/// For the window's tests (tests/icons.rs): whether the window's C++ read
/// its text as UTF-8 when it was compiled (cpp/sourcetext.cpp). The strings
/// of the QML reach the window through C++ that qmlcachegen writes in UTF-8:
/// read in Windows-1252, the caret "▸" of a folded section showed as "â–¸"
/// (issue #5; build.rs gives MSVC `/utf-8`).
#[doc(hidden)]
pub fn source_text_kept() -> bool {
    // SAFETY: a function of no arguments that compares two strings of its own.
    unsafe { sioul_source_text_kept() }
}

/// For the window's tests on Windows (tests/icons.rs): the file behind
/// `handle` begun with UTF-8's byte order mark as the error output a
/// terminal sends to a file is (`2> sioul-err.txt`): only a file on a disk,
/// empty, at its start; a pipe or a file that holds lines is left as it is.
/// True when marked.
#[doc(hidden)]
#[cfg(windows)]
pub fn begin_utf8(handle: std::os::windows::io::RawHandle) -> bool {
    // SAFETY: the caller's open handle, only queried and written to for the call.
    unsafe { sioul_begin_utf8(handle) }
}

/// For the test of attaching (tests/attach.rs): what a picture is here: its
/// format by its first bytes (`attach::sniff`), whether this computer's Qt
/// reads it, and decoded (its long side at most 1,600 pixels), its width,
/// height and frames. The application must be made first.
#[doc(hidden)]
#[cfg(not(target_os = "android"))]
pub fn picture_read(path: &std::path::Path) -> (String, bool, Option<(u32, u32, u32)>) {
    let Some(format) = attach::head_of(path).as_deref().and_then(attach::sniff) else { return (String::new(), false, None) };
    let reads = attach::Picture::reads(format);
    let decoded = attach::Picture::open(path, format, attach::FIRST_SIDE).map(|p| (p.width, p.height, p.frames));
    (format.to_string(), reads, decoded)
}

/// For the test of attaching: a picture made fit for a share of a message's
/// bytes (`attach::reduce`): its long side, quality and size; none when it
/// cannot be made small enough.
#[doc(hidden)]
#[cfg(not(target_os = "android"))]
pub fn picture_reduced(source: &std::path::Path, share: u64, advised: u32, out: &std::path::Path) -> Option<(u32, u8, u64)> {
    attach::reduce(source, share, advised, out)
}

/// For the test of attaching: the files chosen made fit for one message
/// under `limit` bytes (`attach::make`), into `folder`: those that go (kind,
/// content type, file, size) and those that do not (the file chosen, why).
#[doc(hidden)]
#[cfg(not(target_os = "android"))]
#[allow(clippy::type_complexity)]
pub fn attach_made(sources: &[std::path::PathBuf], limit: u64, advised: u32, folder: &std::path::Path) -> (Vec<(String, String, String, u64)>, Vec<(String, String)>) {
    let (made, left) = attach::make(sources, limit, advised, folder);
    (made.into_iter().map(|m| (m.kind, m.ct, m.path, m.size)).collect(), left.into_iter().map(|l| (l.source, l.why.to_string())).collect())
}

/// A widgets application (QApplication), as the QGuiApplication CXX-Qt works
/// with, which it is: made by cpp/application.cpp from the program's
/// arguments, as `QGuiApplication::new` makes its own.
#[cfg(not(target_os = "android"))]
fn widgets_application() -> cxx::UniquePtr<QGuiApplication> {
    let arguments: Vec<std::ffi::CString> = std::env::args_os()
        .filter_map(|argument| {
            // Unix's arguments are bytes; Windows's, read as UTF-8, as CXX-Qt reads them.
            #[cfg(unix)]
            let bytes = std::os::unix::ffi::OsStrExt::as_bytes(argument.as_os_str()).to_vec();
            #[cfg(windows)]
            let bytes = argument.to_string_lossy().into_owned().into_bytes();
            std::ffi::CString::new(bytes).ok()
        })
        .collect();
    let pointers: Vec<*const std::ffi::c_char> = arguments.iter().map(|argument| argument.as_ptr()).collect();
    let count = i32::try_from(pointers.len()).unwrap_or(0);
    // SAFETY: `pointers` holds `count` C strings, alive during the call, which the
    // application copies. It returns a QApplication made with `new`, a QGuiApplication,
    // which the UniquePtr deletes as it deletes CXX-Qt's own; called once, on the main thread.
    unsafe { cxx::UniquePtr::from_raw(sioul_new_application(count, pointers.as_ptr()).cast()) }
}

/// Android: [`run`], for the program Qt for Android starts (android/main.cpp).
#[cfg(target_os = "android")]
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_app_run() -> i32 {
    run()
}

/// Android: the Java side lent to Sioul for Android's KeyStore (passwords)
/// and the network's DNS servers (sender checks); false if it could not be
/// taken, which the log says. Called by android/main.cpp, before [`run`].
///
/// # Safety
/// `vm` is the process's JavaVM and `context` a global reference to the
/// application's Context, never released; called once.
#[cfg(target_os = "android")]
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_android_init(vm: *mut std::ffi::c_void, context: *mut std::ffi::c_void) -> bool {
    // A panic outside the window too: its words cleared before any log.
    sioul_core::crashlog::hook_panics_said();
    // Your security key held against the phone (NFC), through Java.
    nfc::start();
    // Each write of a file that moves what the notifications' listener holds, said to it
    // (AppNotes.java): on a sealed profile the names on the disk say nothing to a watcher.
    sioul_core::sealed::set_on_written(appnotes::on_written);
    // Each of Sioul's processes here opens what Sioul keeps sealed, once the person sealed
    // it (docs/store.md, "On a phone"), after a putting back in clear stopped half way is
    // finished or rolled back.
    if let Err(e) = sioul_core::sealed::finish_unsealing(&sioul_core::sealed::Folders::of_profile()) {
        eprintln!("Sioul: a putting back in clear stopped half way could not be finished: {e}");
    }
    sioul_sync::storekey::open_on_demand("phone");
    // SAFETY: as the caller promises.
    match unsafe { sioul_sync::android::init(vm, context) } {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Sioul: Android's keyring is not available: {e}");
            false
        }
    }
}

/// What reads and writes Sioul's files at the start, once what Sioul keeps is open.
/// What the window and its pages read first when they are made, read now
/// off the window's thread, while the window's code is loaded (docs/store.md,
/// "Threads"): what Sioul keeps of them is then in memory, and the window's
/// thread is given it without decrypting anything. The window's own state
/// (the tasks' view, the contacts' filter, the weather and the air, do-not-disturb's),
/// what now is for (the devices, the switch), the mailbox's kept view and the
/// topics, the agenda's view and its questions.
fn read_ahead(hours: &crate::hours::Hours) {
    for path in [work::WorkState::path(), sioul_core::contactfilter::Filter::default_path(), backend::weather_cache(), backend::air_cache(), sioul_core::config::state_dir().join("dnd.toml")] {
        let _ = crate::files::read(&path);
    }
    let _ = dispatch::known();
    let _ = everywhere::now(hours);
    let _ = mail::mailbox_view();
    let _ = topics::view();
    let _ = agenda::view();
    let _ = children::questions();
}

fn after_store() {
    // Copies in clear of sealed files opened at an earlier start, taken away
    // (review-finish G8); a memo recorded when Sioul stopped, sealed into its
    // place; files the move left in clear, tried again away from the window.
    #[cfg(not(target_os = "android"))]
    storegate::forget_opened();
    crate::spawn_named("sioul-app", work::settle_memos_left);
    crate::spawn_named("sioul-app", || {
        if let Ok(store) = sioul_core::sealed::opened()
            && let Ok(left) = store.retry_left()
            && left > 0
        {
            eprintln!("Sioul: {left} files stay in clear where they are, read as before; tried again at the next start");
        }
    });
    // A configuration from before the words Sioul looks for keeps reading
    // French, English and France's names, said once in it; one made later is
    // left to its interface's language (docs/words.md).
    if let Err(e) = sioul_core::words::keep_first_once(&backend::config_path(), &sioul_core::config::data_dir().join("words-first-start")) {
        eprintln!("Sioul: the words' first start: {e}");
    }
    // What an earlier run left attached on the Texts page goes, now that this is the profile's Sioul.
    #[cfg(not(target_os = "android"))]
    texts::at_start();
    // What files from sites left in Sioul's cache, and the hidden files a
    // stopped placing left in the papers' folder and where scans arrive
    // (docs/sites.md, "Downloads"): no download can be under way yet.
    #[cfg(not(target_os = "android"))]
    downloads::at_start();
    // What a Sioul stopped while it copied a file chosen in a dialog left in
    // the cache (docs/android.md, "Files chosen in a dialog"): no dialog is open yet.
    chosen::at_start();
    // The former « Remove… »'s copy of the household's files, left on a device that once removed someone.
    persons::at_start();
    // Copies beside drafts that hold an encrypted message's text in clear
    // (until 19 October 2026) encrypted again, off the window's start; after
    // the environment is set, which that thread reads (review of 19 October
    // 2026, F10).
    crate::spawn_named("sioul-app", crypto::seal_clear_drafts);
    // The meetings you organize that an older Sioul wrote its own lines into,
    // written without them once, through the door opened above (review of
    // 1e8551e, F5).
    crate::spawn_named("sioul-app", pim::tidy_meetings);
    // Filed invoices left halfway finished, and those removed a month ago
    // taken out (docs/projects.md, "Filed invoices").
    crate::spawn_named("sioul-app", || {
        if let Err(e) = sioul_core::invoice::filed::tidy(&sioul_core::invoice::folder(), &projects::device(), jiff::Timestamp::now().as_millisecond()) {
            eprintln!("Sioul: the filed invoices are not tidied now; tried again at the next start: {e}");
        }
    });
}

#[cfg(test)]
mod closing_tests {
    /// I/O audit #15: the sharing's last exchange at a computer's close runs on a thread of its
    /// own, waited for a bounded time: a slow one is left behind, a quick one waited for.
    #[test]
    fn the_last_exchange_at_quit_is_waited_for_a_bounded_time() {
        let began = std::time::Instant::now();
        let (told, heard) = std::sync::mpsc::channel();
        let slow = super::done_within("closing-test", std::time::Duration::from_millis(50), move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let _ = told.send(std::thread::current().name().map(str::to_string));
        });
        assert!(slow == super::Ended::Running && began.elapsed() < std::time::Duration::from_millis(300), "a slow one left behind at its bound");
        assert_eq!(heard.recv().unwrap().as_deref(), Some("closing-test"), "on a thread of its own, let finish");
        assert_eq!(super::done_within("closing-test", std::time::Duration::from_secs(5), || {}), super::Ended::Done, "a quick one waited for");
        let lib = include_str!("lib.rs");
        let run = lib.split("crash::step(\"closing\");").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(run.contains("done_within(\"closing\", CLOSING_MOST, move || share::closing(&hours_closing))") && !run.contains("\n    share::closing(&hours);"), "{run}");
    }

    /// Review 98 R98-6: a panic in the closing exchange is heard at once and said as such,
    /// never as a work « still running » after the whole bound; a cut is kept in the close's
    /// report before `crash::finish`, which still runs (the close itself ends as it should).
    #[test]
    fn a_panic_at_the_last_exchange_is_said_as_such_and_a_cut_is_kept_in_the_report() {
        let began = std::time::Instant::now();
        let ended = super::done_within("closing-test-panic", std::time::Duration::from_secs(20), || panic!("a stand-in exchange that fails"));
        assert_eq!(ended, super::Ended::Panicked, "said as a panic");
        assert!(began.elapsed() < std::time::Duration::from_secs(10), "heard at once, not at the bound");
        let lib = include_str!("lib.rs");
        let run = lib.split("crash::step(\"closing\");").nth(1).unwrap().split("\n}\n").next().unwrap();
        let panicked = run.split("Ended::Panicked =>").nth(1).expect("a panic's arm").split('\n').next().unwrap();
        assert!(panicked.contains("stopped on an error") && !panicked.contains("still running"), "{panicked}");
        let cut = run.split("Ended::Running =>").nth(1).expect("a cut's arm");
        let (kept, finished) = (cut.find("crash::error(\"closing: the sharing's last exchange cut").expect("kept in the report"), cut.find("crash::finish();").expect("the close ends as it should"));
        assert!(kept < finished, "kept before the report is closed");
    }
}

#[cfg(test)]
mod log_tests {
    /// A new log file begins with UTF-8's byte order mark, so that Windows'
    /// tools read "envoyés" as written; one that holds lines is left as it is
    /// (issue #5).
    #[test]
    fn a_new_log_says_it_is_utf8() {
        let dir = std::env::temp_dir().join(format!("sioul-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("sioul.log");
        super::begin_log(&log).unwrap();
        assert_eq!(std::fs::read(&log).unwrap(), [0xEF, 0xBB, 0xBF]);
        std::fs::write(&log, "Sioul started\n").unwrap();
        super::begin_log(&log).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "Sioul started\n", "lines kept, no mark in their midst");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod windows_log_tests {
    /// On Windows, Qt's messages (QML's `qml:` lines among them)
    /// reach the log file, and the error output when it was redirected: the
    /// handler is installed in both cases, the file opened only in the first
    /// (issue #5: started with `-RedirectStandardError`, no QML line reached
    /// the file). Read in the sources: the window is not built for Windows here.
    #[test]
    fn qml_lines_reach_the_log_or_the_redirected_error_output() {
        let cpp = include_str!("../cpp/windowslog.cpp");
        let body = &cpp[cpp.find("extern \"C\" bool sioul_log_to_file").expect("the function")..];
        let reopen = body.find("_wfreopen").expect("the file opened");
        let handler = body.find("qInstallMessageHandler(toFile)").expect("Qt's handler");
        let only_with_a_path = body.find("if (path)").expect("the file opened only when named");
        assert!(only_with_a_path < reopen && reopen < handler, "the file under `if (path)`, the handler after it");
        let block_end = only_with_a_path + body[only_with_a_path..].find("\n    }").expect("its block");
        assert!(handler > block_end, "the handler installed whatever the path");
        let lib = include_str!("lib.rs");
        let windows_log = &lib[lib.find("fn windows_log()").expect("windows_log")..];
        let redirected = &windows_log[..windows_log.find("return;").expect("the redirected way")];
        assert!(redirected.contains("sioul_log_to_file(std::ptr::null())"), "redirected: Qt's handler all the same");
    }
}

/// The guard of the tests' folders holds in this crate's test programs too
/// (sioul-core's feature `stand-in-guard`, `config::stand_in_guard`; review
/// of rules-crud, A): run in folders not made for tests, a test that asks for
/// Sioul's folders stops before it is given one, and nothing is written.
// Locks for this crate's tests alone, one per file of the stand-in home they share (TODO 15az).
#[cfg(test)]
#[path = "test_locks_tests.rs"]
mod test_locks;

#[cfg(test)]
mod guard_tests {
    /// Run alone by the test below, in folders not made for tests: never on its own.
    #[test]
    #[ignore = "run by a_test_without_stand_ins_stops_before_any_folder, in folders of its own"]
    fn asks_for_a_folder() {
        let state = sioul_core::config::state_dir();
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("written"), "a test wrote here").unwrap();
    }

    #[test]
    fn a_test_without_stand_ins_stops_before_any_folder() {
        let root = std::env::temp_dir().join(format!("sioul-guard-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args(["--ignored", "--exact", "guard_tests::asks_for_a_folder"]);
        for (variable, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            command.env(variable, root.join(folder));
        }
        let ran = command.output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert!(!ran.status.success() && said.contains("1 failed"), "{said}");
        assert!(said.contains("run it with folders of its own"), "the guard's words: {said}");
        let left: Vec<_> = ["config", "data", "state", "cache"].iter().flat_map(|f| std::fs::read_dir(root.join(f)).unwrap()).collect();
        assert!(left.is_empty(), "nothing written: {left:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
