// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Fetching new mail, read-only, into the account's Maildir.
//!
//! The first sync brings the last days of each folder (`sync_days`, 14 by
//! default), so the Porch shows soon. Then what arrives, by UID, the inbox
//! first, and, a round at a time, everything older, newest first: all your
//! mail is kept here, and the history setting only chooses what the window
//! shows. Older mail never takes the disk's reserve (`disk::room`): it waits,
//! and the window says so. Where sync stopped is kept per account and folder
//! in `$XDG_STATE_HOME/sioul/sync/<id>.toml`, after every batch, so an
//! interrupted sync resumes where it stopped.
//!
//! `watch` keeps the inbox open with IDLE (RFC 2177), so a code reaches you
//! within seconds of reaching your provider.

use crate::SyncError;
use crate::asked;
use crate::imap::{self, COMMAND, Imap, Server};
use crate::lastlook::{Looks, Opened};
use crate::mailbox;
use crate::verify::Verifier;
use sioul_core::folders::{self, Folder, Role};
use async_imap::types::Flag;
use async_imap::Session;
use tokio::io::{AsyncRead, AsyncWrite};
use serde::{Deserialize, Serialize};
use sioul_core::card::ImapOrigin;
use sioul_core::config::{Account, DEFAULT_SYNC_DAYS, state_dir};
use sioul_core::maildir::{self, Fetched};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::task::{Poll, Waker};
use std::time::{Duration, Instant, SystemTime};

/// What one sync brought.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub account: String,
    /// The files written, oldest first.
    pub new: Vec<PathBuf>,
    /// The first sync of the inbox: `new` holds the last days of mail, not only arrivals.
    pub first: bool,
    /// Messages in the inbox, on the server.
    pub inbox: u32,
    /// Files written besides the inbox's arrivals: other folders, older mail.
    /// Tied to their projects like the rest, never notified.
    pub elsewhere: Vec<PathBuf>,
    /// Older mail waits: fetching it would take the disk's reserve.
    pub held_back: bool,
    /// What a server said when it refused to keep a draft in its Drafts
    /// folder (`draftserver`), each refusal once: said on the account's card.
    pub drafts_refused: Vec<String>,
}

const INBOX: &str = "INBOX";
/// Messages per FETCH: small enough to save progress often.
const BATCH: usize = 50;
/// Older messages fetched per round, so new mail never waits long behind them.
const OLDER_PER_ROUND: usize = 300;
pub(crate) const FETCH: Duration = Duration::from_secs(180);
/// IDLE is renewed this often: RFC 2177 asks for less than 29 minutes, and a
/// connection that died silently is noticed sooner.
const IDLE: Duration = Duration::from_secs(5 * 60);
/// Without IDLE, Sioul looks this often.
const POLL: Duration = Duration::from_secs(2 * 60);
/// The first wait before reconnecting; it doubles up to ten minutes.
const FIRST_PAUSE: Duration = Duration::from_secs(30);
const LONGEST_PAUSE: Duration = Duration::from_secs(10 * 60);

/// Real time: every folder fetched this often, for a code or a password you wait for.
const REALTIME: Duration = Duration::from_secs(60);
/// Paces longer than this keep no connection open between fetches: IDLE
/// would bring the inbox sooner than wished (RFC 2177 renews under 29 minutes).
const SLOW: Duration = Duration::from_secs(25 * 60);

/// How often a long wait looks at the wall clock: the monotonic clock, which
/// timers count, stops while a phone sleeps.
const LOOK: Duration = Duration::from_secs(60);

/// How a watcher is told to stop, or to fetch now instead of waiting, and at what pace.
#[derive(Debug, Default)]
pub struct Control {
    stop: AtomicBool,
    nudge: AtomicBool,
    /// "Sync now": a refused password is tried again too.
    retry: AtomicBool,
    /// Every folder, every minute, until switched off.
    realtime: AtomicBool,
    /// Seconds between two fetches of the other folders; 0 for the default.
    pace: std::sync::atomic::AtomicU64,
    /// The app in the background (a phone's app put away): nothing starts on
    /// a timer but the inbox's watch; a nudge still does, and leaving it is one.
    quiet: AtomicBool,
    /// Wakes the pauses at once (`ring`); `lock` keeps a ring from passing
    /// unheard between a look at the flags and the wait.
    bell: Condvar,
    lock: Mutex<()>,
    /// The async waits (the mail watcher's), woken with the pauses.
    wakers: Mutex<Vec<Waker>>,
    /// The watch has ended, its last write done (`end`): what waits on it
    /// (`wait_ended`) may delete its folder without a fetch writing it again.
    ended: AtomicBool,
}

impl Control {
    /// Real time on or off; on, it fetches now.
    pub fn set_realtime(&self, on: bool) {
        self.realtime.store(on, Ordering::Relaxed);
        if on {
            self.nudge();
        }
    }

    pub fn realtime(&self) -> bool {
        self.realtime.load(Ordering::Relaxed)
    }

    /// The pace between two fetches; zero for the default.
    pub fn set_pace(&self, every: Duration) {
        self.pace.store(every.as_secs(), Ordering::Relaxed);
    }

    /// How long the inbox waits in IDLE, and the other folders between fetches.
    fn round(&self) -> Duration {
        if self.realtime() {
            return REALTIME;
        }
        match self.pace.load(Ordering::Relaxed) {
            0 => IDLE,
            seconds => Duration::from_secs(seconds),
        }
    }

    /// A pace slow enough to keep no connection open between fetches.
    fn slow(&self) -> bool {
        !self.realtime() && self.round() > SLOW
    }

    /// What a round of the mail watcher brings besides the inbox's new mail:
    /// the inbox's changes and older mail, and the other folders when they
    /// are `due`. Quiet, neither: they wait for the first round after.
    fn brings(&self, due: bool) -> (bool, bool) {
        let full = !self.quiet();
        (full, full && due)
    }

    /// Quiet or not: the app put away, or back. Quiet, a watcher starts
    /// nothing on its timer but the inbox's IDLE (new mail is still noticed,
    /// the other folders wait); leaving it wakes the watcher, as a nudge.
    pub fn set_quiet(&self, quiet: bool) {
        if self.quiet.swap(quiet, Ordering::Relaxed) && !quiet {
            self.nudge();
        }
    }

    pub fn quiet(&self) -> bool {
        self.quiet.load(Ordering::Relaxed)
    }

    /// Ends the watch at the next occasion: at once when waiting.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.ring();
    }

    /// Fetches now: ends the current wait, IDLE or pause.
    pub fn nudge(&self) {
        self.nudge.store(true, Ordering::Relaxed);
        self.ring();
    }

    /// "Sync now": a nudge, after which a watcher parked on a refused
    /// password tries it again, unchanged (see `Parked`).
    pub fn retry(&self) {
        self.retry.store(true, Ordering::Relaxed);
        self.nudge();
    }

    /// Whether "Sync now" was asked since last looked.
    pub(crate) fn retried(&self) -> bool {
        self.retry.swap(false, Ordering::Relaxed)
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Wakes every wait, to look at the flags again.
    fn ring(&self) {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.bell.notify_all();
        for waker in std::mem::take(&mut *self.wakers.lock().unwrap_or_else(PoisonError::into_inner)) {
            waker.wake();
        }
    }

    /// An async wait, woken at the next ring.
    fn listen(&self, waker: &Waker) {
        let mut wakers = self.wakers.lock().unwrap_or_else(PoisonError::into_inner);
        if !wakers.iter().any(|w| w.will_wake(waker)) {
            wakers.push(waker.clone());
        }
    }

    /// Waits `length` on this thread, or less when stopped or nudged. Counted
    /// on the wall clock too: a phone asleep for an hour ends a pause of 15
    /// minutes as soon as it wakes. While quiet, only a nudge ends it.
    pub fn pause(&self, length: Duration) {
        self.pause_by(length, SystemTime::now, LOOK);
    }

    /// `pause`, the wall clock read with `wall`, at least every `look`.
    fn pause_by(&self, length: Duration, wall: impl Fn() -> SystemTime, look: Duration) {
        let end = Deadline::after(length, wall());
        let mut held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !self.wakes() {
            let left = end.left(wall());
            held = if self.quiet() {
                self.bell.wait(held).unwrap_or_else(PoisonError::into_inner)
            } else if left.is_zero() {
                return;
            } else {
                self.bell.wait_timeout(held, left.min(look)).unwrap_or_else(PoisonError::into_inner).0
            };
        }
    }

    /// Waits for a nudge, however long, quiet or not: a watcher parked after
    /// a lasting error, instead of ending. False when stopped.
    pub fn park(&self) -> bool {
        let mut held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !self.wakes() {
            held = self.bell.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
        !self.stopped()
    }

    /// Whether the wait should end; a nudge is used up by ending one.
    fn wakes(&self) -> bool {
        self.stopped() || self.nudge.swap(false, Ordering::Relaxed)
    }

    /// Said by whoever ran the watch (`watch`), once it has returned:
    /// nothing of it writes any more.
    pub fn end(&self) {
        self.ended.store(true, Ordering::Relaxed);
        self.ring();
    }

    /// Waits until the watch has ended (`end`), at most `within`: whether it has.
    pub fn wait_ended(&self, within: Duration) -> bool {
        let until = std::time::Instant::now() + within;
        let mut held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !self.ended.load(Ordering::Relaxed) {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return false;
            }
            held = self.bell.wait_timeout(held, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}

/// A watcher parked after a lasting error: it waits for a nudge (a new
/// password, "Sync now", the app back) instead of ending, then tries again;
/// a refused password, unchanged, never by itself, only when asked to
/// ([`Control::retry`]): servers count failed logins by address, and lock
/// out every device behind it (`hostclock`). Until 5 December 2026 it was
/// tried again after an hour.
pub(crate) struct Parked {
    refused: Option<String>,
}

impl Parked {
    /// After `error`, met with `password` (the one refused, when it says so).
    pub(crate) fn after(error: &SyncError, password: Option<String>) -> Parked {
        Parked { refused: password.filter(|_| error.wants_password()) }
    }

    /// Whether going on depends on the password kept: one was refused.
    pub(crate) fn refused(&self) -> bool {
        self.refused.is_some()
    }

    /// Whether to try again, nudged, with the password kept now.
    pub(crate) fn again(&self, kept: Option<&str>) -> bool {
        self.refused.as_deref().is_none_or(|refused| kept.is_some_and(|k| k != refused))
    }
}

/// The end of a wait, on both clocks: the wall clock counts a phone's sleep,
/// the monotonic clock keeps a wall clock put back from stretching it.
struct Deadline {
    wall: Option<SystemTime>,
    steady: Option<Instant>,
}

impl Deadline {
    fn after(length: Duration, now: SystemTime) -> Deadline {
        Deadline { wall: now.checked_add(length), steady: Instant::now().checked_add(length) }
    }

    /// What is left of it, by whichever clock is further along; zero when over.
    fn left(&self, now: SystemTime) -> Duration {
        let wall = self.wall.map_or(Duration::MAX, |end| end.duration_since(now).unwrap_or_default());
        let steady = self.steady.map_or(Duration::MAX, |end| end.saturating_duration_since(Instant::now()));
        wall.min(steady)
    }
}

/// Logs in and opens the inbox read-only: the number of messages in it.
pub fn test(account: &Account, password: &str) -> Result<u32, SyncError> {
    let server = Server::of(account)?;
    block_on(async {
        let mut session = imap::open_by_person(&server, password).await?;
        let inbox = imap::within(COMMAND, session.examine(INBOX)).await?.map_err(imap::server)?;
        let _ = session.logout().await;
        Ok(inbox.exists)
    })
}

/// Fetches what is new since the last sync, in every folder; the first time,
/// the last `sync_days` days. The report is the inbox's.
pub fn sync(account: &Account, password: &str) -> Result<Report, SyncError> {
    let server = Server::of(account)?;
    block_on(async {
        let mut session = imap::open(&server, password).await?;
        asks_for_numbers(&mut session).await?;
        let mut report = fetch_new(&mut session, account).await;
        if let Ok(report) = report.as_mut() {
            let (elsewhere, held_back, end) = other_folders(&mut session, account).await;
            report.elsewhere.extend(elsewhere);
            report.held_back |= held_back;
            if let Err(e) = end {
                // The error is what is given: the inbox's new mail is told at the next pass.
                if !report.first {
                    tell_later(account, &report.new)?;
                }
                return Err(e);
            }
        }
        let _ = session.logout().await;
        if let Ok(report) = report.as_mut() {
            report.drafts_refused = drafts_round(&server, password, account, true, true).await;
        }
        report
    })
}

/// The drafts' round of an account alone (`draftserver`), on a connection of
/// its own, once a phone's background step told its mail
/// (crates/sioul-app/src/steps.rs): nothing new waits for an upload. Bounded
/// by `within`, what is left of the step's wake lock: what it could not do
/// is left for the next step, nothing recorded. Drafts with files attached
/// are left to the window's rounds there. Its refusals are not said (no card
/// shows them); the window says them.
pub fn drafts(account: &Account, password: &str, within: Duration) -> Result<(), SyncError> {
    let server = Server::of(account)?;
    block_on(async {
        if tokio::time::timeout(within, drafts_round(&server, password, account, false, false)).await.is_err() {
            eprintln!("an account: the drafts on the server: left for the next step");
        }
        Ok(())
    })
}

/// The inbox's arrivals alone, in one connection and without IDLE: what a
/// phone's background service fetches at its rhythm, while Sioul is closed
/// (crates/sioul-app/src/steps.rs). One fetch at a time per account, across
/// processes too, as for every fetch (`fetch_folder`).
pub fn inbox(account: &Account, password: &str) -> Result<Report, SyncError> {
    let server = Server::of(account)?;
    block_on(async {
        let mut session = imap::open(&server, password).await?;
        let report = fetch_folder(&mut session, account, &folders::folder(INBOX, None, None), false).await;
        let _ = session.logout().await;
        report
    })
}

/// The drafts' round (`draftserver`): each draft saved here placed in the
/// account's Drafts folder, each one gone removed from it, on a connection of
/// its own, once the account's mail is fetched: a slow or refused upload
/// never holds back new mail, the rules nor the other folders. No connection
/// when there is nothing to do, or while another process runs this account's
/// round. A connection lost is dropped, its work left for the next round;
/// every failure is written to the standard error. Returns the server's
/// refusals to say on the account's card, each once.
async fn drafts_round(server: &Server, password: &str, account: &Account, say: bool, attachments: bool) -> Vec<String> {
    let Some(_lock) = crate::draftserver::lock(account) else { return Vec::new() };
    let Some(work) = crate::draftserver::work_for(account, attachments) else { return Vec::new() };
    let round = async {
        let mut session = imap::open(server, password).await?;
        let name = mailbox::role_folder(&mut session, account, Role::Drafts, "Drafts").await?;
        let capabilities = imap::within(COMMAND, session.capabilities()).await?.map_err(imap::server)?;
        let (done, broken) = crate::draftserver::act(&mut session, account, &name, &work, crate::draftserver::Limits::of(&capabilities)).await;
        match &broken {
            Some(e) => eprintln!("an account: the drafts on the server: {e}"),
            None => {
                let _ = session.logout().await;
            }
        }
        crate::draftserver::finish(account, &done, say)
    };
    match round.await {
        Ok(said) => said,
        Err(e) => {
            eprintln!("an account: the drafts on the server: {e}");
            Vec::new()
        }
    }
}

/// Lists the folders, keeps the list, and fetches every folder but the inbox;
/// returns the files written, whether older mail waits for room, and what
/// stopped it, if anything did: what came before is given all the same.
async fn other_folders(session: &mut Imap, account: &Account) -> (Vec<PathBuf>, bool, Result<(), SyncError>) {
    let (mut written, mut held_back) = (Vec::new(), false);
    let end = each_folder(session, account, &mut written, &mut held_back).await;
    (written, held_back, end)
}

async fn each_folder(session: &mut Imap, account: &Account, written: &mut Vec<PathBuf>, held_back: &mut bool) -> Result<(), SyncError> {
    let list = match mailbox::list(session).await {
        // Refused: the list kept here stays, and the next round asks again.
        Err(SyncError::Server(_)) => {
            eprintln!("mail: a server refused to list its folders: asked again at the next round");
            return Ok(());
        }
        // Every account has an inbox (RFC 9051 §5.1): a list without one is not the account's folders.
        Ok(list) if !list.iter().any(|f| f.role == Role::Inbox) => {
            eprintln!("mail: a server listed no inbox: its list is not kept, and asked again at the next round");
            return Ok(());
        }
        list => mailbox::save_marked(account, list?)?,
    };
    let list = mailbox::standard_folders(session, account, list).await?;
    for folder in list.iter().filter(|f| f.role != Role::Inbox && mailbox::fetched(f, &list, account)) {
        let report = match fetch_folder(session, account, folder, true).await {
            // One folder refused holds back no other, unless the server is too busy for any.
            Err(SyncError::Server(why)) if !crate::imap::busy(&why) => {
                eprintln!("mail: a server refused a folder: asked for again at the next round");
                continue;
            }
            report => report?,
        };
        written.extend(report.new.into_iter().chain(report.elsewhere));
        *held_back |= report.held_back;
    }
    Ok(())
}

/// Keeps the inbox open and fetches what arrives, until stopped (see
/// [`Control`]). Every sync is reported, even an empty one, and every error,
/// before trying again; after a lasting one (a refused login, see
/// [`SyncError::is_lasting`]) it waits for a nudge, then tries again with the
/// password kept then (see `Parked`).
pub fn watch(account: &Account, password: &str, control: &Control, mut report: impl FnMut(Result<Report, SyncError>)) {
    let server = match Server::of(account) {
        Ok(server) => server.part("mail-watch"),
        Err(e) => return report(Err(e)),
    };
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(e) => return report(Err(e)),
    };
    runtime.block_on(async {
        let mut password = password.to_string();
        let mut pause = FIRST_PAUSE;
        while !control.stopped() {
            let Err(e) = keep_open(&server, &password, account, control, &mut report, &mut pause).await else { continue };
            let parked = e.is_lasting().then(|| Parked::after(&e, Some(password.clone())));
            // The server asked to wait (`hostclock`): not before the time it gave; a nudge
            // meanwhile only says it again, without the network.
            let asked = crate::hostclock::left(&e);
            report(Err(e));
            if let Some(parked) = parked {
                if control.retried() {
                    crate::draftserver::try_again(account);
                }
                loop {
                    woken(control).await;
                    if control.stopped() {
                        return;
                    }
                    if !parked.refused() {
                        break;
                    }
                    let kept = crate::secret::password(account).ok();
                    let asked = control.retried();
                    if parked.again(kept.as_deref()) || asked {
                        // Asked by the person: the refused password may go once more (`hostclock`).
                        if asked {
                            crate::hostclock::forgive_login(&crate::hostclock::of_server(&server.host, server.port), &server.login);
                            crate::draftserver::try_again(account);
                        }
                        password = kept.unwrap_or(password);
                        break;
                    }
                }
                pause = FIRST_PAUSE;
                continue;
            }
            // Nudged (the app back, "Sync now"): tried again at once, and soon again if it fails.
            pause = if wait(pause.max(asked), control).await { FIRST_PAUSE } else { (pause * 2).min(LONGEST_PAUSE) };
        }
    });
}

/// What the server can do; one that numbers its changes (CONDSTORE, RFC 7162)
/// is asked to say each folder's highest number as the folder opens
/// (`ENABLE`, RFC 5161: Dovecot says it only when asked), for the looks that
/// ask what changed alone (`lastlook`). Refused: whole looks, as without it.
async fn asks_for_numbers(session: &mut Imap) -> Result<async_imap::types::Capabilities, SyncError> {
    let capabilities = imap::within(COMMAND, session.capabilities()).await?.map_err(imap::server)?;
    if capabilities.has_str("ENABLE") && capabilities.has_str("CONDSTORE") {
        match imap::within(COMMAND, session.run_command_and_check_ok("ENABLE CONDSTORE")).await? {
            Ok(()) | Err(async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_)) => {}
            Err(e) => return Err(imap::server(e)),
        }
    }
    Ok(capabilities)
}

/// One connection, kept as long as it lives: fetch, wait for news, fetch again.
async fn keep_open(
    server: &Server,
    password: &str,
    account: &Account,
    control: &Control,
    report: &mut impl FnMut(Result<Report, SyncError>),
    pause: &mut Duration,
) -> Result<(), SyncError> {
    let (mut session, passage) = imap::open_kept(server, password).await?;
    let has_idle = asks_for_numbers(&mut session).await?.has_str("IDLE");
    // The other folders: at the start, then at each quiet round (five minutes), not at each arrival.
    let mut others_due = true;
    // What a server refused at the drafts' rounds, which run beside this one: said with the next report.
    let refused: std::sync::Arc<std::sync::Mutex<Vec<String>>> = std::sync::Arc::default();
    while !control.stopped() {
        let (full, others) = control.brings(others_due);
        let mut new = fetch_folder(&mut session, account, &folders::folder(INBOX, None, None), full).await?;
        // What stops the other folders is said after the mail that came.
        let mut end = Ok(());
        if others {
            let (elsewhere, held_back, stopped) = other_folders(&mut session, account).await;
            new.elsewhere.extend(elsewhere);
            new.held_back |= held_back;
            end = stopped;
        }
        if end.is_ok() {
            *pause = FIRST_PAUSE;
        }
        new.drafts_refused = refused.lock().map(|mut said| std::mem::take(&mut *said)).unwrap_or_default();
        let came = !new.new.is_empty();
        report(Ok(new));
        // What passed until now, in the connection log.
        if others || full || came {
            passage.arrived();
        }
        end?;
        // The drafts, once the new mail is reported, beside this connection, never before IDLE: on a
        // connection of their own, so that an upload, however slow, holds back no mail that comes
        // meanwhile. One round per account at a time (`draftserver::lock`): another skips its turn.
        // Asked by the person: those that failed and wait their turn go now too.
        if others && control.retried() {
            crate::draftserver::try_again(account);
        }
        if others && crate::draftserver::has_work(account, true) {
            let (server, password, account, refused) = (server.clone(), password.to_string(), account.clone(), std::sync::Arc::clone(&refused));
            tokio::spawn(async move {
                let said = drafts_round(&server, &password, &account, true, true).await;
                if let Ok(mut kept) = refused.lock() {
                    kept.extend(said);
                }
            });
        }
        if control.stopped() {
            break;
        }
        // A slow pace (a public address read twice a day): no connection kept meanwhile.
        if control.slow() {
            let _ = session.logout().await;
            wait(control.round(), control).await;
            return Ok(());
        }
        if !has_idle {
            wait(control.round().min(POLL), control).await;
            others_due = true;
            continue;
        }
        let mut idle = session.idle();
        imap::within(COMMAND, idle.init()).await?.map_err(imap::server)?;
        {
            let (news, _interrupt) = idle.wait_with_timeout(control.round().min(IDLE));
            tokio::select! {
                answer = news => {
                    others_due = answer.map_err(imap::server)? == async_imap::extensions::idle::IdleResponse::Timeout;
                }
                () = woken(control) => { others_due = true; }
            }
        }
        session = imap::within(COMMAND, idle.done()).await?.map_err(imap::server)?;
    }
    let _ = session.logout().await;
    Ok(())
}

/// Fetches the inbox's new messages into the Maildir.
async fn fetch_new(session: &mut Imap, account: &Account) -> Result<Report, SyncError> {
    fetch_folder(session, account, &folders::folder(INBOX, None, None), true).await
}

/// Fetches a folder's new messages into its Maildir, then (`full`) brings
/// back what changed there on the server and older mail. One fetch at a time
/// per account, across processes too (the window and `sioul sync`):
/// otherwise both would see the same new UIDs and write each message twice.
async fn fetch_folder<T>(session: &mut Session<T>, account: &Account, folder: &Folder, full: bool) -> Result<Report, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    let _lock = lock(&state_path.with_extension("lock"))?;
    let inbox = imap::within(COMMAND, session.examine(&folder.name)).await?.map_err(imap::server)?;
    let validity = inbox.uid_validity.unwrap_or(0);
    let mut state = SyncState::load(&state_path);
    let key = folder.name.as_str();
    // A new UIDVALIDITY means the server renumbered the folder: start over,
    // the numbering it left noted on this device first, before the state
    // forgets it, so that its copies the server no longer holds may go once
    // the folder is whole again (`renumbered::Left`).
    let left_path = state_dir().join("sync").join(format!("{}.renumbered.toml", account.id));
    if let Some(previous) = crate::renumbered::left_numbering(state.folders.get(key).map(|f| f.uidvalidity), validity) {
        let mut left = crate::renumbered::Left::load(&left_path);
        if left.note(key, previous) {
            left.save(&left_path).map_err(|e| SyncError::Disk(format!("{}: {e}", left_path.display())))?;
        }
    }
    let known = state.folders.get(key).copied().filter(|f| f.uidvalidity == validity);
    let last_uid = known.map_or(0, |f| f.last_uid);
    // Mail stored by a pass that stopped before it could say so: said by this one.
    let untold = state.untold_of(key, validity);
    let query = match known {
        // The last UID a server may give (2³²−1) has no next one.
        Some(_) => format!("UID {}:*", last_uid.saturating_add(1)),
        None => format!("SINCE {}", imap_date(first_window(account))),
    };
    let found = asked::search(session, &query).await?;
    let root = account.maildir_path().join(&folder.local);
    state.stopped.retain(|s| s.folder != key || (s.validity == validity && (s.uid <= last_uid || found.contains(&s.uid))));
    // A folder met for the first time: where its first window starts and ends. What of it comes at a
    // later pass, after a stop, is older mail, never told as new; what lies before it is the backfill's.
    let (floor, window) = match known {
        Some(f) => (last_uid, f.window),
        None => (found.iter().min().map_or(0, |first| first.saturating_sub(1)), found.iter().max().copied().unwrap_or(0)),
    };
    let (mut uids, mut newest) = to_fetch(found, floor, &root, validity);
    let now = jiff::Timestamp::now().as_second();
    state.rest(key, validity, &mut uids, now);
    // The messages met as new that the server did not give then, their wait over.
    let again: Vec<u32> = state.stopped.iter().filter(|s| s.folder == key && s.validity == validity && s.new && s.uid <= floor && !s.waits(now)).map(|s| s.uid).collect();
    if !again.is_empty() {
        let here = local_uids(&root, validity);
        uids.extend(again.into_iter().filter(|uid| !here.contains(uid)));
        uids.sort_unstable();
    }
    // The first message the server did not give, asked again at the next pass, so never passed; one
    // that waits longer (`Stopped`) is noted apart, and holds nothing back.
    let mut missing: Option<u32> = None;
    // The last UID to keep: below every message not here yet, `next` included.
    let up_to = |newest: u32, missing: Option<u32>, next: Option<u32>| missing.into_iter().chain(next).min().map_or(newest, |first| newest.min(first.saturating_sub(1))).max(floor);
    let mut report = Report { account: account.id.clone(), new: Vec::new(), first: known.is_none(), inbox: inbox.exists, elsewhere: Vec::new(), held_back: false, drafts_refused: Vec::new() };
    let reached = known.map_or_else(|| Reach::first(account), |k| k.reach());
    let stands = |last_uid: u32| FolderState { uidvalidity: validity, last_uid, since: reached.since, everything: reached.everything, sure: reached.sure, all_but: reached.all_but, window };
    // Without DNS (offline), mail is stored unchecked; a later pass checks it.
    let verifier = if uids.is_empty() { None } else { Verifier::new() };
    let mut batches = uids.chunks(BATCH).peekable();
    while let Some(batch) = batches.next() {
        let mut got = Got::default();
        let end = fetch_all(session, batch, &mut got, &root, validity).await;
        // Every message the server gave counts as fetched, Sioul's own draft copies too, which are never stored.
        let given: BTreeSet<u32> = got.arrived.iter().map(|m| m.uid).collect();
        let written = store_checked(got.arrived, validity, &root, verifier.as_ref(), drafts_of(account, folder)).await?;
        newest = given.iter().copied().fold(newest, u32::max);
        for (uid, path) in written {
            if known.is_some() && uid <= window {
                report.elsewhere.push(path);
            } else {
                if known.is_some() {
                    state.told_later(key, validity, uid);
                }
                report.new.push(path);
            }
        }
        // Stopped in the middle: what came is kept, and the rest asked for again.
        let cut = if end.is_err() { batch.iter().copied().find(|uid| !given.contains(uid) && !got.refused.contains(uid)) } else { None };
        state.given(key, validity, &given);
        for uid in got.refused.iter().copied().chain(cut.filter(|_| matches!(end, Err(SyncError::Network(_))))) {
            // Of the first window of a folder, and older: no arrival.
            let new = known.is_some() && uid > window;
            if !state.stopped_at(key, validity, uid, new, now) {
                missing = Some(missing.map_or(uid, |first| first.min(uid)));
            }
        }
        // One noted already, asked for again below what came: it stays noted, and holds nothing back.
        if let Some(uid) = got.unsure.filter(|uid| !state.stopped.iter().any(|s| s.folder == key && s.validity == validity && s.uid == *uid && *uid <= floor)) {
            missing = Some(missing.map_or(uid, |first| first.min(uid)));
        }
        if end.is_ok() {
            state.gone(key, validity, batch, &given, &held(&got.refused, got.unsure));
        }
        let last = up_to(newest, missing, cut.into_iter().chain(batches.peek().and_then(|b| b.first().copied()).filter(|uid| *uid > floor)).min());
        state.folders.insert(key.into(), stands(last));
        state.save(&state_path)?;
        end?;
    }
    if known.is_none() && window == 0 {
        // Nothing in the first window: remember the folder anyway, so the next
        // sync looks only at arrivals. Without UIDNEXT, the window is used again.
        if let Some(next) = inbox.uid_next {
            state.folders.insert(key.into(), stands(next.saturating_sub(1)));
            state.save(&state_path)?;
        }
    } else {
        // Up to what is here already (a sync stopped before it could say so), and past what waits.
        let top = uids.iter().chain(state.stopped.iter().filter(|s| s.folder == key).map(|s| &s.uid)).copied().fold(newest, u32::max);
        // One kept of another numbering (cut before this one was said) counts for nothing.
        let stood = state.folders.get(key).filter(|f| f.uidvalidity == validity).map(|f| f.last_uid);
        if stood.is_none_or(|stood| up_to(top, missing, None) > stood) {
            state.folders.insert(key.into(), stands(up_to(top, missing, None)));
            state.save(&state_path)?;
        }
    }
    // A message not here yet: the folder is whole but for it.
    if state.settle(key, validity) {
        state.save(&state_path)?;
    }
    let known = state.folders.get(key).copied().filter(|_| known.is_some()).map(|f| FolderState { last_uid, ..f });
    if let Some(known) = known
        && full
    {
        // Only what changed since the last look, where the server numbers its changes (`lastlook`).
        let looks_path = state_dir().join("sync").join(format!("{}.looks.toml", account.id));
        let mut looks = Looks::load(&looks_path);
        let opened = Opened { server: format!("{}@{}:{}", account.login().unwrap_or(""), account.host.as_deref().unwrap_or(""), account.port.unwrap_or(0)), validity, modseq: inbox.highest_modseq, exists: inbox.exists, uid_next: inbox.uid_next };
        let look = match mailbox::reconcile(session, &root, &opened, looks.of(key), jiff::Timestamp::now().as_second()).await {
            // The server refused to say what it holds: nothing goes here, the next look is a whole
            // one, and the mail that came is said all the same.
            Err(SyncError::Server(_)) => {
                eprintln!("mail: a server refused to say what a folder holds: nothing goes from it here");
                None
            }
            look => look?,
        };
        // A record not written costs a whole look, no more.
        if looks.keep(key, look) {
            let _ = looks.save(&looks_path);
        }
        match backfill(session, &mut state, &state_path, key, known, &root, validity, &mut report, drafts_of(account, folder)).await {
            // The older mail waits for the next pass; the new one, here already, is said.
            Err(SyncError::Server(_)) => eprintln!("mail: a server refused to give a folder's older mail: asked for again at the next pass"),
            end => end?,
        }
        // A renumbered folder's old copies, once the pass went through, under
        // the fetch lock (the unified mailbox's §5.4, `renumbered`), never in a
        // directory another address shares: those the new numbering holds
        // again; those of a numbering noted as left once the folder is whole,
        // every UID the server lists being here.
        let recorded = state.folders.get(key).map(|f| (f.uidvalidity, f.everything && f.sure));
        let mut left = crate::renumbered::Left::load(&left_path);
        // Whether another address shares the directory: the configuration read only when old copies are there.
        let plan = crate::renumbered::plan(&root, validity, recorded, &left.of(key), || crate::renumbered::shared_with_others(account));
        let mut removals = plan.paired;
        if !plan.unmatched.is_empty() {
            match asked::search(session, "ALL").await {
                Ok(server) => removals.extend(crate::renumbered::confirmed(plan.unmatched, server, &local_uids(&root, validity))),
                // Refused: nothing says what the server holds, so nothing goes.
                Err(SyncError::Server(_)) => {}
                Err(e) => return Err(e),
            }
        }
        if !removals.is_empty() {
            crate::renumbered::remove(&removals, key, &state_dir().join("sync").join(format!("{}.removed.log", account.id)));
        }
        if left.forget_gone(key, &root) {
            left.save(&left_path).map_err(|e| SyncError::Disk(format!("{}: {e}", left_path.display())))?;
        }
    }
    // Messages Sioul moved here without learning where the server put them
    // (`mailmoved`): those whose copy is here now are on their way no more.
    if sioul_core::mailmoved::waiting_for(&account.id, key) {
        let here: Vec<String> = sioul_core::mailcache::folder(&account.id, &account.maildir_path(), &folder.local).iter().filter_map(|(_, line)| sioul_core::mailfind::address_of_line(&account.id, line)).collect();
        let _ = sioul_core::mailmoved::arrived(&account.id, key, &here);
    }
    if !state.untold_of(key, validity).is_empty() {
        // Said now, with those of the passes that stopped, each still here, oldest first.
        if !untold.is_empty() {
            let mut told: Vec<PathBuf> = local_files(&root, validity).into_iter().filter(|(uid, path)| untold.contains(uid) && !report.new.contains(path)).map(|(_, path)| path).collect();
            told.append(&mut report.new);
            report.new = told;
        }
        state.untold.retain(|u| u.folder != key);
        state.save(&state_path)?;
    }
    Ok(report)
}

/// The account's own address when `folder` may hold Sioul's copies of its
/// drafts (its Drafts folder, or Gmail's All Mail, which holds them too):
/// what `store_checked` leaves out there.
pub(crate) fn drafts_of<'a>(account: &'a Account, folder: &Folder) -> Option<&'a str> {
    matches!(folder.role, Role::Drafts | Role::All).then(|| account.address.as_deref().unwrap_or("")).filter(|a| !a.is_empty())
}

/// The UIDs to fetch of those found, oldest first, and the newest of those
/// here already (else `last_uid`). Here already: a sync stopped between
/// storing mail and saving where it stopped, or whose state was lost, finds
/// them again, and they are not stored twice.
pub(crate) fn to_fetch(found: impl IntoIterator<Item = u32>, last_uid: u32, root: &Path, validity: u32) -> (Vec<u32>, u32) {
    // "UID n:*" also returns the newest message when nothing is newer (RFC 9051 §6.4.8).
    let mut uids: Vec<u32> = found.into_iter().filter(|uid| *uid > last_uid).collect();
    if uids.is_empty() {
        return (uids, last_uid);
    }
    let here = local_uids(root, validity);
    let newest = uids.iter().copied().filter(|uid| here.contains(uid)).fold(last_uid, u32::max);
    uids.retain(|uid| !here.contains(uid));
    uids.sort_unstable();
    (uids, newest)
}

/// How far back a folder was fetched: since a day (Unix seconds), or everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reach {
    since: Option<i64>,
    everything: bool,
    sure: bool,
    all_but: bool,
}

impl Reach {
    /// What a first sync brings: the first window.
    fn first(account: &Account) -> Reach {
        Reach { since: first_window(account).to_zoned(jiff::tz::TimeZone::UTC).ok().map(|z| z.timestamp().as_second()), everything: false, sure: false, all_but: false }
    }
}

impl FolderState {
    fn reach(self) -> Reach {
        Reach { since: self.since, everything: self.everything, sure: self.sure, all_but: self.all_but }
    }
}

/// The older messages of a folder, those not here yet, a round at a time,
/// newest first, each round sized first so the disk keeps its reserve; the
/// folder remembers once it holds everything, or everything but messages the
/// server does not give (`FolderState::all_but`): those alone are then asked
/// for, each when its wait is over, the folder's list no more.
#[allow(clippy::too_many_arguments)]
async fn backfill<T>(session: &mut Session<T>, state: &mut SyncState, state_path: &Path, key: &str, known: FolderState, root: &Path, validity: u32, report: &mut Report, drafts_of: Option<&str>) -> Result<(), SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    if known.everything && known.sure {
        return Ok(());
    }
    let now = jiff::Timestamp::now().as_second();
    let mut older: Vec<u32> = if known.all_but {
        state.stopped.iter().filter(|s| s.folder == key && s.validity == validity && s.uid <= known.last_uid).map(|s| s.uid).collect()
    } else {
        let found = asked::search(session, "ALL").await?;
        state.stopped.retain(|s| s.folder != key || s.uid > known.last_uid || found.contains(&s.uid));
        found.into_iter().filter(|uid| *uid <= known.last_uid).collect()
    };
    state.rest(key, validity, &mut older, now);
    // Those met as new are the arrivals' to ask for, and to tell.
    older.retain(|uid| !state.stopped.iter().any(|s| s.new && s.folder == key && s.validity == validity && s.uid == *uid));
    if !older.is_empty() {
        let here = local_uids(root, validity);
        older.retain(|uid| !here.contains(uid));
        older.sort_unstable_by(|a, b| b.cmp(a));
    }
    let round: Vec<u32> = older.iter().take(OLDER_PER_ROUND).copied().collect();
    if older.is_empty() && known.all_but {
        return Ok(());
    }
    // What the disk can take of this round, the newest first.
    let sizes = sizes_of(session, &round).await?;
    let mut room = crate::disk::room(root);
    let mut take = Vec::new();
    for uid in &round {
        let size = u64::from(sizes.get(uid).copied().unwrap_or(0));
        if size > room {
            report.held_back = true;
            break;
        }
        room -= size;
        take.push(*uid);
    }
    take.sort_unstable();
    let verifier = if take.is_empty() { None } else { Verifier::new() };
    for batch in take.chunks(BATCH) {
        let mut got = Got::default();
        let end = fetch_all(session, batch, &mut got, root, validity).await;
        let given: BTreeSet<u32> = got.arrived.iter().map(|m| m.uid).collect();
        report.elsewhere.extend(store_checked(got.arrived, validity, root, verifier.as_ref(), drafts_of).await?.into_iter().map(|(_, path)| path));
        let cut = if matches!(end, Err(SyncError::Network(_))) { batch.iter().copied().find(|uid| !given.contains(uid) && !got.refused.contains(uid)) } else { None };
        let before = state.stopped.clone();
        state.given(key, validity, &given);
        for uid in got.refused.iter().copied().chain(got.unsure).chain(cut) {
            state.stopped_at(key, validity, uid, false, now);
        }
        if end.is_ok() {
            state.gone(key, validity, batch, &given, &held(&got.refused, got.unsure));
        }
        if state.stopped != before {
            state.save(state_path)?;
        }
        end?;
    }
    // Everything only once the server said OK to each message asked: one it no longer holds by
    // then is gone; one it did not give is noted (`Stopped`), and asked for again.
    if !report.held_back && take.len() == older.len() {
        let mut folder = state.folders.get(key).copied().unwrap_or(known);
        folder.all_but = true;
        state.folders.insert(key.into(), folder);
        state.settle(key, validity);
        state.save(state_path)?;
    }
    Ok(())
}

/// The sizes of messages on the server (RFC822.SIZE), by UID, before fetching them.
async fn sizes_of<T>(session: &mut Session<T>, uids: &[u32]) -> Result<std::collections::HashMap<u32, u32>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let mut sizes = std::collections::HashMap::new();
    if uids.is_empty() {
        return Ok(sizes);
    }
    let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let mut stream = asked::fetch(session, &set, "(UID RFC822.SIZE)");
    while let Some(fetch) = stream.next().await? {
        if let (Some(uid), Some(size)) = (fetch.uid, fetch.size) {
            sizes.insert(uid, size);
        }
    }
    Ok(sizes)
}

/// The messages of a folder kept here, by UID, for this UIDVALIDITY.
fn local_files(root: &Path, validity: u32) -> BTreeMap<u32, PathBuf> {
    ["new", "cur"]
        .iter()
        .filter_map(|sub| crate::files::read_dir(root.join(sub)).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| maildir::origin_of(&e.path()).map(|o| (o, e.path())))
        .filter(|(o, _)| o.validity == validity)
        .map(|(o, path)| (o.uid, path))
        .collect()
}

/// The UIDs of a folder's messages kept here, for this UIDVALIDITY.
fn local_uids(root: &Path, validity: u32) -> BTreeSet<u32> {
    local_files(root, validity).into_keys().collect()
}

/// A message as the server gave it, before Sioul checks and stores it.
pub(crate) struct Arrived {
    uid: u32,
    flags: String,
    received: Option<i64>,
    raw: Vec<u8>,
}

impl Arrived {
    /// A message Sioul put on a server itself (`APPEND`), at `uid` there.
    pub(crate) fn appended(uid: u32, flags: String, raw: Vec<u8>) -> Arrived {
        Arrived { uid, flags, received: None, raw }
    }
}

/// One FETCH: every message of `set`. BODY.PEEK leaves the \Seen flag alone.
pub(crate) async fn fetch_batch<T>(session: &mut Session<T>, set: &str) -> Result<Vec<Arrived>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let (mut arrived, mut bare) = (Vec::new(), BTreeSet::new());
    match given_of(session, set, &mut arrived, &mut bare).await? {
        None => Ok(arrived),
        Some(why) => Err(why),
    }
}

/// The messages of `set` put in `arrived` as they come; the server's refusal, if it said one after
/// some of them or none. In `bare`, those it named without their text (a change of their flags said
/// meanwhile, or a message it cannot read).
async fn given_of<T>(session: &mut Session<T>, set: &str, arrived: &mut Vec<Arrived>, bare: &mut BTreeSet<u32>) -> Result<Option<SyncError>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let mut stream = asked::fetch_within(FETCH, session, set, "(UID FLAGS INTERNALDATE BODY.PEEK[])");
    loop {
        match stream.next().await {
            Ok(None) => return Ok(None),
            Ok(Some(mut fetch)) => {
                let Some(uid) = fetch.uid else { continue };
                let Some(raw) = fetch.body.take() else {
                    bare.insert(uid);
                    continue;
                };
                arrived.push(Arrived { uid, flags: maildir_flags(fetch.flags()), received: fetch.received, raw });
            }
            Err(why @ SyncError::Server(_)) => return Ok(Some(why)),
            Err(e) => return Err(e),
        }
    }
}

/// What a FETCH of several messages brought (`fetch_all`).
#[derive(Default)]
struct Got {
    arrived: Vec<Arrived>,
    /// Those the server does not give, while it gives others.
    refused: Vec<u32>,
    /// One refused alone by a server that gave nothing else either: nothing says whose fault it is.
    unsure: Option<u32>,
}

/// Those asked for and not given that the server still holds, as far as anybody knows.
fn held(refused: &[u32], unsure: Option<u32>) -> BTreeSet<u32> {
    refused.iter().copied().chain(unsure).collect()
}

/// The messages of `uids` put in `got`, those that came before an error too. A server that cannot
/// read one message refuses the whole command, some given or none: those not given are asked for
/// one by one, so that one unreadable message holds back no other. Whether these messages cannot
/// be read, or the server gives nothing for now, is told by asking for one it gave before (kept
/// here): refused too, or a server too busy, and that is the error.
async fn fetch_all<T>(session: &mut Session<T>, uids: &[u32], got: &mut Got, root: &Path, validity: u32) -> Result<(), SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let mut bare = BTreeSet::new();
    let why = given_of(session, &set, &mut got.arrived, &mut bare).await?;
    let given: BTreeSet<u32> = got.arrived.iter().map(|m| m.uid).collect();
    let Some(why) = why else {
        // Named, and its text never given: not here, whatever the OK says.
        got.refused = uids.iter().copied().filter(|uid| bare.contains(uid) && !given.contains(uid)).collect();
        return Ok(());
    };
    let left: Vec<u32> = uids.iter().copied().filter(|uid| !given.contains(uid)).collect();
    let (mut refused, mut busy) = (Vec::new(), 0);
    for uid in &left {
        let before = got.arrived.len();
        bare.clear();
        let why = given_of(session, &uid.to_string(), &mut got.arrived, &mut bare).await?;
        if let Some(why) = &why {
            busy = if matches!(why, SyncError::Server(words) if crate::imap::busy(words)) { busy + 1 } else { 0 };
        }
        if busy == 3 {
            return Err(why.unwrap_or(SyncError::Server(String::new())));
        }
        if why.is_some() || (got.arrived.len() == before && bare.contains(uid)) {
            refused.push(*uid);
        }
    }
    if refused.is_empty() {
        return Ok(());
    }
    if got.arrived.is_empty() && !gives_one_kept(session, root, validity).await? {
        if refused.len() > 1 {
            return Err(why);
        }
        got.unsure = refused.pop();
        return Ok(());
    }
    eprintln!("mail: a server refused to give {} messages of a folder: asked for again at a later pass", refused.len());
    got.refused = refused;
    Ok(())
}

/// Whether the server gives a message it gave before: the smallest of the newest kept here.
async fn gives_one_kept<T>(session: &mut Session<T>, root: &Path, validity: u32) -> Result<bool, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let kept = local_files(root, validity).into_iter().rev().take(BATCH).min_by_key(|(_, path)| crate::files::metadata(path).map_or(u64::MAX, |m| m.len()));
    let Some((uid, _)) = kept else { return Ok(false) };
    let (mut arrived, mut bare) = (Vec::new(), BTreeSet::new());
    Ok(given_of(session, &uid.to_string(), &mut arrived, &mut bare).await?.is_none())
}

/// Checks each message (SPF, DKIM, DMARC…, see `verify`) and writes it into the Maildir.
pub(crate) async fn store_checked(arrived: Vec<Arrived>, validity: u32, root: &Path, verifier: Option<&Verifier>, drafts_of: Option<&str>) -> Result<Vec<(u32, PathBuf)>, SyncError> {
    let mut written = Vec::new();
    for message in arrived {
        // In the account's Drafts folder (or Gmail's All Mail), `drafts_of` its own address: Sioul's
        // own copy of a draft (both its marks, from that address: `draftserver::own_copy`) is never
        // mail here, for no reader of it (agents, the money history, ties, rules) to meet. The marks
        // in any other folder, or from anyone else, are a message's words: stored as mail.
        if drafts_of.is_some_and(|own| sioul_core::draftserver::own_copy(&message.raw, own).is_some()) {
            continue;
        }
        let raw = match verifier {
            Some(v) => v.stamp(&message.raw).await,
            None => message.raw,
        };
        let fetched = Fetched { origin: ImapOrigin { validity, uid: message.uid }, flags: message.flags, received: message.received, raw: &raw };
        let path = maildir::store(root, &fetched).map_err(|e| SyncError::Disk(format!("{}: {e}", root.display())))?;
        written.push((message.uid, path));
    }
    Ok(written)
}

/// IMAP's system flags as Maildir's letters (<https://cr.yp.to/proto/maildir.html>),
/// and the keywords kept, `$Junk` and `$NotJunk`, as Dovecot's lowercase
/// letters (`maildir::KEYWORDS`): what you or a mail client said of a message,
/// which the spam filter learns from and the Porch heeds. `reconcile` keeps them in step.
pub(crate) fn maildir_flags<'a>(flags: impl Iterator<Item = Flag<'a>>) -> String {
    flags
        .filter_map(|flag| match flag {
            Flag::Seen => Some('S'),
            Flag::Answered => Some('R'),
            Flag::Flagged => Some('F'),
            Flag::Deleted => Some('T'),
            Flag::Draft => Some('D'),
            Flag::Custom(keyword) => maildir::keyword_letter(&keyword),
            _ => None,
        })
        .collect()
}

/// The first day a first sync brings: the first window (`sync_days`); older
/// mail follows, a round at a time.
fn first_window(account: &Account) -> jiff::civil::Date {
    let days = i64::from(account.sync_days.unwrap_or(DEFAULT_SYNC_DAYS));
    let today = sioul_core::zone::now().date();
    today.checked_sub(jiff::Span::new().days(days)).unwrap_or(today)
}

/// A day as IMAP writes dates: "18-Sep-2026", with English month names
/// whatever your language (RFC 9051 §9, date-month).
fn imap_date(day: jiff::civil::Date) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{}-{}-{}", day.day(), MONTHS[usize::from(day.month().unsigned_abs()) - 1], day.year())
}

/// Where sync stopped, per folder.
#[derive(Debug, Default, Serialize, Deserialize)]
struct SyncState {
    #[serde(default)]
    folders: BTreeMap<String, FolderState>,
    /// The messages the server did not give.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stopped: Vec<Stopped>,
    /// New mail stored by a pass that stopped before its report: the next one's report says it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    untold: Vec<Untold>,
}

/// A message stored here that no report named yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Untold {
    folder: String,
    validity: u32,
    uid: u32,
}

/// A message the server did not give: one it cannot read (it refuses it, or closes the connection at
/// it), or too long for the network of the moment. From the third time on, it waits longer and
/// longer, a day at most, and the others come meanwhile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stopped {
    folder: String,
    validity: u32,
    uid: u32,
    times: u32,
    /// The last time, Unix seconds.
    at: i64,
    /// It was asked for as new mail: told as such when it comes.
    #[serde(default)]
    new: bool,
}

impl Stopped {
    fn waits(&self, now: i64) -> bool {
        let minutes = if self.times < 3 { 0 } else { 1_i64 << self.times.min(11) };
        // A clock set back since: asked for.
        (0..(minutes * 60).min(86_400)).contains(&(now - self.at))
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
struct FolderState {
    uidvalidity: u32,
    last_uid: u32,
    /// The first day fetched, Unix seconds; unknown for folders synced before Sioul kept it.
    #[serde(default)]
    since: Option<i64>,
    /// Everything was fetched.
    #[serde(default)]
    everything: bool,
    /// `everything` said by a server's own OK: until 31 December 2026 a refusal was read as a
    /// folder with nothing left to fetch, so a folder marked before is looked at once more.
    #[serde(default)]
    sure: bool,
    /// Everything was fetched but messages the server does not give (`Stopped`).
    #[serde(default)]
    all_but: bool,
    /// The newest UID of the first window: what of it comes late is no new mail.
    #[serde(default)]
    window: u32,
}

/// How much of a folder is kept here: all of it, all of it since a day (Unix
/// seconds), or nothing known (never fetched, left on the server, or fetched
/// before Sioul kept how far back). A search asks the server for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Everything,
    Since(i64),
    Unknown,
}

/// How much of `folder` (its server name) this device holds, as its last sync left it.
pub fn kept(account: &Account, folder: &str) -> Kept {
    let state = SyncState::load(&state_dir().join("sync").join(format!("{}.toml", account.id)));
    match state.folders.get(folder) {
        Some(f) if f.everything && f.sure => Kept::Everything,
        Some(FolderState { since: Some(since), .. }) => Kept::Since(*since),
        _ => Kept::Unknown,
    }
}

/// The inbox's new mail whose report is lost to an error after it: said by the next pass.
fn tell_later(account: &Account, new: &[PathBuf]) -> Result<(), SyncError> {
    if new.is_empty() {
        return Ok(());
    }
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    let _lock = lock(&state_path.with_extension("lock"))?;
    let mut state = SyncState::load(&state_path);
    for origin in new.iter().filter_map(|path| maildir::origin_of(path)) {
        state.told_later(INBOX, origin.validity, origin.uid);
    }
    state.save(&state_path)
}

/// The UIDVALIDITY and the last UID fetched of an account's inbox, as this device's last sync
/// left it; None when none did.
pub(crate) fn inbox_stopped(account: &Account) -> Option<(u32, u32)> {
    let state = SyncState::load(&state_dir().join("sync").join(format!("{}.toml", account.id)));
    state.folders.get(INBOX).map(|f| (f.uidvalidity, f.last_uid))
}

/// Where a folder's sync stopped, forgotten: the next sync of it starts over.
pub(crate) fn forget_folder_state(account: &Account, name: &str) -> Result<(), SyncError> {
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    let _lock = lock(&state_path.with_extension("lock"))?;
    let mut state = SyncState::load(&state_path);
    if state.folders.remove(name).is_some() {
        state.save(&state_path)?;
    }
    Ok(())
}

/// Where a folder's sync stopped, moved to its new name once the server
/// renamed it (`mailbox::rename_folder`): its UIDVALIDITY with it, so a
/// server that gave the folder a new one is read whole again, as for any.
pub(crate) fn rename_folder_state(account: &Account, from: &str, to: &str) -> Result<(), SyncError> {
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    let _lock = lock(&state_path.with_extension("lock"))?;
    let mut state = SyncState::load(&state_path);
    if let Some(kept) = state.folders.remove(from) {
        state.folders.insert(to.to_string(), kept);
        // Those it did not give yet, and those to be told, with it.
        for folder in state.stopped.iter_mut().map(|s| &mut s.folder).chain(state.untold.iter_mut().map(|u| &mut u.folder)) {
            if folder == from {
                *folder = to.to_string();
            }
        }
        state.save(&state_path)?;
    }
    Ok(())
}

/// Where a folder's sync stopped, by its server name, as kept: its
/// UIDVALIDITY and the last UID fetched (tests of a rename).
#[cfg(test)]
pub(crate) fn folder_state_of(account: &Account, name: &str) -> Option<(u32, u32)> {
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    SyncState::load(&state_path).folders.get(name).map(|f| (f.uidvalidity, f.last_uid))
}

/// Where a folder's sync stopped, set (tests of a rename).
#[cfg(test)]
pub(crate) fn set_folder_state(account: &Account, name: &str, uidvalidity: u32, last_uid: u32) {
    let state_path = state_dir().join("sync").join(format!("{}.toml", account.id));
    let mut state = SyncState::load(&state_path);
    state.folders.insert(name.to_string(), FolderState { uidvalidity, last_uid, ..FolderState::default() });
    state.save(&state_path).unwrap();
}

impl SyncState {
    /// `uids` without those that wait (`Stopped`).
    fn rest(&self, folder: &str, validity: u32, uids: &mut Vec<u32>, now: i64) {
        let waits: BTreeSet<u32> = self.stopped.iter().filter(|s| s.folder == folder && s.validity == validity && s.waits(now)).map(|s| s.uid).collect();
        uids.retain(|uid| !waits.contains(uid));
    }

    /// Forgets those the server gave.
    fn given(&mut self, folder: &str, validity: u32, given: &BTreeSet<u32>) {
        self.stopped.retain(|s| !(s.folder == folder && s.validity == validity && given.contains(&s.uid)));
    }

    /// Forgets those asked for that the server, its answer whole, neither gave nor refused, alone or
    /// with all else (`Got::unsure`): it holds them no more.
    fn gone(&mut self, folder: &str, validity: u32, asked: &[u32], given: &BTreeSet<u32>, held: &BTreeSet<u32>) {
        self.stopped.retain(|s| !(s.folder == folder && s.validity == validity && asked.contains(&s.uid) && !given.contains(&s.uid) && !held.contains(&s.uid)));
    }

    /// Notes a message the server did not give; whether it waits from now on (else it is asked for
    /// at the next pass).
    fn stopped_at(&mut self, folder: &str, validity: u32, uid: u32, new: bool, now: i64) -> bool {
        match self.stopped.iter_mut().find(|s| s.folder == folder && s.validity == validity && s.uid == uid) {
            Some(known) => {
                (known.times, known.at) = (known.times.saturating_add(1), now);
                known.waits(now)
            }
            None => {
                self.stopped.push(Stopped { folder: folder.to_string(), validity, uid, times: 1, at: now, new });
                false
            }
        }
    }

    /// Says a folder whole once every message the server did not give came or went, and whole but
    /// for them while one is left; whether anything changed.
    fn settle(&mut self, folder: &str, validity: u32) -> bool {
        let left = self.stopped.iter().any(|s| s.folder == folder && s.validity == validity);
        let Some(state) = self.folders.get_mut(folder) else { return false };
        match (left, state.everything && state.sure, state.all_but) {
            (true, true, _) => (state.everything, state.sure, state.all_but) = (false, false, true),
            (false, false, true) => (state.since, state.everything, state.sure, state.all_but) = (None, true, true, false),
            _ => return false,
        }
        true
    }

    fn told_later(&mut self, folder: &str, validity: u32, uid: u32) {
        self.untold.push(Untold { folder: folder.to_string(), validity, uid });
    }

    fn untold_of(&self, folder: &str, validity: u32) -> BTreeSet<u32> {
        self.untold.iter().filter(|u| u.folder == folder && u.validity == validity).map(|u| u.uid).collect()
    }

    fn load(path: &Path) -> SyncState {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// Written next to its place, then moved: an interruption never leaves
    /// half a state, which would be read as none (every folder's first window
    /// fetched again).
    fn save(&self, path: &Path) -> Result<(), SyncError> {
        let fail = |e: std::io::Error| SyncError::Disk(format!("{}: {e}", path.display()));
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = toml::to_string(self).map_err(|e| SyncError::Disk(e.to_string()))?;
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, text).map_err(fail)?;
        crate::files::rename(&temporary, path).map_err(fail)
    }
}

/// The account's fetch lock (`fetch_folder` holds it for a whole folder):
/// what a move's file takes before it follows its message (`mailbox::follow`).
pub(crate) fn lock_path(account: &Account) -> PathBuf {
    state_dir().join("sync").join(format!("{}.toml", account.id)).with_extension("lock")
}

/// The same lock, waited for `wait` at most: none when it did not come (a
/// fetch of older mail may hold it for minutes), or cannot be taken here.
pub(crate) fn lock_within(path: &Path, wait: Duration) -> Option<crate::files::File> {
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).ok()?;
    }
    let file = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(crate::files::TryLockError::WouldBlock) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
}

/// An exclusive lock on a file, released when the returned file is dropped.
pub(crate) fn lock(path: &Path) -> Result<crate::files::File, SyncError> {
    let fail = |e: std::io::Error| SyncError::Disk(format!("{}: {e}", path.display()));
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    let file = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(path).map_err(fail)?;
    file.lock().map_err(fail)?;
    Ok(file)
}

fn runtime() -> Result<tokio::runtime::Runtime, SyncError> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| SyncError::Network(e.to_string()))
}

pub(crate) fn block_on<T>(future: impl Future<Output = Result<T, SyncError>>) -> Result<T, SyncError> {
    runtime()?.block_on(future)
}

/// Returns when the watcher is stopped or nudged.
async fn woken(control: &Control) {
    std::future::poll_fn(|context| {
        if control.wakes() {
            return Poll::Ready(());
        }
        control.listen(context.waker());
        // Rung between the look and the listening: not missed.
        if control.wakes() { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
}

/// Waits `length`, or less when stopped or nudged; on the wall clock too (see
/// `Deadline`). Whether it was nudged.
async fn wait(length: Duration, control: &Control) -> bool {
    let end = Deadline::after(length, SystemTime::now());
    loop {
        let left = end.left(SystemTime::now());
        if left.is_zero() {
            return false;
        }
        tokio::select! {
            () = tokio::time::sleep(left.min(LOOK)) => {}
            () = woken(control) => return !control.stopped(),
        }
    }
}

#[cfg(test)]
#[path = "fetch_refused_tests.rs"]
mod refused_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Sioul's own copy of a draft (both its marks, from the account's own
    /// address) is never stored by a fetch of the account's Drafts folder
    /// (or Gmail's All Mail): no reader of the mail kept here meets it. A
    /// draft another program saved again without the mark is mail; so are
    /// the same marks from anyone else, and in the inbox or any other folder.
    #[test]
    fn a_drafts_copy_is_never_stored() {
        use sioul_core::draftserver::{HEADER, mark, message_id};
        crate::dav::stand_in::home();
        let root = state_dir().join(format!("copies-never-stored-{}", std::process::id()));
        for sub in ["cur", "new", "tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let named = message_id("abc123", "r1", "example.org");
        let copy = format!("Message-ID: <{named}>\r\n{HEADER}: {}\r\nFrom: Me <me@example.org>\r\nSubject: Lunch\r\n\r\nText.\r\n", mark("abc123", "r1"));
        let saved_again = format!("Message-ID: <{named}>\r\nFrom: Me <me@example.org>\r\nSubject: Lunch\r\n\r\nText, edited elsewhere.\r\n");
        let forged = copy.replace("Me <me@example.org>", "Someone <someone@elsewhere.example>");
        let arrived = || vec![Arrived::appended(1, "S".into(), copy.clone().into_bytes()), Arrived::appended(2, "S".into(), saved_again.clone().into_bytes()), Arrived::appended(3, "S".into(), forged.clone().into_bytes())];
        let mut account = Account::imap("drafts-of", "me@example.org", "localhost", 993, sioul_core::config::Security::Tls, None);
        account.maildir = Some(root.display().to_string());
        let drafts = folders::folder("Drafts", Some("/"), Some(Role::Drafts));
        let written = block_on(store_checked(arrived(), 7, &root, None, drafts_of(&account, &drafts))).unwrap();
        assert_eq!(written.iter().map(|(uid, _)| *uid).collect::<Vec<_>>(), [2, 3], "the Drafts folder: the account's own copy left out");
        assert_eq!(drafts_of(&account, &folders::folder("[Gmail]/All Mail", Some("/"), Some(Role::All))), Some("me@example.org"));
        // The inbox, or any other folder: every message is mail, the marks only words.
        for folder in [folders::folder(INBOX, None, None), folders::folder("Archive", Some("/"), Some(Role::Archive))] {
            assert_eq!(drafts_of(&account, &folder), None);
        }
        let inbox = root.join("inbox");
        for sub in ["cur", "new", "tmp"] {
            std::fs::create_dir_all(inbox.join(sub)).unwrap();
        }
        let written = block_on(store_checked(arrived(), 8, &inbox, None, drafts_of(&account, &folders::folder(INBOX, None, None)))).unwrap();
        assert_eq!(written.len(), 3);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The window's watcher never waits for the drafts' upload before going
    /// back to IDLE: it starts their round as a task beside itself, once the
    /// round's mail is reported (re-review R2).
    #[test]
    fn the_watcher_never_waits_for_the_drafts() {
        let source = include_str!("fetch.rs");
        let watcher = source.split("async fn keep_open(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (reported, spawned, idle) = (watcher.find("report(Ok(new))").unwrap(), watcher.find("tokio::spawn(").unwrap(), watcher.find("session.idle()").unwrap());
        assert!(reported < spawned && spawned < idle, "reported, then the drafts beside, then IDLE");
        assert!(!watcher.contains("drafts_round(server, password, account, true, true).await"), "never awaited there");
    }

    #[test]
    fn imap_dates_are_english() {
        let day = jiff::civil::date(2026, 9, 18);
        assert_eq!(imap_date(day), "18-Sep-2026");
    }

    #[test]
    fn the_first_sync_is_short_whatever_the_history() {
        let mut account = Account::imap("a", "a@example.org", "imap.example.org", 993, Default::default(), None);
        let today = jiff::Zoned::now().date();
        assert_eq!(first_window(&account), today.checked_sub(jiff::Span::new().days(i64::from(DEFAULT_SYNC_DAYS))).unwrap());
        // The history only chooses what the window shows: everything is fetched after the first window.
        account.history_weeks = Some(0);
        account.sync_days = Some(3);
        assert_eq!(first_window(&account), today.checked_sub(jiff::Span::new().days(3)).unwrap());
        assert!(!Reach::first(&account).everything);
    }

    /// F3b: a nudge ends a pause at once, not at the next look half a second later.
    #[test]
    fn a_nudge_ends_a_pause_at_once() {
        let control = Control::default();
        let started = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                control.nudge();
            });
            control.pause(Duration::from_secs(10));
        });
        assert!(started.elapsed() < Duration::from_millis(400), "{:?}", started.elapsed());
    }

    /// F3b: the same for the mail watcher's waits, which say they were
    /// nudged (a failed connection is then tried again at once, and its
    /// pause starts over).
    #[test]
    fn a_nudge_ends_a_wait_at_once() {
        let control = Control::default();
        let started = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                control.nudge();
            });
            assert!(runtime().unwrap().block_on(wait(Duration::from_secs(10), &control)), "nudged");
        });
        assert!(started.elapsed() < Duration::from_millis(400), "{:?}", started.elapsed());
        assert!(!runtime().unwrap().block_on(wait(Duration::from_millis(20), &control)), "to its end");
    }

    /// A1: a pause counts the wall clock: a phone asleep past its end ends it
    /// as it wakes, not fifteen awake minutes later.
    #[test]
    fn a_pause_counts_the_time_asleep() {
        let control = Control::default();
        let start = SystemTime::now();
        let looks = std::cell::Cell::new(0);
        // The clock read at the start, at the first look, then after an hour asleep.
        let wall = || {
            looks.set(looks.get() + 1);
            if looks.get() <= 2 { start } else { start + Duration::from_secs(3600) }
        };
        let started = Instant::now();
        control.pause_by(Duration::from_secs(15 * 60), wall, Duration::from_millis(20));
        assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
        assert_eq!(looks.get(), 3);
    }

    /// Quiet (the app put away): a pause ends only when nudged, and leaving
    /// quiet is a nudge; the mail watcher brings the inbox's new mail only.
    #[test]
    fn quiet_waits_for_a_nudge() {
        let control = Control::default();
        assert_eq!(control.brings(true), (true, true));
        control.set_quiet(true);
        assert_eq!(control.brings(true), (false, false));
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| {
                control.pause(Duration::from_millis(30));
                done.send(()).unwrap();
            });
            assert!(ended.recv_timeout(Duration::from_millis(300)).is_err(), "not on its timer");
            control.nudge();
            ended.recv_timeout(Duration::from_secs(5)).expect("a nudge ends it");
            s.spawn(|| {
                control.pause(Duration::from_millis(30));
                done.send(()).unwrap();
            });
            assert!(ended.recv_timeout(Duration::from_millis(300)).is_err(), "still quiet");
            control.set_quiet(false);
            ended.recv_timeout(Duration::from_secs(5)).expect("leaving quiet ends it");
        });
        assert_eq!(control.brings(false), (true, false));
    }

    /// A2: a watcher parked after a lasting error waits for a nudge, quiet
    /// or not; stopped, it ends.
    #[test]
    fn a_parked_watcher_waits_for_a_nudge() {
        let control = Control::default();
        control.set_quiet(true);
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| done.send(control.park()).unwrap());
            assert!(ended.recv_timeout(Duration::from_millis(200)).is_err(), "parked");
            control.nudge();
            assert_eq!(ended.recv_timeout(Duration::from_secs(5)), Ok(true), "nudged: tries again");
            s.spawn(|| done.send(control.park()).unwrap());
            control.stop();
            assert_eq!(ended.recv_timeout(Duration::from_secs(5)), Ok(false), "stopped: ends");
        });
    }

    /// The review of 15 October 2026, L5: what deletes a watcher's folder
    /// waits for its end, not only its stop; a watch that does not end in
    /// time is said so.
    #[test]
    fn the_end_of_a_watch_is_waited_for() {
        let control = Control::default();
        control.stop();
        assert!(!control.wait_ended(Duration::from_millis(50)), "stopped is not ended: a fetch may still write");
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| done.send(control.wait_ended(Duration::from_secs(10))).unwrap());
            assert!(ended.recv_timeout(Duration::from_millis(200)).is_err(), "waiting");
            control.end();
            assert_eq!(ended.recv_timeout(Duration::from_secs(5)), Ok(true), "ended: the wait ends at once");
        });
        assert!(control.wait_ended(Duration::ZERO), "ended stays ended");
    }

    /// A2: a refused password is tried again once another is kept, never by
    /// itself however long or often nudged ("Sync now" apart, in `watch`);
    /// anything else lasting, at the next nudge.
    #[test]
    fn a_refused_password_waits_for_another() {
        let parked = Parked::after(&SyncError::Login("refused".into()), Some("old".into()));
        assert!(parked.refused());
        assert!(!parked.again(Some("old")) && !parked.again(None));
        assert!(parked.again(Some("new")));
        let portal = Parked::after(&SyncError::Tls("certificate".into()), Some("old".into()));
        assert!(!portal.refused() && portal.again(Some("old")));
    }

    /// A folder of this test's own, empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-fetch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// F2: a sync stopped between storing mail and saving where it stopped,
    /// or whose state was lost, does not store the same messages twice.
    #[test]
    fn mail_already_here_is_not_fetched_again() {
        let root = scratch("already-here");
        let message = |validity, uid| Fetched { origin: ImapOrigin { validity, uid }, flags: String::new(), received: None, raw: b"Subject: x\r\n\r\nx\r\n" };
        for (validity, uid) in [(7, 3), (7, 4), (6, 5)] {
            maildir::store(&root, &message(validity, uid)).unwrap();
        }
        assert_eq!(to_fetch([5, 3, 4], 2, &root, 7), (vec![5], 4), "5 of another UIDVALIDITY is another message");
        // Where sync stopped forgotten: the first window again, nothing twice.
        assert_eq!(to_fetch([3, 4], 0, &root, 7), (vec![], 4));
        assert_eq!(to_fetch([4], 4, &root, 7), (vec![], 4), "the newest, given again by UID 5:*");
        let _ = std::fs::remove_dir_all(root);
    }

    /// F2: where sync stopped is written next to its place, then moved: a
    /// write cut short never leaves half a state, which would be read as
    /// none (the last 14 days of every folder fetched again).
    #[test]
    fn where_sync_stopped_is_replaced_whole() {
        let dir = scratch("state");
        let path = dir.join("account.toml");
        let mut state = SyncState::default();
        state.folders.insert("INBOX".into(), FolderState { uidvalidity: 7, last_uid: 41, since: None, everything: true, sure: true, ..FolderState::default() });
        state.save(&path).unwrap();
        // Another name for the same file: written over in place, it would change too.
        let before = dir.join("before.toml");
        std::fs::hard_link(&path, &before).unwrap();
        state.folders.get_mut("INBOX").unwrap().last_uid = 42;
        state.save(&path).unwrap();
        assert_eq!(SyncState::load(&before).folders["INBOX"].last_uid, 41, "replaced, not written over");
        assert_eq!(SyncState::load(&path).folders["INBOX"].last_uid, 42);
        assert!(!path.with_extension("toml.new").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn flags_become_maildir_letters() {
        let flags = [Flag::Seen, Flag::Flagged, Flag::Recent];
        assert_eq!(maildir_flags(flags.into_iter()), "SF");
        // `$Junk` and `$NotJunk` are kept, whatever their case; other keywords are not.
        let flags = [Flag::Seen, Flag::Custom("$NotJunk".into()), Flag::Custom("$Forwarded".into()), Flag::Custom("$junk".into()), Flag::Custom("NonJunk".into())];
        assert_eq!(maildir_flags(flags.into_iter()), format!("S{}{}", maildir::NOT_JUNK, maildir::JUNK));
    }
}
