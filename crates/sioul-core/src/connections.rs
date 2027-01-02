// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The connection log (docs/connections.md): what left this device, for
//! whom, and how it went. Each network door of Sioul's programs
//! (`tests/network-doors.txt`) writes here one line for a request, or one for
//! a regular round (`Round`: a step of the sharing, a calendars' round, a
//! session with a mail server), its requests counted by kind; a failure
//! always has a line of its own.
//!
//! - **Where**: `connections/connections.jsonl` in the state folder, one JSON
//!   line each, sealed with the store where the profile is sealed, readable by
//!   you alone (0600), never shared. Past `MOST_BYTES` it becomes
//!   `connections.old.jsonl`, in the place of the one before.
//! - **Never written**: a password, a token, a header's value, an address's
//!   path or query, the words of a message. The host alone. The words typed
//!   to look something up (a place, an address) are, since they are what left
//!   (`Line::sent`); in a profile not sealed they are not, nor the login, nor
//!   the server's words (`Line::private`).
//! - **It never stops a request**: a line is handed to one thread that writes
//!   them in their order (`Log::write`), and a request never waits for it. One
//!   that cannot be written, or that finds `WAITING` others before it, is
//!   dropped. A program that ends waits for the last ones (`Settled`), and so
//!   does a reader (`Log::rows`), `SETTLED_WITHIN` at most.

use crate::i18n::{self, Translator};
use crate::issues::words;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The shape of a line, raised when it changes: a line of a later one is passed over.
pub const FORMAT: u32 = 1;
/// The log's size, past which it is set beside and begun again: about a week of steady use.
pub const MOST_BYTES: u64 = if cfg!(target_os = "android") { 1 << 20 } else { 4 << 20 };
/// The names a line keeps of what was asked of the DNS, and the characters of what was typed or said.
const MOST_NAMES: usize = 40;
const MOST_WORDS: usize = 200;
/// The rows shown when the status line is clicked.
pub const SHOWN: usize = 20;

/// One line: a request, a round of them, or a failure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub v: u32,
    /// When it began (Unix milliseconds), and how long it took.
    pub at: i64,
    pub ms: u64,
    /// The part of Sioul that asked (`PARTS`).
    pub part: String,
    /// For whom: an account's login, an extension's id; "" for no one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub whose: String,
    /// The server asked, its port when it is not HTTPS's.
    pub host: String,
    /// The server that answered, when a redirect led to another.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    /// What was asked, by kind: `PROPFIND` 1, `GET` 3.
    pub how: BTreeMap<String, u32>,
    /// The bytes sent and received, bodies alone; 0 when not known.
    #[serde(skip_serializing_if = "is_zero")]
    pub up: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub down: u64,
    /// The answer's status, for one request; 0 for none.
    #[serde(skip_serializing_if = "is_none")]
    pub status: u16,
    /// Why it failed, a word of `ERRORS`; "" when it went through.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub err: String,
    /// The error in its library's or its server's words, without a secret.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// The words typed that left, for what looks something up.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sent: String,
    /// The names asked of the DNS, `MOST_NAMES` at most.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// An AI's model, and the tokens it read and wrote.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub tokens_in: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub tokens_out: u64,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_none(n: &u16) -> bool {
    *n == 0
}

/// Every part that asks: its name and what it carries are the messages
/// `connection-part-…` and `connection-carries-…`.
pub const PARTS: [&str; 32] = [
    "mail",
    "mail-search",
    "mail-watch",
    "mail-training",
    "sending",
    "calendars-contacts",
    "calendars",
    "tasks-google",
    "sharing",
    "files",
    "sign-in",
    "sign-in-page",
    "discovery",
    "sender-checks",
    "vault",
    "extensions",
    "store",
    "icons",
    "faces",
    "mail-pictures",
    "photo",
    "feeds",
    "unsubscribe",
    "weather",
    "map-tiles",
    "places",
    "products",
    "medicine-names",
    "keys",
    "shield-ai",
    "site-check",
    "antivirus",
];

/// Every reason of a failure: the messages `connection-error-…`.
pub const ERRORS: [&str; 13] = ["timeout", "dns", "refused", "network", "tls", "login", "status", "size", "not-public", "https-only", "elsewhere", "server", "not-sent"];

impl Line {
    /// A line of `part`, begun now.
    pub fn new(part: &str) -> Line {
        Line { v: FORMAT, at: now(), part: part.to_string(), ..Line::default() }
    }

    /// Its duration: from `started` to now.
    pub fn since(mut self, started: Instant) -> Line {
        self.ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self
    }

    /// Asked once this way: a method, `IMAP`, `SMTP`, `TLS`…
    pub fn asked(mut self, how: &str) -> Line {
        *self.how.entry(how.to_string()).or_default() += 1;
        self
    }

    pub fn at_host(mut self, host: &str) -> Line {
        self.host = words::host(host);
        self
    }

    pub fn of(mut self, whose: &str) -> Line {
        self.whose = whose.to_string();
        self
    }

    /// It failed: a word of `ERRORS`, and what was said, `secrets` taken out.
    pub fn failed(mut self, err: &str, detail: &str, secrets: &[String]) -> Line {
        self.err = err.to_string();
        // The addresses first: one with its secret hidden no longer reads as one, and would stay.
        self.detail = words::kept(&without_addresses(detail), secrets, MOST_WORDS);
        self
    }

    /// How many requests it holds.
    pub fn requests(&self) -> u32 {
        self.how.values().sum()
    }

    /// As it is written where the profile is not sealed: no word typed, no
    /// login, no name, nothing a server said. An extension's id is no one's.
    fn private(mut self) -> Line {
        if self.part != "extensions" {
            self.whose.clear();
        }
        self.sent.clear();
        self.names.clear();
        self.detail.clear();
        self
    }
}

/// Each address in `text` cut to its host: an error quotes the address it
/// was asked, which may be a secret (a private calendar's, a list's).
fn without_addresses(text: &str) -> String {
    let word = |word: &str| match word.find("://") {
        Some(at) => {
            let start = word[..at].rfind(|c: char| !c.is_ascii_alphanumeric()).map_or(0, |i| i + 1);
            let end = word[at..].find(['"', '\'', '<', '>', ')', ']', ',']).map_or(word.len(), |i| at + i);
            let end = start + word[start..end].trim_end_matches([':', ';', '.']).len();
            format!("{}{}{}", &word[..start], words::host(&word[start..end]), &word[end..])
        }
        None => word.to_string(),
    };
    text.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// The words the parameters `names` of an address's query ask, as a line
/// keeps them: decoded, on one line, cut.
pub fn words_asked(query: &str, names: &[&str]) -> String {
    let asked = query.split('&').filter_map(|pair| pair.split_once('=')).filter(|(name, _)| names.contains(name)).map(|(_, value)| crate::contacts::percent_decoded(&value.replace('+', " "))).collect::<Vec<_>>().join(", ");
    words::one_line(&asked, MOST_WORDS)
}

/// The lines that wait to be written, past which one more is dropped.
const WAITING: usize = 2000;
/// The longest a program's end, or a reader, waits for the lines given before.
const SETTLED_WITHIN: Duration = Duration::from_secs(2);

/// What the writer's thread is given.
enum Given {
    Line(Log, Box<Line>),
    /// Every line given before is written: said back.
    Reached(SyncSender<()>),
}

static WRITER: Mutex<Option<SyncSender<Given>>> = Mutex::new(None);

/// `given` to the writer's thread, begun at the first; whether it took it.
fn give(given: Given) -> bool {
    let mut writer = WRITER.lock().unwrap_or_else(PoisonError::into_inner);
    let given = match writer.as_ref() {
        None => given,
        Some(to) => match to.try_send(given) {
            Ok(()) => return true,
            Err(TrySendError::Full(_)) => return false,
            // Ended by a panic: begun again.
            Err(TrySendError::Disconnected(given)) => given,
        },
    };
    let (to, from) = sync_channel(WAITING);
    let taken = to.try_send(given).is_ok();
    let begun = crate::thread_names::try_spawn_named("connections", move || write_all(&from)).is_ok();
    *writer = begun.then_some(to);
    begun && taken
}

fn write_all(from: &Receiver<Given>) {
    for given in from {
        match given {
            Given::Line(log, line) => log.write_within(*line, MOST_BYTES),
            Given::Reached(back) => drop(back.try_send(())),
        }
    }
}

/// The lines given so far written, or `SETTLED_WITHIN` gone by.
pub fn settle() {
    if WRITER.lock().unwrap_or_else(PoisonError::into_inner).is_none() {
        return;
    }
    let (back, reached) = sync_channel(1);
    let until = Instant::now() + SETTLED_WITHIN;
    while !give(Given::Reached(back.clone())) {
        if Instant::now() >= until {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = reached.recv_timeout(until.saturating_duration_since(Instant::now()));
}

/// Held for as long as a program, or a phone's step, runs: dropped, the last lines are written.
pub struct Settled;

impl Drop for Settled {
    fn drop(&mut self) {
        settle();
    }
}

/// The log under a state folder.
#[derive(Clone, Debug)]
pub struct Log(PathBuf);

impl Log {
    /// The log under `state`.
    pub fn under(state: &Path) -> Log {
        Log(state.join("connections").join("connections.jsonl"))
    }

    /// This device's.
    pub fn here() -> Log {
        Log::under(&crate::config::state_dir())
    }

    fn older(&self) -> PathBuf {
        self.0.with_extension("old.jsonl")
    }

    /// One line added, by the writer's thread. One that cannot be written is
    /// dropped: a request never waits for its log, nor fails by it.
    pub fn write(&self, line: Line) {
        give(Given::Line(self.clone(), Box::new(line)));
    }

    fn write_within(&self, line: Line, most: u64) {
        let sealed = crate::files::is_sealed(&self.0);
        let line = if sealed { line } else { line.private() };
        self.only_private(sealed);
        let Ok(text) = serde_json::to_string(&line) else { return };
        if crate::files::metadata(&self.0).is_ok_and(|m| m.len() > most) {
            self.turn(most);
        }
        let _ = self.append(&text);
    }

    /// The profile put back in clear: the lines written while it was sealed lose what they held.
    /// Looked at once in a process, and again after each sealing; at the next line too while a
    /// file could not be read or written.
    fn only_private(&self, sealed: bool) {
        static LOOKED: std::sync::Mutex<std::collections::BTreeSet<PathBuf>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
        {
            let mut looked = LOOKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if sealed {
                looked.remove(&self.0);
                return;
            }
            if looked.contains(&self.0) {
                return;
            }
        }
        let cleaned: Result<(), String> = crate::filelock::with_lock(&self.0, || {
            for path in [self.0.clone(), self.older()] {
                let text = match crate::files::read(&path) {
                    Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e.to_string()),
                };
                // A line that does not read, or of a later form, may hold anything: it goes.
                let kept: String = text.lines().filter_map(|l| serde_json::from_str::<Line>(l).ok()).filter(|l| l.v == FORMAT).filter_map(|l| serde_json::to_string(&l.private()).ok()).map(|l| l + "\n").collect();
                if kept != text {
                    crate::filelock::replace(&path, kept.as_bytes()).map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        });
        if cleaned.is_ok() {
            LOOKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(self.0.clone());
        }
    }

    /// The log set beside, in the place of the one before, unless another program just did.
    fn turn(&self, most: u64) {
        let _: Result<(), String> = crate::filelock::with_lock(&self.0, || {
            if crate::files::metadata(&self.0).is_ok_and(|m| m.len() > most) {
                crate::files::rename(&self.0, self.older()).map_err(|e| e.to_string())?;
            }
            Ok(())
        });
    }

    /// One write on a file opened to append: two programs never mix their lines.
    fn append(&self, text: &str) -> std::io::Result<()> {
        if let Some(folder) = self.0.parent() {
            crate::files::create_dir_all(folder)?;
        }
        let mut options = crate::files::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        options.mode(0o600);
        options.open(&self.0)?.write_all(format!("{text}\n").as_bytes())
    }

    /// Its lines, the oldest first; the file before too when `more` says so
    /// of those of the first. One that does not read is passed over.
    fn lines(&self, more: impl Fn(&[Line]) -> bool) -> Vec<Line> {
        let read = |path: &Path| -> Vec<Line> { crate::files::read_lines(path).ok().flatten().map(|r| r.lines).unwrap_or_default().iter().filter_map(|l| serde_json::from_str::<Line>(l).ok()).filter(|l| l.v == FORMAT).collect() };
        let mut lines = read(&self.0);
        if more(&lines) {
            let mut all = read(&self.older());
            all.append(&mut lines);
            lines = all;
        }
        lines.sort_by_key(|l| l.at);
        lines
    }

    /// The rows asked, the newest first: lines that follow each other and
    /// differ only by their time and sizes made one, never a failure.
    pub fn rows(&self, asked: &Asked) -> Vec<Row> {
        settle();
        let older_too = |lines: &[Line]| lines.first().is_none_or(|l| l.at > asked.since) && folded(lines, asked).len() < asked.most;
        let mut rows = folded(&self.lines(older_too), asked);
        rows.truncate(asked.most);
        rows
    }
}

/// What to read of the log.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    /// The rows given, at most.
    pub most: usize,
    /// From this time on (Unix milliseconds); 0 for all.
    pub since: i64,
    /// One part (`PARTS`), the hosts holding these letters, the failures alone.
    pub part: String,
    pub host: String,
    pub failed: bool,
}

impl Asked {
    fn wants(&self, line: &Line) -> bool {
        let host = self.host.to_lowercase();
        line.at >= self.since
            && (self.part.is_empty() || line.part == self.part)
            && (host.is_empty() || line.host.to_lowercase().contains(&host) || line.to.to_lowercase().contains(&host))
            && (!self.failed || !line.err.is_empty())
    }
}

/// Lines alike that follow each other, made one: `line` is the last, with
/// the requests, the sizes and the time of all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub line: Line,
    /// How many lines, and when the first began.
    pub times: usize,
    pub from: i64,
}

fn alike(a: &Line, b: &Line) -> bool {
    a.err.is_empty() && b.err.is_empty() && (&a.part, &a.whose, &a.host, &a.to, &a.sent, &a.model) == (&b.part, &b.whose, &b.host, &b.to, &b.sent, &b.model) && a.status / 100 == b.status / 100 && a.how.keys().eq(b.how.keys())
}

fn folded(lines: &[Line], asked: &Asked) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for line in lines.iter().filter(|l| asked.wants(l)) {
        if let Some(row) = rows.last_mut().filter(|r| alike(&r.line, line)) {
            let mut line = line.clone();
            for (how, n) in &row.line.how {
                *line.how.entry(how.clone()).or_default() += n;
            }
            line.up += row.line.up;
            line.down += row.line.down;
            line.ms += row.line.ms;
            line.tokens_in += row.line.tokens_in;
            line.tokens_out += row.line.tokens_out;
            let mut names: BTreeSet<String> = std::mem::take(&mut line.names).into_iter().collect();
            names.extend(row.line.names.iter().cloned());
            line.names = names.into_iter().take(MOST_NAMES).collect();
            row.line = line;
            row.times += 1;
        } else {
            rows.push(Row { line: line.clone(), times: 1, from: line.at });
        }
    }
    rows.reverse();
    rows
}

/// A regular round: what it asked, written as one line when its last handle
/// goes; each failure in it is written at once, on a line of its own.
#[derive(Clone)]
pub struct Round(Arc<Gathered>);

struct Gathered {
    log: Log,
    line: Mutex<Line>,
    started: Instant,
    /// Whether it said that nothing was sent (`kept_back`): once.
    kept_back: std::sync::atomic::AtomicBool,
}

impl std::fmt::Debug for Round {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Round")
    }
}

impl Round {
    /// A round of `part` for `whose`, begun now.
    pub fn begin(log: Log, part: &str, whose: &str) -> Round {
        Round(Arc::new(Gathered { log, line: Mutex::new(Line::new(part).of(whose)), started: Instant::now(), kept_back: std::sync::atomic::AtomicBool::new(false) }))
    }

    /// Something it did: counted in its line, or a failure's own line.
    pub fn add(&self, one: Line) {
        let mut line = self.0.line.lock().unwrap_or_else(PoisonError::into_inner);
        if !one.err.is_empty() {
            let one = Line { part: line.part.clone(), whose: line.whose.clone(), ..one };
            drop(line);
            self.0.log.write(one);
            return;
        }
        if line.host.is_empty() {
            line.host = one.host;
        } else if line.host != one.host && line.to.is_empty() {
            line.to = one.host;
        }
        for (how, n) in one.how {
            *line.how.entry(how).or_default() += n;
        }
        (line.up, line.down) = (line.up + one.up, line.down + one.down);
        let names: Vec<String> = one.names.into_iter().filter(|n| !line.names.contains(n)).collect();
        let room = MOST_NAMES.saturating_sub(line.names.len());
        line.names.extend(names.into_iter().take(room));
        line.status = if line.requests() == 1 { one.status } else { 0 };
    }

    /// Nothing was sent to `host`, and why (it asked to wait, it refused this
    /// password before): said once a round.
    pub fn kept_back(&self, host: &str, why: &str) {
        if !self.0.kept_back.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.add(Line::new("").at_host(host).failed("not-sent", why, &[]));
        }
    }

    /// An AI's answer: its model, and the tokens it counted.
    pub fn model(&self, model: &str, tokens_in: u64, tokens_out: u64) {
        let mut line = self.0.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.model = model.to_string();
        (line.tokens_in, line.tokens_out) = (line.tokens_in + tokens_in, line.tokens_out + tokens_out);
    }
}

impl Drop for Gathered {
    fn drop(&mut self) {
        let line = std::mem::take(self.line.get_mut().unwrap_or_else(PoisonError::into_inner));
        if line.requests() > 0 {
            self.log.write(line.since(self.started));
        }
    }
}

// ---------------------------------------------------------------- in words

fn with(tr: &Translator, id: &str, pairs: &[(&'static str, String)]) -> String {
    let mut args = i18n::args();
    for (name, value) in pairs {
        args.set(*name, value.clone());
    }
    tr.text(id, Some(&args))
}

/// Now, as a line's time is written: milliseconds since 1970.
pub fn now() -> i64 {
    crate::sealed::now_ms()
}

fn clock(at: i64, today: jiff::civil::Date) -> String {
    let Ok(at) = jiff::Timestamp::from_millisecond(at).map(|t| t.to_zoned(crate::zone::current())) else { return String::new() };
    at.strftime(if at.date() == today { "%H:%M" } else { "%Y-%m-%d %H:%M" }).to_string()
}

/// The part's name, and its server: what a row is about.
pub fn title(tr: &Translator, row: &Row) -> String {
    let part = if PARTS.contains(&row.line.part.as_str()) { tr.text(&format!("connection-part-{}", row.line.part), None) } else { row.line.part.clone() };
    let host = if row.line.to.is_empty() { row.line.host.clone() } else { format!("{}, {}", row.line.host, row.line.to) };
    if host.is_empty() { part } else { format!("{part}  ·  {host}") }
}

/// What left with it: the words typed when it keeps them, else what the part carries.
pub fn carries(tr: &Translator, row: &Row) -> String {
    if row.line.err == "not-sent" || row.line.err == "https-only" {
        return tr.text("connection-nothing", None);
    }
    if !row.line.sent.is_empty() {
        return with(tr, "connection-sent", &[("words", row.line.sent.clone())]);
    }
    if PARTS.contains(&row.line.part.as_str()) { tr.text(&format!("connection-carries-{}", row.line.part), None) } else { String::new() }
}

/// Why it failed, "" when it went through.
pub fn error(tr: &Translator, row: &Row) -> String {
    if row.line.err.is_empty() {
        return String::new();
    }
    let why = with(tr, &format!("connection-error-{}", row.line.err), &[("status", row.line.status.to_string())]);
    if row.line.detail.is_empty() { why } else { format!("{why} {}", row.line.detail) }
}

/// When, for whom, what was asked, how much and how long.
pub fn measures(tr: &Translator, row: &Row, today: jiff::civil::Date) -> String {
    let line = &row.line;
    let size = |bytes: u64| crate::view::size(tr, usize::try_from(bytes).unwrap_or(usize::MAX));
    let when = if row.times > 1 { with(tr, "connection-times", &[("n", row.times.to_string()), ("from", clock(row.from, today)), ("to", clock(line.at, today))]) } else { clock(line.at, today) };
    let how = line.how.iter().map(|(how, n)| if *n > 1 { format!("{how} ×{n}") } else { how.clone() }).collect::<Vec<_>>().join(", ");
    let took = if line.ms >= 60_000 { format!("{} min", line.ms / 60_000) } else { with(tr, "connection-seconds", &[("s", tr.decimal(line.ms as f32 / 1000.0))]) };
    [
        when,
        line.whose.clone(),
        how,
        if line.up > 0 { with(tr, "connection-up", &[("size", size(line.up))]) } else { String::new() },
        if line.down > 0 { with(tr, "connection-down", &[("size", size(line.down))]) } else { String::new() },
        if line.names.is_empty() { String::new() } else { with(tr, "connection-names", &[("n", line.names.len().to_string())]) },
        if line.model.is_empty() { String::new() } else { with(tr, "connection-model", &[("model", line.model.clone()), ("in", line.tokens_in.to_string()), ("out", line.tokens_out.to_string())]) },
        took,
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("  ·  ")
}

/// The rows as text, the newest first (`sioul connections`).
pub fn text(tr: &Translator, rows: &[Row]) -> String {
    if rows.is_empty() {
        return format!("{}\n", tr.text("connections-none", None));
    }
    let today = crate::zone::now().date();
    let mut text = String::new();
    for row in rows {
        text += &title(tr, row);
        text.push('\n');
        for part in [error(tr, row), carries(tr, row), row.line.names.join(", "), measures(tr, row, today)] {
            if !part.is_empty() {
                text += &format!("  {part}\n");
            }
        }
    }
    text
}

/// The rows as the window's pop-up shows them: the same words, apart.
pub fn shown(tr: &Translator, rows: &[Row]) -> serde_json::Value {
    let today = crate::zone::now().date();
    rows.iter().map(|row| serde_json::json!({ "title": title(tr, row), "error": error(tr, row), "carries": carries(tr, row), "line": measures(tr, row, today) })).collect()
}

/// The rows' fields, for a program (`sioul connections --json`, the agents'
/// tool): each line's own, its times in the person's zone, what it carries in
/// words; what has nothing to say is left out.
pub fn json(tr: &Translator, rows: &[Row]) -> serde_json::Value {
    let time = |at: i64| jiff::Timestamp::from_millisecond(at).map(|t| t.to_zoned(crate::zone::current()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()).unwrap_or_default();
    rows.iter()
        .map(|row| {
            let mut fields = serde_json::to_value(&row.line).unwrap_or_default();
            fields["at"] = time(row.line.at).into();
            fields["ok"] = row.line.err.is_empty().into();
            fields["carries"] = carries(tr, row).into();
            if row.times > 1 {
                fields["times"] = row.times.into();
                fields["from"] = time(row.from).into();
            }
            if let Some(fields) = fields.as_object_mut() {
                fields.remove("v");
            }
            fields
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(name: &str) -> Log {
        let folder = std::env::temp_dir().join(format!("sioul-connections-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Log::under(&folder)
    }

    fn all() -> Asked {
        Asked { most: 100, ..Asked::default() }
    }

    fn weather(at: i64) -> Line {
        Line { at, status: 200, down: 1000, ms: 300, ..Line::new("weather").asked("GET").at_host("https://api.example.org/v1?q=x") }
    }

    /// A failure then a success give two lines, the newest first, with their
    /// server alone; each is the person's alone to read.
    #[test]
    fn a_failure_then_a_success_give_two_lines() {
        let log = log("two");
        log.write(Line { status: 503, ..weather(1_800_000_000_000).failed("status", "", &[]) });
        log.write(weather(1_800_000_060_000));
        let rows = log.rows(&all());
        assert_eq!(rows.iter().map(|r| (r.line.err.as_str(), r.line.host.as_str(), r.line.status)).collect::<Vec<_>>(), [("", "api.example.org", 200), ("status", "api.example.org", 503)]);
        assert_eq!(log.rows(&Asked { failed: true, ..all() }).len(), 1);
        assert_eq!(log.rows(&Asked { host: "EXAMPLE".into(), since: 1_800_000_050_000, ..all() }).len(), 1);
        assert_eq!(log.rows(&Asked { part: "sharing".into(), ..all() }).len(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&log.0).unwrap().permissions().mode() & 0o077, 0);
        }
    }

    /// A request goes on while another program keeps the log's lock; its line is written once it is let go.
    #[test]
    fn a_request_never_waits_for_its_line() {
        let log = log("held");
        std::fs::create_dir_all(log.0.parent().unwrap()).unwrap();
        let asks = log.clone();
        let mut request = None;
        let waited: Result<bool, crate::filelock::LockRefused> = crate::filelock::with_lock(&log.0, || {
            let writes = crate::thread_names::spawn_named("request", move || {
                asks.write(weather(1));
                asks.write(weather(2).failed("timeout", "", &[]));
            });
            let since = Instant::now();
            while !writes.is_finished() && since.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(!request.insert(writes).is_finished())
        });
        request.unwrap().join().unwrap();
        assert!(!waited.unwrap(), "the request waited for the log");
        assert_eq!(log.rows(&all()).len(), 2);
    }

    /// Lines alike are one row, their sizes and requests added; a failure never is.
    #[test]
    fn lines_alike_are_one_row_and_a_failure_never() {
        let failed = || weather(4).failed("timeout", "", &[]);
        let rows = folded(&[weather(1), weather(2), weather(3), failed(), failed()], &all());
        assert_eq!(rows.iter().map(|r| (r.times, r.line.requests(), r.line.down, r.from)).collect::<Vec<_>>(), [(1, 1, 1000, 4), (1, 1, 1000, 4), (3, 3, 3000, 1)]);
    }

    /// A round is one line, its requests counted by kind; a failure in it
    /// has its own at once; what was kept back is said once.
    #[test]
    fn a_round_is_one_line_and_its_failures_theirs() {
        let log = log("round");
        let round = Round::begin(log.clone(), "sharing", "jane");
        for how in ["PROPFIND", "GET", "GET"] {
            round.add(Line { down: 10, ..Line::new("other").asked(how).at_host("cloud.example.org") });
        }
        round.add(Line::new("other").asked("PUT").at_host("cloud.example.org").failed("timeout", "", &[]));
        round.kept_back("cloud.example.org", "wait");
        round.kept_back("cloud.example.org", "wait");
        assert_eq!(log.rows(&all()).len(), 2, "the failures alone, until it ends");
        drop(round.clone());
        drop(round);
        let rows = log.rows(&all());
        let line = &rows.iter().find(|r| r.line.err.is_empty()).unwrap().line;
        assert_eq!((rows.len(), line.part.as_str(), line.requests(), line.how["GET"], line.down), (3, "sharing", 3, 2, 30));
        drop(Round::begin(log.clone(), "sharing", "jane"));
        assert_eq!(log.rows(&all()).len(), 3, "a round that asked nothing says nothing");
    }

    /// Written while the profile was sealed, met once it no longer is: only what may stay in clear.
    #[test]
    fn a_log_put_back_in_clear_loses_its_details() {
        let log = log("unsealed");
        let whole = Line { sent: "clinic, 12 rue des Lilas".into(), whose: "jane@example.org".into(), names: vec!["bob.example".into()], ..weather(1) };
        let text = serde_json::to_string(&whole).unwrap() + "\n";
        std::fs::create_dir_all(log.0.parent().unwrap()).unwrap();
        std::fs::write(&log.0, &text).unwrap();
        std::fs::write(log.older(), &text).unwrap();
        log.write(weather(2));
        settle();
        for path in [log.0.clone(), log.older()] {
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.is_empty() && !text.contains("Lilas") && !text.contains("jane") && !text.contains("bob"), "{text}");
        }
        assert_eq!(std::fs::read_to_string(&log.0).unwrap().lines().count(), 2);
    }

    /// A file that could not be read when the cleaning came is cleaned at a later line, never left for
    /// the life of the process.
    #[test]
    fn a_log_not_read_at_first_is_cleaned_later() {
        let log = log("unsealed-late");
        let whole = Line { sent: "clinic, 12 rue des Lilas".into(), whose: "jane@example.org".into(), ..weather(1) };
        let text = serde_json::to_string(&whole).unwrap() + "\n";
        // A folder in its place: there, and not read.
        std::fs::create_dir_all(log.older()).unwrap();
        log.write(weather(2));
        settle();
        std::fs::remove_dir(log.older()).unwrap();
        // Words no line can be read from go too.
        std::fs::write(log.older(), [text.as_bytes(), b"jane \xff\xfe\n"].concat()).unwrap();
        log.write(weather(3));
        settle();
        let text = std::fs::read_to_string(log.older()).unwrap();
        assert!(text.lines().count() == 1 && !text.contains("Lilas") && !text.contains("jane"), "{text}");
    }

    /// No secret: neither one given, nor an address an error quotes, whole.
    #[test]
    fn an_error_keeps_no_secret_and_no_address() {
        let line = Line::new("feeds").failed("network", "https://jane:pw@agenda.example.org/private-a1b2/basic.ics?token=zz: refused (see \"https://help.example.org/x\") hunter22", &["hunter22".into()]);
        assert_eq!(line.detail, "agenda.example.org: refused (see \"help.example.org\") [hidden]");
    }

    /// Where the profile is not sealed, no word typed, login or name is kept.
    #[test]
    fn a_profile_in_clear_keeps_no_words() {
        let log = log("clear");
        let line = Line { sent: "Rue de l’Exemple".into(), names: vec!["example.net".into()], ..weather(5).of("jane@example.org").failed("server", "said", &[]) };
        log.write(line);
        settle();
        let text = std::fs::read_to_string(&log.0).unwrap();
        for kept in ["Exemple", "example.net", "jane", "said"] {
            assert!(!text.contains(kept), "{kept}: {text}");
        }
    }

    /// Past its size it is set beside, whole, and both are read.
    #[test]
    fn a_full_log_is_set_beside() {
        let log = log("full");
        for at in 1..=10 {
            log.write_within(Line { host: format!("h{at}.example.org"), ..weather(at) }, 500);
        }
        assert!(log.older().is_file());
        assert!(std::fs::metadata(&log.0).unwrap().len() < 800);
        let rows = log.rows(&all());
        assert!(rows.len() > 5 && rows[0].line.at == 10, "{}", rows.len());
    }

    /// Every part and every reason has its words, in both languages, and the
    /// text says who was asked, what left and what came of it.
    #[test]
    fn every_part_and_reason_has_its_words() {
        for tr in ["en", "fr"].map(Translator::new) {
            for id in PARTS.iter().flat_map(|p| [format!("connection-part-{p}"), format!("connection-carries-{p}")]).chain(ERRORS.iter().map(|e| format!("connection-error-{e}"))) {
                assert!(tr.own(&id).is_some() || id.starts_with("connection-error-"), "{}: {id}", tr.language());
                assert_ne!(with(&tr, &id, &[("status", "503".into())]), id, "{}", tr.language());
            }
        }
        let tr = Translator::new("en");
        let line = Line { status: 503, sent: "Main street".into(), ..weather(1_800_000_000_000).failed("status", "", &[]) };
        let row = [Row { from: line.at, times: 1, line }];
        let said = text(&tr, &row);
        assert!(said.contains("api.example.org") && said.contains("Main street") && said.contains("503") && said.contains("GET"), "{said}");
        assert_eq!((json(&tr, &row)[0]["ok"].as_bool(), json(&tr, &row)[0]["status"].as_u64()), (Some(false), Some(503)));
        assert!(text(&tr, &[]).lines().count() == 1);
    }
}
