// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The one door of Sioul's HTTP requests: every ureq agent of the programs
//! is made here, by `agent`, or by `config_builder` for one that needs a
//! proxy or a transport of its own (`stalls`). Each gets the same check of
//! a server's certificate (`tls::ureq_config`: the system's) and one
//! middleware, which writes each request in the connection log
//! (`sioul_core::connections`, docs/connections.md): a line of its own, or
//! its part of the round it carries (`Round`, in its extensions).
//! Each agent keeps its own choices, as it made them before the door
//! (`Policy`: how long it waits, the redirects it follows, HTTPS only,
//! public addresses only): the door changes none of them. A scan of the
//! sources holds it (sioul-core's `network_doors_tests`, with
//! `tests/network-doors.txt`): an agent made anywhere else fails it.

use sioul_core::connections::{self, Line, Log, Round};
use std::time::{Duration, Instant};

/// What a request is for, as the connection log says it: the part of
/// Sioul that asks (`connections::PARTS`). Each agent
/// names its own (`agent`, `config_builder`); a request may name another in
/// its extensions (ureq's `RequestBuilder::extension`), which the door's
/// middleware reads first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    /// The part that asks: `calendars-contacts`, `sharing`, `weather`…
    pub part: &'static str,
    /// Whether the log keeps the words its addresses ask (`asking`).
    words: bool,
}

impl Said {
    /// Said by `part`.
    pub const fn new(part: &'static str) -> Said {
        Said { part, words: false }
    }

    /// The same, for a part that looks up what the person typed: the words
    /// its address asks (`WORDS`) are what leaves, and the log keeps them.
    pub const fn asking(self) -> Said {
        Said { words: true, ..self }
    }
}

/// Who a request is for (an account's login, an extension's id), and the
/// bytes of its body: what the door cannot read of it, in its extensions.
#[derive(Clone, Debug)]
pub struct Whose(pub String);
#[derive(Clone, Copy, Debug)]
pub struct Sent(pub u64);

/// The parameters whose words `Said::asking` keeps: a place, an address, coordinates.
const WORDS: [&str; 6] = ["q", "name", "where", "search", "latitude", "longitude"];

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

/// The door's middleware, on every agent (`config_builder`): it names the
/// request (its own `Said` when it carries one, else its agent's, so that
/// what runs after it reads one), and writes it in the connection log once
/// its answer is read, or let go. Nothing of the request changes; its
/// answer's body is read through a counter (`Counted`), so its length is
/// asked of `content_length`.
struct Door {
    said: Said,
}

impl ureq::middleware::Middleware for Door {
    fn handle(&self, mut request: ureq::http::Request<ureq::SendBody>, next: ureq::middleware::MiddlewareNext) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        let said = request.extensions().get::<Said>().copied().unwrap_or(self.said);
        request.extensions_mut().insert(said);
        let round = request.extensions().get::<Round>().cloned();
        let line = asked(&request, said);
        let host = line.host.clone();
        let started = Instant::now();
        let written = Written { line, round, started };
        match next.handle(request) {
            Ok(response) => {
                let mut written = written;
                let status = response.status().as_u16();
                written.line.status = status;
                let answered = host_of(ureq::ResponseExt::get_uri(&response));
                if answered != host {
                    written.line.to = answered;
                }
                if let Some(err) = refusal(status) {
                    written.line.err = err.to_string();
                }
                let (mut parts, body) = response.into_parts();
                parts.extensions.insert(Length(body.content_length()));
                let mut builder = ureq::Body::builder();
                if let Some(kind) = body.mime_type() {
                    builder = builder.mime_type(kind);
                }
                if let Some(charset) = body.charset() {
                    builder = builder.charset(charset);
                }
                let body = builder.reader(Counted { body: body.into_with_config().limit(u64::MAX).reader(), written: Some(written) });
                Ok(ureq::http::Response::from_parts(parts, body))
            }
            Err(e) => {
                let (err, detail) = why(&e);
                let mut line = written.line.failed(err, &detail, &[]);
                if let ureq::Error::StatusCode(status) = e {
                    line.status = status;
                    // Asked for and not there: an answer.
                    line.err = refusal(status).unwrap_or_default().to_string();
                }
                Written { line, ..written }.write();
                Err(e)
            }
        }
    }
}

/// The line of a request about to leave: its part, its method, its server's
/// name, its account and its body's size. Neither its path, its headers nor
/// its body; of its parameters, the words of a part that looks them up.
fn asked<B>(request: &ureq::http::Request<B>, said: Said) -> Line {
    let whose = request.extensions().get::<Whose>().map(|w| w.0.clone()).unwrap_or_default();
    let mut line = Line::new(said.part).of(&whose).asked(request.method().as_str()).at_host(&host_of(request.uri()));
    line.up = request.extensions().get::<Sent>().map_or(0, |s| s.0);
    if said.words {
        line.sent = connections::words_asked(request.uri().query().unwrap_or_default(), &WORDS);
    }
    line
}

/// A server's name, and its port when it is not HTTPS's.
fn host_of(uri: &ureq::http::Uri) -> String {
    let host = uri.host().unwrap_or_default();
    match uri.port_u16().filter(|p| *p != 443) {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    }
}

/// Whether a status is a failure of the connection, for the log: the sign-in
/// refused, too many requests, the server's own trouble. Any other (nothing
/// there, changed meanwhile) is an answer.
fn refusal(status: u16) -> Option<&'static str> {
    match status {
        401 | 403 | 407 => Some("login"),
        429 | 500.. => Some("status"),
        _ => None,
    }
}

/// An error as the log says it: its reason (`connections::ERRORS`), and its
/// library's words when they add to it.
fn why(e: &ureq::Error) -> (&'static str, String) {
    match e {
        ureq::Error::Timeout(_) => ("timeout", String::new()),
        ureq::Error::HostNotFound => ("dns", String::new()),
        ureq::Error::ConnectionFailed => ("refused", String::new()),
        ureq::Error::StatusCode(_) => ("status", String::new()),
        ureq::Error::RequireHttpsOnly(_) => ("https-only", String::new()),
        ureq::Error::TooManyRedirects => ("elsewhere", String::new()),
        ureq::Error::BodyExceedsLimit(_) => ("size", String::new()),
        ureq::Error::Tls(_) => ("tls", e.to_string()),
        ureq::Error::Io(io) => match io.kind() {
            _ if io.to_string().contains("not a public address") => ("not-public", String::new()),
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => ("timeout", String::new()),
            std::io::ErrorKind::ConnectionRefused => ("refused", String::new()),
            // rustls' own errors come inside an I/O error too.
            std::io::ErrorKind::InvalidData if io.get_ref().is_some_and(|e| e.is::<rustls::Error>()) => ("tls", io.to_string()),
            _ if io.to_string().contains("lookup address") => ("dns", String::new()),
            _ => ("network", io.to_string()),
        },
        _ if format!("{e:?}").starts_with("Rustls") => ("tls", e.to_string()),
        _ => ("network", e.to_string()),
    }
}

/// One request's line, on its way.
struct Written {
    line: Line,
    round: Option<Round>,
    started: Instant,
}

impl Written {
    fn write(self) {
        let line = self.line.since(self.started);
        match &self.round {
            Some(round) => round.add(line),
            None => Log::here().write(line),
        }
    }
}

/// An answer's body, its bytes counted as they are read; its request's line
/// is written when it ends, fails or is let go.
struct Counted {
    body: ureq::BodyReader<'static>,
    written: Option<Written>,
}

impl std::io::Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.body.read(buf);
        match &read {
            Ok(0) if !buf.is_empty() => self.end(),
            Ok(n) => {
                if let Some(written) = &mut self.written {
                    written.line.down += *n as u64;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                if let Some(written) = &mut self.written {
                    let timeout = matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) || e.get_ref().and_then(|e| e.downcast_ref::<ureq::Error>()).is_some_and(|e| matches!(e, ureq::Error::Timeout(_)));
                    let line = std::mem::take(&mut written.line);
                    written.line = if timeout { line.failed("timeout", "", &[]) } else { line.failed("network", &e.to_string(), &[]) };
                }
                self.end();
            }
        }
        read
    }
}

impl Counted {
    fn end(&mut self) {
        if let Some(written) = self.written.take() {
            written.write();
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.end();
    }
}

/// The length an answer said of its body, before the door counted it.
#[derive(Clone, Copy)]
struct Length(Option<u64>);

/// The length an answer says its body has, as ureq knew it
/// (`Body::content_length`, which the door's counter hides): none for one
/// sent in chunks, or unpacked on the way.
pub fn content_length(response: &ureq::http::Response<ureq::Body>) -> Option<u64> {
    response.extensions().get::<Length>().map_or_else(|| response.body().content_length(), |l| l.0)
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

    /// A server on this computer that gives each answer to one request, in turn.
    fn answers(all: Vec<String>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            for answer in all {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        host
    }

    fn answer(status: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    /// The lines of one server in the log, the newest first.
    fn lines(host: &str) -> Vec<Line> {
        Log::here().rows(&connections::Asked { most: 20, host: host.into(), ..Default::default() }).into_iter().map(|r| r.line).collect()
    }

    /// A failure then a success write two lines, once each answer is read;
    /// a request of a round is written with it; what was asked for and is
    /// not there is an answer; a body cut in its middle is a failure.
    #[test]
    fn a_failure_then_a_success_write_two_lines() {
        let host = answers(vec![answer("503 Busy", "later"), answer("200 OK", "twelve bytes")]);
        let agent = agent(Said::new("weather"), Policy::new().no_proxy().http_status_as_error(false));
        let url = format!("http://{host}/v1/forecast?latitude=1");
        assert_eq!(agent.get(&url).call().unwrap().status(), 503);
        let mut answered = agent.get(&url).call().unwrap();
        assert_eq!(content_length(&answered), Some(12), "the length it said, whatever counts it");
        assert_eq!(lines(&host).len(), 1, "written once read, not before");
        assert_eq!(answered.body_mut().read_to_string().unwrap(), "twelve bytes");
        let said: Vec<_> = lines(&host).iter().map(|l| (l.part.clone(), l.err.clone(), l.status, l.down, l.how["GET"])).collect();
        assert_eq!(said, [("weather".into(), String::new(), 200, 12, 1), ("weather".into(), "status".into(), 503, 0, 1)]);

        let host = answers(vec![answer("200 OK", "one"), answer("404 Not Found", ""), "HTTP/1.1 200 OK\r\nContent-Length: 50\r\nConnection: close\r\n\r\ncut".into()]);
        let round = Round::begin(Log::here(), "sharing", "");
        let get = || agent.get(format!("http://{host}/a")).extension(round.clone()).call().unwrap().body_mut().read_to_string();
        assert_eq!((get().unwrap(), get().unwrap()), ("one".into(), String::new()));
        assert_eq!(lines(&host).len(), 0, "the round goes on");
        assert!(get().is_err());
        assert_eq!(lines(&host).iter().map(|l| (l.part.as_str(), l.err.as_str())).collect::<Vec<_>>(), [("sharing", "network")]);
        drop(round);
        let whole = lines(&host).into_iter().find(|l| l.err.is_empty()).unwrap();
        assert_eq!((whole.requests(), whole.down), (2, 3));
    }

    /// A request's line holds its server's name and what the person typed
    /// in a search, never its path, a key, a sign-in, a header nor its body.
    #[test]
    fn a_request_s_line_holds_no_secret() {
        let request = ureq::http::Request::post("https://jane:pa55word@api.example.org/feeds/k3y-in-path/basic.ics?token=t0ken&key=k3y&q=Exemple&appid=k3y")
            .header("Authorization", "Bearer b3arer")
            .header("x-api-key", "ap1key")
            .header("Cookie", "session=c00kie")
            .extension(Sent(7))
            .body("b0dy")
            .unwrap();
        for said in [Said::new("places"), Said::new("places").asking()] {
            let line = serde_json::to_string(&asked(&request, said)).unwrap();
            for secret in ["jane", "pa55word", "k3y", "t0ken", "b3arer", "ap1key", "c00kie", "b0dy", "feeds"] {
                assert!(!line.contains(secret), "{secret}: {line}");
            }
            assert!(line.contains("api.example.org"), "{line}");
            assert_eq!(line.contains("Exemple"), said.words, "{line}");
        }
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
            ("medicines' names", crate::medicine_list::agent(), !tests, 3),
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
