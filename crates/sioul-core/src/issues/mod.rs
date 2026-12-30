// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What does not work and needs fixing: the list of Sioul's warnings and
//! errors (docs/issues.md).
//!
//! - **An issue is a state, not a line**: one entry per cause (the part of
//!   Sioul, the code, the account or the host, what was tried, the answer),
//!   counted, with when it began and was last seen. The same failure at every
//!   round is one entry. It closes by itself when the same thing goes
//!   (`Issues::went`, `Issues::stated`), or when its account or its extension
//!   is removed (`Issues::off`).
//! - **Nothing is copied here that has its own place**: what did not reach
//!   its server (`refused`), a server's waits and refused logins, an
//!   extension's problem and the crash reports are read where they are
//!   (`sioul_sync::issues`). This module keeps what had no place.
//! - **Kept sealed** (`<state>/issues/open.toml`): it holds an account's
//!   address, its server and the server's answer, so that whoever looks into
//!   an issue has what it takes. Never a password, a token, a query, nor the
//!   content or the title of anything (`words`). Where the profile is not
//!   sealed, an entry is kept in its private form (`Issue::private`): the
//!   same issue without those details.
//! - **Filing one waits for nothing** (`Issues`): the callers send on a
//!   bounded queue, and one thread per process writes the file (`keeper`).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod keeper;
pub mod words;

pub use keeper::Issues;

#[cfg(test)]
mod tests;

/// The file's format. A newer one is read by its fields' names, each unknown one passed over.
pub const FORMAT: u32 = 1;

/// The most open entries kept (those not shown yet among them), and the most closed.
pub const MOST_OPEN: usize = 64;
pub const MOST_CLOSED: usize = 64;
/// The most open entries of one scope (an account, a host, an extension) in
/// one part: past it, its own are counted together, and no other's is pushed out.
pub const MOST_OF_ONE: usize = 16;
/// The same for one extension: its code is not Sioul's.
pub const MOST_OF_AN_EXTENSION: usize = 8;
/// The addresses an entry keeps of what it touches; the count says them all.
pub const MOST_TOUCHES: usize = 8;
/// The different answers kept beside the last one.
pub const MOST_SAMPLES: usize = 3;
/// A closed entry is kept this long.
pub const KEPT_CLOSED: i64 = 30 * DAY;
/// The file's most bytes.
pub const MOST_BYTES: usize = if cfg!(target_os = "android") { 64 << 10 } else { 128 << 10 };

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// The part of Sioul an issue is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Accounts of mail.
    Mail,
    /// Calendars and lists of tasks.
    Calendars,
    /// Address books.
    Contacts,
    /// Notes, papers and letters kept as files on a server.
    Files,
    /// The folder the person's devices share.
    Sharing,
    /// An extension.
    Extension,
    /// Health: a code and a count, never a word.
    Health,
    /// Sioul itself; a part a newer Sioul names reads as this one.
    #[default]
    #[serde(other)]
    Sioul,
}

impl Part {
    pub const ALL: [Part; 8] = [Part::Mail, Part::Calendars, Part::Contacts, Part::Files, Part::Sharing, Part::Extension, Part::Health, Part::Sioul];

    /// Its word, as the file, the command line and the agents' tool say it.
    pub fn word(self) -> &'static str {
        match self {
            Part::Mail => "mail",
            Part::Calendars => "calendars",
            Part::Contacts => "contacts",
            Part::Files => "files",
            Part::Sharing => "sharing",
            Part::Extension => "extension",
            Part::Health => "health",
            Part::Sioul => "sioul",
        }
    }

    pub fn of_word(word: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// How much it matters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Sioul goes on, and tries again by itself.
    #[default]
    Warning,
    /// Something did not happen, and will not without a change.
    Error,
}

impl Severity {
    pub fn word(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// Where an entry stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Met, not yet for long enough to be listed (`Patience`).
    #[default]
    Pending,
    Open,
    Closed,
}

/// Whose words an entry holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    #[default]
    Sioul,
    Server,
    Extension,
}

impl From {
    pub fn word(self) -> &'static str {
        match self {
            From::Sioul => "sioul",
            From::Server => "server",
            From::Extension => "extension",
        }
    }
}

/// How long a failure lasts before it is an issue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Patience {
    /// At once: a refusal, an error that trying again does not help.
    #[default]
    None,
    /// The network: three rounds in a row over half an hour. A tunnel is no issue.
    Network,
    /// A wait the server asked for: past a day.
    Day,
}

impl Patience {
    fn over(self, issue: &Issue) -> bool {
        match self {
            Patience::None => true,
            Patience::Network => issue.run >= 3 && issue.last - issue.since >= 30 * MINUTE,
            Patience::Day => issue.last - issue.since >= DAY,
        }
    }
}

/// What must never be kept, in any form: found by its value in what a
/// failure says (`words::secrets_out`). Never printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secrets(Vec<String>);

impl Secrets {
    pub fn of(secrets: impl IntoIterator<Item = String>) -> Secrets {
        Secrets(secrets.into_iter().filter(|s| !s.trim().is_empty()).collect())
    }
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} hidden", self.0.len())
    }
}

/// One failure, as the place where it stops travelling says it. What it says
/// is cleared by the thread that keeps it (`words`), never by the caller.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub part: Part,
    /// A word of Sioul's, a message's id where one says it (`sync-error-login`).
    pub code: String,
    /// What was tried: `fetch`, `send`, `list`, `sign-in`, `exchange`, `refresh`…
    pub op: String,
    /// The account's id, "" when it is no account's.
    pub account: String,
    /// The server's name, and its port when it is known.
    pub host: String,
    /// The extension's id.
    pub extension: String,
    /// Its version, for an extension.
    pub version: String,
    pub severity: Severity,
    pub patience: Patience,
    /// The server's status, 0 when no answer came.
    pub status: u16,
    pub from: From,
    pub words: String,
    /// The request: its method and its address (its query is taken out).
    pub request: String,
    /// The login or the address the account signs in with.
    pub login: String,
    /// How it signs in: `password`, `oauth`, `certificate`…
    pub sign_in: String,
    /// How the connection is secured: `tls`, `starttls`, `none`.
    pub security: String,
    /// The mail folder's, the calendar's or the address book's name.
    pub place: String,
    /// Addresses of what it touches (`sioul:task/…`), or files' paths in Sioul's folders.
    pub touches: Vec<String>,
    /// How many things it touches, when it is more than `touches` holds.
    pub touches_count: u64,
    /// Whether Sioul tries again by itself, and when (Unix seconds, 0 at the next round).
    pub retries: bool,
    pub next: i64,
    pub secrets: Secrets,
}

/// One issue. Its times are in Unix milliseconds: no two failures of one
/// process have the same (`Issues`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Issue {
    /// The same on every device: 12 digits made from its cause (`id_of`).
    pub id: String,
    pub part: Part,
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub op: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub account: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub host: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub extension: String,
    /// The extension's version.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
    pub severity: Severity,
    pub state: State,
    pub first: i64,
    pub last: i64,
    /// Since when it fails without having gone, and how many times.
    pub since: i64,
    pub run: u64,
    /// When it went; 0 while it is open.
    #[serde(skip_serializing_if = "is_zero")]
    pub closed: i64,
    pub count: u64,
    #[serde(skip_serializing_if = "is_none")]
    pub status: u16,
    pub from: From,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub request: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub login: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sign_in: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub security: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<String>,
    /// How many things it touched at its last failure.
    #[serde(skip_serializing_if = "is_nothing")]
    pub touches_count: u64,
    pub retries: bool,
    /// Not tried before then (Unix seconds); 0 at the next round.
    #[serde(skip_serializing_if = "is_zero")]
    pub next: i64,
    /// How many of its things are kept on this device alone.
    #[serde(skip_serializing_if = "is_nothing")]
    pub held: u64,
    /// Other answers of the same cause, the newest last.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub samples: Vec<String>,
    /// The program that met it: `window`, `steps`, `cli`…
    #[serde(skip_serializing_if = "String::is_empty")]
    pub process: String,
    /// Sioul's version and commit at its last failure.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sioul: String,
    /// Where the fact is kept: "" in this list, else `refused`, `hosts`, `extension`, `crash`, `devices`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub home: String,
    /// Whether its details were left out (`Issue::private`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // Serde's shape.
fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_none(n: &u16) -> bool {
    *n == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_nothing(n: &u64) -> bool {
    *n == 0
}

/// An issue's id: twelve digits of the SHA-256 of its cause. No device and
/// no thing in it: one cause has one id on every device, however many things
/// it stops. `said` is the words as others may read them (`words::for_others`).
pub fn id_of(part: Part, code: &str, scope: &str, op: &str, status: u16, said: &str) -> String {
    let mut hash = Sha256::new();
    for field in [part.word(), code, scope, op, &status.to_string(), &words::norm(said)] {
        hash.update(field.as_bytes());
        hash.update([0]);
    }
    hash.finalize().iter().take(6).fold(String::new(), |id, b| id + &format!("{b:02x}"))
}

/// What closes together: a part, whose it is, and what was tried.
fn cause_of(part: Part, scope: &str, op: &str) -> String {
    format!("{}/{scope}/{op}", part.word())
}

impl Issue {
    /// A failure as it is kept, cleared of what must not be (`words`).
    /// Health keeps its code and its count.
    pub fn of(report: Report, at: i64, process: &str) -> Issue {
        let Report { part, code, op, account, host, extension, version, severity, patience: _, status, from, words, request, login, sign_in, security, place, touches, touches_count, retries, next, secrets } = report;
        let health = part == Part::Health;
        let text = |text: &str, most: usize| if health { String::new() } else { words::kept(text, &secrets.0, most) };
        let said = text(&words, words::MOST);
        let login = text(&login, 200);
        let host = words::host(&host);
        let count = touches_count.max(touches.len() as u64);
        let mut issue = Issue {
            part,
            code: words::kept(&code, &secrets.0, 120),
            op,
            account,
            host,
            extension,
            version: words::kept(&version, &secrets.0, 40),
            severity,
            state: State::Pending,
            first: at,
            last: at,
            since: at,
            run: 1,
            count: 1,
            status,
            from,
            request: if health { String::new() } else { words::request(&request, &secrets.0) },
            place: text(&place, 200),
            touches: if health { Vec::new() } else { touches.iter().take(MOST_TOUCHES).map(|t| words::one_line(t, 300)).collect() },
            touches_count: count,
            retries,
            next,
            process: process.to_string(),
            sioul: crate::build::DESCRIBED.to_string(),
            words: said,
            login,
            sign_in,
            security,
            ..Issue::default()
        };
        issue.id = issue.own_id();
        issue
    }

    /// Its id, from its cause. What an extension files is one by its code,
    /// whatever its words say this time.
    pub fn own_id(&self) -> String {
        if self.part == Part::Extension && self.code.contains(':') {
            return id_of(self.part, &self.code, self.scope(), &self.op, 0, "");
        }
        id_of(self.part, &self.code, self.scope(), &self.op, self.status, &words::for_others(&self.words, &self.hidden()))
    }

    /// Whose it is: its extension, else its account, else its host.
    pub fn scope(&self) -> &str {
        [&self.extension, &self.account, &self.host].into_iter().find(|s| !s.is_empty()).map_or("", String::as_str)
    }

    fn cause(&self) -> String {
        cause_of(self.part, self.scope(), &self.op)
    }

    /// The words of its own that others must not read in the server's.
    fn hidden(&self) -> Vec<&str> {
        let host = self.host.rsplit_once(':').map_or(self.host.as_str(), |(name, port)| if port.bytes().all(|b| b.is_ascii_digit()) { name } else { &self.host });
        [self.login.as_str(), self.login.split('@').next().unwrap_or_default(), host, self.place.as_str()].into_iter().filter(|s| s.chars().count() >= 3).collect()
    }

    /// The same issue without its details: no login, no address of a person,
    /// no name, no file's path, the server's words cleared as the crash log's
    /// are. The account's id and its server's name stay.
    #[must_use]
    pub fn private(mut self) -> Issue {
        if self.private {
            return self;
        }
        let hidden: Vec<String> = self.hidden().into_iter().filter(|h| !self.host.starts_with(h)).map(str::to_string).collect();
        let hidden: Vec<&str> = hidden.iter().map(String::as_str).collect();
        self.words = words::for_others(&self.words, &hidden);
        self.samples = self.samples.iter().map(|s| words::for_others(s, &hidden)).collect();
        self.request = self.request.split(' ').next().filter(|m| m.bytes().all(|b| b.is_ascii_uppercase())).unwrap_or_default().to_string();
        self.login = String::new();
        self.place = String::new();
        self.touches.retain(|t| words::names_nothing(t));
        self.private = true;
        self
    }

    /// The most addresses its scope may keep open at once.
    fn most_of_its_scope(&self) -> usize {
        if self.part == Part::Extension { MOST_OF_AN_EXTENSION } else { MOST_OF_ONE }
    }

    /// The same cause met again: counted, its last answer kept. A failure
    /// older than its last success only counts; a newer one begins a new run.
    fn again(&mut self, new: Issue) {
        self.count += new.count;
        self.first = self.first.min(new.first);
        let after = new.last > self.closed;
        if after {
            if self.run == 0 {
                self.since = new.since.max(self.closed + 1);
            }
            self.run += new.count;
        }
        if new.last < self.last {
            return;
        }
        if new.words != self.words && !self.words.is_empty() {
            self.samples.retain(|s| *s != self.words && *s != new.words);
            self.samples.push(words::one_line(&self.words, words::SAMPLE));
            let over = self.samples.len().saturating_sub(MOST_SAMPLES);
            self.samples.drain(..over);
        }
        let old = std::mem::take(self);
        *self = Issue { id: old.id, state: old.state, first: old.first, since: old.since, run: old.run, closed: old.closed, count: old.count, samples: old.samples, ..new };
    }

    /// It went at `at`, unless it failed since: closed; one never listed is
    /// forgotten (`List::bound`).
    fn went(&mut self, at: i64) {
        if self.last <= at && self.run > 0 {
            if self.state != State::Pending {
                self.state = State::Closed;
            }
            self.closed = at;
            self.run = 0;
        }
    }

    /// What a reader would see change: the list is written when it does.
    fn face(&self) -> (State, Severity, &str, &str, bool, u64, u64, i64) {
        let count = [1, 2, 3, 10, 30, 100, 300, 1000, 10_000, 100_000].into_iter().filter(|n| self.count >= *n).count() as u64;
        // Not listed yet, each round counts: a phone's step ends between two.
        let run = if self.state == State::Open { 0 } else { self.run };
        (self.state, self.severity, &self.words, &self.code, self.private, self.touches_count, count * 1000 + run.min(999), self.last / HOUR)
    }
}

/// What the keeper is told, one per call of the handle, cleared.
#[derive(Debug, Clone)]
pub(crate) enum Event {
    Failed(Box<Issue>, Patience),
    /// The same thing went.
    Went { cause: String, at: i64 },
    /// A round said all that fails (`ids`, filed beside it): what it no longer says went.
    Stated { cause: String, ids: Vec<String>, at: i64 },
    /// The account or the extension is gone.
    Off { scope: String, at: i64 },
}

impl Event {
    fn at(&self) -> i64 {
        match self {
            Event::Failed(issue, _) => issue.last,
            Event::Went { at, .. } | Event::Stated { at, .. } | Event::Off { at, .. } => *at,
        }
    }
}

/// This device's own list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub format: u32,
    /// Failures lost because the queue was full, and since when: the list
    /// says "at least".
    #[serde(skip_serializing_if = "is_nothing")]
    pub dropped: u64,
    /// Failures counted here alone, their list full (`MOST_OPEN`, `MOST_OF_ONE`).
    #[serde(skip_serializing_if = "is_nothing")]
    pub more: u64,
    /// When either last grew: both are forgotten with the closed ones.
    #[serde(skip_serializing_if = "is_zero")]
    pub lost: i64,
    #[serde(rename = "issue")]
    pub issues: Vec<Issue>,
}

impl List {
    /// Where it is kept, from the state folder: a folder of its own, so that
    /// only its own writers wait on its lock.
    pub fn path(state: &Path) -> PathBuf {
        state.join("issues").join("open.toml")
    }

    /// As kept; empty when there is none.
    ///
    /// # Errors
    /// The file is there and cannot be read: never taken for an empty list.
    pub fn load(path: &Path) -> Result<List, String> {
        crate::filelock::load_to_write(path)
    }

    pub fn get(&self, id: &str) -> Option<&Issue> {
        self.issues.iter().find(|i| i.id == id)
    }

    /// Those listed: open, or closed not long ago; never those that do not last yet.
    pub fn listed(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|i| i.state != State::Pending)
    }

    /// Events applied in the order they happened, whatever the order they came in.
    pub(crate) fn apply(&mut self, mut events: Vec<Event>) {
        events.sort_by_key(Event::at);
        for event in events {
            match event {
                Event::Failed(issue, patience) => self.failed(*issue, patience),
                Event::Went { cause, at } => self.issues.iter_mut().filter(|i| i.cause() == cause).for_each(|i| i.went(at)),
                Event::Stated { cause, ids, at } => self.issues.iter_mut().filter(|i| i.cause() == cause && !ids.contains(&i.id)).for_each(|i| i.went(at)),
                Event::Off { scope, at } => self.issues.iter_mut().filter(|i| i.account == scope || i.extension == scope).for_each(|i| i.went(at)),
            }
        }
    }

    fn failed(&mut self, issue: Issue, patience: Patience) {
        let at = match self.issues.iter().position(|i| i.id == issue.id) {
            Some(at) => {
                self.issues[at].again(issue);
                at
            }
            None => {
                let of_its = self.issues.iter().filter(|i| i.state != State::Closed && i.part == issue.part && i.scope() == issue.scope()).count();
                if of_its >= issue.most_of_its_scope() {
                    self.count_more(issue.count, issue.last);
                    return;
                }
                self.issues.push(issue);
                self.issues.len() - 1
            }
        };
        let issue = &mut self.issues[at];
        if issue.last > issue.closed && issue.state != State::Open && patience.over(issue) {
            issue.state = State::Open;
            issue.closed = 0;
        }
    }

    fn count_more(&mut self, count: u64, at: i64) {
        self.more += count;
        self.lost = self.lost.max(at);
    }

    /// Its bounds held at `now`: the closed ones a month old, then the oldest
    /// closed, then the oldest warnings of whoever has the most.
    pub(crate) fn bound(&mut self, now: i64) {
        self.issues.retain(|i| match i.state {
            // One that went before it lasted was never an issue.
            State::Pending => i.run > 0 && now - i.last < KEPT_CLOSED,
            State::Open => true,
            State::Closed => now - i.closed.max(i.last) < KEPT_CLOSED,
        });
        if self.lost > 0 && now - self.lost >= KEPT_CLOSED {
            (self.dropped, self.more, self.lost) = (0, 0, 0);
        }
        while self.issues.iter().filter(|i| i.state == State::Closed).count() > MOST_CLOSED {
            self.forget_oldest_closed();
        }
        while self.issues.iter().filter(|i| i.state != State::Closed).count() > MOST_OPEN {
            self.fold_one();
        }
        while self.bytes() > MOST_BYTES {
            if self.issues.iter().any(|i| i.state == State::Closed) {
                self.forget_oldest_closed();
            } else if self.issues.iter().any(|i| !i.samples.is_empty()) {
                self.issues.iter_mut().for_each(|i| i.samples.clear());
            } else if self.issues.is_empty() {
                break;
            } else {
                self.fold_one();
            }
        }
    }

    fn bytes(&self) -> usize {
        toml::to_string(self).map_or(0, |t| t.len())
    }

    fn forget_oldest_closed(&mut self) {
        let oldest = self.issues.iter().enumerate().filter(|(_, i)| i.state == State::Closed).min_by_key(|(_, i)| i.closed).map(|(at, _)| at);
        if let Some(at) = oldest {
            self.issues.remove(at);
        }
    }

    fn fold_one(&mut self) {
        let mut of: BTreeMap<(Part, String), usize> = BTreeMap::new();
        for issue in self.issues.iter().filter(|i| i.state != State::Closed) {
            *of.entry((issue.part, issue.scope().to_string())).or_default() += 1;
        }
        let oldest = self
            .issues
            .iter()
            .enumerate()
            .filter(|(_, i)| i.state != State::Closed)
            .min_by_key(|(_, i)| (std::cmp::Reverse(of.get(&(i.part, i.scope().to_string())).copied()), i.severity, i.last))
            .map(|(at, _)| at);
        if let Some(at) = oldest {
            let gone = self.issues.remove(at);
            self.count_more(gone.count, gone.last);
        }
    }

    /// Whether a reader would see another list than `other`.
    pub(crate) fn differs(&self, other: &List) -> bool {
        self.dropped != other.dropped
            || (self.more == 0) != (other.more == 0)
            || self.more >= other.more.saturating_mul(2).max(1) && self.more != other.more
            || self.issues.len() != other.issues.len()
            || self.issues.iter().any(|i| other.get(&i.id).is_none_or(|o| i.face() != o.face()))
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        crate::filelock::replace(path, text.as_bytes()).map_err(fail)
    }
}
