// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The one door of Sioul's HTTP requests: every ureq agent of the programs
//! is made here, by `agent`, or by `config_builder` for one that needs a
//! proxy or a transport of its own (`stalls`). Each gets the same check of
//! a server's certificate (`tls::ureq_config`: the system's) and one
//! middleware, where the connection log is to write each request's line.
//! Each agent keeps its own choices, as it made them before the door
//! (`Policy`: how long it waits, the redirects it follows, HTTPS only,
//! public addresses only): the door changes none of them. A scan of the
//! sources holds it (sioul-core's `network_doors_tests`, with
//! `tests/network-doors.txt`): an agent made anywhere else fails it.

use std::time::Duration;

/// What a request is for, as the connection log is to say it: the part of
/// Sioul that asks (`calendars-contacts`, `sharing`, `weather`…). Each agent
/// names its own (`agent`, `config_builder`); a request may name another in
/// its extensions (ureq's `RequestBuilder::extension`), which the door's
/// middleware reads first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    /// The part that asks: `calendars-contacts`, `sharing`, `weather`…
    pub part: &'static str,
}

impl Said {
    /// Said by `part`.
    pub const fn new(part: &'static str) -> Said {
        Said { part }
    }
}

/// An agent's own choices, named as ureq's builder names them, from ureq's
/// defaults (`Policy::new`); `public_only` is the door's own, its resolver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    timeout_global: Option<Duration>,
    timeout_connect: Option<Duration>,
    max_redirects: u32,
    https_only: bool,
    http_status_as_error: bool,
    allow_non_standard_methods: bool,
    user_agent: Option<&'static str>,
    no_proxy: bool,
    public_only: bool,
}

impl Policy {
    /// ureq's own defaults: no time limit, ten redirects followed, plain
    /// HTTP allowed, an answer of 400 or more an error, ureq's user agent,
    /// the environment's proxy, any address. Each agent says what it changes.
    pub const fn new() -> Policy {
        Policy { timeout_global: None, timeout_connect: None, max_redirects: 10, https_only: false, http_status_as_error: true, allow_non_standard_methods: false, user_agent: None, no_proxy: false, public_only: false }
    }

    /// The whole request at most this long, its answer's body read included.
    pub const fn timeout_global(mut self, v: Option<Duration>) -> Policy {
        self.timeout_global = v;
        self
    }

    /// The connection made (its TLS handshake included) within this long.
    pub const fn timeout_connect(mut self, v: Option<Duration>) -> Policy {
        self.timeout_connect = v;
        self
    }

    /// At most this many redirects followed; 0, none: the redirect is the answer.
    pub const fn max_redirects(mut self, v: u32) -> Policy {
        self.max_redirects = v;
        self
    }

    /// `http://` refused before any connection, at the first request as at each redirect.
    pub const fn https_only(mut self, v: bool) -> Policy {
        self.https_only = v;
        self
    }

    /// Whether an answer of 400 or more is an error, rather than an answer to read.
    pub const fn http_status_as_error(mut self, v: bool) -> Policy {
        self.http_status_as_error = v;
        self
    }

    /// Methods outside HTTP's own (WebDAV's PROPFIND, REPORT, MKCALENDAR…).
    pub const fn allow_non_standard_methods(mut self, v: bool) -> Policy {
        self.allow_non_standard_methods = v;
        self
    }

    /// The agent's `User-Agent`, where a request does not set its own.
    pub const fn user_agent(mut self, v: &'static str) -> Policy {
        self.user_agent = Some(v);
        self
    }

    /// No proxy, whatever the environment names (ureq's `proxy(None)`).
    pub const fn no_proxy(mut self) -> Policy {
        self.no_proxy = true;
        self
    }

    /// Public addresses only, every address of a host checked as it is
    /// reached, redirects included (`stalls::public_agent`): `agent` applies
    /// it; a caller of `config_builder` makes its agent through `stalls`.
    pub const fn public_only(mut self) -> Policy {
        self.public_only = true;
        self
    }
}

impl Default for Policy {
    fn default() -> Policy {
        Policy::new()
    }
}

/// The agent of a part of Sioul: `policy`'s choices, the system's check of
/// certificates, the door's middleware naming its requests `said`.
pub fn agent(said: Said, policy: Policy) -> ureq::Agent {
    let config = config_builder(said, policy).build();
    if policy.public_only { crate::stalls::public_agent(config) } else { config.into() }
}

/// The configuration `agent` makes, still open, for an agent that needs a
/// proxy of its own (`feeds`, `unsubscribe`) or a transport of its own
/// (`stalls`), which makes its agent from it. Every builder it gives sets
/// the system's check of certificates and the door's middleware.
pub fn config_builder(said: Said, policy: Policy) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let mut builder = ureq::config::Config::builder()
        .tls_config(crate::tls::ureq_config())
        .middleware(Door { said })
        .max_redirects(policy.max_redirects)
        .https_only(policy.https_only)
        .http_status_as_error(policy.http_status_as_error)
        .allow_non_standard_methods(policy.allow_non_standard_methods);
    if policy.timeout_global.is_some() {
        builder = builder.timeout_global(policy.timeout_global);
    }
    if policy.timeout_connect.is_some() {
        builder = builder.timeout_connect(policy.timeout_connect);
    }
    if let Some(agent) = policy.user_agent {
        builder = builder.user_agent(agent);
    }
    if policy.no_proxy {
        builder = builder.proxy(None);
    }
    builder
}

/// The door's middleware, on every agent (`config_builder`): where the
/// connection log is to write each request's line. Today it names the
/// request alone: its own `Said` when it carries one, else its agent's, so
/// that what runs after it reads one. Nothing of the request changes.
struct Door {
    said: Said,
}

impl ureq::middleware::Middleware for Door {
    fn handle(&self, mut request: ureq::http::Request<ureq::SendBody>, next: ureq::middleware::MiddlewareNext) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        if request.extensions().get::<Said>().is_none() {
            request.extensions_mut().insert(self.said);
        }
        next.handle(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const SAID: Said = Said::new("test");

    /// What the requests through an agent were named, as a middleware after the door's reads it.
    struct Heard(Arc<Mutex<Vec<Option<Said>>>>);

    impl ureq::middleware::Middleware for Heard {
        fn handle(&self, request: ureq::http::Request<ureq::SendBody>, next: ureq::middleware::MiddlewareNext) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
            self.0.lock().unwrap().push(request.extensions().get::<Said>().copied());
            next.handle(request)
        }
    }

    /// The door changes none of an agent's choices: from ureq's own
    /// defaults, each one as the agent says it, nothing else.
    #[test]
    fn the_door_keeps_each_agent_s_own_choices() {
        let ureq_s = ureq::config::Config::builder().build();
        let door_s = config_builder(SAID, Policy::new()).build();
        assert_eq!(
            (door_s.http_status_as_error(), door_s.https_only(), door_s.max_redirects(), door_s.max_redirects_will_error(), door_s.allow_non_standard_methods()),
            (ureq_s.http_status_as_error(), ureq_s.https_only(), ureq_s.max_redirects(), ureq_s.max_redirects_will_error(), ureq_s.allow_non_standard_methods())
        );
        assert_eq!((door_s.timeouts().global, door_s.timeouts().connect), (ureq_s.timeouts().global, ureq_s.timeouts().connect));
        assert_eq!(format!("{:?}", door_s.user_agent()), format!("{:?}", ureq_s.user_agent()), "ureq's own user agent");
        assert_eq!(door_s.proxy().is_some(), ureq_s.proxy().is_some(), "the environment's proxy, as ureq takes it");
        let chosen = config_builder(
            SAID,
            Policy::new()
                .timeout_global(Some(Duration::from_secs(20)))
                .timeout_connect(Some(Duration::from_secs(4)))
                .max_redirects(1)
                .https_only(true)
                .http_status_as_error(false)
                .allow_non_standard_methods(true)
                .user_agent("Sioul")
                .no_proxy(),
        )
        .build();
        assert_eq!((chosen.http_status_as_error(), chosen.https_only(), chosen.max_redirects(), chosen.allow_non_standard_methods()), (false, true, 1, true));
        assert_eq!((chosen.timeouts().global, chosen.timeouts().connect), (Some(Duration::from_secs(20)), Some(Duration::from_secs(4))));
        assert_eq!(format!("{:?}", chosen.user_agent()), format!("{:?}", ureq::config::AutoHeaderValue::from("Sioul")));
        assert!(chosen.proxy().is_none(), "no proxy, whatever the environment names");
    }

    /// Every request through the door is named: its agent's `Said`, or the
    /// one it carries; what runs after the door's middleware reads it.
    #[test]
    fn the_door_names_every_request() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let agent: ureq::Agent = config_builder(Said::new("weather"), Policy::new().https_only(true)).middleware(Heard(heard.clone())).build().into();
        // Refused before any connection (`https_only`): the middlewares ran all the same.
        assert!(matches!(agent.get("http://127.0.0.1:9/").call(), Err(ureq::Error::RequireHttpsOnly(_))));
        assert!(matches!(agent.get("http://127.0.0.1:9/").extension(Said::new("places")).call(), Err(ureq::Error::RequireHttpsOnly(_))));
        assert_eq!(*heard.lock().unwrap(), [Some(Said::new("weather")), Some(Said::new("places"))]);
    }

    /// An agent with `https_only` refuses `http://` before any connection:
    /// nothing reaches the address, nothing leaves in clear.
    #[test]
    fn an_agent_with_https_only_refuses_http() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let refused = agent(SAID, Policy::new().https_only(true)).get(&format!("http://127.0.0.1:{port}/")).call();
        assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))), "{refused:?}");
        assert!(listener.accept().is_err(), "nothing reached the address");
    }

    /// An agent of public addresses only (`Policy::public_only`) never
    /// reaches a device of this network, here this computer.
    #[test]
    fn an_agent_of_public_addresses_never_reaches_this_computer() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let refused = agent(SAID, Policy::new().public_only().no_proxy()).get(&format!("http://127.0.0.1:{port}/")).call();
        assert!(refused.as_ref().is_err_and(|e| e.to_string().contains("not a public address")), "{refused:?}");
        assert!(listener.accept().is_err(), "nothing reached the address");
    }

    /// Every agent checks a server's certificate as the system does: on
    /// Windows and macOS with its own verifier; elsewhere with the system's
    /// certificates, Mozilla's list only where the system keeps none. Until
    /// 28 December 2026 every agent but the extensions' store had Mozilla's
    /// list whatever the system held (`WebPki`): the door's own, the
    /// calendars' and contacts', the sharing's and the maps' are asked here;
    /// that no agent is made elsewhere, sioul-core's scan of the sources
    /// holds (`no_network_client_outside_the_doors`).
    #[test]
    fn every_agent_checks_with_the_system_s_roots() {
        let budget = crate::dav::Budget { connect: Duration::from_secs(1), stall: Duration::from_secs(1), whole: Duration::from_secs(1) };
        let agents = [("door", agent(SAID, Policy::new())), ("dav", crate::dav::agent(SAID, &budget)), ("sharing", crate::dav::shared_agent()), ("maps", crate::geocode::agent())];
        let system = rustls_native_certs::load_native_certs().certs.len();
        for (name, agent) in &agents {
            let said = match agent.config().tls_config().root_certs() {
                ureq::tls::RootCerts::PlatformVerifier => "the system's verifier".to_string(),
                ureq::tls::RootCerts::Specific(certificates) => format!("{} certificates", certificates.len()),
                ureq::tls::RootCerts::WebPki => "Mozilla's list".to_string(),
                _ => "another check".to_string(),
            };
            let wanted = if cfg!(any(windows, target_os = "macos")) {
                "the system's verifier".to_string()
            } else if system == 0 {
                "Mozilla's list".to_string()
            } else {
                format!("{system} certificates")
            };
            assert_eq!(said, wanted, "{name}");
        }
    }

    /// The seven agents that asked `https` addresses without HTTPS only
    /// (inventory of 28 December 2026) are HTTPS only now, at a redirect too:
    /// the weather's, Tasks' and Calendar's, the scout's refuse `http://`
    /// before any connection; the places', Google's sign-in's and the
    /// shield's take plain HTTP from the tests' stand-ins alone, as
    /// Microsoft's sign-in and the maps already did, so here they cannot be
    /// asked to refuse it. The five that followed ureq's ten redirects follow
    /// their own: the weather's and the places' one, Google's sign-in's,
    /// Tasks' and Calendar's none. The check of a site whose view is refused
    /// (`sitecheck`, 29 December 2026) came HTTPS only, with five redirects.
    #[test]
    fn every_agent_asks_https_only_and_its_own_redirects() {
        let tests = cfg!(test);
        let agents = [
            ("weather", crate::weather::agent(), true, 1),
            ("places", crate::suggest::agent(), !tests, 1),
            ("Google's sign-in", crate::google::agent(), !tests, 0),
            ("Google Tasks", crate::google_tasks::agent(), true, 0),
            ("Google Calendar", crate::calendars::agent(), true, 0),
            ("scout", crate::scout::agent(), true, 0),
            ("shield", crate::shield_ai::agent(), !tests, 0),
            ("site check", crate::sitecheck::agent(), !tests, 5),
        ];
        for (name, agent, https_only, redirects) in &agents {
            assert_eq!((agent.config().https_only(), agent.config().max_redirects()), (*https_only, *redirects), "{name}");
            if *https_only {
                let refused = agent.get("http://127.0.0.1:9/").call();
                assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))), "{name}: {refused:?}");
            }
        }
    }

    /// Real handshakes against a stand-in server whose authority the
    /// system trusts in a process of its own (`SSL_CERT_FILE`): Linux and the
    /// BSDs, where the system's certificates are read; Windows and macOS ask
    /// their own verifier, which reads no such variable.
    #[cfg(not(any(windows, target_os = "macos")))]
    mod trusted {
        use super::super::{Policy, agent};
        use super::SAID;
        use std::sync::Arc;
        use std::time::Duration;

        /// An authority made for these tests alone, which signed the
        /// stand-in server's certificate below; no build of Sioul trusts it,
        /// and no system's store holds it. Valid from 2026 to 2126.
        const STAND_IN_AUTHORITY: &str = "-----BEGIN CERTIFICATE-----\n\
            MIIBeDCCAR+gAwIBAgIBATAKBggqhkjOPQQDAjAjMSEwHwYDVQQDDBhTaW91bCBz\n\
            dGFuZC1pbiBhdXRob3JpdHkwIBcNMjYwMTAxMDAwMDAwWhgPMjEyNjAxMDEwMDAw\n\
            MDBaMCMxITAfBgNVBAMMGFNpb3VsIHN0YW5kLWluIGF1dGhvcml0eTBZMBMGByqG\n\
            SM49AgEGCCqGSM49AwEHA0IABDfkkZWQ28f7lQiYlHB2KuUqrPTMI3SEStCdE3tn\n\
            jVL3Z+GnghQN6VS5ToSAu+P6IL8RtHvxmaxWp2YcLGOsCDajQjBAMA8GA1UdEwEB\n\
            /wQFMAMBAf8wDgYDVR0PAQH/BAQDAgEGMB0GA1UdDgQWBBRkN3WgWsSbg+2liRjY\n\
            iwQHevhymDAKBggqhkjOPQQDAgNHADBEAiBAmjSvMPGwhwm405WZ6cnS81LQJGOB\n\
            xRs9KnPt4i16WAIgKiM4uRpK3OLBGsY0Dh3HQpjn1+5cpDenoyxeUjPYR5g=\n\
            -----END CERTIFICATE-----\n";

        /// The stand-in server's certificate, for the address `127.0.0.1`
        /// alone, signed by the stand-in authority, valid from 2026 to 2126,
        /// and its key (PKCS #8): DER, in base64. They protect nothing.
        const STAND_IN_SERVER: &str = "MIIBuTCCAV+gAwIBAgIBAjAKBggqhkjOPQQDAjAjMSEwHwYDVQQDDBhTaW91bCBzdGFuZC1pbiBhdXRob3JpdHkwIBcNMjYwMTAx\
             MDAwMDAwWhgPMjEyNjAxMDEwMDAwMDBaMB0xGzAZBgNVBAMMEnN0YW5kLWluIDEyNy4wLjAuMTBZMBMGByqGSM49AgEGCCqGSM49\
             AwEHA0IABIolC0rvVZNRLKPOTcnNc146y34XURkgktYF0DaGacvXILx6mP1BtTAwBLY2/IZ6+pXPTI7uNQ6I0qnmWF+DYPGjgYcw\
             gYQwDAYDVR0TAQH/BAIwADAOBgNVHQ8BAf8EBAMCB4AwEwYDVR0lBAwwCgYIKwYBBQUHAwEwDwYDVR0RBAgwBocEfwAAATAdBgNV\
             HQ4EFgQUj1uAr1rx2g0iIJJYomDdcjUNdswwHwYDVR0jBBgwFoAUZDd1oFrEm4PtpYkY2IsEB3r4cpgwCgYIKoZIzj0EAwIDSAAw\
             RQIhANejxA0Esb15B8dRvc8igpjmJ1h967bI5UiXehwu84IcAiBy00JhAUixZRk9L0ZbvA6QdB0bfeToBCqzMoklrOU7Vw==";
        const STAND_IN_SERVER_KEY: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgWBm1JNw2obuoK9rVsqVm7bZJF39xdab+2d2+XuTNcWehRANCAASK\
             JQtK71WTUSyjzk3JzXNeOst+F1EZIJLWBdA2hmnL1yC8epj9QbUwMAS2NvyGevqVz0yO7jUOiNKp5lhfg2Dx";

        /// A stand-in HTTPS server on this computer, with the certificate
        /// above: each connection whose handshake passes is answered as
        /// `answer` says for the path asked (and the server's port), its
        /// path sent to the receiver; a handshake refused sends nothing.
        fn https_stand_in(answer: fn(&str, u16) -> String) -> (u16, std::sync::mpsc::Receiver<String>) {
            use base64::Engine;
            use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
            use std::io::{BufRead, BufReader, Write};
            let decode = |text: &str| base64::engine::general_purpose::STANDARD.decode(text).unwrap();
            let serving = Arc::new(
                rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                    .with_safe_default_protocol_versions()
                    .unwrap()
                    .with_no_client_auth()
                    .with_single_cert(vec![CertificateDer::from(decode(STAND_IN_SERVER))], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(decode(STAND_IN_SERVER_KEY))))
                    .unwrap(),
            );
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let (tell, heard) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { continue };
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                    let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(serving.clone()).unwrap(), stream);
                    let path = {
                        let mut reader = BufReader::new(&mut tls);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_err() || line.is_empty() {
                            continue;
                        }
                        let mut header = String::new();
                        while reader.read_line(&mut header).is_ok_and(|read| read > 0) && !header.trim().is_empty() {
                            header.clear();
                        }
                        line.split_whitespace().nth(1).unwrap_or_default().to_string()
                    };
                    let _ = tell.send(path.clone());
                    let _ = tls.write_all(answer(&path, port).as_bytes());
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                }
            });
            (port, heard)
        }

        const TRUSTED: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 7\r\nConnection: close\r\n\r\ntrusted";

        /// `test` (an ignored test of this module) run in a process of its
        /// own whose system's store is the stand-in authority alone
        /// (`SSL_CERT_FILE`, which `rustls_native_certs` reads): it passes.
        fn passes_trusting_the_stand_in(test: &str) {
            let dir = std::env::temp_dir().join(format!("sioul-http-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let authority = dir.join("authority.pem");
            std::fs::write(&authority, STAND_IN_AUTHORITY).unwrap();
            let name = format!("http::tests::trusted::{test}");
            let ran = std::process::Command::new(std::env::current_exe().unwrap())
                .args([name.as_str(), "--exact", "--ignored", "--test-threads=1"])
                .env("SSL_CERT_FILE", &authority)
                .env_remove("SSL_CERT_DIR")
                .output()
                .unwrap();
            let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
            let _ = std::fs::remove_dir_all(&dir);
            assert!(ran.status.success() && said.contains("1 passed"), "{test}, trusting the stand-in authority:\n{said}");
        }

        /// The variable the parent test sets, checked: run by hand without
        /// it, an ignored test here says so rather than failing on a refused
        /// certificate.
        fn trusting() {
            assert!(std::env::var_os("SSL_CERT_FILE").is_some(), "run by the test that names it, SSL_CERT_FILE naming the stand-in authority");
        }

        /// A server whose certificate an authority of the system's store
        /// signed is reached through the door (a Nextcloud signed by an
        /// authority of its own, installed in the system's store, was refused
        /// by calendars, contacts and the sharing until 28 December 2026):
        /// here, where no store holds the stand-in authority, the handshake
        /// is refused and nothing is asked; in a process whose store is that
        /// authority alone, the same request is answered.
        #[test]
        fn a_server_the_system_trusts_is_reached() {
            let (port, heard) = https_stand_in(|_, _| TRUSTED.to_string());
            let refused = agent(SAID, Policy::new().https_only(true).no_proxy()).get(&format!("https://127.0.0.1:{port}/asked")).call();
            assert!(refused.as_ref().is_err_and(|e| e.to_string().contains("UnknownIssuer")), "{refused:?}");
            assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "nothing asked past a refused handshake");
            passes_trusting_the_stand_in("reached_where_the_system_trusts_its_authority");
        }

        #[test]
        #[ignore = "run by a_server_the_system_trusts_is_reached, in a process whose store is the stand-in authority"]
        fn reached_where_the_system_trusts_its_authority() {
            trusting();
            let (port, heard) = https_stand_in(|_, _| TRUSTED.to_string());
            let mut answer = agent(SAID, Policy::new().https_only(true).no_proxy()).get(&format!("https://127.0.0.1:{port}/asked")).call().unwrap();
            assert_eq!(answer.status(), 200);
            assert_eq!(answer.body_mut().read_to_string().unwrap(), "trusted");
            assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), "/asked");
        }

        /// A stand-in's redirects: `/hop/<n>` sends to `/hop/<n + 1>`, any
        /// other path to plain HTTP on the same server.
        fn hops(path: &str, port: u16) -> String {
            let to = match path.strip_prefix("/hop/").and_then(|n| n.parse::<u32>().ok()) {
                Some(n) => format!("/hop/{}", n + 1),
                None => format!("http://127.0.0.1:{port}/clear"),
            };
            format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        }

        /// The five agents that followed ureq's ten redirects follow at most
        /// their own (the weather's and the places' one, Google's sign-in's,
        /// Tasks' and Calendar's none) against a server that redirects
        /// without end, and the weather's never follows one to plain HTTP.
        #[test]
        fn each_agent_follows_at_most_its_redirects() {
            passes_trusting_the_stand_in("follows_at_most_its_redirects_where_trusted");
        }

        #[test]
        #[ignore = "run by each_agent_follows_at_most_its_redirects, in a process whose store is the stand-in authority"]
        fn follows_at_most_its_redirects_where_trusted() {
            trusting();
            let (port, heard) = https_stand_in(hops);
            let five = [("weather", crate::weather::agent(), 1), ("places", crate::suggest::agent(), 1), ("Google's sign-in", crate::google::agent(), 0), ("Google Tasks", crate::google_tasks::agent(), 0), ("Google Calendar", crate::calendars::agent(), 0)];
            for (name, agent, most) in &five {
                let answer = agent.get(&format!("https://127.0.0.1:{port}/hop/0")).call();
                let asked: Vec<String> = (0..=*most).filter_map(|_| heard.recv_timeout(Duration::from_secs(10)).ok()).collect();
                let wanted: Vec<String> = (0..=*most).map(|n| format!("/hop/{n}")).collect();
                assert_eq!(asked, wanted, "{name}: {answer:?}");
                assert!(heard.recv_timeout(Duration::from_millis(200)).is_err(), "{name}: nothing more asked");
                if *most == 0 {
                    assert_eq!(answer.map(|a| a.status().as_u16()).ok(), Some(302), "{name}: the redirect itself is its answer");
                } else {
                    assert!(matches!(answer, Err(ureq::Error::TooManyRedirects)), "{name}: {answer:?}");
                }
            }
            // HTTPS only at a redirect too: refused before any connection, nothing asked in clear.
            let answer = crate::weather::agent().get(&format!("https://127.0.0.1:{port}/plain")).call();
            assert!(matches!(answer, Err(ureq::Error::RequireHttpsOnly(_))), "{answer:?}");
            assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), "/plain");
        }
    }
}
