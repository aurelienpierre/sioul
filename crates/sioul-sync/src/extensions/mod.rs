// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Extensions, the side that talks to the world (docs/extensions.md):
//!
//! - [`engine`]: an extension's file run in a sandbox, given only what its
//!   manifest grants, ended calmly at any limit;
//! - [`files`]: an invoice's file fetched by Sioul's host itself, under rules
//!   of its own (the manifest's hosts, redirects by hand, a PDF of 10 MiB);
//! - **what an extension may ask**, done for it ([`Real`]): a web request
//!   (`https`, the hosts its manifest names, public addresses only, no
//!   redirect followed, its answer's status, 4 MiB once unpacked, 30
//!   seconds), its own secret in the system keyring, a sign-in page shown by
//!   the window (on a computer or a phone), the time;
//! - **the store**: the manifest read from its origin alone
//!   ([`read_manifest`]: the extensions' repository on GitHub, or the one
//!   address the person trusts), a file downloaded and kept only once its
//!   SHA-256 matched the manifest ([`install`]), and checked again before
//!   each run ([`checked_file`]).

pub mod engine;
pub mod files;
pub mod signing;

use crate::http::{Policy, Said, Sent, Whose};
use engine::{Limits, Outcome, Services, WebAnswer, WebRequest};
use sioul_core::extensions::manifest::{self, Manifest, Offer};
use sioul_core::extensions::origin::{self, Origin, Refusal};
use sioul_core::extensions::state;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What Sioul calls itself to the hosts an extension asks, unless the
/// extension says otherwise (W1): its name and version, nothing of the device
/// or the person; an extension of the repository names itself the same way.
const AGENT: &str = concat!("Sioul/", env!("CARGO_PKG_VERSION"));
/// The most a manifest and an extension's file weigh.
const MANIFEST_BYTES: usize = 1 << 20;
const FILE_BYTES: usize = 8 << 20;

// ---------------------------------------------------------------- what an extension may ask

/// A sign-in page to show, and how long the person has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInPage {
    pub open: String,
    pub watch: String,
    /// The site's name, shown above the page.
    pub host: String,
    pub wait: Duration,
}

/// Who shows a sign-in page: the window, on a computer or a phone. The
/// address returned (beginning with `watch`), none when the person closed
/// it, or a refusal's word.
pub type SignInShower = Box<dyn FnMut(&SignInPage) -> Result<Option<String>, &'static str> + Send>;

/// The asks done for real: the network through the resolver that refuses
/// private addresses, the keyring under the extension's own name, the
/// window's sign-in page.
pub struct Real {
    id: String,
    shower: Option<SignInShower>,
    /// Whether this device's record says when the extension is removed, and when it was last read.
    watched: bool,
    looked: Option<std::time::Instant>,
    gone: bool,
    /// What the last refusal came from (`Services::last_failure`), taken once said.
    failure: Option<String>,
}

/// An error's own words, for the log: on one line, whole. The engine's line
/// that holds them replaces the call's hidden values, scrubs and only then
/// cuts (`engine::finish`): a value cut here first could show in part.
fn failure_words(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

impl Real {
    /// For the extension `id` (from its manifest); `shower` shows a sign-in page, when one may be shown.
    pub fn new(id: &str, shower: Option<SignInShower>) -> Self {
        Self { id: id.to_string(), shower, watched: false, looked: None, gone: false, failure: None }
    }

    /// A refusal noted with what it came from, and its word given back.
    fn failed(&mut self, word: &'static str, from: impl std::fmt::Display) -> &'static str {
        self.failure = Some(failure_words(&from.to_string()));
        word
    }

    /// Its call ends once this device's record no longer holds the extension,
    /// or marks it as leaving (Remove, in this process or another): read
    /// once a second at most.
    pub fn removable(mut self) -> Self {
        self.watched = true;
        self
    }
}

/// A ureq error as one of the interface's words.
fn said(error: &ureq::Error) -> &'static str {
    match error {
        ureq::Error::Timeout(_) => "time",
        ureq::Error::BodyExceedsLimit(_) => "size",
        ureq::Error::Io(io) if io.to_string().contains("not a public address") => "address",
        _ => "network",
    }
}

impl Services for Real {
    fn web(&mut self, request: &WebRequest, wait: Duration, most: usize) -> Result<WebAnswer, &'static str> {
        // No proxy, whatever the environment says (W2): with one, the resolver would check
        // the proxy's address, never the host asked, and a public proxy would reach any.
        let agent = crate::http::agent(Said::new("extensions"), Policy::new().https_only(true).max_redirects(0).http_status_as_error(false).timeout_global(Some(wait)).user_agent(AGENT).no_proxy().public_only());
        let whose = Whose(self.id.clone());
        let answer = if request.method == "POST" || request.method == "PUT" {
            let mut asked = if request.method == "PUT" { agent.put(&request.url) } else { agent.post(&request.url) }.extension(whose).extension(Sent(request.body.as_ref().map_or(0, |b| b.len() as u64)));
            for (name, value) in &request.headers {
                asked = asked.header(name.as_str(), value.as_str());
            }
            asked.send(request.body.as_deref().unwrap_or(""))
        } else if request.method == "DELETE" {
            let mut asked = agent.delete(&request.url).extension(whose);
            for (name, value) in &request.headers {
                asked = asked.header(name.as_str(), value.as_str());
            }
            asked.call()
        } else {
            let mut asked = agent.get(&request.url).extension(whose);
            for (name, value) in &request.headers {
                asked = asked.header(name.as_str(), value.as_str());
            }
            asked.call()
        };
        let mut answer = match answer {
            Ok(answer) => answer,
            Err(e) => return Err(self.failed(said(&e), &e)),
        };
        let status = answer.status().as_u16();
        let headers = answer.headers().iter().map(|(name, value)| (name.as_str().to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned())).collect();
        // Counted once unpacked: a small compressed answer cannot fill the memory.
        let mut body = Vec::new();
        let most = most as u64;
        if let Err(e) = answer.body_mut().with_config().limit(most + 1).reader().take(most + 1).read_to_end(&mut body) {
            let word = if e.to_string().contains("limit") { "size" } else { "network" };
            return Err(self.failed(word, format!("reading its answer: {e}")));
        }
        if body.len() as u64 > most {
            return Err(self.failed("size", format!("an answer of more than {most} bytes")));
        }
        // The bytes as they came: the engine hands them as text, and in base64 to an ask that wants them.
        Ok(WebAnswer { status, headers, body })
    }

    // Kept as bytes (UTF-8 as it is): 2,400 bytes fit every system's keyring,
    // where a text takes two bytes a character on Windows (K3). A failure is
    // noted with the keyring's own words (its kind: "Platform secure storage
    // failure: …"), never the value.
    fn secret(&mut self) -> Result<Option<String>, &'static str> {
        match crate::secret::named_bytes(&sioul_core::extensions::secret_name(&self.id)) {
            Ok(Some(bytes)) => {
                let length = bytes.len();
                String::from_utf8(bytes).map(Some).map_err(|_| self.failed("keyring", format!("its entry is not UTF-8 ({length} bytes)")))
            }
            Ok(None) => Ok(None),
            Err(e) => Err(self.failed("keyring", e)),
        }
    }

    fn keep_secret(&mut self, secret: &str) -> Result<(), &'static str> {
        // Never written back once Remove began, whatever the last look said.
        self.looked = None;
        if self.removed() {
            return Err(self.failed("not-now", "removed meanwhile"));
        }
        crate::secret::save_named_bytes(&sioul_core::extensions::secret_name(&self.id), secret.as_bytes()).map_err(|e| self.failed("keyring", e))
    }

    fn forget_secret(&mut self) -> Result<(), &'static str> {
        forget_secret(&self.id).map_err(|e| self.failed("keyring", e))
    }

    // The signing key's own entry (`signing`): its PKCS#8 bytes, never handed to the extension.
    fn key(&mut self) -> Result<Option<Vec<u8>>, &'static str> {
        crate::secret::named_bytes(&sioul_core::extensions::key_name(&self.id)).map_err(|e| self.failed("keyring", e))
    }

    fn keep_key(&mut self, der: &[u8]) -> Result<(), &'static str> {
        self.looked = None;
        if self.removed() {
            return Err(self.failed("not-now", "removed meanwhile"));
        }
        crate::secret::save_named_bytes(&sioul_core::extensions::key_name(&self.id), der).map_err(|e| self.failed("keyring", e))
    }

    fn forget_key(&mut self) -> Result<(), &'static str> {
        crate::secret::forget_named(&sioul_core::extensions::key_name(&self.id)).map_err(|e| self.failed("keyring", e))
    }

    fn last_failure(&mut self) -> Option<String> {
        self.failure.take()
    }

    fn sign_in(&mut self, open: &str, watch: &str, host: &str, wait: Duration) -> Result<Option<String>, &'static str> {
        let shower = self.shower.as_mut().ok_or("not-now")?;
        shower(&SignInPage { open: open.to_string(), watch: watch.to_string(), host: host.to_string(), wait })
    }

    fn now(&self) -> i64 {
        jiff::Timestamp::now().as_second()
    }

    fn removed(&mut self) -> bool {
        if !self.watched || self.gone {
            return self.gone;
        }
        if self.looked.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        self.looked = Some(std::time::Instant::now());
        self.gone = state::load(&state::path()).get(&self.id).is_none_or(|i| i.leaving);
        self.gone
    }
}

/// Forgets an extension's secret (its removal, or its sign-in's), and its
/// signing key when it kept one (`signing`).
pub fn forget_secret(id: &str) -> Result<(), crate::SyncError> {
    crate::secret::forget_named(&sioul_core::extensions::secret_name(id))?;
    crate::secret::forget_named(&sioul_core::extensions::key_name(id))
}

// ---------------------------------------------------------------- one call

/// A call Sioul makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call<'a> {
    /// The person pressed Sign in…, with what they chose if they were asked,
    /// and the credential values collected by Sioul's form (empty for a
    /// redirect sign-in). The values are passed to the extension this once,
    /// in the call's JSON, and hidden from every log line (`engine::call`).
    SignIn { choice: Option<&'a str>, credentials: &'a [(manifest::CredField, String)] },
    /// Sioul wants the extension's data now, handing back the memo its last
    /// refresh left on this device (none: `null`), and the ids of its sets of
    /// tasks and of contacts that have a list or an address book chosen in
    /// the shared settings (`brought`): what Sioul writes, so that the
    /// extension may ask its service only those. It still hands every set, so
    /// that each one's line shows with its chooser. A Sioul before it sends
    /// no such key, which an extension reads as "all of them". `wanted_files`:
    /// the invoices whose files Sioul could not fetch or keep last time, by
    /// the service's ids (`reply::MOST_WANTED` at most), so that the
    /// extension hands fresh addresses for them; sent only when there are
    /// some (a Sioul before it never sends the key).
    /// `asked`: why it runs now (28 December 2026): Sioul's own rhythm, a
    /// mail that wakes it, or the person (a sign-in, a choice, Refresh now),
    /// so that an extension whose service allows few reads a day keeps its
    /// own rhythm's reads for when they are wanted.
    /// `issues`: its own open ones on this device, and never another's (`Known`), sent only when there are some.
    Refresh { memo: Option<&'a str>, brought: &'a [String], wanted_files: &'a [String], issues: &'a [Known], asked: Asked },
    /// The person pressed an act's button on one of the extension's things
    /// (`manifest::ACTS`: `finalize`, `delete`), naming it by the service's id
    /// (an invoice's). The only call given PUT and DELETE (`Grants::for_call`);
    /// made only for an act the offer names, once the person let Sioul write
    /// to that service. Its reply is a refresh's, holding what changed.
    /// `allowed`: the person's switch for this extension, `[extensions.writes]`
    /// in the shared settings (`Config::extensions.writes`), read by the
    /// caller: off, `run` refuses the act before anything runs (review
    /// R-MONEY-7). Never sent to the extension.
    Act { act: &'a str, invoice: &'a str, allowed: bool },
}

/// An issue of an extension's still open on this device, as its `refresh`
/// call carries it: what it filed itself under its own code, and what Sioul
/// filed of its calls (`by`). No words, nothing of another's.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Known {
    pub code: String,
    /// RFC 3339, UTC.
    pub since: String,
    pub count: u64,
    /// `extension` or `sioul`.
    pub by: &'static str,
}

/// The most issues a `refresh` call carries.
pub const MOST_KNOWN: usize = 16;

/// Why a refresh runs (`Call::Refresh::asked`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Sioul's own rhythm (every three hours, a phone's background step): the
    /// call carries no `asked` key, as a Sioul before it never did.
    Timer,
    /// A mail from a sender the manifest names (`woken_by`): `"asked": "mail"`.
    Mail,
    /// The person: a sign-in, a choice of where its data goes, Refresh now: `"asked": "person"`.
    Person,
}

/// The longest id of an invoice whose file a refresh asks again (`Call::Refresh::wanted_files`).
const WANTED_ID_BYTES: usize = 128;

/// A call of the interface, as JSON, in Sioul's language now.
pub fn call_text(call: Call<'_>, french: bool) -> String {
    let lang = if french { "fr" } else { "en" };
    let text = match call {
        Call::SignIn { choice, credentials } => {
            let mut object = serde_json::json!({ "interface": sioul_core::extensions::INTERFACE, "call": "sign-in", "lang": lang, "choice": choice });
            // Only a credentials sign-in carries this key; a redirect one is unchanged.
            if !credentials.is_empty() {
                let fields: serde_json::Map<String, serde_json::Value> = credentials.iter().map(|(field, value)| (field.tag().to_string(), serde_json::Value::String(value.clone()))).collect();
                object["credentials"] = serde_json::Value::Object(fields);
            }
            object
        }
        Call::Refresh { memo, brought, wanted_files, issues, asked } => {
            let mut object = serde_json::json!({ "interface": sioul_core::extensions::INTERFACE, "call": "refresh", "lang": lang, "memo": memo, "brought": brought });
            // Sioul's own rhythm says nothing: an extension reads an absent `asked` as it.
            match asked {
                Asked::Timer => {}
                Asked::Mail => object["asked"] = serde_json::json!("mail"),
                Asked::Person => object["asked"] = serde_json::json!("person"),
            }
            // Short ids alone, `MOST_WANTED` at most: with a memo at its bound the call still fits (`Limits::call`).
            let wanted: Vec<&String> = wanted_files.iter().filter(|id| !id.is_empty() && id.len() <= WANTED_ID_BYTES && !id.contains(['"', '\\'])).take(sioul_core::extensions::reply::MOST_WANTED).collect();
            if !wanted.is_empty() {
                object["wanted_files"] = serde_json::json!(wanted);
            }
            if !issues.is_empty() {
                object["issues"] = serde_json::json!(&issues[..issues.len().min(MOST_KNOWN)]);
            }
            object
        }
        Call::Act { act, invoice, .. } => serde_json::json!({ "interface": sioul_core::extensions::INTERFACE, "call": "act", "lang": lang, "act": act, "invoice": invoice }),
    };
    text.to_string()
}

/// Runs one call of the extension `offer` (as accepted): its file checked
/// against its hash, then run with what its manifest grants. A sign-in page
/// may be shown only on a `sign-in` call. Never on the window's thread. A
/// panic of Sioul's own side of the call (never the extension's, which traps)
/// ends the call calmly (`Stop::Panicked`), said in its log with where it
/// happened; its services, gone with it, come back fresh, without a page to show.
pub fn run(offer: &Offer, call: Call<'_>, french: bool, services: Real) -> (Outcome, Real) {
    // An act the person has not let it make (`[extensions.writes]` off), or one the offer does
    // not name, is never run: refused before its file is read, nothing sent.
    if let Call::Act { act, allowed, .. } = call {
        let refused = if !allowed {
            Some(format!("the act {act}, which the person has not let it make"))
        } else if !offer.acts.iter().any(|a| a == act) {
            Some(format!("the act {act}, which its manifest does not offer"))
        } else {
            None
        };
        if let Some(why) = refused {
            let stop = engine::Stop::AsksMore(why);
            let line = format!("{} sioul: stopped: {}", jiff::Timestamp::now(), stop.detail());
            return (Outcome { detail: Some(stop.detail()), reply: Err(stop), log: vec![line], held: 0, answered: None, issues: Default::default() }, services);
        }
    }
    let file = match checked_file(offer) {
        Ok(file) => file,
        Err(why) => {
            // Its last words alone (the system's error, or that it changed): never the folder's path.
            let stop = engine::Stop::NotRead(why.rsplit(": ").next().unwrap_or("").to_string());
            let line = format!("{} sioul: stopped: {}", jiff::Timestamp::now(), stop.detail());
            return (Outcome { detail: Some(stop.detail()), reply: Err(stop), log: vec![line], held: 0, answered: None, issues: Default::default() }, services);
        }
    };
    let may_sign_in = matches!(call, Call::SignIn { .. });
    let acting = matches!(call, Call::Act { .. });
    let (id, text) = (services.id.clone(), call_text(call, french));
    // PUT and DELETE in an act's call alone; an extension that offers acts reads alone otherwise.
    let grants = offer.grants().for_call(acting);
    // The service's pace, from the manifest alone.
    let limits = Limits { pace: offer.pace.map(|p| (p.requests, Duration::from_secs(u64::from(p.seconds)))), ..Limits::default() };
    caught(&id, || engine::call(&file, &grants, &text, services, &limits, may_sign_in))
}

/// A call run, a panic of Sioul's side of it caught (`run`): said as a stop
/// with its message, one line of the log saying so.
fn caught(id: &str, call: impl FnOnce() -> (Outcome, Real)) -> (Outcome, Real) {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).unwrap_or_else(|panic| {
        let why = panic.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no message".into());
        let stop = engine::Stop::Panicked(sioul_core::extensions::state::detail_shown(&why));
        let line = format!("{} sioul: stopped: {}", jiff::Timestamp::now(), stop.detail());
        (Outcome { detail: Some(stop.detail()), reply: Err(stop), log: vec![line], held: 0, answered: None, issues: Default::default() }, Real::new(id, None))
    })
}

// ---------------------------------------------------------------- the store

/// A file named by a local address: `file://…`, or an absolute path.
fn local_path(address: &str) -> Option<PathBuf> {
    if let Some(path) = address.strip_prefix("file://") {
        return Some(PathBuf::from(path));
    }
    let path = Path::new(address);
    path.is_absolute().then(|| path.to_path_buf())
}

/// The store's agent: `https` only, public addresses only, a minute, no
/// proxy, `redirects` followed (each within `https`); a server's
/// certificate checked as every request of Sioul checks it, the system's
/// way (`tls::ureq_config`, which the door sets).
fn store_agent(redirects: u32) -> ureq::Agent {
    crate::http::agent(Said::new("store"), Policy::new().https_only(true).max_redirects(redirects).http_status_as_error(false).timeout_global(Some(Duration::from_secs(60))).user_agent(AGENT).no_proxy().public_only())
}

/// A body read, `most` bytes at most.
fn body_of(answer: &mut ureq::http::Response<ureq::Body>, address: &str, most: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let most = most as u64;
    answer.body_mut().with_config().limit(most + 1).reader().take(most + 1).read_to_end(&mut bytes).map_err(|e| format!("{address}: {e}"))?;
    if bytes.len() as u64 > most {
        return Err(format!("{address}: larger than {most} bytes"));
    }
    Ok(bytes)
}

/// A file on this device, `most` bytes at most.
fn local_file(path: &Path, most: usize) -> Result<Vec<u8>, String> {
    let size = crate::files::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.len();
    if size > most as u64 {
        return Err(format!("{}: larger than {most} bytes", path.display()));
    }
    crate::files::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// What an extension's file address holds, `most` bytes at most: a file on
/// this device beside a manifest read from there, or an `https` address
/// (public addresses only, five redirects within https, a minute). Its
/// SHA-256 is the caller's to check against the manifest (`install`), so
/// that where it is served from changes nothing of what runs.
fn fetch(address: &str, most: usize) -> Result<Vec<u8>, String> {
    if let Some(path) = local_path(address) {
        return local_file(&path, most);
    }
    if !address.starts_with("https://") {
        return Err("not an https address".into());
    }
    let mut answer = store_agent(5).get(address).call().map_err(|e| format!("{address}: {e}"))?;
    if answer.status().as_u16() != 200 {
        return Err(format!("{address}: the server answered {}", answer.status().as_u16()));
    }
    body_of(&mut answer, address, most)
}

/// One answer to an `https` request of the list: its body, or the address it
/// sends Sioul on to (`Location`, as given).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Body(Vec<u8>),
    SendsTo(String),
}

/// One request of the list, no redirect followed: a 200's body, or a
/// redirect's `Location`; any other status refused.
fn ask_once(address: &str) -> Result<Answer, String> {
    let mut answer = store_agent(0).get(address).call().map_err(|e| format!("{address}: {e}"))?;
    let status = answer.status().as_u16();
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        let to = answer.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| format!("{address}: the server answered {status} without saying where"))?;
        return Ok(Answer::SendsTo(to.to_string()));
    }
    if status != 200 {
        return Err(format!("{address}: the server answered {status}"));
    }
    body_of(&mut answer, address, MANIFEST_BYTES).map(Answer::Body)
}

/// The list's bytes, from its origin alone: a file on this device the
/// person trusts, read from the disk; else each `https` address on the way,
/// the first and every one an answer sends Sioul on to, checked against the
/// origin before it is asked (`Origin::allows`), `origin::MOST_HOPS` at
/// most. `ask` makes one request (`ask_once`; the tests give their own).
pub fn fetch_list(address: &str, trusted: &str, ask: &mut dyn FnMut(&str) -> Result<Answer, String>) -> Result<Vec<u8>, String> {
    let address = address.trim();
    let origin = origin::of(address, trusted).map_err(|r| r.to_string())?;
    if origin == Origin::Device {
        let path = local_path(address).ok_or_else(|| Refusal::NotHttps.to_string())?;
        return local_file(&path, MANIFEST_BYTES);
    }
    let mut at = address.to_string();
    for _ in 0..=origin::MOST_HOPS {
        origin.allows(&at).map_err(|r| r.to_string())?;
        match ask(&at)? {
            Answer::Body(bytes) => return Ok(bytes),
            Answer::SendsTo(to) => at = origin::sent_to(&at, &to).ok_or_else(|| Refusal::Elsewhere(to.chars().take(200).collect()).to_string())?,
        }
    }
    Err(Refusal::TooManyHops.to_string())
}

/// The manifest at `address`, read from its origin alone (`fetch_list`):
/// the extensions' repository, or the one address this device trusts
/// (`trusted`, `state::State::source`). No signature is asked or fetched; a
/// `.sig` beside an older manifest is passed over. The serial is the
/// caller's to check against what this device accepted (`state::State::accept`).
pub fn read_manifest(address: &str, trusted: &str) -> Result<Manifest, String> {
    read_manifest_by(address, trusted, &mut ask_once)
}

/// The same, each request made by `ask`: the tests give their own server.
pub fn read_manifest_by(address: &str, trusted: &str, ask: &mut dyn FnMut(&str) -> Result<Answer, String>) -> Result<Manifest, String> {
    let text = fetch_list(address, trusted, ask)?;
    let text = std::str::from_utf8(&text).map_err(|_| "the manifest is not UTF-8".to_string())?;
    manifest::parse(text)
}

/// Hexadecimal SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// An extension's file downloaded, kept in Sioul's private data only once
/// its SHA-256 is the manifest's; where it is kept.
pub fn install(manifest_address: &str, offer: &Offer) -> Result<PathBuf, String> {
    let bytes = fetch(&manifest::file_address(manifest_address, &offer.file), FILE_BYTES)?;
    if sha256_hex(&bytes) != offer.sha256 {
        return Err(format!("{}: its file is not the one the manifest names (another SHA-256)", offer.id));
    }
    let path = state::file_path(offer);
    if let Some(folder) = path.parent() {
        crate::files::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    sioul_core::filelock::replace(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// An extension's file as kept, when its SHA-256 is still the one accepted.
pub fn checked_file(offer: &Offer) -> Result<Vec<u8>, String> {
    let path = state::file_path(offer);
    let bytes = crate::files::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() > FILE_BYTES || sha256_hex(&bytes) != offer.sha256 {
        return Err(format!("{}: its file changed since it was checked", offer.id));
    }
    Ok(bytes)
}

/// An extension's file taken out of Sioul's private data.
pub fn discard_file(offer: &Offer) {
    let _ = crate::files::remove_file(state::file_path(offer));
}

#[cfg(test)]
mod tests;
