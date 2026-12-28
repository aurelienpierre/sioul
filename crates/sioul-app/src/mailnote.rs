// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! New mail told as a notification, at the times it may come (docs/porch.md,
//! "Notifications"; the rules are `sioul_core::mailnote`). After each fetch
//! (`arrived`), the inbox's arrivals are judged as the Porch judges them and
//! gathered for ten seconds (a minute at most), every account together:
//! then one quiet notification for the batch. What may not come now waits,
//! and comes in one notification when a time begins in which it may
//! (`tick`, each minute): "The Porch opens: …". Mail whose row says "at the
//! gathered times" (◎) waits on the Porch for the next gathered time, and
//! comes then in one notification (`mailnote::gathered_at`).
//!
//! Only the device you used last tells (the "notices" lease, as for the
//! sites' gathered notification): your phone and your computer fetch the
//! same mail. The other marks it told without a word. What a device told it
//! says in its told log, which the sharing carries (`mailnote::say_told`):
//! once the lease moves, the device that tells then does not tell again what
//! the other told.
//!
//! Where the person said what each device is for (docs/areas.md, "Which
//! device tells"), the device used last still tells alone, what comes
//! forward on it now (step 8 of `attention`). Every other device judges each
//! letter as that device does (`dispatch::judge`), and claims it without a
//! word only when it is sure the keeper tells it: the keeper's own cells,
//! read from its entry as the folder holds it now, bring it in the same
//! hours; or the keeper narrows nothing; or, a keeper on an older Sioul, it
//! arrived while that keeper kept the notices (`Sure::holds`). Otherwise it
//! keeps the letter, and tells it, "The Porch opens", once it keeps the
//! notices itself, unless the told log says it was told: never lost comes
//! before never doubled. The keeper changing begins a moment
//! (`Seen::moment`). With nothing said of any device and every device on
//! this build, every device judges as before.
//!
//! Mail that reached its server before this process watched the moment it is
//! in (a time that began since, a computer off all night, a phone that
//! fetched nothing for a while: `mailnote::Watch`) is told as mail that
//! waited, "The Porch opens", never as new.
//!
//! Without the window too: on a phone, a service of its own fetches the
//! inboxes in another process, without Qt, and calls `arrived` and `tick`
//! here (docs/android.md); the ledger is written under a lock, and a letter
//! is claimed before it is told, so that two processes never tell it twice.

use crate::backend::{load_config, tr};
use jiff::Zoned;
use sioul_core::attention::{Attention, Level, Now, Output};
use sioul_core::config::Config;
use sioul_core::everywhere::People;
use sioul_core::mailnote::{self, Fate, Ledger, Letter, Watch};
use sioul_core::porch::{self, Triaged};
use sioul_sync::lease::Keeper;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Arrivals this close make one batch: the accounts fetched as Sioul starts.
const GATHERED: Duration = Duration::from_secs(10);
/// A batch waits this long at most for others to join it.
const AT_MOST: Duration = Duration::from_secs(60);

/// Sioul's window, when it runs in this process: you at it (for the lease).
#[derive(Clone)]
pub(crate) struct Window {
    /// When you were last at it (Unix seconds).
    pub(crate) active: i64,
}

/// The letters waiting for their batch to close, in this process.
struct Batch {
    letters: Vec<Letter>,
    first: Option<Instant>,
    last: Option<Instant>,
    window: Option<Window>,
    /// Some waited for their time: "The Porch opens", for the batch whole.
    opens: bool,
    /// A thread waits to tell them.
    waiting: bool,
    /// Held by a phone's step since then (`hold`): told by `close_now` once
    /// the step's exchange brought what another device told, never by the
    /// thread waiting, but past `HELD_AT_MOST`.
    held: Option<Instant>,
}

static BATCH: Mutex<Batch> = Mutex::new(Batch { letters: Vec::new(), first: None, last: None, window: None, opens: false, waiting: false, held: None });

/// A batch a step holds is told by the thread waiting for it past this,
/// should the step never say: never lost.
const HELD_AT_MOST: Duration = Duration::from_secs(120);

/// A phone's background step fetches: what it brings is told once every
/// account is fetched and the step's exchange is done (`close_now`), so that
/// what another device told, which that exchange brings in its told log, is
/// never told again here (review of phase 2, M3).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn hold() {
    if let Ok(mut batch) = BATCH.lock() {
        batch.held = Some(Instant::now());
    }
}

/// Letters added to this process's batch (`opens`: they waited for their
/// time), told ten seconds after the last added, a minute at most after the first.
fn add_to_batch(hours: &crate::hours::Hours, letters: Vec<Letter>, window: Option<Window>, opens: bool) {
    let start = {
        let Ok(mut batch) = BATCH.lock() else { return };
        batch.letters.extend(letters);
        batch.first.get_or_insert_with(Instant::now);
        batch.last = Some(Instant::now());
        batch.opens |= opens;
        if window.is_some() {
            batch.window = window;
        }
        !std::mem::replace(&mut batch.waiting, true)
    };
    if start {
        let hours_kept = hours.clone();
        crate::spawn_named("mailnote", move || close_batch(&hours_kept));
    }
}

/// The moment last seen by `tick`, in this process: a change is a time beginning.
static MOMENT: Mutex<Option<String>> = Mutex::new(None);


/// The moment (`Seen::moment`) looked at now, by `told`, `tick` and each of
/// a phone's steps (`look`): since when this device has watched it, without
/// a gap (`mailnote::Watch`, kept on the device for every process). New mail
/// that reached its server before then waited.
fn watched(moment: &str, now: i64) -> i64 {
    Watch::look_kept(&Watch::default_path(), moment, now)
}

/// The moment looked at now, at each of a phone's steps, mail fetched or not
/// (review of phase 2, L1): a time that begins between two mail rounds is
/// seen within a step, so that the mail of its first minutes is new in it,
/// and the mail of a short closed time between two rounds waited.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn look(hours: &crate::hours::Hours) {
    let config = load_config();
    if !config.reminders.mail {
        return;
    }
    let now = sioul_core::zone::now();
    let seen = Seen::now(hours, config, &now, &teller());
    watched(&seen.moment(), now.timestamp().as_second());
}

/// What decides now whether a message is told: the matrix of what reaches
/// you (`attention`), the moment as it reads it (the time, a slot of time for
/// you, do-not-disturb, Free time's "Nothing at all", the Porch resting
/// after a pause), the Always through list, and whether new mail is told at all.
struct Seen {
    config: Config,
    /// Read when a message is judged, not for the minute's moment: the
    /// contacts' categories are looked at for it.
    senders: std::cell::OnceCell<porch::Senders>,
    attention: Attention,
    /// The words that say what a message is (`Words::of`): a security alert's, a purchase's own row.
    words: std::sync::Arc<sioul_core::words::Words>,
    now: Now,
    /// Always through: the people on that list, by their address.
    always: People,
    /// Nothing is told with the setting off, nor while the Porch rests after a pause.
    may: bool,
    /// The device whose cells it judges by: the keeper of the notices.
    keeper: String,
    /// What may be claimed without a word of what the reading tells now
    /// (`Sure::Mine` on the keeper).
    sure: sioul_sync::dispatch::Sure,
    /// The keeper is part of the moment (`Judged::marks`).
    marks: bool,
    /// The keeper's cells read (`Judged::lines`), for the moment of a gathered time.
    lines: sioul_core::areas::Lines,
    /// The last gathered time at or before now (`[reminders] gathered`), whatever the delay.
    gathered: Option<i64>,
    /// The moment of that gathered time, a gathering, read once.
    at_gathering: std::cell::OnceCell<Option<Now>>,
    /// The hours' handle it was judged with: what the gathered time's moment reads.
    hours: crate::hours::Hours,
}

impl Seen {
    /// As the keeper of the notices judges now (`teller`: its claim, and its
    /// entry as the folder holds it): this device's cells when it keeps
    /// them, else as `dispatch::judge` reads the keeper, with what may be
    /// claimed without a word (`sure`).
    fn now(hours: &crate::hours::Hours, config: Config, now: &Zoned, (keeper, entry): &(Keeper, Option<sioul_sync::devices::Entry>)) -> Seen {
        // Since when it keeps them: the later of this process's word and the keeper's own claim, never earlier than a spell this process missed.
        let judged = crate::dispatch::judge(if keeper.mine { "" } else { &keeper.computer }, keeper.since.max(keeper.claimed), entry.as_ref());
        let mode = crate::hours::hours_mode_at(hours, now).on(&judged.lines);
        let mut moment = crate::hours::attention_at(hours, &mode, now);
        // Within two minutes of a gathered time, new mail at the gathered times (◎) comes with it.
        moment.gathering = mailnote::gathered_at(&config.reminders.gathered_times(), now, mailnote::GATHERING_NEW).is_some();
        // Reachable lifts the Porch's rest after a pause: new mail told (part 3).
        let may = config.reminders.mail && (!moment.holds.porch_rests || moment.reachable);
        let gathered = mailnote::gathered_at(&config.reminders.gathered_times(), now, mailnote::GATHERING_LAST);
        Seen {
            attention: Attention::of(&config),
            words: sioul_core::words::Words::of(&config),
            always: People::load(&People::default_path()),
            config,
            senders: std::cell::OnceCell::new(),
            now: moment,
            may,
            keeper: keeper.computer.clone(),
            sure: judged.sure,
            marks: judged.marks,
            lines: judged.lines,
            gathered,
            at_gathering: std::cell::OnceCell::new(),
            hours: hours.clone(),
        }
    }

    /// The moment of the last gathered time, as a gathering: what the matrix
    /// and the hours said then (a gathered time in sleep or a pause tells nothing).
    fn at_gathering(&self) -> Option<&Now> {
        self.at_gathering
            .get_or_init(|| {
                let at = jiff::Timestamp::from_second(self.gathered?).ok()?.to_zoned(sioul_core::zone::current());
                let mode = crate::hours::hours_mode_at(&self.hours, &at).on(&self.lines);
                Some(Now { gathering: true, ..crate::hours::attention_at(&self.hours, &mode, &at) })
            })
            .as_ref()
    }

    fn senders(&self) -> &porch::Senders {
        self.senders.get_or_init(|| porch::Senders::load(&self.config))
    }

    /// What the matrix says of this message now (`Attention::mail`): its
    /// sender's row as the Porch weighs it, Always through, what the address
    /// it came to is for (unsaid: work's hours, but never closed for your
    /// safe senders: `Event::for_address`).
    fn decided(&self, t: &Triaged) -> Output {
        let area = t.card.account.as_deref().and_then(|id| self.config.account(id)).and_then(sioul_core::mailbox::said_area);
        self.attention.mail(t, self.senders(), &self.always, area, &self.words, &self.now)
    }

    /// Whether what the reading tells of `t` is sure: on the keeper always;
    /// elsewhere as `Sure::holds` says by when it reached its server.
    fn sure(&self, t: &Triaged) -> bool {
        self.sure.holds(t.card.path.as_deref().map_or(0, mailnote::arrived_at))
    }

    /// Told now, through the system's do-not-disturb, later, or never. On a
    /// device that does not keep the notices, what it is not sure the keeper
    /// tells waits: never claimed on a doubt.
    fn fate(&self, t: &Triaged) -> Fate {
        let out = self.decided(t);
        // At the gathered times, fetched late: it reached its server before the last gathering, which it joins now.
        let arrived = t.card.path.as_deref().map(mailnote::arrived_at).filter(|at| *at > 0);
        match out {
            _ if !self.may => Fate::Later,
            out if !out.told && out.level == Level::Gathered && self.comes_with(t, arrived) => Fate::Now,
            out if out.told && !self.sure(t) => Fate::Later,
            out if out.told && out.pierce => Fate::Through,
            out if out.told => Fate::Now,
            out if out.level == Level::Never => Fate::Never,
            _ => Fate::Later,
        }
    }

    /// Whether this message may be told now: by the keeper, or claimed
    /// elsewhere when sure the keeper tells it.
    fn tells(&self, t: &Triaged) -> bool {
        self.may && self.decided(t).told && self.sure(t)
    }

    /// Whether this message, at the gathered times (◎), belongs to the last
    /// gathering: it reached its server before it (`since`: when it did, the
    /// ledger's for what waited), its row told it at that gathered time, and
    /// still tells it at a gathering now. Told at the first look after it,
    /// however late.
    fn comes_with(&self, t: &Triaged, since: Option<i64>) -> bool {
        if !self.may || !mailnote::waited_for(since, self.gathered) {
            return false;
        }
        let Some(then) = self.at_gathering() else { return false };
        let area = t.card.account.as_deref().and_then(|id| self.config.account(id)).and_then(sioul_core::mailbox::said_area);
        let now = Now { gathering: true, ..self.now.clone() };
        let told = |moment: &Now| self.attention.mail(t, self.senders(), &self.always, area, &self.words, moment).told;
        told(then) && told(&now) && self.sure(t)
    }

    /// The moment (`mailnote::moment`); where something is said of a device,
    /// or an older Sioul counts (`Judged::marks`), with the keeper of the
    /// notices: the lease moving begins a moment, so that what this device
    /// kept is told here once it keeps them, and claimed where the new
    /// keeper is sure to tell it.
    fn moment(&self) -> String {
        let moment = mailnote::moment(&self.now, self.may);
        if self.marks { format!("{moment}:{}", self.keeper) } else { moment }
    }

    /// Messages judged as the Porch judges them: with the projects and their
    /// ties, the senders you let in, who is safe or blocked.
    fn judge(&self, files: &[PathBuf], stamp: i64) -> Vec<Triaged> {
        let (store, known) = self.world();
        porch::judge(files, &self.config.mail_sources(), store.as_ref(), &known, self.senders(), stamp)
    }

    /// The Porch as it is: every message not closed on yet.
    fn porch(&self, stamp: i64) -> Vec<Triaged> {
        let (store, known) = self.world();
        let state = sioul_core::state::PorchState::load(&sioul_core::state::PorchState::default_path());
        porch::gather(&self.config.mail_sources(), store.as_ref(), &known, self.senders(), &state, stamp)
    }

    fn world(&self) -> (Option<sioul_core::projects::ProjectStore>, porch::SenderList) {
        let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
        let store = self.config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(&self.config));
        (store, porch::KnownSenders::load(&self.config.known_senders_path()))
    }
}

/// After a fetch of an account (`new`: its inbox's arrivals; nothing on its
/// first fetch, which brings two weeks of mail): from a process without the
/// window (a phone's service).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn arrived(hours: &crate::hours::Hours, account: &str, new: &[PathBuf], first: bool) {
    arrived_from(hours, account, new, first, None);
}

/// The same, from the window's watchers.
pub(crate) fn arrived_in_window(hours: &crate::hours::Hours, window: Window, account: &str, new: &[PathBuf], first: bool) {
    arrived_from(hours, account, new, first, Some(window));
}

/// What your mail filters could not act on (a folder missing, the server
/// refusing), once this device's filters ran: told as any new mail is, by the
/// same rules, the arrivals having been held back for them
/// (`filters::untold`). Told once only: the ledger knows what was.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn unfiltered(hours: &crate::hours::Hours, account: &str, files: &[PathBuf]) {
    told(hours, account, files, None, false);
}

/// The same, from the window's watchers.
pub(crate) fn unfiltered_in_window(hours: &crate::hours::Hours, window: Window, account: &str, files: &[PathBuf]) {
    told(hours, account, files, Some(window), false);
}

fn arrived_from(hours: &crate::hours::Hours, account: &str, new: &[PathBuf], first: bool, window: Option<Window>) {
    if !first {
        told(hours, account, new, window, true);
    }
}

/// `files` judged and told by the rules of what reaches you; `hold`: what a
/// mail filter would move out of the inbox or mark read held back, for this
/// device's filters to act on first (`unfiltered` tells it if they cannot).
fn told(hours: &crate::hours::Hours, _account: &str, files: &[PathBuf], window: Option<Window>, hold: bool) {
    if files.is_empty() {
        return;
    }
    let config = load_config();
    if !config.reminders.mail {
        return;
    }
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let newsletters = config.reminders.mail_newsletters;
    let seen = Seen::now(hours, config, &now, &teller());
    let since = watched(&seen.moment(), stamp);
    let judged = seen.judge(files, stamp);
    // What your mail filters would move out of the inbox or mark read waits for them: told after, if they could not.
    let arrivals = if hold { crate::filters::untold(&seen.config, judged, seen.senders()) } else { judged };
    let path = Ledger::default_path();
    // Marked at once: those never told (its sender's row says "not at all"
    // now: on the Porch only), those waiting for their time, and those of the
    // batch, waiting until it is told (Sioul stopped before, they come with
    // "The Porch opens").
    // The mail notifications' ledger, this device's memory of what it told: without its lock
    // (refused), a write lost costs at most a message told twice, nothing of yours.
    let letters = sioul_core::filelock::with_lock_or_unlocked(&path, || {
        let mut ledger = Ledger::load(&path);
        let sorted = mailnote::sort(&arrivals, &ledger, newsletters, &seen.words, |t| seen.fate(t));
        for key in &sorted.never {
            ledger.tell(key, stamp);
        }
        // Waiting since it reached its server, never later than now: the gathered times read it so.
        let since = |key: &String| arrivals.iter().find(|t| mailnote::key(t) == *key).and_then(|t| t.card.path.as_deref()).map(mailnote::arrived_at).filter(|at| *at > 0).map_or(stamp, |at| at.min(stamp));
        for key in sorted.later.iter().chain(sorted.now.iter().map(|l| &l.key)) {
            ledger.wait(key, since(key));
        }
        ledger.forget_old(stamp);
        if let Err(e) = ledger.save(&path) {
            eprintln!("{e}");
        }
        sorted.now
    });
    // Some reached their server before this process watched the moment (the
    // night's mail, fetched by a computer that was off): the batch is
    // announced as mail that waited.
    if !letters.is_empty() {
        let waited = mailnote::any_waited(&letters, since);
        add_to_batch(hours, letters, window, waited);
    }
}

/// Every account fetched at once, in a process without the window (a phone's
/// background step, `steps::fetch_mail`): every arrival is known, so the batch
/// is told now, in one notification, not ten seconds on, which kept the phone
/// awake for nothing. The thread waiting for it finds it empty, and ends.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn close_now(hours: &crate::hours::Hours) {
    let (letters, window, opens) = {
        let Ok(mut batch) = BATCH.lock() else { return };
        batch.first = None;
        batch.last = None;
        batch.held = None;
        (std::mem::take(&mut batch.letters), batch.window.take(), std::mem::take(&mut batch.opens))
    };
    if !letters.is_empty() {
        tell_batch(hours, letters, window, opens);
    }
}

/// Waits for the batch to close (ten seconds without another arrival, a
/// minute at most), then tells it.
fn close_batch(hours: &crate::hours::Hours) {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let ready = {
            let Ok(mut batch) = BATCH.lock() else { return };
            let held = batch.held.is_some_and(|since| since.elapsed() < HELD_AT_MOST);
            let done = !held && (batch.last.is_none_or(|last| last.elapsed() >= GATHERED) || batch.first.is_some_and(|first| first.elapsed() >= AT_MOST));
            done.then(|| {
                batch.waiting = false;
                batch.first = None;
                batch.last = None;
                batch.held = None;
                (std::mem::take(&mut batch.letters), batch.window.take(), std::mem::take(&mut batch.opens))
            })
        };
        if let Some((letters, window, opens)) = ready {
            // Told already (`close_now`): nothing left.
            if !letters.is_empty() {
                tell_batch(hours, letters, window, opens);
            }
            return;
        }
    }
}

/// A batch told, its letters claimed first: those still waiting (told by
/// nobody else meanwhile). Nothing may be told now (a pause pressed in the
/// meantime): they keep waiting for their time. Some waited for it
/// (`opens`): "The Porch opens: …", for them all.
fn tell_batch(hours: &crate::hours::Hours, letters: Vec<Letter>, window: Option<Window>, opens: bool) {
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    if !Seen::now(hours, load_config(), &now, &teller()).may {
        return;
    }
    let mine = claim(letters, &[], stamp);
    if mine.is_empty() || !ours(window.as_ref()) {
        return;
    }
    let (title, body) = if opens { mailnote::opens(tr(), &mine) } else { mailnote::batch(tr(), &mine) };
    show(hours, &title, &body, mine.iter().any(|l| l.through), window.as_ref(), &mine);
}

/// Each minute: when the moment changed (a time began, waking, a pause or a
/// do-not-disturb over, Sioul starting), the mail that waited and may come
/// now, told in one notification. From a process without the window.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn tick(hours: &crate::hours::Hours) {
    tick_from(hours, None);
}

/// The same, from the window's minute: off its thread.
pub(crate) fn tick_in_window(hours: &crate::hours::Hours, window: Window) {
    let hours_kept = hours.clone();
    crate::spawn_named("mailnote", move || tick_from(&hours_kept, Some(window)));
}

fn tick_from(hours: &crate::hours::Hours, window: Option<Window>) {
    static BUSY: Mutex<()> = Mutex::new(());
    let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
    // New mail's last notification, its messages each dealt with on some device: taken away (`notices`).
    crate::notices::withdraw_if_settled();
    let config = load_config();
    if !config.reminders.mail {
        return;
    }
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let newsletters = config.reminders.mail_newsletters;
    let seen = Seen::now(hours, config, &now, &teller());
    let moment = seen.moment();
    watched(&moment, stamp);
    let changed = MOMENT.lock().is_ok_and(|mut last| last.replace(moment.clone()).as_ref() != Some(&moment));
    let path = Ledger::default_path();
    let ledger = Ledger::load(&path);
    // A gathered time passed since the last look that went through one (◎, the ledger's, every
    // process of this device): what waited for it comes, however late this look.
    let gathers = seen.gathered.is_some_and(|at| at > ledger.gathered);
    if !(changed || gathers) || !seen.may {
        return;
    }
    if ledger.waiting.is_empty() {
        return;
    }
    let items = seen.porch(stamp);
    let letters = mailnote::waited(&items, &ledger, newsletters, &seen.words, |t| seen.tells(t) || seen.comes_with(t, ledger.waiting.get(&mailnote::key(t)).copied()));
    // This gathering looked through: not again at the next minute.
    if let Some(at) = seen.gathered.filter(|_| gathers) {
        let _ = sioul_core::filelock::with_lock(&path, || {
            let mut kept = Ledger::load(&path);
            kept.gathered = kept.gathered.max(at);
            kept.save(&path)
        });
    }
    // Read meanwhile, blocked, set aside: waiting no more.
    let gone = mailnote::gone_by(&items, &ledger, newsletters, &seen.words);
    // With the window, gathered with what its fetches bring meanwhile (Sioul
    // starting): one notification. Without it, told now: the process may end.
    // A gathering alone opens no time: its letters are said as a batch is, not as "The Porch opens".
    if window.is_some() {
        claim(Vec::new(), &gone, stamp);
        if !letters.is_empty() {
            add_to_batch(hours, letters, window, changed);
        }
        return;
    }
    let mine = claim(letters, &gone, stamp);
    if mine.is_empty() || !ours(window.as_ref()) {
        return;
    }
    let (title, body) = if changed { mailnote::opens(tr(), &mine) } else { mailnote::batch(tr(), &mine) };
    show(hours, &title, &body, mine.iter().any(|l| l.through), window.as_ref(), &mine);
}

/// The letters still waiting in the ledger, marked told by this process
/// (the others are another's to tell, or told), each message once, whichever
/// of your addresses it came to (review of phase 2, M5); `gone` marked told
/// too, and those whose message was told already: here at another address,
/// or by another device (its told log, carried by the sharing: the
/// "notices" lease moved meanwhile), without a word.
fn claim(letters: Vec<Letter>, gone: &[String], stamp: i64) -> Vec<Letter> {
    claim_in(&Ledger::default_path(), &mailnote::told_elsewhere(&sioul_core::notices::folder(), &crate::notices::here_id(), stamp * 1000), letters, gone, stamp)
}

/// `claim`, with the ledger at `path` and the messages another device told (`elsewhere`).
fn claim_in(path: &std::path::Path, elsewhere: &std::collections::BTreeSet<String>, letters: Vec<Letter>, gone: &[String], stamp: i64) -> Vec<Letter> {
    let path = path.to_path_buf();
    // The mail notifications' ledger, this device's memory of what it told: without its lock
    // (refused), a write lost costs at most a message told twice, nothing of yours.
    sioul_core::filelock::with_lock_or_unlocked(&path, || {
        let mut ledger = Ledger::load(&path);
        let (mut seen, mut messages) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let mut gone: Vec<String> = gone.to_vec();
        let mut mine = Vec::new();
        for letter in letters {
            if !ledger.waiting.contains_key(&letter.key) || !seen.insert(letter.key.clone()) {
                continue;
            }
            if ledger.messages.contains_key(&letter.message) || elsewhere.contains(&letter.message) || !messages.insert(letter.message.clone()) {
                ledger.told_message(&letter.message, stamp);
                gone.push(letter.key);
                continue;
            }
            mine.push(letter);
        }
        for letter in &mine {
            ledger.told_message(&letter.message, stamp);
        }
        for key in mine.iter().map(|l| &l.key).chain(&gone) {
            ledger.tell(key, stamp);
        }
        if mine.is_empty() && gone.is_empty() {
            return mine;
        }
        match ledger.save(&path) {
            Ok(()) => mine,
            // Not written: told by none, rather than twice.
            Err(e) => {
                eprintln!("{e}");
                Vec::new()
            }
        }
    })
}

/// Whether this device tells: the one you used last (the "notices" lease,
/// renewed by the window; only read without it). Sharing off: this one.
fn ours(window: Option<&Window>) -> bool {
    match window {
        Some(w) => crate::share::keeper("notices", sioul_sync::lease::Rule::FollowsYou, w.active, false).0.mine,
        None => crate::share::looked("notices", sioul_sync::lease::Rule::FollowsYou).mine,
    }
}

/// The keeper of the notices as the claims read now, never renewed here
/// (`ours` renews the window's), with its entry as the folder holds it at
/// the same moment: whose cells each letter is judged by (`Seen::now`).
/// Sharing off: this device.
fn teller() -> (Keeper, Option<sioul_sync::devices::Entry>) {
    crate::share::keeper_and_entry("notices")
}

/// The notification: on a computer, a notice to know (`tell`,
/// docs/notifications.md: decision 1), about its first message (its address,
/// its file the hint), a click on it opening it; a button for each message it
/// names, three at most, each opening its own (`mailnote::openers`); at
/// normal urgency, for the minutes set, while someone is at the computer,
/// never in a pause or a do-not-disturb (the Porch keeps it); taken away
/// where it shows once each of its messages is dismissed, read or done on
/// any device. On Windows through Sioul's icon in the tray, whose message a
/// click opens. On a phone, Android's, in the quiet "New mail" channel (its
/// own when someone Always through is in it: `through`), each message named
/// with its own opener (`opens`), a tap opening the first. What it told,
/// said in this device's told log for the others.
fn show(hours: &crate::hours::Hours, title: &str, body: &str, through: bool, window: Option<&Window>, mine: &[Letter]) {
    let openers = mailnote::openers(tr(), mine);
    // Its messages' notices, kept here until each is settled on any device
    // (`notices`): then it is taken away where it shows.
    let told = crate::notices::posted_mail(mine.iter().map(|l| l.notice.clone()).collect(), mine.iter().map(|l| l.file.clone()).collect());
    // Told here: never told again by another device once the lease moves, at any of your addresses.
    let ids: Vec<String> = mine.iter().map(|l| l.message.clone()).filter(|id| !id.is_empty()).collect();
    if let Err(e) = mailnote::say_told(&sioul_core::notices::folder(), &crate::notices::here_id(), &ids, jiff::Timestamp::now().as_millisecond()) {
        eprintln!("sioul: mail notified: {e}");
    }
    #[cfg(target_os = "android")]
    {
        let _ = (window, told);
        // `open`, as an older MailNotes.java reads it: the one message's address, else none (the mailbox).
        let one = if mine.len() == 1 { openers.first().map_or("", |o| o.address.as_str()) } else { "" };
        crate::eventalarms::mail_note(title, body, through, one, &openers);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = window;
        let notice = mail_notice(title, body, &openers, &tr().text("reminder-open", None));
        // Someone Always through in it: piercing, as the model says; to know all the same.
        let mut out = sioul_core::notice::told(None);
        out.pierce = through;
        // Looked at while it shows: each of its messages dismissed, read or done on any device, taken away.
        crate::tell::tell_as(hours, notice, out, Some(Box::new(move || crate::notices::settled_mail(&told))));
    }
}

/// New mail's notice on a computer: about its first message (a click on it
/// opens it), a button for each opener; without any (no message named has an
/// address), about the mailbox at its top, "Open" opening it.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(crate) fn mail_notice(title: &str, body: &str, openers: &[mailnote::Opener], open: &str) -> sioul_core::notice::Notice {
    use sioul_core::notice::{Act, Kind, Notice, address};
    let Some(first) = openers.first() else {
        return Notice::new(address::MAILBOX, Kind::Mail, title, body).action(open, Act::Open { address: address::MAILBOX.to_string(), hint: String::new() });
    };
    openers.iter().fold(Notice::new(first.address.clone(), Kind::Mail, title, body).hint(first.hint.clone()), |notice, o| notice.action(o.label.clone(), Act::Open { address: o.address.clone(), hint: o.hint.clone() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(key: &str, message: &str) -> Letter {
        Letter { key: key.into(), sender: "Ana".into(), subject: "Dinner".into(), through: false, address: format!("mid:{message}@example.org"), notice: String::new(), file: String::new(), arrived: 0, message: message.into() }
    }

    /// The claim (review of phase 2, M3 to M5, L8): each waiting message told
    /// once, whichever address it came to; one another device told (its told
    /// log) and one told here at another address marked told without a word;
    /// a letter no longer waiting not told; all of them kept in the ledger.
    #[test]
    fn the_claim_tells_each_message_once_across_addresses_and_devices() {
        let path = std::env::temp_dir().join(format!("sioul-claim-{}.toml", std::process::id()));
        let mut ledger = Ledger::default();
        for key in ["home-1", "work-1", "home-2", "home-3", "home-4"] {
            ledger.wait(key, 100);
        }
        ledger.told_message("id:4", 50);
        ledger.save(&path).unwrap();
        let elsewhere: std::collections::BTreeSet<String> = ["id:2".to_string()].into();
        let letters = vec![letter("home-1", "id:1"), letter("work-1", "id:1"), letter("home-2", "id:2"), letter("home-3", "id:3"), letter("home-4", "id:4"), letter("gone-5", "id:5")];
        let mine = claim_in(&path, &elsewhere, letters, &[], 200);
        assert_eq!(mine.iter().map(|l| l.key.as_str()).collect::<Vec<_>>(), ["home-1", "home-3"], "its work copy, the one told elsewhere, the one told here before: none; one not waiting: none");
        let after = Ledger::load(&path);
        assert!(after.waiting.is_empty() && ["home-1", "work-1", "home-2", "home-3", "home-4"].iter().all(|k| after.told.contains_key(*k)), "{after:?}");
        assert!(["id:1", "id:2", "id:3", "id:4"].iter().all(|m| after.messages.contains_key(*m)), "{after:?}");
        // Claimed again: nothing, never twice.
        assert!(claim_in(&path, &Default::default(), vec![letter("home-1", "id:1")], &[], 300).is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
