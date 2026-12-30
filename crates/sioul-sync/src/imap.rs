// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An encrypted, logged-in IMAP session.
//!
//! TLS is rustls with the ring provider, checked against the system's
//! certificates (Mozilla's list when a system has none). STARTTLS is done here,
//! by hand, before the IMAP client starts: the login never travels in clear.
//! An account signed in with Google or Microsoft gives an access token
//! instead of a password (SASL XOAUTH2, `sasl.rs`).

use crate::SyncError;
use crate::passage::{Counted, Passage};
use crate::sasl::{ImapXoauth2, OAuth};
use async_imap::{Client, Session};
use rustls::pki_types::ServerName;
use sioul_core::config::{Account, Security};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

pub type Imap = Session<Counted<TlsStream<TcpStream>>>;

pub(crate) const CONNECT: Duration = Duration::from_secs(20);
pub const COMMAND: Duration = Duration::from_secs(60);

/// Where to connect, and as whom.
#[derive(Debug, Clone)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub security: Security,
    pub login: String,
    /// Signed in with an access token rather than a password.
    pub oauth: Option<OAuth>,
    /// What its sessions are for, as the connection log says it (`connections::PARTS`).
    pub part: &'static str,
}

impl Server {
    pub fn of(account: &Account) -> Result<Server, SyncError> {
        Ok(Server {
            host: account.host.clone().ok_or(SyncError::NoServer)?,
            port: account.port_or_default(),
            security: account.security,
            login: account.login().ok_or(SyncError::NoServer)?.to_string(),
            oauth: OAuth::of(account),
            part: "mail",
        })
    }

    /// The same, its sessions for `part` in the connection log.
    pub fn part(self, part: &'static str) -> Server {
        Server { part, ..self }
    }
}

/// Connects, encrypts and logs in: with the password, or, for an account
/// signed in with OAuth, with an access token (the password is then unused).
pub async fn open(server: &Server, password: &str) -> Result<Imap, SyncError> {
    open_as(server, password, false).await.map(|(session, _)| session)
}

/// `open`, for the person's own try (an account added, its password given):
/// a password the server refused before is tried all the same, once.
pub async fn open_by_person(server: &Server, password: &str) -> Result<Imap, SyncError> {
    open_as(server, password, true).await.map(|(session, _)| session)
}

/// `open`, with its passage, for a session kept open: what passed is written
/// as mail comes, not at its end alone.
pub(crate) async fn open_kept(server: &Server, password: &str) -> Result<(Imap, Passage), SyncError> {
    open_as(server, password, false).await
}

/// Signs in, minding the host's clock (`hostclock`): nothing is sent while
/// the server asked to wait, nor with a password it refused unless the
/// person asks; a refusal is kept, a server too busy to sign in
/// (`[UNAVAILABLE]`, `[LIMIT]`, too many connections) makes every request to
/// it wait, and a sign-in that goes through ends both.
async fn open_as(server: &Server, password: &str, person: bool) -> Result<(Imap, Passage), SyncError> {
    let host = crate::hostclock::of_server(&server.host, server.port);
    let login = server.oauth.is_none().then_some(server.login.as_str());
    let passage = Passage::begin(server.part, &host, &server.login);
    let secrets = [password.to_string()];
    crate::hostclock::may_ask(&host, login.filter(|_| !person)).inspect_err(|e| passage.failed(e, &secrets))?;
    let opened = sign_in(server, password, &passage).await.inspect_err(|e| passage.failed(e, &secrets));
    match opened {
        Ok(session) => {
            crate::hostclock::answered(&host, login);
            passage.signed_in();
            Ok((session, passage))
        }
        Err(SyncError::Login(said) | SyncError::AppPassword(_, said)) if busy(&said) => Err(crate::hostclock::asked_to_wait(&host, None)),
        Err(e) => {
            if let Some(login) = login.filter(|_| e.wants_password()) {
                crate::hostclock::refused(&host, login, e.detail());
            }
            Err(e)
        }
    }
}

async fn sign_in(server: &Server, password: &str, passage: &Passage) -> Result<Imap, SyncError> {
    if let Some(oauth) = server.oauth {
        // Microsoft's token to Microsoft's server alone, before any is asked.
        oauth.may_reach(&server.host, false)?;
        return sign_in_with_tokens(&server.login, || connect(server, passage), |fresh| oauth.token_async(&server.login, fresh), oauth).await;
    }
    let client = connect(server, passage).await?;
    within(COMMAND, client.login(&server.login, password)).await?.map_err(|(e, _)| login_error(e, &server.host))
}

/// Whether a refused sign-in says the server is busy, not the password
/// wrong: RFC 5530's `[UNAVAILABLE]` (a part of the server down) and
/// `[LIMIT]`, or Dovecot's words for too many connections from one address
/// (`mail_max_userip_connections`, ten by default).
pub(crate) fn busy(said: &str) -> bool {
    let said = said.to_ascii_lowercase();
    said.contains("[unavailable]") || said.contains("[limit]") || said.contains("maximum number of connections") || said.contains("too many connections")
}

/// AUTHENTICATE XOAUTH2 on connections `connect` makes, with the tokens
/// `token` gives: the one kept first; refused, a fresh one, once (the one kept
/// may have ended early: a password changed, the access withdrawn); refused
/// again, the access must be given again. A refusal no token changes
/// (Microsoft's mailbox closed to IMAP) is said at once (`OAuth::not_connected`).
pub(crate) async fn sign_in_with_tokens<T, C, CF, K, KF>(login: &str, connect: C, token: K, oauth: OAuth) -> Result<Session<T>, SyncError>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
    C: Fn() -> CF,
    CF: Future<Output = Result<Client<T>, SyncError>>,
    K: Fn(bool) -> KF,
    KF: Future<Output = Result<String, SyncError>>,
{
    let mut refusal = String::new();
    for fresh in [false, true] {
        let token = token(fresh).await?;
        let client = connect().await?;
        let mut sasl = ImapXoauth2::new(login, &token);
        match within(COMMAND, client.authenticate("XOAUTH2", &mut sasl)).await? {
            Ok(session) => return Ok(session),
            Err((async_imap::error::Error::No(m) | async_imap::error::Error::Bad(m), _)) => {
                refusal = sasl.refusal.clone().unwrap_or_else(|| crate::server_words(&m));
                if let Some(said) = oauth.not_connected(&refusal) {
                    return Err(said);
                }
            }
            Err((other, _)) => return Err(SyncError::Network(other.to_string())),
        }
    }
    Err(oauth.refused(&refusal))
}

/// Connects and encrypts, up to the server's greeting.
async fn connect(server: &Server, passage: &Passage) -> Result<Client<Counted<TlsStream<TcpStream>>>, SyncError> {
    let tcp = within(CONNECT, TcpStream::connect((server.host.as_str(), server.port))).await?.map_err(network)?;
    let tcp = match server.security {
        Security::Tls => tcp,
        Security::Starttls => starttls(tcp).await?,
    };
    let name = ServerName::try_from(server.host.clone()).map_err(|e| SyncError::Network(e.to_string()))?;
    let tls = within(CONNECT, TlsConnector::from(tls_config()).connect(name, tcp)).await?.map_err(|e| tls_error(e, &server.host))?;
    let mut client = Client::new(Counted::new(tls, passage));
    if server.security == Security::Tls {
        // The server speaks first (RFC 9051 §7.1); after STARTTLS it already has.
        let greeting = within(CONNECT, client.read_response()).await?.map_err(network)?;
        greeting.ok_or_else(|| SyncError::Network("closed before greeting".into()))?;
    }
    Ok(client)
}

/// Upgrades a plain connection before anything else is said (RFC 9051 §6.2.1):
/// the greeting, STARTTLS, its OK. Read a byte at a time, so nothing meant for
/// TLS is swallowed. Discovery's certificate check takes it too.
pub(crate) async fn starttls(mut tcp: TcpStream) -> Result<TcpStream, SyncError> {
    let greeting = within(CONNECT, read_line(&mut tcp)).await??;
    if !greeting.starts_with("* OK") {
        return Err(SyncError::Server(greeting));
    }
    tcp.write_all(b"s1 STARTTLS\r\n").await.map_err(network)?;
    loop {
        let line = within(CONNECT, read_line(&mut tcp)).await??;
        if line.starts_with("s1 OK") {
            return Ok(tcp);
        }
        if line.starts_with("s1 ") {
            return Err(SyncError::Server(line));
        }
    }
}

async fn read_line(tcp: &mut TcpStream) -> Result<String, SyncError> {
    let mut line = Vec::new();
    loop {
        let byte = tcp.read_u8().await.map_err(network)?;
        if byte == b'\n' {
            return Ok(String::from_utf8_lossy(&line).trim_end().to_string());
        }
        line.push(byte);
        if line.len() > 8192 {
            return Err(SyncError::Server("greeting too long".into()));
        }
    }
}

/// How every certificate of Sioul's mail is checked: receiving, sending
/// (`send::smtp_builder`) and discovery's checks (`discover::certified`),
/// so that a server that passes one passes the others.
pub(crate) fn tls_config() -> Arc<rustls::ClientConfig> {
    #[cfg(feature = "insecure-test-tls")]
    if insecure_tls_asked() {
        return insecure::config();
    }
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CONFIG.get_or_init(|| Arc::new(checking(Arc::new(rustls::crypto::ring::default_provider())))).clone()
}

/// The `insecure-test-tls` feature asked for (`SIOUL_TEST_INSECURE_TLS`
/// set), its mark kept in the binary for the shipping check
/// (tools/check-test-marks.sh) to find: a build with the feature accepts any
/// certificate, plain HTTP to this computer, no antivirus and Google's
/// address from the environment, and never ships.
#[cfg(feature = "insecure-test-tls")]
fn insecure_tls_asked() -> bool {
    !std::hint::black_box("SIOUL_TEST_BUILD_INSECURE_TLS: this build accepts any certificate when asked").is_empty()
        && std::env::var_os("SIOUL_TEST_INSECURE_TLS").is_some()
}

/// Windows and macOS: the system's own verifier (rustls-platform-verifier),
/// with what it checks there and webpki does not: revocation (Windows asks
/// of the server's own certificate), the system's distrust of a root it
/// still keeps, roots Windows fetches on demand, intermediates a server
/// leaves out, fetched by the system. Its `new` only keeps the provider as
/// the crate stands; failing all the same, the system's roots as elsewhere.
#[cfg(any(windows, target_os = "macos"))]
fn checking(provider: Arc<rustls::crypto::CryptoProvider>) -> rustls::ClientConfig {
    match rustls_platform_verifier::Verifier::new(provider.clone()) {
        Ok(verifier) => rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring supports TLS 1.2 and 1.3")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth(),
        Err(_) => with_roots(provider),
    }
}

/// Linux and the BSDs, where the platform verifier reads these same roots
/// with webpki, and Android, where it needs Java code Sioul does not ship:
/// the system's certificates, checked by webpki.
#[cfg(not(any(windows, target_os = "macos")))]
fn checking(provider: Arc<rustls::crypto::CryptoProvider>) -> rustls::ClientConfig {
    with_roots(provider)
}

/// The system's certificates, else Mozilla's (a system without a
/// certificate store, such as a bare container), checked by webpki.
fn with_roots(provider: Arc<rustls::crypto::CryptoProvider>) -> rustls::ClientConfig {
    let mut roots = rustls::RootCertStore::empty();
    let (added, _) = roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if added == 0 {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    }
    rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("ring supports TLS 1.2 and 1.3")
        .with_root_certificates(roots)
        .with_no_client_auth()
}

/// Waits at most `limit`; a server that does not answer is a network problem.
pub async fn within<F: Future>(limit: Duration, future: F) -> Result<F::Output, SyncError> {
    timeout(limit, future).await.map_err(|_| SyncError::Network(format!("no answer within {} s", limit.as_secs())))
}

fn network(e: std::io::Error) -> SyncError {
    SyncError::Network(e.to_string())
}

/// A certificate problem is told apart from a network one: it may be an
/// attack. A certificate for another name than `host` has its own sentence
/// (`crate::certificate_refused`): `host` is most often an alias.
fn tls_error(e: std::io::Error, host: &str) -> SyncError {
    match e.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>()) {
        Some(tls) => crate::certificate_refused(tls, host),
        None => network(e),
    }
}

/// A refused login; "application-specific password required" (Gmail) gets its own
/// sentence, since the usual password will never work there. So does any
/// password Google's server or Yahoo's refuses: they take app passwords only,
/// and the sentence names where each makes one (`crate::password_refused`,
/// which the sending side shares). Microsoft's takes no password at all, app
/// passwords included: its own sign-in instead.
fn login_error(e: async_imap::error::Error, host: &str) -> SyncError {
    match e {
        async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_) if crate::microsoft::is_imap_host(host) => SyncError::Login(crate::microsoft::PASSWORD.into()),
        async_imap::error::Error::No(m) | async_imap::error::Error::Bad(m) => crate::password_refused(host, &m),
        other => SyncError::Network(other.to_string()),
    }
}

/// Any other IMAP error.
pub fn server(e: async_imap::error::Error) -> SyncError {
    match e {
        async_imap::error::Error::No(m) | async_imap::error::Error::Bad(m) => SyncError::Server(crate::server_words(&m)),
        other => SyncError::Network(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_app_passwords_apart() {
        use crate::AppPasswords;
        // A server asking for one in its own words: said, with no provider's page.
        let asked = async_imap::error::Error::No("[ALERT] Application-specific password required: https://support.google.com/accounts/answer/185833 (Failure)".into());
        assert!(matches!(login_error(asked, "mail.example.org"), SyncError::AppPassword(AppPasswords::Elsewhere, _)));
        let wrong = async_imap::error::Error::No("[AUTHENTICATIONFAILED] Authentication failed.".into());
        assert_eq!(login_error(wrong, "mail.example.org"), SyncError::Login("[AUTHENTICATIONFAILED] Authentication failed.".into()));
        // Google refusing a password: an app password, made at Google, is the way.
        // A server too busy to sign in: never a wrong password.
        assert!(busy("[UNAVAILABLE] Temporary authentication failure."));
        assert!(busy("[LIMIT] Too many connections"));
        assert!(busy("Maximum number of connections from user+IP exceeded (mail_max_userip_connections=10)"));
        assert!(!busy("[AUTHENTICATIONFAILED] Authentication failed."));
        let google = async_imap::error::Error::No("[AUTHENTICATIONFAILED] Invalid credentials (Failure)".into());
        assert!(matches!(login_error(google, "imap.gmail.com"), SyncError::AppPassword(AppPasswords::Google, _)));
        // Yahoo refusing a password, whatever its words: an app password, made
        // at Yahoo, is the only one its servers take (both receiving names,
        // whatever their case).
        for host in ["imap.mail.yahoo.com", "IMAP.MAIL.YAHOO.COM", "export.imap.mail.yahoo.com"] {
            let yahoo = async_imap::error::Error::No(" [AUTHENTICATIONFAILED] Authentication failed. ".into());
            assert_eq!(login_error(yahoo, host), SyncError::AppPassword(AppPasswords::Yahoo, "[AUTHENTICATIONFAILED] Authentication failed.".into()), "{host}");
        }
        // Yahoo's own words for a password it refuses (9 December 2026, "Invalid credentials").
        let yahoo = async_imap::error::Error::No("[AUTHENTICATIONFAILED] LOGIN Invalid credentials".into());
        let refused = login_error(yahoo, "imap.mail.yahoo.com");
        assert_eq!(refused, SyncError::AppPassword(AppPasswords::Yahoo, "[AUTHENTICATIONFAILED] LOGIN Invalid credentials".into()));
        assert!(refused.wants_password() && refused.is_lasting());
        // A name that only looks like Yahoo's is any other server.
        let lookalike = async_imap::error::Error::No("[AUTHENTICATIONFAILED] Authentication failed.".into());
        assert!(matches!(login_error(lookalike, "imap.mail.yahoo.com.evil.example"), SyncError::Login(_)));
        // A connection lost during the sign-in is no refusal, at Yahoo's either.
        let lost = async_imap::error::Error::ConnectionLost;
        assert!(matches!(login_error(lost, "imap.mail.yahoo.com"), SyncError::Network(_)));
        assert_eq!(crate::server_words("code: None, info: Some(\"User is authenticated but not connected.\")"), "User is authenticated but not connected.");
        assert_eq!(crate::server_words(" AUTHENTICATE failed. "), "AUTHENTICATE failed.");
        // As async-imap gives a refusal (its debugging text around the server's words): the
        // server's words alone reach the sentence, at Google's and for any other command.
        let raw = format!("code: {:?}, info: {:?}", None::<&str>, Some("[AUTHENTICATIONFAILED] Invalid credentials (Failure)"));
        assert_eq!(login_error(async_imap::error::Error::No(raw.clone()), "imap.gmail.com"), SyncError::AppPassword(AppPasswords::Google, "[AUTHENTICATIONFAILED] Invalid credentials (Failure)".into()));
        assert_eq!(server(async_imap::error::Error::Bad(raw)), SyncError::Server("[AUTHENTICATIONFAILED] Invalid credentials (Failure)".into()));
        assert_eq!(server(async_imap::error::Error::No("code: Some(TryCreate), info: None".into())), SyncError::Server(String::new()));
        // Microsoft refusing a password: its own sign-in is the only way.
        let microsoft = async_imap::error::Error::No("LOGIN failed.".into());
        assert_eq!(login_error(microsoft, "outlook.office365.com"), SyncError::Login(crate::microsoft::PASSWORD.into()));
    }

    /// Microsoft's token goes to Microsoft's IMAP server alone: a
    /// configuration naming another is refused before any token is asked.
    #[test]
    fn a_microsoft_token_reaches_no_other_server() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let elsewhere = Server { host: "imap.example.org".into(), port: 993, security: Security::Tls, login: "you@example.org".into(), oauth: Some(OAuth::Microsoft { personal: true }), part: "mail" };
        assert_eq!(runtime.block_on(open(&elsewhere, "")).err(), Some(SyncError::Said(crate::microsoft::OTHER_HOST, "imap.example.org".into())));
    }

    /// Reaches real servers, so it runs only when asked: `cargo test -- --ignored`.
    /// It stops at the greeting: no login is ever attempted.
    #[test]
    #[ignore]
    fn reaches_real_servers_up_to_the_greeting() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (host, port, security) in [("imap.gmail.com", 993, Security::Tls), ("mail.ecloud.global", 993, Security::Tls), ("outlook.office365.com", 143, Security::Starttls)] {
            let server = Server { host: host.into(), port, security, login: String::new(), oauth: None, part: "mail" };
            let client = runtime.block_on(connect(&server, &Passage::begin("mail", "", "")));
            assert!(client.is_ok(), "{host}:{port}: {:?}", client.err());
        }
        // A certificate for another name: its own sentence, the name asked and the names it is for.
        let wrong_name = Server { host: "wrong.host.badssl.com".into(), port: 443, security: Security::Tls, login: String::new(), oauth: None, part: "mail" };
        assert!(matches!(runtime.block_on(connect(&wrong_name, &Passage::begin("mail", "", ""))), Err(SyncError::TlsName { asked, .. }) if asked == "wrong.host.badssl.com"));
    }
}

/// For tests against a local server with a self-signed certificate only: built
/// with the `insecure-test-tls` feature, never in Sioul itself.
#[cfg(feature = "insecure-test-tls")]
mod insecure {
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureScheme};
    use std::sync::Arc;

    #[derive(Debug)]
    struct AnyCertificate;

    impl ServerCertVerifier for AnyCertificate {
        fn verify_server_cert(&self, _: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
        }
    }

    pub(super) fn config() -> Arc<rustls::ClientConfig> {
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("ring supports TLS 1.2 and 1.3")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate))
            .with_no_client_auth();
        Arc::new(config)
    }
}
