// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What arrived mail makes, in the window and in the phone's background step
//! alike (docs/rules.md, "Where rules run"): the one core function
//! (`sioul_core::wiring::arrival::arrived`) ties mail to its projects, makes
//! the tasks routes make, and runs your rules; here, what each place says of
//! it. The window says what was made in the status line with Undo, what a
//! rule could not do once per rule, and what an antivirus took out of the
//! papers; it tells the accounts whose lists got a task, and posts a rule's
//! notice where this device keeps the notices. The phone's background step,
//! a process without the window, runs them after its exchange, posts a
//! rule's notice through Notices.java as the moment allows, and says nothing
//! else: what it did is in the rules' history, with Undo.
//!
//! Undo is a state every device comes to (`Engine::settle`): when the
//! rules' record or the papers come from another device, and at each phone
//! step, what this device wrote that an Undo elsewhere took back is taken
//! back here once, even when no rule is left; the pending acts are tried
//! again (a phone's notice that waited for its moment among them), and the
//! papers kept unchecked are read where an antivirus can be asked. When you
//! let a sender in, the rules run on what they sent this week, which the
//! screener held.

use crate::backend::{QtThread, Shared, load_config, tr};
use sioul_core::wiring::arrival::{self, Here};
use sioul_core::notice::Notice;
use sioul_core::wiring::engine::{self, Engine, Outcome, Place};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// This device's name in the sharing.
fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// Whether this device keeps the notices (the "notices" lease): it tells.
fn keeps_notices() -> bool {
    crate::share::looked("notices", sioul_sync::lease::Rule::FollowsYou).mine
}

/// The antivirus, for the files a rule keeps as papers.
fn scan(file: &Path) -> engine::Scanned {
    sioul_sync::antivirus::for_rules(file, crate::attachments::phone())
}

/// Whether an antivirus can be asked here at all: never on a phone.
fn can_scan() -> bool {
    !crate::attachments::phone() && sioul_sync::antivirus::present()
}

/// What What reaches you says of a rule's notice now, on this device: its
/// row, the rule's own, its sender's (`Notice::as_rule`; design of 11
/// December 2026, §7.3).
fn matrix(hours: &crate::hours::Hours, config: &sioul_core::config::Config, notice: &Notice) -> sioul_core::attention::Output {
    notice.as_rule(&sioul_core::attention::Attention::of(config), &crate::hours::attention_here(hours)).unwrap_or_else(|| sioul_core::notice::told(None))
}

/// What the phone's notices say of a rule's notice now.
fn decision(hours: &crate::hours::Hours, config: &sioul_core::config::Config, notice: &Notice) -> sioul_core::notice::Decision {
    let now = sioul_core::zone::now();
    let moment = sioul_core::notice::moment_from_files(config, &now, true);
    sioul_core::notice::decide(notice, &matrix(hours, config, notice), moment, config.notices.minutes(), now.timestamp().as_second())
}

/// Whether a rule's notice may come now: as What reaches you says on every
/// device, and on a phone unless the moment makes it wait (a pause, a
/// do-not-disturb); else it stays pending and is told at a later pass, the
/// first moment allowed. A computer's window holds a pause and a
/// do-not-disturb itself.
fn moment(hours: &crate::hours::Hours, config: &sioul_core::config::Config, notice: &Notice) -> bool {
    matrix(hours, config, notice).told && (!cfg!(target_os = "android") || !matches!(decision(hours, config, notice), sioul_core::notice::Decision::Wait(_)))
}

/// The last time the window looked for a rule's notice held for its moment.
static TOLD_LOOKED: Mutex<i64> = Mutex::new(0);

/// The window's minute, every five: a rule's notice that waited for its
/// moment (What reaches you held it) is asked again (`settle`), told now if
/// its moment came. A phone's step does it at each step (`settle_in_background`).
pub(crate) fn told_tick(qt: &QtThread, shared: &Arc<Shared>) {
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    {
        let Ok(mut last) = TOLD_LOOKED.lock() else { return };
        if now_ms - *last < 5 * 60_000 {
            return;
        }
        *last = now_ms;
    }
    let place = Place::here(&device());
    let record = sioul_core::wiring::acts::Acts::read(&place.acts);
    if record.pending(now_ms).iter().any(|a| a.pending == "rules-refused-moment") {
        settle(qt, shared);
    }
}

/// The refusals said already in this run, by rule and reason: each once.
static SAID: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());

/// Mail the window fetched (`backend::reported`): its ties, route tasks
/// and rules, each said once; nothing but the ties at an address's first fetch.
pub(crate) fn in_window(qt: &QtThread, shared: &Arc<Shared>, files: &[PathBuf], first: bool) {
    if files.is_empty() {
        return;
    }
    let config = load_config();
    let uids: BTreeSet<String> = crate::work::loaded_known(shared).map(|l| l.tasks.iter().map(|t| t.uid.clone()).collect()).unwrap_or_default();
    let known = |uid: &str| uids.contains(uid);
    let device = device();
    let allows = |notice: &Notice| moment(&shared.hours, &config, notice);
    let here = Here { config: &config, device: &device, tells_here: keeps_notices(), known: &known, scan: &scan, can_scan: can_scan(), moment: &allows, tr: tr() };
    let out = arrival::arrived(&here, files, first);
    crate::routetasks::said(qt, shared, &out.route_tasks);
    said(qt, shared, &out.rules, &device);
    // An extension whose list names a sender of this mail (GitHub's notifications), that
    // sender proven: refreshed soon, at most once a quarter of an hour; never at a first fetch.
    if !first {
        crate::extensions::woken_by_mail(Some(qt), &config, files);
    }
}

/// Mail the phone's background step fetched (`steps::fetch_mail`), after
/// the step's exchange: the same; a rule's notice posted as a notice to know
/// when this phone keeps the notices and the moment lets it come; nothing
/// said otherwise (the window, when it opens, reads what was made, and the
/// rules' history holds each act with its Undo).
pub(crate) fn in_background(hours: &crate::hours::Hours, files: &[PathBuf], first: bool) {
    if files.is_empty() {
        return;
    }
    let config = load_config();
    let device = device();
    let allows = |notice: &Notice| moment(hours, &config, notice);
    let here = Here { config: &config, device: &device, tells_here: keeps_notices(), known: &|_| false, scan: &scan, can_scan: can_scan(), moment: &allows, tr: tr() };
    let out = arrival::arrived(&here, files, first);
    for problem in out.route_tasks.problems.iter().chain(&out.rules.problems) {
        eprintln!("sioul: arrivals: {problem}");
    }
    post_on_phone(hours, &config, &out.rules);
    if !first {
        crate::extensions::woken_by_mail(None, &config, files);
    }
}

/// A rule's notices on a phone: posted (Notices.java) as the moment lets a
/// notice to know come; one the moment made wait was not made at all (the
/// engine's `moment`: a pending line, told at a later step).
fn post_on_phone(hours: &crate::hours::Hours, config: &sioul_core::config::Config, out: &Outcome) {
    for notice in &out.notices {
        if let sioul_core::notice::Decision::Post(_) = decision(hours, config, notice) {
            crate::eventalarms::day_note(&notice.key(), notice);
        }
    }
}

/// What a phone step settles of the rules when no window runs: what an
/// Undo elsewhere took back taken back here, the pending acts tried again
/// (a notice whose moment came), the papers kept unchecked read where an
/// antivirus can be asked (never on a phone). Nothing when there is no rule,
/// nothing to take back, and no paper to read.
pub(crate) fn settle_in_background(hours: &crate::hours::Hours) {
    let config = load_config();
    // The notices of rules about calls that waited for their moment.
    crate::calls::retell(hours);
    let Some(engine) = engine_here(hours, &config) else { return };
    let mut out = engine.settle(tr());
    // Your rules about tasks and events, as the phone has them now.
    if items_rules(&engine) && sioul_core::wiring::items::worth_a_pass(&sioul_core::wiring::items::Memory::path(), sioul_core::zone::now().timestamp().as_second()) {
        let more = engine.on_items_here(tr());
        out.notices.extend(more.notices);
        out.problems.extend(more.problems);
        out.unfinished.extend(more.unfinished);
        out.timer_stopped |= more.timer_stopped;
    }
    // Public services' hours the presets wait for: asked at this step, written at the next one.
    let _ = crate::publichours::step(&config);
    for problem in out.problems.iter().chain(&out.unfinished) {
        eprintln!("sioul: rules: {problem}");
    }
    // A timer a rule stopped with its task: the calls' table made again.
    if out.timer_stopped {
        crate::calls::timer_changed(hours);
    }
    post_on_phone(hours, &config, &out);
}

/// Whether a rule about what you keep runs here (tasks, appointments, notes, contacts: yours, or a preset the engine runs).
fn items_rules(engine: &Engine) -> bool {
    let presets = engine::presets_on(&engine.config);
    !sioul_core::wiring::items::watched(engine.rules.running().chain(&presets)).is_empty()
}

/// The window's minute: your rules about tasks and events over every task
/// and event this device has (`Engine::on_items`), one pass at a time; what
/// they did said in the status line with Undo. Nothing when no such rule
/// runs. All of it on the pass's own thread, the settings, the rules and the
/// tasks' and events' stamps included (review 91: about 1,300 file checks a
/// minute on the window's thread): here only the mark that a pass runs
/// (`Shared::items_pass`, memory).
pub(crate) fn items_tick(qt: &QtThread, shared: &Arc<Shared>) {
    if shared.items_pass.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    // The mark taken off however the pass ends, a panic included, and when its thread
    // never starts (the closure dropped unrun: review 97 R97-11).
    let free = PassFree(Arc::clone(shared));
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("arrivals", move || {
        {
            let _free = free;
            items_pass(&qt, &shared);
        }
        // The mark is off: a long download holds no later pass back.
        crate::medicine_list::step();
    });
}

/// Takes `Shared::items_pass` off when dropped.
struct PassFree(Arc<Shared>);

impl Drop for PassFree {
    fn drop(&mut self) {
        self.0.items_pass.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// `items_tick`'s pass, on its thread: nothing when no rule watches tasks
/// and events, or when none changed and no quarter of an hour went by.
fn items_pass(qt: &QtThread, shared: &Arc<Shared>) {
    let config = load_config();
    let device = device();
    let mut rules = sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).unwrap_or_default();
    rules.open_to_agents_here(&config);
    let presets = engine::presets_on(&config);
    if sioul_core::wiring::items::watched(rules.running().chain(&presets)).is_empty() {
        return;
    }
    // Only after a task or an event changed, or a quarter of an hour on (what comes due, what is over).
    if !sioul_core::wiring::items::worth_a_pass(&sioul_core::wiring::items::Memory::path(), sioul_core::zone::now().timestamp().as_second()) {
        return;
    }
    let mut engine = Engine::here(&config, &device, &sioul_core::zone::now());
    engine.tells_here = keeps_notices();
    // A letter's scan kept as a paper passes the antivirus first, as an attachment does.
    engine.scan = Box::new(scan);
    engine.can_scan = can_scan();
    let (moment_config, moment_hours) = (config.clone(), shared.hours.clone());
    engine.moment = Box::new(move |notice: &Notice| moment(&moment_hours, &moment_config, notice));
    engine.reread = Box::new(with_texts);
    // This device's own lists and calendars read as the sharing last exchanged them (review of bindings-1, M3).
    engine.local_pull = crate::share::local_pull();
    let uids: BTreeSet<String> = crate::work::loaded_known(shared).map(|l| l.tasks.iter().map(|t| t.uid.clone()).collect()).unwrap_or_default();
    engine.known = Box::new(move |uid: &str| uids.contains(uid));
    let out = engine.on_items_here(tr());
    if !out.is_empty() {
        said(qt, shared, &out, &device);
    }
    // Public services' hours: what the rules' presets wait for, asked now (this thread is not the window's).
    let stepped = crate::publichours::step(&config);
    if let Some(line) = crate::publichours::first_line(&stepped) {
        crate::backend::tell(qt, shared, line);
    }
}

/// A file a site offered, placed where you said (`downloads::done`): the
/// rules hooked on "a site offers a file" act on it (keep it as a paper),
/// its antivirus answer the one the window had; said as any rule's acts.
pub(crate) fn site_file(qt: &QtThread, shared: &Arc<Shared>, site: &str, file: &Path, name: &str, mime: &str, verdict: engine::Scanned) {
    let config = load_config();
    let Some(site) = sioul_core::sites::sites(&config).into_iter().find(|s| s.id == site) else { return };
    let device = device();
    let mut engine = Engine::here(&config, &device, &sioul_core::zone::now());
    engine.tells_here = keeps_notices();
    let verdict = std::sync::Mutex::new(Some(verdict));
    engine.scan = Box::new(move |path: &Path| verdict.lock().ok().and_then(|mut v| v.take()).unwrap_or_else(|| scan(path)));
    engine.can_scan = true;
    let out = engine.on_site_file(&site, file, name, mime, tr());
    if !out.is_empty() {
        said(qt, shared, &out, &device);
    }
}

/// The window's settling, when the rules' record or the papers came from
/// another device: as `settle_in_background`, said in the status line.
pub(crate) fn settle(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("arrivals", move || {
        let config = load_config();
        let Some(engine) = engine_here(&shared.hours, &config) else { return };
        let out = engine.settle(tr());
        said(&qt, &shared, &out, &engine.place.device);
    });
}

/// The engine on this device, when it has something to settle: a rule;
/// an act an Undo elsewhere took back, still to take back here, even once
/// no rule is left; a paper kept unchecked, where an antivirus can be asked.
fn engine_here(hours: &crate::hours::Hours, config: &sioul_core::config::Config) -> Option<Engine<'static>> {
    let device = device();
    let rules = sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).unwrap_or_default();
    let record = sioul_core::wiring::acts::Acts::read(&sioul_core::wiring::acts::folder());
    let can_scan = can_scan();
    let unchecked = || can_scan && config.places().and_then(|p| sioul_core::papers::Wallet::load_at(&p).ok()).is_some_and(|w| w.papers.iter().any(|p| p.unchecked));
    // The presets need no settling but what waits of theirs (a pending line), and a pass over tasks and events.
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    let items = || !sioul_core::wiring::items::watched(&engine::presets_on(config)).is_empty();
    if !engine::has_work(&rules, &record, &device, || unchecked() || !record.pending(now_ms).is_empty() || items()) {
        return None;
    }
    let mut engine = Engine::here(config, &device, &sioul_core::zone::now());
    engine.tells_here = keeps_notices();
    engine.scan = Box::new(scan);
    engine.can_scan = can_scan;
    let config = config.clone();
    let hours_kept = hours.clone();
    engine.moment = Box::new(move |notice: &Notice| moment(&hours_kept, &config, notice));
    engine.reread = Box::new(with_texts);
    // This device's own lists and calendars read as the sharing last exchanged them (review of bindings-1, M3).
    engine.local_pull = crate::share::local_pull();
    Some(engine)
}

/// What a pass reads (`wiring::items::read`), and the texts when a rule
/// watches them: their lines are sealed, and this program holds the key.
fn with_texts(kinds: &BTreeSet<&'static str>) -> Vec<sioul_core::wiring::objects::Item> {
    let mut out = sioul_core::wiring::items::read(kinds);
    if kinds.contains("text") {
        out.extend(crate::texts::rule_items());
    }
    out
}

/// A sender let in (the screener's "Let in"): the rules run on what they
/// sent this week, which the screener held, as if it arrived now; what came
/// before a rule stays as it is.
pub(crate) fn let_in(qt: &QtThread, shared: &Arc<Shared>, address: &str) {
    let (qt, shared, address) = (qt.clone(), Arc::clone(shared), address.trim().to_lowercase());
    crate::spawn_named("arrivals", move || {
        let config = load_config();
        let index = sioul_core::mailindex::MailIndex::build_ranked(&sioul_core::mailindex::MailIndex::roots_of(&config));
        let since = sioul_core::zone::now().timestamp().as_second() - engine::NEWEST;
        let files: Vec<PathBuf> = index.iter().map(|(_, mail)| mail).filter(|mail| mail.address == address && mail.date >= since).map(|mail| mail.path.clone()).collect();
        in_window(&qt, &shared, &files, false);
    });
}

/// What the rules did, said once: the line of each act (`words::act_line`),
/// one Undo for them all, which puts each back while it is as the rule left
/// it and says "not for this one" either way; what a rule could not do,
/// once per rule and reason in this run; what an antivirus took out of the
/// papers; the accounts whose lists got a task told, the plan made again; a
/// rule's notice told as the moment allows.
fn said(qt: &QtThread, shared: &Arc<Shared>, rules: &Outcome, device: &str) {
    for problem in &rules.problems {
        eprintln!("sioul: rules: {problem}");
    }
    if cfg!(target_os = "android") {
        post_on_phone(&shared.hours, &load_config(), rules);
    } else {
        for notice in &rules.notices {
            crate::tell::tell(&shared.hours, notice.clone());
        }
    }
    // A timer stopped with the task a rule closed: the window's own shown stopped at once.
    if rules.timer_stopped {
        crate::work::timer_stopped(qt, shared);
    }
    // What could not be written after it (its turn, its steps) is said, as after a tick here.
    let mut lines: Vec<String> = rules.unfinished.clone();
    for title in &rules.taken_out {
        lines.push(crate::backend::say("rules-paper-taken-out", &[("title", title.clone())]));
    }
    if let Ok(mut told) = SAID.lock() {
        for refused in rules.refused.iter().filter(|r| !sioul_core::wiring::dispatch::quiet(r.why)) {
            if told.insert((refused.rule.clone(), refused.why.to_string())) {
                lines.push(tr().text(refused.why, None));
            }
        }
    }
    // What was written, and a quiet tell, which writes nothing but is said. A preset said in its
    // history alone (`declare::said_quietly`: the timer's Start, R91-2) puts no sentence here: its
    // accounts nudged and the tasks shown again, its Undo in the rule's history.
    let (quiet, done): (Vec<engine::Done>, Vec<engine::Done>) = rules.done.iter().filter(|d| d.act.wrote || d.act.act == "tell").cloned().partition(|d| sioul_core::wiring::declare::said_quietly(&d.act.rule));
    let quiet_accounts: BTreeSet<String> = quiet.iter().flat_map(|d| d.said.files.iter().filter_map(|f| crate::pim::account_of(&f.path))).collect();
    for account in &quiet_accounts {
        crate::pim::nudge(shared, account);
    }
    if done.is_empty() {
        if !lines.is_empty() {
            crate::backend::tell(qt, shared, lines.join(" "));
        }
        if !quiet.is_empty() {
            crate::work::show_work(qt, shared);
        }
        return;
    }
    let accounts: BTreeSet<String> = done.iter().flat_map(|d| d.said.files.iter().filter_map(|f| crate::pim::account_of(&f.path))).collect();
    for account in &accounts {
        crate::pim::nudge(shared, account);
    }
    lines.splice(0..0, done.iter().map(|d| d.line.clone()));
    // One sentence for what one act wrote in several files (a preparation and each of its steps), said once.
    let mut said_already = BTreeSet::new();
    lines.retain(|line| said_already.insert(line.clone()));
    // Undo takes back all but what has no Undo of its own (`declare::NO_UNDO`: what followed an appointment
    // moved) and a time block an older device would free again (`share::following_undo_offered`). With none
    // left, the lines are said alone.
    let done: Vec<engine::Done> = done.into_iter().filter(|d| !sioul_core::wiring::declare::NO_UNDO.contains(&d.act.act.as_str()) && crate::share::following_undo_offered(&d.act.act)).collect();
    if done.is_empty() {
        crate::backend::tell(qt, shared, lines.join(" "));
        crate::work::show_work(qt, shared);
        return;
    }
    let place = Place::here(device);
    crate::mail::offer_back(qt, shared, lines.join(" "), move |qt, shared| {
        let places = load_config().places();
        let find = |list: &str| sioul_core::tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == list);
        let now = jiff::Timestamp::now().as_millisecond();
        let mut changed = false;
        for d in &done {
            match engine::undo(&d.act, &place, places.as_ref(), &find, now) {
                Ok(undone) => changed |= !undone.put_back,
                Err(e) => {
                    eprintln!("sioul: rules: {e}");
                    changed = true;
                }
            }
        }
        for account in &accounts {
            crate::pim::nudge(shared, account);
        }
        crate::work::show_work(qt, shared);
        if changed { tr().text("undo-too-late", None) } else { String::new() }
    });
    crate::work::show_work(qt, shared);
}

#[cfg(test)]
mod tests {
    /// R91-2: an act of a preset said in its history alone (the timer's Start moving its
    /// task) puts no sentence and no Undo in the status line; its account is nudged and
    /// the tasks shown again all the same.
    #[test]
    fn a_quiet_preset_s_act_says_nothing_in_the_status_line() {
        let source = include_str!("arrivals.rs");
        let from = source.find("fn said(qt: &QtThread").unwrap();
        let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
        let split = body.find(".partition(|d| sioul_core::wiring::declare::said_quietly(&d.act.rule))").expect("quiet acts set apart");
        assert!(split < body.find("lines.splice(0..0, done.iter()").unwrap(), "set apart before their lines are said");
        assert!(body.contains("for account in &quiet_accounts {\n        crate::pim::nudge(shared, account);"), "their accounts nudged");
        assert!(body.contains("if !quiet.is_empty() {\n            crate::work::show_work(qt, shared);"), "the tasks shown again");
    }

    /// Review 91: the window's minute reads nothing for the rules' pass over
    /// tasks and events. `items_tick` only marks that a pass runs and starts
    /// its thread; the settings, the rules and the stamps are read there.
    #[test]
    fn the_items_pass_reads_nothing_on_the_window_s_thread() {
        let source = include_str!("arrivals.rs");
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n}\n").next().unwrap().to_string();
        let tick = body("pub(crate) fn items_tick(");
        let spawn = tick.find("crate::spawn_named(\"arrivals\"").expect("its own thread");
        assert!(tick.find("items_pass.swap(true").unwrap() < spawn, "the mark first, in memory");
        for read in ["load_config(", "device()", "Rules::load(", "worth_a_pass(", "presets_on(", "loaded_known("] {
            assert!(!tick[..spawn].contains(read), "{read} before the thread");
        }
        assert!(tick[spawn..].contains("items_pass(&qt, &shared)") && tick[..spawn].contains("let free = PassFree(") && tick[spawn..].find("let _free = free").unwrap() < tick[spawn..].find("items_pass(&qt").unwrap(), "the pass on the thread, its mark freed whatever happens, its thread started or not");
        let pass = body("fn items_pass(");
        for read in ["load_config(", "Rules::load(", "worth_a_pass("] {
            assert!(pass.contains(read), "{read} in the pass");
        }
        let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        assert!(!code.contains("static ITEMS"), "no process-wide mark: it lives in Shared");
    }

    /// The mark of a running pass is taken off when the pass ends, and when
    /// it panics: a pass that failed never stops the next minutes' passes.
    #[test]
    fn a_pass_that_panics_frees_its_mark() {
        let shared = std::sync::Arc::new(crate::backend::Shared::default());
        assert!(!shared.items_pass.swap(true, std::sync::atomic::Ordering::AcqRel), "free at first");
        {
            let _free = super::PassFree(std::sync::Arc::clone(&shared));
            assert!(shared.items_pass.load(std::sync::atomic::Ordering::Acquire), "held while it runs");
        }
        assert!(!shared.items_pass.load(std::sync::atomic::Ordering::Acquire), "freed at its end");
        shared.items_pass.store(true, std::sync::atomic::Ordering::Release);
        let held = std::sync::Arc::clone(&shared);
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _free = super::PassFree(held);
            panic!("a pass that fails");
        }));
        assert!(ran.is_err());
        assert!(!shared.items_pass.load(std::sync::atomic::Ordering::Acquire), "freed after a panic");
    }
}
