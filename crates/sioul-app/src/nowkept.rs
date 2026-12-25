// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What now is for, kept for the window (docs/store.md, "Threads"; the rule
//! of 15 December 2026: no file, network or keyring access on the window's
//! thread).
//!
//! Making what now is for reads files: Health's meals and nights, the day's
//! changes, the settings, the pauses and changes of the hours
//! (`quiet.toml`), each device's line, the do-not-disturb state, today's
//! events. The window asked it on its own thread at each minute, at each
//! press of a pause, Do not disturb or Reachable, and at each setting of the
//! hours: about 160 `stat`s a minute there on a real profile, plus the reads
//! behind them when a file changed.
//!
//! Now a job makes it off the window's thread (`ask`, `minute`): the status
//! line's JSON (`backend::mode_json_of`) and the mode on this device
//! (`hours::mode_at`), kept in the window's `Shared` (`Keeper`), never in a
//! static. The window is handed the finished JSON (`set_mode`), and its own
//! readers of the mode (Mail's, the budgets' and the projects' area ticks,
//! the agenda's steps, Real time's end, Do not disturb "until the hours
//! end") read the kept mode (`Keeper::mode`), never the files.
//!
//! **When it is made again:** at each minute (the window's clock, as
//! before); at each change of the hours said here (a setting, a pause, Do
//! not disturb, Reachable, a meal, a review) or arriving from another device
//! (`changes::settings_arrived`); and at the end of what now is for, when it
//! falls before the next minute (`wake_at`), so that a pause or a time that
//! ends between two minutes is shown when it ends, not at the next minute.

use crate::backend::qobject::Sioul;
use crate::backend::{QtThread, Shared};
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use sioul_core::quiet::Mode;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// What now is for, as last made off the window's thread.
#[derive(Clone, Debug)]
pub(crate) struct Moment {
    /// The status line's JSON (`backend::mode_json_of`): what `set_mode` shows.
    pub(crate) json: String,
    /// What now is for on this device (`hours::mode_at`), and until when.
    pub(crate) mode: Mode,
    /// When it was made (Unix seconds).
    pub(crate) made: i64,
}

/// What now is for, kept: a field of the window's `Shared`, read on any
/// thread without any file read (a lock held only to copy an `Arc`).
#[derive(Default)]
pub(crate) struct Keeper {
    kept: Mutex<Option<Arc<Moment>>>,
    /// The minute asked since the last making: its follow-ups (Mail's ticks
    /// settled, the pages shown again when work came or went) run with the next.
    minute: AtomicBool,
    /// The end of what now is for that a thread waits for (Unix seconds; 0
    /// none): one waits at a time for one end.
    waiting: AtomicI64,
}

impl Keeper {
    /// What now is for as last made; none before the first making (the first
    /// milliseconds of a start).
    pub(crate) fn moment(&self) -> Option<Arc<Moment>> {
        self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// What now is for on this device, as last made; none before the first.
    pub(crate) fn mode(&self) -> Option<Mode> {
        self.moment().map(|moment| moment.mode.clone())
    }

    /// A new making kept, in place of the last.
    pub(crate) fn keep(&self, moment: Moment) -> Arc<Moment> {
        let moment = Arc::new(moment);
        *self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&moment));
        moment
    }
}

/// On the window's thread: `then` given what now is for on this device as
/// kept, at once. Before the first making (the first milliseconds of a
/// start), made and given on a thread of its own instead: never read here.
pub(crate) fn with_mode(shared: &Arc<Shared>, then: impl FnOnce(&Mode) + Send + 'static) {
    if let Some(mode) = shared.now_kept.mode() {
        then(&mode);
        return;
    }
    let hours = shared.hours.clone();
    crate::spawn_named("now-first", move || then(&crate::hours::mode_now(&hours)));
}

/// What now is for, made at `now` from the files (never on the window's
/// thread): the mode on this device and the status line's JSON from it.
pub(crate) fn make(hours: &crate::hours::Hours, now: &jiff::Zoned) -> Moment {
    let mode = crate::hours::mode_at(hours, now);
    let json = crate::backend::mode_json_of(hours, now, &mode);
    Moment { json, mode, made: now.timestamp().as_second() }
}

/// When to make it again before the next minute: the end of what now is for
/// when it falls within the next minute (Unix seconds), none otherwise (the
/// minute's own making comes first).
pub(crate) fn wake_at(moment: &Moment) -> Option<i64> {
    let until = moment.mode.until.as_ref()?.timestamp().as_second();
    (until > moment.made && until - moment.made <= 60).then_some(until)
}

/// What now is for made again off the window's thread, then shown: after
/// a change of the hours, a pause, Do not disturb, a setting.
pub(crate) fn ask(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    crate::backend::coalesced(shared, "mode", |s| &s.now_job, move |shared| made(&qt, shared));
}

/// The same at the window's minute, with the minute's follow-ups: Mail's
/// ticks forgotten once the hours changed (`mail::settle_mailbox_areas`),
/// the pages shown again when work came or went or the time changed.
pub(crate) fn minute(qt: &QtThread, shared: &Arc<Shared>) {
    shared.now_kept.minute.store(true, Ordering::SeqCst);
    ask(qt, shared);
}

/// The job's run: made, kept, Mail's ticks settled at the minute, a wait
/// for an end before the next minute, and the window handed the result.
fn made(qt: &QtThread, shared: &Arc<Shared>) {
    let at_minute = shared.now_kept.minute.swap(false, Ordering::SeqCst);
    let now = sioul_core::zone::now();
    let moment = make(&shared.hours, &now);
    // Mail's filter: the areas you ticked forgotten once the hours changed (a write, here, off the window's thread).
    let settled = at_minute && crate::mail::settle_mailbox_areas(&moment.mode, moment.made);
    let moment = shared.now_kept.keep(moment);
    if let Some(until) = wake_at(&moment)
        && shared.now_kept.waiting.swap(until, Ordering::SeqCst) != until
    {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("now-ends", move || {
            let left = until - jiff::Timestamp::now().as_second();
            if left > 0 {
                std::thread::sleep(std::time::Duration::from_secs(u64::try_from(left).unwrap_or(0)));
            }
            shared.now_kept.waiting.store(0, Ordering::SeqCst);
            // As at the minute: what follows a change of the time follows this one too.
            minute(&qt, &shared);
        });
    }
    let json = moment.json.clone();
    let _ = qt.queue(move |sioul| shown(sioul, &json, at_minute, settled));
}

/// What follows a making of what now is for (`shown`): the views made
/// again (the Porch and the budgets, `backend::show`), the Tasks page's
/// (`work::show_work`), the Mail page's mailbox (`mail::show_mail`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct FollowUps {
    views: bool,
    work: bool,
    mail: bool,
}

/// What follows the status line `line` made after `before`: nothing but
/// at the minute; then the views when the line changed (the budgets' filter
/// and the mailbox's follow the hours too: admin's to leisure leaves the
/// quiet as it was), the Tasks page too when work came or went, and the
/// mailbox, when open, after its areas were forgotten (`settled`) or the time
/// changed. Never the mailbox together with the views: the views' job asks
/// it itself once the Porch is made (`backend::show`), so a second one at
/// once made the mailbox twice a minute with Mail open (perf plan of 24
/// December 2026, change 2).
fn follow_ups(before: &str, line: &str, minute: bool, settled: bool, mailbox_open: bool) -> FollowUps {
    if !minute {
        return FollowUps::default();
    }
    if before == line {
        return FollowUps { mail: settled && mailbox_open, ..FollowUps::default() };
    }
    let quiet = |json: &str| json.contains("\"quiet\":true");
    FollowUps { views: true, work: quiet(before) != quiet(line), mail: false }
}

/// On the window's thread: the JSON made shown, and at the minute what
/// follows it (as `refresh_mode` did there, `follow_ups`): nothing read here.
fn shown(mut sioul: Pin<&mut Sioul>, line: &str, minute: bool, settled: bool) {
    let before = sioul.as_ref().mode().to_string();
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    let mailbox_open = shared.open_mailbox.lock().is_ok_and(|o| o.is_some());
    if before != line {
        sioul.as_mut().set_mode(QString::from(line));
    }
    let then = follow_ups(&before, line, minute, settled, mailbox_open);
    if then.views {
        crate::backend::show(&qt, &shared);
    }
    if then.work {
        crate::work::show_work(&qt, &shared);
    }
    if then.mail {
        crate::mail::show_mail(&qt, &shared);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::quiet::Overrides;

    /// What follows the minute's making (`follow_ups`): never the mailbox
    /// with the views, which bring it; the mailbox alone when the line stayed
    /// and its areas were forgotten; nothing but at the minute.
    #[test]
    fn the_minute_never_makes_the_mailbox_beside_the_views() {
        let (admin, leisure, evening) = (r#"{"quiet":false,"label":"admin"}"#, r#"{"quiet":false,"label":"leisure"}"#, r#"{"quiet":true,"label":"evening"}"#);
        for (before, line) in [(admin, admin), (admin, leisure), (leisure, evening), (evening, admin)] {
            for (minute, settled, open) in (0..8).map(|n| (n & 1 == 1, n & 2 == 2, n & 4 == 4)) {
                let then = follow_ups(before, line, minute, settled, open);
                assert!(!(then.views && then.mail), "{before} {line} {minute} {settled} {open}: {then:?}");
                if !minute {
                    assert_eq!(then, FollowUps::default());
                }
            }
        }
        let none = FollowUps::default();
        assert_eq!(follow_ups(admin, leisure, true, false, true), FollowUps { views: true, ..none }, "another time: the views, which bring the mailbox");
        assert_eq!(follow_ups(leisure, evening, true, false, true), FollowUps { views: true, work: true, ..none }, "work went: the Tasks page too");
        assert_eq!(follow_ups(admin, admin, true, true, true), FollowUps { mail: true, ..none }, "the areas forgotten, the line as it was: the mailbox alone");
        assert_eq!(follow_ups(admin, admin, true, true, false), none, "Mail not open");
        assert_eq!(follow_ups(admin, leisure, false, true, true), none, "not the minute");
    }

    /// The premise of `follow_ups`: the views' job, once its Porch and budgets
    /// are made (`compute`), asks the mailbox itself.
    #[test]
    fn the_views_job_ends_with_the_mailbox() {
        let backend = include_str!("backend.rs");
        let start = backend.find("pub(crate) fn show(qt: &QtThread, shared: &Arc<Shared>) {").expect("backend::show");
        let body = &backend[start..start + backend[start..].find("\n}\n").expect("its end")];
        let computed = body.find("let views = compute(shared, &porch_made);").expect("the views made");
        assert!(body[computed..].contains("mail::show_mail(&qt, shared);"), "the mailbox after the views: {body}");
    }

    /// The window's readers of what now is for read what was kept: no file
    /// opened, asked or written on the window's thread, however often asked
    /// (audit #3: about 160 `stat`s a minute there before).
    #[test]
    fn the_window_reads_what_now_is_for_without_any_file() {
        sioul_core::config::stand_ins_only();
        let keeper = Keeper::default();
        let now = sioul_core::zone::now();
        keeper.keep(make(&crate::hours::Hours::default(), &now));
        let window = std::thread::spawn(move || {
            sioul_core::sealed::mark_window_thread();
            let before = sioul_core::sealed::window_reads();
            for _ in 0..200 {
                let moment = keeper.moment().expect("kept");
                assert!(!moment.json.is_empty());
                let _ = keeper.mode().expect("kept").until;
            }
            let after = sioul_core::sealed::window_reads();
            sioul_core::sealed::unmark_window_thread();
            (before, after)
        });
        let (before, after) = window.join().unwrap();
        assert_eq!(before, after, "the window's thread asked nothing of the disk or the stores");
    }

    /// A pause pressed (the hours' changes, `quiet.toml`) is in the next
    /// making, and ended, it is gone from the one after: what the window is
    /// handed follows the file as `mode_json` read it on the window's thread.
    #[test]
    fn what_now_is_for_follows_a_pause_pressed_and_ended() {
        sioul_core::config::stand_ins_only();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::everywhere::files_cleared();
        let keeper = Keeper::default();
        let stamp = jiff::Timestamp::now().as_second();
        let mut overrides = Overrides { paused_since: Some(stamp - 60), ..Overrides::default() };
        overrides.save(&Overrides::default_path()).unwrap();
        let paused = keeper.keep(make(&crate::hours::Hours::default(), &sioul_core::zone::now()));
        assert!(paused.mode.paused(), "the pause pressed is in the making");
        let said: serde_json::Value = serde_json::from_str(&paused.json).unwrap();
        assert_eq!(said["reason"], serde_json::to_value(sioul_core::quiet::Reason::Paused).unwrap(), "and in the JSON the window is handed");
        overrides.paused_ended = Some(stamp);
        overrides.save(&Overrides::default_path()).unwrap();
        let back = keeper.keep(make(&crate::hours::Hours::default(), &sioul_core::zone::now()));
        assert!(!back.mode.paused(), "the pause ended is gone from the next making");
        assert!(!keeper.mode().unwrap().paused(), "and from what the window reads");
        crate::everywhere::files_cleared();
    }

    /// Made at each minute, and at an end that comes before the next one:
    /// an end within the minute is waited for, a later one or none is the
    /// next minute's.
    #[test]
    fn an_end_before_the_next_minute_is_waited_for() {
        let now: jiff::Zoned = "2026-10-05T16:59:30[Europe/Paris]".parse().unwrap();
        let config = sioul_core::config::Config::default();
        let mut mode = sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &Overrides::default(), &sioul_core::quiet::Blocks::default(), &now);
        let mut at = |until: &str| {
            mode.until = Some(until.parse().unwrap());
            Moment { json: String::new(), mode: mode.clone(), made: now.timestamp().as_second() }
        };
        assert_eq!(wake_at(&at("2026-10-05T17:00:00[Europe/Paris]")), Some(now.timestamp().as_second() + 30));
        assert_eq!(wake_at(&at("2026-10-05T17:05:00[Europe/Paris]")), None, "the minutes' making comes first");
        assert_eq!(wake_at(&at("2026-10-05T16:59:00[Europe/Paris]")), None, "an end past is no wait");
    }

    /// The window's own paths never make what now is for on its thread: no
    /// `mode_json()` inside a closure queued to the window (they run on its
    /// thread), none in `refresh_mode`, and the window's tick of the areas
    /// reads the kept mode (audit #3's source test).
    #[test]
    fn the_window_s_paths_never_make_what_now_is_for() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in ["backend.rs", "changes.rs", "everywhere.rs", "mail.rs", "health.rs", "pauses.rs", "reviews.rs"] {
            let text = std::fs::read_to_string(dir.join(file)).unwrap();
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            assert!(!text.contains("set_mode(QString::from(&mode_json()))") && !text.contains("set_mode(QString::from(&crate::backend::mode_json()))") && !text.contains("set_mode(cxx_qt_lib::QString::from(&crate::backend::mode_json()))"), "{file} makes the mode where it shows it");
            assert!(!text.contains("let mode = mode_json();") && !text.contains("let mode = crate::backend::mode_json();"), "{file} makes the mode to hand it to the window");
        }
        let backend = std::fs::read_to_string(dir.join("backend.rs")).unwrap();
        let refresh = backend.split("fn refresh_mode(mut self: Pin<&mut Self>)").nth(1).and_then(|rest| rest.split("\n    fn ").next()).unwrap();
        assert!(!refresh.contains("mode_json") && !refresh.contains("hours::mode_at") && !refresh.contains("settle_mailbox_areas"), "refresh_mode makes the mode on the window's thread");
        assert!(refresh.contains("crate::nowkept::minute("), "refresh_mode asks the minute's making");
        for invokable in ["fn tick_mail_areas(self: Pin<&mut Self>", "fn tick_budget_areas(self: Pin<&mut Self>", "fn tick_project_areas(self: Pin<&mut Self>", "fn step_areas_as_hours(self: Pin<&mut Self>"] {
            let body = backend.split(invokable).nth(1).and_then(|rest| rest.split("\n    fn ").next()).unwrap();
            assert!(!body.contains("hours::mode_at") && !body.contains("hours::mode_now"), "{invokable} makes the mode on the window's thread");
        }
    }
}
