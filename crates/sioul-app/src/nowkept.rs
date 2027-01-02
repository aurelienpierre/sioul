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
    /// What the views read of the moment at their last making (`ViewsMoment`):
    /// kept by the views' job (`views_made`), never by the minute, which makes
    /// them again only when it changed or their last ask grew old (`views_due`).
    views: Mutex<Option<ViewsMoment>>,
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

    /// The views made with `moment` (`backend::compute`, as it reads what now
    /// is for), now: what the minute compares with (review 44, R44-3: the
    /// minute kept its own, so the first minute after every start, and the one
    /// after any other making, made them again for nothing).
    pub(crate) fn views_made(&self, moment: ViewsMoment) {
        *self.views.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(moment);
    }

    /// Whether the minute, at the moment `now`, makes the views again
    /// (`views_due`), their last ask at `asked` (ms, `changes::Asked::views_at`):
    /// nothing kept, nothing replaced.
    pub(crate) fn views_due(&self, now: &ViewsMoment, asked: i64) -> bool {
        let kept = self.views.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        views_due(kept.as_ref(), now, asked, jiff::Timestamp::now().as_millisecond())
    }
}

/// How long the views go at most without a making while the window shows
/// and the minute runs (`views_due`): the bound on what reaches the Porch,
/// the budgets and the mailbox without a word of its own (a refusal another
/// process's sync kept, the AI's readings of a shielded address, the
/// folders' names, a write of the people let through by an agent). Five
/// minutes: a fifth of the makings before change 3, and the bound the mail
/// reports already keep where an account is fetched (`backend::VIEWS_AGAIN`).
pub(crate) const VIEWS_AT_MOST: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// Whether the minute makes the views again (`at`: now, ms): none made yet,
/// what they read of the moment moved since their last making (`last`), or
/// their last ask (`asked`, ms: `backend::show`, a mail report's gathering)
/// is `VIEWS_AT_MOST` old. Counted from the ask, not from a making's end: on a
/// phone's return the making `back_here` asked runs for seconds before it
/// keeps its moment, and the minute right after it made the views a second
/// time (review 46, R46-4). A clock gone back is no age.
pub(crate) fn views_due(last: Option<&ViewsMoment>, now: &ViewsMoment, asked: i64, at: i64) -> bool {
    let most = i64::try_from(VIEWS_AT_MOST.as_millis()).unwrap_or(i64::MAX);
    last.is_none_or(|moment| moment != now || at.saturating_sub(asked) >= most)
}

/// What the Porch, the budgets and the mailbox read of the moment: the
/// minute makes the views again only when it changed since their last
/// making (perf plan of 24 December 2026, change 3), or that making is
/// `VIEWS_AT_MOST` old, where it made them whenever the status line's words
/// changed, which they did every minute. What they read beside the moment
/// is told as it changes and asks them then: mail come (an account's
/// report); a kind written here or elsewhere (`changes::remade`, and in this
/// process `changes::Heard::views` for the ties, the address book and the
/// persons, whose writers ask nothing); a project's routes tied again
/// (`backend::retie_project`); the people let through and the notices'
/// words brought beside the window (`changes::brought`, its views' stamp).
/// Anything else waits for `VIEWS_AT_MOST` at most (review 44, R44-1). The
/// minute's own tick (`backend`, the plan's clock) still makes them for a
/// one-time code past its time, a new day and a time zone that turned.
/// Each part, and what reads it:
/// - `date`: the budgets' books, money lines, page and declared line
///   (`movements::books`, `join_mails`, `budgets_page`, `books::overview_line`),
///   the days the Porch, the mailbox and « until » words say (`tr.when`,
///   `day_title`, `quiet::until_text`).
/// - `hour`: what slides with the clock between two of those parts: an
///   address's first fortnight on the Porch and in the money lines
///   (`porch::gather_timed`'s `since`), the mailbox's two-week windows: they
///   follow within `VIEWS_AT_MOST`, or at the next mail come.
/// - `mode`: what now is for on this device (`hours::mode_at`), whole: the
///   matrix's column, a project's mail among people asleep (`sleeps`), the
///   Porch opened in a quiet time, the addresses read on another device
///   (`mail::read_here_only`), the mailbox's areas and its « rests until »
///   line, the budgets' filter by the hours, and their « until » and « back ».
/// - `attention`: the matrix's moment (`hours::attention_at`), whole: a slot
///   for you, do-not-disturb, Free time's « Nothing at all », Reachable and
///   its end, the Porch resting after a pause (`holds.porch_rests`), the
///   time's span, a gathered time; what `attention::Attention::mail` filters by.
/// - `porch_window`: the Porch's own windows (`view::porch`): the closing time
///   of the window open now, and the next opening while closed.
/// - `budgets`: the budgets' filter as it would be now, the ticks that lapsed
///   let go (`payments::budget_filter_read`, never written).
/// - `held_apps`: the Porch's line on other apps, its words as they stand
///   (`appnotes::porch_line_at`): what waits until when, what came back
///   lately. Java writes the ledger and asks no views; every notification
///   rewrites it, a hold's time over writes nothing, so the line's words are
///   compared, not the file (review 46, R46-1). "" on a computer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ViewsMoment {
    date: jiff::civil::Date,
    hour: i8,
    mode: Mode,
    attention: sioul_core::attention::Now,
    porch_window: (Option<i64>, Option<i64>),
    budgets: (sioul_core::areas::Area, sioul_core::areafilter::Shown),
    held_apps: String,
}

/// `ViewsMoment` from what was read.
pub(crate) fn views_moment_of(mode: &Mode, attention: sioul_core::attention::Now, windows: &[sioul_core::window::AdminWindow], budgets: (sioul_core::areas::Area, sioul_core::areafilter::Shown), now: &jiff::Zoned) -> ViewsMoment {
    let open = sioul_core::window::current(windows, now).map(|(_, closing)| closing.timestamp().as_second());
    let next = if open.is_none() { sioul_core::window::next_opening(windows, now).map(|z| z.timestamp().as_second()) } else { None };
    ViewsMoment { date: now.date(), hour: now.hour(), mode: mode.clone(), attention, porch_window: (open, next), budgets, held_apps: String::new() }
}

/// `ViewsMoment` now, read off the window's thread (the settings, the
/// overrides, the budgets' view, the held apps' ledger; nothing written).
/// The minute and the views' job both make it here, so that the same moment
/// compares equal.
pub(crate) fn views_moment(hours: &crate::hours::Hours, mode: &Mode, now: &jiff::Zoned) -> ViewsMoment {
    let windows = crate::backend::load_config().porch_windows();
    let moment = views_moment_of(mode, crate::hours::attention_at(hours, mode, now), &windows, crate::payments::budget_filter_read(mode, now.timestamp().as_second()), now);
    ViewsMoment { held_apps: crate::appnotes::porch_line_at(now), ..moment }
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
    // What the views read of the moment, at the minute alone: made again only when it moved
    // since their last making (kept by it, `views_made`), or their last ask grew old; never
    // while a making runs, which keeps its own moment (the next minute sees it if it moved
    // since: review 46, R46-4, a phone's return made the views twice).
    let moved = at_minute && !shared.views_job.busy() && shared.now_kept.views_due(&views_moment(&shared.hours, &moment.mode, &now), shared.asked.views_at());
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
    // Where the person is, looked at and compared: Now and the plan follow when it changed or is no
    // longer sure, whichever device or program wrote it.
    if at_minute {
        crate::here::follow(qt, shared);
    }
    let json = moment.json.clone();
    let _ = qt.queue(move |sioul| shown(sioul, &json, at_minute, settled, moved));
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
/// at the minute; then the views when what they read of the moment moved
/// (`ViewsMoment`, `moved`) or work came or went, the Tasks page too when
/// work came or went, and the mailbox, when open, after its areas were
/// forgotten (`settled`). Never the mailbox together with the views: the
/// views' job asks it itself once the Porch is made (`backend::show`), so a
/// second one at once made the mailbox twice a minute with Mail open (perf
/// plan of 24 December 2026, change 2). The words of the line alone
/// changing (« until 12:00 », what comes next) make nothing again (change 3).
fn follow_ups(before: &str, line: &str, minute: bool, settled: bool, mailbox_open: bool, moved: bool) -> FollowUps {
    if !minute {
        return FollowUps::default();
    }
    let quiet = |json: &str| json.contains("\"quiet\":true");
    let work = before != line && quiet(before) != quiet(line);
    let views = moved || work;
    FollowUps { views, work, mail: !views && settled && mailbox_open }
}

/// On the window's thread: the JSON made shown, and at the minute what
/// follows it (as `refresh_mode` did there, `follow_ups`): nothing read here.
fn shown(mut sioul: Pin<&mut Sioul>, line: &str, minute: bool, settled: bool, moved: bool) {
    let before = sioul.as_ref().mode().to_string();
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    let mailbox_open = shared.open_mailbox.lock().is_ok_and(|o| o.is_some());
    if before != line {
        sioul.as_mut().set_mode(QString::from(line));
    }
    let then = follow_ups(&before, line, minute, settled, mailbox_open, moved);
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
    /// with the views, which bring it; the views only when their moment
    /// moved or work came or went; the mailbox alone when its areas were
    /// forgotten; nothing but at the minute.
    #[test]
    fn the_minute_never_makes_the_mailbox_beside_the_views() {
        let (admin, leisure, evening) = (r#"{"quiet":false,"label":"admin"}"#, r#"{"quiet":false,"label":"leisure"}"#, r#"{"quiet":true,"label":"evening"}"#);
        for (before, line) in [(admin, admin), (admin, leisure), (leisure, evening), (evening, admin)] {
            for (minute, settled, open, moved) in (0..16).map(|n| (n & 1 == 1, n & 2 == 2, n & 4 == 4, n & 8 == 8)) {
                let then = follow_ups(before, line, minute, settled, open, moved);
                assert!(!(then.views && then.mail), "{before} {line} {minute} {settled} {open} {moved}: {then:?}");
                if !minute {
                    assert_eq!(then, FollowUps::default());
                }
            }
        }
        let none = FollowUps::default();
        assert_eq!(follow_ups(admin, leisure, true, false, true, true), FollowUps { views: true, ..none }, "another time: the views, which bring the mailbox");
        assert_eq!(follow_ups(admin, leisure, true, true, true, false), FollowUps { mail: true, ..none }, "the words alone changed: no views; the areas forgotten: the mailbox");
        assert_eq!(follow_ups(admin, leisure, true, false, true, false), none, "the words alone changed: nothing made");
        assert_eq!(follow_ups(admin, admin, true, false, false, true), FollowUps { views: true, ..none }, "the line as it was, the moment moved (the hour turned): the views");
        assert_eq!(follow_ups(leisure, evening, true, false, true, false), FollowUps { views: true, work: true, ..none }, "work went: the views and the Tasks page");
        assert_eq!(follow_ups(admin, admin, true, true, true, false), FollowUps { mail: true, ..none }, "the areas forgotten, the line as it was: the mailbox alone");
        assert_eq!(follow_ups(admin, admin, true, true, false, false), none, "Mail not open");
        assert_eq!(follow_ups(admin, leisure, false, true, true, true), none, "not the minute");
    }

    /// The views' moment (`ViewsMoment`): the same for two minutes of one
    /// time; another across admin's to work, work to quiet, a rest's end,
    /// the day's turn, the hour's, the Porch's window, the budgets' filter;
    /// kept by the keeper, which says whether it moved.
    #[test]
    fn the_views_moment_moves_only_with_what_the_views_read() {
        use sioul_core::window::AdminWindow;
        use sioul_core::quiet::{Blocks, mode as mode_at};
        use sioul_core::vacations::DaysOff;
        let window = |day: &str, start: &str, end: &str, kind: &str| AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: Some(kind.into()), place: None };
        // 2 October 2026 is a Friday: admin 09:00–11:00, work 11:00–17:00.
        let hours = vec![window("friday", "09:00", "11:00", "admin"), window("friday", "11:00", "17:00", "work")];
        let at = |text: &str| -> jiff::Zoned { text.parse().unwrap() };
        // Done for now until 10:45 (`rest_until`): a rest with its end.
        let paused = Overrides { rest_until: Some(at("2026-10-02T10:45[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let every = sioul_core::areafilter::Shown { work: true, admin: true, household: true, leisure: true, label: String::new(), own: false, device: String::new() };
        let budgets = (sioul_core::areas::Area::ALL, every.clone());
        let moment = |when: &str, overrides: &Overrides, budgets: &(sioul_core::areas::Area, sioul_core::areafilter::Shown)| {
            let now = at(when);
            let mode = mode_at(&hours, &DaysOff::default(), overrides, &Blocks::default(), &now);
            views_moment_of(&mode, sioul_core::attention::Now::of(&mode), &hours, budgets.clone(), &now)
        };
        let none = Overrides::default();
        let (a, b) = (moment("2026-10-02T10:28[Europe/Paris]", &paused, &budgets), moment("2026-10-02T10:29[Europe/Paris]", &paused, &budgets));
        assert_eq!(a, b, "two minutes of one rest");
        assert_eq!(moment("2026-10-02T10:28[Europe/Paris]", &none, &budgets), moment("2026-10-02T10:29[Europe/Paris]", &none, &budgets), "two minutes of admin time");
        assert_ne!(a, moment("2026-10-02T10:46[Europe/Paris]", &paused, &budgets), "the rest ended");
        assert_ne!(moment("2026-10-02T10:59[Europe/Paris]", &none, &budgets), moment("2026-10-02T11:00[Europe/Paris]", &none, &budgets), "admin's to work: the hour and the time");
        assert_ne!(moment("2026-10-02T16:59[Europe/Paris]", &none, &budgets), moment("2026-10-02T17:01[Europe/Paris]", &none, &budgets), "work's to the evening: quiet");
        assert_ne!(moment("2026-10-02T10:10[Europe/Paris]", &none, &budgets), moment("2026-10-02T09:59[Europe/Paris]", &none, &budgets), "another hour");
        assert_ne!(moment("2026-10-02T23:59[Europe/Paris]", &none, &budgets), moment("2026-10-03T00:00[Europe/Paris]", &none, &budgets), "the day's turn");
        let ticked = (sioul_core::areas::Area::WORK, sioul_core::areafilter::Shown { own: true, ..every });
        assert_ne!(moment("2026-10-02T10:28[Europe/Paris]", &none, &budgets), moment("2026-10-02T10:28[Europe/Paris]", &none, &ticked), "the budgets' filter");
        // The Porch's window: open until 11:00 at 10:28; past its end, closed until the next.
        let (open, closed) = (moment("2026-10-02T10:28[Europe/Paris]", &none, &budgets), moment("2026-10-02T18:00[Europe/Paris]", &none, &budgets));
        assert!(open.porch_window.0.is_some() && open.porch_window.1.is_none(), "{open:?}");
        assert!(closed.porch_window.0.is_none() && closed.porch_window.1.is_some(), "{closed:?}");
        // The Porch's line on other apps (a phone's): another moment when its words change.
        let held = ViewsMoment { held_apps: "Notifications held until 13:00: Journal.".into(), ..a.clone() };
        assert_ne!(a, held, "a notification held");
        assert_ne!(held, ViewsMoment { held_apps: "Notifications held until 13:00: Journal and Boutique.".into(), ..a.clone() }, "a second app held");
        // The keeper: none made yet, due; made with a moment, the same is not due, another is
        // (asked just now: the net's age is not reached).
        let keeper = Keeper::default();
        let asked = jiff::Timestamp::now().as_millisecond();
        assert!(keeper.views_due(&a, asked), "no making yet");
        keeper.views_made(a.clone());
        assert!(!keeper.views_due(&b, asked), "the same moment");
        assert!(keeper.views_due(&moment("2026-10-02T11:00[Europe/Paris]", &none, &budgets), asked), "another moment");
        assert!(!keeper.views_due(&a, asked), "asking replaced nothing: the last making's moment is kept");
        assert!(keeper.views_due(&a, 0), "never asked since: the net's age long passed");
    }

    /// The minute's decision (`views_due`, review 44, R44-3 and R44-4): due
    /// with nothing made yet, with another moment than the last making's, or
    /// once their last ask is `VIEWS_AT_MOST` old; never for the same moment
    /// within that time, so that the first minute after a start (the start's
    /// views made with this moment) makes nothing again, nor the minute right
    /// after a phone's return, whose making was asked a moment before and has
    /// not kept its moment yet (review 46, R46-4: counted from the last making,
    /// it was due and made the views a second time).
    #[test]
    fn the_minute_makes_the_views_only_when_their_moment_moved_or_grew_old() {
        let config = sioul_core::config::Config::default();
        let at = |text: &str| -> jiff::Zoned { text.parse().unwrap() };
        let moment = |when: &str| {
            let now = at(when);
            let mode = sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &Overrides::default(), &sioul_core::quiet::Blocks::default(), &now);
            let every = sioul_core::areafilter::Shown { work: true, admin: true, household: true, leisure: true, label: String::new(), own: false, device: String::new() };
            views_moment_of(&mode, sioul_core::attention::Now::of(&mode), &[], (sioul_core::areas::Area::ALL, every), &now)
        };
        let (made, minute_later, next_hour) = (moment("2026-10-05T10:20[Europe/Paris]"), moment("2026-10-05T10:21[Europe/Paris]"), moment("2026-10-05T11:00[Europe/Paris]"));
        assert_eq!(made, minute_later, "two minutes of one time: the same moment");
        let most = i64::try_from(VIEWS_AT_MOST.as_millis()).unwrap();
        let asked = 1_790_000_000_000_i64;
        assert!(views_due(None, &made, asked, asked), "no making yet: due");
        assert!(!views_due(Some(&made), &minute_later, asked, asked + 60_000), "a minute after the ask, the same moment: nothing");
        assert!(!views_due(Some(&made), &minute_later, asked, asked + most - 1_000), "within the bound: nothing");
        assert!(views_due(Some(&made), &minute_later, asked, asked + most), "the last ask grew old: due whatever");
        assert!(views_due(Some(&made), &next_hour, asked, asked + 60_000), "another moment: due");
        assert!(!views_due(Some(&made), &made, asked, asked - 1_000), "a clock that went back is no age");
        // A phone's return after ten minutes away: the last making is old, but `back_here` asked
        // one a second ago, still running: the minute does not ask again (R46-4).
        let back = asked + 10 * 60_000;
        assert!(!views_due(Some(&made), &minute_later, back - 1_000, back), "asked a moment ago: nothing");
        assert!(VIEWS_AT_MOST <= std::time::Duration::from_secs(5 * 60), "the bound on what reaches the Porch without a word");
    }

    /// `views_moment` with its real readers (review 44, R44-4): the settings'
    /// Porch windows, the matrix's moment as `hours::attention_at` makes it,
    /// the budgets' filter as `payments::budget_filter_read` reads it, the
    /// Porch's line on other apps; made twice at one time, the same moment, so that
    /// the minute never makes the views again for nothing.
    #[test]
    fn the_views_moment_is_made_from_what_the_views_read() {
        sioul_core::config::stand_ins_only();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::everywhere::files_cleared();
        let hours = crate::hours::Hours::default();
        let now = sioul_core::zone::now();
        let mode = crate::hours::mode_at(&hours, &now);
        let made = views_moment(&hours, &mode, &now);
        assert_eq!(made, views_moment(&hours, &mode, &now), "the same moment twice");
        let by_hand = views_moment_of(&mode, crate::hours::attention_at(&hours, &mode, &now), &crate::backend::load_config().porch_windows(), crate::payments::budget_filter_read(&mode, now.timestamp().as_second()), &now);
        assert_eq!(made, ViewsMoment { held_apps: crate::appnotes::porch_line_at(&now), ..by_hand }, "each part from its own reader");
        // A pause pressed is read by the matrix's moment: another moment.
        let stamp = now.timestamp().as_second();
        Overrides { paused_since: Some(stamp - 60), ..Overrides::default() }.save(&Overrides::default_path()).unwrap();
        let fresh = crate::hours::Hours::default();
        let paused = crate::hours::mode_at(&fresh, &now);
        assert_ne!(made, views_moment(&fresh, &paused, &now), "a pause pressed moves the moment");
        crate::everywhere::files_cleared();
    }

    /// The held apps' part of the moment is the Porch's line on other apps,
    /// read from a real ledger (review 46, R46-1, R46-6): a notification let
    /// through rewrites the ledger (`heard`, its app's `seen`) and moves
    /// nothing; a second app held moves it; a hold's time over moves it with
    /// no write. Before, the ledger's time and length moved it at every
    /// notification of any app, and missed the end of a hold.
    #[test]
    fn the_held_apps_move_the_moment_as_the_porch_s_line_does() {
        sioul_core::config::stand_ins_only();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::everywhere::files_cleared();
        let hours = crate::hours::Hours::default();
        let at = |text: &str| -> jiff::Zoned { text.parse().unwrap() };
        let (now, later) = (at("2026-10-02T10:20[Europe/Paris]"), at("2026-10-02T10:23[Europe/Paris]"));
        let moment = |when: &jiff::Zoned| views_moment(&hours, &crate::hours::mode_at(&hours, when), when);
        assert_eq!(moment(&now).held_apps, "", "no ledger: nothing");
        let stamp = now.timestamp().as_second();
        let held = |label: &str| sioul_core::appnotes::Held { app: format!("org.example.{label}"), label: label.into(), kind: "gathered".into(), since: stamp - 60, until: stamp + 120, ..Default::default() };
        let path = sioul_core::appnotes::Ledger::default_path();
        let mut ledger = sioul_core::appnotes::Ledger::default();
        ledger.held.insert("k1".into(), held("Journal"));
        ledger.save(&path).unwrap();
        let one = moment(&now);
        assert!(!one.held_apps.is_empty(), "one app held: the line says it");
        assert_eq!(one.held_apps, crate::appnotes::porch_line_at(&now), "the Porch's own line");
        // A notification let through: the ledger written again, its words the same.
        ledger.heard = stamp + 30;
        ledger.apps.entry("org.example.Chat".into()).or_default().seen = stamp + 30;
        ledger.save(&path).unwrap();
        assert_eq!(moment(&now), one, "a notification let through moves nothing");
        // A second app held: other words.
        ledger.held.insert("k2".into(), held("Boutique"));
        ledger.save(&path).unwrap();
        let two = moment(&now);
        assert_ne!(two.held_apps, one.held_apps, "a second app held");
        // Their time over (10:22), nothing written: the line goes, the moment moves.
        assert_ne!(moment(&later).held_apps, two.held_apps, "a hold's end, with no write");
        crate::everywhere::files_cleared();
    }

    /// The wiring of change 3 (review 44, R44-4): the views' job keeps the
    /// moment it was made with, from what now is for as it made the views
    /// (`compute`); the minute makes it only at the minute and keeps nothing
    /// (`made`), and `shown` asks the views when `follow_ups` says so.
    #[test]
    fn the_views_job_keeps_its_moment_and_the_minute_asks_only_then() {
        let backend = include_str!("backend.rs");
        let compute = backend.split("fn compute(shared: &Shared,").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("compute");
        let (mode, kept) = (compute.find("let mode = crate::hours::mode_at(&shared.hours, &now);").expect("its mode"), compute.find("shared.now_kept.views_made(crate::nowkept::views_moment(&shared.hours, &mode, &now));").expect("its moment kept"));
        assert!(mode < kept && kept < compute.find("attention.mail(").expect("what reaches you"), "kept as the mode is read, before it filters");
        let nowkept = include_str!("nowkept.rs");
        let made = nowkept.split("\nfn made(qt: &QtThread, shared: &Arc<Shared>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("made");
        assert!(made.contains("let moved = at_minute && !shared.views_job.busy() && shared.now_kept.views_due(&views_moment(&shared.hours, &moment.mode, &now), shared.asked.views_at());"), "at the minute alone, never while a making runs, aged from the last ask (R46-4): {made}");
        assert!(!made.contains("views_made("), "the minute keeps no moment");
        let shown = nowkept.split("\nfn shown(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("shown");
        let asks = shown.find("if then.views {").expect("the views asked when due");
        assert!(shown[asks..].trim_start_matches("if then.views {").trim_start().starts_with("crate::backend::show(&qt, &shared);"), "{shown}");
        assert_eq!(shown.matches("crate::backend::show(").count(), 1, "the views asked there alone");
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
    /// handed follows the file as `mode_json_of` read it on the window's thread.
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
