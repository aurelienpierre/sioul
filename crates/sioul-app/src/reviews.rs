// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The two rituals, for the window (docs/reviews.md): closing the work day
//! ("Done for today") and closing the day before sleep, each with how the day
//! felt, all of it optional. The sheet's view (`DayReview.qml`), the answers
//! kept (`sioul_core::reviews`), the status line's offer, the one notice at the
//! end of the day's last work or admin hours, and a day's words for the Health
//! page. Words only: no count, no score, nothing about what was not done.

use crate::backend::{Shared, load_config, say, tr};
use crate::backend::qobject::Sioul;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use jiff::Zoned;
use jiff::civil::Date;
use sioul_core::quiet::{Mode, Overrides};
use sioul_core::reviews::{self, Felt, Kind, Mix, Moment, Offer, Review, Reviews};
use std::pin::Pin;
use std::sync::Arc;

/// The end-of-work notice comes within this long of the hours' end, or not at all.
const NOTICE_GRACE: i64 = 10 * 60;
/// The notes of the last days, read back in the sheet.
const BACK_DAYS: i64 = 14;

/// Today's last hours of work or admin end then; none on a day without them,
/// or in time off.
fn work_end(config: &sioul_core::config::Config, now: &Zoned) -> Option<Zoned> {
    work_end_on(config, now.date(), now.time_zone())
}

/// `date`'s last hours of work or admin end then, in `zone`; none on a day
/// without them, or in time off.
fn work_end_on(config: &sioul_core::config::Config, date: Date, zone: &jiff::tz::TimeZone) -> Option<Zoned> {
    sioul_core::reminders::work_end_on(config, date, zone)
}

/// The night going on or coming next, as Health keeps it: (winding down from, bed at).
fn night(hours: &crate::hours::Hours, now: &Zoned) -> Option<(i64, i64)> {
    let stamp = now.timestamp().as_second();
    crate::hours::blocks(hours, now).kept.iter().filter(|k| k.kind == "sleep" && k.end > stamp).min_by_key(|k| k.start).map(|k| (k.start, k.at))
}

/// Where the day stands at `now`, as the offer reads it: today's end of work,
/// the night, whether the work day was closed, and the reviews of yesterday and today.
fn standing(hours: &crate::hours::Hours, now: &Zoned) -> (Option<Zoned>, Option<(i64, i64)>, bool, Reviews) {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    let today = now.date();
    let reviews = Reviews::load_between(&Reviews::default_path(), today.yesterday().unwrap_or(today), today);
    (work_end(&config, now), night(hours, now), overrides.closed_today(now), reviews)
}

/// What the status line offers at `now`, in `mode`.
fn offer_at(hours: &crate::hours::Hours, now: &Zoned, mode: &Mode) -> Option<Offer> {
    let (work_end, night, closed_today, reviews) = standing(hours, now);
    reviews::offer(&Moment { now, mode, work_end, night, closed_today }, &reviews)
}

/// What the notice "Work hours are over" would offer at `now`, as the status
/// line does, whatever the time now is for: the matrix of what reaches you
/// says apart when it may come (`work_notice`).
fn notice_offer(hours: &crate::hours::Hours, now: &Zoned, mode: &Mode) -> Option<Offer> {
    let (work_end, night, closed_today, reviews) = standing(hours, now);
    reviews::offer_any_time(&Moment { now, mode, work_end, night, closed_today }, &reviews)
}

/// A sheet asked for: "work" or "night", and the day it is for when a
/// notice's press carries one ("work:2026-10-14"); none for words that are
/// neither.
fn asked(what: &str) -> Option<(Kind, Option<Date>)> {
    match what.split_once(':') {
        Some((kind, date)) => Some((Kind::parse(kind)?, Some(date.parse().ok()?))),
        None => Some((Kind::parse(what)?, None)),
    }
}

/// For the status line (`mode_json_of`): {kind, date, line, button}; kind "" when
/// nothing is offered: at work, while you sleep, once said.
pub(crate) fn offer_json(hours: &crate::hours::Hours, now: &Zoned, mode: &Mode) -> serde_json::Value {
    match offer_at(hours, now, mode) {
        Some(offer) => serde_json::json!({
            "kind": offer.kind.id(),
            "date": offer.date.to_string(),
            "line": tr().text(&format!("review-offer-{}", offer.kind.id()), None),
            "button": tr().text(&format!("review-close-{}", offer.kind.id()), None),
        }),
        None => serde_json::json!({ "kind": "", "date": "", "line": "", "button": "" }),
    }
}

/// The day a review closes, given now: the night's day (after midnight, the
/// evening before); the work day's, today (before 05:00, yesterday).
fn day_of(hours: &crate::hours::Hours, kind: Kind, now: &Zoned) -> Date {
    let mode = crate::hours::mode_at(hours, now);
    let config = load_config();
    let moment = Moment { now, mode: &mode, work_end: work_end(&config, now), night: night(hours, now), closed_today: false };
    match kind {
        Kind::Night => moment.evening().1,
        Kind::Work => work_day(now),
    }
}

/// The work day a sheet closes at `now`: today; before the turn of the day
/// (05:00), yesterday. A notice's button carries it, so that hours ending
/// after midnight open the sheet of the day they belong to.
fn work_day(now: &Zoned) -> Date {
    if now.hour() < reviews::DAY_TURNS { now.date().yesterday().unwrap_or(now.date()) } else { now.date() }
}

/// The first letter capitalized ("lundi" → "Lundi").
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// "Tomorrow", "Monday", "Monday 19 October": the nearer, the shorter.
fn day_name(day: Date, today: Date) -> String {
    let name = if today.tomorrow().is_ok_and(|t| t == day) {
        tr().text("day-tomorrow", None)
    } else if day > today && day.since(today).is_ok_and(|s| s.get_days() < 7) {
        tr().text(&format!("weekday-{}", day.weekday().to_monday_one_offset()), None)
    } else {
        tr().day(day)
    };
    capitalized(&name)
}

/// The first step named when the work day closed, for the day work comes back:
/// "Tomorrow starts with: open the form (15 min)". A plan for what remains
/// helps sleep come (Scullin et al. 2018); none when none was named.
fn first_step_line(date: Date) -> Option<String> {
    let overrides = Overrides::load(&Overrides::default_path());
    let step = overrides.first_step.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
    let day = overrides.first_step_day.filter(|d| *d > date)?;
    Some(say("review-first-step", &[("day", day_name(day, date)), ("step", step.to_string())]))
}

/// The day's costs and gains in words, for the night: each scale whose level is
/// known that day ("Thinking: heavy for you."), the gain ("Some time gave
/// back."), then the plan's own lines when the day changes tomorrow's. Never a
/// number, a percentage or a gauge (criteria CB45–49, G20).
fn balance_lines(date: Date) -> Vec<String> {
    // The capacity's own reading of the day: its numbers (load, budget, good hours, minimum) stay there.
    balance_words(&crate::capacity::day_balance(date), tr())
}

/// The balance in words, in `tr`'s language: a scale not known that day says
/// nothing (CB12), the total is the scales' own; the gain in two words.
fn balance_words(balance: &sioul_core::capacity::DayBalance, tr: &sioul_core::i18n::Translator) -> Vec<String> {
    let mut lines: Vec<String> = balance
        .costs
        .iter()
        .filter(|scale| !scale.level.is_empty() && scale.scale != "total")
        .map(|scale| {
            let mut args = sioul_core::i18n::args();
            args.set("scale", tr.text(&format!("review-scale-{}", scale.scale), None));
            args.set("level", tr.text(&format!("review-level-{}", scale.level), None));
            tr.text("review-scale", Some(&args))
        })
        .collect();
    match balance.gain.level {
        "below" => lines.push(tr.text("review-gain-little", None)),
        "around" | "above" => lines.push(tr.text("review-gain-some", None)),
        _ => {}
    }
    lines.extend(balance.said.iter().cloned());
    lines
}

/// A review's note as the sheet and the Health page show it: Markdown read as Notes reads it.
fn memo_html(review: Option<&Review>) -> Option<String> {
    review.map(|r| r.memo.trim()).filter(|m| !m.is_empty()).map(sioul_core::compose::markdown_html)
}

/// The sheet for `what` ("work", "night"), as JSON: its title and the day it
/// closes; how the day started and went, in words; for the night the work's
/// review, tomorrow's first step and the day's balance; the answers already
/// given (closed once, the sheet opens on them); the notes of the last days.
/// A notice's press carries its day ("work:2026-10-14"): pressed once the
/// day turned (05:00 for the work day, the evening for the night), it opens
/// nothing ("null"), rather than the sheet of a day not begun.
pub(crate) fn view(hours: &crate::hours::Hours, what: &str) -> String {
    let (kind, for_day) = match asked(what) {
        Some(asked) => asked,
        None if what.contains(':') => return "null".into(),
        None => (Kind::Work, None),
    };
    let now = sioul_core::zone::now();
    let date = day_of(hours, kind, &now);
    if for_day.is_some_and(|day| day != date) {
        return "null".into();
    }
    let from = date.checked_sub(jiff::Span::new().days(BACK_DAYS)).unwrap_or(date);
    let all = Reviews::load_between(&Reviews::default_path(), from, date);
    let day = all.day(date);
    let mut lines = reviews::morning_lines(day, tr());
    if kind == Kind::Night {
        if let Some(words) = day.and_then(|d| d.work.as_ref()).and_then(|r| reviews::said_words(r, tr())) {
            lines.push(say("review-work-said", &[("words", words)]));
        }
        lines.extend(first_step_line(date));
    }
    let balance = if kind == Kind::Night { balance_lines(date) } else { Vec::new() };
    let given = day.and_then(|d| d.review(kind));
    let back: Vec<serde_json::Value> = all
        .recent(date, BACK_DAYS)
        .into_iter()
        .map(|(date, day)| {
            let memos: Vec<String> = [memo_html(day.work.as_ref()), memo_html(day.night.as_ref())].into_iter().flatten().collect();
            serde_json::json!({ "day": capitalized(&tr().day_in(date, now.date())), "line": reviews::back_line(day, tr()), "memos": memos })
        })
        .collect();
    serde_json::json!({
        "kind": kind.id(),
        "date": date.to_string(),
        "title": tr().text(&format!("review-{}-title", kind.id()), None),
        "lines": lines,
        "balance": balance,
        "felt": given.and_then(|r| r.felt).map_or("", Felt::id),
        "mix": given.and_then(|r| r.mix).map_or("", Mix::id),
        "memo": given.map(|r| r.memo.clone()).unwrap_or_default(),
        "close": tr().text(&format!("review-close-{}", kind.id()), None),
        "back": back,
    })
    .to_string()
}

/// The review kept for `date`, the day its sheet was opened for (`view`),
/// though the day turned meanwhile (a sheet opened at 04:58 and closed at
/// 05:01 closes the day it showed; none given, the day of `kind` now); then
/// for the work day the day closed as "Done for today" always did, unless it
/// was already today, or the sheet was an earlier day's: the closing
/// screen's JSON, else "". The night: the status line says the day is
/// closed. A review that cannot be kept is said; the work day closes all
/// the same.
pub(crate) fn close(mut sioul: Pin<&mut Sioul>, kind: &str, date: &str, felt: &str, mix: &str, memo: &str) -> QString {
    let Some(kind) = Kind::parse(kind) else { return QString::default() };
    let now = sioul_core::zone::now();
    let today = day_of(&sioul.shared().hours, kind, &now);
    let date = date.parse::<Date>().unwrap_or(today);
    let review = Review { at: now.timestamp().as_second(), felt: Felt::parse(felt), mix: Mix::parse(mix), memo: memo.trim().to_string() };
    let kept = reviews::save(&Reviews::default_path(), date, kind, &review, now.time_zone());
    // Its notice, if it still shows, goes: the work day is closed.
    if kind == Kind::Work {
        crate::tell::settle(&sioul_core::notice::address::work_day(&date.to_string()));
    }
    let closing = match kind {
        Kind::Work if closes_the_work_day(date, today, Overrides::load(&Overrides::default_path()).closed_today(&now)) => sioul.as_mut().done_for_the_day(),
        Kind::Work => {
            sioul.as_mut().set_status(QString::from(&tr().text("review-kept", None)));
            QString::default()
        }
        Kind::Night => {
            sioul.as_mut().set_status(QString::from(&tr().text("review-closed-night", None)));
            QString::default()
        }
    };
    if let Err(e) = kept {
        sioul.as_mut().set_status(QString::from(&e));
    }
    // What the status line offers follows at once, made off the window's thread (`nowkept`).
    crate::nowkept::ask(&sioul.qt_thread(), &sioul.shared());
    closing
}

/// Whether closing a work day's sheet closes the work day itself, as "Done
/// for today" always did: only today's, not closed yet; an earlier day's
/// sheet (opened before the turn of the day, closed after it) keeps its
/// review alone, and never closes a day not begun.
fn closes_the_work_day(sheet: Date, today: Date, closed_today: bool) -> bool {
    sheet == today && !closed_today
}

/// The weather said for today, copied as the morning's (`reviews::note_weather`).
pub(crate) fn weather_said(weather: sioul_core::today::Weather) {
    let now = sioul_core::zone::now();
    if let Err(e) = reviews::note_weather(&Reviews::default_path(), now.date(), weather, now.timestamp().as_second(), now.time_zone()) {
        eprintln!("{e}");
    }
}

/// A day on the Health page, as JSON: its words when some were said ("How the
/// day went: Morning: haze · End of work: heavy…") and its notes; today, the
/// button to close it while the evening offers it, and during the night.
pub(crate) fn line(hours: &crate::hours::Hours, date: &str) -> String {
    let now = sioul_core::zone::now();
    let Ok(date) = date.parse::<Date>() else { return "null".into() };
    let reviews = Reviews::load_between(&Reviews::default_path(), date, date);
    let day = reviews.day(date);
    let words = day.filter(|d| d.said()).map(|d| reviews::back_line(d, tr())).unwrap_or_default();
    let memos: Vec<String> = day.map(|d| [memo_html(d.work.as_ref()), memo_html(d.night.as_ref())].into_iter().flatten().collect()).unwrap_or_default();
    let mode = crate::hours::mode_at(hours, &now);
    let offered = offer_at(hours, &now, &mode).is_some_and(|o| o.kind == Kind::Night && o.date == date);
    // Winding down or asleep in this day's night, the page still offers it: you came to it.
    let tonight = mode.sleeps() && night(hours, &now).is_some_and(|(from, bed)| from <= now.timestamp().as_second() && reviews::night_day(bed, now.time_zone()) == Some(date));
    let open = day.is_none_or(|d| d.night.is_none()) && (offered || tonight);
    serde_json::json!({
        "said": if words.is_empty() { String::new() } else { tr().text("review-line-said", None) },
        "words": words,
        "memos": memos,
        "close": open,
        "button": tr().text("review-close-night", None),
    })
    .to_string()
}

/// Whether an event goes on now (not a whole day's, not cancelled), never
/// one of another person's agenda: it is not your present moment
/// (`Occurrence::another_persons`). Health's notices ask it too.
pub(crate) fn meeting(stamp: i64) -> bool {
    sioul_core::agenda::occurrences(stamp - 86_400, stamp + 60).iter().any(|e| !e.cancelled && !e.all_day && !e.another_persons() && e.start <= stamp && e.end > stamp)
}

/// The day the end-of-work notice was given, on this device.
fn told_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("review-told.toml")
}

/// Whether the end-of-work notice of `date` was told, done or put off: the
/// reminders' log every device reads decides once a word was said of it
/// (`reminders::work_over_key`, design §14 step 4: an agent's done holds on
/// every device); else this device's older mark (`review-told.toml`).
fn told(date: Date) -> bool {
    let said = crate::remind::log().read();
    let key = sioul_core::reminders::work_over_key(date);
    if said.of(&key).is_some() {
        return said.quiet(&key, jiff::Timestamp::now().as_millisecond());
    }
    crate::files::read_to_string(told_path()).ok().and_then(|t| t.parse::<toml::Table>().ok()).and_then(|t| t.get("work").and_then(|v| v.as_str()).map(str::to_string)).is_some_and(|d| d == date.to_string())
}

/// The end-of-work notice of `date` told: in the reminders' log for every
/// device, and in this device's older mark, which a Sioul without the log reads.
fn mark_told(date: Date) {
    let key = sioul_core::reminders::work_over_key(date);
    let now = jiff::Timestamp::now().as_millisecond();
    if let Err(e) = crate::remind::log().say(&[key], sioul_core::remindlog::Word::Told, None, sioul_core::remindlog::By::Device, Some(now + 86_400_000), now) {
        eprintln!("sioul: the end of work told: {e}");
    }
    let _ = crate::files::create_dir_all(sioul_core::config::state_dir());
    if let Err(e) = crate::files::write(told_path(), format!("work = \"{date}\"\n")) {
        eprintln!("{}: {e}", sioul_core::logline::file(&told_path()));
    }
}

/// What the end-of-work notice does at a moment (`work_notice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorkNotice {
    /// It comes now, for that day.
    Comes(Date),
    /// Kept here only lately: asked again in a minute, once the others know.
    Soon,
    /// Held by the matrix of what reaches you now (a pause, do-not-disturb):
    /// it may come once it lets it, while its ten minutes last.
    Held,
    /// Not now, or not from here.
    No,
}

/// The end-of-work notice at `now`: at the end of the day's last work or
/// admin hours, within ten minutes of it, once on this device (`told`); at
/// the times the matrix of what reaches you lets it come (as usual, never
/// while you sleep or work); never during a meeting, nor once the day was
/// closed or its review given, nor when the evening's offer takes its place:
/// then it is told for the day, never asked again; from the device you are
/// at, as `keeper` says it (the "notices" lease), asked last. The window's
/// minute and a phone's alarm both decide it here (`tick`, `decide_work`).
pub(crate) fn work_notice(hours: &crate::hours::Hours, now: &Zoned, keeper: impl FnOnce() -> sioul_sync::lease::Keeper) -> WorkNotice {
    let stamp = now.timestamp().as_second();
    let Some(end) = work_end(&load_config(), now) else { return WorkNotice::No };
    let due = still_due(stamp, end.timestamp().as_second()) && !told(now.date());
    let offer = || notice_offer(hours, now, &crate::hours::mode_at(hours, now));
    let comes = || crate::hours::comes(hours, sioul_core::attention::Kind::WorkOver);
    let (notice, told_for) = notice_decision(due, offer, comes, || meeting(stamp), keeper, now.date());
    // A notice that comes is marked told once posted (`tick`, `decide_work`): one that waits comes later.
    if let Some(day) = told_for
        && !matches!(notice, WorkNotice::Comes(_))
    {
        mark_told(day);
    }
    notice
}

/// The end-of-work notice's decision (`work_notice`), each thing read only
/// when those before let it on, in this order: whether it is `due` (its ten
/// minutes, not told yet); what the day offers (`offer`): anything but the
/// work day's (closed, its review given, the evening's offer instead), and it
/// cannot come that day, told for `today` and never asked again; whether the
/// matrix of what reaches you lets it come now (`comes`): held while it does
/// not; a `meeting`: nothing said, told; who keeps the notices (`keeper`),
/// asked last. Gives the decision, and the day to mark told, if any.
fn notice_decision(
    due: bool,
    offer: impl FnOnce() -> Option<Offer>,
    comes: impl FnOnce() -> bool,
    meeting: impl FnOnce() -> bool,
    keeper: impl FnOnce() -> sioul_sync::lease::Keeper,
    today: Date,
) -> (WorkNotice, Option<Date>) {
    if !due {
        return (WorkNotice::No, None);
    }
    let Some(Offer { kind: Kind::Work, date }) = offer() else { return (WorkNotice::No, Some(today)) };
    if !comes() {
        return (WorkNotice::Held, None);
    }
    // In a meeting, nothing is said: the status line still offers it.
    if meeting() {
        return (WorkNotice::No, Some(date));
    }
    let keeper = keeper();
    // Kept here only lately: the next minute, once the others know.
    if keeper.mine && !keeper.settled {
        return (WorkNotice::Soon, None);
    }
    (if keeper.mine { WorkNotice::Comes(date) } else { WorkNotice::No }, Some(date))
}

/// Each minute: the end-of-work notice when it comes (`work_notice`), "Work
/// hours are over", with "Close the work day". On a phone its own alarm says
/// it, Sioul shown or not (`decide_work`). Off the window's thread.
pub(crate) fn tick(shared: &Arc<Shared>) {
    if cfg!(target_os = "android") {
        return;
    }
    let shared = Arc::clone(shared);
    crate::spawn_named("reviews", move || {
        static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
        let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
        let keeper = || crate::share::keeper("notices", sioul_sync::lease::Rule::FollowsYou, active, false).0;
        let now = sioul_core::zone::now();
        if let WorkNotice::Comes(date) = work_notice(&shared.hours, &now, keeper) {
            let day = work_day(&now).to_string();
            let close = Offered { label: tr().text("review-close-work", None), kind: "review", key: format!("work:{day}") };
            // Worth telling until the evening's leisure is over: the night's start, else the day's end.
            let stamp = now.timestamp().as_second();
            let night = crate::hours::blocks(&shared.hours, &now).kept.iter().filter(|k| k.kind == "sleep" && k.start > stamp).map(|k| k.start).min();
            let claim: crate::tell::Claim = Box::new(move || {
                mark_told(date);
                true
            });
            show_notice(&shared.hours, &sioul_core::notice::address::work_day(&day), sioul_core::attention::Kind::WorkOver, &tr().text("review-notice-title", None), &tr().text("review-notice-text", None), vec![close], night, Some(claim));
        }
    });
}

/// A button of a closing notice: its words, and what it opens in the window
/// (`reminder_opened`: "review" with "work" or "night" and the day it is for,
/// "work:2026-10-14", or "need" with a block's key). A phone's notice carries
/// it as such (`eventalarms::day_note`); a computer's by its address (`address`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    pub label: String,
    pub kind: &'static str,
    pub key: String,
}

impl Offered {
    /// What it opens, by its address: the work day's or the whole day's end
    /// (`sioul:day/work:2026-10-14`), a need (`sioul:need/<block>`).
    pub(crate) fn address(&self) -> String {
        use sioul_core::notice::address;
        match (self.kind, self.key.split_once(':')) {
            ("review", Some(("night", day))) => address::night(day),
            ("review", Some((_, day))) => address::work_day(day),
            ("review", None) => address::work_day(&self.key),
            ("need", _) => address::need(&self.key),
            _ => String::new(),
        }
    }
}

/// A closing notice (the end of work's, the night's: docs/reviews.md, "The
/// notices"), a notice to know about `about` (the work day's end, the
/// night's need), told as its source decided (`work_notice`, `needs_now`):
/// each button opens what it offers, a click on the notice its thing. Not
/// now (nobody at the computer, a pause, a do-not-disturb), it waits while
/// worth telling (`relevant`), its source's mark (`claim`) made once it is
/// posted. On Windows through Sioul's icon in the tray (`tell`). A phone's
/// are its alarm's (`decide_work`, `health::decide_night`).
pub(crate) fn show_notice(hours: &crate::hours::Hours, about: &str, kind: sioul_core::attention::Kind, title: &str, body: &str, offered: Vec<Offered>, relevant: Option<i64>, claim: Option<crate::tell::Claim>) -> crate::tell::Fate {
    let notice = closing_notice(about, kind, title, body, offered, relevant);
    crate::tell::tell_with(hours, notice, sioul_core::notice::told(Some(kind)), None, claim, true)
}

/// A closing notice as both devices make it (`show_notice`; a phone's
/// `eventalarms::day_note`): about `about`, of `kind`, each button opening
/// what it offers by its address, worth telling until `relevant`.
pub(crate) fn closing_notice(about: &str, kind: sioul_core::attention::Kind, title: &str, body: &str, offered: Vec<Offered>, relevant: Option<i64>) -> sioul_core::notice::Notice {
    use sioul_core::notice::{Act, Kind, Notice};
    let mut notice = Notice::new(about, Kind::Own(kind), title, body).relevant(relevant);
    for offer in offered {
        let address = offer.address();
        if !address.is_empty() {
            notice = notice.action(offer.label, Act::Open { address, hint: String::new() });
        }
    }
    notice
}

/// The turn of the day (05:00) next after `end`, when the work day it ended
/// is no longer the one the sheet closes (`day_of`), Unix seconds; a day on
/// where the zone has no such time. A phone's end-of-work notice is worth
/// seeing until then at the latest: unseen overnight, it never greets the
/// next morning with a sheet that would close nothing.
fn next_turn(end: &Zoned) -> i64 {
    let at = |date: Date| date.at(reviews::DAY_TURNS, 0, 0, 0).to_zoned(end.time_zone().clone()).ok().map(|z| z.timestamp().as_second());
    let stamp = end.timestamp().as_second();
    at(end.date()).filter(|turn| *turn > stamp).or_else(|| end.date().tomorrow().ok().and_then(at)).unwrap_or(stamp + 86_400)
}

/// Whether the end-of-work notice may still come at `stamp`, the hours
/// having ended at `end` (Unix seconds): within its ten minutes, never before.
fn still_due(stamp: i64, end: i64) -> bool {
    (0..NOTICE_GRACE).contains(&(stamp - end))
}

/// When the end-of-work notice may come in the next days, for a phone's
/// alarms (`eventalarms::coming`): at the end of each day's last work or
/// admin hours, today's while it may still come; each (`day:work:<date>`,
/// Unix seconds). A time just past stays as it was, so that the list stays
/// the same from one minute to the next: Android rings it at once.
pub(crate) fn coming_work(now: &Zoned) -> Vec<(String, i64)> {
    let config = load_config();
    let stamp = now.timestamp().as_second();
    let mut out = Vec::new();
    let mut date = now.date();
    for _ in 0..3 {
        if let Some(end) = work_end_on(&config, date, now.time_zone()) {
            let at = end.timestamp().as_second();
            if stamp - at < NOTICE_GRACE && !told(date) {
                out.push((format!("day:work:{date}"), at));
            }
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    out
}

/// A phone's alarm at the end of work (`eventalarms`, "day:work:…"): the
/// notice as the window's minute decides it on a computer (`work_notice`),
/// told by the phone only while nobody is at a computer
/// (`devices::computer_in_use`: the device you are at tells, the
/// notifications' decision 6), never claimed from there: Sioul may be put
/// away, or not running. Shown in Android's notifications, a notice to know
/// with "Close the work day", which opens Sioul on the sheet, worth telling
/// until the night's start as on a computer. {"shown": true} once shown, its
/// press carrying its day; {"again_at": ms} rung early, or held by the
/// matrix while its ten minutes last, asked each minute as a computer's
/// minute asks it; {} when it does not come, nor asked again that day once
/// it cannot (`work_notice`).
pub(crate) fn decide_work(hours: &crate::hours::Hours, now: &Zoned) -> serde_json::Value {
    let stamp = now.timestamp().as_second();
    let end = work_end(&load_config(), now);
    let end_at = end.as_ref().map(|end| end.timestamp().as_second());
    if let Some(end) = end_at
        && (1..3600).contains(&(end - stamp))
    {
        return serde_json::json!({ "again_at": end * 1000 });
    }
    match work_notice(hours, now, || phone_keeper(crate::devices::computer_in_use())) {
        WorkNotice::Comes(date) => {
            let day = work_day(now).to_string();
            let close = Offered { label: tr().text("review-close-work", None), kind: "review", key: format!("work:{day}") };
            // Worth telling until the evening's leisure is over: the night's start, else the day's
            // end; never past the turn of the day after the hours' end (`next_turn`).
            let night = crate::hours::blocks(hours, now).kept.iter().filter(|k| k.kind == "sleep" && k.start > stamp).map(|k| k.start).min();
            let relevant = phone_relevance(night, end.as_ref().map(next_turn));
            let notice = closing_notice(&sioul_core::notice::address::work_day(&day), sioul_core::attention::Kind::WorkOver, &tr().text("review-notice-title", None), &tr().text("review-notice-text", None), vec![close], relevant);
            crate::eventalarms::day_note(&format!("day:work:{date}"), &notice);
            mark_told(date);
            serde_json::json!({ "shown": true })
        }
        WorkNotice::Soon | WorkNotice::Held if end_at.is_some_and(|end| still_due(stamp + 60, end)) => serde_json::json!({ "again_at": (stamp + 60) * 1000 }),
        WorkNotice::Soon | WorkNotice::Held | WorkNotice::No => serde_json::json!({}),
    }
}

/// Until when a phone's end-of-work notice is worth seeing: the night's
/// start (`night`), never past the turn of the day after the hours' end
/// (`turn`); the earlier of the two said, none when neither is known (the
/// day's end then, `Notice::relevance`). Pure.
fn phone_relevance(night: Option<i64>, turn: Option<i64>) -> Option<i64> {
    match (night, turn) {
        (Some(night), Some(turn)) => Some(night.min(turn)),
        (night, turn) => night.or(turn),
    }
}

/// Who tells the day's notices, as a phone's alarm sees it: this phone,
/// settled, unless someone is at a computer (`in_use`), which tells them
/// then (the notifications' decision 6): then "not yet", and the alarm asks
/// again a minute on while its ten minutes last (`WorkNotice::Soon`), so
/// that a person leaving the desk at the last minute still hears it here.
/// The "notices" lease is not read here: it follows the device that ran
/// Sioul last, a computer left on all afternoon with nobody at it among them.
pub(crate) fn phone_keeper(in_use: bool) -> sioul_sync::lease::Keeper {
    sioul_sync::lease::Keeper { mine: true, settled: !in_use, ..Default::default() }
}

/// Whether the night's review of the night `bed` belongs to is still to give:
/// its notice then offers "Close the day".
pub(crate) fn night_open(bed: i64, now: &Zoned) -> bool {
    let Some(date) = reviews::night_day(bed, now.time_zone()) else { return false };
    Reviews::load_between(&Reviews::default_path(), date, date).day(date).is_none_or(|d| d.night.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The end of work's notice reads the reminders' log every device
    /// shares (design §14, step 4): done by an agent on any device, it is not
    /// told here; said again, it may come; nothing said, this device's older
    /// mark decides as before.
    #[test]
    fn the_end_of_work_told_holds_through_the_reminders_log() {
        use sioul_core::remindlog::{By, Word};
        sioul_core::config::stand_ins_only();
        // A day no other test marks.
        let date: Date = "2031-03-04".parse().unwrap();
        let key = sioul_core::reminders::work_over_key(date);
        let other = sioul_core::remindlog::Log::new(&sioul_core::notices::folder(), "0b5e11a2-0000-4000-8000-0000000000aa");
        let now = jiff::Timestamp::now().as_millisecond();
        assert!(!told(date), "nothing said");
        other.say(std::slice::from_ref(&key), Word::Done, None, By::Agent, None, now).unwrap();
        assert!(told(date), "done on another device");
        other.say(std::slice::from_ref(&key), Word::Again, None, By::Agent, None, now + 1).unwrap();
        assert!(!told(date), "said again");
        let _ = std::fs::remove_file(other.own_file());
    }

    /// An event of another person's agenda going on now is no meeting of
    /// yours: neither the end of work's notice nor Health's notices wait for
    /// it; the same event in an agenda of yours holds them (review of 3346ff96, 11).
    #[test]
    fn another_person_s_event_is_no_meeting_of_yours() {
        sioul_core::config::stand_ins_only();
        let _turn = crate::children::TEST_STAND_INS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        use sioul_core::vdir::{self, Kind};
        let stamp = sioul_core::zone::now().timestamp().as_second();
        let utc = |at: i64| jiff::Timestamp::from_second(at).unwrap().strftime("%Y%m%dT%H%M%SZ").to_string();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Kim's lessons, meeting test", None, &["VEVENT"]).unwrap();
        vdir::store_item(&calendar.dir.join("lesson.ics"), &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:meeting-test-lesson\r\nDTSTAMP:20261101T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Lesson\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(stamp - 600), utc(stamp + 1800))).unwrap();
        let config = sioul_core::config::default_path();
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        let had = std::fs::read_to_string(&config).ok();
        let place = sioul_core::agendas::place(&calendar);
        assert!(meeting(stamp), "yours: a meeting");
        sioul_core::agendas::set_field(&config, &place, "whose", "partner").unwrap();
        assert!(!meeting(stamp), "a partner's: none of yours");
        match had {
            Some(text) => std::fs::write(&config, text).unwrap(),
            None => std::fs::remove_file(&config).unwrap(),
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }
    use sioul_core::capacity::{DayBalance, GainBalance, ScaleBalance};
    use sioul_core::i18n::Translator;

    fn scale(scale: &'static str, level: &'static str) -> ScaleBalance {
        ScaleBalance { scale, level, load: 12.5, budget: 20.0 }
    }

    #[test]
    fn the_days_balance_in_words_only() {
        let en = Translator::new("en");
        let balance = DayBalance {
            date: "2026-10-06".into(),
            costs: vec![scale("cognitive", "heavy"), scale("emotional", ""), scale("anxiety", "light"), scale("body", "usual"), scale("total", "heavy")],
            gain: GainBalance { level: "below", good_hours: 0.4, minimum: 1.0 },
            said: vec!["The plan keeps tomorrow lighter.".into()],
        };
        let words = balance_words(&balance, &en);
        assert_eq!(words, ["Thinking: heavy for you.", "Anxiety: light for you.", "Body and senses: usual for you.", "Little time gave back.", "The plan keeps tomorrow lighter."]);
        assert!(words.iter().all(|w| !w.chars().any(|c| c.is_ascii_digit() || c == '%')), "never a number: {words:?}");
        // Nothing known that day: nothing said, rather than "light".
        let unknown = DayBalance { date: "2026-10-05".into(), costs: vec![scale("cognitive", ""), scale("total", "")], gain: GainBalance { level: "", good_hours: 0.0, minimum: 1.0 }, said: Vec::new() };
        assert!(balance_words(&unknown, &en).is_empty());
        let fr = Translator::new("fr");
        let some = DayBalance { date: "2026-10-04".into(), costs: vec![scale("emotional", "heavy")], gain: GainBalance { level: "around", good_hours: 1.2, minimum: 1.0 }, said: Vec::new() };
        assert_eq!(balance_words(&some, &fr), ["Émotions\u{202f}: charge lourde pour vous.", "Du temps vous a ressourcé."]);
    }

    /// The end-of-work notice comes within ten minutes of the hours' end,
    /// never before them: a phone's alarm rung hours early (an old day's,
    /// after a restart) is not asked again each minute until then.
    #[test]
    fn the_end_of_work_notice_comes_within_its_ten_minutes_only() {
        let end = 1_792_000_000;
        assert!(still_due(end, end));
        assert!(still_due(end + NOTICE_GRACE - 1, end));
        assert!(!still_due(end + NOTICE_GRACE, end));
        assert!(!still_due(end - 1, end));
        assert!(!still_due(end - 8 * 3600, end), "hours before: not due, not asked again");
    }

    /// A notice's press carries its day: the sheet is asked for that day,
    /// and only words that are a sheet and a day are read so.
    #[test]
    fn a_press_asks_for_its_own_days_sheet() {
        let day: Date = "2026-10-14".parse().unwrap();
        assert_eq!(asked("work"), Some((Kind::Work, None)));
        assert_eq!(asked("night"), Some((Kind::Night, None)));
        assert_eq!(asked("work:2026-10-14"), Some((Kind::Work, Some(day))));
        assert_eq!(asked("night:2026-10-14"), Some((Kind::Night, Some(day))));
        assert_eq!(asked("work:yesterday"), None);
        assert_eq!(asked("settings:2026-10-14"), None);
        // Words that are no day: nothing, read before anything is.
        assert_eq!(view(&crate::hours::Hours::default(), "work:yesterday"), "null");
    }

    /// On a phone the end of work comes only while nobody is at a computer
    /// (the notifications' decision 6): there it comes, settled, as soon as
    /// it is due; someone at a computer, the phone says nothing yet and asks
    /// again a minute on while its ten minutes last, the day not marked.
    #[test]
    fn a_phone_tells_the_end_of_work_while_nobody_is_at_a_computer() {
        let today: Date = "2026-10-14".parse().unwrap();
        let work = || Some(Offer { kind: Kind::Work, date: today });
        assert_eq!(notice_decision(true, work, || true, || false, || phone_keeper(false), today), (WorkNotice::Comes(today), Some(today)));
        assert_eq!(notice_decision(true, work, || true, || false, || phone_keeper(true), today), (WorkNotice::Soon, None), "someone at a computer: asked again, the day not told");
    }

    /// The work notice on a phone is worth seeing until the night's start,
    /// never past the turn of the day (05:00) after the hours' end: work
    /// ending at 23:30, unseen overnight, goes at 05:00, not at the next
    /// evening's bedtime.
    #[test]
    fn the_work_notice_goes_at_the_turn_of_the_day() {
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(2));
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let turn = |text: &str| at(text).timestamp().as_second();
        assert_eq!(next_turn(&at("2026-10-14T17:30")), turn("2026-10-15T05:00"));
        assert_eq!(next_turn(&at("2026-10-14T23:30")), turn("2026-10-15T05:00"));
        assert_eq!(next_turn(&at("2026-10-15T01:00")), turn("2026-10-15T05:00"));
        assert_eq!(next_turn(&at("2026-10-15T05:00")), turn("2026-10-16T05:00"));
        assert_eq!(phone_relevance(Some(turn("2026-10-14T22:30")), Some(turn("2026-10-15T05:00"))), Some(turn("2026-10-14T22:30")), "the night's start first");
        assert_eq!(phone_relevance(Some(turn("2026-10-15T22:30")), Some(turn("2026-10-15T05:00"))), Some(turn("2026-10-15T05:00")), "tomorrow's night: the turn of the day instead");
        assert_eq!(phone_relevance(None, Some(turn("2026-10-15T05:00"))), Some(turn("2026-10-15T05:00")), "no night set");
        assert_eq!(phone_relevance(None, None), None);
    }

    /// A sheet opened before the turn of the day and closed after it closes
    /// the day it showed: its review kept, the new day never closed.
    #[test]
    fn a_sheet_closed_after_the_turn_of_the_day_closes_its_own() {
        let (yesterday, today): (Date, Date) = ("2026-10-13".parse().unwrap(), "2026-10-14".parse().unwrap());
        assert!(closes_the_work_day(today, today, false));
        assert!(!closes_the_work_day(today, today, true), "closed already");
        assert!(!closes_the_work_day(yesterday, today, false), "opened at 04:58, closed at 05:01: its review alone");
    }

    /// What can still come is asked before what reaches you: a day closed,
    /// its review given or the evening's offer instead is told at once,
    /// what reaches you never asked, nor a meeting, nor who keeps the
    /// notices; held by the matrix, asked again; then a meeting, the lease.
    #[test]
    fn the_end_of_work_notice_asks_first_whether_it_can_come() {
        let today: Date = "2026-10-14".parse().unwrap();
        let work = || Some(Offer { kind: Kind::Work, date: today });
        let keeper = |mine: bool, settled: bool| sioul_sync::lease::Keeper { mine, settled, ..Default::default() };
        let never = || -> bool { panic!("not asked when it cannot come") };
        let no_keeper = || -> sioul_sync::lease::Keeper { panic!("not asked") };
        // Not due: nothing read, nothing told.
        assert_eq!(notice_decision(false, || panic!("not asked"), never, never, no_keeper, today), (WorkNotice::No, None));
        // It cannot come today (closed, review given, the evening's instead): told, the matrix never asked.
        assert_eq!(notice_decision(true, || None, never, never, no_keeper, today), (WorkNotice::No, Some(today)));
        assert_eq!(notice_decision(true, || Some(Offer { kind: Kind::Night, date: today }), never, never, no_keeper, today), (WorkNotice::No, Some(today)));
        // Held by the matrix while it could come: asked again, not told.
        assert_eq!(notice_decision(true, work, || false, never, no_keeper, today), (WorkNotice::Held, None));
        // A meeting: told, nothing said.
        assert_eq!(notice_decision(true, work, || true, || true, no_keeper, today), (WorkNotice::No, Some(today)));
        // The lease: kept here lately, soon; elsewhere, told; here, it comes.
        assert_eq!(notice_decision(true, work, || true, || false, || keeper(true, false), today), (WorkNotice::Soon, None));
        assert_eq!(notice_decision(true, work, || true, || false, || keeper(false, true), today), (WorkNotice::No, Some(today)));
        assert_eq!(notice_decision(true, work, || true, || false, || keeper(true, true), today), (WorkNotice::Comes(today), Some(today)));
    }

    /// A notice's button carries the work day its sheet closes, as the sheet
    /// counts it: hours ending after midnight belong to the day before,
    /// until the turn of the day at 05:00.
    #[test]
    fn hours_ending_after_midnight_date_their_button_with_the_day_before() {
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(2));
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let (day, next): (Date, Date) = ("2026-10-14".parse().unwrap(), "2026-10-15".parse().unwrap());
        assert_eq!(work_day(&at("2026-10-14T17:30")), day);
        assert_eq!(work_day(&at("2026-10-15T00:30")), day);
        assert_eq!(work_day(&at("2026-10-15T04:59")), day);
        assert_eq!(work_day(&at("2026-10-15T05:00")), next);
    }
}
