// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Mail filters, on the server (docs/client.md, "Filters"; what they say and
//! how a message is matched: `sioul_core::rules`).
//!
//! After each fetch, on every device that fetches (the window's watchers, a
//! phone's background step, `sioul watch`), the inbox's arrivals still unread
//! are judged as the Porch judges them, what it protects left out (mail set
//! aside, hostile mail, the spam filter's review queue, a code you asked
//! for), and what the filters that match say is done on the server: flags
//! and keywords first, then the move, one command per folder. Never on an
//! account's first fetch (its last two weeks), never on what was there
//! before: running them on the whole inbox is yours to ask (`run`, unmarked).
//!
//! No race between devices: before acting, a device marks the message
//! `$SioulFiltered` (`rules::FILTERED`) and acts only on what it marked.
//! With CONDSTORE (RFC 7162), the mark is set only if nothing changed the
//! message since its flags were read (`UNCHANGEDSINCE`): of two devices
//! fetching it in the same instant, one marks it, the other's store fails and
//! it leaves the message alone. Without CONDSTORE, the flags are read, then
//! the mark set: two devices would have to read in the same round trip. A
//! message read meanwhile, or gone from the inbox, is left alone. An act
//! that fails takes the mark off again, and the message waits for the next
//! fetch here (`Waiting`: three tries, two days) or another device's. A
//! server that keeps no keywords of its own (no `\*` in PERMANENTFLAGS:
//! Exchange, Outlook.com) cannot carry the mark: each device acts on what it
//! fetched; a move, a flag or a read mark done twice leaves the message as once.
//!
//! What is told (`Done::to_tell`, for the new-mail notifications): a message
//! a filter could not act on here is told as any new mail is, by the device
//! that fetched it; one it acted on, read meanwhile or gone, is not. One
//! another device marked is that device's to do: not told here yet, it waits
//! here too and is looked at again at the next fetch (the other device's act
//! wakes the inbox's watcher). Unmarked and still there, unread, it is this
//! device's to do; still marked ten minutes on (`STUCK`: that device stopped
//! half-way), this device takes it over: it takes the mark off, only if
//! nothing changed the message meanwhile (CONDSTORE), marks it again as its
//! own and acts, so that no message stays marked and unfiltered for good. An
//! act that fails then is told and tried again, as any.
//!
//! An automatic reply is marked once more, on its own message, just before
//! it goes (`$SioulReplied`, `replymark`): the device that marks it first
//! sends, whatever the logbook of claims could carry between devices.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::SyncError;
use crate::asked;
use crate::imap::{self, COMMAND, Imap, Server};
use crate::mailbox;
use crate::replymark::{Mark, Marking, Place};
use async_imap::types::Flag;
use serde::{Deserialize, Serialize};
use sioul_core::card::ImapOrigin;
use sioul_core::config::{Account, Config, state_dir};
use sioul_core::folders::{self, Folder, Role};
use sioul_core::maildir;
use sioul_core::rules::{self, Destination, Plan};
use sioul_core::wiring::acts::{self, Acts};
use sioul_core::wiring::fetch;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One message of an inbox, and what the filters do to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub file: PathBuf,
    pub plan: Plan,
    /// Tried before and failed: it may be read now (the flags went, the move did not).
    pub again: bool,
    /// Found marked by another device before, since then (Unix seconds): looked at again.
    pub claimed_since: Option<i64>,
}

/// Why a message could not be filtered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No folder of that name in the account (as the filter names it).
    NoFolder(String),
    /// The server keeps no keywords: a filter whose only act is one has nothing to do.
    NoKeywords,
    /// The server refused, or did not answer.
    Server(String),
    /// The server renumbered the inbox since it was fetched here: no longer that message.
    Renumbered,
}

/// What became of a run.
#[derive(Debug, Clone, Default)]
pub struct Done {
    /// Filtered here.
    pub acted: Vec<Job>,
    /// Left alone, someone having dealt with it: read meanwhile, or gone from
    /// the inbox; or an automatic reply alone, which a server without keywords
    /// cannot carry (`replies_unmarked`).
    pub left: Vec<PathBuf>,
    /// Marked by another device, which acts on it: not told here, and looked at again at the next fetch.
    pub elsewhere: Vec<Job>,
    /// Not done, and why; marked again for nobody: tried again at the next fetch. Told as new mail.
    pub failed: Vec<(Job, Failure)>,
    /// The server keeps no keywords: nothing was marked.
    pub unmarked: bool,
    /// Moved on the server: each message's file here, the folder it went to
    /// (its server name), and its place there when the server said (COPYUID).
    pub moved: Vec<(PathBuf, String, Option<ImapOrigin>)>,
    /// Automatic replies sent, and those that could not be, with the first
    /// reason (`reply_error`).
    pub replies: usize,
    pub replies_failed: usize,
    pub reply_error: Option<SyncError>,
    /// Automatic replies not sent because the server keeps no keywords:
    /// Sioul cannot make sure one device alone answers there.
    pub replies_unmarked: usize,
    /// Automatic replies owed that no device could send within a day, or
    /// whose account is no longer here: given up, and said.
    pub replies_lost: usize,
    /// This device's page of the logbook of claims was written (`claims`):
    /// a phone sends it at once, not at its next step.
    pub claims_written: bool,
}

impl Done {
    /// The messages a filter could not act on here: told as any new mail is
    /// (the window's `mailnote`), which held them back for the filters. A
    /// retry that works later does not tell them again.
    pub fn to_tell(&self) -> Vec<PathBuf> {
        self.failed.iter().map(|(job, _)| job.file.clone()).collect()
    }

    /// What could not be done, in a sentence, for `account` (its address as
    /// you read it): the first failure, with how many failed so; none when
    /// everything was done.
    pub fn said(&self, tr: &sioul_core::i18n::Translator, account: &str) -> Option<String> {
        let (_, first) = self.failed.first()?;
        let alike = self.failed.iter().filter(|(_, why)| std::mem::discriminant(why) == std::mem::discriminant(first)).count();
        let mut args = tr.counted(alike);
        args.set("account", account.to_string());
        let id = match first {
            Failure::NoFolder(folder) => {
                args.set("folder", folder.clone());
                "filter-failed-folder"
            }
            Failure::NoKeywords => "filter-failed-keywords",
            Failure::Server(_) => "filter-failed-server",
            Failure::Renumbered => "filter-failed-renumbered",
        };
        Some(tr.text(id, Some(&args)))
    }
}

/// What the filters do to these messages of `account`'s inbox, judged as
/// the Porch judges them now: what it protects, and what no filter takes,
/// left out. The filters alone: what "Try it" and "Run them on the inboxes"
/// ask (`jobs_at_fetch` adds the rules).
pub fn jobs(config: &Config, account: &Account, files: &[PathBuf]) -> Vec<Job> {
    jobs_with(config, account, files, || (Vec::new(), Acts::default()))
}

/// What the filters not folded yet and the rules that act on the server
/// (`fetch::acting_here`: yours, in their order, and the presets on; none
/// while the record of acts does not read)
/// do to these messages after a fetch.
pub fn jobs_at_fetch(config: &Config, account: &Account, files: &[PathBuf]) -> Vec<Job> {
    jobs_with(config, account, files, || fetch::acting_here(config))
}

fn jobs_with(config: &Config, account: &Account, files: &[PathBuf], acting: impl FnOnce() -> (Vec<sioul_core::wiring::store::Rule>, Acts)) -> Vec<Job> {
    let filters = &config.mail.filters;
    if files.is_empty() {
        return Vec::new();
    }
    let (server_rules, acts) = acting();
    if !filters.iter().any(|f| f.runs_on(&account.id)) && server_rules.is_empty() {
        return Vec::new();
    }
    let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    let store = config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(config));
    let known = sioul_core::porch::KnownSenders::load(&config.known_senders_path());
    let senders = sioul_core::porch::Senders::load(config);
    let now = jiff::Timestamp::now().as_second();
    let judged = sioul_core::porch::judge(files, &config.mail_sources(), store.as_ref(), &known, &senders, now);
    let here = fetch::Here::new(config, filters, server_rules, acts, &senders, store.as_ref(), sioul_core::zone::now());
    fetch::plans(&here, &judged).into_iter().filter(|(file, _)| files.contains(file)).map(|(file, plan)| Job { file, plan, again: false, claimed_since: None }).collect()
}

/// Whether anything acts on `account`'s server after a fetch here: a filter
/// not folded yet, or a rule that does (`fetch::server_rules_here`).
pub fn acts_on(config: &Config, account: &Account) -> bool {
    config.mail.filters.iter().any(|f| f.runs_on(&account.id)) || !fetch::server_rules_here(config).is_empty()
}

/// The messages of `account`'s inbox kept here, read or not.
pub fn inbox_files(account: &Account) -> Vec<PathBuf> {
    let root = account.maildir_path();
    ["new", "cur"]
        .iter()
        .filter_map(|sub| crate::files::read_dir(root.join(sub)).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| maildir::origin_of(p).is_some())
        .collect()
}

/// After a fetch of `account`'s inbox (`new`: its arrivals, oldest first,
/// none at all when only something waits): those still unread, and those an
/// earlier look left waiting (a failure, another device's mark), filtered on
/// the server, each marked first. Nothing on its first fetch.
///
/// An automatic reply goes once across your devices (`sharing`, `claims`):
/// with sharing on, it is owed here (`Owed`, its line in the record of acts
/// written now as owed), its sender claimed in the logbook, and sent at a
/// later pass once the other devices acknowledged that claim; another
/// device's claim or "done" on that sender keeps it from going here. Alone,
/// it goes at once, as before. What is owed is looked at even once no rule
/// acts on this account any more (given up, said).
pub fn after_fetch(config: &Config, account: &Account, password: &str, new: &[PathBuf], first: bool, sharing: &Sharing) -> Done {
    if first {
        return Done::default();
    }
    if !acts_on(config, account) {
        return owed_replies(config, account, password, Done::default(), sharing);
    }
    let (waiting, mut settled) = Waiting::files_of(account, jiff::Timestamp::now().as_second());
    let mut files: Vec<PathBuf> = new.iter().filter(|f| !maildir::flags_of(f).contains('S')).cloned().collect();
    for (file, _) in &waiting {
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    if files.is_empty() {
        Waiting::note(account, &Done::default(), &settled);
        return owed_replies(config, account, password, Done::default(), sharing);
    }
    let mut jobs = jobs_at_fetch(config, account, &files);
    for job in &mut jobs {
        if let Some((_, wait)) = waiting.iter().find(|(file, _)| *file == job.file) {
            if wait.elsewhere {
                job.claimed_since = Some(wait.since);
            } else {
                job.again = true;
            }
        }
    }
    let done = if jobs.is_empty() {
        Done::default()
    } else {
        run(account, password, &jobs, true).unwrap_or_else(|e| Done { failed: jobs.iter().map(|j| (j.clone(), Failure::Server(format!("{e:?}")))).collect(), ..Done::default() })
    };
    let done = after_acts(account, password, done, sharing);
    // What waited and no filter takes any more (changed meanwhile, read, set aside) waits no more.
    settled.extend(waiting.iter().filter(|(file, _)| !jobs.iter().any(|j| &j.file == file)).map(|(_, wait)| (wait.validity, wait.uid)));
    Waiting::note(account, &done, &settled);
    owed_replies(config, account, password, done, sharing)
}

/// Once the server acts are done here: each automatic reply sent, from the
/// account the message came to (`compose::automatic_reply`), and each rule's
/// act written in this device's record of acts (`fetch::acts_of`), which
/// every device reads, so that no rule acts twice on a message and a sender
/// gets one reply per period. A reply that could not be sent is said
/// (`Done::replies_failed`, `Done::reply_error`) and written down as failed,
/// never tried again (the message is marked done on the server: another try
/// could answer twice).
fn after_acts(account: &Account, password: &str, done: Done, sharing: &Sharing) -> Done {
    let at = jiff::Timestamp::now();
    let send = |outgoing: &sioul_core::compose::Outgoing| crate::send::send_built(&sioul_core::config::default_path(), account, password, outgoing, &mut None);
    let mark = |marking: &Marking| crate::replymark::mark(account, password, marking);
    let (done, lines, owed) = replies_and_acts(account, done, at, sharing.defers(), send, mark);
    Owed::add(&Owed::path(), owed);
    record(&lines);
    done
}

/// The lines written in this device's record of acts, which every device reads.
fn record(lines: &[sioul_core::wiring::acts::Act]) {
    if lines.is_empty() {
        return;
    }
    let device = crate::share::Here::load(&state_dir()).id;
    if let Err(e) = acts::append(&acts::own_log(&acts::folder(), &device), lines) {
        eprintln!("sioul: rules' record of acts: {e}");
    }
}

/// What became of one automatic reply (`send_reply`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Went {
    Sent,
    /// Not sent, and said (`Done::replies_failed`).
    Failed,
    /// Not sent: its message carried the mark of a reply already (`replymark`).
    Elsewhere,
}

/// One automatic reply sent from `account` at `at` (`compose::automatic_reply`),
/// counted in `done`. Its message (`marking`) is marked on the server first
/// (`mark`, `replymark::mark`): found marked, another device answered it,
/// and nothing goes; the server not reached, nothing goes either, said as a
/// failure (a reply lost, never sent twice); not found, it goes on the
/// logbook's word. A reply that cannot be written is never marked. A reply
/// sent whose copy could not be filed in Sent was sent.
fn send_reply(account: &Account, reply: &sioul_core::rules::Reply, marking: &Marking, at: jiff::Timestamp, done: &mut Done, send: &mut impl FnMut(&sioul_core::compose::Outgoing) -> Result<(), SyncError>, mark: &mut impl FnMut(&Marking) -> Mark) -> Went {
    let from_name = sioul_core::persons::from_name(account.name.as_deref(), &sioul_core::persons::here());
    let from_address = account.address.clone().unwrap_or_default();
    let written = if from_address.is_empty() {
        Err(SyncError::BadAddress)
    } else {
        sioul_core::compose::automatic_reply((&from_name, &from_address), &reply.to, &reply.subject, &reply.text, reply.in_reply_to.as_deref(), &reply.references, at.as_second()).map_err(SyncError::Message)
    };
    let outgoing = match written {
        Ok(outgoing) => outgoing,
        Err(e) => return reply_failed(done, e),
    };
    match mark(marking) {
        Mark::Taken => return Went::Elsewhere,
        Mark::Failed(e) => return reply_failed(done, e),
        Mark::Won | Mark::Missing | Mark::Unkept => {}
    }
    match send(&outgoing) {
        Ok(()) | Err(SyncError::NotFiled(_)) => {
            done.replies += 1;
            Went::Sent
        }
        // Perhaps it left: the sender is not answered again for it.
        Err(e) if e.may_have_left() => {
            eprintln!("sioul: automatic reply: its server never said whether it took it: counted as sent");
            done.replies += 1;
            Went::Sent
        }
        Err(e) => reply_failed(done, e),
    }
}

/// An automatic reply that did not go, counted in `done` with its first reason.
fn reply_failed(done: &mut Done, e: SyncError) -> Went {
    eprintln!("sioul: automatic reply: an account: {e:?}");
    done.replies_failed += 1;
    done.reply_error.get_or_insert(e);
    Went::Failed
}

/// Where a job's message is on the server once the run acted: where a rule
/// moved it (`Done::moved`, its place there when the server said), else in
/// the inbox at the place it was fetched from.
fn place_of(job: &Job, moved: &[(PathBuf, String, Option<ImapOrigin>)]) -> Option<Place> {
    if let Some((_, folder, at)) = moved.iter().find(|(file, _, _)| *file == job.file) {
        return Some(Place { folder: folder.clone(), validity: at.map_or(0, |o| o.validity), uid: at.map_or(0, |o| o.uid) });
    }
    maildir::origin_of(&job.file).map(|o| Place { folder: "INBOX".to_string(), validity: o.validity, uid: o.uid })
}

/// `after_acts` with its sending given (`send`): the replies sent, counted,
/// and the record's lines of what the rules did. With `defer` (sharing on),
/// no reply is sent here: each is owed (`Owed`), to go once its sender's
/// claim is acknowledged (`owed_replies`); its line is written now, as owed
/// (`acts::OWED`): every device, an older one too, then knows this message
/// is answered and this sender owed a reply, and never answers either
/// itself; how it ended is written when it does. Each reply carries where
/// its message is (`place_of`), for the mark before it goes (`mark`). One
/// sent at once whose message another device marked already is written as
/// answered there (`acts::ELSEWHERE`, `wrote` on: this sender was answered,
/// and the rule's history leaves the line to the device that sent it).
fn replies_and_acts(account: &Account, mut done: Done, at: jiff::Timestamp, defer: bool, mut send: impl FnMut(&sioul_core::compose::Outgoing) -> Result<(), SyncError>, mut mark: impl FnMut(&Marking) -> Mark) -> (Done, Vec<sioul_core::wiring::acts::Act>, Vec<OwedReply>) {
    let mut lines = Vec::new();
    let mut owed = Vec::new();
    let acted = std::mem::take(&mut done.acted);
    for job in &acted {
        if job.plan.rules.is_empty() {
            continue;
        }
        let place = place_of(job, &done.moved);
        match &job.plan.reply {
            Some(reply) if defer => {
                owed.push(OwedReply::of(&account.id, &job.plan.object, reply, place, at.as_second()));
                lines.extend(fetch::acts_of(&job.plan, at.as_millisecond(), true).into_iter().map(|line| if line.act == fetch::REPLY { sioul_core::wiring::acts::Act { owed: acts::OWED.to_string(), ..line } } else { line }));
            }
            Some(reply) => {
                let marking = Marking { place, message_id: reply.in_reply_to.clone() };
                let went = send_reply(account, reply, &marking, at, &mut done, &mut send, &mut mark);
                let elsewhere = |line: sioul_core::wiring::acts::Act| if went == Went::Elsewhere && line.act == fetch::REPLY { sioul_core::wiring::acts::Act { owed: acts::ELSEWHERE.to_string(), ..line } } else { line };
                lines.extend(fetch::acts_of(&job.plan, at.as_millisecond(), went != Went::Failed).into_iter().map(elsewhere));
            }
            None => lines.extend(fetch::acts_of(&job.plan, at.as_millisecond(), false)),
        }
    }
    done.acted = acted;
    (done, lines, owed)
}

/// Whether this device shares, and how it claims what must be done once
/// across your devices (`claims`).
#[derive(Debug, Clone, Default)]
pub enum Sharing {
    /// No sharing: this device alone acts, at once, as before.
    #[default]
    Alone,
    /// Sharing set up, its key not read now (a keyring locked): what must be
    /// done once waits, since another device may be doing it.
    Unread,
    /// The logbook of claims, in the sharing folder.
    Claims(crate::claims::Logbook),
}

impl Sharing {
    /// This device's sharing as `state` keeps it (`share::Here`), with the
    /// sharing's key when it could be read (`key`), this device's name (its
    /// own entry's when it has one, else `name`: the window and `sioul watch`
    /// say one name) and how often it looks again (`every`).
    pub fn of(state: &Path, key: Option<[u8; 32]>, name: &str, every: i64) -> Sharing {
        let here = crate::share::Here::load(state);
        let Some(folder) = here.folder_path() else { return Sharing::Alone };
        if here.id.is_empty() {
            return Sharing::Alone;
        }
        let Some(key) = key else { return Sharing::Unread };
        let entry = crate::devices::own(&crate::devices::own_path(state)).name;
        let name = if entry.trim().is_empty() { name.to_string() } else { entry };
        Sharing::Claims(crate::claims::Logbook { folder, key, device: here.id, name, every, kept: state.join("filters").join("claims.json") })
    }

    /// Whether an automatic reply waits for its claim rather than going at once.
    pub fn defers(&self) -> bool {
        !matches!(self, Sharing::Alone)
    }
}

/// The automatic replies of `account` owed here, after a pass (`settle_owed`):
/// sent, each once, those whose sender's claim was acknowledged (or at once
/// with sharing off), each written down as it went. With sharing on, a pass
/// runs while an automatic reply rule is on here, owed or not: this device
/// then says at each pass that it answers, and acknowledges the others'
/// claims. Nothing at all while nothing is owed and no such rule is on.
fn owed_replies(config: &Config, account: &Account, password: &str, mut done: Done, sharing: &Sharing) -> Done {
    let path = Owed::path();
    let rules: BTreeMap<String, i64> = fetch::server_rules_here(config).into_iter().filter(|r| r.then.action == "auto-reply").map(|r| (r.id.clone(), fetch::days_of(&r))).collect();
    if !path.present() && (rules.is_empty() || !matches!(sharing, Sharing::Claims(_))) {
        return done;
    }
    let served: BTreeSet<String> = config.accounts.iter().filter(|a| acts_on(config, a)).map(|a| a.id.clone()).collect();
    let acts = acts::Acts::read(&acts::folder());
    // Whom you answered already is not known: what is owed waits, nobody answered twice (`fetch::acting_here`).
    if !acts.whole() {
        for problem in acts.problems(&sioul_core::i18n::Translator::new("en")) {
            eprintln!("sioul: automatic reply: what is owed waits: {problem}");
        }
        return done;
    }
    let at = jiff::Timestamp::now();
    let mut send = |outgoing: &sioul_core::compose::Outgoing| crate::send::send_built(&sioul_core::config::default_path(), account, password, outgoing, &mut None);
    let mut mark = |marking: &Marking| crate::replymark::mark(account, password, marking);
    let lines = settle_owed(&path, account, &OwedHere { served: &served, rules: &rules, acts: &acts }, sharing, at, &mut done, &mut send, &mut mark);
    record(&lines);
    done
}

/// How long an automatic reply may stay owed: a day, then it goes no more,
/// and is said.
pub const OWED_FOR: i64 = 86_400;
const _: () = assert!(OWED_FOR + 2 * crate::claims::LAPSE < crate::claims::DONE_KEPT);

/// What a pass over the owed replies reads of this device: the accounts its
/// rules act on (`acts_on`), its automatic reply rules on and their days
/// between two replies to one sender (`fetch::days_of`), the record of acts.
struct OwedHere<'a> {
    served: &'a BTreeSet<String>,
    rules: &'a BTreeMap<String, i64>,
    acts: &'a acts::Acts,
}

/// Whether some device sent `sender` an automatic reply after `since_ms`:
/// a line of a reply sent (an owed one still owed is the logbook's to settle).
fn replied(acts: &acts::Acts, sender: &str, since_ms: i64) -> bool {
    acts.all.iter().any(|a| a.act == fetch::REPLY && a.wrote && a.owed != acts::OWED && a.result == sender && a.pending.is_empty() && a.at > since_ms)
}

/// The replies owed on `account` (in `path`) looked at once, under the owed
/// list's lock:
/// - given up, and said, those owed past `OWED_FOR` or whose account no
///   rule acts on here any more (`Done::replies_lost`); given up quietly
///   those whose rule is off, and those whose sender some device answered
///   meanwhile within the rule's days (the record of acts: a device that
///   slept through it never answers again);
/// - with sharing on, every owed sender claimed or kept claimed in the
///   logbook (`claims::Logbook::pass`), its reply as the work another
///   device takes over if this one goes away; those of accounts whose own
///   pass has not run lately left unclaimed, so that they hold nobody back;
///   another device's reply left behind taken over when this device can
///   send it; those of `account` acknowledged taken out of the list and
///   said done in the logbook, before they are sent; one another device did
///   given up;
/// - sharing off, those of `account` all; its key not read, none.
///
/// Then each is sent (`send`), out of the lock, its message marked on the
/// server first (`mark`: found marked, another device answered it, and it
/// ends as `acts::ELSEWHERE`), and the lines saying how each ended returned
/// for the record of acts.
#[allow(clippy::too_many_arguments)]
fn settle_owed(path: &Path, account: &Account, here: &OwedHere, sharing: &Sharing, at: jiff::Timestamp, done: &mut Done, send: &mut impl FnMut(&sioul_core::compose::Outgoing) -> Result<(), SyncError>, mark: &mut impl FnMut(&Marking) -> Mark) -> Vec<sioul_core::wiring::acts::Act> {
    use crate::claims::Standing;
    let now = at.as_second();
    let now_ms = at.as_millisecond();
    let settled: Result<(Vec<OwedReply>, Vec<sioul_core::wiring::acts::Act>, usize), sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(path, || {
        let mut owed = Owed::load(path);
        let mut lines = Vec::new();
        let mut lost = 0;
        owed.passes.insert(account.id.clone(), now);
        owed.passes.retain(|id, _| here.served.contains(id));
        let mut kept = Vec::new();
        for reply in owed.replies.drain(..) {
            let gone = !here.served.contains(&reply.account) || now - reply.since > OWED_FOR;
            let ended = match here.rules.get(&reply.rule) {
                // Its rule turned off: nothing more to send, nothing to say.
                None => Some(acts::ELSEWHERE),
                // Answered by another device meanwhile (this one asleep through it): nothing lost, nothing to say.
                Some(days) if replied(here.acts, &reply.sender_key, now_ms - days * 86_400_000) => Some(acts::ELSEWHERE),
                _ if gone => Some(acts::GIVEN_UP),
                Some(_) => None,
            };
            match ended {
                Some(how) => {
                    lost += usize::from(how == acts::GIVEN_UP);
                    lines.extend(reply.ended(now_ms, how));
                }
                None => kept.push(reply),
            }
        }
        owed.replies = kept;
        let mut due = Vec::new();
        match sharing {
            Sharing::Unread => {}
            Sharing::Alone => {
                let (mine, rest): (Vec<OwedReply>, Vec<OwedReply>) = owed.replies.drain(..).partition(|r| r.account == account.id);
                owed.replies = rest;
                due = mine;
            }
            Sharing::Claims(logbook) => {
                let lapse = crate::claims::lapse(logbook.every);
                let running = |r: &OwedReply| r.account == account.id || owed.passes.get(&r.account).is_some_and(|p| now - p <= lapse);
                let mut wanted: Vec<crate::claims::Want> = Vec::new();
                for reply in owed.replies.iter().filter(|r| running(*r)) {
                    if !wanted.iter().any(|w| w.object == reply.sender_key) {
                        // A "done" on this sender counts only within the rule's days before this message:
                        // one older answered an earlier message, as the plan read it (`fetch::acts_on`).
                        let after = reply.since - here.rules.get(&reply.rule).copied().unwrap_or(1) * 86_400;
                        wanted.push(crate::claims::Want { object: reply.sender_key.clone(), work: serde_json::to_value(reply).ok(), after });
                    }
                }
                match logbook.pass(&wanted, now) {
                    Ok(passed) => {
                        done.claims_written |= passed.wrote;
                        // Another device's reply left behind: this one's to send, when it can; since when
                        // it is owed restated on this device's clock (its day measured here from then on).
                        for (object, work, shift) in passed.orphans {
                            if let Ok(reply) = serde_json::from_value::<OwedReply>(work).map(|r| OwedReply { since: r.since + shift, ..r })
                                && reply.sender_key == object
                                && here.served.contains(&reply.account)
                                && here.rules.contains_key(&reply.rule)
                                && now - reply.since <= OWED_FOR
                                && !owed.replies.iter().any(|r| r.sender_key == object)
                            {
                                owed.replies.push(OwedReply { line: false, ..reply });
                            }
                        }
                        let stands = |r: &OwedReply| passed.standing.get(&r.sender_key).cloned().unwrap_or(Standing::Free);
                        let acting: Vec<String> = owed.replies.iter().filter(|r| r.account == account.id && stands(*r) == Standing::Act).map(|r| r.sender_key.clone()).collect();
                        // Said done before it goes: a stop in between leaves it done, never sent twice.
                        let said = acting.is_empty() || logbook.done(&acting, now).is_ok();
                        done.claims_written |= !acting.is_empty() && said;
                        let (mine, rest): (Vec<OwedReply>, Vec<OwedReply>) = owed.replies.drain(..).partition(|r| said && r.account == account.id && acting.contains(&r.sender_key));
                        for reply in rest {
                            if matches!(stands(&reply), Standing::Done(_)) {
                                lines.extend(reply.ended(now_ms, acts::ELSEWHERE));
                            } else {
                                owed.replies.push(reply);
                            }
                        }
                        due = mine;
                    }
                    Err(e) => eprintln!("sioul: the claims' logbook: {e}"),
                }
            }
        }
        owed.save(path);
        Ok((due, lines, lost))
    });
    let (due, mut lines, lost) = settled.unwrap_or_else(|refused| {
        eprintln!("filters: {refused}");
        (Vec::new(), Vec::new(), 0)
    });
    done.replies_lost += lost;
    for owed in due {
        let (_, reply) = owed.plan();
        let how = match send_reply(account, &reply, &owed.marking(), at, done, &mut *send, &mut *mark) {
            Went::Sent => acts::SENT,
            Went::Failed => acts::FAILED,
            Went::Elsewhere => acts::ELSEWHERE,
        };
        lines.extend(owed.ended(now_ms, how));
    }
    lines
}

/// Automatic replies owed on this device, each waiting for its sender's
/// claim to stand first in the logbook (`claims`)
/// (`$XDG_STATE_HOME/sioul/filters/replies.toml`, never shared: it holds
/// the address and the subject a reply needs).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Owed {
    /// When each account's own pass last ran here (Unix seconds): the
    /// replies of an account whose pass stopped (its password refused, its
    /// server down) are not kept claimed by the others' passes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    passes: BTreeMap<String, i64>,
    #[serde(default, rename = "reply")]
    replies: Vec<OwedReply>,
}

/// One automatic reply owed: what `compose::automatic_reply` needs, the rule
/// and the message it answers, since when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct OwedReply {
    account: String,
    rule: String,
    /// The message, as the record of acts names it (`fetch::object_of`).
    object: String,
    /// Its sender, as the record of acts and the logbook name it (`fetch::sender_key`).
    sender_key: String,
    to: String,
    subject: String,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    in_reply_to: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    references: Vec<String>,
    /// Owed since (Unix seconds).
    since: i64,
    /// Its line was written here as owed (`acts::OWED`) when it was
    /// planned; not for one taken over from another device.
    #[serde(default)]
    line: bool,
    /// Where its message was on the server after the fetch's acts, for the
    /// mark before it goes (`replymark`). It travels with the work sealed in
    /// the logbook, so that a device taking it over marks the same message.
    /// None from a device before 13 December 2026, which an older one
    /// ignores too: the message is then looked for by its Message-ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<Place>,
}

impl OwedReply {
    fn of(account: &str, object: &str, reply: &sioul_core::rules::Reply, place: Option<Place>, since: i64) -> OwedReply {
        OwedReply {
            account: account.to_string(),
            rule: reply.rule.clone(),
            object: object.to_string(),
            sender_key: reply.sender_key.clone(),
            to: reply.to.clone(),
            subject: reply.subject.clone(),
            text: reply.text.clone(),
            in_reply_to: reply.in_reply_to.clone(),
            references: reply.references.clone(),
            since,
            line: true,
            place,
        }
    }

    /// Its message, as its mark looks for it (`replymark`).
    fn marking(&self) -> Marking {
        Marking { place: self.place.clone(), message_id: self.in_reply_to.clone() }
    }

    /// The lines saying how it ended (`acts::SENT`, `FAILED`, `GIVEN_UP`,
    /// `ELSEWHERE`), at `at_ms`: one that ends its owed line, when this
    /// device wrote one; else, taken over from another device, its line as
    /// a reply sent or not (none when another device did it).
    fn ended(&self, at_ms: i64, how: &str) -> Vec<sioul_core::wiring::acts::Act> {
        if self.line {
            return vec![sioul_core::wiring::acts::Act { at: at_ms, rule: self.rule.clone(), object: self.object.clone(), result: self.sender_key.clone(), owed: how.to_string(), ..Default::default() }];
        }
        if how == acts::ELSEWHERE {
            return Vec::new();
        }
        let (plan, _) = self.plan();
        fetch::acts_of(&plan, at_ms, how == acts::SENT)
    }

    /// The plan its line in the record of acts comes from, and the reply.
    fn plan(&self) -> (Plan, sioul_core::rules::Reply) {
        let reply = sioul_core::rules::Reply {
            rule: self.rule.clone(),
            to: self.to.clone(),
            sender_key: self.sender_key.clone(),
            subject: self.subject.clone(),
            text: self.text.clone(),
            in_reply_to: self.in_reply_to.clone(),
            references: self.references.clone(),
        };
        let plan = Plan { rules: vec![(self.rule.clone(), "auto-reply".to_string())], object: self.object.clone(), reply: Some(reply.clone()), ..Plan::default() };
        (plan, reply)
    }
}

impl Owed {
    fn path() -> PathBuf {
        state_dir().join("filters").join("replies.toml")
    }

    fn load(path: &Path) -> Owed {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// Written back; the file removed once nothing is owed.
    fn save(&self, path: &Path) {
        if self.replies.is_empty() {
            let _ = crate::files::remove_file(path);
            return;
        }
        if let Some(parent) = path.parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        let _ = crate::files::write(path, toml::to_string(self).unwrap_or_default());
    }

    /// `owed` added, under the list's lock: one per sender, a sender owed
    /// already (from another message, another account) owed once.
    fn add(path: &Path, owed: Vec<OwedReply>) {
        if owed.is_empty() {
            return;
        }
        let added: Result<(), sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(path, || {
            let mut list = Owed::load(path);
            for reply in owed {
                if !list.replies.iter().any(|r| r.sender_key == reply.sender_key) {
                    list.replies.push(reply);
                }
            }
            list.save(path);
            Ok(())
        });
        if let Err(refused) = added {
            eprintln!("filters: {refused}");
        }
    }

    /// Whether a reply of `account` is owed here.
    fn of_account(path: &Path, account: &str) -> bool {
        path.present() && Owed::load(path).replies.iter().any(|r| r.account == account)
    }
}

/// Whether an automatic reply is owed on this device: a phone's mail rounds
/// go on for it, its sleep hours included, until it went or was given up.
pub fn owes() -> bool {
    let path = Owed::path();
    path.present() && !Owed::load(&path).replies.is_empty()
}

/// The messages a rule put in the trash on this run (`Done::moved`, a job
/// whose rules said "trash"): each folder's server name and the message's
/// place there, for the status line's Undo (`untrash`). One the server did
/// not place (no COPYUID) cannot be put back by its place: left out.
pub fn trashed_by_rules(done: &Done) -> Vec<(String, ImapOrigin)> {
    done.acted
        .iter()
        .filter(|job| job.plan.to == Some(Destination::Trash) && job.plan.rules.iter().any(|(_, action)| action == "trash"))
        .filter_map(|job| done.moved.iter().find(|(file, _, _)| *file == job.file))
        .filter_map(|(_, folder, place)| Some((folder.clone(), (*place)?)))
        .collect()
}

/// Messages a rule put in the trash put back into the inbox (the status
/// line's Undo), each only while it is where the rule left it: its folder's
/// numbering unchanged, its place still there (a message deleted or moved
/// since is left as it is). How many went back.
pub fn untrash(account: &Account, password: &str, trashed: &[(String, ImapOrigin)]) -> Result<usize, SyncError> {
    if trashed.is_empty() {
        return Ok(0);
    }
    let server = Server::of(account)?;
    let mut by_folder: BTreeMap<&str, Vec<ImapOrigin>> = BTreeMap::new();
    for (folder, place) in trashed {
        by_folder.entry(folder.as_str()).or_default().push(*place);
    }
    crate::fetch::block_on(async {
        let mut session = imap::open(&server, password).await?;
        let capabilities = imap::within(COMMAND, session.capabilities()).await?.map_err(imap::server)?;
        let (can_move, uidplus) = (capabilities.has_str("MOVE"), mailbox::uidplus(&capabilities));
        let mut back = 0;
        for (folder, places) in by_folder {
            let selected = imap::within(COMMAND, session.select(folder)).await?.map_err(imap::server)?;
            let validity = selected.uid_validity.unwrap_or(0);
            let uids = still_numbered(&places, validity);
            if uids.is_empty() {
                continue;
            }
            mailbox::move_to(&mut session, &mailbox::ranges(&uids), "INBOX", can_move, uidplus).await?;
            back += uids.len();
        }
        let _ = session.logout().await;
        Ok(back)
    })
}

/// The places of `places` a folder numbered `validity` still holds: none
/// when the server renumbered it since (another message may have a place
/// that was one of these).
fn still_numbered(places: &[ImapOrigin], validity: u32) -> BTreeSet<u32> {
    places.iter().filter(|p| p.validity == validity).map(|p| p.uid).collect()
}

/// Whether `account`'s filters are due for another pass here, new mail or
/// not, at the mail watcher's next report (every five minutes, IDLE's
/// renewal, or at the account's slower pace): another device's mark to see
/// through; a failure to try again, ten minutes after the last try at
/// least; an automatic reply owed here; or, with sharing set up, its key
/// read (`keyed`, asked last) and an automatic reply rule on, this device's
/// word in the logbook of claims (`claims`), which acknowledges the others'
/// claims and takes over what a device left behind, even while no mail comes.
pub fn due(config: &Config, account: &Account, keyed: impl FnOnce() -> bool) -> bool {
    let shared = crate::share::Here::load(&state_dir());
    let shares = shared.folder_path().is_some() && !shared.id.is_empty();
    let replies = fetch::server_rules_here(config).iter().any(|r| r.then.action == "auto-reply");
    due_in(&Waiting::path(), &Owed::path(), account, shares && replies, keyed, jiff::Timestamp::now().as_second())
}

/// `due`, the waiting and owed lists in `waiting` and `owed`, with sharing
/// set up and an automatic reply rule on here (`speaks`), at `now`.
fn due_in(waiting: &Path, owed: &Path, account: &Account, speaks: bool, keyed: impl FnOnce() -> bool, now: i64) -> bool {
    Waiting::load(waiting).messages.iter().any(|w| w.account == account.id && w.due(now)) || Owed::of_account(owed, &account.id) || (speaks && keyed())
}

/// The plans done on `account`'s inbox, in one session: with `claim`, each
/// message marked first, and left alone when another device marked it, it
/// was read meanwhile or it left the inbox (after a fetch); without, every
/// job, as you asked (the whole inbox). The copies here follow.
pub fn run(account: &Account, password: &str, jobs: &[Job], claim: bool) -> Result<Done, SyncError> {
    let server = Server::of(account)?;
    let placed: Vec<(ImapOrigin, Job)> = jobs.iter().filter_map(|j| Some((maildir::origin_of(&j.file)?, j.clone()))).collect();
    if placed.is_empty() {
        return Ok(Done::default());
    }
    let done = crate::fetch::block_on(async {
        let mut session = imap::open(&server, password).await?;
        let done = run_in(&mut session, account, placed, claim).await;
        let _ = session.logout().await;
        done
    })?;
    follow_here(account, &done.acted, &done.moved);
    Ok(done)
}

async fn run_in(session: &mut Imap, account: &Account, placed: Vec<(ImapOrigin, Job)>, claim: bool) -> Result<Done, SyncError> {
    let capabilities = imap::within(COMMAND, session.capabilities()).await?.map_err(imap::server)?;
    let (can_move, uidplus, condstore) = (capabilities.has_str("MOVE"), mailbox::uidplus(&capabilities), capabilities.has_str("CONDSTORE"));
    let inbox = if condstore { imap::within(COMMAND, session.select_condstore("INBOX")).await? } else { imap::within(COMMAND, session.select("INBOX")).await? }.map_err(imap::server)?;
    let validity = inbox.uid_validity.unwrap_or(0);
    // Keywords of its own: `\*` among the flags it keeps, or the mark itself.
    let marks = inbox.permanent_flags.iter().any(|f| matches!(f, Flag::MayCreate) || matches!(f, Flag::Custom(k) if k.eq_ignore_ascii_case(rules::FILTERED)));
    let mut done = Done { unmarked: !marks, ..Done::default() };
    let mut here: Vec<(u32, Job)> = Vec::new();
    for (origin, job) in placed {
        // Renumbered since: no longer this message, not filtered; told as new mail.
        if origin.validity == validity { here.push((origin.uid, job)) } else { done.failed.push((job, Failure::Renumbered)) }
    }
    let mine = if claim { claimed(session, here, marks, condstore, &mut done).await? } else { here };
    // Flags and keywords first, each message its own; then the moves, one per folder.
    let mut moves: BTreeMap<String, Vec<(u32, Job)>> = BTreeMap::new();
    let mut failed: Vec<(u32, Job, Failure)> = Vec::new();
    for (uid, mut job) in mine {
        // An automatic reply only where one device alone can be sure it answers: after a
        // fetch (`claim`), on a server that keeps the mark; never in a run you asked by hand.
        if job.plan.reply.is_some() && !(claim && marks) {
            job.plan.reply = None;
            job.plan.rules.retain(|(_, action)| action != "auto-reply");
            // Said once for the fetch: no automatic reply goes from an address whose server keeps no keywords.
            if !marks {
                done.replies_unmarked += 1;
            }
            // A reply was all it had to do: nothing to do here, nothing failed; told as new mail.
            if !job.plan.read && !job.plan.flag && job.plan.keywords.is_empty() && job.plan.to.is_none() {
                done.left.push(job.file);
                continue;
            }
        }
        let junk = job.plan.to == Some(Destination::Junk);
        let mut added: Vec<String> = Vec::new();
        if job.plan.read {
            added.push("\\Seen".into());
        }
        if job.plan.flag {
            added.push("\\Flagged".into());
        }
        if marks {
            added.extend(job.plan.keywords.iter().cloned());
            if junk {
                added.push("$Junk".into());
            }
        }
        // Nothing this server can keep, and nowhere to go: a keyword alone, without keywords
        // (or a reply alone, there). A reply alone, the mark kept: done once the reply is sent.
        if added.is_empty() && job.plan.to.is_none() && job.plan.reply.is_none() {
            failed.push((uid, job, Failure::NoKeywords));
            continue;
        }
        if !added.is_empty() {
            if let Err(e) = mailbox::store(session, &uid.to_string(), &format!("+FLAGS.SILENT ({})", added.join(" "))).await {
                failed.push((uid, job, Failure::Server(format!("{e:?}"))));
                continue;
            }
            if junk && marks {
                let _ = mailbox::store(session, &uid.to_string(), "-FLAGS.SILENT ($NotJunk)").await;
            }
        }
        match &job.plan.to {
            None => done.acted.push(job),
            Some(to) => match target(session, account, to).await {
                Ok(Some(folder)) => moves.entry(folder).or_default().push((uid, job)),
                // Into the inbox: where it is already.
                Ok(None) => done.acted.push(job),
                Err(why) => failed.push((uid, job, why)),
            },
        }
    }
    let mut placing = Vec::new();
    for (folder, list) in moves {
        let uids: BTreeSet<u32> = list.iter().map(|(uid, _)| *uid).collect();
        // Noted as on their way before the command (`mailbox::Intent`), each file's address read before it moves.
        let sources: BTreeMap<u32, String> = list.iter().filter_map(|(uid, job)| Some((*uid, sioul_core::mailfind::address_of_file(&account.id, &job.file)?))).collect();
        let mut intent = mailbox::Intent::new(&account.id, sources.values().cloned().collect());
        intent.note(&folder);
        let result = mailbox::move_to(session, &mailbox::ranges(&uids), &folder, can_move, uidplus).await;
        match intent.after(result) {
            Ok(placed) => placing.push((folder, placed, sources, list)),
            Err(e) => failed.extend(list.into_iter().map(|(uid, job)| (uid, job, Failure::Server(format!("{e:?}"))))),
        }
    }
    // Not done: unmarked again, for the next fetch or another device to try.
    if claim && marks && !failed.is_empty() {
        let uids: BTreeSet<u32> = failed.iter().map(|(uid, _, _)| *uid).collect();
        let _ = mailbox::store(session, &mailbox::ranges(&uids), &format!("-FLAGS.SILENT ({})", rules::FILTERED)).await;
    }
    done.failed.extend(failed.into_iter().map(|(_, job, why)| (job, why)));
    // Last, as it leaves each folder examined in turn: each set's places
    // confirmed by its Message-IDs (`mailbox::confirmed`).
    for (folder, placed, sources, list) in placing {
        let placed = match placed {
            Some(placed) => Some(mailbox::confirmed(session, &account.id, &folder, placed, &sources).await),
            None => None,
        };
        for (uid, job) in list {
            let place = placed.as_ref().and_then(|p| p.uids.get(&uid).map(|&new| ImapOrigin { validity: p.validity, uid: new }));
            done.moved.push((job.file.clone(), folder.clone(), place));
            done.acted.push(job);
        }
    }
    Ok(done)
}

/// The jobs this device may do: those still unread (or tried before), not
/// marked by another device, still in the inbox, and those another device
/// marked and left (`Found::Stuck`), their mark taken off first; then
/// marked, each only if nothing changed it since its flags were read
/// (CONDSTORE), else all at once.
pub(crate) async fn claimed<T>(session: &mut async_imap::Session<T>, jobs: Vec<(u32, Job)>, marks: bool, condstore: bool, done: &mut Done) -> Result<Vec<(u32, Job)>, SyncError>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let uids: BTreeSet<u32> = jobs.iter().map(|(uid, _)| *uid).collect();
    // Each message's flags now: read, marked, and its mod-sequence where the server counts changes.
    let mut now: BTreeMap<u32, (bool, bool, Option<u64>)> = BTreeMap::new();
    {
        let query = if condstore { "(UID FLAGS MODSEQ)" } else { "(UID FLAGS)" };
        let mut fetches = asked::fetch(session, &mailbox::ranges(&uids), query);
        while let Some(fetch) = fetches.next().await? {
            let Some(uid) = fetch.uid else { continue };
            let seen = fetch.flags().any(|f| matches!(f, Flag::Seen));
            let marked = fetch.flags().any(|f| matches!(&f, Flag::Custom(k) if k.eq_ignore_ascii_case(rules::FILTERED)));
            now.insert(uid, (seen, marked, fetch.modseq));
        }
    }
    let at = jiff::Timestamp::now().as_second();
    let mut free: Vec<(u32, Job, Option<u64>)> = Vec::new();
    let mut left: Vec<(u32, Job, Option<u64>)> = Vec::new();
    for (uid, job) in jobs {
        let flags = now.get(&uid);
        let modseq = flags.and_then(|(_, _, modseq)| *modseq);
        match found(flags.map(|(seen, marked, _)| (*seen, *marked)), &job, at) {
            Found::Free => free.push((uid, job, modseq)),
            Found::Settled => done.left.push(job.file),
            Found::Elsewhere => done.elsewhere.push(job),
            Found::Stuck => left.push((uid, job, modseq)),
        }
    }
    // A mark another device left: taken off, only if nothing changed the
    // message since its flags were read; then the message is free, its new
    // mod-sequence the one the server gives back. Changed meanwhile (that
    // device came back, or another took it over first): looked at again.
    for (uid, job, modseq) in left {
        let unmark = format!("-FLAGS.SILENT ({})", rules::FILTERED);
        match modseq.filter(|_| condstore) {
            Some(modseq) => match mailbox::store_if_unchanged(session, uid, modseq, &unmark).await? {
                Some(after) => free.push((uid, job, after)),
                None => done.elsewhere.push(job),
            },
            None => {
                mailbox::store(session, &uid.to_string(), &unmark).await?;
                free.push((uid, job, None));
            }
        }
    }
    if !marks || free.is_empty() {
        return Ok(free.into_iter().map(|(uid, job, _)| (uid, job)).collect());
    }
    let mut mine = Vec::new();
    let mut plain = Vec::new();
    for (uid, job, modseq) in free {
        match modseq.filter(|_| condstore) {
            Some(modseq) => {
                // Made, as its tagged answer says (never an untagged FETCH alone, `mailbox::store_if_unchanged`);
                // changed meanwhile: another device's mark, most likely; looked at again.
                let made = mailbox::store_if_unchanged(session, uid, modseq, &format!("+FLAGS.SILENT ({})", rules::FILTERED)).await?;
                if made.is_some() { mine.push((uid, job)) } else { done.elsewhere.push(job) }
            }
            None => plain.push((uid, job)),
        }
    }
    if !plain.is_empty() {
        let uids: BTreeSet<u32> = plain.iter().map(|(uid, _)| *uid).collect();
        mailbox::store(session, &mailbox::ranges(&uids), &format!("+FLAGS.SILENT ({})", rules::FILTERED)).await?;
        mine.extend(plain);
    }
    Ok(mine)
}

/// What a device may do with a message it is to filter, by its flags on the server now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// Unread, unmarked: this device marks it and acts.
    Free,
    /// Read meanwhile, or gone from the inbox: someone dealt with it.
    Settled,
    /// Marked by another device, which acts on it: looked at again later.
    Elsewhere,
    /// Marked by another device that has not acted on it for `STUCK`: this
    /// device takes the mark off and does it.
    Stuck,
}

/// Another device's mark that stays this long, the message neither read nor
/// gone: that device stopped half-way (closed, out of battery, out of reach).
const STUCK: i64 = 10 * 60;

/// What a device may do with `job`'s message, from its flags on the server
/// (`flags`: read, marked; none: gone from the inbox), `now` in Unix seconds.
fn found(flags: Option<(bool, bool)>, job: &Job, now: i64) -> Found {
    match flags {
        None => Found::Settled,
        // Read meanwhile; a failure tried again goes on (its flags may have gone, not its move).
        Some((true, _)) if !job.again => Found::Settled,
        Some((_, true)) => match job.claimed_since {
            Some(since) if now - since >= STUCK => Found::Stuck,
            _ => Found::Elsewhere,
        },
        Some(_) => Found::Free,
    }
}

/// The server's name of the folder a plan sends a message to; none for the inbox itself.
async fn target(session: &mut Imap, account: &Account, to: &Destination) -> Result<Option<String>, Failure> {
    let (role, name) = match to {
        Destination::Junk => (Role::Junk, "Junk"),
        Destination::Trash => (Role::Trash, "Trash"),
        // As the Archive button: its archive, else Gmail's All Mail; never one made.
        Destination::Archive => {
            let known = mailbox::folders(&account.id);
            if let Some(folder) = folders::preferred(&known, Role::Archive).or(folders::preferred(&known, Role::All)) {
                return Ok(Some(folder.name.clone()));
            }
            (Role::Archive, "Archive")
        }
        Destination::Folder(name) => {
            return match folder_named(&account.id, name) {
                Some(folder) if folder.role == Role::Inbox => Ok(None),
                Some(folder) => Ok(Some(folder.name)),
                None => Err(Failure::NoFolder(name.clone())),
            };
        }
    };
    // A rule never makes a folder on a server (nor a filter, now one): a missing one is said.
    match mailbox::existing_role_folder(session, account, role).await {
        Ok(Some(folder)) => Ok(Some(folder)),
        Ok(None) => Err(Failure::NoFolder(name.into())),
        Err(e) => Err(Failure::Server(format!("{e:?}"))),
    }
}

/// The folder of `account` a filter names: as you read it ("Banque",
/// "Factures/2026"), else as its server writes it ("INBOX.Banque"), case
/// aside, and the levels' separator, "/" or ".", either way.
pub fn folder_named(account: &str, name: &str) -> Option<Folder> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let all = mailbox::folders(account);
    let levels = |text: &str| text.to_lowercase().replace(['/', '.'], "\u{1f}");
    all.iter()
        .find(|f| f.display.to_lowercase() == wanted || f.name.to_lowercase() == wanted)
        .or_else(|| all.iter().find(|f| levels(&f.display) == levels(&wanted)))
        .cloned()
}

/// The copy here, once the server took a job: gone when it left the inbox
/// (the next fetch brings it into its folder), else its new flags.
fn follow_here(account: &Account, jobs: &[Job], moved: &[(PathBuf, String, Option<ImapOrigin>)]) {
    // The moved ones by folder: into it here at once, under their new UIDs, a folder at a time (`mailbox::follow_all`).
    let mut by_folder: BTreeMap<&str, Vec<mailbox::Following>> = BTreeMap::new();
    for job in jobs {
        let Some(file) = maildir::locate(&job.file) else { continue };
        let mut flags = maildir::flags_of(&file);
        for (wanted, letter) in [(job.plan.read, 'S'), (job.plan.flag, 'F')] {
            if wanted && !flags.contains(letter) {
                flags.push(letter);
            }
        }
        if !job.plan.leaves() {
            let _ = maildir::set_flags(&file, &flags);
            continue;
        }
        match moved.iter().find(|(f, _, _)| *f == job.file) {
            Some((_, folder, place)) => {
                let address = sioul_core::mailfind::address_of_file(&account.id, &file);
                by_folder.entry(folder.as_str()).or_default().push(mailbox::Following { file, place: *place, flags, address });
            }
            // Not moved by this run's command: it goes, as before; the next fetch brings it into its folder.
            None => {
                let _ = crate::files::remove_file(&file);
            }
        }
    }
    for (folder, moving) in by_folder {
        mailbox::follow_all(account, folder, moving);
    }
}

/// Messages whose filtering failed here, tried again at the next fetches
/// (three tries in two days at most), and those another device marked,
/// looked at again until it acts or `STUCK` (`$XDG_STATE_HOME/sioul/filters/waiting.toml`,
/// by account and place on the server; never a word of the message).
#[derive(Debug, Default, Serialize, Deserialize)]
struct Waiting {
    #[serde(default, rename = "message")]
    messages: Vec<Wait>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Wait {
    account: String,
    validity: u32,
    uid: u32,
    tries: u32,
    /// The first failure, or when another device's mark was first found, Unix seconds.
    since: i64,
    /// Marked by another device: looked at again, never tried here while so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    elsewhere: bool,
}

const TRIES: u32 = 3;
const WAITS: i64 = 2 * 86_400;
/// A failure is tried again this long after the last try at least (counted from the first).
const RETRY: i64 = 10 * 60;

impl Wait {
    /// Due for another look: another device's mark, at each fetch; a failure,
    /// ten minutes after its last try at least.
    fn due(&self, now: i64) -> bool {
        self.elsewhere || now - self.since >= i64::from(self.tries) * RETRY
    }
}

impl Waiting {
    fn path() -> PathBuf {
        state_dir().join("filters").join("waiting.toml")
    }

    fn load(path: &Path) -> Waiting {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// The files of `account`'s inbox due for another look at `now`, with
    /// why; and where those no longer here were (gone from the inbox: waiting no more).
    fn files_of(account: &Account, now: i64) -> (Vec<(PathBuf, Wait)>, Vec<(u32, u32)>) {
        let waiting = Waiting::load(&Waiting::path());
        let wanted: Vec<&Wait> = waiting.messages.iter().filter(|w| w.account == account.id).collect();
        if wanted.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let here: Vec<(PathBuf, Wait)> = inbox_files(account)
            .into_iter()
            .filter_map(|file| {
                let origin = maildir::origin_of(&file)?;
                let wait = wanted.iter().find(|w| w.validity == origin.validity && w.uid == origin.uid)?;
                Some((file, (*wait).clone()))
            })
            .collect();
        let gone = wanted.iter().filter(|w| !here.iter().any(|(_, h)| h == **w)).map(|w| (w.validity, w.uid)).collect();
        (here.into_iter().filter(|(_, wait)| wait.due(now)).collect(), gone)
    }

    /// What a run did: its failures wait (one more try each), what another
    /// device marked waits to be looked at again, the rest and `settled` wait
    /// no more; three tries, or two days, and a message waits no more.
    fn note(account: &Account, done: &Done, settled: &[(u32, u32)]) {
        let path = Waiting::path();
        let at = |file: &PathBuf| maildir::origin_of(file).map(|o| (o.validity, o.uid));
        let now = jiff::Timestamp::now().as_second();
        // Never tried again: a keyword its server cannot keep, a renumbered inbox.
        let (never, failed): (Vec<_>, Vec<_>) = done.failed.iter().partition(|(_, why)| matches!(why, Failure::NoKeywords | Failure::Renumbered));
        let failed: BTreeSet<(u32, u32)> = failed.iter().filter_map(|(job, _)| at(&job.file)).collect();
        // Another device's to do: since when it was first found so.
        let elsewhere: BTreeMap<(u32, u32), i64> = done.elsewhere.iter().filter_map(|job| Some((at(&job.file)?, job.claimed_since.unwrap_or(now)))).collect();
        let mut over: BTreeSet<(u32, u32)> = done.acted.iter().map(|j| &j.file).chain(&done.left).chain(never.iter().map(|(job, _)| &job.file)).filter_map(at).collect();
        over.extend(settled.iter().copied());
        if failed.is_empty() && elsewhere.is_empty() && over.is_empty() && !path.present() {
            return;
        }
        // Refused, the tries are not counted this time: the messages are
        // tried again at the next pass, as before.
        let counted: Result<(), sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(&path, || {
            let mut waiting = Waiting::load(&path);
            let mine = |w: &Wait, (validity, uid): (u32, u32)| w.account == account.id && w.validity == validity && w.uid == uid;
            for &origin in &failed {
                match waiting.messages.iter_mut().find(|w| mine(w, origin)) {
                    // Another device's until now: this device's own tries from here on.
                    Some(wait) if wait.elsewhere => {
                        wait.elsewhere = false;
                        wait.tries = 1;
                        wait.since = now;
                    }
                    Some(wait) => wait.tries += 1,
                    None => waiting.messages.push(Wait { account: account.id.clone(), validity: origin.0, uid: origin.1, tries: 1, since: now, elsewhere: false }),
                }
            }
            for (&origin, &since) in &elsewhere {
                match waiting.messages.iter_mut().find(|w| mine(w, origin)) {
                    Some(wait) if wait.elsewhere => {}
                    // A failure here, another device's to do now: looked at again, not tried.
                    Some(wait) => {
                        wait.elsewhere = true;
                        wait.since = since;
                    }
                    None => waiting.messages.push(Wait { account: account.id.clone(), validity: origin.0, uid: origin.1, tries: 0, since, elsewhere: true }),
                }
            }
            waiting.messages.retain(|w| !(w.account == account.id && over.contains(&(w.validity, w.uid))) && (w.elsewhere || w.tries < TRIES) && now - w.since < WAITS);
            let text = toml::to_string(&waiting).unwrap_or_default();
            if let Some(parent) = path.parent() {
                let _ = crate::files::create_dir_all(parent);
            }
            let _ = crate::files::write(&path, text);
            Ok(())
        });
        if let Err(refused) = counted {
            eprintln!("filters: {refused}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::rules::{Act, Condition, Field, Filter, Test};

    #[test]
    fn a_filter_names_a_folder_as_you_read_it() {
        crate::dav::stand_in::home();
        let account = format!("filters-folders-{}", std::process::id());
        let path = sioul_core::folders::saved_path(&account);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let listed = [sioul_core::folders::folder("INBOX", Some("."), None), sioul_core::folders::folder("INBOX.Banque", Some("."), None), sioul_core::folders::folder("INBOX.Factures.2026", Some("."), None)];
        mailbox::save(&account, &listed).unwrap();
        assert_eq!(folder_named(&account, "banque").map(|f| f.name), Some("INBOX.Banque".into()));
        assert_eq!(folder_named(&account, "INBOX.Banque").map(|f| f.name), Some("INBOX.Banque".into()));
        assert_eq!(folder_named(&account, "Factures/2026").map(|f| f.name), Some("INBOX.Factures.2026".into()));
        assert_eq!(folder_named(&account, "inbox").map(|f| f.role), Some(Role::Inbox));
        assert_eq!(folder_named(&account, "Impôts"), None);
        let _ = std::fs::remove_file(path);
    }

    /// What a job leaves here: flags on the file; a move, the file in its
    /// folder under the UID the server gave it there (the unified mailbox's
    /// part 3), else gone until the next fetch brings it.
    #[test]
    fn what_a_job_leaves_here() {
        crate::dav::stand_in::home();
        let id = format!("filters-here-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let mut account = Account::imap(&id, "me@example.org", "imap.example.org", 993, sioul_core::config::Security::Tls, None);
        account.maildir = Some(root.display().to_string());
        mailbox::save(&id, &[folders::folder("INBOX", Some("/"), Some(Role::Inbox)), folders::folder("Banque", Some("/"), None)]).unwrap();
        let raw = b"From: a@bank.example\r\nSubject: x\r\n\r\nx\r\n".to_vec();
        let stored = |uid| maildir::store(&root, &maildir::Fetched { origin: ImapOrigin { validity: 7, uid }, flags: String::new(), received: None, raw: &raw }).unwrap();
        let (kept, moved, placed) = (stored(1), stored(2), stored(3));
        follow_here(&account, &[Job { file: kept.clone(), plan: Plan { read: true, flag: true, by: vec![0], ..Plan::default() }, again: false, claimed_since: None }], &[]);
        let kept = maildir::locate(&kept).unwrap();
        assert!(maildir::flags_of(&kept).contains('S') && maildir::flags_of(&kept).contains('F'));
        let banque = Plan { to: Some(Destination::Folder("Banque".into())), read: true, by: vec![0], ..Plan::default() };
        follow_here(&account, &[Job { file: moved.clone(), plan: banque.clone(), again: false, claimed_since: None }], &[(moved.clone(), "Banque".into(), None)]);
        assert!(maildir::locate(&moved).is_none(), "moved, the server not saying where: the next fetch brings it into its folder");
        let place = ImapOrigin { validity: 9, uid: 30 };
        follow_here(&account, &[Job { file: placed.clone(), plan: banque, again: false, claimed_since: None }], &[(placed.clone(), "Banque".into(), Some(place))]);
        let there = maildir::holding(&root.join(".Banque"), place).expect("in its folder at once");
        assert!(maildir::locate(&placed).is_none() && maildir::flags_of(&there) == "S", "{there:?}");
        let _ = std::fs::remove_dir_all(&root);
        // A filter that matches nothing makes no job; the jobs say what each would do.
        let filter = Filter { conditions: vec![Condition::new(Field::From, Test::Contains, "@bank.example")], actions: vec![Act::Read], ..Filter::default() };
        assert!(filter.runs_on("home"));
    }

    #[test]
    fn what_is_told_and_what_waits() {
        let job = |name: &str, again: bool, claimed_since: Option<i64>| Job { file: PathBuf::from(name), plan: Plan { read: true, by: vec![0], ..Plan::default() }, again, claimed_since };
        let now = 1_800_000_000;
        // Gone or read: someone dealt with it. Another device's mark: its to do, ten minutes long. Unmarked and unread: ours.
        assert_eq!(found(None, &job("a", false, None), now), Found::Settled);
        assert_eq!(found(Some((true, false)), &job("a", false, None), now), Found::Settled);
        assert_eq!(found(Some((true, false)), &job("a", true, None), now), Found::Free, "a failure tried again goes on: its move may be missing still");
        assert_eq!(found(Some((false, true)), &job("a", false, None), now), Found::Elsewhere);
        assert_eq!(found(Some((false, true)), &job("a", false, Some(now - 60)), now), Found::Elsewhere);
        assert_eq!(found(Some((false, true)), &job("a", false, Some(now - STUCK)), now), Found::Stuck, "that device stopped half-way: taken over here");
        assert_eq!(found(Some((true, true)), &job("a", false, Some(now - STUCK)), now), Found::Settled, "read meanwhile: nothing to tell");
        assert_eq!(found(Some((false, false)), &job("a", false, Some(now - 60)), now), Found::Free, "the other device's mark gone, the message still there and unread: ours to do");
        // Looked at again: another device's mark at each fetch; a failure ten minutes after its last try.
        let wait = |tries: u32, since: i64, elsewhere: bool| Wait { account: "home".into(), validity: 7, uid: 1, tries, since, elsewhere };
        assert!(wait(0, now, true).due(now));
        assert!(!wait(1, now - 60, false).due(now) && wait(1, now - RETRY, false).due(now));
        assert!(!wait(2, now - RETRY, false).due(now) && wait(2, now - 2 * RETRY, false).due(now));
        // Told as new mail: whatever a filter could not act on here; not what it did, what someone dealt with, nor what another device holds.
        let done = Done {
            acted: vec![job("moved", false, None)],
            left: vec![PathBuf::from("read")],
            elsewhere: vec![job("held", false, Some(now))],
            failed: vec![(job("no-folder", false, None), Failure::NoFolder("Banque".into())), (job("renumbered", false, None), Failure::Renumbered)],
            unmarked: false,
            moved: Vec::new(),
            ..Done::default()
        };
        assert_eq!(done.to_tell(), ["no-folder", "renumbered"].map(PathBuf::from).to_vec());
        assert!(Done::default().to_tell().is_empty());
        // Said: the first failure, with how many failed so.
        let tr = sioul_core::i18n::Translator::new("en");
        let said = done.said(&tr, "noa@example.org").unwrap();
        assert!(said.starts_with("One message of noa@example.org could not be moved") && said.contains("“Banque”"), "{said}");
        let renumbered = Done { failed: done.failed[1..].to_vec(), ..Done::default() };
        assert!(renumbered.said(&tr, "noa@example.org").unwrap().contains("renumbered"));
        assert!(Done::default().said(&tr, "x").is_none());
    }

    /// Against GreenMail (docs/building.md), with invented mail only:
    /// `SIOUL_TEST_INSECURE_TLS=1 cargo test -p sioul-sync --features
    /// insecure-test-tls -- --ignored greenmail_filters`. Two devices filter
    /// the same arrivals: one acts, the other leaves them; a code is never
    /// touched; a folder missing fails, unmarks, and the next fetch tries
    /// again; the run you ask for takes read mail too.
    #[cfg(feature = "insecure-test-tls")]
    #[test]
    #[ignore]
    fn greenmail_filters_act_once_and_try_again() {
        use sioul_core::config::Security;
        let home = crate::dav::stand_in::home();
        assert!(std::env::var_os("SIOUL_TEST_INSECURE_TLS").is_some(), "GreenMail tests need SIOUL_TEST_INSECURE_TLS=1 and the container sioul-greenmail (docs/building.md)");
        let login = format!("filters-{}-{}@example.org", std::process::id(), jiff::Timestamp::now().as_second());
        let mut account = Account::imap("filters-tester", &login, "localhost", 3993, Security::Tls, None);
        account.maildir = Some(home.join(format!("mail-filters-{}", std::process::id())).display().to_string());
        let server = Server::of(&account).unwrap();
        // Dated now: a code is a code while it is valid.
        let date = jiff::Zoned::now().strftime("%a, %d %b %Y %H:%M:%S %z").to_string();
        let message = |from: &str, subject: &str, extra: &str, body: &str| format!("From: {from}\r\nTo: {login}\r\nSubject: {subject}\r\nDate: {date}\r\nMessage-ID: <{}.{}@example.org>\r\n{extra}MIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{body}\r\n", subject.replace(' ', "."), std::process::id()).into_bytes();
        let on_server = |what: &'static str, folder: &'static str| {
            crate::fetch::block_on(async {
                let mut session = imap::open(&server, "x").await?;
                imap::within(COMMAND, session.select(folder)).await?.map_err(imap::server)?;
                let mut found: Vec<(String, Vec<String>)> = Vec::new();
                {
                    let mut fetches = asked::fetch(&mut session, "1:*", "(UID FLAGS BODY.PEEK[HEADER])");
                    while let Some(fetch) = fetches.next().await? {
                        let header = String::from_utf8_lossy(fetch.header.as_deref().unwrap_or_default()).to_string();
                        let subject = header.lines().find_map(|l| l.strip_prefix("Subject:")).unwrap_or("").trim().to_string();
                        found.push((subject, fetch.flags().map(|f| format!("{f:?}")).collect()));
                    }
                }
                let _ = session.logout().await;
                let _ = what;
                Ok(found)
            })
            .unwrap()
        };
        // A first fetch of an empty inbox: the next ones bring arrivals.
        crate::fetch::block_on(async {
            let mut session = imap::open(&server, "x").await?;
            let _ = imap::within(COMMAND, session.create("Banque")).await?;
            let _ = imap::within(COMMAND, session.create("Archive")).await?;
            let listed = mailbox::list(&mut session).await?;
            mailbox::save(&account.id, &listed)?;
            let _ = session.logout().await;
            Ok(())
        })
        .unwrap();
        assert!(crate::fetch::inbox(&account, "x").unwrap().first);
        let arrivals = [
            message("Banque Exemple <alertes@bank.example>", "Votre relevé", "", "Votre relevé d’octobre est prêt."),
            message("Type & Pixels <news@shop.example>", "La lettre", "List-Id: <lettre.shop.example>\r\n", "Les nouvelles."),
            message("Paul <paul@example.org>", "Déjeuner", "", "Midi ?"),
            message("Banque Exemple <no-reply@bank.example>", "Your sign-in code", "", "Your Bank Example code: 482913. It expires in 10 minutes."),
            message("Boutique Exemple <commandes@shop.example>", "Votre facture", "", "Votre facture est jointe."),
        ];
        crate::fetch::block_on(async {
            let mut session = imap::open(&server, "x").await?;
            for raw in &arrivals {
                imap::within(COMMAND, session.append("INBOX", None, None, raw)).await?.map_err(imap::server)?;
            }
            // Another device marked the newsletter first.
            imap::within(COMMAND, session.select("INBOX")).await?.map_err(imap::server)?;
            mailbox::store(&mut session, "2", &format!("+FLAGS.SILENT ({})", rules::FILTERED)).await?;
            let _ = session.logout().await;
            Ok(())
        })
        .unwrap();
        let report = crate::fetch::inbox(&account, "x").unwrap();
        assert!(!report.first && report.new.len() == 5, "{report:?}");
        let filter = |field, value: &str, actions: Vec<Act>| Filter { conditions: vec![Condition::new(field, Test::Contains, value)], actions, ..Filter::default() };
        let mut config = Config::default();
        config.accounts = vec![account.clone()];
        config.mail.filters = vec![
            filter(Field::From, "@bank.example", vec![Act::Move { folder: "banque".into() }, Act::Read]),
            Filter { conditions: vec![Condition::new(Field::List, Test::Exists, "")], actions: vec![Act::Flag], ..Filter::default() },
            filter(Field::Subject, "déjeuner", vec![Act::Move { folder: "Nowhere".into() }]),
            // Into the server's archive, there already: a filter never makes a folder.
            filter(Field::Subject, "facture", vec![Act::Archive]),
        ];
        let done = after_fetch(&config, &account, "x", &report.new, false, &Sharing::Alone);
        let subjects = |files: &[PathBuf]| files.iter().filter_map(|f| maildir::read_one(f)).map(|c| c.subject).collect::<Vec<_>>();
        let mut by: Vec<Vec<usize>> = done.acted.iter().map(|j| j.plan.by.clone()).collect();
        by.sort();
        assert_eq!(by, vec![vec![0], vec![3]], "{done:?}");
        let held: Vec<PathBuf> = done.elsewhere.iter().map(|j| j.file.clone()).collect();
        assert_eq!(subjects(&held), vec!["La lettre".to_string()], "marked by another device: its to do, not told here");
        assert!(done.left.is_empty(), "{done:?}");
        assert_eq!(done.failed.len(), 1, "{done:?}");
        assert_eq!(done.failed[0].1, Failure::NoFolder("Nowhere".into()));
        // Told as new mail: what a filter could not act on, Paul's; not what was done, nor what another device holds.
        assert_eq!(subjects(&done.to_tell()), vec!["Déjeuner".to_string()]);
        assert!(!done.unmarked, "GreenMail keeps keywords");
        // On the server: the statement in Banque, read and marked; the code, the newsletter, Paul's in the inbox, Paul's unmarked again.
        let inbox = on_server("inbox", "INBOX");
        let banque = on_server("banque", "Banque");
        assert_eq!(banque.len(), 1, "{banque:?}");
        assert_eq!(on_server("archive", "Archive").len(), 1, "the invoice archived");
        assert!(banque[0].0.contains("relev") && banque[0].1.iter().any(|f| f.contains("Seen")) && banque[0].1.iter().any(|f| f.contains(rules::FILTERED)), "{banque:?}");
        assert_eq!(inbox.len(), 3, "{inbox:?}");
        let paul = inbox.iter().find(|(s, _)| s.contains("jeuner")).unwrap();
        assert!(!paul.1.iter().any(|f| f.contains(rules::FILTERED)), "a failed act unmarks: {paul:?}");
        let code = inbox.iter().find(|(s, _)| s.contains("code")).unwrap();
        assert!(code.1.is_empty() || !code.1.iter().any(|f| f.contains("Seen")), "a code is never filtered: {code:?}");
        // The copy here followed: gone from the inbox, into its folder at once,
        // under the UID that folder gave it (the unified mailbox's part 3).
        assert_eq!(inbox_files(&account).len(), 3);
        let here_in = |name: &str| {
            let folder = mailbox::folders(&account.id).into_iter().find(|f| f.name == name).unwrap();
            ["cur", "new"].iter().flat_map(|sub| std::fs::read_dir(account.maildir_path().join(&folder.local).join(sub)).into_iter().flatten()).filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>()
        };
        let statement = here_in("Banque");
        assert_eq!(statement.len(), 1, "{statement:?}");
        assert_eq!(maildir::origin_of(&statement[0]).map(|o| o.uid), Some(1), "the UID Banque gave it: {statement:?}");
        assert!(maildir::flags_of(&statement[0]).contains('S'), "read, as the filter made it");
        assert_eq!(here_in("Archive").len(), 1, "the invoice in the archive");
        // A second device with the same arrivals: the statement and the invoice are gone; nothing to do.
        let again = run(&account, "x", &done.acted, true).unwrap();
        assert!(again.acted.is_empty() && again.left.len() == 2, "{again:?}");
        // The folder made: the next fetch tries Paul's message again, from the waiting list.
        crate::fetch::block_on(async {
            let mut session = imap::open(&server, "x").await?;
            let _ = imap::within(COMMAND, session.create("Nowhere")).await?;
            let listed = mailbox::list(&mut session).await?;
            mailbox::save(&account.id, &listed)?;
            let _ = session.logout().await;
            Ok(())
        })
        .unwrap();
        // Paul's is tried again ten minutes on; the newsletter is looked at again at each fetch.
        assert!(due(&config, &account, || false), "the newsletter to look at again: the next fetch runs the filters, new mail or not");
        let path = Waiting::path();
        let mut aged = Waiting::load(&path);
        for wait in aged.messages.iter_mut().filter(|w| !w.elsewhere) {
            wait.since -= RETRY;
        }
        std::fs::write(&path, toml::to_string(&aged).unwrap()).unwrap();
        let retried = after_fetch(&config, &account, "x", &[], false, &Sharing::Alone);
        assert_eq!(retried.acted.len(), 1, "{retried:?}");
        assert_eq!(on_server("nowhere", "Nowhere").len(), 1);
        assert!(retried.to_tell().is_empty() && retried.elsewhere.len() == 1, "the newsletter is still the other device's: {retried:?}");
        let (waits, gone) = Waiting::files_of(&account, jiff::Timestamp::now().as_second());
        assert_eq!((waits.iter().map(|(_, w)| w.elsewhere).collect::<Vec<_>>(), gone.len()), (vec![true], 0), "Paul's done; the newsletter looked at again");
        // That device stopped half-way: its mark stays ten minutes, the message
        // neither read nor gone. Taken over here: its mark off, marked again,
        // filtered (flagged), not told, and waiting no more.
        let mut aged = Waiting::load(&path);
        for wait in &mut aged.messages {
            wait.since -= STUCK;
        }
        std::fs::write(&path, toml::to_string(&aged).unwrap()).unwrap();
        let stuck = after_fetch(&config, &account, "x", &[], false, &Sharing::Alone);
        assert!(stuck.failed.is_empty() && stuck.elsewhere.is_empty() && stuck.to_tell().is_empty(), "{stuck:?}");
        assert_eq!(stuck.acted.iter().map(|j| j.plan.by.clone()).collect::<Vec<_>>(), vec![vec![1]], "{stuck:?}");
        let inbox = on_server("inbox", "INBOX");
        assert!(inbox.iter().any(|(s, f)| s.contains("lettre") && f.iter().any(|f| f.contains("Flagged")) && f.iter().any(|f| f.contains(rules::FILTERED))), "{inbox:?}");
        assert!(Waiting::files_of(&account, i64::MAX / 2).0.is_empty() && !due(&config, &account, || false));
        // The run you ask for: read mail too, unmarked; the newsletter, read on the server, flagged again.
        crate::fetch::block_on(async {
            let mut session = imap::open(&server, "x").await?;
            imap::within(COMMAND, session.select("INBOX")).await?.map_err(imap::server)?;
            mailbox::store(&mut session, "1:*", "+FLAGS.SILENT (\\Seen)").await?;
            let _ = session.logout().await;
            Ok(())
        })
        .unwrap();
        let _ = crate::fetch::inbox(&account, "x").unwrap();
        let all = jobs(&config, &account, &inbox_files(&account));
        assert_eq!(all.len(), 1, "the newsletter alone: the code stays protected while valid: {all:?}");
        let asked = run(&account, "x", &all, false).unwrap();
        assert_eq!(asked.acted.len(), 1, "{asked:?}");
        let inbox = on_server("inbox", "INBOX");
        assert!(inbox.iter().any(|(s, f)| s.contains("lettre") && f.iter().any(|f| f.contains("Flagged"))), "{inbox:?}");
    }

    /// The sending side of the rules' acts: a reply goes only for a job the
    /// rules acted on, from the account's address; sent, or sent but not
    /// filed in Sent, it is written down as sent; failed, it is counted
    /// with its reason and written down as failed; the other acts are
    /// written down whatever the reply did.
    #[test]
    fn a_reply_is_sent_once_and_written_down_as_it_went() {
        use sioul_core::rules::Reply;
        use sioul_core::wiring::fetch::REPLY;
        let account = Account::imap("home", "you@you.example.org", "imap.you.example.org", 993, sioul_core::config::Security::Tls, None);
        let reply = Reply { rule: "away".into(), to: "friend@friend.example".into(), sender_key: "k".into(), subject: "Auto: Re: Dinner".into(), text: "Away.".into(), in_reply_to: Some("<m1@friend.example>".into()), references: Vec::new() };
        let job = |name: &str, rules: &[(&str, &str)], reply: Option<Reply>| Job {
            file: PathBuf::from(name),
            plan: Plan { flag: true, rules: rules.iter().map(|(r, a)| (r.to_string(), a.to_string())).collect(), object: format!("mid:{name}#arrives-home"), reply, ..Plan::default() },
            again: false,
            claimed_since: None,
        };
        let acted = vec![job("a", &[("away", "auto-reply"), ("mark", "flag")], Some(reply.clone())), job("b", &[], None), job("c", &[("mark", "flag")], None)];
        let at = jiff::Timestamp::from_second(1_800_000_000).unwrap();
        // Sent.
        let mut sent = Vec::new();
        let (done, lines, _) = replies_and_acts(
            &account,
            Done { acted: acted.clone(), ..Done::default() },
            at,
            false,
            |o| {
                sent.push(o.recipients.clone());
                Ok(())
            },
            |_| Mark::Won,
        );
        assert_eq!(sent, [vec!["friend@friend.example".to_string()]], "one reply, for the job that asked it");
        assert_eq!((done.replies, done.replies_failed), (1, 0));
        assert_eq!(lines.len(), 3, "a job no rule took writes nothing");
        assert!(lines.iter().find(|l| l.act == REPLY).is_some_and(|l| l.wrote && l.refused.is_empty()));
        // Sent, its copy not filed in Sent: sent all the same, never sent again.
        let (done, lines, _) = replies_and_acts(&account, Done { acted: acted.clone(), ..Done::default() }, at, false, |_| Err(SyncError::NotFiled("x".into())), |_| Mark::Won);
        assert_eq!((done.replies, done.replies_failed), (1, 0));
        assert!(lines.iter().find(|l| l.act == REPLY).is_some_and(|l| l.wrote));
        // Refused by the sending server: counted, its reason kept, written down as failed.
        let (done, lines, _) = replies_and_acts(&account, Done { acted: acted.clone(), ..Done::default() }, at, false, |_| Err(SyncError::Refused("limit".into())), |_| Mark::Won);
        assert_eq!((done.replies, done.replies_failed), (0, 1));
        assert_eq!(done.reply_error, Some(SyncError::Refused("limit".into())));
        let failed = lines.iter().find(|l| l.act == REPLY).unwrap();
        assert!(!failed.wrote && failed.refused.is_empty());
        assert_eq!(lines.iter().filter(|l| l.wrote).count(), 2, "the flags written down all the same");
        // An account without an address sends nothing, and says so.
        let mut nameless = account.clone();
        nameless.address = None;
        let (done, _, _) = replies_and_acts(&nameless, Done { acted: acted.clone(), ..Done::default() }, at, false, |_| panic!("nothing sent"), |_| panic!("a reply that cannot be written leaves no mark"));
        assert_eq!(done.reply_error, Some(SyncError::BadAddress));
        // Its message marked on the server before it goes (`replymark`), as the server keeps it: its Message-ID looked for.
        let mut asked = Vec::new();
        let mut sent = 0;
        let (done, _, _) = replies_and_acts(
            &account,
            Done { acted: acted.clone(), ..Done::default() },
            at,
            false,
            |_| {
                sent += 1;
                Ok(())
            },
            |marking: &Marking| {
                asked.push(marking.clone());
                Mark::Missing
            },
        );
        assert_eq!((sent, done.replies), (1, 1), "not found on the server: it goes on the logbook's word");
        assert_eq!(asked, [Marking { place: None, message_id: Some("<m1@friend.example>".into()) }], "the message, once");
        // Marked already: another device answered it. Nothing goes, nothing failed; this sender counts as answered here.
        let (done, lines, _) = replies_and_acts(&account, Done { acted: acted.clone(), ..Done::default() }, at, false, |_| panic!("never twice"), |_| Mark::Taken);
        assert_eq!((done.replies, done.replies_failed), (0, 0));
        let answered = lines.iter().find(|l| l.act == REPLY).unwrap();
        assert!(answered.wrote && answered.owed == acts::ELSEWHERE, "{answered:?}");
        let record = acts::Acts::of(lines.clone());
        assert!(record.lately("away", 5).is_empty(), "the device that sent it says it in the history");
        assert_eq!(lines.iter().filter(|l| l.wrote).count(), 3, "the flags written down all the same");
        // The server not reached: nothing goes, said as a failure (lost, never sent twice).
        let (done, lines, _) = replies_and_acts(&account, Done { acted, ..Done::default() }, at, false, |_| panic!("not without its mark"), |_| Mark::Failed(SyncError::Network("no answer within 60 s".into())));
        assert_eq!((done.replies, done.replies_failed), (0, 1));
        assert_eq!(done.reply_error, Some(SyncError::Network("no answer within 60 s".into())));
        assert!(lines.iter().find(|l| l.act == REPLY).is_some_and(|l| !l.wrote));
    }

    /// Two messages of one sender while an away rule is on, fetched two
    /// minutes apart by the desk (its sync app sends its page within a
    /// minute, it pulls each minute, its watcher reports every five minutes,
    /// IDLE's renewal, or every fifteen at a slower pace, and passes when
    /// `due` says so) and the phone (it pulls, passes and sends at its
    /// quarter-hour step). Each owes a reply and sends none at the fetch; its
    /// line says owed, which an older device reads as a reply sent. The desk
    /// claims first; the phone sees the claim and acknowledges it; the desk
    /// sends once it answered a quarter of an hour, and the phone gives its
    /// reply up. One reply in all, said once in the rule's history.
    #[test]
    fn one_automatic_reply_across_two_devices() {
        for desk_every in [5, 15] {
            one_reply_across_two_devices(desk_every);
        }
    }

    fn one_reply_across_two_devices(desk_every: i64) {
        use sioul_core::wiring::fetch::REPLY;
        let base = std::env::temp_dir().join(format!("sioul-filters-claims-{desk_every}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let t0 = 1_800_000_000;
        let mut record: Vec<sioul_core::wiring::acts::Act> = Vec::new();
        let mut sent = 0;
        for m in 0..60_i64 {
            let at = jiff::Timestamp::from_second(t0 + m * 60).unwrap();
            walk.carry(DESK, SERVER);
            walk.carry(SERVER_PHONE, DESK);
            for (id, fetched, every, offset) in [(DESK, 0, desk_every, 0), (PHONE, 2, 15, 2)] {
                if m == fetched {
                    let (done, lines, owed) = replies_and_acts(&account, Done { acted: vec![walk.job(fetched as usize)], ..Done::default() }, at, true, |_| panic!("nothing sent at the fetch"), |_| Mark::Won);
                    assert_eq!(done.replies, 0);
                    let reply = lines.iter().find(|l| l.act == REPLY).unwrap();
                    assert!(reply.wrote && reply.owed == acts::OWED, "{lines:?}");
                    assert!(serde_json::to_string(reply).unwrap().contains(r#""wrote":true"#), "an older Sioul reads it as sent");
                    record.extend(lines.into_iter().map(|l| sioul_core::wiring::acts::Act { device: id.into(), ..l }));
                    Owed::add(&walk.owed(id), owed.clone());
                    Owed::add(&walk.owed(id), owed);
                    assert_eq!(Owed::load(&walk.owed(id)).replies.len(), 1, "one per sender");
                }
                if m < offset || (m - offset) % every != 0 {
                    continue;
                }
                // The desk at its watcher's report, new mail or not: its pass when `due` says so.
                if id == DESK && !walk.due(id, &account, at.as_second()) {
                    continue;
                }
                if id == PHONE {
                    walk.carry(SERVER, PHONE);
                }
                let acts = acts::Acts::of(record.clone());
                let mut done = Done::default();
                let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                    sent += 1;
                    Ok(())
                };
                let lines = settle_owed(&walk.owed(id), &account, &walk.here(&acts), &walk.sharing(id, every), at, &mut done, &mut send, &mut |_: &Marking| Mark::Won);
                record.extend(lines.into_iter().map(|l| sioul_core::wiring::acts::Act { device: id.into(), ..l }));
                if id == PHONE {
                    walk.carry(PHONE, SERVER_PHONE);
                }
            }
        }
        assert_eq!(sent, 1, "one reply across both devices, the desk every {desk_every} minutes");
        let acts = acts::Acts::of(record);
        assert_eq!(acts.lately("away", 10).len(), 1, "said once in the rule's history: {:?}", acts.all);
        assert_eq!(acts.lately("away", 10)[0].0.device, DESK);
        assert!([DESK, PHONE].iter().all(|id| Owed::load(&walk.owed(id)).replies.is_empty()), "nothing owed any more");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The phone owes a reply, claims its sender and goes for good before
    /// the desk acknowledged it: the desk, its away rule on but nothing owed
    /// itself, takes the reply over from the sealed logbook once the phone's
    /// claim lapsed, and sends it, once. Then what is never sent is said:
    /// owed past a day, or its account gone; a rule turned off gives its
    /// reply up quietly; a sender another device answered (a device asleep
    /// through it, its logbook gone) is never answered again; with the key
    /// not read it waits; with sharing off it goes at once.
    #[test]
    fn an_owed_reply_is_taken_over_or_said_lost() {
        let base = std::env::temp_dir().join(format!("sioul-filters-takeover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let t0 = 1_800_000_000;
        let none = acts::Acts::default();
        let at = |m: i64| jiff::Timestamp::from_second(t0 + m * 60).unwrap();
        let owed = |n: usize, since: i64| OwedReply::of("home", &format!("mid:m{n}@friend.example#arrives-home"), &walk.reply(n), None, since);
        // The phone at its step: owed, claimed; then gone.
        Owed::add(&walk.owed(PHONE), vec![owed(0, t0)]);
        let mut sent = 0;
        let mut desk_lines = Vec::new();
        {
            let mut done = Done::default();
            let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> { panic!("not before the desk answered") };
            settle_owed(&walk.owed(PHONE), &account, &walk.here(&none), &walk.sharing(PHONE, 15), at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
        }
        walk.carry(PHONE, SERVER_PHONE);
        for m in 1..120_i64 {
            walk.carry(SERVER_PHONE, DESK);
            // The desk owes nothing and gets no mail: its watcher's report every five minutes, its pass as `due` says.
            if m % 5 != 0 || !walk.due(DESK, &account, t0 + m * 60) {
                continue;
            }
            let mut done = Done::default();
            let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                sent += 1;
                Ok(())
            };
            desk_lines.extend(settle_owed(&walk.owed(DESK), &account, &walk.here(&none), &walk.sharing(DESK, 5), at(m), &mut done, &mut send, &mut |_: &Marking| Mark::Won));
            if sent > 0 {
                assert!(m * 60 >= crate::claims::lapse(15 * 60), "never before the phone's claim lapsed (minute {m})");
                break;
            }
        }
        assert_eq!(sent, 1, "the desk took the reply over");
        assert!(desk_lines.iter().any(|l| l.act == sioul_core::wiring::fetch::REPLY && l.wrote && l.owed.is_empty()), "its own line, a reply sent: {desk_lines:?}");
        // Said lost: owed past a day; its account gone. Quietly given up: its rule off.
        let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> { panic!("nothing sent") };
        for (case, reply, served, rules) in [("old", owed(1, t0 - OWED_FOR - 1), vec!["home"], vec![("away", 7)]), ("gone", owed(2, t0), vec![], vec![("away", 7)]), ("off", owed(3, t0), vec!["home"], vec![])] {
            let path = base.join(case).join("replies.toml");
            Owed::add(&path, vec![reply]);
            let served: BTreeSet<String> = served.into_iter().map(String::from).collect();
            let rules: BTreeMap<String, i64> = rules.into_iter().map(|(r, d)| (r.to_string(), d)).collect();
            let mut done = Done::default();
            let lines = settle_owed(&path, &account, &OwedHere { served: &served, rules: &rules, acts: &none }, &Sharing::Alone, at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
            let how = if case == "off" { acts::ELSEWHERE } else { acts::GIVEN_UP };
            assert_eq!(done.replies_lost, usize::from(case != "off"), "{case}");
            assert!(lines.len() == 1 && lines[0].owed == how && lines[0].act.is_empty(), "{case}: {lines:?}");
            assert!(!path.exists(), "{case}");
        }
        // A sender the desk answered while the laptop slept, its "done" no longer in the logbook.
        let answered = acts::Acts::of(vec![sioul_core::wiring::acts::Act { at: (t0 - 3600) * 1000, rule: "away".into(), object: "mid:m0@friend.example#arrives-home".into(), act: "reply".into(), result: walk.reply(4).sender_key, wrote: true, depth: 1, device: DESK.into(), ..Default::default() }]);
        let laptop = base.join("laptop").join("replies.toml");
        Owed::add(&laptop, vec![owed(4, t0 - 60)]);
        let mut done = Done::default();
        let lines = settle_owed(&laptop, &account, &walk.here(&answered), &walk.sharing("laptop", 5), at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
        assert!(lines.len() == 1 && lines[0].owed == acts::ELSEWHERE && done.replies_lost == 0 && !laptop.exists(), "{lines:?}");
        // Asleep past a day, that sender answered meanwhile: nothing was lost, nothing is said.
        Owed::add(&laptop, vec![owed(4, t0 - OWED_FOR - 3600)]);
        let mut done = Done::default();
        let lines = settle_owed(&laptop, &account, &walk.here(&answered), &walk.sharing("laptop", 5), at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
        assert!(lines.len() == 1 && lines[0].owed == acts::ELSEWHERE && done.replies_lost == 0, "{lines:?}");
        // The key not read: it waits. Sharing off: it goes at once.
        let waits = base.join("waits").join("replies.toml");
        Owed::add(&waits, vec![owed(5, t0)]);
        assert!(settle_owed(&waits, &account, &walk.here(&none), &Sharing::Unread, at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won).is_empty());
        assert!(waits.exists());
        let mut sent = 0;
        let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
            sent += 1;
            Ok(())
        };
        let lines = settle_owed(&waits, &account, &walk.here(&none), &Sharing::Alone, at(0), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
        assert_eq!(sent, 1);
        assert!(lines.len() == 1 && lines[0].owed == acts::SENT, "{lines:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A rule that answers once a day: its reply the next day goes, though
    /// the logbook still says "done" for that sender (a "done" counts only
    /// within the rule's day before the message), once, and nothing is lost.
    #[test]
    fn a_one_day_rule_answers_again_the_next_day() {
        use sioul_core::wiring::fetch::REPLY;
        let base = std::env::temp_dir().join(format!("sioul-filters-one-day-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let rules = BTreeMap::from([("away".to_string(), 1_i64)]);
        let t0 = 1_800_000_000;
        let mut record: Vec<sioul_core::wiring::acts::Act> = Vec::new();
        let mut sent = Vec::new();
        for (n, day) in [(0, t0), (1, t0 + 86_400 + 20 * 60)] {
            let reply = OwedReply::of("home", &format!("mid:m{n}@friend.example#arrives-home"), &walk.reply(n), None, day);
            // Its line at the fetch, as owed (`replies_and_acts`).
            record.push(sioul_core::wiring::acts::Act { at: day * 1000, rule: "away".into(), object: reply.object.clone(), act: REPLY.into(), result: reply.sender_key.clone(), wrote: true, depth: 1, owed: acts::OWED.into(), device: DESK.into(), ..Default::default() });
            Owed::add(&walk.owed(DESK), vec![reply]);
            for m in (0..60).step_by(5) {
                let now = day + m * 60;
                let acts = acts::Acts::of(record.clone());
                let mut done = Done::default();
                let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                    sent.push((n, m));
                    Ok(())
                };
                let lines = settle_owed(&walk.owed(DESK), &account, &OwedHere { served: &walk.served, rules: &rules, acts: &acts }, &walk.sharing(DESK, 5), jiff::Timestamp::from_second(now).unwrap(), &mut done, &mut send, &mut |_: &Marking| Mark::Won);
                assert_eq!(done.replies_lost, 0);
                assert!(lines.iter().all(|l| l.owed == acts::SENT), "day {n}, minute {m}: {lines:?}");
                record.extend(lines.into_iter().map(|l| sioul_core::wiring::acts::Act { device: DESK.into(), ..l }));
            }
        }
        assert_eq!(sent.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [0, 1], "one reply each day: {sent:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A pass is due at the watcher's report with no new mail while this
    /// device speaks in the logbook of claims (sharing set up, an automatic
    /// reply rule on) and its key is read; the key is not asked for
    /// otherwise; a reply owed here makes it due whatever the sharing.
    #[test]
    fn a_pass_is_due_while_this_device_speaks_in_the_logbook() {
        let base = std::env::temp_dir().join(format!("sioul-filters-due-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let (waiting, owed) = (base.join("waiting.toml"), base.join("replies.toml"));
        let now = 1_800_000_000;
        assert!(!due_in(&waiting, &owed, &account, false, || panic!("the key is not asked for"), now));
        assert!(!due_in(&waiting, &owed, &account, true, || false, now), "its key not read: it has nothing to say");
        assert!(due_in(&waiting, &owed, &account, true, || true, now), "no mail, nothing owed: its word all the same");
        Owed::add(&owed, vec![OwedReply::of("home", "mid:m0@friend.example#arrives-home", &walk.reply(0), None, now)]);
        assert!(due_in(&waiting, &owed, &account, false, || false, now), "a reply owed here");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// N5 of the filter claims' review (TODO of 12 December 2026, item 4):
    /// the phone owes a reply, claims its sender, hears the desk's
    /// acknowledgement and sends; its page saying "done" never reaches the
    /// sharing's folder (the folder's server down for it, its mail up), nor
    /// does its record of acts. The desk, its away rule on, sees the phone
    /// fall silent, takes the reply over from the phone's last page once its
    /// claim lapsed, and comes to send it: the message carries the phone's
    /// mark on the mail server (the stand-in), so the desk sends nothing.
    /// The same walk without the mark (a server where it is not found,
    /// `Mark::Missing`) answers twice: the path the mark closes.
    #[test]
    fn an_owed_reply_goes_once_when_the_sharing_folder_fails() {
        assert_eq!(sharing_fails(true), (1, 0, 1), "the phone sends; the desk finds its mark and sends nothing");
        let unmarked = sharing_fails(false);
        assert_eq!(unmarked.0 + unmarked.1, 2, "without the mark both send: {unmarked:?}");
    }

    /// The walk above, the server marking or not: what the phone sent, what
    /// the desk sent, and how many of the desk's marks found the message marked.
    fn sharing_fails(server_marks: bool) -> (usize, usize, usize) {
        use crate::replymark::tests::{Server, StandIn, kept};
        let base = std::env::temp_dir().join(format!("sioul-filters-n5-{server_marks}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let stand_in = StandIn::start(Server::inbox(true, true, vec![kept(7, "<m0@friend.example>")]));
        let t0 = 1_800_000_000;
        let none = acts::Acts::default();
        let place = Place { folder: "INBOX".into(), validity: 3, uid: 7 };
        Owed::add(&walk.owed(PHONE), vec![OwedReply::of("home", "mid:m0@friend.example#arrives-home", &walk.reply(0), Some(place), t0)]);
        let (mut phone_sent, mut desk_sent, mut desk_taken) = (0, 0, 0);
        for m in 0..240_i64 {
            let at = jiff::Timestamp::from_second(t0 + m * 60).unwrap();
            if m % 15 == 0 {
                walk.carry(SERVER, PHONE);
                let mut done = Done::default();
                let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                    phone_sent += 1;
                    Ok(())
                };
                let mut mark = |marking: &Marking| if server_marks { stand_in.mark(marking) } else { Mark::Missing };
                settle_owed(&walk.owed(PHONE), &account, &walk.here(&none), &walk.sharing(PHONE, 15), at, &mut done, &mut send, &mut mark);
                // Its pages reach the folder until it sent; the one saying "done" never does.
                if phone_sent == 0 {
                    walk.carry(PHONE, SERVER_PHONE);
                }
            }
            walk.carry(SERVER_PHONE, DESK);
            if m % 5 == 0 && walk.due(DESK, &account, t0 + m * 60) {
                let mut done = Done::default();
                let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                    desk_sent += 1;
                    Ok(())
                };
                let mut mark = |marking: &Marking| {
                    let mark = if server_marks { stand_in.mark(marking) } else { Mark::Missing };
                    desk_taken += usize::from(mark == Mark::Taken);
                    mark
                };
                settle_owed(&walk.owed(DESK), &account, &walk.here(&none), &walk.sharing(DESK, 5), at, &mut done, &mut send, &mut mark);
            }
            walk.carry(DESK, SERVER);
        }
        if server_marks {
            assert!(stand_in.server.lock().unwrap().flags("INBOX", 7).contains(rules::REPLIED));
        }
        let _ = std::fs::remove_dir_all(&base);
        (phone_sent, desk_sent, desk_taken)
    }

    /// Two devices that do not share (or whose pages cannot reach each
    /// other), each acting at once on one message (the second took the
    /// filters' mark over after `STUCK`, or runs an older Sioul's filters):
    /// the first marks it on the server and sends; the second finds the
    /// mark, sends nothing, fails nothing, and counts that sender answered.
    /// The same for a reply owed on both with sharing off.
    #[test]
    fn two_devices_replying_alone_answer_once() {
        use crate::replymark::tests::{Server, StandIn, kept};
        let base = std::env::temp_dir().join(format!("sioul-filters-alone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let account = walk.account();
        let stand_in = StandIn::start(Server::inbox(true, true, vec![kept(7, "<m0@friend.example>"), kept(8, "<m1@friend.example>")]));
        let at = jiff::Timestamp::from_second(1_800_000_000).unwrap();
        let mut sent = 0;
        let mut ended = Vec::new();
        for _device in [DESK, PHONE] {
            let send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                sent += 1;
                Ok(())
            };
            let (done, lines, _) = replies_and_acts(&account, Done { acted: vec![walk.job(0)], ..Done::default() }, at, false, send, |marking: &Marking| stand_in.mark(marking));
            assert_eq!(done.replies_failed, 0, "{done:?}");
            ended.push(lines.into_iter().find(|l| l.act == sioul_core::wiring::fetch::REPLY).unwrap());
        }
        assert_eq!(sent, 1, "one reply");
        assert!(ended[0].wrote && ended[0].owed.is_empty(), "{ended:?}");
        assert!(ended[1].wrote && ended[1].owed == acts::ELSEWHERE, "answered on the other device: {ended:?}");
        assert!(stand_in.server.lock().unwrap().flags("INBOX", 7).contains(rules::REPLIED));
        let none = acts::Acts::default();
        let mut sent = 0;
        let mut how = Vec::new();
        for device in [DESK, PHONE] {
            Owed::add(&walk.owed(device), vec![OwedReply::of("home", "mid:m1@friend.example#arrives-home", &walk.reply(1), None, at.as_second())]);
            let mut done = Done::default();
            let mut send = |_: &sioul_core::compose::Outgoing| -> Result<(), SyncError> {
                sent += 1;
                Ok(())
            };
            let lines = settle_owed(&walk.owed(device), &account, &walk.here(&none), &Sharing::Alone, at, &mut done, &mut send, &mut |marking: &Marking| stand_in.mark(marking));
            how.extend(lines.into_iter().map(|l| l.owed));
        }
        assert_eq!(sent, 1, "one reply");
        assert_eq!(how, [acts::SENT, acts::ELSEWHERE]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// An owed reply carries where its message is, in the list kept here and
    /// in the work sealed in the logbook, so that a device taking it over
    /// marks the same message; one written by a device before 13 December
    /// 2026 has none, and its message is looked for by its Message-ID. Every
    /// field an older device reads is still there.
    #[test]
    fn an_owed_reply_carries_its_message_s_place() {
        let base = std::env::temp_dir().join(format!("sioul-filters-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let walk = Walk::new(&base);
        let place = Place { folder: "INBOX.Banque".into(), validity: 9, uid: 3 };
        let reply = OwedReply::of("home", "mid:m0@friend.example#arrives-home", &walk.reply(0), Some(place.clone()), 1_800_000_000);
        assert_eq!(reply.marking(), Marking { place: Some(place), message_id: Some("<m0@friend.example>".into()) });
        let work = serde_json::to_value(&reply).unwrap();
        assert_eq!(serde_json::from_value::<OwedReply>(work.clone()).unwrap(), reply);
        for field in ["account", "rule", "object", "sender_key", "to", "subject", "text", "in_reply_to", "since", "line"] {
            assert!(work.get(field).is_some(), "{field}: {work}");
        }
        let mut older = work;
        older.as_object_mut().unwrap().remove("place");
        assert_eq!(serde_json::from_value::<OwedReply>(older).unwrap().marking().place, None);
        let path = base.join("replies.toml");
        Owed::add(&path, vec![reply.clone()]);
        assert_eq!(Owed::load(&path).replies, [reply]);
        let _ = std::fs::remove_dir_all(&base);
    }

    const DESK: &str = "0a000000-0000-4000-8000-000000000001";
    const PHONE: &str = "0b000000-0000-4000-8000-000000000002";
    const SERVER: &str = "server";
    /// The phone's page on the server: what the desk's pulls bring.
    const SERVER_PHONE: &str = "server-phone";

    /// Devices' own copies of the sharing folder, a server's, their owed lists.
    struct Walk {
        base: PathBuf,
        served: BTreeSet<String>,
        rules: BTreeMap<String, i64>,
    }

    impl Walk {
        fn new(base: &Path) -> Walk {
            Walk { base: base.to_path_buf(), served: BTreeSet::from(["home".to_string()]), rules: BTreeMap::from([("away".to_string(), 7)]) }
        }

        fn account(&self) -> Account {
            Account::imap("home", "you@you.example.org", "imap.you.example.org", 993, sioul_core::config::Security::Tls, None)
        }

        fn reply(&self, n: usize) -> sioul_core::rules::Reply {
            sioul_core::rules::Reply { rule: "away".into(), to: "friend@friend.example".into(), sender_key: "sender:friend".into(), subject: format!("Auto: Re: Dinner {n}"), text: "Away.".into(), in_reply_to: Some(format!("<m{n}@friend.example>")), references: Vec::new() }
        }

        fn job(&self, n: usize) -> Job {
            Job {
                file: PathBuf::from(format!("m{n}")),
                plan: Plan { flag: true, rules: vec![("away".to_string(), "auto-reply".to_string()), ("mark".to_string(), "flag".to_string())], object: format!("mid:m{n}@friend.example#arrives-home"), reply: Some(self.reply(n)), ..Plan::default() },
                again: false,
                claimed_since: None,
            }
        }

        fn folder(&self, id: &str) -> PathBuf {
            self.base.join(id).join("shared")
        }

        fn owed(&self, id: &str) -> PathBuf {
            self.base.join(id).join("replies.toml")
        }

        /// Whether a pass is due for `id` at `now`, sharing set up, its key
        /// read and the away rule on (`due`): what the watcher's report asks.
        fn due(&self, id: &str, account: &Account, now: i64) -> bool {
            due_in(&self.base.join(id).join("waiting.toml"), &self.owed(id), account, !self.rules.is_empty(), || true, now)
        }

        fn here<'a>(&'a self, acts: &'a acts::Acts) -> OwedHere<'a> {
            OwedHere { served: &self.served, rules: &self.rules, acts }
        }

        fn sharing(&self, id: &str, every_minutes: i64) -> Sharing {
            let name = if id == DESK { "desk" } else { "phone" };
            Sharing::Claims(crate::claims::Logbook { folder: self.folder(id), key: [5u8; 32], device: id.to_string(), name: name.to_string(), every: every_minutes * 60, kept: self.base.join(id).join("claims.json") })
        }

        /// The pages in `from`'s copy (a device's own, or the server's for it) copied into `to`'s.
        fn carry(&self, from: &str, to: &str) {
            let pages = |id: &str| self.folder(id).join("leases").join(crate::claims::PART);
            let Ok(entries) = std::fs::read_dir(pages(from)) else { return };
            let _ = std::fs::create_dir_all(pages(to));
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                // A device never takes its own page from elsewhere.
                if name.ends_with(".lease") && !name.starts_with(to) {
                    std::fs::copy(entry.path(), pages(to).join(&name)).unwrap();
                }
            }
        }
    }

    /// The status line's Undo puts back only what a rule put in the trash,
    /// by the place the server gave it, and only while the trash keeps its
    /// numbering.
    #[test]
    fn untrash_puts_back_only_what_is_where_the_rule_left_it() {
        let trash = |uid| ImapOrigin { validity: 5, uid };
        assert_eq!(still_numbered(&[trash(1), trash(2), ImapOrigin { validity: 4, uid: 3 }], 5), BTreeSet::from([1, 2]));
        assert!(still_numbered(&[trash(1)], 6).is_empty(), "renumbered since: nothing taken");
        let job = |name: &str, to: Option<Destination>, rules: &[(&str, &str)]| Job { file: PathBuf::from(name), plan: Plan { to, rules: rules.iter().map(|(r, a)| (r.to_string(), a.to_string())).collect(), ..Plan::default() }, again: false, claimed_since: None };
        let done = Done {
            acted: vec![job("rule", Some(Destination::Trash), &[("t", "trash")]), job("filter", Some(Destination::Trash), &[]), job("unplaced", Some(Destination::Trash), &[("t", "trash")]), job("moved", Some(Destination::Archive), &[("a", "archive")])],
            moved: vec![(PathBuf::from("rule"), "Trash".into(), Some(trash(9))), (PathBuf::from("filter"), "Trash".into(), Some(trash(10))), (PathBuf::from("unplaced"), "Trash".into(), None), (PathBuf::from("moved"), "Archive".into(), Some(trash(11)))],
            ..Done::default()
        };
        assert_eq!(trashed_by_rules(&done), [("Trash".to_string(), trash(9))], "a rule's, placed by the server; not a filter's");
    }
}
