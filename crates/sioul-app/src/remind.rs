// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Reminders before dates, for the window (docs/reminders.md): each minute,
//! what is due becomes one quiet notification with "Open"; with the window
//! closed, `sioul remind --watch` tells them, started with the session when
//! asked on the Parameters page. Each is marked when told: told once, whichever runs.
//! On a phone, the time to leave for an event and a wait over only, through
//! Android's notifications (`eventalarms`, whose alarms tell them while Sioul
//! is away); the others wait for a computer. An event's own alarm rings in Android's
//! calendar app where one rings it (the notifications' decision 3,
//! `eventalarms::calendar_app`), else here, as on a computer.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, load_config, say, tr};
use sioul_core::reminders::{self, Kind, WatcherExec, WatcherPlace};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static BUSY: Mutex<()> = Mutex::new(());

/// What is due, told; off the window's thread.
pub(crate) fn tick(hours: &crate::hours::Hours) {
    let hours_kept = hours.clone();
    crate::spawn_named("remind", move || {
        let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
        let now = sioul_core::zone::now();
        // From the first minute here, a paper's renewal, a contract's notice and an invoice due are the
        // reminders' again, not the rules' engine's (design §14, step 5): the mark that says from when.
        sioul_core::wiring::engine::dates_back_since();
        // What holds now is the notification matrix's to say (Settings ▸ Reminders and
        // notifications): asleep, as usual, nothing but what you chose to happen then.
        let (mut all, holds) = reminders::gather(&load_config(), tr(), &now);
        // The phone's card says the dates, waits, payments and papers due (homecard.rs).
        crate::homecard::reminders_seen(&hours_kept, &all);
        let holds = crate::hours::with_layers(&hours_kept, holds);
        settle_needed(&all, now.timestamp().as_second());
        // Android tells through its own notifications and alarm clock
        // (eventalarms.rs), whatever the device is: the system's way.
        let android = cfg!(target_os = "android");
        // A phone, carried, tells the events' reminders and the waits over alone; a
        // tablet, as a computer, every kind (dates, waits, payments, papers, contracts,
        // the money watch): what the device is, never its system (devicekind.rs).
        let carried = crate::devicekind::kind().carried();
        // An event's own alarm: on Android, a calendar app's to ring where one does (a tablet's too).
        let rings = android && crate::eventalarms::calendar_app().is_some();
        if carried {
            all.retain(|r| crate::eventalarms::told_on_android(r.kind, rings));
            // The first time it tells waits, those ended before marked told without a word (15dw).
            reminders::settle_carried_waits(&all, &reminders::told_dir(), now.timestamp().as_second());
        }
        if rings {
            all.retain(|r| r.kind != Kind::Alarm);
        }
        let events: Vec<reminders::Reminder> = if android { all.iter().filter(|r| crate::eventalarms::told_on_android(r.kind, rings)).cloned().collect() } else { Vec::new() };
        // On a computer marked told only once posted (`told_now`): one that cannot come now comes again.
        let dir = reminders::told_dir();
        let log = log();
        let mut told = if android { reminders::to_tell(all, &dir, &log, now.timestamp().as_second(), &holds) } else { reminders::due(all, &dir, &log.read(), now.timestamp().as_second(), &holds) };
        // Waits over in the same minute (the end of quiet hours, a pause):
        // one notice for them all, as new mail comes, never one each (the
        // check of ef8c0ca, low 10); on a phone too (15dw).
        let waits: Vec<reminders::Reminder> = told.iter().filter(|r| r.kind == Kind::Wait).cloned().collect();
        if waits.len() > 1 {
            told.retain(|r| r.kind != Kind::Wait);
            let tasks: Vec<String> = waits.iter().map(|r| format!("“{}”", r.title)).collect();
            let title = say("reminder-waits-over", &[("n", waits.len().to_string()), ("tasks", tasks.join(", "))]);
            // A phone's or a tablet's: in Android's notifications, a tap bringing Sioul up.
            if android {
                crate::eventalarms::show(&reminders::Reminder { title, body: String::new(), ..waits[0].clone() });
            } else {
                // About the first of them: a click opens its task.
                told_now(&hours_kept, reminders::Reminder { title, body: String::new(), ..waits[0].clone() }, waits.iter().map(|r| r.key.clone()).collect());
            }
        }
        for reminder in told {
            if android {
                crate::eventalarms::show(&reminder);
                continue;
            }
            let key = reminder.key.clone();
            told_now(&hours_kept, reminder, vec![key]);
        }
        // On Android, the coming events' ones (those just told left out) given
        // to its alarm clock when they changed: they come with Sioul away too.
        if android {
            crate::eventalarms::schedule_from(&hours_kept, &events, &holds, &now);
        }
    });
}

/// The tasks someone depends on whose notice may show (told by this run).
static NEEDED: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// The notice of what someone depends on, taken away once nothing of it is
/// left to say (everything ticked, the task done, here or on another device).
fn settle_needed(all: &[reminders::Reminder], now: i64) {
    let mut shown = NEEDED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running: std::collections::BTreeSet<&str> = all.iter().filter(|r| r.kind == Kind::Dependant && r.at <= now && now < r.until).map(|r| r.target.as_str()).collect();
    for about in shown.iter().filter(|about| !running.contains(about.as_str())) {
        crate::tell::settle(about);
        crate::eventalarms::withdraw(about);
    }
    *shown = running.into_iter().map(str::to_string).collect();
}

/// A reminder due now, told (`Reminder::notice`, docs/notifications.md):
/// dates, waits, payments, papers and contracts, and the time to leave, are
/// to know (the time to leave until its event starts); an event's own alarm
/// is to do, and passes a pause or a do-not-disturb as its row says. Its
/// "Open" and a click on it open its thing.
///
/// Marked told (`keys`: its own, or each of the waits it gathers) only as it
/// is posted, so that one that cannot come now (nobody at the computer, a
/// pause, a do-not-disturb) is offered again at the next minute; once no
/// longer worth telling (the end of its day, its event begun), marked so
/// without a word.
fn told_now(hours: &crate::hours::Hours, reminder: reminders::Reminder, keys: Vec<String>) {
    let row = reminders::row_of(reminder.kind);
    let ends = Some(reminder.until);
    let mut notice = reminder.notice(&tr().text("reminder-open", None));
    notice.reminders.clone_from(&keys);
    let claimed: crate::tell::Claim = {
        let keys = keys.clone();
        Box::new(move || fated(&keys, ends, crate::tell::Fate::Posted))
    };
    if crate::tell::tell_with(hours, notice, sioul_core::notice::told(Some(row)), None, Some(claimed), false) == crate::tell::Fate::Over {
        fated(&keys, ends, crate::tell::Fate::Over);
    }
}

/// This device's log of what was said of reminders, read by every device
/// (`sioul_core::remindlog`), in the notices' folder the sharing carries.
pub(crate) fn log() -> sioul_core::remindlog::Log {
    sioul_core::remindlog::Log::new(&sioul_core::notices::folder(), &crate::notices::here_id())
}

/// The one way a notice's fate goes back to the reminders it carries
/// (docs/reminders.md, "The boundary"): posted, or no longer worth telling,
/// each marked told here and in the log every device reads; waiting or
/// dropped, nothing, and it is offered again at the next minute. Whether any
/// was marked by this call (false: told, done or put off meanwhile).
pub(crate) fn fated(keys: &[String], ends: Option<i64>, fate: crate::tell::Fate) -> bool {
    match fate {
        crate::tell::Fate::Posted | crate::tell::Fate::Over => {
            let (dir, log, now) = (reminders::told_dir(), log(), jiff::Timestamp::now().as_second());
            keys.iter().fold(false, |any, key| reminders::mark_told(&dir, &log, key, ends, now) | any)
        }
        crate::tell::Fate::Waits | crate::tell::Fate::Dropped => false,
    }
}

/// An event's alarms a previous run showed (`tell::start`), by their
/// address: told again while their time lasts.
pub(crate) fn retell(hours: &crate::hours::Hours, abouts: &[String]) {
    let now = sioul_core::zone::now();
    let (all, _) = reminders::gather(&load_config(), tr(), &now);
    let stamp = now.timestamp().as_second();
    for reminder in all.into_iter().filter(|r| r.kind == Kind::Alarm && r.at <= stamp && r.until > stamp) {
        let notice = reminder.notice(&tr().text("reminder-open", None));
        if abouts.contains(&notice.about) {
            crate::tell::tell_as(hours, notice, sioul_core::notice::told(Some(sioul_core::attention::Kind::Alarms)), None);
        }
    }
}

/// What an event's reminder opens: its file and the time it reminds of
/// ("…/yoga.ics#1793520000"), so that its card shows that time of a series,
/// not its next, the meeting over or not (review of 590eb18, later 6); its
/// file alone when no time is known. The window reads it back
/// (`CardHost.eventTime`); a file's name never ends in "#" and digits (".ics").
pub(crate) fn event_time(target: &str, starts: Option<i64>) -> String {
    match starts {
        Some(start) if start > 0 => format!("{target}#{start}"),
        _ => target.to_string(),
    }
}

/// An event's own reminder as the form and the details say it: "" as usual,
/// "none", or minutes ("15").
fn remind_word(value: &str) -> String {
    match reminders::Remind::read(value) {
        reminders::Remind::Usual => String::new(),
        reminders::Remind::Never => "none".to_string(),
        reminders::Remind::Minutes(minutes) => minutes.to_string(),
    }
}

/// The choices of an event's reminder before it, as its form and its
/// details offer them, [{value, label}]: "As usual (15 minutes)", "Not this
/// one", "5 minutes before"… "2 hours before"; `current` among them when an
/// event says another time (set elsewhere).
pub(crate) fn choices(current: &str) -> String {
    choices_with(tr(), load_config().reminders.before_event, current).to_string()
}

/// `choices`, said by `tr`, the usual time `usual` minutes.
fn choices_with(tr: &sioul_core::i18n::Translator, usual: u32, current: &str) -> serde_json::Value {
    let lead = |id: &str, minutes: u32| {
        let mut args = sioul_core::i18n::args();
        args.set("lead", reminders::lead_text(tr, minutes));
        tr.text(id, Some(&args))
    };
    let mut minutes: Vec<u32> = reminders::LEADS.iter().copied().filter(|m| *m > 0).collect();
    if let reminders::Remind::Minutes(own) = reminders::Remind::read(current)
        && !minutes.contains(&own)
    {
        minutes.push(own);
        minutes.sort_unstable();
    }
    // "As usual" for an event that leaves you free: none (`reminders::usual_minutes`), its
    // words beside the usual ones, which the form and the card show while it is free.
    let mut out = vec![
        serde_json::json!({ "value": "", "label": lead("event-remind-usual", usual), "free": tr.text("event-remind-usual-free", None) }),
        serde_json::json!({ "value": "none", "label": tr.text("event-remind-none", None) }),
    ];
    out.extend(minutes.into_iter().map(|m| serde_json::json!({ "value": m.to_string(), "label": lead("event-remind-before", m) })));
    serde_json::Value::Array(out)
}

/// The chips of the line « Rappel » for further reminders set by hand
/// (`ownremind`, as JSON `current` gives them, a list of `Own`): each with
/// its words (« 1 hour before », « the day before at 19:00 · rings »), and
/// what « + » offers; `leave`: the thing has a time to leave (an event).
/// As JSON: {chips: [{label, own}], offers: [{label, own}]}.
pub(crate) fn own_choices(current: &str, leave: bool) -> String {
    let current: Vec<sioul_core::ownremind::Own> = serde_json::from_str(current).unwrap_or_default();
    own_choices_with(tr(), &current, leave).to_string()
}

/// `own_choices`, said by `tr`.
fn own_choices_with(tr: &sioul_core::i18n::Translator, current: &[sioul_core::ownremind::Own], leave: bool) -> serde_json::Value {
    use sioul_core::ownremind::{Own, When};
    let words = |own: &Own| {
        let mut args = sioul_core::i18n::args();
        let when = match own.when {
            When::Before { minutes } => {
                args.set("lead", reminders::lead_text(tr, minutes));
                tr.text("event-remind-before", Some(&args))
            }
            When::DaysBefore { days, at } => {
                args.set("days", days);
                args.set("time", format!("{:02}:{:02}", at / 60, at % 60));
                tr.text("own-remind-days-before", Some(&args))
            }
            When::Leave => tr.text("own-remind-leave", None),
        };
        if own.how == reminders::How::Ring {
            let mut ring = sioul_core::i18n::args();
            ring.set("what", when);
            tr.text("own-remind-rings", Some(&ring))
        } else {
            when
        }
    };
    let tell = |when: When| Own { when, how: reminders::How::Tell };
    let mut offers = vec![tell(When::Before { minutes: 15 }), tell(When::Before { minutes: 60 }), tell(When::DaysBefore { days: 1, at: 19 * 60 }), tell(When::DaysBefore { days: 0, at: 8 * 60 })];
    if leave {
        offers.push(tell(When::Leave));
    }
    // One of each when: one already there is not offered again.
    offers.retain(|offer| !current.iter().any(|own| own.when == offer.when));
    serde_json::json!({
        "chips": current.iter().map(|own| serde_json::json!({ "label": words(own), "own": own })).collect::<Vec<_>>(),
        "offers": offers.iter().map(|own| serde_json::json!({ "label": words(own), "own": own })).collect::<Vec<_>>(),
    })
}

/// An event's reminder before it, as its details say it (AgendaPage.qml),
/// the occurrence starting at `start`: {line, remind, writable, free, more}:
/// "Reminder: 13:15" (with its day when another), or "No reminder before
/// it"; its own choice; whether it can be changed here; whether it leaves
/// you free, when "As usual" gives none; whether further ones were set by
/// hand, or it rings (the small bell on its time). "" when the event is not found.
pub(crate) fn of_event(key: &str, start: i64) -> String {
    let Some(path) = crate::pim::ours(key) else { return String::new() };
    let Some(calendar) = crate::pim::collection_of(&path) else { return String::new() };
    let zone = sioul_core::zone::current();
    let mut found = sioul_core::agenda::file_occurrences(&path, &calendar, start, start + 1, &zone);
    // Your answers: an invitation you accepted in another person's agenda is yours too.
    if found.iter().any(|o| o.other_person) {
        sioul_core::agenda::mark_answers(&mut found, &sioul_core::agenda::own_addresses());
    }
    // A whole day is reminded the working day before only: nothing to say or choose here. A
    // child's event reminds nobody itself: whoever takes it is reminded by their stand-in (part 3).
    // Another person's own agenda reminds you of nothing (`reminders`): nothing to say or choose
    // either, but a reminder set by hand there, which tells.
    let Some(event) = found.iter().find(|o| o.start == start && !o.all_day && !o.child && (!o.another_persons() || reminders::set_by_hand(o))) else { return String::new() };
    let config = load_config();
    let line = match reminders::before_at(event, config.reminders.before_event).and_then(|at| jiff::Timestamp::from_second(at).ok()) {
        Some(at) => {
            let at = at.to_zoned(zone.clone());
            let day = jiff::Timestamp::from_second(event.start).map(|s| s.to_zoned(zone.clone()).date()).ok();
            let when = if day == Some(at.date()) { at.strftime("%H:%M").to_string() } else { tr().date(&at, true) };
            crate::backend::say("event-reminds", &[("when", when)])
        }
        None => tr().text("event-reminds-none", None),
    };
    serde_json::json!({ "line": line, "remind": remind_word(&event.remind), "writable": !calendar.read_only, "free": reminders::leaves_free(event), "more": event.remind_rings || !event.also.is_empty() }).to_string()
}

/// Said once on each device, at the first start of a Sioul that has them
/// (review of 3346ff96, 6): the agendas said to be another person's no
/// longer remind you (an older Sioul told their events), and, on a device
/// that told reminders before, an event that leaves you free gets none by
/// itself. Marked told in the state folder (`told-whose-reminds`), whatever
/// there was to say. The agendas whose server says they are someone else's
/// count as theirs since a later Sioul: said once too, with the way back,
/// under a mark of their own (`told-server-owner-reminds`).
pub(crate) fn tell_once_since_whose(qt: &QtThread) {
    let mut config = load_config();
    config.unread |= crate::backend::config_read().is_none() && crate::backend::config_path().present();
    if let Some(line) = once_since_whose(&config) {
        crate::backend::set_status(qt, line);
    }
}

/// What `tell_once_since_whose` says, once on this device: None when it was
/// said before or there is nothing to say; marked told either way.
fn once_since_whose(config: &sioul_core::config::Config) -> Option<String> {
    use sioul_core::agendas::OwnerFrom;
    let [said, server] = ["told-whose-reminds", "told-server-owner-reminds"].map(|name| sioul_core::config::state_dir().join(name));
    // Settings that can't be read for now say nothing of whose each agenda is: at the next start.
    if (said.present() && server.present()) || config.unread {
        return None;
    }
    let told_before = reminders::told_dir().present_dir();
    let agendas = sioul_core::agendas::all(config);
    let names = |from_server: bool| -> Option<String> {
        let names: Vec<&str> = agendas.iter().filter(|a| a.events && a.whose.another_person() && (a.owner_from == OwnerFrom::Server) == from_server).map(|a| a.name.as_str()).collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    let mut lines = Vec::new();
    let _ = crate::files::create_dir_all(sioul_core::config::state_dir());
    if !said.present() {
        match names(false) {
            Some(agendas) => lines.push(say("reminders-update-theirs", &[("agendas", agendas)])),
            None if told_before => lines.push(say("reminders-update-free", &[])),
            None => {}
        }
        let _ = crate::files::write(&said, "");
    }
    if !server.present() {
        if let Some(agendas) = names(true) {
            lines.push(say("reminders-update-server", &[("agendas", agendas)]));
        }
        let _ = crate::files::write(&server, "");
    }
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// An event's own reminder changed from its details, for every time it
/// comes (`value`: "" as usual, "none", "15"): written into its file and
/// sent, as its form saves it.
pub(crate) fn set_event(qt: &QtThread, shared: &std::sync::Arc<crate::backend::Shared>, key: &str, value: &str) -> Result<(), String> {
    let path = crate::pim::ours(key).ok_or_else(|| tr().text("agenda-gone", None))?;
    // A meeting with others: from your own time around it, where its reminder is kept (`pim::write_event`).
    let mut edit = crate::pim::edit_with_own(&path).ok_or_else(|| tr().text("agenda-gone", None))?;
    edit.remind = remind_word(value);
    // A meeting, yours to organize too: your own file alone, never its file nor its door (review of 1e8551e, F13).
    if crate::files::read_to_string(&path).is_ok_and(|text| crate::pim::with_others(&text)) {
        return crate::pim::save_own_time(qt, shared, key, &edit);
    }
    let json = serde_json::to_string(&edit).map_err(|e| e.to_string())?;
    crate::pim::save_event(qt, shared, key, &json, "")
}

/// `sioul`, next to this program, else on the PATH: the reminders' watcher, the spam filter's training by itself.
pub(crate) fn command() -> Option<PathBuf> {
    let name = format!("sioul{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(&name))).filter(|p| p.present_file());
    beside.or_else(|| std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join(&name)).find(|p| p.present_file())))
}

/// Whether reminders come with the window closed: the entry is there and
/// the desktop did not turn it off (`reminders::watcher_wanted`).
pub(crate) fn background() -> bool {
    reminders::watcher_wanted()
}

/// Where the session reads the watcher's entry, and what it starts
/// (`reminders::watcher_place`), from this process's own environment: a
/// Flatpak's or an AppImage's, set by the package for the whole process.
fn place() -> Option<WatcherPlace> {
    reminders::watcher_place(&|name| std::env::var(name).ok())
}

/// What the session's entry starts (`entry_text`): `sioul`, or an AppImage,
/// at a path, quoted; or a Flatpak by its application id, from outside it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Starts {
    Path(PathBuf),
    Flatpak(String),
}

/// What the session's entry starts, and what the window starts now when no
/// watcher runs, from where the session reads the entry (`exec`,
/// `reminders::watcher_place`), the program the entry names (`named`) and
/// `sioul` beside this window (`found`), never repaired from inside a
/// package: a Flatpak's entry always starts it from outside (`flatpak run`),
/// the watcher started now being the `sioul` inside it; an AppImage's names
/// the AppImage it names while that is there and is no program inside a
/// mount (a second AppImage tried never takes the watcher over; entries from
/// before named the program inside the mount, gone with it), else this
/// AppImage (a moved one follows), and the watcher started now is that
/// AppImage, whose mount lives as long as it does; elsewhere the program the
/// entry names while it is there (a build tried never moves the session's
/// watcher), else `found`.
fn chosen(exec: &WatcherExec, named: Option<PathBuf>, found: Option<PathBuf>, present: &dyn Fn(&Path) -> bool) -> Option<(Starts, PathBuf)> {
    match exec {
        WatcherExec::Flatpak(id) => Some((Starts::Flatpak(id.clone()), found?)),
        WatcherExec::AppImage(image) => {
            let mounted = |p: &Path| p.components().any(|c| c.as_os_str().to_string_lossy().starts_with(".mount_"));
            let image = named.filter(|p| present(p.as_path()) && !mounted(p.as_path())).unwrap_or_else(|| image.clone());
            Some((Starts::Path(image.clone()), image))
        }
        WatcherExec::Program => {
            let sioul = named.filter(|p| present(p.as_path())).or(found)?;
            Some((Starts::Path(sioul.clone()), sioul))
        }
    }
}

/// Reminders with the window closed, or not: the entry written or taken out,
/// the watcher started or stopped now. An entry that cannot be written where
/// the session reads it (a Flatpak whose home access was taken away) is
/// refused in words, never on silently.
pub(crate) fn set_background(on: bool) -> Result<(), String> {
    let place = place().ok_or_else(|| tr().text("reminders-closed-unavailable", None))?;
    let entry = place.entry.clone();
    if !on {
        let _ = crate::files::remove_file(&entry);
        if let Some(restart) = reminders::watcher_restart() {
            let _ = crate::files::remove_file(&restart);
            let _ = restart.parent().map(crate::files::remove_dir);
        }
        stop();
        return Ok(());
    }
    let no_command = || tr().text("reminders-closed-no-command", None);
    // Turned on here: the entry as Sioul writes it, never the entry's own program kept.
    let (starts, sioul) = chosen(&place.exec, None, command(), &|p| p.present_file()).ok_or_else(no_command)?;
    // Turned on here: the whole entry, any "off" a desktop wrote in it gone.
    if let Err(e) = write_entries(&entry, &starts, true) {
        eprintln!("Sioul: the reminders' watcher: {e}");
        let _ = crate::files::remove_file(&entry);
        return Err(tr().text("reminders-closed-blocked", None));
    }
    // Now too, not only from the next session; a second one leaves at once.
    start_watcher(&sioul)
}

/// The session's entry for the watcher, and on Linux systemd's word to start
/// it again. `whole` (the setting turned on here): the entry as Sioul writes
/// it. Else (the window's start) an entry is changed only where its program
/// or its arguments say otherwise (a Sioul before 10 November 2026 wrote no
/// `--session`; the program moved): its `Exec=` line alone, or its
/// `ProgramArguments`, every other line kept, a desktop's "off" among them
/// (review of wt/mail, F2).
fn write_entries(entry: &std::path::Path, starts: &Starts, whole: bool) -> Result<(), String> {
    let line = |id: &str| tr().text(id, None).replace(['\n', '\r'], " ");
    let made = entry_text(starts, &line("reminders-entry-name"), &line("reminders-entry-comment"));
    let text = match crate::files::read_to_string(entry) {
        Ok(kept) if !whole => with_program_of(&kept, &made),
        _ => made,
    };
    let mut files = vec![(entry.to_path_buf(), text)];
    files.extend(reminders::watcher_restart().map(|restart| (restart, RESTART.to_string())));
    for (path, text) in files {
        if crate::files::read_to_string(&path).is_ok_and(|kept| kept == text) {
            continue;
        }
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        crate::files::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// `kept`, an entry as it is, with the program and arguments of `made`, the
/// entry Sioul would write: its `Exec=` line (or its `ProgramArguments`
/// array) taken from `made`, nothing else changed.
fn with_program_of(kept: &str, made: &str) -> String {
    if kept.contains("<plist") {
        let array = |text: &str| -> Option<(usize, usize)> {
            let key = text.find("<key>ProgramArguments</key>")?;
            let start = key + text[key..].find("<array>")?;
            let end = start + text[start..].find("</array>")? + "</array>".len();
            Some((start, end))
        };
        return match (array(kept), array(made)) {
            (Some((a, b)), Some((c, d))) => format!("{}{}{}", &kept[..a], &made[c..d], &kept[b..]),
            _ => kept.to_string(),
        };
    }
    let Some(exec) = made.lines().find(|line| line.starts_with("Exec=")) else { return kept.to_string() };
    let mut replaced = false;
    let mut lines: Vec<&str> = kept
        .lines()
        .map(|line| {
            if line.starts_with("Exec=") && !replaced {
                replaced = true;
                exec
            } else {
                line
            }
        })
        .collect();
    if !replaced {
        lines.push(exec);
    }
    lines.join("\n") + "\n"
}

/// The entry that starts `sioul remind --watch --session` with the session:
/// a launch agent on macOS, started again after a crash (`Crashed`: never
/// after an exit of its own, so an older program refusing `--session` does
/// not loop), an XDG autostart entry elsewhere, whose name and
/// comment show in the desktop's list of what starts with the session; a
/// Flatpak's started from outside it (`flatpak run --command=sioul <id>`).
fn entry_text(starts: &Starts, name: &str, comment: &str) -> String {
    let sioul = match starts {
        Starts::Path(path) => path.display().to_string(),
        Starts::Flatpak(id) if !cfg!(target_os = "macos") => {
            return format!("[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec=flatpak run --command=sioul {id} remind --watch --session\nIcon=appointment-soon\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n");
        }
        Starts::Flatpak(id) => id.clone(),
    };
    if cfg!(target_os = "macos") {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>org.sioul.reminders</string>\n  <key>ProgramArguments</key>\n  <array><string>{}</string><string>remind</string><string>--watch</string><string>--session</string></array>\n  <key>RunAtLoad</key><true/>\n  <key>KeepAlive</key><dict><key>Crashed</key><true/></dict>\n  <key>ThrottleInterval</key><integer>60</integer>\n</dict>\n</plist>\n",
            xml_escaped(&sioul)
        )
    } else {
        format!("[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec=\"{sioul}\" remind --watch --session\nIcon=appointment-soon\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n")
    }
}

fn xml_escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// systemd's word for the unit it makes of the entry (Linux): started again
/// ten seconds after it ends otherwise than by systemd or by its own choice:
/// killed (a `killall sioul` typed to start Sioul again ends it too), crashed
/// (docs/reminders.md, "It keeps running"). A watcher that leaves on its own (one
/// runs already; reminders with the window closed turned off) exits with 0,
/// which is not started again; the session's end stops it through systemd.
/// Five starts in ten minutes at most (`StartLimitBurst`, `StartLimitIntervalSec`):
/// a program that cannot run (an older one, rolled back to, refusing
/// `--session`; one removed) is tried five times, then left until the next
/// session, rather than every ten seconds (review of wt/mail, F3).
const RESTART: &str = "# Sioul: the reminders' watcher started again when it ends otherwise than by systemd or by its own choice, five times in ten minutes at most (docs/reminders.md).\n[Unit]\nStartLimitIntervalSec=600\nStartLimitBurst=5\n[Service]\nRestart=on-failure\nRestartForceExitStatus=SIGTERM SIGINT SIGHUP SIGPIPE\nRestartSec=10\n";

/// The watcher started now, apart from the window: its own process group,
/// so that the end of a terminal the window was started from does not end it.
fn start_watcher(sioul: &std::path::Path) -> Result<(), String> {
    let mut command = std::process::Command::new(sioul);
    command.args(["remind", "--watch", "--session"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().map(drop).map_err(|e| format!("{}: {e}", sioul.display()))
}

/// At the window's start, with reminders with the window closed on: the
/// entries brought up to date (their program and arguments alone), and the
/// watcher started when none runs, only where no service manager runs it:
/// a unit systemd made of the entry, stopped or masked by you, and a
/// launch agent you turned off, stay so (review of wt/mail, F2); an XDG
/// autostart run by the desktop itself has no one else to start it again.
pub(crate) fn keep_watching() {
    if !background() || cfg!(target_os = "android") {
        return;
    }
    crate::spawn_named("remind", || {
        let Some(place) = place() else { return };
        // The program the entry names while it is there: a window started from
        // elsewhere (a build tried) never moves the session's watcher to it; a
        // package's entry never repaired from inside it (`chosen`).
        let Some((starts, sioul)) = chosen(&place.exec, named_program(&place.entry), command(), &|p| p.present_file()) else { return };
        let entry = place.entry;
        if let Err(e) = write_entries(&entry, &starts, false) {
            eprintln!("Sioul: the reminders' watcher: {e}");
        }
        if !managed() && !watching() && let Err(e) = start_watcher(&sioul) {
            eprintln!("Sioul: the reminders' watcher: {e}");
        }
    });
}

/// Whether a service manager runs the watcher, and so decides alone when it
/// starts: launchd on macOS; systemd where its XDG autostart generator made
/// a unit of the entry (loaded, or masked by you).
fn managed() -> bool {
    if cfg!(target_os = "macos") {
        return true;
    }
    if !cfg!(target_os = "linux") {
        return false;
    }
    let out = std::process::Command::new("systemctl").args(["--user", "show", "--property=LoadState", "--value", UNIT]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    out.is_ok_and(|out| out.status.success() && matches!(String::from_utf8_lossy(&out.stdout).trim(), "loaded" | "masked"))
}

/// The unit systemd's XDG autostart generator makes of the entry.
const UNIT: &str = "app-sioul\\x2dreminders@autostart.service";

/// The program an entry starts: its `Exec`'s first word, quoted as Sioul
/// writes it; on macOS, the first of its `ProgramArguments`.
fn named_program(entry: &std::path::Path) -> Option<PathBuf> {
    let text = crate::files::read_to_string(entry).ok()?;
    let program = if cfg!(target_os = "macos") {
        text.split("<key>ProgramArguments</key>").nth(1)?.split("<string>").nth(1)?.split("</string>").next()?.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
    } else {
        let exec = text.lines().find_map(|line| line.strip_prefix("Exec="))?.trim();
        match exec.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next()?.to_string(),
            None => exec.split_whitespace().next()?.to_string(),
        }
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

/// Whether a watcher holds its lock (`sioul remind --watch`).
fn watching() -> bool {
    let lock = sioul_core::config::state_dir().join("remind.lock");
    crate::files::OpenOptions::new().write(true).open(lock).is_ok_and(|lock| matches!(lock.try_lock(), Err(crate::files::TryLockError::WouldBlock)))
}

/// The watcher ended (what Sioul keeps here went back in clear: it keeps the
/// store it opened). A service that runs it starts it again, in clear; else
/// the window's next start does.
pub(crate) fn stop_watcher() {
    stop();
}

/// Stops the watcher started earlier, by its number: only while a watcher
/// holds its lock (`sioul remind --watch`), since a number left by one gone
/// may be another program's by now.
fn stop() {
    let state = sioul_core::config::state_dir();
    let path = state.join("remind.pid");
    let pid = crate::files::read_to_string(&path).ok().and_then(|t| t.trim().parse::<u32>().ok()).filter(|_| watching()).filter(|pid| a_watcher_here(*pid));
    if let Some(pid) = pid {
        #[cfg(unix)]
        let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        #[cfg(windows)]
        let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string()]).status();
    }
    let _ = crate::files::remove_file(path);
}

/// Whether the number a watcher wrote names a watcher this window sees
/// (Linux: a process whose program is `sioul`). Inside a Flatpak, a watcher
/// the session started (`flatpak run`) runs in a sandbox of its own, whose
/// numbers are its own: here that number may be another process, the window
/// itself among them, never stopped for it. Started with `--session`, such a
/// watcher leaves by itself once the entry is gone.
fn a_watcher_here(pid: u32) -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    crate::files::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| exe.file_name().is_some_and(|name| is_watcher_program(&name.to_string_lossy())))
}

/// A program's file name as `/proc/<pid>/exe` gives it, for the watcher's
/// (`sioul`, also once an update replaced its file), never the window's.
fn is_watcher_program(name: &str) -> bool {
    name == "sioul" || name == "sioul (deleted)"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 15dw (28 December 2026: a wait's end was never told on a phone): a
    /// phone carried keeps the waits over among what it tells, settles those
    /// ended before the first time (`settle_carried_waits`, before anything
    /// is told), and gathers several over in one minute into one notice, as
    /// a computer and a tablet do.
    #[test]
    fn a_phone_tells_the_waits_over_gathered() {
        let source = include_str!("remind.rs");
        let tick = &source[source.find("pub(crate) fn tick(").unwrap()..];
        let tick = &tick[..tick.find("\n}\n").unwrap()];
        let settled = tick.find("reminders::settle_carried_waits(&all, &reminders::told_dir(), now.timestamp().as_second());").expect("settled on a phone carried");
        assert!(settled > tick.find("if carried {").unwrap() && settled < tick.find("reminders::to_tell(all,").unwrap(), "inside the phone's branch, before anything is told");
        assert!(tick.contains("let waits: Vec<reminders::Reminder> = told.iter().filter(|r| r.kind == Kind::Wait).cloned().collect();"), "gathered on every device");
        assert!(!tick.contains("if carried { Vec::new() }"), "never left out on a phone");
        assert!(crate::eventalarms::told_on_android(Kind::Wait, true) && crate::eventalarms::told_on_android(Kind::Wait, false), "kept on a phone, given to its alarm clock");
    }

    /// TODO §4 (10 November 2026): the watcher's entry starts it for the
    /// session (`--session`) and names its program, quoted, as
    /// `named_program` reads it back, an older entry's too; systemd's word
    /// starts it again after a kill, never after its own clean exit.
    #[test]
    fn the_watcher_s_entry_and_its_restart() {
        let program = PathBuf::from("/opt/Sioul & co/bin/sioul");
        let text = entry_text(&Starts::Path(program.clone()), "Sioul reminders", "Reminders with the window closed");
        assert!(text.contains("remind --watch --session") || text.contains("<string>--session</string>"), "{text}");
        let dir = std::env::temp_dir().join(format!("sioul-remind-entry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("entry");
        std::fs::write(&entry, &text).unwrap();
        assert_eq!(named_program(&entry), Some(program));
        if !cfg!(target_os = "macos") {
            std::fs::write(&entry, "[Desktop Entry]\nType=Application\nExec=\"/usr/bin/sioul\" remind --watch\n").unwrap();
            assert_eq!(named_program(&entry), Some(PathBuf::from("/usr/bin/sioul")), "an entry from before");
        }
        assert!(RESTART.contains("\nRestart=on-failure\n") && RESTART.contains("RestartForceExitStatus=SIGTERM SIGINT SIGHUP SIGPIPE\n"));
        // Review of wt/mail, F3: five starts in ten minutes at most.
        assert!(RESTART.contains("[Unit]\nStartLimitIntervalSec=600\nStartLimitBurst=5\n[Service]"));
        // F2: a desktop's "off" kept; only the program and its arguments brought up to date.
        if !cfg!(target_os = "macos") {
            let kept = "[Desktop Entry]\nType=Application\nName=Sioul reminders\nExec=\"/usr/bin/sioul\" remind --watch\nHidden=true\nX-GNOME-Autostart-enabled=false\n";
            let made = entry_text(&Starts::Path(PathBuf::from("/opt/sioul/bin/sioul")), "Sioul reminders", "Reminders");
            let changed = with_program_of(kept, &made);
            assert_eq!(changed, "[Desktop Entry]\nType=Application\nName=Sioul reminders\nExec=\"/opt/sioul/bin/sioul\" remind --watch --session\nHidden=true\nX-GNOME-Autostart-enabled=false\n");
            std::fs::write(&entry, &changed).unwrap();
            assert!(!reminders::entry_on(&entry), "turned off by the desktop: off");
            std::fs::write(&entry, &made).unwrap();
            assert!(reminders::entry_on(&entry));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A package's entry is never repaired from inside it (data-loss brief:
    /// reminders with the window closed never started after a login in the
    /// packages): a Flatpak's starts the Flatpak from outside, whatever the
    /// entry named; an AppImage's names an AppImage, never the program inside
    /// a mount, gone once it ends (entries from before), and follows a moved
    /// one, but never takes over from another AppImage still there; elsewhere
    /// the entry's own program while it is there.
    #[test]
    fn a_package_s_entry_is_never_repaired_from_inside() {
        let there = ["/app/bin/sioul", "/tmp/.mount_SioulAb12/usr/bin/sioul", "/home/u/Apps/Sioul-old.AppImage", "/usr/bin/sioul", "/opt/sioul/sioul"];
        let present = |p: &Path| there.iter().any(|t| Path::new(t) == p);
        let path = |p: &str| Some(PathBuf::from(p));
        let flatpak = WatcherExec::Flatpak("org.example.Sioul".into());
        assert_eq!(chosen(&flatpak, path("/app/bin/sioul"), path("/app/bin/sioul"), &present), Some((Starts::Flatpak("org.example.Sioul".into()), PathBuf::from("/app/bin/sioul"))));
        let image = WatcherExec::AppImage(PathBuf::from("/home/u/Apps/Sioul.AppImage"));
        let this = Some((Starts::Path(PathBuf::from("/home/u/Apps/Sioul.AppImage")), PathBuf::from("/home/u/Apps/Sioul.AppImage")));
        assert_eq!(chosen(&image, path("/tmp/.mount_SioulAb12/usr/bin/sioul"), path("/tmp/.mount_SioulAb12/usr/bin/sioul"), &present), this, "never the program inside a mount");
        assert_eq!(chosen(&image, path("/home/u/Old/Sioul.AppImage"), None, &present), this, "a moved AppImage followed");
        assert_eq!(chosen(&image, None, None, &present), this, "turned on here");
        let other = PathBuf::from("/home/u/Apps/Sioul-old.AppImage");
        assert_eq!(chosen(&image, Some(other.clone()), None, &present), Some((Starts::Path(other.clone()), other)), "another AppImage still there keeps the watcher");
        assert_eq!(chosen(&WatcherExec::Program, path("/usr/bin/sioul"), path("/opt/sioul/sioul"), &present), Some((Starts::Path(PathBuf::from("/usr/bin/sioul")), PathBuf::from("/usr/bin/sioul"))));
        assert_eq!(chosen(&WatcherExec::Program, path("/gone/sioul"), path("/opt/sioul/sioul"), &present), Some((Starts::Path(PathBuf::from("/opt/sioul/sioul")), PathBuf::from("/opt/sioul/sioul"))));
        assert_eq!(chosen(&WatcherExec::Program, None, None, &present), None);
        // A watcher's number is stopped only when it names a watcher here, never the window (a Flatpak's other sandbox).
        assert!(is_watcher_program("sioul") && is_watcher_program("sioul (deleted)") && !is_watcher_program("sioul-app") && !is_watcher_program("bwrap"));
        if cfg!(target_os = "linux") {
            assert!(!a_watcher_here(std::process::id()), "this test's own program is no watcher");
        }
        if !cfg!(target_os = "macos") {
            let text = entry_text(&Starts::Flatpak("org.example.Sioul".into()), "Sioul reminders", "Reminders");
            assert!(text.contains("\nExec=flatpak run --command=sioul org.example.Sioul remind --watch --session\n"), "{text}");
            let image = entry_text(&Starts::Path(PathBuf::from("/home/u/Apps/Sioul.AppImage")), "Sioul reminders", "Reminders");
            assert!(image.contains("\nExec=\"/home/u/Apps/Sioul.AppImage\" remind --watch --session\n"), "{image}");
        }
    }

    /// An event's reminder is about that time of it (`sioul:event/<UID>#<start>`),
    /// its file and time the hint its card is found by, that time of a series,
    /// not its next (review of 590eb18, later 6); a task's about its task.
    #[test]
    fn an_event_s_reminder_opens_its_time() {
        use sioul_core::notice::Act;
        let event = reminders::Reminder { key: "e".into(), kind: Kind::Before, at: 1_793_519_100, until: 1_793_520_000, title: "Yoga".into(), body: String::new(), target: "/c/yoga.ics".into(), work: false, starts: Some(1_793_520_000), names: None, event: Some("sioul:event/yoga".into()), ..Default::default() };
        let notice = event.notice("Open");
        assert_eq!((notice.about.as_str(), notice.hint.as_str(), notice.until), ("sioul:event/yoga#1793520000", "/c/yoga.ics#1793520000", Some(1_793_520_000)));
        assert_eq!(notice.actions[0].act, Act::Open { address: "sioul:event/yoga#1793520000".into(), hint: "/c/yoga.ics#1793520000".into() });
        let untimed = reminders::Reminder { starts: None, ..event.clone() }.notice("Open");
        assert_eq!((untimed.about.as_str(), untimed.hint.as_str()), ("sioul:event/yoga", "/c/yoga.ics"), "no time known: its file");
        let task = reminders::Reminder { kind: Kind::Asked, target: "sioul:task/t1".into(), starts: None, ..event }.notice("Open");
        assert_eq!((task.about.as_str(), task.hint.as_str(), task.until), ("sioul:task/t1", "", None));
    }

    /// Said once on each device after the update (second review, item 6): the
    /// agendas that no longer remind, by name; never twice.
    #[test]
    fn the_update_is_said_once_with_the_agendas_that_no_longer_remind() {
        sioul_core::config::stand_ins_only();
        let _turn = crate::children::TEST_STAND_INS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        use sioul_core::vdir::{self, Kind as Collections};
        let mark = sioul_core::config::state_dir().join("told-whose-reminds");
        let _ = std::fs::remove_file(&mark);
        let calendar = vdir::create(Collections::Calendars, vdir::LOCAL, "Kim's lessons, update test", None, &["VEVENT"]).unwrap();
        let config: sioul_core::config::Config = toml::from_str(&format!("[agenda.calendars.\"{}\"]\nwhose = \"someone\"\n", sioul_core::agendas::place(&calendar))).unwrap();
        let said = once_since_whose(&config).unwrap_or_default();
        assert!(said.contains("Kim's lessons, update test"), "{said}");
        assert_eq!(once_since_whose(&config), None, "once");
        // One its server says is someone else's, on a device where the first notice was given.
        let later = sioul_core::config::state_dir().join("told-server-owner-reminds");
        let _ = std::fs::remove_file(&later);
        vdir::State { owned: Some(false), ..vdir::State::load(&calendar.state_path()) }.save(&calendar.state_path()).unwrap();
        let unsaid = sioul_core::config::Config::default();
        assert_eq!(once_since_whose(&sioul_core::config::Config { unread: true, ..unsaid.clone() }), None, "settings that can't be read: said later");
        let said = once_since_whose(&unsaid).unwrap_or_default();
        assert!(said.contains("Kim's lessons, update test") && said.contains("Whose it is"), "{said}");
        assert_eq!(once_since_whose(&unsaid), None, "once");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&later);
        let _ = std::fs::remove_file(&mark);
    }

    #[test]
    fn an_events_reminder_choices() {
        let en = sioul_core::i18n::Translator::new("en");
        let offered = choices_with(&en, 15, "");
        let values: Vec<&str> = offered.as_array().unwrap().iter().map(|c| c["value"].as_str().unwrap()).collect();
        assert_eq!(values, ["", "none", "5", "10", "15", "30", "60", "120"]);
        let labels: Vec<&str> = offered.as_array().unwrap().iter().map(|c| c["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["As usual (15 minutes)", "Not this one", "5 minutes before", "10 minutes before", "15 minutes before", "30 minutes before", "1 hour before", "2 hours before"]);
        // As usual, an event that leaves you free gets none: said beside, for the form and the card.
        assert_eq!(offered[0]["free"], "As usual: none (it leaves you free)");
        // Another time, set elsewhere, kept among them; the usual time none.
        let other = choices_with(&sioul_core::i18n::Translator::new("fr"), 0, "20");
        let values: Vec<&str> = other.as_array().unwrap().iter().map(|c| c["value"].as_str().unwrap()).collect();
        assert_eq!(values, ["", "none", "5", "10", "15", "20", "30", "60", "120"]);
        assert_eq!(other[0]["label"], "Comme d’habitude (aucun)");
        assert_eq!(other[5]["label"], "20 minutes avant");
        assert_eq!((remind_word("NONE"), remind_word("15"), remind_word("")), ("none".to_string(), "15".to_string(), String::new()));
    }

    /// The chips of « Rappel »: each further reminder in words, « · rings »
    /// when it rings; « + » offers the usual ones not there yet, the time to
    /// leave only for a thing that has one.
    #[test]
    fn the_chips_of_your_own_reminders() {
        use sioul_core::ownremind::{Own, When};
        let fr = sioul_core::i18n::Translator::new("fr");
        let current = [Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: reminders::How::Tell }, Own { when: When::Before { minutes: 60 }, how: reminders::How::Ring }];
        let said = own_choices_with(&fr, &current, true);
        let labels: Vec<&str> = said["chips"].as_array().unwrap().iter().map(|c| c["label"].as_str().unwrap()).collect();
        assert_eq!(labels, ["la veille à 19:00", "1 heure avant · sonne"]);
        assert_eq!(said["chips"][1]["own"], serde_json::json!({ "when": "before", "minutes": 60, "how": "ring" }));
        let offered: Vec<&str> = said["offers"].as_array().unwrap().iter().map(|c| c["label"].as_str().unwrap()).collect();
        assert_eq!(offered, ["15 minutes avant", "le jour même à 08:00", "au moment de partir"]);
        let task = own_choices_with(&fr, &[], false);
        assert_eq!(task["offers"].as_array().unwrap().len(), 4, "a task has no time to leave");
    }
}
