// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One clock per host, shared by every sync of this device (docs/servers.md).
//!
//! A server that answers 429 (too many requests) or 503 (unavailable), or an
//! IMAP server that says `[UNAVAILABLE]` or `[LIMIT]` at login (RFC 5530),
//! asked Sioul to wait. Its `Retry-After` is kept (seconds or a date, RFC
//! 9110 §10.2.3); without one, Sioul waits a minute, then twice as long each
//! time it is asked again, up to an hour, each wait moved a little at
//! random so that devices behind one address do not come back at the same
//! second. Meanwhile every request of this device to that host waits too:
//! the calendars' and contacts' sync, the sharing's pulls and sends, the
//! notes' folder, mail. None is sent; each says when it tries again.
//!
//! A password the server refused is never sent again by itself: the host
//! and the login are marked refused, and every request with that login to
//! that host stops before the network, until a new password is saved
//! (`secret::save`), the person asks ("Sync now", trying an account), or a
//! request with it goes through. Servers count failed logins by address
//! (Nextcloud's brute-force protection slows, then refuses, every device
//! behind it after ten in half an hour), so one device trying a refused
//! password every minute would lock the others out.
//!
//! Kept in `$XDG_STATE_HOME/sioul/hosts.toml`, this device's alone (never
//! shared), so that the window, `sioul sync` and a phone's background
//! service keep the same clock. A device of an older version neither reads
//! nor writes it: it goes on as before.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::SyncError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// The file's shape: raised with a migration if it changes.
const VERSION: u32 = 1;

/// The first wait without `Retry-After` (seconds), doubled each time after.
pub const FIRST_WAIT: i64 = 60;
/// The longest wait without `Retry-After` (seconds).
pub const LONGEST_WAIT: i64 = 3600;
/// The longest `Retry-After` taken as said (seconds): a server asking for
/// more is asked again after a day.
pub const LONGEST_ASKED: i64 = 24 * 3600;

/// What this device knows of the hosts it syncs with.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Hosts {
    #[serde(default)]
    version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    host: BTreeMap<String, Host>,
}

/// One host (`name:port`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Host {
    /// Nothing is sent there before this (Unix seconds); 0 for no wait.
    #[serde(default, skip_serializing_if = "is_zero")]
    until: i64,
    /// How many times in a row it asked to wait, for the next wait's length.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    asked: u32,
    /// The logins it refused, and what it said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    refused: Vec<Refused>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Refused {
    login: String,
    /// When (Unix seconds).
    at: i64,
    /// The server's words, said again with each request kept back.
    #[serde(default)]
    said: String,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// One process at a time reads and writes the file; between processes, the
/// last write wins (a wait lost is only asked again).
static LOCK: Mutex<()> = Mutex::new(());

fn path() -> PathBuf {
    sioul_core::config::state_dir().join("hosts.toml")
}

fn load() -> Hosts {
    // No file (the usual case): nothing to wait for, without reading.
    let path = path();
    if !path.present_file() {
        return Hosts::default();
    }
    let hosts: Hosts = crate::files::read_to_string(&path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default();
    // A later shape this version does not know: read as nothing to wait for.
    if hosts.version > VERSION { Hosts::default() } else { hosts }
}

fn save(hosts: &Hosts) {
    let path = path();
    if hosts.host.is_empty() {
        let _ = crate::files::remove_file(&path);
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    let text = format!("# Sioul: the servers that asked this device to wait, or refused its password (never shared).\n{}", toml::to_string(&Hosts { version: VERSION, ..hosts.clone() }).unwrap_or_default());
    let temporary = path.with_extension("toml.new");
    if crate::files::write(&temporary, text).is_ok() {
        let _ = crate::files::rename(&temporary, &path);
    }
}

fn change<T>(edit: impl FnOnce(&mut Hosts) -> T) -> T {
    let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut hosts = load();
    let before = hosts.clone();
    let out = edit(&mut hosts);
    hosts.host.retain(|_, h| h.until > 0 || h.asked > 0 || !h.refused.is_empty());
    if hosts != before {
        save(&hosts);
    }
    out
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// A host as the clock names it: its name in small letters and its port
/// (`example.org:443`), from an address (`https://example.org/dav/`) or a
/// mail server's name and port.
pub fn of_url(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("https", url));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority).to_ascii_lowercase();
    // "[::1]:8080", "example.org:8443", "example.org".
    let has_port = authority.rsplit_once(':').is_some_and(|(before, port)| port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() && (!before.contains(':') || before.ends_with(']')));
    if has_port {
        authority
    } else {
        format!("{authority}:{}", if scheme.eq_ignore_ascii_case("http") { 80 } else { 443 })
    }
}

/// A mail server's name and port, as the clock names it.
pub fn of_server(host: &str, port: u16) -> String {
    format!("{}:{port}", host.trim().trim_end_matches('.').to_ascii_lowercase())
}

/// Whether a request may go to `host` now with `login` (None: a token, not
/// a password): an error that says why not, without the network.
pub fn may_ask(host: &str, login: Option<&str>) -> Result<(), SyncError> {
    may_ask_at(host, login, now())
}

fn may_ask_at(host: &str, login: Option<&str>, now: i64) -> Result<(), SyncError> {
    let hosts = {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        load()
    };
    let Some(known) = hosts.host.get(host) else { return Ok(()) };
    if let Some(refused) = login.and_then(|login| known.refused.iter().find(|r| r.login == login)) {
        return Err(replayed(host, &refused.said));
    }
    if known.until > now {
        return Err(SyncError::Wait { host: host.to_string(), until: known.until, status: 0 });
    }
    Ok(())
}

/// A refusal kept, said again without the network, as the server's refusal
/// was said: Google's and Yahoo's servers, which take app passwords only,
/// with the page where each makes one (`crate::password_refused`), even
/// after a restart. Until 9 December 2026 every refusal kept came back as a
/// bare "refused the password", in the server's words ("Invalid
/// credentials"), Yahoo's page lost. Microsoft's own words stay its own.
/// A refusal kept without words (a server that gave none) is said the same
/// way, its sentence saying no words in their place: until 25 December 2026
/// it came back as "(401)", and Google's and Yahoo's pages were lost
/// (review 45, R45-3).
fn replayed(host: &str, said: &str) -> SyncError {
    if crate::microsoft::message_of(said).is_some() {
        return SyncError::Login(said.to_string());
    }
    // `name:port`, the port taken off ("[::1]:993" keeps its brackets).
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    crate::password_refused(name, said)
}

/// The logins refused on this device, each with its host (`name:port`),
/// whichever request met the refusal: the mail's watcher, sending, a search,
/// a move, the calendars' sync, another process. Kept across restarts.
pub fn logins_refused() -> Vec<(String, String)> {
    let hosts = {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        load()
    };
    hosts.host.into_iter().flat_map(|(host, known)| known.refused.into_iter().map(move |r| (host.clone(), r.login))).collect()
}

/// The hosts `account` sends its password to, as the clock names them: its
/// mail's receiving and sending servers, or its calendars' and contacts'
/// servers (where discovery found them, else the address given). None for
/// an account signed in with Google or Microsoft: no password goes anywhere.
pub fn password_hosts(account: &sioul_core::config::Account) -> Vec<String> {
    if account.auth.is_some() {
        return Vec::new();
    }
    let mut hosts = Vec::new();
    if account.is_dav() {
        let homes = crate::dav::Homes::load(&account.id);
        hosts.extend([homes.calendars, homes.contacts].into_iter().flatten().map(|url| of_url(&url)));
        hosts.extend(account.url.as_deref().map(of_url));
    } else {
        hosts.extend(account.host.as_deref().map(|host| of_server(host, account.port_or_default())));
        hosts.extend(account.smtp_host.as_deref().map(|host| of_server(host, account.smtp_port_or_default())));
    }
    hosts.sort();
    hosts.dedup();
    hosts
}

/// Whether one of `account`'s servers refused its password on this device
/// (`refused`: `logins_refused`): nothing is sent there with it until it is
/// given again or the person asks, so it must be offered to give again,
/// whatever its last sync said.
pub fn refuses(account: &sioul_core::config::Account, refused: &[(String, String)]) -> bool {
    let Some(login) = account.login() else { return false };
    if refused.is_empty() {
        return false;
    }
    password_hosts(account).iter().any(|host| refused.iter().any(|(h, l)| h == host && l == login))
}

/// The host asked to wait (429, 503, an IMAP server's `[UNAVAILABLE]`):
/// `retry_after` as it said it, if it did. The error to return, saying
/// until when.
pub fn asked_to_wait(host: &str, retry_after: Option<&str>) -> SyncError {
    let now = now();
    let jitter = random_fraction();
    let until = change(|hosts| {
        let known = hosts.host.entry(host.to_string()).or_default();
        known.asked = known.asked.saturating_add(1);
        let wait = retry_after.and_then(|said| parse_retry_after(said, now)).unwrap_or_else(|| if quick(host) { 0 } else { backoff(known.asked, jitter) });
        // Never sooner than a wait already running (another process's, a longer one).
        known.until = known.until.max(now + wait);
        known.until
    });
    eprintln!("sioul: {host} asked to wait, until {until} (Unix seconds)");
    SyncError::Wait { host: host.to_string(), until, status: 0 }
}

/// A request to `host` with `login` went through: its waits and its
/// refusal of that login are over. Writes only when something was kept.
pub fn answered(host: &str, login: Option<&str>) {
    {
        let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let hosts = load();
        let Some(known) = hosts.host.get(host) else { return };
        let refused = login.is_some_and(|login| known.refused.iter().any(|r| r.login == login));
        if known.asked == 0 && !refused {
            return;
        }
    }
    change(|hosts| {
        if let Some(known) = hosts.host.get_mut(host) {
            known.asked = 0;
            known.until = 0;
            if let Some(login) = login {
                known.refused.retain(|r| r.login != login);
            }
        }
    });
}

/// The host refused `login`'s password (a 401, an IMAP NO to LOGIN): kept,
/// so that nothing sends it again by itself.
pub fn refused(host: &str, login: &str, said: &str) {
    let now = now();
    change(|hosts| {
        let known = hosts.host.entry(host.to_string()).or_default();
        known.refused.retain(|r| r.login != login);
        known.refused.push(Refused { login: login.to_string(), at: now, said: said.to_string() });
    });
    eprintln!("{}", refused_line(host, login, said));
}

/// The log's line of a refused password (on a phone, logcat's, tag `sioul`): the host and the
/// server's own words (`said`, `server_words`), on one line and at most 300 characters (queue item
/// 15: the phone's refusal had no line to read). Never the login: most servers do not say it, a
/// few do (« `authentication failed for <user>` »), so it is taken out of their words, whatever its
/// case, and so is its part before « @ » where it stands as a word of its own (review 84 R84-5;
/// review 85 R85-5: with `admin@…`, « Please contact your administrator » stays whole, never
/// « Please contact your …istrator »); the password never reaches here.
fn refused_line(host: &str, login: &str, said: &str) -> String {
    let mut said = without(said, login, false);
    if let Some((user, _)) = login.split_once('@')
        && user.trim().chars().count() >= 3
    {
        said = without(&said, user, true);
    }
    let words: String = said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    let said = if words.is_empty() { "no words".to_string() } else { format!("“{words}”") };
    format!("sioul: {host} refused the password, saying {said}; nothing is sent there with it again until it changes")
}

/// `text` with each `words` in it, whatever its case, said « … »; as it was when `words` is blank.
/// `whole`: only where `words` stands as a word of its own, no letter nor digit on either side.
fn without(text: &str, words: &str, whole: bool) -> String {
    let wanted: Vec<char> = words.trim().chars().flat_map(char::to_lowercase).collect();
    if wanted.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        // The words' lowercase letters matched from `i`, a letter of the text at a time.
        let (mut j, mut k) = (i, 0);
        while k < wanted.len() && j < chars.len() {
            let low: Vec<char> = chars[j].to_lowercase().collect();
            if wanted.len() - k < low.len() || wanted[k..k + low.len()] != low[..] {
                break;
            }
            k += low.len();
            j += 1;
        }
        let alone = !whole || ((i == 0 || !chars[i - 1].is_alphanumeric()) && (j == chars.len() || !chars[j].is_alphanumeric()));
        if k == wanted.len() && alone {
            out.push('…');
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Every password refused, of every account, may be tried again, once.
/// The waits a server asked for stay. A password given lifts its own
/// account's alone (`forgive_account`).
pub fn forgive_logins() {
    change(|hosts| {
        for known in hosts.host.values_mut() {
            known.refused.clear();
        }
    });
}

/// What is left of the wait an error says (`SyncError::Wait`); none for any other.
pub fn left(error: &SyncError) -> std::time::Duration {
    match error {
        SyncError::Wait { until, .. } => std::time::Duration::from_secs(u64::try_from(until - now()).unwrap_or(0)),
        _ => std::time::Duration::ZERO,
    }
}

/// The person asked about one account ("Refresh everything"): `login`'s
/// password, refused by `host`, may be tried again, once. Another
/// account's refusal there stays (review of 9 December 2026: lifting every
/// login of a host sent another account's refused password again by itself).
pub fn forgive_login(host: &str, login: &str) {
    change(|hosts| {
        if let Some(known) = hosts.host.get_mut(host) {
            known.refused.retain(|r| r.login != login);
        }
    });
}

/// A password given for `account`: its refusals at each of its servers
/// (`password_hosts`) are lifted, and nobody else's.
pub fn forgive_account(account: &sioul_core::config::Account) {
    let Some(login) = account.login() else { return };
    let hosts = password_hosts(account);
    if hosts.is_empty() {
        return;
    }
    change(|kept| {
        for host in &hosts {
            if let Some(known) = kept.host.get_mut(host) {
                known.refused.retain(|r| r.login != login);
            }
        }
    });
}

/// Every login `host` refused may be tried again, once: a server's own
/// sign-in given again (the sharing's), which no other login shares.
pub fn forgive_host(host: &str) {
    change(|hosts| {
        if let Some(known) = hosts.host.get_mut(host) {
            known.refused.clear();
        }
    });
}

/// The wait before asking again, the `asked`-th time in a row, without
/// `Retry-After`: a minute, doubled each time, an hour at most; moved by
/// `jitter` (0 to 1) within a quarter of it either way, never under a
/// minute nor over an hour.
pub fn backoff(asked: u32, jitter: f64) -> i64 {
    let base = FIRST_WAIT.saturating_mul(1_i64 << asked.saturating_sub(1).min(12)).min(LONGEST_WAIT);
    let moved = base as f64 * (0.75 + 0.5 * jitter.clamp(0.0, 1.0));
    (moved.round() as i64).clamp(FIRST_WAIT, LONGEST_WAIT)
}

/// `Retry-After` as said (RFC 9110 §10.2.3): seconds, or a date; how long
/// from `now`, a day at most, never negative. None when it does not read.
pub fn parse_retry_after(said: &str, now: i64) -> Option<i64> {
    let said = said.trim();
    let wait = if !said.is_empty() && said.chars().all(|c| c.is_ascii_digit()) {
        said.parse::<i64>().ok()?
    } else {
        jiff::fmt::rfc2822::DateTimeParser::new().parse_timestamp(said).ok()?.as_second() - now
    };
    Some(wait.clamp(0, LONGEST_ASKED))
}

/// A fraction from 0 to 1, a new one each time (a version 4 UUID's randomness).
fn random_fraction() -> f64 {
    let bytes = uuid::Uuid::new_v4();
    let n = u32::from_le_bytes(bytes.as_bytes()[..4].try_into().unwrap_or([0; 4]));
    f64::from(n) / f64::from(u32::MAX)
}

/// `every`, moved by up to a tenth either way at random: each device's
/// rounds drift apart instead of meeting at the same second.
pub fn spread(every: std::time::Duration) -> std::time::Duration {
    every.mul_f64(0.9 + 0.2 * random_fraction())
}

/// The hosts whose waits a test checks (`real_waits`): every other stand-in
/// of this crate's tests, meeting a 503 while it tests something else, waits
/// no time without `Retry-After`, and goes on at once as before.
#[cfg(test)]
static REAL: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A test of the waits themselves: `host` waits as a real one does.
#[cfg(test)]
pub(crate) fn real_waits(host: &str) {
    REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(host.to_string());
}

fn quick(host: &str) -> bool {
    #[cfg(test)]
    return !REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|h| h == host);
    #[cfg(not(test))]
    {
        let _ = host;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_named_with_their_port() {
        assert_eq!(of_url("https://Cloud.Example.org/remote.php/dav/"), "cloud.example.org:443");
        assert_eq!(of_url("http://127.0.0.1:8080/cal/"), "127.0.0.1:8080");
        assert_eq!(of_url("https://user@example.org:8443"), "example.org:8443");
        assert_eq!(of_url("https://[::1]:9000/x"), "[::1]:9000");
        assert_eq!(of_server("IMAP.example.org.", 993), "imap.example.org:993");
    }

    #[test]
    fn retry_after_reads_seconds_and_dates() {
        let now = 1_765_000_000;
        assert_eq!(parse_retry_after("120", now), Some(120));
        assert_eq!(parse_retry_after(" 0 ", now), Some(0));
        let date = jiff::fmt::rfc2822::DateTimePrinter::new().timestamp_to_rfc9110_string(&jiff::Timestamp::from_second(now + 600).unwrap()).unwrap();
        assert_eq!(parse_retry_after(&date, now), Some(600));
        // A date gone by: no wait; a week: a day; words: not read.
        let past = jiff::fmt::rfc2822::DateTimePrinter::new().timestamp_to_rfc9110_string(&jiff::Timestamp::from_second(now - 600).unwrap()).unwrap();
        assert_eq!(parse_retry_after(&past, now), Some(0));
        assert_eq!(parse_retry_after("604800", now), Some(LONGEST_ASKED));
        assert_eq!(parse_retry_after("soon", now), None);
    }

    #[test]
    fn backoff_doubles_from_a_minute_to_an_hour_with_jitter() {
        assert_eq!(backoff(1, 0.5), 60);
        assert_eq!(backoff(2, 0.5), 120);
        assert_eq!(backoff(3, 0.5), 240);
        assert_eq!(backoff(7, 0.5), 3600);
        assert_eq!(backoff(40, 0.5), 3600);
        // Moved by a quarter either way, within a minute and an hour.
        assert_eq!(backoff(2, 0.0), 90);
        assert_eq!(backoff(2, 1.0), 150);
        assert_eq!(backoff(1, 0.0), 60);
        assert_eq!(backoff(7, 1.0), 3600);
        let spread = spread(std::time::Duration::from_secs(900)).as_secs();
        assert!((810..=990).contains(&spread), "{spread}");
    }

    #[test]
    fn a_host_waits_and_a_refused_login_stops_until_forgiven() {
        let host = "clock.example.org:443";
        let now = jiff::Timestamp::now().as_second();
        assert!(may_ask(host, Some("jane")).is_ok());
        real_waits(host);
        // Without Retry-After: a minute at least, an hour at most.
        let said = asked_to_wait(host, None);
        assert!(matches!(&said, SyncError::Wait { until, .. } if (now + 60..=now + 3601).contains(until)), "{said:?}");
        answered(host, None);
        // Asked to wait two minutes: nothing goes there meanwhile, whoever asks.
        let said = asked_to_wait(host, Some("120"));
        assert!(matches!(&said, SyncError::Wait { until, .. } if (now + 119..=now + 122).contains(until)), "{said:?}");
        assert!(matches!(may_ask(host, Some("jane")), Err(SyncError::Wait { .. })));
        assert!(matches!(may_ask(host, None), Err(SyncError::Wait { .. })));
        // Another host is not held.
        assert!(may_ask("other.example.org:443", None).is_ok());
        // Once over, it may be asked again.
        assert!(may_ask_at(host, None, now + 200).is_ok());
        answered(host, None);
        assert!(may_ask(host, None).is_ok());
        // A refused password: stopped for that login, not for another one.
        refused(host, "jane", "401");
        assert!(matches!(may_ask(host, Some("jane")), Err(SyncError::Login(_))));
        assert!(may_ask(host, Some("alex")).is_ok());
        assert!(may_ask(host, None).is_ok());
        forgive_host(host);
        assert!(may_ask(host, Some("jane")).is_ok());
        refused(host, "jane", "401");
        answered(host, Some("jane"));
        assert!(may_ask(host, Some("jane")).is_ok());
    }

    /// Yahoo's refusals as Yahoo says them, kept, then said again after a
    /// restart or by another request (the issue of 9 December 2026: a Yahoo
    /// account said "Invalid credentials", its card offered no Password…):
    /// still Yahoo's sentence with its page, still a password to give, and
    /// the account still refused whichever of its servers refused, the
    /// sending one alone too, until it is given or asked again.
    #[test]
    fn a_refusal_kept_is_said_as_its_server_said_it_and_marks_the_account() {
        use crate::AppPasswords;
        let mut account = sioul_core::config::Account::imap("yahoo-relogin", "relogin@yahoo.example", "imap.mail.yahoo.com", 9931, sioul_core::config::Security::Tls, None);
        account.smtp_host = Some("smtp.mail.yahoo.com".into());
        account.smtp_port = Some(4651);
        let (imap, smtp) = (of_server("imap.mail.yahoo.com", 9931), of_server("smtp.mail.yahoo.com", 4651));
        assert_eq!(password_hosts(&account), vec![imap.clone(), smtp.clone()]);
        let login = "relogin@yahoo.example";
        assert!(!refuses(&account, &logins_refused()));
        // Receiving: Yahoo's IMAP words.
        refused(&imap, login, "[AUTHENTICATIONFAILED] LOGIN Invalid credentials");
        let again = may_ask(&imap, Some(login)).unwrap_err();
        assert_eq!(again, SyncError::AppPassword(AppPasswords::Yahoo, "[AUTHENTICATIONFAILED] LOGIN Invalid credentials".into()));
        assert!(again.wants_password() && again.is_lasting());
        assert!(refuses(&account, &logins_refused()));
        // "Sync now" forgives the receiving server: the account is free again.
        forgive_host(&imap);
        assert!(!refuses(&account, &logins_refused()));
        // Sending alone: Yahoo's 535, the same.
        refused(&smtp, login, "Authentication failed");
        assert!(matches!(may_ask(&smtp, Some(login)), Err(SyncError::AppPassword(AppPasswords::Yahoo, _))));
        assert!(refuses(&account, &logins_refused()), "a refusal at the sending server marks the account too");
        // Another login on the same servers is not this account's.
        let mut someone = account.clone();
        someone.username = Some("someone-else".into());
        assert!(!refuses(&someone, &logins_refused()));
        // Signed in with Google or Microsoft: no password, never marked.
        let mut google = account.clone();
        google.auth = Some("google".into());
        assert!(password_hosts(&google).is_empty() && !refuses(&google, &logins_refused()));
        // Another server's words, kept: its own, a bare 401 too.
        refused("relogin.example.org:993", login, "[AUTHENTICATIONFAILED] Authentication failed.");
        assert_eq!(may_ask("relogin.example.org:993", Some(login)), Err(SyncError::Login("[AUTHENTICATIONFAILED] Authentication failed.".into())));
        // A refusal kept without words: a bare refusal, never "(401)"; Google's and Yahoo's
        // with their page all the same (review 45, R45-3).
        refused("relogin.example.org:443", login, "");
        assert_eq!(may_ask("relogin.example.org:443", Some(login)), Err(SyncError::Login(String::new())));
        refused("imap.gmail.com:993", login, "");
        assert_eq!(may_ask("imap.gmail.com:993", Some(login)), Err(SyncError::AppPassword(AppPasswords::Google, String::new())));
        refused("imap.mail.yahoo.com:993", login, "");
        assert_eq!(may_ask("imap.mail.yahoo.com:993", Some(login)), Err(SyncError::AppPassword(AppPasswords::Yahoo, String::new())));
        forgive_host("imap.gmail.com:993");
        forgive_host("imap.mail.yahoo.com:993");
        // Another account on the same servers, refused too: a password given for one, or a
        // refresh of one, lifts its own refusals alone (the review of 9 December 2026).
        let mut other = account.clone();
        other.username = Some("relogin-other@yahoo.example".into());
        refused(&smtp, "relogin-other@yahoo.example", "Authentication failed");
        forgive_account(&account);
        assert!(!refuses(&account, &logins_refused()));
        assert!(refuses(&other, &logins_refused()), "the other account stays refused");
        assert!(may_ask(&smtp, Some(login)).is_ok() && may_ask(&smtp, Some("relogin-other@yahoo.example")).is_err());
        refused(&imap, login, "[AUTHENTICATIONFAILED] LOGIN Invalid credentials");
        forgive_login(&imap, "relogin-other@yahoo.example");
        assert!(refuses(&account, &logins_refused()), "a refresh of another login lifts nothing of this one");
        forgive_login(&imap, login);
        forgive_account(&other);
        assert!(!refuses(&account, &logins_refused()) && !refuses(&other, &logins_refused()));
        assert!(may_ask(&smtp, Some(login)).is_ok());
    }

    /// A refused password's log line says the server's own words on one line, capped, and
    /// nothing of the login (queue item 15: the phone's logcat held no line of it).
    #[test]
    fn a_refusal_s_log_line_holds_the_server_s_words_alone() {
        let line = refused_line("imap.gmail.com:993", "someone@example.org", "[AUTHENTICATIONFAILED] Invalid\r\n credentials (Failure)");
        assert_eq!(line, "sioul: imap.gmail.com:993 refused the password, saying “[AUTHENTICATIONFAILED] Invalid credentials (Failure)”; nothing is sent there with it again until it changes");
        assert!(!line.contains('\n'));
        assert!(refused_line("h", "someone@example.org", "").contains("saying no words"));
        let long = refused_line("h", "someone@example.org", &"x".repeat(1000));
        assert!(long.matches('x').count() == 300, "{long}");
        // A server that says the login (review 84 R84-5): taken out, whatever its case, and its
        // part before « @ » too; other words kept.
        let echoed = refused_line("mail.example.org:993", "Someone@Example.org", "authentication failed for SOMEONE@example.org (user someone)");
        assert!(!echoed.to_lowercase().contains("someone"), "{echoed}");
        assert!(echoed.contains("“authentication failed for … (user …)”"), "{echoed}");
        assert_eq!(without("Ünïcode ÜNÏ", "ünï", false), "…code …");
        assert_eq!(without("as it was", "  ", false), "as it was");
        // Review 85 R85-5: the part before « @ » only as a word of its own; the whole login anywhere.
        let admin = refused_line("mail.example.org:993", "admin@example.org", "Please contact your Administrator (user Admin, admin@example.org)");
        assert!(admin.contains("“Please contact your Administrator (user …, …)”"), "{admin}");
        assert_eq!(without("Ünïcode ÜNÏ", "ünï", true), "Ünïcode …");
        assert_eq!(without("info: more info, info2", "info", true), "…: more …, info2");
    }
}
