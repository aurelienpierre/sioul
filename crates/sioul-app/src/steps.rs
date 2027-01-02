// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The phone in the background: "Sioul keeps your devices in step"
//! (docs/android.md, "In the background"; StepService.java). A foreground
//! service in a process of its own (":steps"), which holds Sioul's library
//! without Qt's window, asks Rust for a step at each of its alarms and when
//! the sync app writes another device's file into the sharing folder:
//!
//! 1. the other devices' news: at an alarm, Sioul's own pull from the server
//!    while it works (else the sync app asked to look first, and waited for),
//!    then a quick exchange (`share::exchange_here`, which also keeps this
//!    device's entry among the devices up to date; the service never says the
//!    phone is in use); a file the sync app wrote that the pull brought
//!    already, left out (`brought_already`); then the sealed files of the
//!    others' notes and papers this phone waits for, fetched by their names
//!    (`share::fetch_wanted_here`; Sioul keeping the folder itself, `blobs/`
//!    listed too when due, `remote::sealed_step`, and the contents of the
//!    notes this step's exchange left unread asked for), for the window's
//!    exchange to write, offline too; the spam filter's table, for the next
//!    step's;
//! 2. do-not-disturb: what this device should ask of its system, compared
//!    with what was asked last; changed, Sioul's own process is asked to apply
//!    it (`DndReceiver`), where Android's modes of Sioul's are kept;
//! 3. mail at its rhythm, every quarter of an hour all day and every hour
//!    while you sleep, whatever reaches you (`mail_every`, the owner's word
//!    of 4 December 2026, B79), the inbox only, fetched from the step's
//!    start beside the exchange, every account at once, so that the step's
//!    network comes in one burst (on mobile data, the radio woken once): its
//!    ties to projects, the tasks routes make of it and your rules, as the
//!    window does them (`arrivals`, docs/rules.md); then its sorting on the
//!    server, the window's own (`sorting::after_fetch`), while this phone
//!    keeps it, a phone first (the lease part `sorting`, renewed at each
//!    step): what your own spam filter moves as you chose, into the Junk
//!    folder, what your mail filters do to the arrivals still unread; the
//!    rest handed to the new-mail notifications (`mailnote`), told as soon as
//!    every account is fetched and only as the matrix of what reaches you
//!    lets it through then, which never tell what the spam filter flagged or
//!    moved, nor what a mail filter moves out of the inbox or marks read;
//! 4. the calls' table (`calls::step`): made again when what it is made of
//!    changed, and the notification's Expecting a call;
//! 5. when to look next: two minutes while the phone keeps close
//!    (`keeps_close`, read again after the step's pull: another device in
//!    use; while you sleep, a computer only with someone at it, or any while
//!    a dose is due and not marked), five otherwise, fifteen while you sleep;
//!    while you are awake and no dose comes within the week, ten after a look
//!    that found nothing new and fifteen after two, mail's own rhythm, so that
//!    each wake carries the mail (`next_step`, `spaced`);
//! 6. your availabilities' calendars (`mirrors::background_step`), beside
//!    the mail, at most every quarter of an hour while you are awake and every
//!    hour while you sleep: one token check per calendar that counts, a pull
//!    and a rewrite of a mirror only when one changed, from the freshest view.
//! 7. the spam filter's and the topics' training by itself
//!    (`spam::background_step`, docs/spam-filter.md, "Every device trains its
//!    own"), once a week at most while the phone charges with its screen off,
//!    on a network its download setting allows: on a thread of this process,
//!    under a wake lock of its own, never waited for by the step.
//! 8. the extensions enabled and signed in on this phone
//!    (`extensions::background_step`, docs/extensions.md), every three hours:
//!    on a thread of this process, waited for as the sealed files are, no
//!    longer.
//!
//! 8. the calendars subscribed by their address (`subscriptions::background_step`),
//!    beside the mail while you are awake, at most every six hours: each one
//!    read then only when its own time has come (`subscribed::due`), its copy
//!    replaced whole when it changed.
//!
//! On a computer nothing here runs: the window does all of it each minute.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{load_config, tr};
use sioul_core::config::Config;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};

/// In the background service's own process: set by Java before each step.
static IN_SERVICE: AtomicBool = AtomicBool::new(false);
/// Mail fetched and sorted in the background this often (seconds), all day,
/// whatever reaches you (the owner's word of 4 December 2026, B79).
pub(crate) const MAIL_EVERY: i64 = 15 * 60;
/// And this often while you sleep (seconds), unless some mail could be told
/// then: "every hour during the night time declared by the user, to save
/// some battery" (B79).
pub(crate) const MAIL_ASLEEP: i64 = 60 * 60;
/// While a code may be on its way (`code_expected`), mail fetched this often
/// and the steps this close (seconds).
pub(crate) const CODE_MAIL_EVERY: i64 = 2 * 60;
/// How long after the phone's unlock a code may be on its way while it stays
/// in use (seconds): a code asked for at a site comes within minutes.
pub(crate) const CODE_EXPECTED: i64 = 10 * 60;

/// When this phone was last unlocked, as the background service heard it
/// (`StepService.unlockedAt`, kept apart from the steps so that one that ran
/// just before the unlock does not hide it: the review of 28 November 2026,
/// F1), Unix seconds; 0 when it heard none since it began, or elsewhere.
fn unlocked_at() -> i64 {
    java("unlocked", "{}").get("at").and_then(serde_json::Value::as_i64).unwrap_or(0) / 1000
}
/// Your availabilities' calendars looked at in the background this often
/// while you are awake, and while you sleep (seconds; design-availability-sharing §3).
pub(crate) const AVAILABILITY_AWAKE: i64 = 15 * 60;
pub(crate) const AVAILABILITY_ASLEEP: i64 = 60 * 60;
/// The calendars subscribed by their address looked at in the background at
/// most this often, while you are awake (seconds): a few times a day, each
/// read then only when its own time has come (`subscribed::due`).
pub(crate) const SUBSCRIBED_EVERY: i64 = 6 * 60 * 60;
/// Steps while another device is in use, while awake otherwise, while asleep (seconds).
pub(crate) const STEP_IN_USE: i64 = 2 * 60;
pub(crate) const STEP_AWAKE: i64 = 5 * 60;
pub(crate) const STEP_ASLEEP: i64 = 15 * 60;
/// Steps while awake, nobody's device in use, no dose within the week
/// (`spaced`), after as many looks in a row that found nothing new: five
/// minutes after news, ten after one quiet look, then fifteen, mail's own
/// rhythm (seconds). Each wake of the modem keeps it at high power some
/// seconds past its last packet: twelve wakes an hour while nothing happens
/// become four, each with its mail.
pub(crate) const STEP_QUIET: [i64; 3] = [STEP_AWAKE, 10 * 60, MAIL_EVERY];
/// How far ahead a dose keeps the steps at five minutes (`spaced`): the
/// doses know how late the news of a computer's opening comes here from its
/// last ten openings (`Peer::wake`, a few days' worth), and slower looks
/// would make that wait longer.
const DOSES_AHEAD: i64 = 7;

/// Whether this process is the background service's.
pub(crate) fn in_service() -> bool {
    IN_SERVICE.load(Ordering::Relaxed)
}

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// StepService.call (android/main.cpp): a verb and its JSON, a JSON answer or null.
    fn sioul_android_steps(verb: *const std::ffi::c_char, json: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    /// An answer of `sioul_android_steps` given back.
    fn sioul_android_dnd_free(text: *mut std::ffi::c_char);
    /// Android's question for reading contacts, with the window only.
    fn sioul_android_ask_contacts();
}

/// Java's answer to `verb` (StepService.call); null elsewhere, or without one.
pub(crate) fn java(verb: &str, json: &str) -> serde_json::Value {
    #[cfg(target_os = "android")]
    {
        use std::ffi::{CStr, CString};
        let (Ok(verb), Ok(json)) = (CString::new(verb), CString::new(json)) else { return serde_json::Value::Null };
        // SAFETY: two zero-terminated texts, valid for the call.
        let answer = unsafe { sioul_android_steps(verb.as_ptr(), json.as_ptr()) };
        if answer.is_null() {
            return serde_json::Value::Null;
        }
        // SAFETY: a zero-terminated text from sioul_android_steps, read before it is given back.
        let text = unsafe { CStr::from_ptr(answer) }.to_string_lossy().to_string();
        // SAFETY: given back once, as main.cpp asks; not read after.
        unsafe { sioul_android_dnd_free(answer) };
        serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (verb, json);
        serde_json::Value::Null
    }
}

/// Android's question for reading contacts (the window's). Nothing elsewhere.
pub(crate) fn ask_contacts() {
    #[cfg(target_os = "android")]
    // SAFETY: no arguments; main.cpp asks Qt, with the window only.
    unsafe {
        sioul_android_ask_contacts()
    };
}

/// On a phone, in Sioul's own process: Android's alarm back at `at` (Unix
/// seconds) to apply do-not-disturb again then (DndReceiver), Sioul closed
/// or not; none takes it away. Nothing elsewhere: the window's minute does it.
pub(crate) fn next(at: Option<i64>) {
    if !cfg!(target_os = "android") || in_service() {
        return;
    }
    static GIVEN: AtomicI64 = AtomicI64::new(-1);
    let millis = at.map_or(0, |a| a.saturating_mul(1000));
    if GIVEN.swap(millis, Ordering::Relaxed) != millis {
        java("next", &serde_json::json!({ "at": millis }).to_string());
    }
    follow_setting_once();
}

/// The service's words, in the person's language: its card's fixed title
/// ("Sioul keeps your devices in step") and its channel's name.
fn words() -> serde_json::Value {
    serde_json::json!({ "title": tr().text("dnd-steps-note", None), "channel": tr().text("dnd-steps-channel", None) })
}

/// What was last asked of the service here (on), and when (Unix seconds).
static FOLLOWED: Mutex<Option<(bool, i64)>> = Mutex::new(None);

/// The service started or stopped as this device's setting says, asked again
/// every ten minutes while it should run: Android lets an app start its
/// service only while its window is on the screen (or at a restart), and
/// may have stopped it meanwhile. Java does nothing when it runs already.
fn follow_setting_once() {
    follow(false);
}

/// The service started (with its words) or stopped as this device's setting says, now.
pub(crate) fn follow_setting() {
    follow(true);
}

fn follow(now: bool) {
    if !cfg!(target_os = "android") || in_service() {
        return;
    }
    let config = load_config();
    let on = config.dnd.background && crate::share::vault().is_some_and(|(_, vault)| vault.is_some());
    let at = jiff::Timestamp::now().as_second();
    {
        let mut last = FOLLOWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !now && last.is_some_and(|(was, when)| was == on && (!on || at - when < 600)) {
            return;
        }
        *last = Some((on, at));
    }
    java(if on { "start" } else { "stop" }, &words().to_string());
}

/// The setting turned on or off here: written (this device's own, never
/// shared), then the service follows.
pub(crate) fn set_background(on: bool) -> Result<(), String> {
    let config = load_config();
    sioul_core::settings::apply(&crate::backend::config_path(), &config, "dnd.background", &sioul_core::config::SettingValue::Bool(on))?;
    follow_setting();
    // Off: the sorting of new mail given back at once, your computers sort it (`sorting`), on a thread of
    // its own: it writes in the sharing folder, never on the window's thread (I/O on its own thread).
    if !on {
        crate::spawn_named("sorting", crate::sorting::close);
    }
    Ok(())
}

/// Settings ▸ Do not disturb, on a phone: {on, running, sharing, battery, line, battery_line, code_fetch}.
pub(crate) fn setup(config: &Config) -> serde_json::Value {
    let sharing = crate::share::vault().is_some_and(|(_, vault)| vault.is_some());
    let running = java("running", "{}") == true;
    let battery = java("battery", "{}") == true;
    serde_json::json!({
        "on": config.dnd.background,
        "running": running,
        "sharing": sharing,
        "battery": battery,
        "line": tr().text(if config.dnd.background && running { "dnd-steps-on" } else { "dnd-steps-off" }, None),
        "battery_line": tr().text(if battery { "dnd-steps-battery-ok" } else { "dnd-steps-battery" }, None),
        "code_fetch": code_fetch(config),
    })
}

/// This phone's faster fetch for codes after an unlock: as another device
/// said it in this phone's line (an agent's word, `device_said::code_fetch_of`),
/// else as its own `[dnd] code_fetch` says.
fn code_fetch(config: &Config) -> bool {
    sioul_core::device_said::code_fetch_of(config, &crate::notices::here_id())
}

// ---------------------------------------------------------------- a step

/// What was last asked of Sioul's own process (`everywhere::wanted`); empty: nothing yet in this process.
static POKED: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
/// When mail was last fetched in the background (Unix seconds).
static MAILED: AtomicI64 = AtomicI64::new(0);
/// Whether the moment of the last round could tell some mail (`tells_mail`):
/// a time that tells beginning since brings a round at once (`mail_due`).
static TOLD: AtomicBool = AtomicBool::new(false);
/// This process's fetches, for the sorting (`sorting::Here`): the background
/// service's, which renews its claim at each step.
static SORTING: Mutex<crate::sorting::Here> = Mutex::new(crate::sorting::Here::new());
/// When the availabilities' calendars were last looked at in the background.
static CHECKED: AtomicI64 = AtomicI64::new(0);
/// When the calendars subscribed by their address were last looked at in the background.
static SUBSCRIBED_AT: AtomicI64 = AtomicI64::new(0);
/// The alarm steps in a row that found nothing new, spaced (`spaced`).
static QUIET: AtomicU32 = AtomicU32::new(0);

/// How long until the next step (seconds): two minutes while the phone keeps
/// close (`keeps_close`: another device in use, its news fresh, the doses'
/// too, and do-not-disturb pressed there comes within them), fifteen while
/// you sleep, five otherwise; `quiet` looks in a row that found nothing new
/// (`spaced`: only while you are awake, nobody's device in use) make it ten,
/// then fifteen.
fn next_step(in_use: bool, asleep: bool, quiet: u32) -> i64 {
    if in_use {
        STEP_IN_USE
    } else if asleep {
        STEP_ASLEEP
    } else {
        STEP_QUIET[(quiet as usize).min(STEP_QUIET.len() - 1)]
    }
}

/// Whether an alarm step's look counts as quiet, for the next one's spacing:
/// you are awake, the phone keeps close neither before nor after its pull
/// (nobody's device in use: do-not-disturb pressed at a computer, a dose
/// marked there keep their two minutes), no dose comes within the week
/// (`doses_ahead`), and nothing came or went (`news`): the exchange read and
/// wrote nothing (`Outcome::quiet`, nothing received nor sent), no texts nor
/// replies to hand over. Any other step (a file the sync app wrote, a
/// message or a call for your computers, a press, a start) is news itself.
/// Mail is not news here: it comes at its own rhythm either way (`mail_cap`).
/// Never while this phone screens calls (`calls`): its table holds switches
/// other devices set ("Expecting a call" pressed at a computer just opened),
/// which must reach it within five minutes, before the call they wait for.
fn spaced(reason: &str, asleep: bool, close: bool, news: bool, calls: bool, doses_ahead: impl FnOnce() -> bool) -> bool {
    reason == "alarm" && !asleep && !close && !news && !calls && !doses_ahead()
}

/// A spaced step never later than mail's next round (`mail_on`: mail would
/// be fetched then, `mail_due`), five minutes on at the soonest: a news step
/// starts the spacing again at five minutes, and a ten-minute look after it
/// would fall short of the round and push it a quarter of an hour on (the
/// review of wt/perf, P1: 1,510 s between two rounds at worst). Mail comes at
/// most five minutes past its time.
fn mail_cap(after: i64, now: i64, mailed: i64, mail_on: bool) -> i64 {
    if mail_on { after.min((mailed + MAIL_EVERY - now).max(STEP_AWAKE)) } else { after }
}

/// The next step (`after`, seconds from `now`) no later than the end of a
/// rest that holds mail now (`ends`, Unix seconds), a second after it, a
/// minute from now at the soonest; as it was without one. Pure.
fn rest_cap(after: i64, now: i64, ends: Option<i64>) -> i64 {
    ends.map_or(after, |ends| after.min((ends - now + 1).max(60)))
}

/// An exchange that found nothing to read nor to write (`Outcome::quiet`), or none ran.
fn quiet_exchange(exchanged: &Option<Result<sioul_sync::share::Outcome, String>>) -> bool {
    match exchanged {
        None => true,
        Some(Ok(outcome)) => outcome.quiet && outcome.received == 0 && outcome.sent == 0,
        Some(Err(_)) => false,
    }
}

/// Whether a dose of a medicine taken comes within `DOSES_AHEAD` days, as
/// the health file reads now; one that does not read counts as some. Read
/// only: the doses themselves are not touched.
fn doses_ahead() -> bool {
    use sioul_core::health::Health;
    let Ok(health) = Health::read(&Health::default_path()) else { return true };
    let now = jiff::Zoned::now();
    let until = now.checked_add(jiff::Span::new().days(DOSES_AHEAD)).unwrap_or_else(|_| now.clone());
    !health.doses(&now, &until).is_empty()
}

/// How long between two of mail's rounds now (seconds): a quarter of an
/// hour all day, whatever reaches you, so that your filters, your rules on
/// the server and your spam filter sort the inbox for every mail program
/// (B79); an hour while you sleep (the night from winding down, a nap),
/// unless some mail could be told then (`tells`: Always through let through
/// at night, a code wanted with the phone in hand) or an automatic reply is
/// owed here (`owes`: its pass sends it, or lets another device take it
/// over, `sioul_sync::filters::owes`). Pure.
fn mail_every(asleep: bool, tells: bool, owes: bool) -> i64 {
    if asleep && !tells && !owes { MAIL_ASLEEP } else { MAIL_EVERY }
}

/// Whether mail is fetched and sorted at this step: an account fetched in
/// the background, and its rhythm's time come since the last round (`last`,
/// `every`: `mail_every`), or a time that tells some mail begun since the
/// last round (`opens`): its first round comes at its start, "The Porch
/// opens" with what the night or the evening brought. Nothing fetched is
/// told unless the matrix of what reaches you lets it through then
/// (`mailnote`): the rest waits, unsaid, for its time. Pure.
fn mail_due(config: &Config, now: i64, last: i64, every: i64, opens: bool) -> bool {
    config.accounts.iter().any(sioul_core::config::Account::syncs) && (opens || now - last >= every - 30)
}

/// Whether some new mail fetched now could be told now, as the matrix of
/// what reaches you decides a message (`Attention::mail_from`): a sender's
/// row (your people's while someone's card is among them, safe, your
/// contacts, restricted, strangers) that tells mail to the area of one of the
/// addresses fetched, or Always through's when someone on that list has an
/// address (`listed`), whose mail is told to any address; Reachable lets
/// everyone's through; the Porch resting after a pause, nobody's.
fn could_tell(config: &Config, attention: &sioul_core::attention::Attention, listed: bool, now: &sioul_core::attention::Now) -> bool {
    use sioul_core::reach::Who;
    let people = !sioul_core::persons::Circle::now().is_empty();
    let whos: Vec<(Who, bool)> = [(Who::Safe, true)].into_iter().filter(|_| people).chain([Who::Safe, Who::Neutral, Who::Restricted, Who::Stranger].map(|who| (who, false))).collect();
    config.accounts.iter().filter(|a| a.syncs()).map(sioul_core::mailbox::said_area).any(|area| {
        use sioul_core::attention::Lane;
        // A security alert or a purchase is told as its own row says, whoever sends it (question 42).
        [Lane::SecurityAlert, Lane::Purchase].into_iter().any(|lane| attention.mail_from(Who::Stranger, false, false, lane, area, now).told)
            || whos.iter().any(|(who, circle)| attention.mail_from(*who, *circle, false, Lane::Usual, area, now).told || (listed && attention.mail_from(*who, *circle, true, Lane::Usual, area, now).told))
    })
}

/// Whether a code asked for now is fetched by the background step: codes
/// come at once now (the Codes row, fixed at once at every time since 24
/// November 2026, sleep included) and the phone is in use (`in_use`, its screen on): a code is asked for at a
/// device, and one in your hand fetches what it may need; put away, the
/// step skips as `could_tell` says. Sioul's window, while open, fetches by
/// itself, and a computer fetches at all times. The one place of this rule
/// (the owner's question 12, open: the coordinator's recommendation).
fn fetches_for_codes(attention: &sioul_core::attention::Attention, now: &sioul_core::attention::Now, in_use: bool) -> bool {
    use sioul_core::attention::{Kind, Level, Row};
    in_use && attention.level(Row::Own(Kind::Codes), now) == Level::Now
}

/// Whether a code a round fetches now is told now (`fetches_for_codes`, as
/// this process reads the moment and the phone's use): with the phone in
/// hand, codes at once now. Put away, never, whatever the hour: the Codes
/// row pierces do-not-disturb at every hour, and the rounds come every
/// quarter of an hour by day and every hour at night whatever reaches you
/// (B79), so a code someone else asked for, or a forged one, would wake you
/// at night (the review of phone-sorts, B1). It waits on the Porch.
fn codes_now(hours: &crate::hours::Hours, config: &Config) -> bool {
    let now = sioul_core::zone::now();
    codes_in(hours, config, &crate::hours::mode_at(hours, &now), &now, phone_in_use())
}

/// `codes_now` in `mode` at `now`, the phone in use or not.
fn codes_in(hours: &crate::hours::Hours, config: &Config, mode: &sioul_core::quiet::Mode, now: &jiff::Zoned, in_use: bool) -> bool {
    fetches_for_codes(&sioul_core::attention::Attention::of(config), &crate::hours::attention_at(hours, mode, now), in_use)
}

/// Whether a code may be on its way, so that mail is fetched every two
/// minutes and the steps follow (`CODE_MAIL_EVERY`; the owner's yes of 26
/// November 2026 to the codes' choice 10, "a faster fetch while a code is
/// expected"): the phone in use (`in_use`) within ten minutes of its unlock
/// (`unlocked`, Unix seconds; `CODE_EXPECTED`). A code is asked for at a
/// screen, mostly right after picking the phone up; put away, the step
/// keeps its own rhythm. Pure.
fn code_expected(unlocked: i64, now: i64, in_use: bool) -> bool {
    in_use && unlocked > 0 && (0..CODE_EXPECTED).contains(&(now - unlocked))
}

/// Whether a code's round is due while one may be on its way
/// (`code_expected`): two minutes since the last round, an account fetched
/// in the background. Pure.
fn code_round_due(config: &Config, now: i64, last: i64) -> bool {
    now - last >= CODE_MAIL_EVERY - 10 && config.accounts.iter().any(sioul_core::config::Account::syncs)
}

/// Whether this phone is in use now: its screen on, as Android says (the
/// listener's `learn-power`); unknown, not.
fn phone_in_use() -> bool {
    java("learn-power", "{}").get("interactive").and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// What this step's moment lets through, as this process reads it now
/// (`hours`, as new mail's notifications read it), the Always through list
/// and the phone's use: (some mail fetched now could be told now,
/// `could_tell`; that, or a code wanted, `fetches_for_codes`). The first
/// sets when a time that tells begins (`mail_due`'s `opens`), both the
/// night's rhythm (`mail_every`).
fn tellable(hours: &crate::hours::Hours, config: &Config) -> (bool, bool) {
    let now = sioul_core::zone::now();
    let mode = crate::hours::mode_at(hours, &now);
    (tells_mail_in(hours, config, &mode, &now), tellable_in(hours, config, &mode, &now, phone_in_use()))
}

/// Whether some new mail fetched now could be told in `mode` at `now`: new
/// mail's switch on, and `could_tell`.
fn tells_mail_in(hours: &crate::hours::Hours, config: &Config, mode: &sioul_core::quiet::Mode, now: &jiff::Zoned) -> bool {
    let moment = crate::hours::attention_at(hours, mode, now);
    let attention = sioul_core::attention::Attention::of(config);
    let people = sioul_core::everywhere::People::load(&sioul_core::everywhere::People::default_path());
    config.reminders.mail && could_tell(config, &attention, people.people.iter().any(|p| !p.emails.is_empty()), &moment)
}

/// Some mail could be told, or a code is wanted, in `mode` at `now`, the phone in use or not.
fn tellable_in(hours: &crate::hours::Hours, config: &Config, mode: &sioul_core::quiet::Mode, now: &jiff::Zoned, in_use: bool) -> bool {
    let moment = crate::hours::attention_at(hours, mode, now);
    let attention = sioul_core::attention::Attention::of(config);
    // New mail never told (its switch off, an exception) speeds no round at night, a code does.
    tells_mail_in(hours, config, mode, now) || fetches_for_codes(&attention, &moment, in_use)
}

/// The step waits this long at most for its exchange before telling its mail.
const EXCHANGE_AT_MOST: std::time::Duration = std::time::Duration::from_secs(60);

/// A mail round of a step: every account fetched, the batch held meanwhile
/// (`mailnote::hold`); told once the step's exchange says it is done
/// (`exchanged`, or its sender gone; a minute at most), so that what another
/// device told, which that exchange brings, is never told again here
/// (review of phase 2, M3); then what waited and may come now ("The Porch
/// opens"), and a few hundred messages more read for money, so that From
/// mail opens on what is found. `codes`: a code fetched now is told
/// (`codes_now`: the phone in hand, codes at once now); else it waits on
/// the Porch, as a round at night or in a pause comes with the phone put
/// away (the review of phone-sorts, B1).
fn mail_round(hours: &crate::hours::Hours, exchanged: std::sync::mpsc::Receiver<bool>, codes: bool) -> u64 {
    crate::mailnote::hold();
    // The accounts fetched beside the exchange; what follows a fetch (your rules first)
    // waits for the exchange, which brings what other devices did and undid (`Exchanged`).
    let done = std::sync::Arc::new(Exchanged::default());
    let fetching = {
        let done = std::sync::Arc::clone(&done);
        let hours_kept = hours.clone();
        crate::spawn_named("steps", move || fetch_mail(&hours_kept, &load_config(), &done, codes))
    };
    // Whether it read the other devices' words: given up waiting for, it did not.
    let read = exchanged.recv_timeout(EXCHANGE_AT_MOST).unwrap_or(false);
    done.say(read);
    // The logbook of claims written by your rules' pass: sent now, not at the next step, so
    // that the others hear this phone's claims and acknowledgements within its quarter of an hour.
    let fetched = fetching.join().unwrap_or(Fetched { claims_written: false, bytes: 0 });
    if fetched.claims_written {
        crate::share::claims_now();
    }
    crate::mailnote::close_now(hours);
    crate::mailnote::tick(hours);
    crate::ledger::background_step(&load_config());
    // The drafts saved here, to their accounts' Drafts folders, once the mail is told: nothing
    // new waits for an upload (docs/client.md, "Drafts on the server"). No connection without
    // work; within what the step's wake lock leaves (`DRAFTS_AT_MOST` in all), the rest left for
    // the next step; a draft with files attached left to the window's rounds.
    let until = std::time::Instant::now() + DRAFTS_AT_MOST;
    let refused = sioul_sync::hostclock::logins_refused();
    let config = load_config();
    for account in fetched_here(&config.accounts, &refused).filter(|a| sioul_sync::draftserver::has_work(a, false)) {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        if let Ok(password) = sioul_sync::secret::password(account)
            && let Err(e) = sioul_sync::fetch::drafts(account, &password, left)
        {
            eprintln!("sioul: steps: an account: the drafts on the server: {e:?}");
        }
    }
    fetched.bytes
}

/// The longest a background step gives the drafts' rounds, every account
/// together: well within the step's wake lock (docs/android.md, "Its rhythm").
const DRAFTS_AT_MOST: std::time::Duration = std::time::Duration::from_secs(20);

/// The step's exchange done, or given up waiting for: what follows a fetch
/// runs then (`fetch_mail`), so that your rules read what other devices did
/// and undid before they act.
#[derive(Default)]
struct Exchanged {
    done: Mutex<bool>,
    /// The exchange read the other devices' words (`exchange_read`).
    read: std::sync::atomic::AtomicBool,
    said: std::sync::Condvar,
}

impl Exchanged {
    fn say(&self, read: bool) {
        self.read.store(read, Ordering::Relaxed);
        if let Ok(mut done) = self.done.lock() {
            *done = true;
        }
        self.said.notify_all();
    }

    /// Waits for the exchange; whether it read the other devices' words
    /// (forged mail moves on them alone: review of the second build, SF3).
    fn wait(&self) -> bool {
        let Ok(mut done) = self.done.lock() else { return false };
        while !*done {
            match self.said.wait_timeout(done, EXCHANGE_AT_MOST) {
                Ok((next, timeout)) => {
                    done = next;
                    if timeout.timed_out() && !*done {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
        self.read.load(Ordering::Relaxed)
    }
}

/// Whether an exchange (`share::exchange_here`'s answer) read every other
/// device's words, as the window judges its own (`share::words_read`: an
/// exchange that went through but left a device unread did not; third
/// review, 3); sharing off, there are none to read.
fn exchange_read(exchanged: &Option<Result<sioul_sync::share::Outcome, String>>) -> bool {
    crate::share::words_read(exchanged.as_ref())
}

/// The inbox of each account fetched, every account at once (each in a
/// thread of its own, as the window's watchers fetch them: one connection
/// each, the account's lock across processes), what your spam filter moves
/// moved, what your mail filters do done, its arrivals handed to the new-mail
/// notifications, told in one notification once every account is fetched
/// and the step's exchange done (`mail_round`, `mailnote::close_now`), and to
/// the home screen's card when any came (`homecard::mail_came`); whether
/// your rules' pass wrote this phone's page of the logbook of claims.
fn fetch_mail(hours: &crate::hours::Hours, config: &Config, exchanged: &Exchanged, codes: bool) -> Fetched {
    let any = std::sync::atomic::AtomicBool::new(false);
    let written = std::sync::atomic::AtomicBool::new(false);
    let bytes = std::sync::atomic::AtomicU64::new(0);
    // An account whose password a server refused on this device: neither its keyring entry
    // read nor its server asked until the password is given again (`fetched_here`); another
    // device sorts it meanwhile.
    let refused = sioul_sync::hostclock::logins_refused();
    for account in config.accounts.iter().filter(|a| a.syncs() && sioul_sync::hostclock::refuses(a, &refused)) {
        crate::sorting::fetched(&SORTING, &account.id, false);
    }
    // The phone may put Sioul away right after: the last connections' lines are written first.
    let _settled = sioul_core::connections::Settled;
    let issues = crate::issues::begin("steps");
    crate::share::while_shared(&sioul_core::config::state_dir(), crate::share::here().folder_path().as_deref(), || crate::issues::link(&issues, &crate::share::memory_path()));
    std::thread::scope(|scope| {
        for account in fetched_here(&config.accounts, &refused) {
            let (any, written, bytes, issues) = (&any, &written, &bytes, &issues);
            let hours_kept = hours.clone();
            sioul_core::thread_names::spawn_scoped(scope, "steps-mail", move || {
                let Ok(password) = sioul_sync::secret::password(account) else {
                    // No password on this phone: another device sorts this account (`sorting`).
                    crate::sorting::fetched(&SORTING, &account.id, false);
                    return;
                };
                let fetched = sioul_sync::inbox(account, &password);
                crate::sorting::fetched(&SORTING, &account.id, fetched.is_ok());
                crate::issues::mail(issues, account, &fetched);
                match fetched {
                    Ok(report) => {
                        let mut came = !report.new.is_empty();
                        // The messages' bytes, as stored: about what came over the network for them.
                        bytes.fetch_add(report.new.iter().filter_map(|path| crate::files::metadata(path).ok()).map(|m| m.len()).sum(), Ordering::Relaxed);
                        // A code among it: its notice at once, as the window's fetch tells it
                        // (`backend::notify_codes`), only with the phone in hand (`codes`): a
                        // round at night or in a pause, the phone put away, never wakes you for a
                        // code someone else asked for, or a forged one; it waits on the Porch.
                        if codes && !report.first && !report.new.is_empty() {
                            crate::backend::notify_codes(&hours_kept, &report.new);
                        }
                        // Its ties to projects, the tasks routes make of it, your rules, as the
                        // window does them (`arrivals`): once the step's exchange brought what
                        // other devices did and undid, before your spam filter moves anything.
                        let read = exchanged.wait();
                        crate::arrivals::in_background(&hours_kept, &report.new, report.first);
                        // Mail's topics: the new mail judged by the topics' table, then some of the mail kept (docs/topics.md, "The model").
                        crate::topics::after_fetch(account, &report.new);
                        // The sorting on the server, as the window does it (`sorting`): what your
                        // spam filter moves, what your mail filters do (docs/client.md, "Filters"),
                        // this phone's to do while it keeps the sorting, a phone first. What the
                        // filters would take quietly is held back from the notifications, and told
                        // as new mail if they could not act on it.
                        // Forged mail first, into its folder once chosen (docs/porch.md, "Forged mail"), only on the
                        // other devices' words this exchange read (review of the second build, SF3).
                        let filtered = crate::sorting::after_fetch(&SORTING, account, &report.new, report.first, 0, || read).filtered;
                        // What this phone moved there that you said since is genuine: back where it came from,
                        // whoever sorts the account now (third review, 6).
                        if read {
                            crate::spam::forged_bring_back(account);
                        }
                        written.fetch_or(filtered.claims_written, Ordering::Relaxed);
                        if !filtered.problem.is_empty() {
                            eprintln!("sioul: steps: an account: {}", filtered.problem);
                        }
                        crate::mailnote::arrived(&hours_kept, &account.id, &report.new, report.first);
                        crate::mailnote::unfiltered(&hours_kept, &account.id, &filtered.tell);
                        came |= !filtered.tell.is_empty();
                        any.fetch_or(came, Ordering::Relaxed);
                    }
                    Err(e) => eprintln!("sioul: steps: an account: {e:?}"),
                }
            });
        }
    });
    issues.close();
    // A topics' table that just arrived judges the mail kept here, some at each step (docs/topics.md, "The model").
    let _ = sioul_core::topics::judging::judge_kept(config, 500);
    let any = any.into_inner();
    if any {
        crate::homecard::mail_came(hours);
    }
    Fetched { claims_written: written.into_inner(), bytes: bytes.into_inner() }
}

/// The accounts a background round fetches: those fetched in the background
/// (`Account::syncs`), but one whose password a server refused on this
/// device (`refused`: `hostclock::logins_refused`). Nothing would reach that
/// server anyway (`hostclock`), but each round read its keyring entry and
/// said the same refusal in the log again, at every step, all night (a
/// phone's log, 16 December 2026). The account's card says it once and
/// offers to give the password again; given, its refusal is lifted and the
/// next round fetches it.
fn fetched_here<'a>(accounts: &'a [sioul_core::config::Account], refused: &'a [(String, String)]) -> impl Iterator<Item = &'a sioul_core::config::Account> + 'a {
    accounts.iter().filter(move |a| a.syncs() && !sioul_sync::hostclock::refuses(a, refused))
}

/// What a step's fetch did (`fetch_mail`): whether this phone's page of the
/// logbook of claims was written; the new messages' bytes.
struct Fetched {
    claims_written: bool,
    bytes: u64,
}

/// The files another device wrote that the sync app just put in the sharing
/// folder (`StepService`'s watch: their names, "/" between them), each one
/// the pull brought already, the same here as fetched (`remote::overlay`):
/// whole for a small file, by its size for a larger one (a log's round, which
/// only grows). Nothing new to read: the folder's step is left out. Not when
/// nothing is fetched beside the folder, nor for a name not known.
fn brought_already(folder: &Path, names: &str) -> bool {
    const SMALL: u64 = 64 << 10;
    let Some(fetched) = sioul_sync::remote::overlay(folder) else { return false };
    let names: Vec<&str> = names.split('/').filter(|n| !n.is_empty() && *n != "." && *n != "..").collect();
    let same = |name: &str| {
        let (here, there) = (folder.join(name), fetched.join(name));
        match (crate::files::metadata(&here), crate::files::metadata(&there)) {
            (Ok(a), Ok(b)) if a.present_file() && b.present_file() && a.len() == b.len() => a.len() > SMALL || crate::files::read(&here).ok() == crate::files::read(&there).ok(),
            _ => false,
        }
    };
    !names.is_empty() && names.iter().all(|name| same(name))
}

/// The sharing's full rounds wait while the connection is measured slow
/// (`share::set_frugal`: a round restating the records, a megabyte or two
/// sent whole, waits while this device appended less than four), as the
/// window's exchanges have them. While a bulk import of texts goes on, none
/// starts at all: `share::exchange_here` says so before each exchange, an
/// alarm's too (`share::set_importing`).
fn rounds_wait() {
    let memory = sioul_core::config::state_dir().join("share").join("memory.json");
    sioul_sync::share::set_frugal(&memory, sioul_sync::remote::Sending::load(&memory).slow());
}

/// The background service's notification as things stand now (StepService;
/// docs/android.md, "In the background"; docs/notifications.md, "What stays
/// a status"): {at, title, text, calls}. Its title, fixed words ("Sioul keeps
/// your devices in step"), never the time of day, which would wake the phone
/// at each change of time only to say it; its text, while this phone screens
/// calls only, the calls screened or every call ringing until when; `calls`,
/// the words of its buttons (`calls::words`), shown while calls are screened.
pub(crate) fn note(hours: &crate::hours::Hours) -> serde_json::Value {
    let calls = crate::calls::words();
    let text = match (calls["screening"] == true, calls["through"] == true) {
        (false, _) => String::new(),
        (true, true) => calls["line"].as_str().unwrap_or_default().to_string(),
        (true, false) => tr().text("steps-note-calls-screened", None),
    };
    // "Let everything through", said first while it lasts (docs/do-not-disturb.md).
    let mut through = through_words(crate::everywhere::reachable(hours).filter(|r| r.all), &sioul_core::zone::now(), tr());
    if calls["through"] == true && through["on"] == true {
        // Two stops side by side: each says what it stops.
        let mut args = sioul_core::i18n::args();
        args.set("name", tr().text("through-say", None));
        through["stop"] = tr().text("now-stop-one", Some(&args)).into();
    }
    let text = match through["line"].as_str().filter(|l| !l.is_empty()) {
        Some(line) if text.is_empty() => line.to_string(),
        Some(line) => format!("{line}\n{text}"),
        None => text,
    };
    let at = jiff::Timestamp::now().as_millisecond();
    serde_json::json!({ "at": at, "title": tr().text("dnd-steps-note", None), "text": text, "calls": calls, "through": through })
}

/// The persistent notification's words for "Let everything through"
/// (StepService's buttons): {on, line, quarter, open, stop, minutes, public}:
/// while off, its two buttons, for a quarter of an hour and until you stop
/// it; while on, what lets through until when, and Stop; `public`, the
/// words shown on the lock screen, where the buttons are too.
pub(crate) fn through_words(reach: Option<sioul_core::everywhere::Reach>, now: &jiff::Zoned, tr: &sioul_core::i18n::Translator) -> serde_json::Value {
    let mut minutes = sioul_core::i18n::args();
    minutes.set("name", tr.text("through-say", None));
    minutes.set("end", tr.text("reach-len-15", None));
    let line = reach.as_ref().map(|r| match r.until.and_then(|u| jiff::Timestamp::from_second(u).ok()) {
        Some(until) => {
            let mut args = sioul_core::i18n::args();
            args.set("until", until.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string());
            tr.text("through-line", Some(&args))
        }
        None => tr.text("through-line-open", None),
    });
    serde_json::json!({
        "on": reach.is_some(),
        "line": line.unwrap_or_default(),
        "quarter": tr.text("now-say-one", Some(&minutes)),
        "open": tr.text("through-open", None),
        "stop": tr.text("through-stop-short", None),
        "minutes": sioul_core::everywhere::THROUGH_MINUTES,
        "public": tr.text("through-public", None),
    })
}

/// The notification's words told to the background service at once
/// (StepService.call "note"; after each apply in Sioul's own process: a press
/// of the switch, the phone's own do-not-disturb heard, the tile, a mode's
/// end, another device's change, the calls' switch, the window's minute), so
/// that it says the state now without waiting for its next step. Java shows
/// them only when they changed, and never words older than those shown: no
/// copy kept here, which the service's own steps would make stale. Nothing
/// on a computer, nor from the service's own process, whose step says it.
pub(crate) fn tell_note(hours: &crate::hours::Hours) {
    if !cfg!(target_os = "android") || in_service() {
        return;
    }
    java("note", &note(hours).to_string());
}

/// Whether the phone keeps its two-minute steps (docs/android.md, "Its
/// rhythm"), as the devices' entries read now (the folder and the last
/// pull's copy): another device in use (`sioul_sync::devices::others_in_use`:
/// while you are awake, a computer whose Sioul runs; while you sleep, only one
/// someone is at); or, while you sleep, a dose due and not marked while
/// another device runs (`health::dose_open_now`): a mark made there comes
/// within the two minutes, not at the phone's next slow look (docs/health.md,
/// "Knowing"). Read before the step's pull, for whether it pulls at once, and
/// again after it, for when the next step comes (`step`).
fn keeps_close(asleep: bool) -> bool {
    let Some((own, entries)) = crate::devices::entries() else { return false };
    keeps_close_of(&entries, &own, jiff::Timestamp::now().as_second(), asleep, crate::health::dose_open_now)
}

/// `keeps_close`, from what was read: the devices' entries, this phone's
/// id, now, you asleep, and whether a dose is due and not marked (asked only
/// when it decides).
fn keeps_close_of(entries: &[sioul_sync::devices::Entry], own: &str, now: i64, asleep: bool, dose_open: impl FnOnce() -> bool) -> bool {
    use sioul_sync::devices::others_in_use;
    others_in_use(entries, own, now, asleep) || (asleep && others_in_use(entries, own, now, false) && dose_open())
}

/// One step of the background service (see the module's words): its answer
/// for Java, {next (seconds), folder, own, title, text, channel, calls, stop},
/// or {skip} for a folder's step with nothing new (the alarm left as it is).
/// `reason`: `alarm`, `folder:<names>` ("/" between them), `messages`,
/// `heard`, `calls`, `start`, `restart`.
/// This app's bytes received and sent over every network since the phone
/// started, as Android counts them (`TrafficStats`, Java's « learn-net »):
/// both of Sioul's processes, the window's too. None where Android does not
/// say (a computer, an old phone).
fn uid_bytes() -> Option<crate::share::Bytes> {
    let said = java("learn-net", "{}");
    Some((said.get("rx")?.as_u64()?, said.get("tx")?.as_u64()?))
}

/// A step's network in one line of the log, cheap to read the morning after
/// (16 December 2026: 300 MB in a night, and nothing said where it went):
/// « sioul-perf: step net: all 2513408/12034; sharing 140233/3021; sealed
/// 0/0; mail 12034/0; other 2361141/9013 », bytes received/sent. `all`,
/// Android's count over the step (none: unknown, and no « other »); each
/// part's own count; « other », what is left of `all`.
fn net_line(all: Option<crate::share::Bytes>, parts: &[(&str, crate::share::Bytes)]) -> String {
    let said = |(received, sent): crate::share::Bytes| format!("{received}/{sent}");
    let mut line = String::from("sioul-perf: step net: ");
    let mut pieces: Vec<String> = Vec::new();
    pieces.push(format!("all {}", all.map_or_else(|| "?".to_string(), said)));
    pieces.extend(parts.iter().map(|(name, bytes)| format!("{name} {}", said(*bytes))));
    if let Some(all) = all {
        let counted = parts.iter().fold((0u64, 0u64), |sum, (_, bytes)| (sum.0 + bytes.0, sum.1 + bytes.1));
        pieces.push(format!("other {}", said((all.0.saturating_sub(counted.0), all.1.saturating_sub(counted.1)))));
    }
    line.push_str(&pieces.join("; "));
    line
}

fn step(hours: &crate::hours::Hours, reason: &str) -> serde_json::Value {
    let config = load_config();
    let Some((own, vault)) = crate::share::vault() else { return serde_json::json!({ "stop": true }) };
    let Some((folder, _)) = vault else {
        // Sharing off: nothing to keep in step; the service ends until it is on again.
        return serde_json::json!({ "stop": true });
    };
    if !config.dnd.background {
        // The steps turned off: the sorting of new mail given back, your computers sort it at once.
        crate::sorting::close();
        return serde_json::json!({ "stop": true });
    }
    // This phone keeps the sorting of new mail while its steps run (`sorting`): its claim
    // renewed at each step, before the exchange, so that this step's send carries it.
    crate::sorting::renew(&SORTING, 0);
    let (reason, names) = reason.split_once(':').unwrap_or((reason, ""));
    // A file the sync app just wrote that the pull brought already: nothing new to read.
    if reason == "folder" && brought_already(&folder, names) {
        return serde_json::json!({ "skip": true });
    }
    // 1. The others' news: at an alarm, Sioul's own pull from the server while it
    // works, else the sync app asked first and given twenty seconds
    // (`share::exchange_here`), unless you sleep and the phone need not keep
    // close (nothing is coming: the pull's own pace is enough); a file the sync
    // app just wrote, read at once. Whether it keeps close, as the last pull left
    // the others' entries: read again after this step's pull, for the next step.
    let (asleep, paused) = crate::everywhere::rest_now(hours);
    let asleep = asleep && !paused;
    let in_use = keeps_close(asleep);
    // This app's bytes over the network as Android counts them, before the step's work (« step net »).
    let net_before = uid_bytes();
    // 3, begun now: mail at its rhythm, fetched beside the exchange, so that the
    // step's network comes in one burst; then what waited and may come now
    // ("The Porch opens"), at the mail's rhythm. Waited for before the answer.
    let started = jiff::Timestamp::now().as_second();
    // The moment looked at, mail fetched or not: a time that begins between two rounds is seen
    // within a step (`mailnote::look`, review of phase 2, L1).
    crate::mailnote::look(hours);
    // A round every quarter of an hour all day, every hour while you sleep, whatever reaches you
    // (B79): what it fetches is sorted on the server and told only as the matrix lets it through,
    // after this step's exchange (`mail_round`). Some mail that could be told now, or a code
    // wanted, keeps the quarter of an hour at night; a time that tells beginning brings one at once.
    let (tells_mail, tells) = tellable(hours, &config);
    // The phone unlocked lately, the faster fetch turned on here (`[dnd] code_fetch`, off unless you turn
    // it on): for ten minutes while it stays in use, a code may be on its way (`code_expected`).
    let unlocked = if code_fetch(&config) { unlocked_at() } else { 0 };
    let expecting = code_expected(unlocked, started, unlocked > 0 && phone_in_use());
    let (exchanged_said, exchanged) = std::sync::mpsc::channel::<bool>();
    let every = mail_every(asleep, tells, sioul_sync::filters::owes());
    let opens = tells_mail && !TOLD.load(Ordering::Relaxed);
    // A code this round fetches is told only with the phone in hand (B1 of the review).
    let codes = codes_now(hours, &config);
    let due = mail_due(&config, started, MAILED.load(Ordering::Relaxed), every, opens) || (expecting && code_round_due(&config, started, MAILED.load(Ordering::Relaxed)));
    let mut mail = due.then(|| {
        MAILED.store(started, Ordering::Relaxed);
        TOLD.store(tells_mail, Ordering::Relaxed);
        let hours_kept = hours.clone();
        crate::spawn_named("steps", move || mail_round(&hours_kept, exchanged, codes))
    });
    // 6, begun now beside the mail: your availabilities' calendars, a token
    // check each, a pull and a rewrite only when one changed, at most every
    // quarter of an hour awake and every hour asleep (`mirrors::background_step`).
    let every = if asleep { AVAILABILITY_ASLEEP } else { AVAILABILITY_AWAKE };
    // 8, begun now beside the mail too, while you are awake: the calendars
    // subscribed by their address whose time has come, at most every six
    // hours (`subscriptions::background_step`).
    let subscribed = (!asleep && !config.agenda.subscriptions.is_empty() && started - SUBSCRIBED_AT.load(Ordering::Relaxed) >= SUBSCRIBED_EVERY - 30).then(|| {
        SUBSCRIBED_AT.store(started, Ordering::Relaxed);
        let hours = hours.clone();
        crate::spawn_named("steps", move || crate::subscriptions::background_step(&hours))
    });
    let calendars = (config.agenda.availabilities.iter().any(|a| !a.mirrors.is_empty()) && started - CHECKED.load(Ordering::Relaxed) >= every - 30).then(|| {
        CHECKED.store(started, Ordering::Relaxed);
        crate::spawn_named("steps", || crate::mirrors::background_step(&load_config()))
    });
    // Expecting a call pressed on the notification: carried into the switch
    // and the calls' table first, and sent at once, the sync app not waited for.
    let pressed = reason == "calls";
    let calls = if pressed { Some(crate::calls::step(hours, true)) } else { None };
    // A press heard from this phone's own do-not-disturb (DndReceiver): sent at once too; and
    // a message's line for your computers (`phonemsgs`, the listener's "messages").
    // At the unlock, a code's round is not kept waiting for the sync app.
    let fetch_first = reason != "folder" && reason != "heard" && reason != "messages" && reason != "unlocked" && !pressed && (in_use || !asleep);
    rounds_wait();
    let (exchanged, mut sharing_bytes) = crate::share::exchange_here_counted(hours, fetch_first);
    // Notes, papers and letters as plain files on your server, where the sharing runs, when due (`plainsync`).
    let plain = crate::spawn_named("steps", crate::plainsync::background_step);
    // The exchange done: the mail round may tell what it fetched, what another device told now known,
    // and move forged mail when it read the other devices' words.
    let _ = exchanged_said.send(exchange_read(&exchanged));
    drop(exchanged_said);
    // When the sharing last heard from each other device, for this phone's windowless readers of
    // the do-not-disturb switch (review 16 R16-8: written by the window alone, it went stale).
    if matches!(exchanged, Some(Ok(_))) {
        crate::share::note_heard_here();
    }
    // New mail's notification taken away once each message it told is settled on any device, at
    // every step, a mail round or not (review of phase 2, M1): the words this exchange brought.
    crate::notices::withdraw_if_settled();
    // Your rules: what another device undid taken back here, what waits tried again, the
    // papers kept unchecked read where an antivirus can (`arrivals::settle_in_background`).
    crate::arrivals::settle_in_background(hours);
    // The medicines' stock follows the doses as this exchange left them: the lines they ask
    // for, in this device's own file of movements (`healthsupplies::settle`).
    crate::health::settle_stock();
    // The home screen's list cards: what another device ticked or wrote, brought by this exchange.
    crate::listcard::here();
    // Reachable, or someone on Always through, brought by this exchange: a round now, if it turned
    // due (review of phase 2, L4); its exchange is the one just done.
    if mail.is_none() {
        let config = load_config();
        let now = jiff::Timestamp::now().as_second();
        let (tells_mail, tells) = tellable(hours, &config);
        if mail_due(&config, now, MAILED.load(Ordering::Relaxed), mail_every(asleep, tells, sioul_sync::filters::owes()), tells_mail && !TOLD.load(Ordering::Relaxed)) {
            MAILED.store(now, Ordering::Relaxed);
            TOLD.store(tells_mail, Ordering::Relaxed);
            let (done, said) = std::sync::mpsc::channel::<bool>();
            let _ = done.send(exchange_read(&exchanged));
            drop(done);
            let codes = codes_now(hours, &config);
            let hours_kept = hours.clone();
            mail = Some(crate::spawn_named("steps", move || mail_round(&hours_kept, said, codes)));
        }
    }
    // Whether anything came or went, for the next step's spacing (`spaced`).
    let mut news = !quiet_exchange(&exchanged);
    rearm_after(exchanged);
    // texts and replies: the requests this exchange brought, decided and handed over now, their
    // outcomes shared at once; a batch of the import too, the full rounds waiting while it goes on.
    let replied = crate::replies::phone_step();
    if crate::texts::phone_step() || replied {
        news = true;
        rounds_wait();
        let (again, bytes) = crate::share::exchange_here_counted(hours, false);
        sharing_bytes = (sharing_bytes.0 + bytes.0, sharing_bytes.1 + bytes.1);
        rearm_after(again);
    }
    // The others' sealed notes and papers this phone waits for, fetched
    // from the server by their names beside the mail (`share::fetch_wanted_here`;
    // Sioul keeping the folder itself, `blobs/` listed too when due): the
    // window's exchange writes them, offline too (this step's reads no notes);
    // the spam filter's table, the next step's. Waited for before the answer,
    // with the mail; never by a dose's alarm.
    let wanted = crate::spawn_named("steps", crate::share::fetch_wanted_here);
    // The copies beside drafts that hold an encrypted message's text in
    // clear, and their earlier versions, encrypted again, after this step's
    // exchange and beside the mail: never on a dose's alarm (review of 19
    // October 2026, F9). Waited for before the answer, as the mail is.
    let look = crate::spawn_named("steps", crate::crypto::seal_clear_drafts);
    // The calls' table as your devices' news left it, and the notification's words for them.
    let calls = calls.unwrap_or_else(|| crate::calls::step(hours, false));
    // 2. Do-not-disturb: Sioul's own process asked when what it should ask changed.
    let (signature, line) = crate::everywhere::wanted(hours);
    if let Ok(mut poked) = POKED.lock()
        && (poked.0 != signature || poked.1 != line)
    {
        java("poke", "{}");
        *poked = (signature, line.clone());
    }
    // The notification's words shown now, before mail ends, which may take a while.
    java("note", &note(hours).to_string());
    // 3. Mail, done: every account fetched and its batch told (no wait after it).
    let mail_bytes = match mail.map(std::thread::JoinHandle::join) {
        Some(Ok(bytes)) => bytes,
        Some(Err(_)) => {
            eprintln!("sioul: steps: mail stopped short");
            0
        }
        None => 0,
    };
    // 6, done: the availabilities' calendars looked at, their mirrors sent.
    if let Some(calendars) = calendars
        && calendars.join().is_err()
    {
        eprintln!("sioul: steps: availability stopped short");
    }
    // 8, done: the subscribed calendars due read, each copy replaced whole or kept.
    if let Some(subscribed) = subscribed
        && subscribed.join().is_err()
    {
        eprintln!("sioul: steps: subscribed calendars stopped short");
    }
    // 7. The spam filter's and the topics' training by itself, once a week
    // while the phone charges with its screen off (`spam::background_step`):
    // on a thread of this process, under a wake lock of its own, never waited for.
    #[cfg(target_os = "android")]
    crate::spam::background_step(hours);
    // 8. The extensions enabled and signed in on this phone, every three
    // hours (`extensions::background_step`, docs/extensions.md): on a thread
    // of this process, waited for with the sealed files below at most.
    let extensions_hours = hours.clone();
    let extensions = crate::spawn_named("steps", move || {
        // One may have started the day at a measured waking: the meals laid from it, and the doses tied to them.
        if crate::extensions::background_step() {
            crate::health::day_written(&extensions_hours);
        }
    });
    // The sealed files waited for, twenty-five seconds more at most: a large
    // paper on a slow line goes on without holding the step (asked again
    // later if it is cut).
    let until = std::time::Instant::now() + std::time::Duration::from_secs(25);
    while !(wanted.is_finished() && look.is_finished() && extensions.is_finished() && plain.is_finished()) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // The step's network, by part, in one line (docs/android.md, "Its cost"): what Android
    // counted for the app over the step, and what each part counted of its own; the rest
    // is the others (calendars, plain files, extensions, texts) and the window's process.
    // The sealed files still on their way are counted at a later step, by Android.
    let sealed_bytes = if wanted.is_finished() { wanted.join().unwrap_or_default() } else { crate::share::Bytes::default() };
    let all = net_before.zip(uid_bytes()).map(|(before, after)| (after.0.saturating_sub(before.0), after.1.saturating_sub(before.1)));
    eprintln!("{}", net_line(all, &[("sharing", sharing_bytes), ("sealed", sealed_bytes), ("mail", (mail_bytes, 0))]));
    // Whether the phone keeps close, read again now that this step's pull brought
    // the others' entries: someone back at a computer, a dose marked there, seen
    // from this step on, not one slow step later (review of battery part C, F1).
    let close = keeps_close(asleep);
    // Looks in a row that found nothing new, while you are awake and nobody's
    // device is in use: the next one spaced (`spaced`); anything else, five minutes again.
    let screening = calls["screening"] == true || calls["through"] == true;
    let quiet = if spaced(reason, asleep, in_use || close, news, screening, doses_ahead) { QUIET.fetch_add(1, Ordering::Relaxed).saturating_add(1) } else {
        QUIET.store(0, Ordering::Relaxed);
        0
    };
    // The notification's words now (fixed: no step is asked to change them at a change of time).
    let now = jiff::Timestamp::now().as_second();
    let note = note(hours);
    let mailed = MAILED.load(Ordering::Relaxed);
    let after = next_step(close, asleep, quiet);
    // Spaced looks (awake only) never past mail's next round: a round every quarter of an hour by day.
    let syncs = config.accounts.iter().any(sioul_core::config::Account::syncs);
    let next = if quiet > 0 { mail_cap(after, now, mailed, syncs) } else { after };
    // Nothing fetched could be told now (sleep, a pause, every address resting): the next step no
    // later than the end of this time, so that its first round and "The Porch opens" come then,
    // not a step later (`mail_due`'s `opens`).
    let resting = !tells_mail && syncs;
    let next = rest_cap(next, now, resting.then(|| crate::hours::mode_now(hours).until.map(|until| until.timestamp().as_second())).flatten());
    // A code may be on its way: the next step within two minutes, while it may.
    let next = if code_expected(unlocked, now, expecting) { next.min(CODE_MAIL_EVERY) } else { next };
    let words = words();
    serde_json::json!({
        "next": next,
        "folder": folder.display().to_string(),
        "own": own,
        "at": note["at"],
        "title": note["title"],
        "text": note["text"],
        "channel": words["channel"],
        "calls": calls,
        "through": note["through"],
        "stop": false,
        // Java asks a step at the unlock only while the faster fetch is on (`StepService.unlockedStep`).
        "code_fetch": code_fetch(&config),
    })
}

/// Java's step (StepService, on its worker thread, the phone kept awake).
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `reason` is null or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_steps_step(hours: *const std::ffi::c_void, reason: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `reason` is not null here, and a C string valid for the call, as this function's contract says.
    let reason = if reason.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(reason) }.to_string_lossy().to_string() };
    let answer = std::panic::catch_unwind(|| step(&hours, &reason)).unwrap_or_else(|_| serde_json::json!({ "next": STEP_AWAKE }));
    crate::alarms::handed(answer.to_string())
}

/// The background service's card's words now, without a step
/// (StepService.nativeNote, in the service's own process, on a thread of
/// Java's): `note`. A press of the card's calls' buttons shows at once, since
/// `calls::words` reads the press Java has just written; the step that shares
/// it may wait behind a step under way, and runs none while the window shows.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_steps_note(hours: *const std::ffi::c_void) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    let answer = std::panic::catch_unwind(|| note(&hours).to_string()).unwrap_or_default();
    crate::alarms::handed(answer)
}

/// Java says this process is the background service's: Android's modes are
/// never touched from it (`everywhere::apply` runs in Sioul's own process).
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_steps_in_service() {
    IN_SERVICE.store(true, Ordering::Relaxed);
    // No window here: what its steps write (mail fetched, a sync's items) is stamped for
    // the window's process, which watches the stamps while Sioul shows (`changes::watch`).
    sioul_core::changes::stamp_for_the_window();
    // It exchanges every few minutes for days: the sharing's memory and its
    // logs of lines kept between exchanges, not read again at each (`share::set_keeping`).
    sioul_sync::share::set_keeping(true);
}

/// A step passed over because Sioul's window shows and exchanges by itself
/// (StepService, on its worker's thread, once a step ran in this process):
/// what is kept here of the sharing and no longer stands goes
/// (`share::let_go_stale`), its memory handed back to the system.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_steps_passed() {
    let _ = std::panic::catch_unwind(|| {
        if sioul_sync::share::let_go_stale() {
            crate::perf::hand_back();
        }
    });
}

/// Do-not-disturb applied in Sioul's own process (DndReceiver): asked by the
/// service, at its next end, after a restart.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_dnd_apply(hours: *const std::ffi::c_void) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    let answer = std::panic::catch_unwind(|| {
        crate::everywhere::apply(&hours);
        crate::everywhere::moment(&hours).to_string()
    })
    .unwrap_or_default();
    crate::alarms::handed(answer)
}

/// A change of this phone's own do-not-disturb, heard as it happened
/// (DndReceiver, in Sioul's own process): {on}, the system's state. A press of
/// the switch when it disagrees with what holds (`everywhere::heard_from_system`).
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `json` is null or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_dnd_heard(hours: *const std::ffi::c_void, json: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `json` is not null here, and a C string valid for the call, as this function's contract says.
    let json = if json.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(json) }.to_string_lossy().to_string() };
    let answer = std::panic::catch_unwind(|| {
        let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        if let Some(on) = asked["on"].as_bool() {
            crate::everywhere::heard_from_system(&hours, on);
        }
        crate::everywhere::moment(&hours).to_string()
    })
    .unwrap_or_default();
    crate::alarms::handed(answer)
}

/// Sioul's switch pressed on the phone's quick-settings tile (DndTile, through
/// DndReceiver, in Sioul's own process).
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_dnd_toggle(hours: *const std::ffi::c_void) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    let answer = std::panic::catch_unwind(|| {
        crate::everywhere::toggle_here(&hours);
        crate::everywhere::moment(&hours).to_string()
    })
    .unwrap_or_default();
    crate::alarms::handed(answer)
}

/// "Let everything through" pressed on the phone's persistent notification
/// (StepService's buttons, through DndReceiver, in Sioul's own process):
/// {on, minutes, at} (minutes 0: until you stop it; `at`, when the receiver
/// heard it, Unix milliseconds, now when unsaid). Answers the notification's
/// words now.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `json` is null or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_dnd_through(hours: *const std::ffi::c_void, json: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `json` is not null here, and a C string valid for the call, as this function's contract says.
    let json = if json.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(json) }.to_string_lossy().to_string() };
    let answer = std::panic::catch_unwind(|| {
        let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        let minutes = asked["minutes"].as_i64().filter(|m| *m > 0);
        let pressed = asked["at"].as_i64().filter(|at| *at > 0).unwrap_or_else(|| jiff::Timestamp::now().as_millisecond());
        crate::everywhere::through_pressed(&hours, asked["on"].as_bool().unwrap_or(false), minutes, pressed);
        note(&hours).to_string()
    })
    .unwrap_or_default();
    crate::alarms::handed(answer)
}

/// A background step's exchange, said when it failed. One that brought a
/// medicine's change, a mark or a take back from another device has handed
/// Android the doses' alarms anew already, as every exchange that wrote the
/// health files does, wherever it runs (`share::exchanged`,
/// `alarms::health_written`; review of 36002ea's check, A2): a move made
/// elsewhere rings here at its new time, a dose marked there rings no more,
/// and the reminder of a dose gone is taken away, to come back with it.
fn rearm_after(exchanged: Option<Result<sioul_sync::share::Outcome, String>>) {
    if let Some(Err(e)) = exchanged {
        eprintln!("sioul: steps: {e}");
    }
}

/// A press made on this phone outside the window (a system's change heard,
/// the tile): sent at once by the background service, or, while it does not
/// run, by this process itself (one exchange, the sync app not asked first).
/// Nothing on a computer: the window sends its own.
pub(crate) fn send_now(hours: &crate::hours::Hours) {
    if !cfg!(target_os = "android") {
        return;
    }
    if java("heard", "{}")["stepped"] != true
        && let Some(Err(e)) = crate::share::exchange_here(hours, false)
    {
        eprintln!("sioul: do-not-disturb: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The persistent notification's "Let everything through" (asked for on
    /// 2 December 2026): off, its two buttons; on, what lets through until
    /// when and Stop; on the lock screen, Sioul's name alone; in the
    /// language of the person.
    #[test]
    fn the_persistent_notification_offers_to_let_everything_through() {
        let now: jiff::Zoned = "2026-12-02T14:17[Europe/Paris]".parse().unwrap();
        for lang in ["en", "fr"] {
            let tr = sioul_core::i18n::Translator::new(lang);
            let off = through_words(None, &now, &tr);
            assert_eq!(off["on"], false);
            assert_eq!(off["line"], "");
            assert_eq!(off["quarter"], if lang == "fr" { "Tout laisser passer, 15 min" } else { "Let everything through, 15 min" });
            assert_eq!(off["open"], tr.text("through-open", None));
            assert_eq!(off["minutes"], 15);
            assert_eq!(off["public"], "Sioul", "nothing of yours on the lock screen");
            let until = now.timestamp().as_second() + 15 * 60;
            let reach = sioul_core::everywhere::Reach { since: now.timestamp().as_second(), until: Some(until), from: "phone".into(), open: false, all: true };
            let on = through_words(Some(reach.clone()), &now, &tr);
            let mut args = sioul_core::i18n::args();
            args.set("until", "14:32");
            assert_eq!(on["on"], true);
            assert_eq!(on["line"], tr.text("through-line", Some(&args)));
            assert!(on["line"].as_str().unwrap().contains("14:32"));
            assert_eq!(on["stop"], tr.text("through-stop-short", None));
            let open = through_words(Some(sioul_core::everywhere::Reach { until: None, open: true, ..reach }), &now, &tr);
            assert_eq!(open["line"], tr.text("through-line-open", None));
        }
    }

    /// The card's words asked without a step (StepService.nativeNote, after
    /// a press of its calls' buttons, 15 December 2026): the whole of what a
    /// step says of the card, in one JSON text Java reads, made now.
    #[test]
    fn the_card_s_words_come_without_a_step() {
        let before = jiff::Timestamp::now().as_millisecond();
        // SAFETY: no handle (null): the call makes its own.
        let text = unsafe { sioul_steps_note(std::ptr::null()) };
        assert!(!text.is_null());
        // SAFETY: just handed by `sioul_steps_note`, a C string, given back below.
        let said = unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy().to_string();
        // SAFETY: handed by `sioul_steps_note` and not used after.
        unsafe { crate::alarms::sioul_string_free(text) };
        let note: serde_json::Value = serde_json::from_str(&said).expect("JSON Java reads");
        assert!(note["at"].as_i64().unwrap_or(0) >= before, "made now: never left aside as older than the words shown");
        assert_eq!(note["title"], tr().text("dnd-steps-note", None));
        assert!(note["text"].is_string());
        assert!(note["calls"].is_object(), "the calls' buttons' words, empty where this device screens no call");
        assert_eq!(note["through"]["quarter"], through_words(None, &sioul_core::zone::now(), tr())["quarter"]);
    }

    #[test]
    fn the_rhythm_follows_the_other_devices_and_the_night() {
        assert_eq!(next_step(true, false, 0), 120);
        assert_eq!(next_step(true, true, 0), 120, "a device in use at night: its news stays fresh");
        assert_eq!(next_step(false, true, 0), 900);
        assert_eq!(next_step(false, false, 0), 300);
        // Quiet looks in a row, awake: ten minutes, then fifteen, mail's own rhythm, and no further.
        assert_eq!([1, 2, 3, 40].map(|quiet| next_step(false, false, quiet)), [600, 900, 900, 900]);
        assert_eq!(STEP_QUIET[2], MAIL_EVERY, "each spaced wake carries the mail");
        // Mail resting until waking: the step at waking, not a step later; never sooner than a minute.
        assert_eq!(rest_cap(15 * 60, 1_000, Some(1_000 + 600)), 601);
        assert_eq!(rest_cap(15 * 60, 1_000, Some(1_000 + 20 * 60)), 15 * 60, "a step comes first anyway");
        assert_eq!(rest_cap(15 * 60, 1_000, Some(1_010)), 60);
        assert_eq!(rest_cap(15 * 60, 1_000, None), 15 * 60, "no rest, or its end unknown (a pause)");
        // Never while another device is in use, nor at night, whose fifteen minutes stay.
        assert_eq!(next_step(true, false, 5), 120);
        assert_eq!(next_step(false, true, 5), 900);
    }

    /// Only an alarm's look that found nothing, while you are awake, nobody's
    /// device in use and no dose within the week, counts as quiet; anything
    /// else brings the five minutes back.
    #[test]
    fn only_a_quiet_look_spaces_the_next() {
        let no_dose = || false;
        assert!(spaced("alarm", false, false, false, false, no_dose));
        assert!(!spaced("alarm", true, false, false, false, no_dose), "asleep: the night's fifteen minutes, as before");
        assert!(!spaced("alarm", false, true, false, false, no_dose), "another device in use: two minutes, as before");
        assert!(!spaced("alarm", false, false, true, false, no_dose), "something came or went");
        assert!(!spaced("alarm", false, false, false, true, no_dose), "calls screened here: a computer's Expecting a call within five minutes");
        assert!(!spaced("alarm", false, false, false, false, || true), "a dose within the week");
        for reason in ["folder", "messages", "heard", "calls", "start", "restart"] {
            assert!(!spaced(reason, false, false, false, false, no_dose), "{reason}: news itself");
        }
        // The doses are asked last, and only when the rest would space the step.
        assert!(!spaced("alarm", false, true, false, false, || panic!("asked")));
        use sioul_sync::share::Outcome;
        let quiet = || Outcome { quiet: true, ..Outcome::default() };
        assert!(quiet_exchange(&None) && quiet_exchange(&Some(Ok(quiet()))));
        assert!(!quiet_exchange(&Some(Ok(Outcome { received: 1, ..quiet() }))));
        assert!(!quiet_exchange(&Some(Ok(Outcome { sent: 1, ..quiet() }))));
        assert!(!quiet_exchange(&Some(Ok(Outcome::default()))), "read and written");
        assert!(!quiet_exchange(&Some(Err("share-busy".into()))));
    }

    use sioul_sync::devices::{COMPUTER, Entry};

    /// The phone's id in the wake counts below.
    const PHONE_ID: &str = "7c41d09e-0000-4000-8000-000000000001";
    const DESK_ID: &str = "0b5e11a2-0000-4000-8000-000000000002";

    /// What one hour of the background service does on the network, as its
    /// steps pace it (`next_step`, `mail_due`, `remote::due`, `keeps_close_of`):
    /// its alarm steps, the pulls among them, the mail rounds fetched in their
    /// bursts (one burst a step: pull, send and mail together, on one
    /// connection), the steps a message for your computers or a text brings
    /// (twenty seconds after it, a burst of their own unless an alarm step
    /// comes within those seconds), the bursts in all (the modem woken once
    /// each), and the longest wait between two pulls (seconds): how late a
    /// computer's do-not-disturb may come.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct Hour {
        steps: u32,
        pulls: u32,
        mail: u32,
        messages: u32,
        wakes: u32,
        longest: i64,
    }

    /// An hour from `start`, after an hour run the same way (its rhythm
    /// settled), the desk as the server holds its entry at each moment
    /// (`desk`; none: no computer running), you asleep or not, a dose due and
    /// not marked or not, messages for your computers (or texts) heard at
    /// `heard` (seconds into the hour). In `step`'s order: whether the phone
    /// keeps close is read from the entry the last pull brought, before the
    /// step's pull (whether it pulls at once), and again after it (when the
    /// next step comes).
    /// `ahead`: a dose within the week (`doses_ahead`), which keeps the
    /// awake steps at five minutes; without one, quiet looks are spaced
    /// (`spaced`): with no computer running, nothing comes, every look quiet.
    fn an_hour(desk: &dyn Fn(i64) -> Option<Entry>, asleep: bool, dose: bool, ahead: bool, heard: &[i64]) -> Hour {
        use sioul_sync::remote::{Pace, State, due};
        let config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let start = 1_800_000_000;
        let warm = start - 3_600;
        let mut state = State { confirmed: warm - 86_400, tried: warm - 3_600, last: warm - 3_600, ..State::default() };
        let (mut hour, mut mailed, mut at) = (Hour::default(), warm - 3_600, warm);
        let (mut known, mut pulls, mut alarms): (Vec<Entry>, Vec<i64>, Vec<i64>) = (Vec::new(), Vec::new(), Vec::new());
        let mut quiet = 0;
        while at < start + 3_600 {
            let close = keeps_close_of(&known, PHONE_ID, at, asleep, || dose);
            let fetch_first = close || !asleep;
            let in_use = sioul_sync::devices::others_in_use(&known, PHONE_ID, at, asleep);
            let pace = Pace { phone: true, shown: false, in_use, urgent: fetch_first, step: if asleep { STEP_ASLEEP } else { STEP_AWAKE }, ..Pace::default() };
            let pulled = due(&state, at, pace);
            // What the desk says, its exchanges' times aside: changed, news (an exchange that reads it).
            let steady = |entries: &[Entry]| entries.iter().map(|e| (e.id.clone(), e.started, e.closed, e.working, e.active)).collect::<Vec<_>>();
            let mut news = false;
            if pulled {
                (state.tried, state.last) = (at, at);
                let fresh: Vec<Entry> = desk(at).into_iter().collect();
                news = steady(&fresh) != steady(&known);
                known = fresh;
                pulls.push(at);
            }
            let mail = mail_due(&config, at, mailed, mail_every(asleep, false, false), false);
            if mail {
                mailed = at;
            }
            if at >= start {
                hour.steps += 1;
                hour.pulls += u32::from(pulled);
                hour.mail += u32::from(mail);
                hour.wakes += u32::from(pulled || mail);
                alarms.push(at);
            }
            let after = keeps_close_of(&known, PHONE_ID, at, asleep, || dose);
            quiet = if spaced("alarm", asleep, close || after, news, false, || ahead) { quiet + 1 } else { 0 };
            let spaced_after = next_step(after, asleep, quiet);
            at += if quiet > 0 { mail_cap(spaced_after, at, mailed, true) } else { spaced_after };
        }
        // The longest wait between two pulls in the hour, the wait from its last one to the next step included.
        pulls.push(at);
        hour.longest = pulls.windows(2).filter(|w| w[1] > start).map(|w| w[1] - w[0]).max().unwrap_or(0);
        // A message's step, twenty seconds on (`StepService.SOON_MS`), the one
        // after it joining it (`Later.of`); an alarm step within them takes it along.
        let mut waiting: Option<i64> = None;
        for heard in heard.iter().map(|h| start + h) {
            if waiting.is_some_and(|at| heard <= at) {
                continue;
            }
            let at = heard + 20;
            waiting = Some(at);
            if !alarms.iter().any(|alarm| (heard..=at).contains(alarm)) {
                hour.messages += 1;
                hour.wakes += 1;
            }
        }
        hour
    }

    /// The desk's entry as the server holds it at `at`: in use since well
    /// before, someone at it or not (`active`; none: unsaid, as an older
    /// Sioul's or where its system says nothing), written at each export,
    /// each minute, whoever is at it.
    fn desk(active: Option<bool>) -> impl Fn(i64) -> Option<Entry> {
        move |at: i64| Some(Entry { id: DESK_ID.into(), kind: COMPUTER.into(), working: true, started: at - 86_400, exported: at - at.rem_euclid(60), active, ..Entry::default() })
    }

    /// The phone's network wakes in an hour, from the code, before and after
    /// battery part C (13 October 2026, and its review): with no computer
    /// running, a computer left on with nobody at it, a person at a computer,
    /// and a dose due and not marked. "Before" is the desk's entry as it was,
    /// saying nothing of anyone at it (as an older Sioul's still does): Sioul
    /// running counted. Only the sleep column changed: awake, a computer whose
    /// Sioul runs counts, as before. Each with a dose within the week, which
    /// keeps the awake steps at five minutes (`spaced`): as all of these were
    /// counted then; the steps spaced without one, below.
    #[test]
    fn the_phone_wakes_as_often_as_someone_may_be_at_a_computer() {
        let none = |_: i64| None;
        let (before, nobody, someone) = (desk(None), desk(Some(false)), desk(Some(true)));
        let wakes = |desk: &dyn Fn(i64) -> Option<Entry>, asleep: bool| an_hour(desk, asleep, false, true, &[]);
        // No computer running: unchanged, every five minutes awake, every fifteen asleep; since
        // 14 December 2026 a round of mail every hour at night, in one of those steps (B79).
        assert_eq!(wakes(&none, false), Hour { steps: 12, pulls: 12, mail: 4, messages: 0, wakes: 12, longest: 300 });
        assert_eq!(wakes(&none, true), Hour { steps: 4, pulls: 4, mail: 1, messages: 0, wakes: 4, longest: 900 });
        // A computer left on, nobody at it: thirty wakes an hour before, day and night alike;
        // now thirty while you are awake, as before, and four while you sleep.
        assert_eq!(wakes(&before, true), Hour { steps: 30, pulls: 30, mail: 1, messages: 0, wakes: 30, longest: 120 });
        assert_eq!(wakes(&before, false), Hour { steps: 30, pulls: 30, mail: 4, messages: 0, wakes: 30, longest: 120 });
        assert_eq!(wakes(&nobody, false), wakes(&before, false), "awake: Sioul running counts, as before");
        assert_eq!(wakes(&nobody, true), wakes(&none, true), "asleep: as with no computer running");
        // A dose due and not marked, a computer running: two-minute steps, while you sleep too;
        // with no other device, nothing to keep close to.
        assert_eq!(an_hour(&nobody, true, true, true, &[]), wakes(&before, true));
        assert_eq!(an_hour(&none, true, true, true, &[]), wakes(&none, true));
        // Someone at a computer: as before, every two minutes, asleep too.
        assert_eq!(wakes(&someone, false), wakes(&before, false));
        assert_eq!(wakes(&someone, true), wakes(&before, true));
        // A message for your computers (or a text) brings a step twenty seconds on, a burst of
        // its own unless an alarm step comes within them; two heard together go as one.
        assert_eq!(an_hour(&none, true, false, true, &[100, 110, 1_000]).wakes, 4 + 2);
        assert_eq!(an_hour(&someone, true, false, true, &[100, 110]).wakes, 30, "taken along by the alarm step at 120 s");
    }

    /// The phone's network wakes in an hour with no dose within the week
    /// (10 November 2026): while you are awake and no computer runs Sioul,
    /// nothing comes, and the looks go from five minutes to fifteen, mail's
    /// rhythm, each wake carrying its round: twelve wakes an hour become four.
    /// Every other column as with a dose ahead: two minutes beside a computer
    /// in use, fifteen at night. Over a day of eight hours asleep and eight
    /// awake with no computer running (the phone's on 7 and 8 November 2026,
    /// off the charger for 16 h 20): 128 wakes before, 64 now.
    #[test]
    fn quiet_looks_wake_the_phone_with_the_mail_only() {
        let none = |_: i64| None;
        let (nobody, someone) = (desk(Some(false)), desk(Some(true)));
        let spaced = |desk: &dyn Fn(i64) -> Option<Entry>, asleep: bool| an_hour(desk, asleep, false, false, &[]);
        let ahead = |desk: &dyn Fn(i64) -> Option<Entry>, asleep: bool| an_hour(desk, asleep, false, true, &[]);
        assert_eq!(ahead(&none, false), Hour { steps: 12, pulls: 12, mail: 4, messages: 0, wakes: 12, longest: 300 }, "before");
        assert_eq!(spaced(&none, false), Hour { steps: 4, pulls: 4, mail: 4, messages: 0, wakes: 4, longest: 900 });
        for asleep in [false, true] {
            for desk in [&nobody as &dyn Fn(i64) -> Option<Entry>, &someone] {
                assert_eq!(spaced(desk, asleep), ahead(desk, asleep), "a computer running: as before");
            }
        }
        assert_eq!(spaced(&none, true), ahead(&none, true), "the night's fifteen minutes, as before");
        assert_eq!(8 * ahead(&none, true).wakes + 8 * ahead(&none, false).wakes, 128);
        assert_eq!(8 * spaced(&none, true).wakes + 8 * spaced(&none, false).wakes, 64);
    }

    /// News at any moment between two mail rounds (a file the sync app wrote,
    /// a message for your computers: a step out of the spacing, which starts it
    /// again at five minutes) never makes mail wait more than five minutes past
    /// its round: the spaced look is cut at the round's time (`mail_cap`).
    /// Before the cut, news 600 s after a round put the next one 1,510 s
    /// after it (the review of wt/perf, P1). No warm-up hides it: the news
    /// comes right after a round of the settled spacing.
    #[test]
    fn news_between_two_rounds_never_holds_the_mail_back() {
        let config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let rounds = |news: i64, capped: bool| {
            // Settled: a mail round at 0 at the third quiet look; the news step at `news`, then alarm steps.
            let (mut mailed, mut quiet, mut at, mut reason) = (0i64, 2u32, news, "folder");
            let mut times = vec![0];
            while at < 4 * 3_600 {
                if mail_due(&config, at, mailed, MAIL_EVERY, false) {
                    mailed = at;
                    times.push(at);
                }
                quiet = if spaced(reason, false, false, reason != "alarm", false, || false) { quiet + 1 } else { 0 };
                let after = next_step(false, false, quiet);
                at += if capped && quiet > 0 { mail_cap(after, at, mailed, true) } else { after };
                reason = "alarm";
            }
            times.windows(2).map(|w| w[1] - w[0]).max().unwrap()
        };
        assert_eq!(rounds(600, false), 1_500, "without the cut");
        assert!(rounds(600, true) <= MAIL_EVERY + STEP_AWAKE, "{}", rounds(600, true));
        let worst = (1..MAIL_EVERY).map(|news| rounds(news, true)).max().unwrap();
        assert!(worst <= MAIL_EVERY + STEP_AWAKE, "{worst}");
        // Without mail to fetch, nothing cut.
        assert_eq!(mail_cap(MAIL_EVERY, 100, 0, false), MAIL_EVERY);
        assert_eq!(mail_cap(MAIL_EVERY, 600, 0, true), STEP_AWAKE);
        assert_eq!(mail_cap(600, 1_500, 900, true), 300);
    }

    /// A computer opened while the phone's looks are spaced: the look that
    /// reads its entry brings the two-minute steps, within fifteen minutes of
    /// its first export reaching the server (five with a dose within the
    /// week, as before). Opened at each second of an hour.
    #[test]
    fn a_computer_opened_is_noticed_within_the_spaced_look() {
        use sioul_sync::remote::{Pace, State, due};
        let noticed = |opened: i64, ahead: bool| {
            let server = |t: i64| (t >= opened).then(|| Entry { id: DESK_ID.into(), kind: COMPUTER.into(), working: true, started: opened, exported: t - (t - opened).rem_euclid(60), active: Some(true), ..Entry::default() });
            let mut state = State { confirmed: -86_400, tried: -3_600, last: -3_600, ..State::default() };
            let (mut known, mut quiet, mut at): (Vec<Entry>, u32, i64) = (Vec::new(), 0, 0);
            loop {
                let close = keeps_close_of(&known, PHONE_ID, at, false, || false);
                let pace = Pace { phone: true, shown: false, in_use: close, urgent: true, step: STEP_AWAKE, ..Pace::default() };
                let mut news = false;
                if due(&state, at, pace) {
                    (state.tried, state.last) = (at, at);
                    let fresh: Vec<Entry> = server(at).into_iter().collect();
                    news = fresh.len() != known.len();
                    known = fresh;
                }
                let after = keeps_close_of(&known, PHONE_ID, at, false, || false);
                if after {
                    return (at - opened, next_step(after, false, 0));
                }
                quiet = if spaced("alarm", false, close || after, news, false, || ahead) { quiet + 1 } else { 0 };
                at += next_step(after, false, quiet);
            }
        };
        for (ahead, within) in [(false, MAIL_EVERY), (true, STEP_AWAKE)] {
            let worst = (2 * 3_600..3 * 3_600).map(|opened| noticed(opened, ahead)).max_by_key(|(late, _)| *late).unwrap();
            assert!(worst.0 <= within && worst.0 > within - 60, "{ahead}: {worst:?}");
            assert_eq!(worst.1, STEP_IN_USE);
        }
    }

    /// One press at the desk at `press` (do-not-disturb's switch, or a dose
    /// marked there), nobody at the desk before and someone from it on, its
    /// entry reaching the server `upload` seconds after each export (each
    /// minute, and at once at the press): as `step` runs it (`keeps_close_of`
    /// before its pull and again after it, `remote::due`, `next_step`), how
    /// long until the phone pulls it (`came`); how far on the step that pulled
    /// it sets the next (`then`: how late a second press, made just after, may
    /// come); from the press, when the phone's steps are two minutes apart
    /// again (`two`); and how long, meanwhile, a dose due an hour before reads
    /// known not marked elsewhere (`plain`: the card's plain line while the
    /// mark waits at the desk). Adapted from the review of battery part C (F1, F2).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Press {
        came: i64,
        then: i64,
        two: i64,
        plain: i64,
    }

    fn a_press(asleep: bool, dose: bool, press: i64, upload: i64) -> Press {
        use sioul_core::health::{Peer, doubts_now};
        use sioul_sync::remote::{Pace, State, due};
        let server = |t: i64| {
            let at = t - upload;
            let (active, exported) = if at >= press { (Some(true), (at - at.rem_euclid(60)).max(press)) } else { (Some(false), at - at.rem_euclid(60)) };
            Entry { id: DESK_ID.into(), kind: COMPUTER.into(), working: true, started: -86_400, exported, active, doses: true, ..Entry::default() }
        };
        let first = 0;
        let mut state = State { confirmed: first - 86_400, tried: first - 3_600, last: first - 3_600, ..State::default() };
        let mut known: Vec<Entry> = Vec::new();
        let (mut seen, mut next_at) = (first, first);
        let mut out = Press { came: -1, then: -1, two: -1, plain: 0 };
        let mut t = first;
        while t < press + 6 * 3_600 && (out.came < 0 || out.two < 0) {
            if t == next_at {
                // Whether a dose waits: until the mark made at the desk is pulled.
                let open = dose && out.came < 0;
                let close = keeps_close_of(&known, PHONE_ID, t, asleep, || open);
                let fetch_first = close || !asleep;
                let in_use = sioul_sync::devices::others_in_use(&known, PHONE_ID, t, asleep);
                let pace = Pace { phone: true, shown: false, in_use, urgent: fetch_first, step: if asleep { STEP_ASLEEP } else { STEP_AWAKE }, ..Pace::default() };
                let mut brought = false;
                if due(&state, t, pace) {
                    (state.tried, state.last) = (t, t);
                    let fresh = server(t);
                    let state_of = |e: &Entry| (e.started, e.closed, e.working, e.exported, e.left);
                    if known.first().is_none_or(|k| state_of(k) != state_of(&fresh)) {
                        seen = t;
                    }
                    known = vec![fresh];
                    if out.came < 0 && t - upload >= press {
                        out.came = t - press;
                        brought = true;
                    }
                }
                let next = next_step(keeps_close_of(&known, PHONE_ID, t, asleep, || dose && out.came < 0), asleep, 0);
                if brought {
                    out.then = next;
                }
                if out.came >= 0 && out.two < 0 && next == STEP_IN_USE {
                    out.two = t + next - press;
                }
                next_at = t + next;
            }
            // The card between looks: the dose marked at the desk at `press`, not pulled yet.
            if t >= press
                && out.came < 0
                && let Some(entry) = known.first()
            {
                let peer = Peer { id: DESK_ID.into(), name: "desk".into(), said: Some(entry.said()), complete: true, seen, heard: entry.exported, ..Peer::default() };
                if doubts_now(press - 3_600, t, None, std::slice::from_ref(&peer)).is_empty() {
                    out.plain += 1;
                }
            }
            t += 1;
        }
        out
    }

    /// The worst of each measure over presses made every seven seconds across
    /// two whole cycles of the phone's slowest steps, its rhythm settled hours before.
    fn worst(asleep: bool, dose: bool, upload: i64) -> Press {
        let presses: Vec<Press> = (4 * 3_600..4 * 3_600 + 2 * 900).step_by(7).map(|p| a_press(asleep, dose, p, upload)).collect();
        let max = |f: &dyn Fn(&Press) -> i64| presses.iter().map(f).max().unwrap();
        Press { came: max(&|p| p.came), then: max(&|p| p.then), two: max(&|p| p.two), plain: max(&|p| p.plain) }
    }

    /// Do-not-disturb pressed at a desk after a while away from it reaches the
    /// phone at its next look, and the step that brings it brings the
    /// two-minute steps with it: the step reads the others' entries again
    /// after its own pull (review of battery part C, F1; before, it went on at
    /// the slow pace, and while you slept never came back to two minutes).
    /// Awake, a computer whose Sioul runs counts whoever is at it: two minutes
    /// throughout, as before.
    #[test]
    fn a_press_at_a_desk_brings_the_two_minute_steps_from_the_look_that_reads_it() {
        for upload in [0, 30] {
            let awake = worst(false, false, upload);
            assert!(awake.came <= STEP_IN_USE + upload && awake.then == STEP_IN_USE && awake.two <= 2 * STEP_IN_USE + upload, "awake: {awake:?}");
            let asleep = worst(true, false, upload);
            assert!(asleep.came <= STEP_ASLEEP + upload, "asleep: within the night's step: {asleep:?}");
            assert_eq!(asleep.then, STEP_IN_USE, "asleep: the step that brings it brings the two-minute steps: {asleep:?}");
            assert!(asleep.two >= 0 && asleep.two <= STEP_ASLEEP + upload + STEP_IN_USE, "asleep: {asleep:?}");
        }
        // The step reads them again after its pull, for its next (read from the source).
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let body = source.split("\nfn step(hours: &crate::hours::Hours, reason: &str)").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (pull, again, next) = (body.find("exchange_here_counted(hours, fetch_first)").unwrap(), body.find("let close = keeps_close(asleep);").unwrap(), body.find("next_step(close, asleep, quiet)").unwrap());
        assert!(pull < again && again < next, "the next step from what this step's pull brought");
    }

    /// A dose due and not marked, a computer running with nobody at it, you
    /// asleep: the phone keeps its two-minute steps, so that a mark made at
    /// the desk reaches it within them, and the card's plain line ("not marked
    /// elsewhere") lasts two minutes at most past the mark, the desk's upload
    /// aside, not the five that the doses' freshness allows (review of
    /// battery part C, F2). Without a dose waiting, the night's pace, the
    /// doses' rule bounding the plain line by `FRESH` all the same.
    #[test]
    fn a_dose_due_keeps_the_phone_close_while_a_computer_runs() {
        use sioul_core::health::FRESH;
        for upload in [0, 30] {
            let watched = worst(true, true, upload);
            assert!(watched.came <= STEP_IN_USE + upload, "{watched:?}");
            assert!(watched.plain <= STEP_IN_USE + upload, "the card's plain line past the mark: {watched:?}");
            let night = worst(true, false, upload);
            assert!(night.plain <= FRESH + upload, "{night:?}");
        }
    }

    /// Mail at its rhythm, whatever reaches you (B79): a quarter of an hour
    /// all day, an hour while you sleep, a quarter of an hour at night while
    /// some mail could be told then or a reply is owed here; new mail's
    /// notifications off, the sorting goes on; no account, no round.
    #[test]
    fn mail_comes_at_its_rhythm_whatever_reaches_you() {
        let mut config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        assert!(config.accounts.iter().any(sioul_core::config::Account::syncs));
        let now = 10_000;
        assert_eq!(mail_every(false, false, false), MAIL_EVERY, "awake, nothing told now: sorted all the same");
        assert_eq!(mail_every(false, true, false), MAIL_EVERY);
        assert_eq!(mail_every(true, false, false), MAIL_ASLEEP, "asleep: every hour");
        assert_eq!(mail_every(true, true, false), MAIL_EVERY, "asleep, some mail told then (Always through at night), or a code wanted");
        assert_eq!(mail_every(true, false, true), MAIL_EVERY, "asleep, a reply owed here");
        assert!(mail_due(&config, now, 0, MAIL_EVERY, false));
        assert!(!mail_due(&config, now, now - 60, MAIL_EVERY, false), "fetched a minute ago");
        assert!(mail_due(&config, now, now - MAIL_EVERY, MAIL_EVERY, false));
        assert!(!mail_due(&config, now, now - MAIL_EVERY, MAIL_ASLEEP, false), "asleep: a quarter of an hour is not an hour");
        assert!(mail_due(&config, now, now - 60, MAIL_ASLEEP, true), "a time that tells begins: at once");
        config.reminders.mail = false;
        assert!(mail_due(&config, now, 0, MAIL_EVERY, false), "new mail's notifications off: sorted all the same");
        config.reminders.mail = true;
        config.accounts.clear();
        assert!(!mail_due(&config, now, 0, MAIL_EVERY, true), "no account");
    }

    /// Whether some mail fetched now could be told now (the notifications'
    /// phase 2): an address whose area is in view with a row that tells then,
    /// Always through, Reachable. Since 14 December 2026 (B79) it no longer
    /// decides whether the phone fetches (every quarter of an hour all day,
    /// every hour at night), but the night's rhythm (a quarter of an hour
    /// while some could be told) and when a time that tells begins (a round
    /// at once). A work address alone in the evening: nothing told; asleep or
    /// paused, as usual, nothing either.
    #[test]
    fn some_mail_could_be_told_now_as_the_matrix_says() {
        use sioul_core::attention::{Attention, Column, Now};
        let with = |area: &str, extra: &str| -> Config { toml::from_str(&format!("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n{area}{extra}")).unwrap() };
        let work = with("area = \"work\"\n", "");
        let personal = with("area = \"admin+leisure\"\n", "");
        // An address whose area is unsaid has no closed hours for your safe senders (review of
        // phase 2, M8): a round in the evening, their mail told at their times.
        let unsaid = with("", "");
        assert!(could_tell(&unsaid, &Attention::of(&unsaid), false, &Now::time(Column::Leisure)));
        let tells = |config: &Config, listed: bool, now: &Now| could_tell(config, &Attention::of(config), listed, now);
        let (at_work, evening, asleep, paused, free) = (Now::time(Column::Work), Now::time(Column::Leisure), Now::time(Column::Sleep), Now::time(Column::Pause), Now::time(Column::Free));
        // A work address: in work time; in the evening nothing could be told (a safe sender's mail waits, shown).
        assert!(tells(&work, false, &at_work));
        assert!(!tells(&work, false, &evening), "a work address in the evening: nothing told");
        // A personal address in the evening: your safe senders' mail is told.
        assert!(tells(&personal, false, &evening));
        // Asleep, paused, in Free time: as usual nothing told.
        for now in [&asleep, &paused, &free] {
            assert!(!tells(&work, false, now) && !tells(&personal, false, now), "{:?}", now.times);
        }
        // Always through told to any address: told in the evening, when someone is on the list.
        assert!(tells(&work, true, &evening));
        // Reachable: everyone's mail told, every address.
        let mut reachable = evening.clone();
        reachable.reachable = true;
        assert!(tells(&work, false, &reachable));
        // The Porch resting after a pause: nobody's, but while Reachable.
        let mut rests = at_work.clone();
        rests.holds.porch_rests = true;
        assert!(!tells(&work, false, &rests) && !tells(&work, true, &rests));
        // A do-not-disturb from its switch: only Always through, when someone is on the list.
        let dnd = at_work.clone().layers(false, true);
        assert!(!tells(&work, false, &dnd) && tells(&work, true, &dnd));
    }

    /// Calls are untouched by whether someone is at a computer: the calls'
    /// table and its screening (calls.rs, Calls.java, CallScreen.java) read
    /// neither the in-use rule nor what an entry says of it, and "Let every
    /// call through" pressed on the notification still steps at once, its
    /// exchange not waiting for a pull (read from the sources).
    #[test]
    fn calls_are_untouched_by_whether_someone_is_at_a_computer() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for path in ["crates/sioul-app/src/calls.rs", "android/package/src/com/aurelienpierre/sioul/Calls.java", "android/package/src/com/aurelienpierre/sioul/CallScreen.java"] {
            let source = std::fs::read_to_string(root.join(path)).unwrap();
            for word in ["others_in_use", "keeps_close", "present_of", "present_since", ".active"] {
                assert!(!source.contains(word), "{path} reads {word}");
            }
        }
        let step = std::fs::read_to_string(root.join("crates/sioul-app/src/steps.rs")).unwrap();
        assert!(step.contains("let pressed = reason == \"calls\";") && step.contains("&& !pressed && (in_use || !asleep);"), "a press on the calls' notification: at once, no pull waited for");
    }

    /// A code is fetched for while the phone is in use (review of phase 2,
    /// M2; the owner's question 12, the coordinator's recommendation): codes
    /// at once now and the screen on, asleep too (24 November 2026: a code
    /// asked for at night comes); put away, not. `tellable_in`, the glue (L8): the hours' moment, the
    /// Always through list, the phone's use. The step withdraws settled mail
    /// notices at every step, a round or not (M1), and tells its batch after
    /// its exchange (M3).
    #[test]
    fn a_code_is_fetched_for_while_the_phone_is_in_use() {
        use sioul_core::attention::{Attention, Column, Now};
        // A faster fetch while a code may be on its way (the owner's yes of 26 November 2026): the phone in
        // use within ten minutes of its unlock, a round every two minutes; put away, or later, as usual.
        let unlocked = 50_000;
        assert!(code_expected(unlocked, unlocked, true) && code_expected(unlocked, unlocked + CODE_EXPECTED - 1, true));
        assert!(!code_expected(unlocked, unlocked + 60, false), "put away");
        assert!(!code_expected(unlocked, unlocked + CODE_EXPECTED, true), "ten minutes on");
        assert!(!code_expected(0, unlocked, true) && !code_expected(unlocked, unlocked - 60, true), "never unlocked here, or a clock set back");
        let account: Config = toml::from_str("[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        assert!(code_round_due(&account, unlocked, unlocked - CODE_MAIL_EVERY) && !code_round_due(&account, unlocked, unlocked - 60), "every two minutes");
        assert!(!code_round_due(&Config::default(), unlocked, 0), "no account");
        assert!(!mail_due(&account, unlocked, unlocked - CODE_MAIL_EVERY, MAIL_EVERY, false), "mail's own rhythm unchanged");
        // Off unless turned on (the review of 28 November 2026): its cost is not measured yet.
        assert!(!Config::default().dnd.code_fetch && !account.dnd.code_fetch);
        let on: Config = toml::from_str("[dnd]\ncode_fetch = true\n").unwrap();
        assert!(on.dnd.code_fetch);
        // F1: the unlock is read apart from the steps, so a step that ran thirty seconds before it, its next
        // one ninety seconds after the unlock (`StepService.unlockedDelay`), still finds the ten minutes open.
        let step = 80_000;
        let at_unlock = step + 30;
        assert!(code_expected(at_unlock, at_unlock + 90, true), "the next step after an unlock just after a step");
        let usual = Attention::usual();
        assert!(fetches_for_codes(&usual, &Now::time(Column::Leisure), true));
        assert!(!fetches_for_codes(&usual, &Now::time(Column::Leisure), false), "put away");
        assert!(fetches_for_codes(&usual, &Now::time(Column::Sleep), true), "asleep, the phone in hand: a code asked for comes");
        assert!(!fetches_for_codes(&usual, &Now::time(Column::Sleep), false), "asleep, put away");
        assert!(fetches_for_codes(&usual, &Now::time(Column::Pause), true), "a pause: codes come");
        // The glue, with folders made for tests: a work address in the evening.
        sioul_core::config::stand_ins_only();
        let _files = TELLABLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@work.example\"\nhost = \"imap.work.example\"\narea = \"work\"\n").unwrap();
        let week = sioul_core::areas::Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        let mode = |time: sioul_core::areas::Time, reason: sioul_core::quiet::Reason| sioul_core::quiet::Mode { quiet: true, time, week, reason, until: None, back: None, label: String::new(), here: sioul_core::areas::Here::default() };
        let now = jiff::Zoned::now();
        let evening = mode(sioul_core::areas::Time::Leisure, sioul_core::quiet::Reason::Evening);
        let people = sioul_core::everywhere::People::default_path();
        let _ = std::fs::remove_file(&people);
        assert!(!tellable_in(&crate::hours::Hours::default(), &config, &evening, &now, false), "nothing could be told");
        assert!(tellable_in(&crate::hours::Hours::default(), &config, &evening, &now, true), "the phone in hand: a code may be wanted");
        assert!(!tellable_in(&crate::hours::Hours::default(), &config, &mode(sioul_core::areas::Time::Sleep, sioul_core::quiet::Reason::Sleep), &now, false), "asleep, put away");
        assert!(tellable_in(&crate::hours::Hours::default(), &config, &mode(sioul_core::areas::Time::Sleep, sioul_core::quiet::Reason::Sleep), &now, true), "asleep, the phone in hand: a code may be wanted");
        let mut listed = sioul_core::everywhere::People::default();
        listed.add(sioul_core::everywhere::Person { name: "Lou".into(), emails: vec!["lou@example.org".into()], ..Default::default() }, None);
        listed.save(&people).unwrap();
        assert!(tellable_in(&crate::hours::Hours::default(), &config, &evening, &now, false), "someone on Always through: told to any address");
        // New mail never told (its switch off, as an exception "New mail: never told" leaves it): nothing told, Always
        // through's neither, but a code is fetched for with the phone in hand, at work time as asleep.
        let mut silent = config.clone();
        silent.reminders.mail = false;
        let work = mode(sioul_core::areas::Time::Work, sioul_core::quiet::Reason::Working);
        assert!(!tellable_in(&crate::hours::Hours::default(), &silent, &evening, &now, false), "no mail told");
        assert!(!tellable_in(&crate::hours::Hours::default(), &silent, &work, &now, false), "work time, put away: nothing told");
        for moment in [&evening, &work, &mode(sioul_core::areas::Time::Sleep, sioul_core::quiet::Reason::Sleep)] {
            assert!(tellable_in(&crate::hours::Hours::default(), &silent, moment, &now, true), "the phone in hand: a code is fetched for");
            assert!(mail_due(&silent, 10_000, 10_000 - MAIL_EVERY, mail_every(true, tellable_in(&crate::hours::Hours::default(), &silent, moment, &now, true), false), false), "and its round every quarter of an hour, at night too");
        }
        let _ = std::fs::remove_file(&people);
        // The step's order, read from its source: the settled notice taken away at every step,
        // outside the mail round; the batch held until the exchange.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let step = source.split("fn step(hours: &crate::hours::Hours, reason: &str)").nth(1).unwrap();
        let exchange = step.find("crate::share::exchange_here_counted(hours, fetch_first)").unwrap();
        assert!(step.find("crate::notices::withdraw_if_settled();").is_some_and(|at| at > exchange), "withdrawn after the exchange, each step");
        assert!(step.find("drop(exchanged_said);").is_some_and(|at| at > exchange), "the round told after the exchange");
        let round = source.split("fn mail_round(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (held, fetched, waited, told) = (round.find("hold()").unwrap(), round.find("fetch_mail(").unwrap(), round.find("recv_timeout").unwrap(), round.find("close_now(hours)").unwrap());
        // The drafts last, after the ledger's step, bounded well within the wake lock (re-review R2).
        let (ledger, drafts) = (round.find("background_step(").unwrap(), round.find("fetch::drafts(").unwrap());
        assert!(told < ledger && ledger < drafts && DRAFTS_AT_MOST <= std::time::Duration::from_secs(30));
        assert!(held < fetched && fetched < waited && waited < told, "{round}");
    }

    /// A code fetched by a round at night, in a pause or in the evening with
    /// the phone put away waits on the Porch: the rounds come whatever
    /// reaches you, and the Codes row pierces do-not-disturb, so telling it
    /// would wake you for a code someone else asked for, or a forged one
    /// (the review of phone-sorts, B1). The phone in hand: told at once, at
    /// night too. And the round's code notice is gated by it (`fetch_mail`).
    #[test]
    fn a_code_fetched_at_night_waits_unless_the_phone_is_in_hand() {
        sioul_core::config::stand_ins_only();
        let _files = TELLABLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        let week = sioul_core::areas::Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        let mode = |time: sioul_core::areas::Time, reason: sioul_core::quiet::Reason| sioul_core::quiet::Mode { quiet: true, time, week, reason, until: None, back: None, label: String::new(), here: sioul_core::areas::Here::default() };
        let now = jiff::Zoned::now();
        use sioul_core::areas::Time;
        use sioul_core::quiet::Reason;
        for (time, reason) in [(Time::Sleep, Reason::Sleep), (Time::Sleep, Reason::Nap), (Time::Sleep, Reason::Paused), (Time::Leisure, Reason::Evening), (Time::Work, Reason::Working)] {
            let at = mode(time, reason);
            assert!(!codes_in(&crate::hours::Hours::default(), &config, &at, &now, false), "{:?}, the phone put away: the code waits on the Porch", at.reason);
            assert!(codes_in(&crate::hours::Hours::default(), &config, &at, &now, true), "{:?}, the phone in hand: told at once", at.reason);
        }
        // The round tells codes only through that gate.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let fetch = source.split("fn fetch_mail(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(fetch.contains("if codes && !report.first && !report.new.is_empty() {"), "a code told only with the phone in hand");
    }

    /// Who writes the Always through list in these tests, one at a time.
    static TELLABLE: Mutex<()> = Mutex::new(());

    /// Mail at night (B79): a round every hour, whatever the matrix says,
    /// in one of the night's steps (every fifteen minutes): no wake of its
    /// own; your Always through set to come at night keeps the quarter of an
    /// hour. Over a night of eight hours: eight rounds, or thirty-two.
    #[test]
    fn the_night_fetches_every_hour_and_more_only_for_what_reaches_you() {
        use sioul_core::attention::{Attention, Column, Now};
        let accounts = "[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n";
        let usual: Config = toml::from_str(accounts).unwrap();
        let now = 1_800_000_000;
        let night = Now::time(Column::Sleep);
        let tells = |config: &Config| could_tell(config, &Attention::of(config), true, &night);
        assert!(!tells(&usual), "asleep, as usual: nothing told");
        assert!(!mail_due(&usual, now, now - MAIL_EVERY, mail_every(true, tells(&usual), false), false), "not every quarter of an hour");
        assert!(mail_due(&usual, now, now - MAIL_ASLEEP, mail_every(true, tells(&usual), false), false), "every hour");
        let always: Config = toml::from_str(&format!("{accounts}[attention]\n\"mail.always\" = [\"sleep\"]\n")).unwrap();
        assert!(tells(&always), "Always through told at night");
        assert!(!could_tell(&always, &Attention::of(&always), false, &night), "but nobody on the list");
        let rounds = |config: &Config| {
            let mut mailed = now - MAIL_ASLEEP;
            let mut rounds = 0;
            for at in (0..32).map(|n| now + n * STEP_ASLEEP) {
                if mail_due(config, at, mailed, mail_every(true, tells(config), false), false) {
                    (mailed, rounds) = (at, rounds + 1);
                }
            }
            rounds
        };
        assert_eq!(rounds(&usual), 8, "eight hours, eight rounds, each in a step");
        assert_eq!(rounds(&always), 32, "Always through at night: every step");
        // Waking: the first step of a time that tells brings a round at once, twenty minutes after the night's last.
        assert!(mail_due(&usual, now + 1_200, now, MAIL_EVERY, true));
    }

    /// The phone's rounds, every quarter of an hour by day and every hour at
    /// night whatever reaches you (B79), say nothing of their own: the
    /// sorting posts nothing (`sorting`, read from its source), and what a
    /// round fetches is told only through new mail's notifications
    /// (`mailnote`, by the matrix of what reaches you, which as usual tells
    /// nobody's mail while you sleep: core's
    /// `a_round_at_night_says_nothing_and_the_morning_says_what_waited`), a
    /// code's notice (the Codes row, at once at every time) and a rule's
    /// notice as the moment lets it (`arrivals`).
    #[test]
    fn the_sorting_says_nothing_unless_something_reaches_you() {
        use sioul_core::attention::{Attention, Column, Now};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let code = |path: &str| std::fs::read_to_string(root.join(path)).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let sorting = code("src/sorting.rs");
        for word in ["java(", "notices::", "notify", "mailnote::arrived(", "mailnote::unfiltered", "mailnote::close_now", "mailnote::tick", "eventalarms::", "homecard::"] {
            assert!(!sorting.contains(word), "the sorting speaks through {word}");
        }
        // The round's ways to speak: each one a decision of the matrix, none new.
        let steps = code("src/steps.rs");
        let fetch = steps.split("fn fetch_mail(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let speaks = ["mailnote::arrived(", "mailnote::unfiltered(", "backend::notify_codes(", "arrivals::in_background(", "homecard::mail_came("];
        for way in speaks {
            assert!(fetch.contains(way), "{way}");
        }
        let spoken: Vec<&str> = fetch.split("crate::").skip(1).filter_map(|rest| rest.split('(').next()).filter(|call| ["mailnote", "notices", "notify", "java", "homecard", "arrivals", "eventalarms", "backend::notify"].iter().any(|w| call.contains(w))).collect();
        assert!(spoken.iter().all(|call| speaks.iter().any(|way| way.starts_with(&format!("{call}(")))), "{spoken:?}");
        // As usual, nothing of anyone's is told at night, to any address: the round fetches and sorts, silent.
        let config: Config = toml::from_str("[reminders]\nmail = true\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        assert!(!could_tell(&config, &Attention::of(&config), true, &Now::time(Column::Sleep)));
        assert!(mail_due(&config, 10_000, 10_000 - MAIL_ASLEEP, mail_every(true, false, false), false), "yet the round comes");
    }

    /// The step renews this phone's claim on the sorting before its exchange,
    /// so that the step's send carries it; the steps turned off give it back
    /// before the service stops; the window's switch turned off too (read from
    /// the source).
    #[test]
    fn the_step_renews_the_sorting_before_its_exchange() {
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let body = source.split("\nfn step(hours: &crate::hours::Hours, reason: &str)").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (off, closed, renewed, exchange) = (body.find("if !config.dnd.background {").unwrap(), body.find("crate::sorting::close();").unwrap(), body.find("crate::sorting::renew(&SORTING, 0);").unwrap(), body.find("exchange_here_counted(hours, fetch_first)").unwrap());
        assert!(off < closed && closed < renewed && renewed < exchange, "given back when off; renewed before the exchange");
        let switch = source.split("pub(crate) fn set_background(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(switch.contains("if !on {") && switch.contains("crate::spawn_named(\"sorting\", crate::sorting::close)"), "given back off the window's thread");
    }

    /// A file the sync app wrote that the pull brought already, the same
    /// here as fetched, brings no step; anything else does.
    #[test]
    fn a_file_the_pull_brought_already_brings_no_step() {
        let dir = std::env::temp_dir().join(format!("sioul-steps-brought-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (folder, state) = (dir.join("Sioul"), dir.join("state").join("share"));
        let fetched = state.join("remote");
        for d in [&folder, &fetched] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("seal.toml"), "version = 1\n").unwrap();
        }
        let mut remote = toml::Table::new();
        remote.insert("folder".into(), folder.display().to_string().into());
        std::fs::write(state.join("remote.toml"), toml::to_string(&remote).unwrap()).unwrap();
        let both = |name: &str, here: &[u8], there: &[u8]| {
            std::fs::write(folder.join(name), here).unwrap();
            std::fs::write(fetched.join(name), there).unwrap();
        };
        both("7c41d09e-1.jsonl", b"line one\nline two\n", b"line one\nline two\n");
        both("7c41d09e.toml", b"read = 1\n", b"read = 1\n");
        // Nothing fetched beside the folder in this process yet: read as before.
        assert!(!brought_already(&folder, "7c41d09e-1.jsonl"));
        assert!(sioul_sync::remote::attach(&folder, &state.join("memory.json")).is_some());
        assert!(brought_already(&folder, "7c41d09e-1.jsonl/7c41d09e.toml"));
        // A small file the same size, otherwise: read.
        both("7c41d09e.toml", b"read = 2\n", b"read = 1\n");
        assert!(!brought_already(&folder, "7c41d09e-1.jsonl/7c41d09e.toml") && !brought_already(&folder, "7c41d09e.toml"));
        // A round longer here (the sync app newer than the pull): read.
        both("7c41d09e-1.jsonl", b"line one\nline two\nline three\n", b"line one\nline two\n");
        assert!(!brought_already(&folder, "7c41d09e-1.jsonl"));
        // A large round, the same size: brought (a round only grows).
        both("7c41d09e-2.jsonl", &vec![b'a'; 70 << 10], &vec![b'b'; 70 << 10]);
        assert!(brought_already(&folder, "7c41d09e-2.jsonl"));
        // Not fetched, no name, or a name that is no file's: read.
        std::fs::write(folder.join("f00d.toml"), b"x").unwrap();
        assert!(!brought_already(&folder, "f00d.toml") && !brought_already(&folder, "") && !brought_already(&folder, ".."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Starred people both ways (the owner's decision of 18 November 2026,
    /// which takes back the rule of 6 October 2026 that Sioul never writes a
    /// star): Sioul may write contacts, and writes the star alone. One write
    /// in DndContacts.java, an update of one column, `Contacts.STARRED`, of a
    /// contact found by its lookup key; never a contact created, edited or
    /// deleted, there or anywhere in the Java. Checked in what the APK is made of.
    #[test]
    fn sioul_writes_the_star_alone_never_a_contact() {
        let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../android/package");
        let manifest = std::fs::read_to_string(package.join("AndroidManifest.xml")).unwrap();
        assert!(manifest.contains("android.permission.READ_CONTACTS") && manifest.contains("android.permission.WRITE_CONTACTS"));
        let sources = package.join("src/com/aurelienpierre/sioul");
        let contacts = std::fs::read_to_string(sources.join("DndContacts.java")).unwrap();
        for write in [".insert(", ".delete(", "applyBatch", "ContentProviderOperation", "bulkInsert", "RawContacts.CONTENT_URI,", "Data.CONTENT_URI,"] {
            assert!(!contacts.contains(write), "DndContacts.java writes: {write}");
        }
        assert_eq!(contacts.matches(".update(").count(), 1, "one write");
        assert!(contacts.contains("return resolver.update(contact, star, null, null) > 0;"));
        assert_eq!(contacts.matches("star.put(").count(), 1, "one column");
        assert!(contacts.contains("star.put(ContactsContract.Contacts.STARRED, on ? 1 : 0);"));
        assert!(contacts.contains("Uri contact = ContactsContract.Contacts.lookupContact("), "a contact that exists, by its lookup key");
        // No other Java file writes Android's contacts.
        for entry in std::fs::read_dir(&sources).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "DndContacts.java" || !name.ends_with(".java") {
                continue;
            }
            let text = std::fs::read_to_string(entry.path()).unwrap();
            if text.contains("ContactsContract") {
                for write in [".insert(", ".update(", ".delete(", "applyBatch", "bulkInsert"] {
                    assert!(!text.lines().any(|line| line.contains("ContactsContract") && line.contains(write)), "{name} writes contacts: {write}");
                }
            }
        }
    }

    #[test]
    fn nothing_reaches_java_on_a_computer() {
        assert_eq!(java("running", "{}"), serde_json::Value::Null);
        next(Some(1));
        assert!(!in_service());
    }

    /// 16 December 2026 (a phone's log: the same Gmail refusal said at every
    /// step all night): an account whose password a server refused on this
    /// device is left out of the background rounds, its keyring entry not
    /// read; another account, or the same login at another server, still
    /// fetched; once the refusal is lifted (a password given), fetched again.
    #[test]
    fn a_refused_password_is_not_tried_at_each_round() {
        use sioul_core::config::{Account, Security};
        let gmail = Account::imap("gmail", "someone@example.com", "imap.gmail.com", 993, Security::Tls, None);
        let home = Account::imap("home", "someone@example.org", "mail.example.org", 993, Security::Tls, None);
        let accounts = vec![gmail.clone(), home.clone()];
        let ids = |refused: &[(String, String)]| fetched_here(&accounts, refused).map(|a| a.id.clone()).collect::<Vec<String>>();
        assert_eq!(ids(&[]), ["gmail", "home"]);
        let refused = vec![("imap.gmail.com:993".to_string(), "someone@example.com".to_string())];
        assert_eq!(ids(&refused), ["home"], "the refused login left out");
        let elsewhere = vec![("mail.example.net:993".to_string(), "someone@example.com".to_string())];
        assert_eq!(ids(&elsewhere), ["gmail", "home"], "a refusal at another server is not this one's");
        // The background round reads which logins are refused before any keyring entry.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let fetch = source.split("\nfn fetch_mail(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (listed, keyring) = (fetch.find("logins_refused()").unwrap(), fetch.find("secret::password(account)").unwrap());
        assert!(listed < keyring && fetch.contains("fetched_here(&config.accounts, &refused)"));
        let round = source.split("\nfn mail_round(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(round.contains("fetched_here(&config.accounts, &refused)"), "the drafts' rounds too");
    }

    /// The step's network said in one line (16 December 2026): Android's
    /// count, each part's, and what is left; without Android's count, no
    /// « other » and « all ? ».
    #[test]
    fn the_steps_network_is_said_by_part() {
        let parts = [("sharing", (140_000, 3_000)), ("sealed", (2_000_000, 0)), ("mail", (12_000, 0))];
        assert_eq!(net_line(Some((2_500_000, 10_000)), &parts), "sioul-perf: step net: all 2500000/10000; sharing 140000/3000; sealed 2000000/0; mail 12000/0; other 348000/7000");
        assert_eq!(net_line(None, &parts), "sioul-perf: step net: all ?; sharing 140000/3000; sealed 2000000/0; mail 12000/0");
        // Parts that counted more than Android (a count read before the step began): never below nothing.
        assert!(net_line(Some((1_000, 0)), &parts).ends_with("other 0/0"));
        assert_eq!(uid_bytes(), None, "no count off Android");
        // Said at each step, after the parts are done or waited for.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs")).unwrap();
        let step = source.split("\nfn step(hours: &crate::hours::Hours, reason: &str)").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (before, line, mail) = (step.find("let net_before = uid_bytes();").unwrap(), step.find("net_line(all,").unwrap(), step.find("let mail_bytes =").unwrap());
        assert!(before < mail && mail < line);
    }
}
