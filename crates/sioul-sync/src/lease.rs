// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One computer at a time for a part of Sioul's work (docs/database.md,
//! "Leases"): reminding medicines, numbering invoices. Two computers doing
//! either at once is a harm: a dose reminded again after it was taken, two
//! invoices with one number.
//!
//! Through the sharing folder: each computer writes its own claim on a part,
//! sealed like the records (`leases/<part>/<computer>.lease`), one writer per
//! file so the sync never makes conflicted copies; renewed every ten minutes
//! while Sioul runs, alive half an hour after its last renewal, given back
//! when Sioul quits, or is put away on a phone: then it says so (`close`)
//! with how far it wrote its records, so the others know it marks nothing
//! until it is back (docs/health.md, "Knowing"). A claim is written sooner
//! only when it says something the others must hear (`renew_with`): taken
//! on purpose, its keeper changed by your coming to this computer, a number
//! of a series raised, records written since (once a minute at most). Until
//! 5 December 2026 each computer wrote its claims each minute, and every
//! other device listed the folder again each minute for them: the largest
//! load Sioul put on a host (docs/servers.md). Every computer reads the same claims the same way:
//! - a part that follows you (medicines) is kept by the live claim used most
//!   recently: the computer you are at;
//! - a part that stays put (invoices) is kept by the live claim taken last,
//!   on purpose ("make invoices here"), else the oldest;
//! - a part a phone keeps first (the sorting of new mail on the server,
//!   `sorting`): for each mail account, the live claim of a computer you
//!   touched within a quarter of an hour (`IN_USE`), the most recent; else
//!   of a phone that lists it, the one claiming longest without a break;
//!   else the computer used most recently that lists it.
//!
//! A computer acts on a part only once it has kept it for the settling time:
//! the others' claims have had time to come through the sync. A sync that
//! stopped can still hide a claim; what must never happen twice also wants
//! the others heard from lately (`Keeper::others_heard`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How long a claim lives after its last renewal: three renewals.
pub const ALIVE: i64 = 30 * 60;
/// How long a phone's claim on a part a phone keeps first (the sorting)
/// lives after its last renewal: an hour and a half. Its background steps
/// come every quarter of an hour, Android stretches them past half an hour
/// at times (31 to 46 minutes seen, docs/rules.md "Claims on objects"), and a
/// sync app may bring the claim half an hour late (the review of 5 October
/// 2026, F7): 46 and 25 minutes make 71, which an hour left only a few
/// minutes of (the second review of phone-sorts, M2: a computer then sorted
/// beside the phone, judging its last hour of mail again with its own table).
pub const PHONE_ALIVE: i64 = 90 * 60;
/// How often a phone's claim on the sorting is written when it says nothing
/// new: fourteen minutes, so at every step of the night's quarter hours
/// (M2: every other step left the claim half an hour old before a stretched
/// step), and every third of the day's five-minute steps.
pub const PHONE_RENEWED_EVERY: i64 = 14 * 60;
/// How long a computer you touched stays "in use" for the sorting (the
/// part a phone keeps first): it sorts before the phone while your last
/// touch there is younger than this (M3 of the second review of
/// phone-sorts, the owner's word of 15 December 2026: "the computer you are
/// using sorts at once; the phone sorts the rest of the time"). A quarter of
/// an hour: a computer in use writes its claim every ten minutes
/// (`RENEWED_EVERY`), so a phone whose sync app brings it within five still
/// sees it in use without a break.
pub const IN_USE: i64 = 15 * 60;
/// How long a computer keeps a part before acting on it.
pub const SETTLING: i64 = 90;
/// How often a running window renews its claims when they say nothing new
/// (every ten minutes): a claim not renewed for two of these is no running
/// window's.
pub const RENEWED_EVERY: i64 = 10 * 60;
/// A claim saying how far its computer wrote its records, renewed for that
/// at most this often (seconds): the doses know a device's news up to its
/// claim (docs/health.md, "Knowing"), as soon as before 5 December 2026
/// while it writes, and nothing is written while it does not.
pub const NEWS_RENEWED: i64 = 60;
/// How lately every other computer holding the invoices must have been
/// heard from for this one to number (`may_number`): two renewals.
pub const HEARD_WITHIN: i64 = 2 * RENEWED_EVERY;
/// How long a claim on a part that stays put (invoices) still holds it once
/// lapsed, unless it says it closed: a computer whose sync stopped, or whose
/// claims a phone's sync app brings half an hour late, may still be numbering
/// (review of 5 October 2026, F7); one gone without closing (a crash, a
/// computer given away) holds it a day, then no more.
pub const UNCLOSED: i64 = 24 * 3600;

/// Who keeps a part, as the claims say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rule {
    /// The computer used most recently: medicines' reminders.
    #[default]
    FollowsYou,
    /// The one that took it last, on purpose: invoices' numbers.
    StaysPut,
    /// The computer you are using (`IN_USE`), else a phone, while its
    /// background steps renew its claim, else the computer used most
    /// recently: the sorting of new mail on the server (`sorting`), read
    /// account by account (`Claim::accounts`).
    PhoneFirst,
}

/// A computer's claim on a part, in seconds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub computer: String,
    /// Its name, to say where: the host's.
    pub name: String,
    /// Since when it claims, without a break.
    pub since: i64,
    pub renewed: i64,
    pub until: i64,
    /// You were last at it then.
    pub active: i64,
    /// Taken on purpose then; 0 never.
    pub taken: i64,
    /// How far it had written its records when it renewed: its round and the
    /// number of the last (`share::written`). Read that far, everything it
    /// said until then is known; none from a Sioul that does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<(u32, u64)>,
    /// For invoices: each series' last number this computer knows
    /// (`sioul_core::invoice::series::Journal::lasts`), so that a computer
    /// whose records have not come yet still never gives one of them again;
    /// none from a Sioul that does not say, nor for another part.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub series: BTreeMap<String, u64>,
    /// It closed then (quit, or put away): it marks nothing until it says otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// Its device is a phone, whose background steps renew it (the part
    /// "sorting", `Rule::PhoneFirst`); a claim that does not say is a
    /// computer's, as every claim of a Sioul before 14 December 2026.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub phone: bool,
    /// The mail accounts its device fetches and sorts, by id (the part
    /// "sorting"): those whose last fetch there went through. None for another part.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub accounts: BTreeSet<String>,
    /// How far its device sorted each mail account's inbox (the part
    /// "sorting"): the inbox's UIDVALIDITY and the highest UID sorted
    /// (`sorting::Marks`), so that a device taking the sorting over sorts
    /// only what lies above. Kept when it closes. None for another part.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sorted: BTreeMap<String, (u32, u32)>,
    /// The accounts another device sorted when this was said: this one's mark there only repeats
    /// that device's (`sorting::decide`). None said by an older Sioul.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub follows: BTreeSet<String>,
    /// The file's size changed at each writing, so that every sync app brings
    /// it (`share::pad_for`): read by nobody.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pad: String,
}

/// Who keeps a part now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keeper {
    pub computer: String,
    pub name: String,
    /// This computer keeps it.
    pub mine: bool,
    /// And has kept it long enough to act.
    pub settled: bool,
    /// The last renewal heard from another live computer; 0 when none is
    /// alive. For a part that stays put: the renewal of the one heard from
    /// least lately among those still holding it, lapsed but not closed too
    /// (`UNCLOSED`).
    pub others_heard: i64,
    /// How many other computers claim it now (for a part that stays put,
    /// those lapsed but not closed too).
    pub others: usize,
    /// Since when this keeper has kept it, as seen by this process (Unix
    /// seconds): alone, since this process began (`started`), never "always"
    /// (the sixth review's R2). A dose's first reminder is this computer's
    /// only if it kept the doses at the dose's time (docs/health.md, "What
    /// became of a reminder").
    pub since: i64,
    /// Since when the keeper says it has kept it, in its claim, by its own
    /// clock (`Claim::since`): 0 for this computer alone. Never shorter than
    /// a spell of another keeper this process did not see; read with a
    /// clock margin (`dispatch::Sure::Since`).
    pub claimed: i64,
}

/// When this process began, as the lease first asked (Unix seconds).
pub fn started() -> i64 {
    static STARTED: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *STARTED.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
}

impl Keeper {
    /// The only computer: no sharing, or nobody else claims.
    pub fn alone(computer: &str) -> Keeper {
        Keeper { computer: computer.to_string(), name: host_name(), mine: true, settled: true, others_heard: 0, others: 0, since: started(), claimed: 0 }
    }
}

/// This computer's name, as people call it: its host name, asked once. On a
/// Mac no file holds it and a program tells it: started at each claim (three
/// a minute), it also held for a moment a copy of every file Sioul had open,
/// the sharing's lock among them (`share::exchange_lock`).
pub fn host_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let named = std::env::var("COMPUTERNAME").ok().or_else(|| crate::files::read_to_string("/etc/hostname").ok()).or_else(|| crate::command("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()));
        named.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "?".into())
    })
    .clone()
}

fn folder_of(folder: &Path, part: &str) -> PathBuf {
    folder.join("leases").join(part)
}

fn bound(part: &str, computer: &str) -> String {
    format!("lease{}{part}{}{computer}", '\u{1f}', '\u{1f}')
}

/// Every claim on `part` that reads, live or not.
pub fn claims(folder: &Path, key: &[u8; 32], part: &str) -> Vec<Claim> {
    read(folder, key, part)
}

/// The claims on `part`: of one fetched from the server too
/// (`remote::overlay`), the later renewed of the two copies; the folder's on a tie.
fn read(folder: &Path, key: &[u8; 32], part: &str) -> Vec<Claim> {
    let mut by: BTreeMap<String, Claim> = BTreeMap::new();
    for dir in std::iter::once(folder.to_path_buf()).chain(crate::remote::overlay(folder)) {
        for claim in read_in(&dir, key, part) {
            match by.get(&claim.computer) {
                Some(kept) if (kept.renewed, kept.until) >= (claim.renewed, claim.until) => {}
                _ => {
                    by.insert(claim.computer.clone(), claim);
                }
            }
        }
    }
    by.into_values().collect()
}

fn read_in(folder: &Path, key: &[u8; 32], part: &str) -> Vec<Claim> {
    let Ok(entries) = crate::files::read_dir(folder_of(folder, part)) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "lease"))
        .filter_map(|path| {
            let computer = path.file_stem()?.to_string_lossy().to_string();
            // A claim is a few hundred bytes: a larger file is no claim, never read whole.
            let text = crate::share::read_small(&path)?;
            let plain = crate::share::open(key, &bound(part, &computer), text.trim())?;
            let claim: Claim = serde_json::from_slice(&plain).ok()?;
            // A claim names the computer whose file it is, or it is no claim.
            (claim.computer == computer).then_some(claim)
        })
        .collect()
}

/// Whether a claim holds its part now: alive; for a part that stays put,
/// lapsed but not closed, within `UNCLOSED` of its last renewal too.
fn holds(claim: &Claim, rule: Rule, now: i64) -> bool {
    claim.until > now || (rule == Rule::StaysPut && !claim.closed && now - claim.renewed <= UNCLOSED)
}

/// Another computer's claim on a part that stays put (invoices), closed
/// with records it wrote not all read here yet (`read`: whether everything
/// a computer wrote up to its round and number is read here,
/// `share::Heard::complete`): what it numbered last may be in them, and
/// numbering here before they come could give one number twice. A pull
/// brings a claim ahead of a record it could not fetch (a round the server
/// holds locked: review of 3273f2d, R2), and a phone's sync app may too. A
/// day after its last renewal it no longer counts (`UNCLOSED`): records not
/// come by then were lost, never read.
pub fn closed_unread<'a>(claims: &'a [Claim], computer: &str, now: i64, read: impl Fn(&str, (u32, u64)) -> bool) -> Option<&'a Claim> {
    claims.iter().find(|c| c.computer != computer && c.closed && now - c.renewed <= UNCLOSED && c.wrote.is_some_and(|wrote| !read(&c.computer, wrote)))
}

/// The keeper among the claims that hold the part (`holds`), by the part's
/// rule; ties go to the smaller id.
fn choose<'a>(claims: &'a [Claim], rule: Rule, now: i64) -> Option<&'a Claim> {
    choose_among(claims.iter(), rule, now)
}

/// `choose` among some of a part's claims: those listing one mail account,
/// for the sorting (`sorting::sorter`).
pub fn choose_among<'a>(claims: impl Iterator<Item = &'a Claim>, rule: Rule, now: i64) -> Option<&'a Claim> {
    let live = claims.filter(|c| holds(c, rule, now));
    match rule {
        Rule::FollowsYou => live.max_by(|a, b| a.active.cmp(&b.active).then_with(|| b.computer.cmp(&a.computer))),
        // The last taken on purpose; none taken: the oldest claim.
        Rule::StaysPut => live.max_by(|a, b| a.taken.cmp(&b.taken).then_with(|| b.since.cmp(&a.since)).then_with(|| b.computer.cmp(&a.computer))),
        // The computer you are using first (M3); then a phone, the one claiming longest without a break: never
        // handed from one phone to the other while both run; then the computer used most recently.
        Rule::PhoneFirst => {
            let rank = |c: &Claim| if !c.phone && now - c.active < IN_USE { 2 } else { u8::from(c.phone) };
            live.max_by(|a, b| rank(*a).cmp(&rank(*b)).then_with(|| if a.phone && b.phone { b.since.cmp(&a.since) } else { a.active.cmp(&b.active) }).then_with(|| b.computer.cmp(&a.computer)))
        }
    }
}

/// Since when each part is kept by its keeper, as seen by this computer:
/// (part and the computer asking → (keeper, since)). One computer per
/// process but in tests, where two computers share a process.
static KEPT: Mutex<BTreeMap<String, (String, i64)>> = Mutex::new(BTreeMap::new());

/// This computer's claim on `part`, renewed (made the first time): `active`
/// is when you were last at this computer, `take` takes the part on purpose,
/// `wrote` how far it wrote its records. Returns who keeps it now.
#[allow(clippy::too_many_arguments)]
pub fn renew(folder: &Path, key: &[u8; 32], part: &str, computer: &str, now: i64, active: i64, take: bool, rule: Rule, wrote: Option<(u32, u64)>) -> Result<Keeper, String> {
    renew_with(folder, key, part, computer, Renewal { now, active, take, rule, wrote, ..Renewal::default() })
}

/// What a renewal says, beside the part and the computer.
#[derive(Debug, Clone, Default)]
pub struct Renewal {
    pub now: i64,
    pub active: i64,
    pub take: bool,
    pub rule: Rule,
    pub wrote: Option<(u32, u64)>,
    /// For invoices: each series' last number known here; None keeps what the claim said.
    pub series: Option<BTreeMap<String, u64>>,
    /// This device is a phone (the part "sorting").
    pub phone: bool,
    /// For the sorting: the mail accounts this device fetches and sorts; None keeps what the claim said.
    pub accounts: Option<BTreeSet<String>>,
    /// For the sorting: how far this device sorted each account; None keeps what the claim said.
    pub sorted: Option<BTreeMap<String, (u32, u32)>>,
    /// For the sorting: the accounts another device sorts; None keeps what the claim said.
    pub follows: Option<BTreeSet<String>>,
}

/// `renew`, with each series' last number for invoices: the claim carries
/// the larger of what it said and what is known now, never less.
///
/// Written only when it says something the others must hear (`must_write`):
/// none here yet, lapsed or closed; taken on purpose; `RENEWED_EVERY` since
/// the last one (or a clock set back); a series' number raised; the keeper
/// changed by it (you came to this computer: `active`); records written since
/// it last said, `NEWS_RENEWED` after it. Else the claim stays as it is in
/// the folder, and the keeper is read from the claims as the others read
/// them: every write changes the folder, and every other device lists it
/// again for it.
pub fn renew_with(folder: &Path, key: &[u8; 32], part: &str, computer: &str, renewal: Renewal) -> Result<Keeper, String> {
    renewed(folder, key, part, computer, renewal).map(|(keeper, _)| keeper)
}

/// `renew_with`, with every claim on `part` as they read once this one is
/// renewed: what a part read account by account needs (`sorting`).
pub fn renew_and_read(folder: &Path, key: &[u8; 32], part: &str, computer: &str, renewal: Renewal) -> Result<Vec<Claim>, String> {
    renewed(folder, key, part, computer, renewal).map(|(_, claims)| claims)
}

fn renewed(folder: &Path, key: &[u8; 32], part: &str, computer: &str, renewal: Renewal) -> Result<(Keeper, Vec<Claim>), String> {
    let Renewal { now, active, take, rule, wrote, series, phone, accounts, sorted, follows } = renewal;
    let mut claims = read(folder, key, part);
    let old = claims.iter().find(|c| c.computer == computer).cloned();
    // A claim that lapsed, or closed, starts again: its age counts from now.
    let since = old.as_ref().filter(|c| c.until > now && !c.closed).map_or(now, |c| c.since);
    let taken = if take { now } else { old.as_ref().map_or(0, |c| c.taken) };
    let mut kept = old.as_ref().map(|c| c.series.clone()).unwrap_or_default();
    for (sequence, last) in series.unwrap_or_default() {
        let at = kept.entry(sequence).or_insert(0);
        *at = (*at).max(last);
    }
    let accounts = accounts.unwrap_or_else(|| old.as_ref().map(|c| c.accounts.clone()).unwrap_or_default());
    let sorted = sorted.unwrap_or_else(|| old.as_ref().map(|c| c.sorted.clone()).unwrap_or_default());
    let follows = follows.unwrap_or_else(|| old.as_ref().map(|c| c.follows.clone()).unwrap_or_default());
    let life = if rule == Rule::PhoneFirst && phone { PHONE_ALIVE } else { ALIVE };
    let claim = Claim { computer: computer.to_string(), name: host_name(), since, renewed: now, until: now + life, active: active.max(old.as_ref().map_or(0, |c| c.active)), taken, wrote, series: kept, closed: false, phone, accounts, sorted, follows, pad: String::new() };
    // Nothing the others must hear: the claim as they read it.
    if old.as_ref().is_some_and(|old| !must_write(old, &claim, &claims, take, rule, now)) {
        return Ok((keeper(&claims, part, computer, rule, now), claims));
    }
    write(folder, key, part, computer, &claim)?;
    // Begun again (lapsed while this computer slept, or closed): whatever this
    // process saw before, it keeps the part from now on, and settles anew. A
    // computer waking after its claim lapsed, the others having kept the part
    // meanwhile, acted at once as if it had kept it all along (review of the
    // branch `ratelimits`: a claim alive half an hour made it likelier).
    if old.as_ref().is_some_and(|old| old.closed || old.until <= now)
        && let Ok(mut kept) = KEPT.lock()
    {
        kept.remove(&kept_key(part, computer));
    }
    claims.retain(|c| c.computer != computer);
    claims.push(claim);
    Ok((keeper(&claims, part, computer, rule, now), claims))
}

/// Whether a renewal into `new` must be written over `old`, this computer's
/// claim as the folder holds it, among `claims` (`renew_with`).
fn must_write(old: &Claim, new: &Claim, claims: &[Claim], take: bool, rule: Rule, now: i64) -> bool {
    let lapsed = old.closed || old.until <= now;
    // A phone's claim on the sorting lives an hour and a half: written at every step of the night (M2), every third by day.
    let every = if rule == Rule::PhoneFirst && new.phone { PHONE_RENEWED_EVERY } else { RENEWED_EVERY };
    let due = now - old.renewed >= every || now < old.renewed;
    let raised = new.series.iter().any(|(sequence, last)| old.series.get(sequence).is_none_or(|was| last > was));
    let news = new.wrote != old.wrote && now - old.renewed >= NEWS_RENEWED;
    // Who keeps the part, with this claim as the folder holds it and as it would be.
    let with = |claim: &Claim| {
        let mut all: Vec<Claim> = claims.iter().filter(|c| c.computer != claim.computer).cloned().collect();
        all.push(claim.clone());
        choose(&all, rule, now).map(|c| c.computer.clone())
    };
    // The sorting: a phone or a computer now, an account fetched or no longer: the others must hear it at once.
    let sorts = old.phone != new.phone || old.accounts != new.accounts;
    lapsed || take || due || raised || news || sorts || old.name != new.name || with(old) != with(new)
}

/// A claim sealed into its file, its size changed from the one there (`share::pad_for`).
fn write(folder: &Path, key: &[u8; 32], part: &str, computer: &str, claim: &Claim) -> Result<(), String> {
    let path = folder_of(folder, part).join(format!("{computer}.lease"));
    let sealed = |pad: usize| serde_json::to_vec(&Claim { pad: ".".repeat(pad), ..claim.clone() }).map(|plain| crate::share::seal(key, &bound(part, computer), &plain)).map_err(|e| e.to_string());
    let pad = crate::share::pad_for(&path, |pad| sealed(pad).map_or(0, |s| s.len() as u64));
    crate::share::write_atomically(&path, sealed(pad)?.as_bytes())
}

/// Each series' largest last number among every computer's claim on
/// `part`, live, lapsed or closed: a number one of them gave is never given
/// again, whichever keeps the part now.
pub fn claimed_series(claims: &[Claim]) -> BTreeMap<String, u64> {
    let mut out: BTreeMap<String, u64> = BTreeMap::new();
    for (sequence, last) in claims.iter().flat_map(|c| c.series.iter()) {
        let at = out.entry(sequence.clone()).or_insert(0);
        *at = (*at).max(*last);
    }
    out
}

/// Who keeps `part`, as read now, without claiming it.
pub fn look(folder: &Path, key: &[u8; 32], part: &str, computer: &str, now: i64, rule: Rule) -> Keeper {
    keeper(&read(folder, key, part), part, computer, rule, now)
}

fn kept_key(part: &str, computer: &str) -> String {
    format!("{part}{}{computer}", '\u{1f}')
}

fn keeper(claims: &[Claim], part: &str, computer: &str, rule: Rule, now: i64) -> Keeper {
    let others: Vec<&Claim> = claims.iter().filter(|c| c.computer != computer && holds(c, rule, now)).collect();
    let heard = others.iter().map(|c| c.renewed);
    let others_heard = match rule {
        Rule::FollowsYou | Rule::PhoneFirst => heard.max(),
        // Invoices: each other computer holding them heard from lately, the least lately one counts.
        Rule::StaysPut => heard.min(),
    }
    .unwrap_or(0);
let Some(chosen) = choose(claims, rule, now) else { return Keeper::alone(computer) };
    let mine = chosen.computer == computer;
    // Settled: this computer has kept it, as seen here, for the settling time.
    let (settled, since) = match KEPT.lock() {
        Ok(mut kept) => {
            let entry = kept.entry(kept_key(part, computer)).or_insert_with(|| (chosen.computer.clone(), now));
            if entry.0 != chosen.computer {
                *entry = (chosen.computer.clone(), now);
            }
            (mine && (others.is_empty() || now - entry.1 >= SETTLING), entry.1)
        }
        Err(_) => (false, now),
    };
    Keeper { computer: chosen.computer.clone(), name: chosen.name.clone(), mine, settled, others_heard, others: others.len(), since, claimed: chosen.since }
}

/// Why invoices may not be numbered on a computer now, as the claims on
/// them say (`may_number`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Numbering {
    /// It may.
    Yes,
    /// Its own claim is closed, or not renewed for two periods: no window
    /// of Sioul runs there to keep the invoices.
    NotRunning,
    /// Another computer keeps them: its name.
    Elsewhere(String),
    /// Kept here, not long enough for the others to know it yet; or
    /// another computer closed with records not read here yet.
    Settling,
    /// Another computer holding them has not been heard from lately.
    OthersSilent,
}

/// Whether `computer` may number invoices now (a part that stays put), as
/// `claims` say, read at `now` (`read`: whether everything a computer
/// wrote up to its round and number is read here): its own claim alive and
/// renewed within two periods (`RENEWED_EVERY`), never a closed one; the
/// keeper; kept long enough for the others to know it, counted from when
/// it claimed without a break or took the invoices on purpose, whichever is
/// later (`SETTLING`); no other computer closed with records not read here
/// (`closed_unread`); every other computer holding them heard from within
/// two renewals (`HEARD_WITHIN`). The window and the command line ask the same.
pub fn may_number(claims: &[Claim], computer: &str, now: i64, read: impl Fn(&str, (u32, u64)) -> bool) -> Numbering {
    let Some(own) = claims.iter().find(|c| c.computer == computer && !c.closed && c.until > now && now - c.renewed <= 2 * RENEWED_EVERY) else { return Numbering::NotRunning };
    let Some(chosen) = choose(claims, Rule::StaysPut, now) else { return Numbering::NotRunning };
    if chosen.computer != computer {
        return Numbering::Elsewhere(chosen.name.clone());
    }
    let others: Vec<&Claim> = claims.iter().filter(|c| c.computer != computer && holds(c, Rule::StaysPut, now)).collect();
    if !others.is_empty() && now - own.since.max(own.taken) < SETTLING {
        return Numbering::Settling;
    }
    if closed_unread(claims, computer, now, read).is_some() {
        return Numbering::Settling;
    }
    if others.iter().map(|c| c.renewed).min().is_some_and(|heard| now - heard > HEARD_WITHIN) {
        return Numbering::OthersSilent;
    }
    Numbering::Yes
}

/// This computer's claim on `part` closed: Sioul quits, or is put away on a
/// phone. It keeps nothing, and says how far it wrote its records, so the
/// others know everything it marked before it closed.
pub fn close(folder: &Path, key: &[u8; 32], part: &str, computer: &str, now: i64, wrote: Option<(u32, u64)>) -> Result<(), String> {
    close_with(folder, key, part, computer, now, wrote, None)
}

/// `close`, with each series' last number known now for invoices (the
/// journal's, which an issue just before may have raised): the closed claim
/// carries the larger of it and what it said.
pub fn close_with(folder: &Path, key: &[u8; 32], part: &str, computer: &str, now: i64, wrote: Option<(u32, u64)>, known: Option<BTreeMap<String, u64>>) -> Result<(), String> {
    let old = read(folder, key, part).into_iter().find(|c| c.computer == computer);
    let mut series = old.as_ref().map(|c| c.series.clone()).unwrap_or_default();
    for (sequence, last) in known.unwrap_or_default() {
        let at = series.entry(sequence).or_insert(0);
        *at = (*at).max(last);
    }
    let claim = Claim { computer: computer.to_string(), name: host_name(), since: now, renewed: now, until: now, active: old.as_ref().map_or(0, |c| c.active), taken: old.as_ref().map_or(0, |c| c.taken), wrote, series, closed: true, phone: old.as_ref().is_some_and(|c| c.phone), accounts: BTreeSet::new(), sorted: old.as_ref().map(|c| c.sorted.clone()).unwrap_or_default(), follows: old.as_ref().map(|c| c.follows.clone()).unwrap_or_default(), pad: String::new() };
    write(folder, key, part, computer, &claim)?;
    if let Ok(mut kept) = KEPT.lock() {
        kept.remove(&kept_key(part, computer));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-lease-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn medicines_follow_you() {
        let dir = folder("follow");
        let key = [7u8; 32];
        // The desktop alone: it keeps them at once, nobody else to wait for.
        let alone = renew(&dir, &key, "health", "desktop", 1000, 1000, false, Rule::FollowsYou, None).unwrap();
        assert!(alone.mine && alone.settled);
        // The laptop opens and is used: it keeps them, but acts only once settled.
        let laptop = renew(&dir, &key, "health", "laptop", 1060, 1060, false, Rule::FollowsYou, None).unwrap();
        assert!(laptop.mine && !laptop.settled, "the desktop may not have seen it yet");
        let desktop = renew(&dir, &key, "health", "desktop", 1070, 1000, false, Rule::FollowsYou, None).unwrap();
        assert!(!desktop.mine, "the desktop steps back");
        assert_eq!(desktop.others, 1);
        let later = renew(&dir, &key, "health", "laptop", 1060 + SETTLING, 1060 + SETTLING, false, Rule::FollowsYou, None).unwrap();
        assert!(later.mine && later.settled);
        // The laptop closes: it says so, and how far it wrote; the desktop keeps them again.
        close(&dir, &key, "health", "laptop", 1190, Some((1, 12))).unwrap();
        let closed = claims(&dir, &key, "health").into_iter().find(|c| c.computer == "laptop").unwrap();
        assert!(closed.closed && closed.wrote == Some((1, 12)) && closed.until <= 1190);
        let back = renew(&dir, &key, "health", "desktop", 1200, 1200, false, Rule::FollowsYou, None).unwrap();
        assert!(back.mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invoices_stay_put() {
        let dir = folder("stay");
        let key = [9u8; 32];
        let first = renew(&dir, &key, "invoices", "desktop", 1000, 1000, false, Rule::StaysPut, None).unwrap();
        assert!(first.mine);
        // Used later, the laptop does not take them: the oldest keeps them.
        let laptop = renew(&dir, &key, "invoices", "laptop", 1100, 1100, false, Rule::StaysPut, None).unwrap();
        assert!(!laptop.mine && laptop.name == host_name());
        // Taken on purpose: the laptop keeps them, once settled.
        let taken = renew(&dir, &key, "invoices", "laptop", 1200, 1200, true, Rule::StaysPut, None).unwrap();
        assert!(taken.mine && !taken.settled);
        assert!(!look(&dir, &key, "invoices", "desktop", 1210, Rule::StaysPut).mine);
        // A claim not renewed, not closed, still holds them a day (until 10 October 2026 it died
        // with its five minutes, and another computer numbered too: the review's F7).
        assert!(!look(&dir, &key, "invoices", "desktop", 1200 + ALIVE + 1, Rule::StaysPut).mine, "a lapsed claim, not closed, still holds them");
        assert!(look(&dir, &key, "invoices", "desktop", 1200 + UNCLOSED + 1, Rule::StaysPut).mine, "a day without news: it keeps nothing");
        // Another key reads nothing: a stranger's claims do not count.
        assert!(look(&dir, &[1u8; 32], "invoices", "desktop", 1210, Rule::StaysPut).mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Each claim carries the last number of each series its computer gave
    /// (the invoicing's phase 1): kept through a renewal that says nothing,
    /// never lowered, kept when it closes; every computer reads the largest.
    #[test]
    fn a_claim_carries_the_last_numbers() {
        let dir = folder("series");
        let key = [4u8; 32];
        let said = |n: u64| Some(BTreeMap::from([("2026-{N:3}".to_string(), n)]));
        let renewal = |now: i64, series| Renewal { now, active: now, take: false, rule: Rule::StaysPut, wrote: None, series, ..Renewal::default() };
        renew_with(&dir, &key, "invoices-series", "desk", renewal(1000, said(7))).unwrap();
        renew_with(&dir, &key, "invoices-series", "desk", renewal(1060, None)).unwrap();
        renew_with(&dir, &key, "invoices-series", "desk", renewal(1120, said(5))).unwrap();
        renew_with(&dir, &key, "invoices-series", "laptop", renewal(1130, said(3))).unwrap();
        close(&dir, &key, "invoices-series", "desk", 1200, None).unwrap();
        let claims = claims(&dir, &key, "invoices-series");
        assert_eq!(claims.iter().find(|c| c.computer == "desk").map(|c| c.series.clone()), said(7), "never lowered, kept when closed");
        assert_eq!(claimed_series(&claims), said(7).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review of 3273f2d, R2: the desk makes an invoice and quits; its
    /// closed claim comes to the laptop ahead of the record holding the
    /// invoice. The laptop keeps the invoices, settled, but numbers nothing
    /// until that record is read here, or a day went by.
    #[test]
    fn a_closed_claim_holds_the_numbers_until_its_records_are_read() {
        let dir = folder("closed-unread");
        let key = [3u8; 32];
        // A part of its own name: who keeps a part, as seen here, is kept by its name for every test (`KEPT`).
        renew(&dir, &key, "invoices-r2", "desk", 1000, 1000, true, Rule::StaysPut, Some((1, 12))).unwrap();
        close(&dir, &key, "invoices-r2", "desk", 1100, Some((1, 14))).unwrap();
        let laptop = renew(&dir, &key, "invoices-r2", "laptop", 1130, 1130, false, Rule::StaysPut, None).unwrap();
        assert!(laptop.mine && laptop.settled, "a closed claim keeps nothing");
        let claims = claims(&dir, &key, "invoices-r2");
        // The desk's records read here up to its record `n`.
        fn read_to(n: u64) -> impl Fn(&str, (u32, u64)) -> bool {
            move |computer, wrote| computer == "desk" && (1, n) >= wrote
        }
        assert_eq!(closed_unread(&claims, "laptop", 1130, read_to(13)).map(|c| c.computer.as_str()), Some("desk"), "the desk's last record not read here");
        assert!(closed_unread(&claims, "laptop", 1130, read_to(14)).is_none(), "read as far as it wrote");
        assert!(closed_unread(&claims, "desk", 1130, read_to(0)).is_none(), "its own claim");
        assert!(closed_unread(&claims, "laptop", 1100 + UNCLOSED + 1, read_to(13)).is_none(), "a day later: lost, never read");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The review of 5 October 2026, F7: the desktop numbers invoices; on the
    /// phone its claim lapsed (a sync app half an hour late, a sync stopped),
    /// not closed. The phone never numbers meanwhile: the desktop keeps them;
    /// taken on purpose, the phone still waits until the desktop is heard
    /// from, closes, or a day went by without its news.
    #[test]
    fn invoices_stay_with_a_computer_not_heard_from_until_it_closes() {
        let dir = folder("unclosed");
        let key = [5u8; 32];
        renew(&dir, &key, "invoices", "desktop", 1000, 1000, false, Rule::StaysPut, None).unwrap();
        // Ten minutes on, its claim not renewed here: the phone does not keep them.
        let phone = renew(&dir, &key, "invoices", "phone", 1600, 1600, false, Rule::StaysPut, None).unwrap();
        assert!(!phone.mine, "a computer not heard from is not a computer gone: {phone:?}");
        // Taken here on purpose: kept here, but the desktop, not heard from for ten minutes, holds the numbers back.
        let taken = renew(&dir, &key, "invoices", "phone", 1700, 1700, true, Rule::StaysPut, None).unwrap();
        assert!(taken.mine && taken.others == 1 && taken.others_heard == 1000, "{taken:?}");
        // The desktop closes: the phone alone.
        close(&dir, &key, "invoices", "desktop", 1800, None).unwrap();
        let alone = renew(&dir, &key, "invoices", "phone", 1900, 1900, false, Rule::StaysPut, None).unwrap();
        assert!(alone.mine && alone.others == 0, "{alone:?}");
        // A computer gone without closing holds them a day, then no more.
        renew(&dir, &key, "invoices", "laptop", 2000, 2000, true, Rule::StaysPut, None).unwrap();
        assert!(!look(&dir, &key, "invoices", "phone", 2000 + UNCLOSED, Rule::StaysPut).mine);
        assert!(look(&dir, &key, "invoices", "phone", 2001 + UNCLOSED, Rule::StaysPut).mine);
        // A part that follows you (medicines; its own name here, as `KEPT` is the process's): a lapsed claim keeps nothing, as before.
        renew(&dir, &key, "follows", "desktop", 1000, 1000, false, Rule::FollowsYou, None).unwrap();
        assert!(renew(&dir, &key, "follows", "phone", 1000 + ALIVE + 1, 900, false, Rule::FollowsYou, None).unwrap().mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window and the command line ask the same (the second review,
    /// G10): a claim not renewed for two minutes, or closed, is no running
    /// window's; settled from when the invoices were taken on purpose, not
    /// from the claim's age; another computer's silence said.
    #[test]
    fn numbering_asks_the_claims_as_the_window_does() {
        let claim = |computer: &str, since: i64, renewed: i64, taken: i64| Claim { computer: computer.into(), name: computer.into(), since, renewed, until: renewed + ALIVE, taken, ..Claim::default() };
        let read_all = |_: &str, _: (u32, u64)| true;
        let now = 10_000;
        assert_eq!(may_number(&[claim("desk", 1000, now - 30, 0)], "desk", now, read_all), Numbering::Yes);
        assert_eq!(may_number(&[claim("desk", 1000, now - 3 * RENEWED_EVERY, 0)], "desk", now, read_all), Numbering::NotRunning, "no window renews it");
        assert_eq!(may_number(&[Claim { closed: true, ..claim("desk", 1000, now - 10, 0) }], "desk", now, read_all), Numbering::NotRunning, "closed");
        // Taken on purpose ten seconds ago, the laptop still holding them: settling, whatever the claim's age.
        let both = [claim("desk", 1000, now - 5, now - 10), claim("laptop", 2000, now - 20, 0)];
        assert_eq!(may_number(&both, "desk", now, read_all), Numbering::Settling);
        let silent = [claim("desk", 1000, now - 5, now - 200), claim("laptop", 2000, now - HEARD_WITHIN - 1, 0)];
        assert_eq!(may_number(&silent, "desk", now, read_all), Numbering::OthersSilent, "the laptop not heard from lately");
        assert_eq!(may_number(&both, "laptop", now, read_all), Numbering::Elsewhere("desk".into()));
    }

    /// 5 December 2026: a claim is written only when it says something the
    /// others must hear; every write changes the folder, and every other
    /// device lists it again for it.
    #[test]
    fn a_claim_is_written_only_when_it_says_something_new() {
        let dir = folder("rarely");
        let key = [6u8; 32];
        let file = folder_of(&dir, "rarely").join("desk.lease");
        let bytes = || std::fs::read(&file).unwrap();
        let renewal = |now: i64, active: i64, take: bool, wrote: Option<(u32, u64)>, series: Option<BTreeMap<String, u64>>| Renewal { now, active, take, rule: Rule::StaysPut, wrote, series, ..Renewal::default() };
        let t = 10_000;
        renew_with(&dir, &key, "rarely", "desk", renewal(t, t, false, Some((1, 1)), None)).unwrap();
        let first = bytes();
        // Each minute for nine minutes, you at it, nothing new: nothing written.
        for m in 1..10 {
            renew_with(&dir, &key, "rarely", "desk", renewal(t + m * 60, t + m * 60, false, Some((1, 1)), None)).unwrap();
            assert_eq!(bytes(), first, "minute {m}");
        }
        // Ten minutes on: renewed.
        renew_with(&dir, &key, "rarely", "desk", renewal(t + RENEWED_EVERY, t + RENEWED_EVERY, false, Some((1, 1)), None)).unwrap();
        let renewed = bytes();
        assert_ne!(renewed, first);
        assert_eq!(claims(&dir, &key, "rarely")[0].until, t + RENEWED_EVERY + ALIVE);
        // Records written: within a minute of the last renewal, not yet; a minute on, said.
        let t = t + RENEWED_EVERY;
        renew_with(&dir, &key, "rarely", "desk", renewal(t + 30, t, false, Some((1, 2)), None)).unwrap();
        assert_eq!(bytes(), renewed, "records said once a minute at most");
        renew_with(&dir, &key, "rarely", "desk", renewal(t + NEWS_RENEWED, t, false, Some((1, 2)), None)).unwrap();
        assert_eq!(claims(&dir, &key, "rarely")[0].wrote, Some((1, 2)));
        // A number raised: at once; the same number: nothing.
        let t = t + NEWS_RENEWED;
        let said = |n: u64| Some(BTreeMap::from([("A".to_string(), n)]));
        renew_with(&dir, &key, "rarely", "desk", renewal(t + 1, t, false, Some((1, 2)), said(4))).unwrap();
        assert_eq!(claims(&dir, &key, "rarely")[0].series, said(4).unwrap());
        let raised = bytes();
        renew_with(&dir, &key, "rarely", "desk", renewal(t + 2, t, false, Some((1, 2)), said(4))).unwrap();
        assert_eq!(bytes(), raised);
        // Taken on purpose: at once.
        renew_with(&dir, &key, "rarely", "desk", renewal(t + 3, t, true, Some((1, 2)), None)).unwrap();
        assert_eq!(claims(&dir, &key, "rarely")[0].taken, t + 3);
        // Closed, then renewed a moment later: open again at once.
        close(&dir, &key, "rarely", "desk", t + 4, Some((1, 2))).unwrap();
        renew_with(&dir, &key, "rarely", "desk", renewal(t + 5, t + 5, false, Some((1, 2)), None)).unwrap();
        assert!(!claims(&dir, &key, "rarely")[0].closed);
        // A clock set back: written at once, never "renewed" ahead of now.
        renew_with(&dir, &key, "rarely", "desk", renewal(t - 3_600, t, false, Some((1, 2)), None)).unwrap();
        assert_eq!(claims(&dir, &key, "rarely")[0].renewed, t - 3_600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two computers, each with its own copy of the folder, a sync app
    /// bringing the other's files a minute later; you go from one to the
    /// other at odd times for six hours; each renews its claim on the
    /// medicines at each minute's tick, as the window does. Never do both
    /// keep them, settled, at once; one keeps them again within two minutes
    /// of your moving; and at rest each writes its claim every ten minutes.
    #[test]
    fn two_computers_never_both_keep_the_medicines() {
        let base = folder("two");
        let (desk, laptop) = (base.join("desk"), base.join("laptop"));
        let key = [8u8; 32];
        let part = "two-computers";
        // What the other's sync app brings: the other's own claim, as written a minute ago.
        let bring = |from: &Path, to: &Path, id: &str| {
            let (src, dst) = (folder_of(from, part).join(format!("{id}.lease")), folder_of(to, part).join(format!("{id}.lease")));
            if let Ok(bytes) = std::fs::read(&src) {
                std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
                std::fs::write(&dst, bytes).unwrap();
            }
        };
        let written = |dir: &Path, id: &str| std::fs::read(folder_of(dir, part).join(format!("{id}.lease"))).ok();
        let start = 1_000_000;
        // Where you are each minute: a walk of odd lengths, 3 to 40 minutes.
        let mut seed: u64 = 7;
        let mut at_desk = true;
        let mut next_move = 0;
        let (mut desk_active, mut laptop_active) = (start, 0);
        let (mut writes, mut neither_run, mut longest_neither, mut moves) = (0, 0, 0, 0);
        let mut last = (None, None);
        for m in 0..360_i64 {
            let now = start + m * 60;
            if m == next_move {
                if m > 0 {
                    at_desk = !at_desk;
                    moves += 1;
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                next_move = m + 3 + (seed >> 33) as i64 % 38;
            }
            if at_desk { desk_active = now } else { laptop_active = now }
            bring(&desk, &laptop, "desk");
            bring(&laptop, &desk, "laptop");
            let d = renew(&desk, &key, part, "desk", now, desk_active, false, Rule::FollowsYou, None).unwrap();
            // The laptop opened two minutes after the desk (two opened in the same minute, neither seeing the other yet, both keep them a minute, as before).
            let l = if m >= 2 { renew(&laptop, &key, part, "laptop", now, laptop_active, false, Rule::FollowsYou, None).unwrap() } else { Keeper::default() };
            assert!(!(d.mine && d.settled && l.mine && l.settled), "minute {m}: both keep the medicines: {d:?} {l:?}");
            if (d.mine && d.settled) || (l.mine && l.settled) {
                neither_run = 0;
            } else {
                neither_run += 1;
                longest_neither = longest_neither.max(neither_run);
            }
            let now_written = (written(&desk, "desk"), written(&laptop, "laptop"));
            writes += usize::from(now_written.0 != last.0) + usize::from(now_written.1 != last.1);
            last = now_written;
        }
        assert!(moves >= 10, "{moves} moves");
        assert!(longest_neither <= 2, "nobody kept them for {longest_neither} minutes in a row");
        // Six hours: two computers at rest would write 2 × 36; each move writes one more.
        assert!(writes <= 2 * 37 + moves, "{writes} writes for {moves} moves in six hours (each minute before: 720)");
        eprintln!("two computers, six hours, {moves} moves: {writes} claims written (720 before), nobody keeping for {longest_neither} minute(s) at most");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A computer asleep past its claim's life, the other keeping the
    /// medicines meanwhile: woken, and you at it, it keeps them again, but
    /// acts only once settled, never at once as if it had kept them through
    /// its sleep; its `since` says it kept them from its waking.
    #[test]
    fn a_computer_waking_after_its_claim_lapsed_settles_anew() {
        let dir = folder("wake");
        let key = [3u8; 32];
        let part = "wake";
        let t = 50_000;
        // The desk keeps them, settled, the laptop beside it.
        renew(&dir, &key, part, "laptop", t, t - 600, false, Rule::FollowsYou, None).unwrap();
        renew(&dir, &key, part, "desk", t, t, false, Rule::FollowsYou, None).unwrap();
        let desk = renew(&dir, &key, part, "desk", t + SETTLING, t + SETTLING, false, Rule::FollowsYou, None).unwrap();
        assert!(desk.mine && desk.settled, "{desk:?}");
        // Asleep: no tick of the desk for 31 minutes; the laptop takes them once the desk's claim lapsed.
        let slept = t + SETTLING + ALIVE + 60;
        let laptop = renew(&dir, &key, part, "laptop", slept, t - 600, false, Rule::FollowsYou, None).unwrap();
        assert!(laptop.mine && laptop.settled, "{laptop:?}");
        // Awake, you at it: the desk keeps them again, settling first.
        let woken = slept + 30;
        let desk = renew(&dir, &key, part, "desk", woken, woken, false, Rule::FollowsYou, None).unwrap();
        assert!(desk.mine && !desk.settled, "acts only once the laptop can know: {desk:?}");
        assert_eq!(desk.since, woken, "kept from its waking, not through its sleep");
        let desk = renew(&dir, &key, part, "desk", woken + SETTLING, woken + SETTLING, false, Rule::FollowsYou, None).unwrap();
        assert!(desk.mine && desk.settled, "{desk:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A computer gone without a word (a crash, its sync stopped): its claim
    /// lapses after its half hour, and the other takes the medicines over,
    /// as before.
    #[test]
    fn a_claim_not_renewed_is_taken_over_once_it_lapsed() {
        let dir = folder("lapse");
        let key = [2u8; 32];
        renew(&dir, &key, "lapse", "desk", 1000, 1000, false, Rule::FollowsYou, None).unwrap();
        let laptop = renew(&dir, &key, "lapse", "laptop", 1000 + ALIVE - 1, 900, false, Rule::FollowsYou, None).unwrap();
        assert!(!laptop.mine, "the desk's claim still alive");
        let laptop = renew(&dir, &key, "lapse", "laptop", 1000 + ALIVE, 900, false, Rule::FollowsYou, None).unwrap();
        assert!(laptop.mine && laptop.settled, "lapsed: the laptop alone keeps them, at once: {laptop:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
