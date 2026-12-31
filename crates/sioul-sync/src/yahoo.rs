// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Yahoo's and AOL's mail, over IMAP and SMTP signed in with OAuth 2.0
//! (docs/yahoo.md): your browser opens on Yahoo's page, which sends its answer
//! back to this computer (`loopback.rs`), PKCE (RFC 7636) proving that it is
//! the same program asking. The two names are one platform with two of
//! everything (`Namespace`): an application, a sign-in host and mail servers
//! each, and what one gives is never sent to the other.
//!
//! Yahoo gives access to mail only to applications it approved, so there is no
//! key of your own here: without Sioul's (`built_in`), nothing offers this
//! sign-in, and an app password stays the way.
//!
//! A refresh may end the refresh token it was asked with. Sioul's processes
//! (the window, the command line, the agents' server) therefore ask one at a
//! time, under a lock they share, each reading the token kept last once it
//! holds it (`refreshed`).

use crate::SyncError;
use crate::http::{Policy, Said};
use crate::loopback::{self, Verdict};
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Reading and sending mail, and nothing else of the account.
pub const MAIL_SCOPE: &str = "mail-w";
/// What a refused refresh token says (`SyncError::Login`): sign in to Yahoo again, or to AOL.
pub const YAHOO_AGAIN: &str = "yahoo-again";
pub const AOL_AGAIN: &str = "aol-again";
/// The application this build carries is not one Yahoo knows, or no longer allowed to read mail.
pub const UNKNOWN_APP: &str = "yahoo-unknown-app";
/// Cancel pressed while the page was open.
pub const CANCELLED: &str = "yahoo-cancelled";
/// The page did not answer within five minutes.
pub const TIMEOUT: &str = "yahoo-timeout";
/// You said no on the page.
pub const DECLINED: &str = "yahoo-declined";
/// An account signed in with Yahoo or AOL whose settings name another server: nothing sent there.
pub const OTHER_HOST: &str = "sync-said-yahoo-other-host";

/// The message that says a `SyncError::Login` of this module.
pub(crate) fn message_of(detail: &str) -> Option<&'static str> {
    match detail {
        YAHOO_AGAIN => Some("sync-error-yahoo-again"),
        AOL_AGAIN => Some("sync-error-aol-again"),
        UNKNOWN_APP => Some("sync-error-yahoo-unknown-app"),
        _ => None,
    }
}

/// Which of the platform's two names an address belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Namespace {
    Yahoo,
    Aol,
}

impl Namespace {
    /// The sign-in's server: the page, the tokens, and giving them back.
    fn login_server(self) -> &'static str {
        match self {
            Namespace::Yahoo => "https://api.login.yahoo.com",
            Namespace::Aol => "https://api.login.aol.com",
        }
    }

    fn token_url(self) -> String {
        format!("{}/oauth2/get_token", self.login_server())
    }

    fn revoke_url(self) -> String {
        format!("{}/oauth2/revoke", self.login_server())
    }

    /// Whether a mail server is this name's own, named exactly: a token goes to no other.
    pub fn is_mail_host(self, host: &str, smtp: bool) -> bool {
        use crate::discover::{AOL_IMAP, AOL_SMTP, YAHOO_IMAP, YAHOO_IMAP_EXPORT, YAHOO_SMTP};
        let own: &[&str] = match (self, smtp) {
            (Namespace::Yahoo, false) => &[YAHOO_IMAP, YAHOO_IMAP_EXPORT],
            (Namespace::Yahoo, true) => &[YAHOO_SMTP],
            (Namespace::Aol, false) => &[AOL_IMAP],
            (Namespace::Aol, true) => &[AOL_SMTP],
        };
        own.iter().any(|known| host.eq_ignore_ascii_case(known))
    }

    /// Its entry in the keyring: `yahoo-mail:<login>`, `aol-mail:<login>`, the login lowercased.
    fn keyring_name(self, login: &str) -> String {
        let name = match self {
            Namespace::Yahoo => "yahoo-mail",
            Namespace::Aol => "aol-mail",
        };
        format!("{name}:{}", login.trim().to_lowercase())
    }

    /// "Sign in again", for this name.
    pub(crate) fn again(self) -> SyncError {
        SyncError::Login(
            match self {
                Namespace::Yahoo => YAHOO_AGAIN,
                Namespace::Aol => AOL_AGAIN,
            }
            .into(),
        )
    }
}

/// Sioul's own application for a name, when the build was given one: its id,
/// and a secret only if Yahoo gives none without (a secret everyone's copy
/// holds is no secret, and PKCE does not need it). None: this sign-in is not offered.
pub fn built_in(namespace: Namespace) -> Option<(&'static str, Option<&'static str>)> {
    let (id, secret) = match namespace {
        Namespace::Yahoo => (option_env!("SIOUL_YAHOO_CLIENT_ID"), option_env!("SIOUL_YAHOO_CLIENT_SECRET")),
        Namespace::Aol => (option_env!("SIOUL_AOL_CLIENT_ID"), option_env!("SIOUL_AOL_CLIENT_SECRET")),
    };
    let said = |text: Option<&'static str>| text.map(str::trim).filter(|t| !t.is_empty());
    said(id).map(|id| (id, said(secret)))
}

/// What the keyring keeps for an address signed in this way, as JSON.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Grant {
    pub client_id: String,
    /// The application's secret, only when the build carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
    pub refresh_token: String,
    /// When you signed in on the page, Unix seconds: kept through refreshes, so that it marks a sign-in (`sasl::OAuth::mark`).
    pub signed_in: i64,
}

/// Printed without the refresh token or the secret, should it ever be.
impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grant").field("client_id", &self.client_id).field("signed_in", &self.signed_in).finish_non_exhaustive()
    }
}

/// Where grants are kept: the system keyring, or, in tests, memory.
trait Store {
    fn get(&self, name: &str) -> Result<Option<String>, SyncError>;
    fn set(&self, name: &str, value: &str) -> Result<(), SyncError>;
    fn forget(&self, name: &str) -> Result<(), SyncError>;
}

struct Keyring;

impl Store for Keyring {
    fn get(&self, name: &str) -> Result<Option<String>, SyncError> {
        crate::secret::named(name)
    }
    fn set(&self, name: &str, value: &str) -> Result<(), SyncError> {
        crate::secret::save_named(name, value)
    }
    fn forget(&self, name: &str) -> Result<(), SyncError> {
        crate::secret::forget_named(name)
    }
}

/// The grant kept under `name`; one the keyring refused to keep after a
/// refresh first (`UNKEPT`): the one it still holds may have ended.
fn load_from(store: &dyn Store, name: &str) -> Result<Option<Grant>, SyncError> {
    if let Some(grant) = UNKEPT.lock().ok().and_then(|u| u.as_ref().and_then(|m| m.get(name).cloned())) {
        return Ok(Some(grant));
    }
    Ok(store.get(name)?.and_then(|text| serde_json::from_str(&text).ok()))
}

fn save_in(store: &dyn Store, name: &str, grant: &Grant) -> Result<(), SyncError> {
    store.set(name, &serde_json::to_string(grant).map_err(|e| SyncError::Server(e.to_string()))?)?;
    if let Ok(mut unkept) = UNKEPT.lock()
        && let Some(map) = unkept.as_mut()
    {
        map.remove(name);
    }
    Ok(())
}

/// The grant kept for a login; an error while the keyring does not answer, never taken for none.
pub fn grant(namespace: Namespace, login: &str) -> Result<Option<Grant>, SyncError> {
    load_from(&Keyring, &namespace.keyring_name(login))
}

/// A sign-in under way: the page to open, and the door Yahoo comes back to.
pub struct SignIn {
    listener: TcpListener,
    verifier: String,
    state: String,
    redirect: String,
    namespace: Namespace,
    /// The page to open in your browser.
    pub url: String,
}

/// Opens the door on this computer (`127.0.0.1`, a port the system chooses)
/// and makes the page to open.
pub fn begin(namespace: Namespace, client_id: &str) -> Result<SignIn, SyncError> {
    let (listener, redirect) = loopback::open(false)?;
    let (verifier, state) = (loopback::random(48), loopback::random(16));
    let url = format!(
        "{}/oauth2/request_auth?{}",
        namespace.login_server(),
        loopback::query(&[
            ("client_id", client_id.trim()),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("scope", MAIL_SCOPE),
            ("code_challenge", &loopback::challenge(&verifier)),
            ("code_challenge_method", "S256"),
            ("state", &state),
        ])
    );
    Ok(SignIn { listener, verifier, state, redirect, namespace, url })
}

/// What a refusal means, from OAuth's `error` (RFC 6749, 4.1.2.1 and 5.2);
/// `status` 0 when it came by the page.
fn refusal(namespace: Namespace, status: u16, error: &str) -> SyncError {
    match error {
        "access_denied" => SyncError::Said(DECLINED, String::new()),
        "invalid_grant" => namespace.again(),
        "invalid_client" | "unauthorized_client" | "invalid_scope" => SyncError::Login(UNKNOWN_APP.into()),
        _ if status == 0 => SyncError::Server(format!("Yahoo: {error}")),
        _ => SyncError::Server(format!("Yahoo: {status} {error}").trim_end().to_string()),
    }
}

/// The page's answer: its code, checked against the state. One whose state is
/// not this sign-in's ends nothing: the wait goes on.
fn wait_for_code(sign_in: &SignIn, deadline: Duration, stop: &AtomicBool) -> Result<String, SyncError> {
    let ends = loopback::Ends { cancelled: SyncError::Said(CANCELLED, String::new()), timed_out: SyncError::Said(TIMEOUT, String::new()) };
    loopback::wait(&sign_in.listener, &sign_in.state, deadline, stop, ends, |answer| {
        // On a phone, with the way back to Sioul, since the browser stays in front.
        let granted = if cfg!(target_os = "android") { "yahoo-page-granted-phone" } else { "yahoo-page-granted" };
        match (answer.state_ok, answer.get("code"), answer.get("error")) {
            (true, Some(code), _) => Verdict::Done(granted, Ok(code.to_string())),
            (true, _, Some(error)) => Verdict::Done("yahoo-page-refused", Err(refusal(sign_in.namespace, 0, error))),
            _ => Verdict::Ignored("yahoo-page-foreign"),
        }
    })
}

/// Posts a form to a name's sign-in server (or a stand-in in tests): HTTPS
/// only, no redirect followed, so that a token goes nowhere else.
fn post(namespace: Namespace, url: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, SyncError> {
    #[cfg(not(test))]
    if !url.starts_with(&format!("{}/", namespace.login_server())) {
        return Err(SyncError::Elsewhere(url.to_string()));
    }
    let agent = crate::http::agent(Said::new("sign-in"), Policy::new().timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false).max_redirects(0).https_only(!cfg!(test)));
    let mut response = agent.post(url).header("Content-Type", "application/x-www-form-urlencoded").send(loopback::query(form)).map_err(|e| SyncError::Network(e.to_string()))?;
    let status = response.status().as_u16();
    let body: serde_json::Value = serde_json::from_str(&response.body_mut().read_to_string().unwrap_or_default()).unwrap_or_default();
    if status == 200 { Ok(body) } else { Err(refusal(namespace, status, body["error"].as_str().unwrap_or(""))) }
}

fn text_of(answer: &serde_json::Value, key: &str) -> Option<String> {
    answer[key].as_str().filter(|t| !t.is_empty()).map(str::to_string)
}

/// Waits for the page's answer (five minutes at most, or until `stop`),
/// trades its code for tokens and keeps the grant in the keyring under
/// `login`. Which mailbox was signed in is not said by the answer: the mail
/// server's own login decides, tried by the caller before the account is kept.
pub fn finish(sign_in: SignIn, client_id: &str, client_secret: Option<&str>, login: &str, stop: &AtomicBool) -> Result<Grant, SyncError> {
    let token_url = sign_in.namespace.token_url();
    finish_at(sign_in, client_id, client_secret, login, stop, &token_url, &Keyring)
}

fn finish_at(sign_in: SignIn, client_id: &str, client_secret: Option<&str>, login: &str, stop: &AtomicBool, token_url: &str, store: &dyn Store) -> Result<Grant, SyncError> {
    let opened = Instant::now();
    let code = wait_for_code(&sign_in, Duration::from_secs(300), stop);
    crate::passage::page(&sign_in.url, login, opened, &code);
    let code = code?;
    let mut form = vec![("client_id", client_id.trim()), ("code", &code), ("redirect_uri", &sign_in.redirect), ("grant_type", "authorization_code"), ("code_verifier", &sign_in.verifier)];
    form.extend(client_secret.map(|secret| ("client_secret", secret)));
    let answer = post(sign_in.namespace, token_url, &form)?;
    let refresh_token = text_of(&answer, "refresh_token").ok_or_else(|| SyncError::Server("Yahoo gave no refresh token".into()))?;
    let signed_in = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let grant = Grant { client_id: client_id.trim().into(), client_secret: client_secret.map(str::to_string), refresh_token, signed_in };
    let name = sign_in.namespace.keyring_name(login);
    save_in(store, &name, &grant)?;
    forget_access(&name);
    if let Some(access) = text_of(&answer, "access_token") {
        remember(&name, &access, answer["expires_in"].as_u64().unwrap_or(3600));
    }
    Ok(grant)
}

/// Access tokens, by grant (its keyring name), until about when they end; in memory only.
static ACCESS: Mutex<Option<HashMap<String, (String, Instant)>>> = Mutex::new(None);
/// Grants renewed that the keyring did not take, by name, until it does: the
/// one it holds may have ended with the refresh, so this one is used and
/// written again at the next.
static UNKEPT: Mutex<Option<HashMap<String, Grant>>> = Mutex::new(None);

fn remember(name: &str, token: &str, lasts: u64) {
    if let Ok(mut access) = ACCESS.lock() {
        access.get_or_insert_with(HashMap::new).insert(name.to_string(), (token.to_string(), Instant::now() + Duration::from_secs(lasts.saturating_sub(60))));
    }
}

fn forget_access(name: &str) {
    if let Ok(mut access) = ACCESS.lock()
        && let Some(map) = access.as_mut()
    {
        map.remove(name);
    }
}

/// The access token kept in memory under a grant's name, while it lasts.
fn remembered(name: &str) -> Option<String> {
    ACCESS.lock().ok().and_then(|a| a.as_ref().and_then(|m| m.get(name).cloned())).filter(|(_, until)| *until > Instant::now()).map(|(token, _)| token)
}

/// The file whose lock Sioul's processes share to refresh these tokens; nothing is written in it.
fn turn() -> PathBuf {
    sioul_core::config::state_dir().join("yahoo-turn")
}

/// An access token for a login's mail (IMAP and SMTP alike): the one in
/// memory while it lasts, else a new one. `fresh` asks a new one (after a refusal).
pub fn access_token(namespace: Namespace, login: &str, fresh: bool) -> Result<String, SyncError> {
    let name = namespace.keyring_name(login);
    let had = remembered(&name);
    if !fresh && let Some(token) = had {
        return Ok(token);
    }
    refreshed(namespace, &name, had.as_deref(), &namespace.token_url(), &Keyring, &turn())
}

/// A new access token traded for the refresh token kept under `name`, one
/// process at a time (`turn`'s lock): the grant is read once the lock is
/// held, and the refresh token the answer brings is kept before the lock is
/// let go, so that no one asks with one that has ended. Another thread that
/// brought a token meanwhile (another than `had`) saves the asking.
fn refreshed(namespace: Namespace, name: &str, had: Option<&str>, token_url: &str, store: &dyn Store, turn: &Path) -> Result<String, SyncError> {
    let held: Result<Result<String, SyncError>, String> = sioul_core::filelock::with_lock(turn, || {
        if let Some(token) = remembered(name).filter(|t| Some(t.as_str()) != had) {
            return Ok(Ok(token));
        }
        Ok(refresh(namespace, name, token_url, store))
    });
    held.map_err(SyncError::Disk)?
}

/// `refreshed`, the lock held.
fn refresh(namespace: Namespace, name: &str, token_url: &str, store: &dyn Store) -> Result<String, SyncError> {
    // No grant kept: the page again. The keyring not answering: its error, never a sign-in asked again.
    let grant = load_from(store, name)?.ok_or_else(|| namespace.again())?;
    let mut form = vec![("client_id", grant.client_id.as_str()), ("grant_type", "refresh_token"), ("refresh_token", grant.refresh_token.as_str())];
    form.extend(grant.client_secret.as_deref().map(|secret| ("client_secret", secret)));
    let answer = post(namespace, token_url, &form)?;
    let token = text_of(&answer, "access_token").ok_or_else(|| SyncError::Server("Yahoo gave no access token".into()))?;
    let next = text_of(&answer, "refresh_token").unwrap_or_else(|| grant.refresh_token.clone());
    let waits = UNKEPT.lock().is_ok_and(|u| u.as_ref().is_some_and(|m| m.contains_key(name)));
    if next != grant.refresh_token || waits {
        let renewed = Grant { refresh_token: next, ..grant };
        if let Err(e) = save_in(store, name, &renewed) {
            eprintln!("sioul: Yahoo's new refresh token could not be kept ({e}): held in memory, and written at the next refresh");
            if let Ok(mut unkept) = UNKEPT.lock() {
                unkept.get_or_insert_with(HashMap::new).insert(name.to_string(), renewed);
            }
        }
    }
    remember(name, &token, answer["expires_in"].as_u64().unwrap_or(3600));
    Ok(token)
}

/// Gives a login's access back to Yahoo (or AOL) and forgets it here (its
/// account is removed). Forgotten here even when the server does not answer.
pub fn forget(namespace: Namespace, login: &str) -> Result<(), SyncError> {
    forget_at(namespace, &namespace.keyring_name(login), &namespace.revoke_url(), &Keyring)
}

fn forget_at(namespace: Namespace, name: &str, revoke_url: &str, store: &dyn Store) -> Result<(), SyncError> {
    // The keyring not answering: nothing given back nor forgotten, said.
    if let Some(grant) = load_from(store, name)? {
        let mut form = vec![("client_id", grant.client_id.as_str()), ("token", grant.refresh_token.as_str()), ("token_type_hint", "refresh_token")];
        form.extend(grant.client_secret.as_deref().map(|secret| ("client_secret", secret)));
        let _ = post(namespace, revoke_url, &form);
    }
    forget_access(name);
    if let Ok(mut unkept) = UNKEPT.lock()
        && let Some(map) = unkept.as_mut()
    {
        map.remove(name);
    }
    store.forget(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    /// The keyring, stood in for in memory; `closed`: it takes no write.
    #[derive(Default)]
    struct Memory {
        entries: Mutex<HashMap<String, String>>,
        closed: AtomicBool,
    }

    impl Store for Memory {
        fn get(&self, name: &str) -> Result<Option<String>, SyncError> {
            Ok(self.entries.lock().unwrap().get(name).cloned())
        }
        fn set(&self, name: &str, value: &str) -> Result<(), SyncError> {
            if self.closed.load(Ordering::Relaxed) {
                return Err(SyncError::Keyring("closed".into()));
            }
            assert!(value.len() <= crate::secret::ENTRY_BYTES, "more than Windows keeps");
            self.entries.lock().unwrap().insert(name.into(), value.into());
            Ok(())
        }
        fn forget(&self, name: &str) -> Result<(), SyncError> {
            self.entries.lock().unwrap().remove(name);
            Ok(())
        }
    }

    /// The sign-in's server, stood in for: each answer in turn; the forms asked come back.
    fn endpoint(answers: Vec<(&'static str, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for (status, answer) in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut length, mut line) = (0, String::new());
                while line != "\r\n" {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                asked.push(String::from_utf8(body).unwrap());
                stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes()).unwrap();
            }
            asked
        });
        (format!("http://127.0.0.1:{port}/oauth2/get_token"), server)
    }

    /// A browser's visits to a sign-in's door; the pages it was shown.
    fn browser(sign_in: &SignIn, paths: Vec<String>) -> std::thread::JoinHandle<Vec<String>> {
        let port = sign_in.listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let visit = |path: String| {
                let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").as_bytes()).unwrap();
                let mut answer = String::new();
                let _ = stream.read_to_string(&mut answer);
                answer
            };
            paths.into_iter().map(visit).collect()
        })
    }

    fn lock() -> PathBuf {
        crate::dav::stand_in::home();
        let folder = std::env::temp_dir().join(format!("sioul-yahoo-{}", uuid::Uuid::new_v4()));
        crate::files::create_dir_all(&folder).unwrap();
        folder.join("yahoo-turn")
    }

    fn kept(store: &Memory, name: &str) -> Grant {
        serde_json::from_str(&store.get(name).unwrap().unwrap()).unwrap()
    }

    fn grant_of(refresh_token: &str) -> Grant {
        Grant { client_id: "app".into(), client_secret: None, refresh_token: refresh_token.into(), signed_in: 7 }
    }

    #[test]
    fn a_sign_in_page_with_pkce_for_mail_alone() {
        for (namespace, server) in [(Namespace::Yahoo, "https://api.login.yahoo.com"), (Namespace::Aol, "https://api.login.aol.com")] {
            let sign_in = begin(namespace, " app ").unwrap();
            assert!(sign_in.url.starts_with(&format!("{server}/oauth2/request_auth?client_id=app&redirect_uri=http%3A%2F%2F127.0.0.1%3A")), "{}", sign_in.url);
            assert!(sign_in.url.contains(&format!("&scope=mail-w&code_challenge={}&code_challenge_method=S256&state=", loopback::challenge(&sign_in.verifier))), "{}", sign_in.url);
            assert!(sign_in.verifier.len() >= 43, "RFC 7636: 43 characters at least");
            assert!(!sign_in.url.contains("secret"));
            // Each name's tokens stay at its own server.
            assert!(namespace.token_url().starts_with(server) && namespace.revoke_url().starts_with(server));
        }
        assert_ne!(Namespace::Yahoo.keyring_name("You@Example.org"), Namespace::Aol.keyring_name("you@example.org"));
        assert_eq!(Namespace::Yahoo.keyring_name(" You@Example.org "), "yahoo-mail:you@example.org");
    }

    /// The door: a favicon, another sign-in's answer, then this one's; Cancel; the time up; a No on the page.
    #[test]
    fn yahoo_comes_back_here() {
        let sign_in = begin(Namespace::Yahoo, "app").unwrap();
        let visits = browser(&sign_in, vec!["/favicon.ico".into(), "/?state=another&code=stolen".into(), "/?state=another&error=access_denied".into(), format!("/?code=the-code&state={}", sign_in.state)]);
        assert_eq!(wait_for_code(&sign_in, Duration::from_secs(10), &AtomicBool::new(false)).unwrap(), "the-code");
        assert!(visits.join().unwrap()[0].starts_with("HTTP/1.1 404"));
        let other = begin(Namespace::Yahoo, "app").unwrap();
        assert_eq!(wait_for_code(&other, Duration::from_secs(10), &AtomicBool::new(true)), Err(SyncError::Said(CANCELLED, String::new())));
        assert_eq!(wait_for_code(&other, Duration::ZERO, &AtomicBool::new(false)), Err(SyncError::Said(TIMEOUT, String::new())));
        let declined = begin(Namespace::Yahoo, "app").unwrap();
        let visits = browser(&declined, vec![format!("/?error=access_denied&state={}", declined.state)]);
        assert_eq!(wait_for_code(&declined, Duration::from_secs(10), &AtomicBool::new(false)), Err(SyncError::Said(DECLINED, String::new())));
        visits.join().unwrap();
    }

    /// The code traded for a grant: without a secret, unless the build has one.
    #[test]
    fn the_code_brings_a_grant() {
        for (secret, login) in [(None, "public@example.org"), (Some("not-one"), "confidential@example.org")] {
            let store = Memory::default();
            let (url, server) = endpoint(vec![("200 OK", r#"{"access_token":"AT","refresh_token":"RT","expires_in":3600,"token_type":"bearer"}"#)]);
            let sign_in = begin(Namespace::Yahoo, "app").unwrap();
            let visits = browser(&sign_in, vec![format!("/?code=the-code&state={}", sign_in.state)]);
            let mut wanted = loopback::query(&[("client_id", "app"), ("code", "the-code"), ("redirect_uri", &sign_in.redirect), ("grant_type", "authorization_code"), ("code_verifier", &sign_in.verifier)]);
            wanted.push_str(secret.map(|_| "&client_secret=not-one").unwrap_or_default());
            let grant = finish_at(sign_in, "app", secret, login, &AtomicBool::new(false), &url, &store).unwrap();
            visits.join().unwrap();
            assert_eq!(server.join().unwrap(), vec![wanted]);
            let name = Namespace::Yahoo.keyring_name(login);
            assert_eq!(kept(&store, &name), grant);
            assert_eq!(remembered(&name).as_deref(), Some("AT"));
            let printed = format!("{grant:?}");
            assert!(!printed.contains("RT") && !printed.contains("not-one"), "{printed}");
        }
    }

    /// Each refresh may bring a new token: the newest kept, the next asked
    /// with it, even when the keyring took no write in between.
    #[test]
    fn a_renewed_token_is_never_lost() {
        let (store, turn, name) = (Memory::default(), lock(), "yahoo-mail:rotation@example.org");
        save_in(&store, name, &grant_of("RT1")).unwrap();
        let (url, server) = endpoint(vec![
            ("200 OK", r#"{"access_token":"AT1","refresh_token":"RT2","expires_in":3600}"#),
            ("200 OK", r#"{"access_token":"AT2","refresh_token":"RT3","expires_in":3600}"#),
            ("200 OK", r#"{"access_token":"AT3","expires_in":3600}"#),
        ]);
        let ask = |had: Option<&str>| refreshed(Namespace::Yahoo, name, had, &url, &store, &turn).unwrap();
        assert_eq!(ask(None), "AT1");
        assert_eq!((kept(&store, name).refresh_token.as_str(), kept(&store, name).signed_in), ("RT2", 7), "the sign-in's time stays");
        store.closed.store(true, Ordering::Relaxed);
        assert_eq!(ask(Some("AT1")), "AT2");
        assert_eq!(kept(&store, name).refresh_token, "RT2", "the write refused");
        store.closed.store(false, Ordering::Relaxed);
        assert_eq!(ask(Some("AT2")), "AT3");
        assert_eq!(kept(&store, name).refresh_token, "RT3", "written at the next refresh");
        let asked = server.join().unwrap();
        for (form, token) in asked.iter().zip(["RT1", "RT2", "RT3"]) {
            assert_eq!(form, &loopback::query(&[("client_id", "app"), ("grant_type", "refresh_token"), ("refresh_token", token)]));
        }
    }

    /// Several threads whose token was refused at once: one question, one answer for all.
    #[test]
    fn refreshes_at_once_ask_once() {
        let (store, turn, name) = (Arc::new(Memory::default()), lock(), "aol-mail:at-once@example.org");
        save_in(&*store, name, &grant_of("RT1")).unwrap();
        remember(name, "stale", 3600);
        let (url, server) = endpoint(vec![("200 OK", r#"{"access_token":"new","refresh_token":"RT2","expires_in":3600}"#)]);
        let asking: Vec<_> = (0..4)
            .map(|_| {
                let (store, turn, url) = (store.clone(), turn.clone(), url.clone());
                std::thread::spawn(move || refreshed(Namespace::Aol, name, Some("stale"), &url, &*store, &turn))
            })
            .collect();
        for thread in asking {
            assert_eq!(thread.join().unwrap().as_deref(), Ok("new"));
        }
        assert_eq!(server.join().unwrap().len(), 1);
    }

    #[test]
    fn refusals_are_said_for_what_they_are() {
        let (store, turn, name) = (Memory::default(), lock(), "aol-mail:refused@example.org");
        assert_eq!(refreshed(Namespace::Aol, name, None, "http://127.0.0.1:9/", &store, &turn), Err(SyncError::Login(AOL_AGAIN.into())), "none kept: nothing asked");
        save_in(&store, name, &grant_of("RT1")).unwrap();
        let (url, server) = endpoint(vec![("400 Bad Request", r#"{"error":"invalid_grant"}"#), ("401 Unauthorized", r#"{"error":"invalid_client"}"#), ("503 Service Unavailable", "busy")]);
        for expected in [SyncError::Login(AOL_AGAIN.into()), SyncError::Login(UNKNOWN_APP.into()), SyncError::Server("Yahoo: 503".into())] {
            assert_eq!(refreshed(Namespace::Aol, name, None, &url, &store, &turn), Err(expected));
        }
        server.join().unwrap();
        assert_eq!(kept(&store, name).refresh_token, "RT1", "a refusal forgets nothing");
        assert_eq!(refusal(Namespace::Yahoo, 400, "invalid_grant"), SyncError::Login(YAHOO_AGAIN.into()));
        // Each has its sentence, in both languages.
        for language in ["en", "fr"] {
            let tr = sioul_core::i18n::Translator::new(language);
            for error in [Namespace::Yahoo.again(), Namespace::Aol.again(), SyncError::Login(UNKNOWN_APP.into()), SyncError::Said(CANCELLED, String::new()), SyncError::Said(TIMEOUT, String::new()), SyncError::Said(DECLINED, String::new()), SyncError::Said(OTHER_HOST, "imap.example.org".into())] {
                let said = error.sentence(&tr, "home");
                assert!(!said.contains("yahoo-") && !said.contains("sync-error-login"), "{language}: {said}");
            }
            assert!(Namespace::Aol.again().sentence(&tr, "home").contains("AOL"));
        }
    }

    /// An account removed gives its access back, and is forgotten even when Yahoo does not answer.
    #[test]
    fn a_removed_account_gives_its_access_back() {
        let (store, name) = (Memory::default(), "yahoo-mail:removed@example.org");
        save_in(&store, name, &grant_of("RT1")).unwrap();
        remember(name, "AT", 3600);
        let (url, server) = endpoint(vec![("200 OK", "{}")]);
        forget_at(Namespace::Yahoo, name, &url, &store).unwrap();
        assert_eq!(server.join().unwrap(), vec!["client_id=app&token=RT1&token_type_hint=refresh_token".to_string()]);
        assert_eq!((store.get(name).unwrap(), remembered(name)), (None, None));
        save_in(&store, name, &grant_of("RT1")).unwrap();
        forget_at(Namespace::Yahoo, name, "http://127.0.0.1:9/", &store).unwrap();
        assert_eq!(store.get(name).unwrap(), None);
    }
}
