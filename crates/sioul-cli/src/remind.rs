// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul remind`: reminders before dates (docs/reminders.md), listed, or told
//! with Sioul's window closed (`--watch`, started with the session when asked
//! on the Parameters page). The window tells the same ones; each is marked
//! when told, so it is told once, whichever runs.

use crate::Session;
use sioul_core::config::{self, Config};
use sioul_core::reminders;

/// This device's log of what was said of reminders, which every device
/// reads (`sioul_core::remindlog`), in the notices' folder the sharing carries.
pub(crate) fn log() -> sioul_core::remindlog::Log {
    sioul_core::remindlog::Log::new(&sioul_core::notices::folder(), &sioul_sync::share::Here::load(&config::state_dir()).id)
}

/// What comes in the next two weeks, with what was told already.
pub(crate) fn list(s: &Session) -> Result<(), String> {
    let now = sioul_core::zone::now();
    let (all, _) = reminders::gather(&s.config, &s.tr, &now);
    let stamp = now.timestamp().as_second();
    let dir = reminders::told_dir();
    let said = log().read();
    let coming: Vec<&reminders::Reminder> = all.iter().filter(|r| r.until > stamp && r.at < stamp + 14 * 86_400).collect();
    if coming.is_empty() {
        println!("{}", s.tr.text("remind-nothing", None));
    }
    for reminder in coming {
        let at = jiff::Timestamp::from_second(reminder.at).map(|t| t.to_zoned(now.time_zone().clone())).map_err(|e| e.to_string())?;
        let told = if reminders::quiet(&dir, &said, &reminder.key, stamp) { format!(" ({})", s.tr.text("remind-told", None)) } else { String::new() };
        // Titles of tasks, events and mail: one line each, never a terminal's escape sequences.
        println!("{}{told}\n    {}{}", s.tr.date(&at, true), crate::one_line(&reminder.title), if reminder.body.is_empty() { String::new() } else { format!(" — {}", crate::one_line(&reminder.body)) });
    }
    Ok(())
}

/// Stays open: each minute, what is due becomes one notice, as the window
/// tells it (docs/notifications.md), with neither buttons nor a click of its
/// own (a click brings Sioul's window forward, where one runs). One
/// at a time: a second `sioul remind --watch` leaves at once. Started for
/// the session (`--session`: the entry of reminders with the window closed),
/// it leaves once that entry is gone, with 0, which nothing starts again.
/// Its program followed (mcp/follow.rs): an install's new program takes its
/// place within a minute, the same process going on (TODO §4, 10 November
/// 2026: an install left the old program running until the session ended).
pub(crate) fn watch(s: &Session, for_session: bool) -> Result<(), String> {
    if for_session && !wanted() {
        return Ok(());
    }
    let lock_path = config::state_dir().join("remind.lock");
    crate::files::create_dir_all(config::state_dir()).map_err(|e| e.to_string())?;
    let lock = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path).map_err(|e| format!("{}: {e}", lock_path.display()))?;
    // Held as long as the process lives; let go when it runs a new program
    // in its place (the descriptor closes on exec), which takes it again.
    if lock.try_lock().is_err() {
        println!("{}", s.tr.text("remind-running", None));
        return Ok(());
    }
    // Its number, for the window to stop it when asked.
    let _ = crate::files::write(config::state_dir().join("remind.pid"), std::process::id().to_string());
    println!("{}", s.tr.text("remind-watching", None));
    let dir = reminders::told_dir();
    let mut forgotten_on = None;
    let mut follow = crate::mcp::follow::Follow::start();
    // The end of relevance each reminder had when it first waited, by its notice's key.
    let mut relevant: Vec<(String, i64)> = Vec::new();
    // The entry read again only when it changed: one `stat` every five seconds otherwise.
    let mut entry = reminders::EntryLook::default();
    let window_lock = reminders::window_lock();
    loop {
        // A window of this profile runs: it tells the reminders itself (`remind::tick`, the same
        // marks, told once whichever tells), and this watcher, there for the window closed, waits.
        if reminders::window_alive(&window_lock) {
            // Waited for on a thread of its own, blocked on the window's lock: nothing asked of
            // the disk meanwhile, and the watcher takes over the moment the window lets it go.
            let gone = reminders::window_gone(window_lock.clone());
            if !wait_for(&mut entry, &mut follow, for_session, &gone, None) {
                return Ok(());
            }
            continue;
        }
        // Read again each time: settings, tasks and events change while it runs.
        let config = Config::load(&s.config_path).unwrap_or_default();
        let now = sioul_core::zone::now();
        if forgotten_on != Some(now.date()) {
            reminders::forget_old(&dir);
            forgotten_on = Some(now.date());
        }
        // What holds now, as the matrix of what reaches you says, its layers read
        // from their files: today's slots of time for you, do-not-disturb.
        // The three dates are the reminders' again from this device's first minute (design §14, step 5).
        sioul_core::wiring::engine::dates_back_since();
        let (all, holds) = reminders::gather(&config, &s.tr, &now);
        let stamp = now.timestamp().as_second();
        // On this device: a work date waits where work does not come (docs/areas.md, "What each device is for").
        let holds = holds.on(&sioul_sync::dispatch::Known::read(&config, &config::state_dir(), stamp).lines_for_dates());
        let moment = sioul_core::notice::moment_from_files(&config, &now, present());
        relevant.retain(|(_, at)| *at > stamp);
        let log = log();
        for reminder in reminders::due(all, &dir, &log.read(), stamp, &holds) {
            // As the window tells it (docs/notifications.md), without its buttons: nothing here opens a thing.
            let mut notice = reminder.notice("");
            let key = notice.key();
            notice.relevant = relevant.iter().find(|(k, _)| *k == key).map(|(_, at)| *at);
            let told = sioul_core::notice::told(Some(reminders::row_of(reminder.kind)));
            use sioul_core::notice::{Decision, Dropped};
            match sioul_core::notice::decide(&notice, &told, moment, config.notices.minutes(), stamp) {
                // Marked told as it goes: whichever of this and the window posts it, once.
                Decision::Post(shape) => {
                    if reminders::mark_told(&dir, &log, &reminder.key, Some(reminder.until), stamp) {
                        sioul_sync::notify::teller().post(notice, shape, "", None);
                    }
                }
                // Nobody at the computer, a pause, do-not-disturb: offered again each minute while worth telling.
                Decision::Wait(at) => {
                    if !relevant.iter().any(|(k, _)| *k == key) {
                        relevant.push((key, at));
                    }
                }
                Decision::Drop(Dropped::NotTold | Dropped::NotOurs) => {}
                // No longer worth telling: marked so, without a word.
                Decision::Drop(_) => {
                    reminders::mark_told(&dir, &log, &reminder.key, Some(reminder.until), stamp);
                }
            }
        }
        // A window started meanwhile is seen at the next minute (the marks keep each reminder told once).
        let (_never, idle) = std::sync::mpsc::channel::<()>();
        if !wait_for(&mut entry, &mut follow, for_session, &idle, Some(12)) {
            return Ok(());
        }
    }
}

/// Its program and its entry looked at every five seconds, until `ended`
/// says (the window gone: the watcher takes over at once), or after `turns`
/// of them (a minute: twelve). False when the watcher is no longer wanted.
fn wait_for(entry: &mut reminders::EntryLook, follow: &mut Option<crate::mcp::follow::Follow>, for_session: bool, ended: &std::sync::mpsc::Receiver<()>, turns: Option<usize>) -> bool {
    let mut turn = 0;
    loop {
        match ended.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) if turns.is_none() => return true,
            _ => {}
        }
        if for_session && !entry.wanted() {
            return false;
        }
        if let Some(follow) = follow.as_mut() {
            follow.step(None, |said| eprintln!("sioul remind: {said}."));
        }
        turn += 1;
        if turns.is_some_and(|turns| turn >= turns) {
            return true;
        }
    }
}

/// Whether someone is at this computer now, as its session says (input in the
/// last ten minutes, its session unlocked: `sioul_sync::power`), unknown
/// counting as someone; the reading thread started at the first ask.
pub(crate) fn present() -> bool {
    sioul_sync::power::watch();
    sioul_sync::power::present_since(sioul_sync::power::kept_session(), None).unwrap_or(true)
}

/// Whether reminders still come with the window closed: their entry is
/// there, and the desktop did not turn it off (`reminders::watcher_wanted`).
fn wanted() -> bool {
    reminders::watcher_wanted()
}
