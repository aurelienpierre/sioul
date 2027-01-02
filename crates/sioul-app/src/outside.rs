// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Writing from other applications (docs/client.md, "Writing from other
//! applications"; docs/android.md, "Sharing"). Files and text shared to
//! Sioul, one of your addresses chosen in Android's share sheet, a `mailto:`
//! link: each request (`sioul_core::handed`) becomes a draft whose window
//! opens. On a phone each address that can send is a direct-share target
//! (`publish`); on a computer `sioul-app mailto:…` is handed to the Sioul
//! already open (`hand_over`). Nothing is sent until you press Send.

use crate::backend::qobject::Sioul;
use crate::backend::{QtThread, Shared, load_config, say, tr};
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use sioul_core::compose::Draft;
use sioul_core::config::{Account, Config};
use sioul_core::handed::{self, ArrivedFile, Handed, Incoming};
use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

/// The window, once it runs: what comes while it is open goes to it at once.
static WINDOW: Mutex<Option<QtThread>> = Mutex::new(None);

/// Drafts whose files are still being copied: how many, and those already
/// known not to come (refused), said with the rest when they arrive.
static COMING: Mutex<BTreeMap<String, (u32, Vec<ArrivedFile>)>> = Mutex::new(BTreeMap::new());

/// The window has started: what waits is taken (on the drafts' writer), what
/// comes later goes to it. On the window's thread, from `start`.
pub(crate) fn started(mut sioul: Pin<&mut Sioul>) {
    if let Ok(mut window) = WINDOW.lock() {
        *window = Some(sioul.qt_thread());
    }
    take(sioul.as_mut());
    crate::spawn_named("outside", || {
        // Copies nobody holds any more, from a Sioul stopped while copying.
        let held: Vec<std::path::PathBuf> = Draft::all().into_iter().flat_map(|d| d.attachments).collect();
        Incoming::here().tidy(&held, std::time::SystemTime::now());
        publish(true);
        crate::signatures::tidy_at_start();
    });
}

/// Something was handed (Android's ShareActivity, a second `sioul-app`):
/// taken now when the window runs, else when it starts. Any thread.
pub(crate) fn poke() {
    let window = WINDOW.lock().ok().and_then(|w| w.clone());
    if let Some(qt) = window {
        let _ = qt.queue(take);
    }
}

/// Whether draft `id` still waits for files being copied for it.
pub(crate) fn coming(id: &str) -> bool {
    COMING.lock().is_ok_and(|coming| coming.contains_key(id))
}

/// "Attaching 2 files…" while draft `id` waits for them, else "".
pub(crate) fn attaching(id: &str) -> String {
    let count = COMING.lock().ok().and_then(|coming| coming.get(id).map(|(files, _)| *files)).unwrap_or(0);
    if count == 0 { String::new() } else { say("compose-attaching", &[("count", count.to_string())]) }
}

/// The requests waiting (`drafts/incoming/`), taken at the start, when the
/// window comes back, at its minute, and when something is handed: the
/// window's activation token set here, on the window's thread (Qt reads it
/// there); the files read and written by the drafts' writer (`take_now`),
/// which also writes the writing window's own saves, so that the two never
/// cross. Returns at once.
pub(crate) fn take(sioul: Pin<&mut Sioul>) {
    activate_with_token();
    crate::backend::ask_draft(&sioul.qt_thread(), &sioul.shared(), crate::draftswriter::Order::Take);
}

/// `take`'s work, on the drafts' writer's thread: files arrived for drafts
/// made before are attached, each new request made a draft whose window
/// opens (queued to the window, in order).
pub(crate) fn take_now(qt: &QtThread, shared: &Arc<Shared>) {
    let incoming = Incoming::here();
    let me = std::process::id();
    let mut changed = false;
    // Files come for drafts already open: all copied, or their copy stopped
    // with the Sioul that made it (another process).
    for mark in incoming.marks() {
        let arrived = match incoming.arrived(&mark.id) {
            Some(arrived) => arrived,
            None if mark.copier != me => incoming.salvage(&mark.id, mark.files),
            None => continue,
        };
        let refused = COMING.lock().ok().and_then(|mut coming| coming.remove(&mark.draft)).map(|(_, refused)| refused).unwrap_or_default();
        match Draft::by_id(&mark.draft) {
            Some(mut draft) => {
                let lost = handed::attach(&mut draft, &incoming.files_of(&mark.id), &arrived);
                let mut attached = arrived.files.len().saturating_sub(lost.len());
                let mut missing = refused;
                missing.extend(lost);
                if let Err(e) = draft.save() {
                    attached = 0;
                    missing.push(ArrivedFile { error: e, ..ArrivedFile::default() });
                }
                let (line, problem) = arrival_line(attached, &missing);
                let id = mark.draft.clone();
                let _ = qt.queue(move |mut sioul| sioul.as_mut().draft_files_arrived(QString::from(&id), QString::from(&line), problem));
                incoming.done(&mark.id);
            }
            // Sent or discarded meanwhile: its copies go too.
            None => incoming.drop_request(&mark.id),
        }
        changed = true;
    }
    for request in incoming.waiting() {
        changed = true;
        made(qt, &incoming, &request, me);
    }
    if changed {
        crate::mail::show_mail(qt, shared);
    }
    // A calendar file opened in Sioul, handed the same way (`calendarfile`);
    // a file of contacts too (`contactimport`, wave D).
    crate::calendarfile::take(qt, shared);
    crate::contactimport::take(qt, shared);
}

/// The status line, from the drafts' writer's thread.
fn status(qt: &QtThread, line: String) {
    let _ = qt.queue(move |mut sioul| sioul.as_mut().set_status(QString::from(&line)));
}

/// One request made a draft, its window opened.
fn made(qt: &QtThread, incoming: &Incoming, request: &Handed, me: u32) {
    let config = load_config();
    let Some(mut draft) = handed::draft(request, &config) else {
        // No address that sends yet: said, and what was copied for it goes.
        status(qt, tr().text("handed-no-account", None));
        incoming.drop_request(&request.id);
        return;
    };
    let refused: Vec<ArrivedFile> = request.refused.iter().map(|name| ArrivedFile { name: name.clone(), ..ArrivedFile::default() }).collect();
    // The files: none asked, all there already, or their copy stopped with another Sioul.
    let arrived = if request.files == 0 {
        Some(Default::default())
    } else {
        incoming.arrived(&request.id).or_else(|| (request.copier != me).then(|| incoming.salvage(&request.id, request.files)))
    };
    let mut missing = refused.clone();
    let mut attached = 0;
    if let Some(arrived) = &arrived {
        let lost = handed::attach(&mut draft, &incoming.files_of(&request.id), arrived);
        attached = arrived.files.len().saturating_sub(lost.len());
        missing.extend(lost);
    }
    if let Err(e) = draft.save() {
        status(qt, e);
        // Read again at the next showing, unless it can never be saved: the copies stay meanwhile.
        return;
    }
    match arrived {
        Some(_) => incoming.done(&request.id),
        None => {
            if let Ok(mut coming) = COMING.lock() {
                coming.insert(draft.id.clone(), (request.files, refused));
            }
            if let Err(e) = incoming.mark(&request.id, &draft.id, request.copier, request.files) {
                eprintln!("Sioul: {e}");
            }
        }
    }
    let id = draft.id.clone();
    // What did not come is said in the writing window, once it is open (queued after it).
    let said = (!coming(&draft.id) && (!missing.is_empty() || attached > 0)).then(|| arrival_line(attached, &missing));
    let _ = qt.queue(move |mut sioul| {
        sioul.as_mut().compose_requested(QString::from(&id));
        if let Some((line, problem)) = said {
            sioul.as_mut().draft_files_arrived(QString::from(&id), QString::from(&line), problem);
        }
    });
}

/// What the writing window says once the files came: "The 2 files are
/// attached.", or those not attached and why.
fn arrival_line(attached: usize, missing: &[ArrivedFile]) -> (String, bool) {
    if missing.is_empty() {
        return (say("handed-attached", &[("count", attached.to_string())]), false);
    }
    let named: Vec<String> = missing
        .iter()
        .map(|file| {
            let name = if file.name.is_empty() { tr().text("handed-a-file", None) } else { file.name.clone() };
            let why = if file.stopped {
                tr().text("handed-stopped", None)
            } else if file.error.is_empty() {
                tr().text("handed-refused", None)
            } else {
                file.error.clone()
            };
            format!("{name} ({why})")
        })
        .collect();
    (say("handed-missing", &[("files", named.join(", ")), ("count", missing.len().to_string())]), true)
}

// ------------------------------------------------------------------ Android

/// One direct-share target: an address that can send, as Android shows it.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
struct Target {
    /// The account's id; the shortcut's is "mail:" and it.
    id: String,
    /// Under its icon in the share sheet: the address.
    short: String,
    /// At a long press on Sioul's icon: "Write from you@example.org".
    long: String,
}

/// The direct-share targets: each account that sends, the most used first
/// (`sent`: messages in its Sent folders here), then by priority, then in
/// the file's order.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn targets(config: &Config, sent: &BTreeMap<String, usize>) -> Vec<Target> {
    let mut accounts: Vec<(usize, &Account)> = config.accounts.iter().filter(|a| a.syncs()).enumerate().collect();
    accounts.sort_by_key(|(order, account)| (std::cmp::Reverse(sent.get(&account.id).copied().unwrap_or(0)), account.priority, *order));
    accounts
        .into_iter()
        .map(|(_, account)| {
            let address = account.address.clone().filter(|a| !a.trim().is_empty()).unwrap_or_else(|| account.id.clone());
            Target { id: account.id.clone(), long: say("share-write-from", &[("address", address.clone())]), short: address }
        })
        .collect()
}

/// How many messages each account's Sent folders hold here: what "most
/// used" means for the share sheet. Read from the folders' listings only.
#[cfg(target_os = "android")]
fn sent(config: &Config) -> BTreeMap<String, usize> {
    let count = |dir: std::path::PathBuf| crate::files::read_dir(dir).map(|entries| entries.count()).unwrap_or(0);
    config
        .accounts
        .iter()
        .filter(|a| a.syncs())
        .map(|account| {
            let root = account.maildir_path();
            let folders = sioul_sync::mailbox::folders(&account.id);
            let total: usize = folders.iter().filter(|f| f.role == sioul_core::folders::Role::Sent).map(|f| count(root.join(&f.local).join("cur")) + count(root.join(&f.local).join("new"))).sum();
            (account.id.clone(), total)
        })
        .collect()
}

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// Sioul's addresses that send, as Android's direct-share targets
    /// (android/main.cpp, MailShortcuts.java): JSON {accounts, gone}.
    fn sioul_android_mail_shortcuts(json: *const std::ffi::c_char);
}

/// Android: the direct-share targets brought in step with the accounts, when
/// they changed (added, renamed, removed, their order). `recount` counts the
/// Sent folders again (at the start, when the window comes back); otherwise
/// the last counts rank them. Only while the window is shown: Android limits
/// how often an app in the background may change them. Nothing elsewhere.
pub(crate) fn publish(recount: bool) {
    #[cfg(target_os = "android")]
    {
        static SENT: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
        static GIVEN: Mutex<String> = Mutex::new(String::new());
        let config = load_config();
        let sent = if recount {
            let counted = sent(&config);
            if let Ok(mut kept) = SENT.lock() {
                *kept = counted.clone();
            }
            counted
        } else {
            SENT.lock().map(|kept| kept.clone()).unwrap_or_default()
        };
        let json = serde_json::json!({ "accounts": targets(&config, &sent), "gone": tr().text("share-address-gone", None) }).to_string();
        let Ok(mut given) = GIVEN.lock() else { return };
        if *given == json {
            return;
        }
        let Ok(text) = std::ffi::CString::new(json.clone()) else { return };
        // SAFETY: a zero-terminated text, valid for the call; any thread.
        unsafe { sioul_android_mail_shortcuts(text.as_ptr()) };
        *given = json;
    }
    let _ = recount;
}

/// Android's ShareActivity: a request written, or the files copied for one
/// (android/main.cpp). Any thread.
#[cfg(target_os = "android")]
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_handed() {
    let _ = std::panic::catch_unwind(poke);
}

// ------------------------------------------------------------------ a computer

/// The program's arguments that are `mailto:` addresses (the desktop file's
/// `%u`: a mail link clicked while Sioul is the mail program).
pub(crate) fn addresses() -> Vec<String> {
    std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()).filter(|a| sioul_core::mailto::is_mailto(a)).collect()
}

/// `addresses` handed to the window: taken at its start, or at once.
pub(crate) fn hand(addresses: &[String]) {
    let incoming = Incoming::here();
    for address in addresses {
        let request = Handed { mailto: address.clone(), ..Handed::new() };
        if let Err(e) = incoming.hand(&request) {
            eprintln!("Sioul: {e}");
        }
    }
    poke();
}

/// Where the Sioul of this profile listens for another one started after it:
/// in the session's runtime folder (Flatpak's own for its applications), its
/// name made from the state folder's, so that a test or a demo profile never
/// reaches yours; else in the state folder itself. None where it would not
/// fit a socket's name.
#[cfg(all(unix, not(target_os = "android")))]
fn socket() -> Option<std::path::PathBuf> {
    let state = sioul_core::config::state_dir();
    let hash = profile_hash(&state);
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let path = match (runtime, std::env::var("FLATPAK_ID").ok().filter(|id| !id.is_empty())) {
        (Some(runtime), Some(app)) => runtime.join("app").join(app).join(format!("sioul-{hash:016x}.sock")),
        (Some(runtime), None) => runtime.join(format!("sioul-{hash:016x}.sock")),
        (None, _) => state.join("window.sock"),
    };
    // A socket's name holds 107 bytes on Linux, 103 on macOS.
    (path.as_os_str().len() < 100).then_some(path)
}

/// The profile's state folder, made a number: the same from one build to the next (FNV-1a).
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn profile_hash(state: &std::path::Path) -> u64 {
    state.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Where the first Sioul of this profile listens: a socket on Linux and
/// macOS, a named pipe on Windows.
#[cfg(all(unix, not(target_os = "android")))]
fn place() -> Option<std::path::PathBuf> {
    socket()
}

/// On Windows, a named pipe of this computer, its name made from the state
/// folder's as the socket's is (the folder is under the user's own profile:
/// another user's Sioul has another name), so that a second `sioul-app.exe`
/// of this profile brings the first one's window forward and leaves (issue
/// #4, 8 December 2026: a second one opened beside it).
#[cfg(windows)]
fn place() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(format!(r"\\.\pipe\sioul-{:016x}", profile_hash(&sioul_core::config::state_dir()))))
}

/// What became of what a second Sioul handed to the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandOver {
    /// The Sioul open took it: this one has nothing more to do.
    Taken,
    /// None open, or one that does not answer (frozen): this one opens, and listens (`listen`).
    NoneOpen,
    /// An older Sioul is open: it read the request and ended the talk
    /// without taking it (calendar files alone, which it does not know).
    Older,
}

/// Another Sioul of this profile is open: `addresses` and calendar files
/// (`calendars`) handed to it (with none, its window brought forward).
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
pub(crate) fn hand_over(addresses: &[String], calendars: &[std::path::PathBuf]) -> HandOver {
    if alone() {
        return HandOver::NoneOpen;
    }
    place().map_or(HandOver::NoneOpen, |path| hand_over_at(&path, addresses, calendars, own_token()))
}

/// Calendar files an older Sioul, open, did not take: kept for the next
/// window of this version (they wait in `calendarfile::folder`), the older
/// window brought forward, and said in a notice to know, about nothing this
/// process could open (it leaves: a click brings the older window forward),
/// sent before it leaves: restarting Sioul shows them.
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
pub(crate) fn to_older(hours: &crate::hours::Hours, calendars: &[std::path::PathBuf]) {
    crate::calendarfile::keep_all(calendars);
    if let Some(path) = place() {
        let _ = hand_over_at(&path, &[], &[], own_token());
    }
    let names: Vec<String> = calendars.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).collect();
    let notice = sioul_core::notice::Notice::new("", sioul_core::notice::Kind::Minor, "Sioul", say("calendar-file-older", &[("files", names.join(", "))]));
    if crate::tell::tell(hours, notice) == crate::tell::Fate::Posted {
        sioul_sync::notify::teller().flush(std::time::Duration::from_secs(5));
    }
}

/// The window's pictures and the demo (SIOUL_GRAB, SIOUL_DEMO) run beside
/// each other on one made-up profile: each stays its own, neither handing
/// over nor listening.
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn alone() -> bool {
    std::env::var_os("SIOUL_GRAB").is_some() || std::env::var_os("SIOUL_DEMO").is_some()
}

#[cfg(not(any(windows, all(unix, not(target_os = "android")))))]
pub(crate) fn hand_over(_addresses: &[String], _calendars: &[std::path::PathBuf]) -> HandOver {
    HandOver::NoneOpen
}

#[cfg(not(any(windows, all(unix, not(target_os = "android")))))]
pub(crate) fn to_older(_hours: &crate::hours::Hours, _calendars: &[std::path::PathBuf]) {}

/// The token a desktop gives the program it starts, on Wayland, so that the
/// window it opens may come to the front (xdg-activation-v1: the launcher's
/// `XDG_ACTIVATION_TOKEN`). A second Sioul hands it on with its addresses:
/// without it, KWin keeps the first Sioul's draft behind the window you
/// clicked in (focus stealing prevention).
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn own_token() -> Option<String> {
    std::env::var("XDG_ACTIVATION_TOKEN").ok().and_then(|token| token_of(&token))
}

/// A token as it may be handed on: short, printable, without spaces (a
/// compositor's tokens are; anything else is not one).
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn token_of(text: &str) -> Option<String> {
    let token = text.trim();
    (!token.is_empty() && token.len() <= 512 && token.bytes().all(|b| b.is_ascii_graphic())).then(|| token.to_string())
}

/// The token handed by the last Sioul started after this one, waiting for
/// the window's thread (`activate_with_token`).
static TOKEN: Mutex<Option<String>> = Mutex::new(None);

/// On the window's thread, before a window opens or comes forward: the
/// token handed on, given to Qt, which hands it to the compositor at the
/// next activation (`requestActivate`) and forgets it.
fn activate_with_token() {
    let Some(token) = TOKEN.lock().ok().and_then(|mut token| token.take()) else { return };
    #[cfg(all(unix, not(target_os = "android")))]
    if let Ok(token) = std::ffi::CString::new(token) {
        // SAFETY: `token` is a C string alive for the call, which copies it;
        // on the window's thread, where Qt reads the variable (qputenv takes
        // Qt's lock on the environment).
        unsafe { crate::sioul_set_activation_token(token.as_ptr()) };
    }
    #[cfg(not(all(unix, not(target_os = "android"))))]
    let _ = token;
}

/// What a second Sioul asks the first, one line of JSON. Calendar files
/// alone go without "open": a Sioul older than them answers only "open", so
/// it ends the talk without a word (`HandOver::Older`).
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn asked_line(addresses: &[String], calendars: &[std::path::PathBuf], token: Option<String>) -> String {
    let mut asked = serde_json::json!({ "activation": token });
    if !addresses.is_empty() || calendars.is_empty() {
        asked["open"] = serde_json::json!(addresses);
    }
    if !calendars.is_empty() {
        asked["calendar"] = serde_json::json!(calendars.iter().map(|p| p.display().to_string()).collect::<Vec<_>>());
    }
    format!("{asked}\n")
}

/// What the first Sioul's answer comes to.
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn answered(answer: std::io::Result<String>) -> HandOver {
    match answer {
        Ok(answer) if answer.trim() == "ok" => HandOver::Taken,
        // The talk ended without "ok": a Sioul that does not know what was asked.
        Ok(_) => HandOver::Older,
        // An open Sioul that does not answer (frozen): this one opens all the same.
        Err(_) => HandOver::NoneOpen,
    }
}

/// What a second Sioul asked (one line of JSON), heard: true when this
/// Sioul takes it (it answers "ok").
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
fn take_asked(line: &str, heard: &impl Fn(Vec<String>, Vec<std::path::PathBuf>, Option<String>)) -> bool {
    let asked: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    let addresses: Vec<String> = asked["open"]
        .as_array()
        .map(|all| all.iter().filter_map(|a| a.as_str()).filter(|a| sioul_core::mailto::is_mailto(a)).map(str::to_string).collect())
        .unwrap_or_default();
    // Calendar files: absolute paths of files, read by the window as a megabyte at most (`calendarfile`).
    let calendars: Vec<std::path::PathBuf> = asked["calendar"].as_array().map(|all| all.iter().filter_map(|a| a.as_str()).map(std::path::PathBuf::from).filter(|p| p.is_absolute()).take(20).collect()).unwrap_or_default();
    if asked.get("open").is_some() || !calendars.is_empty() {
        heard(addresses, calendars, asked["activation"].as_str().and_then(token_of));
        return true;
    }
    false
}

#[cfg(all(unix, not(target_os = "android")))]
fn hand_over_at(path: &std::path::Path, addresses: &[String], calendars: &[std::path::PathBuf], token: Option<String>) -> HandOver {
    use std::io::{BufRead, BufReader, Write};
    let Ok(mut stream) = std::os::unix::net::UnixStream::connect(path) else { return HandOver::NoneOpen };
    let wait = Some(std::time::Duration::from_secs(5));
    let _ = stream.set_read_timeout(wait);
    let _ = stream.set_write_timeout(wait);
    if stream.write_all(asked_line(addresses, calendars, token).as_bytes()).is_err() {
        return HandOver::NoneOpen;
    }
    let mut answer = String::new();
    answered(BufReader::new(stream).read_line(&mut answer).map(|_| answer))
}

/// What other starts handed while this one's store was not open yet (the
/// screen before the window): kept in memory, handed once it is (`release`).
type Heard = (Vec<String>, Vec<std::path::PathBuf>, Option<String>);
static HELD: Mutex<Option<Vec<Heard>>> = Mutex::new(None);

/// From now until `release`, what other starts hand waits in memory.
pub(crate) fn hold() {
    if let Ok(mut held) = HELD.lock() {
        *held = Some(Vec::new());
    }
}

/// What other starts handed meanwhile, handed now that the store is open.
pub(crate) fn release() {
    let held = HELD.lock().ok().and_then(|mut held| held.take()).unwrap_or_default();
    for (addresses, calendars, token) in held {
        heard(addresses, calendars, token);
    }
}

/// What a start after this one handed: its addresses become drafts, its
/// calendar files are read, a plain start brings this window forward.
fn heard(addresses: Vec<String>, calendars: Vec<std::path::PathBuf>, token: Option<String>) {
    if let Ok(mut held) = HELD.lock()
        && let Some(waiting) = held.as_mut()
    {
        waiting.push((addresses, calendars, token));
        return;
    }
    if let (Some(token), Ok(mut waiting)) = (token, TOKEN.lock()) {
        *waiting = Some(token);
    }
    if !calendars.is_empty() {
        crate::calendarfile::hand(&calendars);
        if addresses.is_empty() {
            return;
        }
    }
    if addresses.is_empty() {
        let window = WINDOW.lock().ok().and_then(|w| w.clone());
        if let Some(qt) = window {
            // A reminder's "Open" with nothing to open: the window brought forward.
            let _ = qt.queue(|mut sioul| {
                activate_with_token();
                sioul.as_mut().reminder_opened(QString::default(), QString::default(), QString::default());
            });
        }
    } else {
        hand(&addresses);
    }
}

/// The first Sioul of this profile listens for those started after it: their
/// `mailto:` addresses become drafts here, a plain start brings this window
/// forward. A socket left by a Sioul that ended is replaced. False when
/// another Sioul of this profile listens there already (started at the same
/// instant): this one hands over to it.
#[cfg(any(windows, all(unix, not(target_os = "android"))))]
pub(crate) fn listen() -> bool {
    if alone() {
        return true;
    }
    let Some(path) = place() else { return true };
    match listen_at(&path, heard) {
        Ok(()) => {
            #[cfg(unix)]
            if let Ok(mut listening) = LISTENING.lock() {
                *listening = Some(path);
            }
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => false,
        Err(e) => {
            eprintln!("Sioul: {}: {e}; another Sioul started now would open beside this one.", sioul_core::logline::file(&path));
            true
        }
    }
}

#[cfg(not(any(windows, all(unix, not(target_os = "android")))))]
pub(crate) fn listen() -> bool {
    true
}

/// The socket this Sioul listens on, if it does.
#[cfg(all(unix, not(target_os = "android")))]
static LISTENING: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// Sioul ends: its socket goes with it, so that the next start does not knock there.
pub(crate) fn stop_listening() {
    #[cfg(all(unix, not(target_os = "android")))]
    if let Some(path) = LISTENING.lock().ok().and_then(|mut listening| listening.take()) {
        let _ = crate::files::remove_file(path);
    }
}

#[cfg(all(unix, not(target_os = "android")))]
fn listen_at(path: &std::path::Path, heard: impl Fn(Vec<String>, Vec<std::path::PathBuf>, Option<String>) + Send + 'static) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent)?;
    }
    let listener = match UnixListener::bind(path) {
        Ok(listener) => listener,
        // Left by a Sioul that ended: nobody answers there.
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && UnixStream::connect(path).is_err() => {
            crate::files::remove_file(path)?;
            UnixListener::bind(path)?
        }
        Err(e) => return Err(e),
    };
    crate::spawn_named("window-socket", move || {
        for stream in listener.incoming().filter_map(Result::ok) {
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut line = String::new();
            // One line of JSON, never more than 64 KB.
            if BufReader::new((&stream).take(64 * 1024)).read_line(&mut line).is_err() {
                continue;
            }
            if take_asked(&line, &heard) {
                let _ = (&stream).write_all(b"ok\n");
            }
        }
    });
    Ok(())
}

/// Windows' named pipes, as kernel32 and user32 declare them (namedpipeapi.h, winbase.h, winuser.h).
#[cfg(windows)]
mod pipe {
    pub(super) type Handle = *mut std::ffi::c_void;
    pub(super) const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    pub(super) const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    /// Byte mode, blocking (PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT, all 0), and no other computer.
    pub(super) const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
    pub(super) const PIPE_UNLIMITED_INSTANCES: u32 = 255;
    pub(super) const ERROR_ACCESS_DENIED: i32 = 5;
    pub(super) const ERROR_BROKEN_PIPE: i32 = 109;
    pub(super) const ERROR_PIPE_BUSY: i32 = 231;
    pub(super) const ERROR_PIPE_CONNECTED: i32 = 535;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;

    #[link(name = "kernel32")]
    // SAFETY: kernel32's own, as namedpipeapi.h and winbase.h declare them.
    unsafe extern "system" {
        pub(super) fn CreateNamedPipeW(name: *const u16, open_mode: u32, pipe_mode: u32, instances: u32, out_size: u32, in_size: u32, timeout: u32, security: *mut std::ffi::c_void) -> Handle;
        pub(super) fn ConnectNamedPipe(pipe: Handle, overlapped: *mut std::ffi::c_void) -> i32;
        pub(super) fn GetNamedPipeServerProcessId(pipe: Handle, id: *mut u32) -> i32;
        pub(super) fn GetNamedPipeServerSessionId(pipe: Handle, id: *mut u32) -> i32;
        pub(super) fn ProcessIdToSessionId(process: u32, session: *mut u32) -> i32;
        pub(super) fn GetCurrentProcessId() -> u32;
        pub(super) fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut std::ffi::c_void, disposition: u32, flags: u32, template: Handle) -> Handle;
        fn ReadFile(file: Handle, buffer: *mut u8, length: u32, read: *mut u32, overlapped: *mut std::ffi::c_void) -> i32;
        fn WriteFile(file: Handle, buffer: *const u8, length: u32, written: *mut u32, overlapped: *mut std::ffi::c_void) -> i32;
        fn FlushFileBuffers(file: Handle) -> i32;
    }

    /// One end of the pipe, closed when dropped: read and written as a stream
    /// (a named pipe is no file of Sioul's, and goes around the store's door).
    pub(super) struct Pipe(std::os::windows::io::OwnedHandle);

    impl Pipe {
        pub(super) fn raw(&self) -> Handle {
            std::os::windows::io::AsRawHandle::as_raw_handle(&self.0)
        }

        /// A handle the system gave, or its error.
        fn of(handle: Handle) -> std::io::Result<Pipe> {
            // INVALID_HANDLE_VALUE: -1.
            if handle as isize == -1 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: a handle the system just gave this process, owned from now on and closed once.
            Ok(Pipe(unsafe { std::os::windows::io::FromRawHandle::from_raw_handle(handle) }))
        }

        /// The client's end of the pipe named `name` (UTF-16, ending with a zero).
        pub(super) fn open(name: &[u16]) -> std::io::Result<Pipe> {
            // SAFETY: `name` ends with a zero and outlives the call; no security attributes, no template.
            Pipe::of(unsafe { CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null_mut(), OPEN_EXISTING, 0, std::ptr::null_mut()) })
        }
    }

    impl std::io::Read for &Pipe {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let mut read = 0u32;
            let length = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
            // SAFETY: the pipe's handle, alive with `self`; `buffer` holds `length` bytes at least.
            if unsafe { ReadFile(self.raw(), buffer.as_mut_ptr(), length, &mut read, std::ptr::null_mut()) } != 0 {
                return Ok(read as usize);
            }
            let e = std::io::Error::last_os_error();
            // The other end closed: the end of the stream.
            if e.raw_os_error() == Some(ERROR_BROKEN_PIPE) { Ok(0) } else { Err(e) }
        }
    }

    impl std::io::Read for Pipe {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            (&*self).read(buffer)
        }
    }

    impl std::io::Write for &Pipe {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let mut written = 0u32;
            let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            // SAFETY: as in `read`; `bytes` holds `length` bytes at least.
            if unsafe { WriteFile(self.raw(), bytes.as_ptr(), length, &mut written, std::ptr::null_mut()) } != 0 { Ok(written as usize) } else { Err(std::io::Error::last_os_error()) }
        }

        /// Waits until the other end has read what was written.
        fn flush(&mut self) -> std::io::Result<()> {
            // SAFETY: the pipe's handle, alive with `self`.
            if unsafe { FlushFileBuffers(self.raw()) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
        }
    }

    impl std::io::Write for Pipe {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            (&*self).write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            (&*self).flush()
        }
    }

    #[link(name = "user32")]
    // SAFETY: user32's own, as winuser.h declares it.
    unsafe extern "system" {
        pub(super) fn AllowSetForegroundWindow(process: u32) -> i32;
    }

    /// A name as Windows takes it: UTF-16, ending with a zero.
    pub(super) fn wide(path: &std::path::Path) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    /// One instance of the pipe, waiting for the next Sioul; the first one
    /// only when no other process made the pipe (`first`).
    pub(super) fn instance(name: &[u16], first: bool) -> std::io::Result<Pipe> {
        let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        // SAFETY: `name` ends with a zero and outlives the call; no security
        // attributes (the user's default: the pipe is theirs, others may only read).
        Pipe::of(unsafe { CreateNamedPipeW(name.as_ptr(), mode, PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 4096, 64 * 1024, 0, std::ptr::null_mut()) })
    }
}

/// On Windows: the first Sioul answers on its named pipe (`place`). Its
/// first instance is made here, at once, and only if no other process made
/// the pipe: else another Sioul of this profile listens there already
/// (`AddrInUse`). Each Sioul that knocks is heard on a thread of its own,
/// the next instance made first, so that a second knock never finds the pipe
/// gone and opens a window beside this one.
#[cfg(windows)]
fn listen_at(path: &std::path::Path, heard: impl Fn(Vec<String>, Vec<std::path::PathBuf>, Option<String>) + Send + Sync + 'static) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Read, Write};
    let name = pipe::wide(path);
    let first = match pipe::instance(&name, true) {
        Ok(first) => first,
        Err(e) if e.raw_os_error() == Some(pipe::ERROR_ACCESS_DENIED) => return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, e)),
        Err(e) => return Err(e),
    };
    let heard = std::sync::Arc::new(heard);
    crate::spawn_named("window-pipe", move || {
        let mut waiting = first;
        loop {
            // SAFETY: the pipe's own handle, alive with `waiting`; no overlapped (blocking).
            let connected = unsafe { pipe::ConnectNamedPipe(waiting.raw(), std::ptr::null_mut()) } != 0 || std::io::Error::last_os_error().raw_os_error() == Some(pipe::ERROR_PIPE_CONNECTED);
            let next = match pipe::instance(&name, false) {
                Ok(next) => next,
                Err(e) => {
                    eprintln!("Sioul: the pipe a second start knocks on could not be made again ({e}): another Sioul started now would open beside this one.");
                    return;
                }
            };
            let talk = std::mem::replace(&mut waiting, next);
            if !connected {
                continue;
            }
            let heard = std::sync::Arc::clone(&heard);
            crate::spawn_named("outside", move || {
                let mut line = String::new();
                // One line of JSON, never more than 64 KB.
                if BufReader::new((&talk).take(64 * 1024)).read_line(&mut line).is_err() {
                    return;
                }
                if take_asked(&line, &*heard) {
                    let _ = (&talk).write_all(b"ok\n");
                    let _ = (&talk).flush();
                }
            });
        }
    });
    Ok(())
}

/// On Windows: what a second Sioul hands to the first, on its named pipe.
/// A pipe made by a process of another session (another user's) is not
/// talked to. The first one is allowed to come to the front (Windows lets
/// only the program you just started take the focus): its window comes
/// forward instead of blinking in the taskbar. An answer waited for five
/// seconds at most, as on a socket.
#[cfg(windows)]
fn hand_over_at(path: &std::path::Path, addresses: &[String], calendars: &[std::path::PathBuf], token: Option<String>) -> HandOver {
    use std::io::{BufRead, BufReader, Write};
    let name = pipe::wide(path);
    let open = || pipe::Pipe::open(&name);
    let busy = |opened: &std::io::Result<pipe::Pipe>| matches!(opened, Err(e) if e.raw_os_error() == Some(pipe::ERROR_PIPE_BUSY));
    let mut opened = open();
    // Every instance taken by another start at this instant: waited for a moment.
    for _ in 0..10 {
        if !busy(&opened) {
            break;
        }
        // SAFETY: `name` ends with a zero and outlives the call.
        unsafe { pipe::WaitNamedPipeW(name.as_ptr(), 500) };
        opened = open();
    }
    let Ok(mut talk) = opened else { return HandOver::NoneOpen };
    let (mut theirs, mut ours, mut process) = (u32::MAX, 0u32, 0u32);
    // SAFETY: the pipe's handle, alive with `talk`; each answer written into a u32 of ours.
    let same_session = unsafe {
        pipe::GetNamedPipeServerSessionId(talk.raw(), &mut theirs) != 0 && pipe::ProcessIdToSessionId(pipe::GetCurrentProcessId(), &mut ours) != 0 && theirs == ours
    };
    if !same_session {
        eprintln!("Sioul: {} is held by a program of another session: not handed over.", sioul_core::logline::file(&path));
        return HandOver::NoneOpen;
    }
    // SAFETY: as above.
    if unsafe { pipe::GetNamedPipeServerProcessId(talk.raw(), &mut process) } != 0 {
        // SAFETY: a process id; nothing else is read.
        unsafe { pipe::AllowSetForegroundWindow(process) };
    }
    if talk.write_all(asked_line(addresses, calendars, token).as_bytes()).is_err() {
        return HandOver::NoneOpen;
    }
    let (answer, came) = std::sync::mpsc::channel();
    crate::spawn_named("outside", move || {
        let mut line = String::new();
        let _ = answer.send(BufReader::new(talk).read_line(&mut line).map(|_| line));
    });
    answered(came.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or_else(|_| Err(std::io::Error::from(std::io::ErrorKind::TimedOut))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::config::{Priority, Security};

    /// A start made while the screen before the window shows hands over to
    /// this Sioul (which listens before its store is opened), and what it
    /// handed waits in memory until the store is open: never written beside a
    /// store not open yet, never a second screen or window (review-finish G7).
    #[test]
    fn what_a_second_start_hands_during_the_screen_waits_in_memory() {
        hold();
        heard(vec!["mailto:someone@example.org".into()], Vec::new(), Some("token".into()));
        let waiting = HELD.lock().unwrap().as_ref().map(|held| held.iter().map(|(a, _, t)| (a.clone(), t.clone())).collect::<Vec<_>>());
        // Taken back out here rather than handed: the test writes no draft.
        *HELD.lock().unwrap() = None;
        assert_eq!(waiting, Some(vec![(vec!["mailto:someone@example.org".to_string()], Some("token".to_string()))]));
        assert!(TOKEN.lock().unwrap().is_none(), "nothing handed on before the store is open");
    }

    #[test]
    fn the_share_sheet_lists_the_most_used_addresses_first() {
        let mut config = Config::default();
        let work = Account::imap("work", "me@work.example", "imap.work.example", 993, Security::Tls, None);
        let mut home = Account::imap("home", "me.home@example.org", "imap.example.org", 993, Security::Tls, None);
        home.priority = Priority::Above;
        let mut bare = Account::imap("old", "", "imap.old.example", 993, Security::Tls, None);
        bare.address = None;
        let calendars = Account::dav("calendars", "me@dav.example", "dav.example", None, None);
        config.accounts = vec![work, home, bare, calendars];
        // Nothing sent from here yet: by priority, then the file's order; no address, its id.
        let order = |sent: &[(&str, usize)]| targets(&config, &sent.iter().map(|(id, n)| (id.to_string(), *n)).collect()).into_iter().map(|t| t.short).collect::<Vec<_>>();
        assert_eq!(order(&[]), ["me.home@example.org", "me@work.example", "old"]);
        // The most used first.
        assert_eq!(order(&[("work", 12), ("home", 3)]), ["me@work.example", "me.home@example.org", "old"]);
        assert_eq!(order(&[("old", 1)]), ["old", "me.home@example.org", "me@work.example"]);
        let first = &targets(&config, &BTreeMap::new())[0];
        assert_eq!(first.id, "home");
        assert!(first.long.contains("me.home@example.org"), "{}", first.long);
    }

    #[test]
    fn what_did_not_come_is_said() {
        let (line, problem) = arrival_line(2, &[]);
        assert!(!problem && line.contains('2'), "{line}");
        let missing = [
            ArrivedFile { name: "photo.jpg".into(), error: "Permission denied".into(), ..ArrivedFile::default() },
            ArrivedFile { name: "id_rsa".into(), ..ArrivedFile::default() },
            ArrivedFile { stopped: true, ..ArrivedFile::default() },
        ];
        let (line, problem) = arrival_line(1, &missing);
        assert!(problem && line.contains("photo.jpg (Permission denied)") && line.contains("id_rsa ("), "{line}");
        assert!(!line.contains("handed-"), "a message id left untranslated: {line}");
    }

    /// On Windows, a second `sioul-app.exe` hands what it was started with
    /// to the first on its named pipe and leaves (issue #4); a second Sioul
    /// that tries to listen on the same pipe finds the first there.
    #[cfg(windows)]
    #[test]
    fn a_second_sioul_hands_its_start_to_the_first_on_windows() {
        let path = std::path::PathBuf::from(format!(r"\\.\pipe\sioul-test-{}-{}", std::process::id(), jiff::Timestamp::now().as_nanosecond()));
        assert_eq!(hand_over_at(&path, &[], &[], None), HandOver::NoneOpen, "none open: this one opens");
        let (send, heard) = std::sync::mpsc::channel();
        let send = std::sync::Mutex::new(send);
        listen_at(&path, move |addresses, calendars: Vec<std::path::PathBuf>, token| send.lock().unwrap().send((addresses, calendars, token)).unwrap()).unwrap();
        let next = || heard.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(listen_at(&path, |_, _, _| {}).unwrap_err().kind(), std::io::ErrorKind::AddrInUse, "a second listener finds the first");
        // A plain start: the window brought forward.
        assert_eq!(hand_over_at(&path, &[], &[], None), HandOver::Taken);
        assert!(next().0.is_empty());
        // Twice in a row: the next instance was made before the first talk.
        assert_eq!(hand_over_at(&path, &["mailto:a@example.org?subject=Hi".into(), "file:///C:/Windows/win.ini".into()], &[], None), HandOver::Taken);
        assert_eq!(next().0, ["mailto:a@example.org?subject=Hi"]);
        assert_eq!(hand_over_at(&path, &[], &[], None), HandOver::Taken);
        assert!(next().0.is_empty());
    }

    #[cfg(all(unix, not(target_os = "android")))]
    #[test]
    fn a_second_sioul_hands_its_link_to_the_first() {
        let dir = std::env::temp_dir().join(format!("sioul-hand-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.sock");
        // None open: this one opens.
        assert_eq!(hand_over_at(&path, &["mailto:a@example.org".into()], &[], None), HandOver::NoneOpen);
        // A socket left by a Sioul that ended is replaced.
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        let (send, heard) = std::sync::mpsc::channel();
        listen_at(&path, move |addresses, calendars: Vec<std::path::PathBuf>, token| send.send((addresses, calendars, token)).unwrap()).unwrap();
        let next = || heard.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(hand_over_at(&path, &["mailto:a@example.org?subject=Hi".into()], &[], None), HandOver::Taken);
        assert_eq!(next(), (vec!["mailto:a@example.org?subject=Hi".to_string()], Vec::new(), None));
        // A plain start: nothing to write, the window brought forward.
        assert_eq!(hand_over_at(&path, &[], &[], None), HandOver::Taken);
        assert!(next().0.is_empty());
        // Only mailto: addresses are taken from another process.
        assert_eq!(hand_over_at(&path, &["file:///etc/passwd".into(), "mailto:b@example.org".into()], &[], None), HandOver::Taken);
        assert_eq!(next().0, ["mailto:b@example.org"]);
        // The desktop's activation token goes with the link, so that its
        // draft may come to the front; what is not a token stays behind.
        assert_eq!(hand_over_at(&path, &["mailto:c@example.org".into()], &[], Some("kwin-1234_abcd".into())), HandOver::Taken);
        assert_eq!(next(), (vec!["mailto:c@example.org".to_string()], Vec::new(), Some("kwin-1234_abcd".to_string())));
        assert_eq!(hand_over_at(&path, &[], &[], Some("two words\n".into())), HandOver::Taken);
        assert_eq!(next(), (Vec::new(), Vec::new(), None));
        // A calendar file opened (`sioul-app visit.ics`): its path, alone, without "open".
        let file = dir.join("visit.ics");
        assert_eq!(hand_over_at(&path, &[], std::slice::from_ref(&file), None), HandOver::Taken);
        assert_eq!(next(), (Vec::new(), vec![file.clone()], None));
        // A Sioul older than calendar files answers only "open": with a file alone, it is not asked to.
        let older = dir.join("older.sock");
        let (said, asked) = std::sync::mpsc::channel();
        let listener = std::os::unix::net::UnixListener::bind(&older).unwrap();
        std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            for stream in listener.incoming().filter_map(Result::ok) {
                let mut line = String::new();
                let _ = std::io::BufReader::new(&stream).read_line(&mut line);
                let open = serde_json::from_str::<serde_json::Value>(&line).unwrap_or_default().get("open").is_some();
                said.send(open).unwrap();
                if open {
                    let _ = (&stream).write_all(b"ok\n");
                }
            }
        });
        assert_eq!(hand_over_at(&older, &[], std::slice::from_ref(&file), None), HandOver::Older, "told apart: the file kept, its window brought forward, said");
        assert!(!asked.recv_timeout(std::time::Duration::from_secs(5)).unwrap());
        // A Sioul that does not answer at all (frozen) is no older one: this one opens.
        let frozen = dir.join("frozen.sock");
        let listener = std::os::unix::net::UnixListener::bind(&frozen).unwrap();
        let held = std::thread::spawn(move || {
            if let Some(stream) = listener.incoming().next() {
                std::thread::sleep(std::time::Duration::from_secs(7));
                drop(stream);
            }
        });
        assert_eq!(hand_over_at(&frozen, &[], std::slice::from_ref(&file), None), HandOver::NoneOpen);
        let _ = held.join();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
