// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The phone's messages on your computers, as this device writes and shows
//! them (docs/android.md, "Messages on your computers"; the rules are
//! `sioul_core::phonemsgs`).
//!
//! - **On the phone**, in the listener's process: after each notification
//!   decided (`appnotes::decide`), the lines it makes are written to this
//!   phone's own log while the part "Messages from your phone" is on here
//!   (`note`), and what it offers a reply from your computers to its live
//!   lines (`replies::offered`); Java then asks the background service for a
//!   step soon, which shares them. Rust writes the shared files; Java never does.
//! - **On the phone, what was read there or elsewhere**: a notification it
//!   opened, swiped away or its app withdrew reads its messages on every
//!   device (`read_here`); the SMS app's notifications of conversations
//!   read elsewhere are named for the listener to take away (`withdraw_read`).
//! - **On every device**, before each exchange: its own lines taken out
//!   after their week, another's three days later (`before_exchange`).
//! - **On a computer's Porch**, "From your phone" (`view`), while the part
//!   is on there: each line once the phone let it through and while its
//!   sender may reach you; Seen on any device, gone from all (`act`).
//! - **A person's sheet**: their messages of the week (`history`).
//! - **The phone's choices**, Settings ▸ Other apps ▸ On your computers
//!   (`setup`, the "set" and "part" verbs of `call`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{config_path, config_read, load_config, tr};
use jiff::Zoned;
use serde_json::{Value, json};
use sioul_core::appnotes::{Decision, Kind, Ledger, Posted};
use sioul_core::calls;
use sioul_core::config::{Config, state_dir};
use sioul_core::notices::Kind as NoticeKind;
use sioul_core::everywhere::People;
use sioul_core::phonemsgs::{self as rules, Choices, Extra, Line, Send};
use sioul_core::porch::{By, Senders, Standing};
use sioul_core::reach::{Clock, Who};
use std::sync::Mutex;

/// This device's name in the sharing (share/here.toml), made once.
fn here_id() -> String {
    sioul_sync::share::Here::load(&state_dir()).id
}

/// Whether this device's listener writes lines: a phone. SIOUL_PHONE_MESSAGES
/// makes a computer's do it too, to look at them.
fn phone() -> bool {
    cfg!(target_os = "android") || std::env::var_os("SIOUL_PHONE_MESSAGES").is_some()
}

// ---------------------------------------------------------------- the phone's side

/// A notification decided (`appnotes::decide`, in the listener's process):
/// its lines written to this phone's own log, when the part is on here and
/// its app sends to your computers (`Choices`). `json` is what Java said
/// (`sioul_core::phonemsgs::Extra` reads what `Posted` passes over); `who`
/// and `listed` as the decision judged the sender. Whether a line was
/// written: Java asks for a step soon then.
pub(crate) fn note(json: &str, posted: &Posted, kind: &Kind, who: Option<Who>, circle: bool, listed: bool, decision: &Decision) -> bool {
    if !phone() {
        return false;
    }
    // The phone's SMS app noted, for the tab, when it changed.
    if posted.sms_app && Choices::load(&Choices::default_path()).sms_app != posted.package {
        note_sms_app(&posted.package);
    }
    let here = sioul_sync::share::Here::load(&state_dir());
    // Settings there but not read: what its app may send is not known, so nothing leaves.
    let Some((config, choices)) = applied(&here.id) else { return false };
    if here.id.is_empty() || here.folder.is_none() || !here.shares(rules::PART, &config) {
        return false;
    }
    let send = choices.send(&posted.package, posted.sms_app);
    if send == Send::Off {
        return false;
    }
    let extra = Extra::read(json);
    let words = sioul_core::words::Words::of(&config);
    let now_ms = jiff::Timestamp::now().as_millisecond();
    let notice = rules::Notice { posted, extra: &extra, kind, who, circle, listed, decision, send, now_ms, region: sioul_core::reach::region(&config), words: &words };
    let lines = rules::lines_of(&notice);
    if lines.is_empty() {
        return false;
    }
    // The replies' ledger's mark, before any reply can answer these lines (`replies`).
    crate::replies::relayed(now_ms);
    // What it offers a reply from your computers, said when that changed (a Reply, a Mark as read),
    // as the phone's switch for its app says.
    let offered = crate::replies::offered(&here.id, posted, &lines, &extra, choices.answers(&posted.package), now_ms);
    match rules::carry_into(&calls::own_file(&rules::folder(), rules::LOG, &here.id), &lines, now_ms) {
        Ok(0) => offered,
        Ok(written) => {
            // Never what it says, nor who: how many, and the app.
            eprintln!("sioul: phone messages: {written} line(s) for your computers");
            true
        }
        Err(e) => {
            eprintln!("sioul: phone messages: {e}");
            offered
        }
    }
}

/// On a phone: the messages one of its notifications brought (`notice`,
/// the phone's name for it), Read on every device, those no word settled
/// yet: its going read them (`replies::removed`, `phonemsgs::read_by_removal`:
/// opened, swiped away, withdrawn by its app). Whether a word was written.
pub(crate) fn read_here(notice: &str) -> bool {
    let here = here_id();
    let root = rules::folder();
    if here.is_empty() || !root.join(rules::LOG).present_dir() {
        return false;
    }
    let now = jiff::Timestamp::now().as_millisecond();
    let own: Vec<Line> = rules::read_logs(&root, now).into_iter().filter(|l| l.device == here).collect();
    let came = rules::of_notification(&own, notice);
    if came.is_empty() {
        return false;
    }
    let seen = crate::notices::seen_of(NoticeKind::Phone, &notices_of(&own));
    let ids: Vec<String> = came.iter().filter(|l| !seen.seen.contains(&l.id)).map(|l| sioul_core::notices::phone_id(&l.device, &l.id)).collect();
    crate::notices::say_quietly(NoticeKind::Phone, ids, sioul_core::notices::Mark::Read)
}

/// On a phone, at its step: the SMS app's notifications still on the phone
/// whose texts were read elsewhere since, named for the listener to take
/// away (`replies::Withdraw`; AppNotes.withdraw): this phone's own lines of
/// the SMS app (its texts, one person's conversation) from a notification
/// its live lines do not say gone, whose conversation Sioul's Texts read up
/// to them on any device (`texts::Marks`, its arrival within `texts::FOLD_MS`
/// of the line's time), or whose own notice is Read on any device (a
/// computer's Mark read). The SMS app's own unread mark stays: only the
/// default SMS app may change the SMS provider.
pub(crate) fn withdraw_read(here: &str) {
    let root = rules::folder();
    if here.is_empty() || !root.join(rules::LOG).present_dir() {
        return;
    }
    let now = jiff::Timestamp::now().as_millisecond();
    let live = sioul_core::replies::read_live(&root, now);
    let own: Vec<Line> = rules::read_logs(&root, now).into_iter().filter(|l| l.device == here && l.kind == "text").collect();
    let marks = if own.is_empty() { None } else { crate::texts::read_marks() };
    let states = crate::notices::states(&|_, _| None);
    let read_upto = |conversation: &str| marks.as_ref().and_then(|m| m.read.get(conversation).copied());
    let said_read = |l: &Line| states.of(&sioul_core::notices::phone_id(&l.device, &l.id), sioul_core::notices::State::default()).mark == sioul_core::notices::Mark::Read;
    let names = rules::withdrawn(&own, here, &live, &read_upto, &said_read);
    if let Err(e) = (sioul_core::replies::Withdraw { at: now, names }).save(&sioul_core::replies::private_folder()) {
        eprintln!("sioul: phone messages: {e}");
    }
}

/// The settings, and what this phone (`id`) applies to its apps: its line of
/// them (`Choices::of`), its older file's apps moved into it first, once.
/// None while the settings, or the phone's own file, are there and do not
/// read: what an app may send is then not known.
pub(crate) fn applied(id: &str) -> Option<(Config, Choices)> {
    let (path, settings) = (Choices::default_path(), config_path());
    match rules::move_choices(&path, &settings, id) {
        Ok(false) => {}
        Ok(true) => eprintln!("sioul: phone messages: what each app sends is now in this phone's line of the settings"),
        Err(e) => eprintln!("sioul: phone messages: {e}"),
    }
    // A file of choices that does not read may have held « Ask me here first ».
    if !Choices::reads(&path) {
        return None;
    }
    let config = match config_read() {
        Some(config) => config,
        None if crate::files::metadata(&settings).is_ok() => return None,
        None => load_config(),
    };
    let choices = Choices::of(&path, &config, id);
    Some((config, choices))
}

/// Each app this phone saw lately, or that something is said of, with its
/// name, by its package; Sioul's own never.
fn apps_seen(choices: &Choices) -> std::collections::BTreeMap<String, String> {
    let ledger = Ledger::load(&Ledger::default_path());
    let named = |label: &str, package: &str| if label.is_empty() { package.to_string() } else { label.to_string() };
    let mut apps: std::collections::BTreeMap<String, String> = choices.app.iter().map(|(package, chosen)| (package.clone(), named(&chosen.label, package))).collect();
    apps.extend(choices.no_answers.iter().filter(|package| !choices.app.contains_key(*package)).map(|package| (package.clone(), package.clone())));
    apps.extend(ledger.apps.iter().map(|(package, seen)| (package.clone(), named(&seen.label, package))));
    apps.remove(sioul_core::appnotes::OWN);
    apps
}

/// What a phone's entry says of its apps' messages (`Entry::apps`, its SMS
/// app, whether it asks here first): what it applies to each now, while it shares its messages (`parts`);
/// nothing else, and nothing on a computer.
pub(crate) fn said_in_entry(parts: &[String]) -> (std::collections::BTreeMap<String, sioul_sync::devices::AppApplied>, String, bool) {
    if !phone() || !parts.iter().any(|part| part == rules::PART) {
        return Default::default();
    }
    let Some((_, choices)) = applied(&here_id()) else { return Default::default() };
    let apps = apps_seen(&choices).into_iter().map(|(package, name)| {
        let said = sioul_sync::devices::AppApplied { name, send: choices.send(&package, false).id().to_string(), answers: choices.answers(&package) };
        (package, said)
    });
    (apps.collect(), choices.sms_app.clone(), choices.ask_here)
}

/// What another device asks of this phone's apps, waiting for a yes here
/// ("Ask me here first"), in words, one line an app.
fn asked_said(choices: &Choices, asked: &rules::Asked, names: &std::collections::BTreeMap<String, String>) -> String {
    let app = Some(&asked.name).filter(|name| !name.is_empty()).or_else(|| names.get(&asked.package)).unwrap_or(&asked.package).clone();
    let sends = tr().text(&format!("phonemsgs-send-{}", asked.send.resolved(choices.is_sms(&asked.package)).id()), None);
    let id = match (choices.answers(&asked.package), asked.answers) {
        (true, false) => "phonemsgs-asked-no-answers",
        (false, true) => "phonemsgs-asked-answers",
        _ => "phonemsgs-asked",
    };
    crate::backend::say(id, &[("app", app), ("sends", sends)])
}

/// Where this phone keeps what it told of the changes waiting for a yes.
const ASKED_TOLD: &str = "phone-messages-asked.json";

/// On a phone, after each exchange: the changes another device asks for
/// ("Ask me here first"), told in one notice to act on, once for the same
/// ones; it opens the phone's card, where each is accepted or declined, and
/// goes once none waits.
pub(crate) fn tell_asked() {
    use sioul_core::notice::{Class, Kind, Notice, address::PHONE_MESSAGES};
    if !cfg!(target_os = "android") {
        return;
    }
    let Some((config, choices)) = applied(&here_id()) else { return };
    let asked = choices.asked(&config, &here_id());
    let path = state_dir().join(ASKED_TOLD);
    if asked.is_empty() {
        if crate::files::metadata(&path).is_ok() {
            crate::eventalarms::withdraw(PHONE_MESSAGES);
            let _ = crate::files::remove_file(&path);
        }
        return;
    }
    let names = apps_seen(&choices);
    let lines: Vec<String> = asked.iter().map(|asked| asked_said(&choices, asked, &names)).collect();
    let Ok(told) = serde_json::to_string(&lines) else { return };
    if crate::files::read_to_string(&path).is_ok_and(|kept| kept == told) {
        return;
    }
    let notice = Notice::new(PHONE_MESSAGES, Kind::Own(sioul_core::attention::Kind::Dates), tr().text("phonemsgs-asked-title", None), lines.join("\n")).of_class(Class::Actionable);
    if crate::eventalarms::code_note(&notice, false)
        && let Err(e) = sioul_core::filelock::replace(&path, told.as_bytes())
    {
        eprintln!("sioul: phone messages: {e}");
    }
}

/// The phone's default SMS app written down, under the choices' lock: its
/// usual is to send its words, which the tab says.
fn note_sms_app(package: &str) {
    let path = Choices::default_path();
    let noted = sioul_core::filelock::with_lock(&path, || {
        let mut kept = Choices::load(&path);
        if kept.sms_app == package {
            return Ok(());
        }
        kept.sms_app = package.to_string();
        kept.save(&path)
    });
    if let Err(e) = noted {
        eprintln!("sioul: phone messages: {e}");
    }
}

/// When this device last took its old lines out (ms, its clock): once a day.
static TRIMMED: Mutex<i64> = Mutex::new(0);

/// Before an exchange, on every device that has the folder, once a day: its
/// own lines taken out after their week, another's three days later (a
/// phone gone for good never takes its own out).
pub(crate) fn before_exchange() {
    let root = rules::folder();
    if !root.present_dir() {
        return;
    }
    let now = jiff::Timestamp::now().as_millisecond();
    let due = TRIMMED.lock().map(|mut last| {
        let due = now - *last > 86_400_000;
        if due {
            *last = now;
        }
        due
    });
    if !due.unwrap_or(false) {
        return;
    }
    let here = here_id();
    if here.is_empty() {
        return;
    }
    if let Err(e) = rules::trim_own(&root, &here, now).and_then(|_| rules::trim_others(&root, &here, now)) {
        eprintln!("sioul: phone messages: {e}");
    }
}

// ---------------------------------------------------------------- a code told on a computer

/// The codes this computer told, by their line's id, with when (ms): its
/// own file, never shared, a day kept.
const CODES_TOLD: &str = "phone-codes-told.json";

/// One look at a time: the window's minute and an exchange may ask at once.
static TELLING: Mutex<()> = Mutex::new(());

/// The codes your phone let through, each told once on this computer (the
/// owner's word of 24 November 2026: a code asked for comes by text too, on
/// the phone and on the computers alike): a notice to do, "A code from
/// your bank came to your phone", whose code stays on the phone (its line never
/// carries it, `sioul_core::phonemsgs::lines_of`); told at once at every
/// time, through a pause and do-not-disturb (the Codes row, fixed), even with
/// nobody at the computer; gone once its line is seen on any device or its
/// half hour is over (`rules::codes_to_tell`). At the window's minute and
/// after each exchange; nothing on a phone, nothing while the part is off here.
pub(crate) fn tell_codes(hours: &crate::hours::Hours) {
    if cfg!(target_os = "android") {
        return;
    }
    let root = rules::folder();
    if !root.join(rules::LOG).present_dir() || !crate::share::shares(rules::PART) {
        return;
    }
    let Ok(_one) = TELLING.try_lock() else { return };
    let now = jiff::Timestamp::now().as_millisecond();
    tell_codes_in(&root, &here_id(), &state_dir().join(CODES_TOLD), now, &mut |notice, settled| {
        crate::tell::tell_as(hours, notice, crate::tell::own(hours, sioul_core::attention::Kind::Codes), Some(settled));
    });
}

/// `tell_codes` over the phones' lines under `root`, as the device `here`,
/// the codes told kept in the file `path`, at `now` (ms): each notice handed
/// to `tell` with what settles it. Whether a notice was handed.
fn tell_codes_in(root: &std::path::Path, here: &str, path: &std::path::Path, now: i64, tell: &mut dyn FnMut(sioul_core::notice::Notice, crate::tell::Settled)) -> bool {
    let mut told: std::collections::BTreeMap<String, i64> = crate::files::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let all = rules::read_logs(root, now);
    let notice_of = notices_of(&all);
    let seen = crate::notices::seen_of(NoticeKind::Phone, &notice_of).seen;
    let ids: std::collections::BTreeSet<String> = told.keys().cloned().collect();
    let fresh: Vec<Line> = rules::codes_to_tell(&all, here, &ids, &seen, now).into_iter().cloned().collect();
    let before = told.len();
    told.retain(|_, at| now - *at <= 86_400_000);
    if fresh.is_empty() && told.len() == before {
        return false;
    }
    let handed = !fresh.is_empty();
    for line in fresh {
        told.insert(line.id.clone(), now);
        let ends = line.at.max(line.shows) / 1000 + rules::CODE_TOLD_MS / 1000;
        let notice = sioul_core::notice::Notice::new(sioul_core::notice::address::PORCH, sioul_core::notice::Kind::Own(sioul_core::attention::Kind::Codes), code_notice_title(&line), tr().text("phonemsgs-code-notice-body", None)).until(Some(ends));
        // Seen on any device: settled, and taken away.
        let pair: std::collections::BTreeMap<String, String> = notice_of.get(&line.id).map(|id| (line.id.clone(), id.clone())).into_iter().collect();
        let id = line.id.clone();
        let settled: crate::tell::Settled = Box::new(move || crate::notices::seen_of(NoticeKind::Phone, &pair).seen.contains(&id));
        tell(notice, settled);
    }
    if let Ok(text) = serde_json::to_string(&told)
        && let Err(e) = sioul_core::filelock::replace(path, text.as_bytes())
    {
        eprintln!("sioul: phone messages: {e}");
    }
    handed
}

/// A phone's code as a computer's notice says it: from whom it came, or, when
/// the phone said its app's name in place of a sender that may hold a code
/// (`phonemsgs::code_sender_or_app`), in which app.
fn code_notice_title(line: &Line) -> String {
    let app = line.name.trim().is_empty() || line.name == line.label;
    if app { crate::backend::say("phonemsgs-code-notice-app", &[("app", line.label.clone())]) } else { crate::backend::say("phonemsgs-code-notice", &[("who", line.name.clone())]) }
}

// ---------------------------------------------------------------- the Porch

/// Who a number is now, as this device's lists and address books say;
/// none when they say nothing of it (the phone's judgement stands).
fn who_now(senders: &Senders, key: &str) -> Option<(Who, bool)> {
    if key.is_empty() {
        return None;
    }
    let judged = senders.judge_number(key);
    (judged.by != By::Default).then_some((judged.who, judged.circle))
}

/// The part of the day a moment fell in, by this device's clock: a column of
/// the matrix ("work", "sleep"…).
fn column_at(clock: &Clock, at_ms: i64, now: &Zoned) -> String {
    let Ok(at) = jiff::Timestamp::from_millisecond(at_ms) else { return String::new() };
    let mode = clock.mode(&at.to_zoned(now.time_zone().clone()));
    sioul_core::attention::Now::of(&mode).times.first().map_or(String::new(), |c| c.id().to_string())
}

/// The Porch's "From your phone" (PhoneMessagesSection.qml): {lines, links:
/// {tel, sms}}; nothing on a phone (its notifications are there), nothing
/// while the part is off here.
pub(crate) fn view(hours: &crate::hours::Hours) -> String {
    // The notices of texts not read yet, whether or not the phone's notifications come here.
    let empty = || json!({ "lines": [], "texts": crate::texts::readable(), "notices": crate::texts::notices() }).to_string();
    let root = rules::folder();
    if cfg!(target_os = "android") || !root.join(rules::LOG).present_dir() || !crate::share::shares(rules::PART) {
        return empty();
    }
    let now = sioul_core::zone::now();
    let all = rules::read_logs(&root, now.timestamp().as_millisecond());
    if all.is_empty() {
        return empty();
    }
    let config = load_config();
    // A text the Texts page holds is one item (23 October 2026): its notice,
    // opening it there; the SMS app's notification of it is folded into it.
    let all: Vec<Line> = match crate::texts::folding() {
        Some(folds) => all.into_iter().filter(|l| !(l.kind == "text" && !l.group && folds(&l.key, l.at))).collect(),
        None => all,
    };
    let notice_of = notices_of(&all);
    let lines: Vec<Value> = porch_lines(hours, &config, &all, &now).iter().map(|line| row_of(line, &notice_of)).collect();
    let (tel, sms) = crate::calls::link_apps();
    // texts: Text back opens the conversation in Sioul when texts are read on this computer.
    json!({ "lines": lines, "links": { "tel": tel, "sms": sms }, "texts": crate::texts::readable(), "notices": crate::texts::notices() }).to_string()
}

/// The phone's notifications of a conversation's texts seen, on every
/// device (`keys`: its people's numbers' keys): its thread opened, or
/// deleted, in Texts. The last week's, which is all a phone keeps.
pub(crate) fn seen_for(keys: &[String]) {
    let root = rules::folder();
    if keys.is_empty() || !root.join(rules::LOG).present_dir() {
        return;
    }
    let now = sioul_core::zone::now().timestamp().as_millisecond();
    let all = rules::read_logs(&root, now);
    let seen = crate::notices::seen_of(NoticeKind::Phone, &notices_of(&all));
    // Read with their conversation: their notices Read on every device (an older Sioul reads it as Seen).
    let ids: Vec<String> = all.iter().filter(|l| l.kind == "text" && keys.contains(&l.key) && !seen.seen.contains(&l.id)).map(|l| sioul_core::notices::phone_id(&l.device, &l.id)).collect();
    crate::notices::say_quietly(NoticeKind::Phone, ids, sioul_core::notices::Mark::Read);
}

/// Each message's notice (`notices::phone_id`), by the message's own id.
pub(crate) fn notices_of(all: &[Line]) -> std::collections::BTreeMap<String, String> {
    all.iter().map(|l| (l.id.clone(), sioul_core::notices::phone_id(&l.device, &l.id))).collect()
}

/// A phone's text's sender's own rows, as the phone read them (decision 16):
/// by their number; by their name, as the phone's address book names people,
/// when the app gave no number (review of part 6, F8).
fn line_persons(senders: &Senders, line: &Line) -> Vec<String> {
    if !line.key.is_empty() {
        senders.person_rows(std::slice::from_ref(&line.key), &[])
    } else if !line.name.trim().is_empty() && !line.group {
        senders.person_rows_named(&line.name)
    } else {
        Vec::new()
    }
}

fn porch_lines(hours: &crate::hours::Hours, config: &Config, all: &[Line], now: &Zoned) -> Vec<rules::PorchLine> {
    let here = here_id();
    let senders = Senders::load(config);
    let attention = sioul_core::attention::Attention::of(config);
    let moment = crate::hours::attention_now(hours);
    let people = People::load(&People::default_path());
    let clock = Clock::load(config, now);
    let region = senders.region();
    // A conversation this computer answered in the last twenty minutes shows at once, as its phone
    // lets it through, but in a pause (`replies`).
    let answered = if moment.times.contains(&sioul_core::attention::Column::Pause) { sioul_core::replies::Answered::default() } else { crate::replies::answered_here(all, now) };
    let shows = |line: &Line| {
        let always = line.always || (!line.key.is_empty() && people.admits_number(&line.key, region));
        let who = who_now(&senders, &line.key);
        let persons = line_persons(&senders, line);
        rules::reaches_now(&attention, line, who, always, &persons, &moment) || (who.is_none_or(|(who, _)| who != Who::Blocked) && answered.holds(line))
    };
    let name_of = |key: &str| {
        let judged = senders.judge_number(key);
        (!judged.card.trim().is_empty()).then_some(judged.card)
    };
    let phones = crate::calls::phones_known(config);
    let phone = |device: &str| calls::device_words(tr(), device, &here, &phones, cfg!(target_os = "android"));
    let column = |at: i64| column_at(&clock, at, now);
    let lister = rules::Lister { now, tr: tr(), region, name_of: &name_of, shows: &shows, phone: &phone, column: &column };
    // Each message its notice: a line goes once each of its messages is dismissed or read on any device.
    let seen = crate::notices::seen_of(NoticeKind::Phone, &notices_of(all));
    let mut lines = rules::lines(all, &seen, &lister);
    // What each line offers a reply from this computer (`replies`).
    crate::replies::fill(&mut lines, all, now);
    lines
}

/// A line as the Porch's row: its notice, `ids` its messages' notices (what Dismiss and Mark read name).
fn row_of(line: &rules::PorchLine, notice_of: &std::collections::BTreeMap<String, String>) -> Value {
    use sioul_core::notices::Notice;
    let ids: Vec<String> = line.ids.iter().filter_map(|raw| notice_of.get(raw).cloned()).collect();
    let notice = Notice { address: line.dial.clone(), at: line.at, when: line.when.clone(), who: if line.who.is_empty() { line.head.clone() } else { line.who.clone() }, what: line.what.clone(), ..Notice::new(NoticeKind::Phone, ids.first().cloned().unwrap_or_default(), "phone") };
    let mut row = serde_json::to_value(line).unwrap_or_default();
    row["notice"] = serde_json::to_value(&notice).unwrap_or_default();
    row["ids"] = json!(ids);
    row["targets"] = json!([]);
    row
}

/// A person's messages of the week (`numbers`: theirs, as written), for
/// their sheet (`reaches::person`): a sentence each, newest first; none
/// where no phone shares them, or while the part is off here.
pub(crate) fn history(numbers: &[String]) -> Vec<String> {
    let root = rules::folder();
    if numbers.is_empty() || !root.join(rules::LOG).present_dir() || !crate::share::shares(rules::PART) {
        return Vec::new();
    }
    let config = load_config();
    let region = sioul_core::reach::region(&config);
    let keys: std::collections::BTreeSet<String> = numbers.iter().map(|n| sioul_core::phones::key(n.trim().trim_start_matches(sioul_core::porch::TEL), region)).filter(|k| sioul_core::phones::is_whole(k)).collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let now = sioul_core::zone::now();
    let all = rules::read_logs(&root, now.timestamp().as_millisecond());
    let (none, every, nowhere, unknown) = (|_: &str| None, |_: &Line| true, |_: &str| String::new(), |_: i64| String::new());
    let lister = rules::Lister { now: &now, tr: tr(), region, name_of: &none, shows: &every, phone: &nowhere, column: &unknown };
    rules::history(&all, &keys, &lister)
}

// ---------------------------------------------------------------- the phone's choices

/// The phone's tab, Settings ▸ Devices ▸ this phone's card ▸ On your computers
/// (PhoneMessagesSetup.qml): {android, sharing (a sharing folder is set),
/// part, apps}, each a row as `SettingRow.qml` shows it ({key, kind, label,
/// help, value, choices}): the part's switch here, then each app seen
/// lately, the SMS app first, then by name.
fn setup() -> Value {
    let here = sioul_sync::share::Here::load(&state_dir());
    // The phone's SMS app, as Android says it now (it may have changed since the listener last saw one).
    if cfg!(target_os = "android")
        && let Some(sms) = crate::steps::java("sms-app", "{}").as_str().filter(|p| !p.is_empty())
    {
        note_sms_app(sms);
    }
    let (config, choices) = applied(&here.id).unwrap_or_else(|| (load_config(), Choices::load(&Choices::default_path())));
    let tr = tr();
    let text = |id: &str| tr.text(id, None);
    let mut apps: Vec<(String, String)> = apps_seen(&choices).into_iter().collect();
    apps.sort_by_cached_key(|(package, label)| (*package != choices.sms_app, sioul_core::text::fold(label).into_iter().collect::<String>()));
    let offered: Vec<Value> = [Send::Off, Send::Who, Send::Words].iter().map(|s| json!({ "value": s.id(), "label": text(&format!("phonemsgs-send-{}", s.id())) })).collect();
    // Each app's choice, and under each that sends, "Answer from your computers" (on unless switched off).
    let apps: Vec<Value> = apps
        .into_iter()
        .flat_map(|(package, label)| {
            let help = if package == choices.sms_app { text("phonemsgs-setup-sms") } else { String::new() };
            let send = choices.send(&package, false);
            let mut rows = vec![json!({ "key": format!("app.{package}"), "kind": "choice", "label": label, "help": help, "value": send.id(), "choices": offered })];
            if send != Send::Off {
                rows.push(json!({ "key": format!("answers.{package}"), "kind": "bool", "label": text("phonemsgs-setup-answers"), "help": text("phonemsgs-setup-answers-help"), "value": choices.answers(&package), "choices": [] }));
            }
            rows
        })
        .collect();
    let names = apps_seen(&choices);
    let asked: Vec<Value> = choices.asked(&config, &here.id).iter().map(|a| json!({ "package": a.package, "name": a.name, "send": a.send.id(), "answers": a.answers, "line": asked_said(&choices, a, &names) })).collect();
    json!({
        "android": cfg!(target_os = "android"),
        "sharing": here.folder.is_some(),
        "ask": { "key": "ask", "kind": "bool", "label": text("phonemsgs-setup-ask"), "help": text("phonemsgs-setup-ask-help"), "value": choices.ask_here, "choices": [] },
        "asked": asked,
        "part": { "key": "part", "kind": "bool", "label": text("phonemsgs-setup-part"), "help": text("share-part-phone-messages-carries"), "value": here.shares(rules::PART, &config), "choices": [] },
        "apps": apps,
    })
}

/// An app's choice written into this phone's line of the settings (`value`:
/// "off", "who", "words"): what its usual says is kept as usual, so that the
/// SMS app changed stays followed.
fn set(package: &str, value: &str) -> Result<(), String> {
    let Some(send) = Send::read(value) else { return Ok(()) };
    let sms = Choices::load(&Choices::default_path()).is_sms(package);
    say(package, Some(if Send::Usual.resolved(sms) == send { Send::Usual } else { send }), None)
}

/// "Answer from your computers" switched for an app, in this phone's line.
fn set_answers(package: &str, on: bool) -> Result<(), String> {
    say(package, None, Some(on))
}

/// What is said of an app here, once the older file's apps are in the line:
/// written before, they would come over it.
fn say(package: &str, send: Option<Send>, answers: Option<bool>) -> Result<(), String> {
    let (id, settings) = (here_id(), config_path());
    let label = Ledger::load(&Ledger::default_path()).apps.get(package).map(|app| app.label.clone()).unwrap_or_default();
    rules::say_here(&Choices::default_path(), &settings, &id, package, send, answers, &label)
}

/// What the window asks (`Sioul::phone_messages`; the phone's tab through `Sioul::act_off`
/// "phone-messages", off the window's thread): "view" (the Porch's
/// section; Dismiss and Mark read are the notices', `notices::call`), "block"
/// {number}, "setup" (the phone's tab), "set" {key: `app.<package>` or `answers.<package>`, value}, "part" {on};
/// "reply" {phone, verb ("reply", "read"), notice, app, line, words, again}
/// (a reply from this computer, `replies::ask`: {key, said}), "take-back" {key}.
/// Answers its JSON, and whether what travels changed (to share now).
pub(crate) fn call(hours: &crate::hours::Hours, verb: &str, json: &str) -> (String, bool) {
    let asked: Value = serde_json::from_str(json).unwrap_or_default();
    let text = |key: &str| asked[key].as_str().unwrap_or_default().trim().to_string();
    let answer = |said: String, shared: bool, at: i64| (json!({ "said": said, "shared": shared, "at": at }).to_string(), shared);
    match verb {
        "view" => (view(hours), false),
        // On your blocked list, as a number: nothing of theirs leaves the phone again.
        "block" => {
            let number = text("number");
            if number.is_empty() {
                return answer(String::new(), false, 0);
            }
            match sioul_core::porch::set_standing(&load_config(), &format!("{}{number}", sioul_core::porch::TEL), Standing::Blocked) {
                Ok(()) => answer(tr().text("phonemsgs-blocked-said", None), true, 0),
                Err(e) => answer(e, false, 0),
            }
        }
        "setup" => (setup().to_string(), false),
        // A reply from this computer to a phone's notification, or a Mark as read: a request the phone decides once.
        "reply" => match crate::replies::ask(&text("phone"), &text("verb"), &text("notice"), &text("app"), &text("line"), asked["words"].as_str().unwrap_or_default(), &text("again")) {
            Ok(key) => (json!({ "key": key, "said": "", "shared": true }).to_string(), true),
            Err(said) => answer(said, false, 0),
        },
        // Taken back while it waits for the phone.
        "take-back" => match crate::replies::take_back(&text("key")) {
            Ok(()) => answer(String::new(), true, 0),
            Err(e) => answer(e, false, 0),
        },
        "set" => {
            let key = text("key");
            let done = match key.strip_prefix("answers.") {
                Some(package) => set_answers(package, asked["value"] == true),
                None => set(key.strip_prefix("app.").unwrap_or(&key), &text("value")),
            };
            // It travels with the settings: your other devices are told now.
            let told = done.is_ok();
            if let Err(e) = done {
                eprintln!("sioul: phone messages: {e}");
            }
            (setup().to_string(), told)
        }
        // "Ask me here first", said here alone; and what waits, accepted or declined as it was shown.
        "ask" | "answer" => {
            let (path, settings, here) = (Choices::default_path(), config_path(), here_id());
            let done = if verb == "ask" {
                rules::set_ask_here(&path, &settings, &here, asked["on"] == true)
            } else {
                let shown = &asked["asked"];
                match Send::read(shown["send"].as_str().unwrap_or_default()) {
                    Some(send) => rules::answer_asked(&path, &settings, &here, &rules::Asked { package: shown["package"].as_str().unwrap_or_default().to_string(), name: shown["name"].as_str().unwrap_or_default().to_string(), send, answers: shown["answers"] != false }, asked["yes"] == true),
                    None => Ok(()),
                }
            };
            let told = done.is_ok();
            let mut tab = setup();
            tab["said"] = json!(done.err().unwrap_or_default());
            tell_asked();
            // The others read what this phone applies now, and a no in its line.
            (tab.to_string(), told)
        }
        "part" => {
            let on = asked["on"].as_bool().unwrap_or(false);
            let problem = crate::share::set_part(hours, rules::PART, on);
            let mut tab = setup();
            tab["said"] = json!(problem);
            (tab.to_string(), problem.is_empty())
        }
        _ => (json!({}).to_string(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `tell_codes` over a stand-in sharing folder (review of 25 November
    /// 2026, should-fix 8): a phone's code line told once on this computer,
    /// its notice to do, about the Porch, lasting the code's half hour from
    /// when it came, never carrying the code; told again never, the told file
    /// remembering it; a line of this computer's own, or a message that is no
    /// code, never told.
    #[test]
    fn a_phone_s_code_is_told_once_from_the_sharing_folder() {
        sioul_core::config::stand_ins_only();
        let root = sioul_core::config::data_dir().join(format!("phone-codes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let log = root.join(rules::LOG);
        std::fs::create_dir_all(&log).unwrap();
        let now = jiff::Timestamp::now().as_millisecond();
        let line = |id: &str, code: bool, name: &str| Line { at: now - 60_000, shows: now - 60_000, id: id.into(), app: "foundation.e.message".into(), label: "Message".into(), kind: "text".into(), name: name.into(), code, text: if code { String::new() } else { "Bonjour".into() }, ..Line::default() };
        rules::carry_into(&log.join("phone.jsonl"), &[line("c-1", true, "Ma Banque"), line("t-1", false, "Paul")], now).unwrap();
        rules::carry_into(&log.join("laptop.jsonl"), &[line("c-2", true, "Ma Banque")], now).unwrap();
        let told_path = root.join("phone-codes-told.json");
        let mut notices = Vec::new();
        assert!(tell_codes_in(&root, "laptop", &told_path, now, &mut |notice, _| notices.push(notice)));
        assert_eq!(notices.len(), 1, "the phone's code alone: {notices:?}");
        let notice = &notices[0];
        assert_eq!((notice.about.as_str(), notice.kind), (sioul_core::notice::address::PORCH, sioul_core::notice::Kind::Own(sioul_core::attention::Kind::Codes)));
        assert_eq!(notice.title, crate::backend::say("phonemsgs-code-notice", &[("who", "Ma Banque".to_string())]));
        assert_eq!(notice.until, Some((now - 60_000) / 1000 + rules::CODE_TOLD_MS / 1000));
        assert!(std::fs::read_to_string(&told_path).unwrap().contains("\"c-1\""), "the told file remembers it");
        // Once: a second look tells nothing.
        let mut again = Vec::new();
        tell_codes_in(&root, "laptop", &told_path, now + 1000, &mut |notice, _| again.push(notice));
        assert!(again.is_empty(), "{again:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A phone's code as a computer says it (`tell_codes`, review of 25
    /// November 2026, should-fixes 7 and 8): from whom it came; in which app,
    /// when the phone said the app's name in place of a sender that may hold
    /// a code, or nothing; the notice never carrying the code.
    #[test]
    fn a_phone_s_code_on_a_computer_says_from_whom_or_in_which_app() {
        let line = |name: &str| Line { name: name.into(), label: "Message".into(), app: "foundation.e.message".into(), kind: "text".into(), code: true, ..Line::default() };
        assert_eq!(code_notice_title(&line("Ma Banque")), crate::backend::say("phonemsgs-code-notice", &[("who", "Ma Banque".to_string())]));
        for name in ["Message", ""] {
            assert_eq!(code_notice_title(&line(name)), crate::backend::say("phonemsgs-code-notice-app", &[("app", "Message".to_string())]), "{name:?}");
        }
        assert!(!code_notice_title(&line("Ma Banque")).chars().any(|c| c.is_ascii_digit()));
    }

    /// Review of part 6, F8: a phone's text's sender's own rows, by their
    /// number, else by their name as the phone's address book names people;
    /// a group's, none.
    #[test]
    fn a_text_reads_its_sender_s_rows_by_number_or_name() {
        use sioul_core::porch::Book;
        let card = sioul_core::contacts::Contact { uid: "noa-1".into(), key: "/books/noa-1.vcf".into(), name: "Noa".into(), phones: vec![sioul_core::contacts::Labeled { label: String::new(), value: "+33 1 99 00 12 34".into() }], ..Default::default() };
        let senders = Senders { contacts: std::sync::Arc::new(Book::of(&[card], None)), ..Senders::default() };
        let line = |key: &str, name: &str, group: bool| Line { key: key.into(), name: name.into(), group, ..Line::default() };
        assert_eq!(line_persons(&senders, &line("+33199001234", "", false)), ["person.contact:noa-1", "person.tel:+33199001234"]);
        assert_eq!(line_persons(&senders, &line("", "Noa", false)), ["person.contact:noa-1"], "by name, the app giving no number");
        assert!(line_persons(&senders, &line("", "Noa", true)).is_empty(), "a group's title names nobody");
    }

    /// On a computer without SIOUL_PHONE_MESSAGES and no phone's log here:
    /// nothing listed, nothing written for a notification.
    #[test]
    fn a_computer_writes_nothing_and_lists_nothing_of_its_own() {
        if phone() || rules::folder().join(rules::LOG).is_dir() {
            return;
        }
        // No line; the texts' notices only where texts are read here (none in a test).
        assert_eq!(view(&crate::hours::Hours::default()), json!({ "lines": [], "texts": crate::texts::readable(), "notices": crate::texts::notices() }).to_string());
        assert!(history(&["+33199001234".to_string()]).is_empty());
        let posted = Posted { package: "foundation.e.message".into(), sms_app: true, ..Posted::default() };
        assert!(!note("{}", &posted, &Kind::Untouched, None, false, false, &Decision::through(sioul_core::appnotes::Why::Allowed)));
    }
}
