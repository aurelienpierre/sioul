// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The map's tiles, asked by Qt's location module of this device's own relay
//! rather than of the tile server: a listener on the loopback address
//! (`loopback::open`: 127.0.0.1, on a port the system gives) with a random
//! token in its path, which fetches each tile asked from the tile server set
//! through Sioul's HTTP door (`http::agent`, its requests named `map-tiles`)
//! and hands it back. So every system draws its maps with one TLS stack,
//! Sioul's own (Qt has none on Android, where the tiles never loaded), and
//! the tiles leave through the one door, which writes each request's line in
//! the connection log: the tile server's name, never which tile.
//!
//! It answers only `GET /<token>/<z>/<x>/<y>.png` within the map's bounds
//! (`asked`): anything else gets a 404 and nothing is fetched. The tile
//! server is never read from the request, only from the settings, at each
//! tile (`upstream`): no other address can be asked through it, and a server
//! changed in the settings is followed at once. Nothing is fetched ahead:
//! the relay answers only what the map asks, and the map asks only what is
//! in view (its prefetching is off). The token lives in memory alone, in the
//! address handed to the map: never write the address in a log.

use crate::SyncError;
use crate::http::{Policy, Said};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// What the tiles' requests are named at the HTTP door.
pub const SAID: Said = Said::new("map-tiles");

/// The deepest zoom asked: OpenStreetMap's tile servers serve 0 to 19.
pub const DEEPEST: u8 = 19;

/// The most bytes of a tile handed back (OpenStreetMap's weigh about 20 KiB).
const MOST_BYTES: u64 = 1 << 20;

/// The most bytes of a request read, its line and headers.
const HEAD_BYTES: usize = 8 * 1024;

/// The most connections served at once; the next one waits its turn.
const AT_ONCE: usize = 8;

/// How long a connection may take to say its request, and to take its answer.
const HEAD_TIME: Duration = Duration::from_secs(5);
const ANSWER_TIME: Duration = Duration::from_secs(30);

/// The fields of the tile server's answer handed back with the tile, so
/// that the map's own cache keeps its rhythm.
const KEPT: [&str; 4] = ["Cache-Control", "Expires", "ETag", "Last-Modified"];

/// The relay of this device's maps: running from `start` until dropped.
pub struct Relay {
    address: String,
    stop: Arc<AtomicBool>,
}

impl Relay {
    /// Where the map asks its tiles, `http://127.0.0.1:<port>/<token>/`, to
    /// which it adds `<z>/<x>/<y>.png`. In memory only: never in a log.
    pub fn address(&self) -> &str {
        &self.address
    }
}

impl Drop for Relay {
    /// Its listener stops at the next connection.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The relay started, on a thread of its own, each connection served on
/// one of its own, `AT_ONCE` at most. `upstream` gives the tile server set,
/// read at each tile: its address before `<z>/<x>/<y>.png`, or its template
/// with `{z}`, `{x}` and `{y}`; "" when none may be asked (nothing fetched).
pub fn start(upstream: impl Fn() -> String + Send + Sync + 'static) -> Result<Relay, SyncError> {
    let secure = crate::http::agent(SAID, policy(true));
    let plain = crate::http::agent(SAID, policy(false));
    start_with(Fetcher { secure, plain, upstream: Box::new(upstream) })
}

/// The tiles' agents' choices: 20 seconds at most, one redirect, an error
/// status handed back as it came, Sioul named as OpenStreetMap's tile policy
/// asks; HTTPS only, unless the server set is itself `http://` (a tile
/// server of your own network).
fn policy(https_only: bool) -> Policy {
    Policy::new().timeout_global(Some(Duration::from_secs(20))).max_redirects(1).http_status_as_error(false).https_only(https_only).user_agent(crate::suggest::AGENT)
}

fn start_with(fetcher: Fetcher) -> Result<Relay, SyncError> {
    let (listener, origin) = crate::loopback::open(false)?;
    let token = crate::loopback::random(16);
    let address = format!("{origin}/{token}/");
    let stop = Arc::new(AtomicBool::new(false));
    let fetcher = Arc::new(fetcher);
    serve_on(listener, token, Arc::clone(&stop), move |z, x, y| fetcher.fetch(z, x, y))?;
    Ok(Relay { address, stop })
}

/// The tile `(z, x, y)` a request line asks, when it is
/// `GET /<token>/<z>/<x>/<y>.png HTTP/1.x` with this relay's token (compared
/// in constant time), `z` at most `DEEPEST`, `x` and `y` within the zoom's
/// 2^z tiles, each a number of digits alone; None for anything else.
pub fn asked(line: &str, token: &str) -> Option<(u8, u32, u32)> {
    let mut words = line.split(' ');
    let (method, target, version) = (words.next()?, words.next()?, words.next()?);
    if words.next().is_some() || method != "GET" || !version.starts_with("HTTP/1.") {
        return None;
    }
    let (given, tile) = target.strip_prefix('/')?.split_once('/')?;
    if !bool::from(subtle::ConstantTimeEq::ct_eq(given.as_bytes(), token.as_bytes())) {
        return None;
    }
    let mut parts = tile.strip_suffix(".png")?.split('/');
    let (z, x, y) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let number = |text: &str| (!text.is_empty() && text.len() <= 10 && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse::<u64>().ok()).flatten();
    let z = u8::try_from(number(z)?).ok().filter(|z| *z <= DEEPEST)?;
    let side = 1u64 << z;
    let (x, y) = (number(x).filter(|x| *x < side)?, number(y).filter(|y| *y < side)?);
    Some((z, u32::try_from(x).ok()?, u32::try_from(y).ok()?))
}

/// The address of tile `(z, x, y)` on the server set: its template's `{z}`,
/// `{x}` and `{y}` replaced, else `<z>/<x>/<y>.png` after its address.
fn address_of(upstream: &str, z: u8, x: u32, y: u32) -> String {
    if upstream.contains("{z}") {
        return upstream.replace("{z}", &z.to_string()).replace("{x}", &x.to_string()).replace("{y}", &y.to_string());
    }
    let slash = if upstream.ends_with('/') { "" } else { "/" };
    format!("{upstream}{slash}{z}/{x}/{y}.png")
}

/// What fetches a tile: the agents through the door, one HTTPS only, the
/// other for a server set as `http://`; the server set, read at each tile.
struct Fetcher {
    secure: ureq::Agent,
    plain: ureq::Agent,
    upstream: Box<dyn Fn() -> String + Send + Sync>,
}

impl Fetcher {
    /// The tile from the server set: its picture with the fields that time
    /// it (`KEPT`); the server's own status when it is not 200, with no
    /// body; 502 for an answer that is no picture, too large, or none; 503
    /// when no server may be asked.
    fn fetch(&self, z: u8, x: u32, y: u32) -> Tile {
        let upstream = (self.upstream)();
        let upstream = upstream.trim();
        if upstream.is_empty() {
            return Tile::status(503);
        }
        let agent = if upstream.starts_with("http://") { &self.plain } else { &self.secure };
        let Ok(mut response) = agent.get(&address_of(upstream, z, x, y)).call() else {
            return Tile::status(502);
        };
        let status = response.status().as_u16();
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let kept: Vec<(&'static str, String)> = KEPT.iter().filter_map(|name| header(name).map(|value| (*name, value))).collect();
        let kind = header("Content-Type").unwrap_or_default();
        if status != 200 {
            return Tile { status, kind: String::new(), kept, body: Vec::new() };
        }
        if !kind.trim().to_ascii_lowercase().starts_with("image/") {
            return Tile::status(502);
        }
        match response.body_mut().with_config().limit(MOST_BYTES).read_to_vec() {
            Ok(body) => Tile { status, kind, kept, body },
            Err(_) => Tile::status(502),
        }
    }
}

/// An answer of the relay.
#[derive(Debug, PartialEq)]
struct Tile {
    status: u16,
    kind: String,
    kept: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

impl Tile {
    fn status(status: u16) -> Tile {
        Tile { status, kind: String::new(), kept: Vec::new(), body: Vec::new() }
    }

    /// Its bytes on the wire, HTTP/1.1, the connection closed after it.
    fn answer(&self) -> Vec<u8> {
        let reason = ureq::http::StatusCode::from_u16(self.status).ok().and_then(|code| code.canonical_reason()).unwrap_or("Answer");
        let mut head = format!("HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n", self.status, self.body.len());
        if !self.kind.is_empty() {
            head.push_str(&format!("Content-Type: {}\r\n", self.kind));
        }
        for (name, value) in &self.kept {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

/// The listener's thread: each connection served on a thread of its own
/// (`serve`), `AT_ONCE` at most, the next waiting its turn; it ends at the
/// first connection after `stop`.
fn serve_on(listener: TcpListener, token: String, stop: Arc<AtomicBool>, fetch: impl Fn(u8, u32, u32) -> Tile + Send + Sync + 'static) -> Result<(), SyncError> {
    let fetch = Arc::new(fetch);
    let busy = Arc::new(AtomicUsize::new(0));
    sioul_core::thread_names::try_spawn_named("map-tiles", move || {
        for stream in listener.incoming() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let Ok(stream) = stream else {
                // The system refused a connection (too many files open): a moment, then on.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            while busy.load(Ordering::Acquire) >= AT_ONCE {
                std::thread::sleep(Duration::from_millis(20));
            }
            busy.fetch_add(1, Ordering::AcqRel);
            let (fetch, token, done) = (Arc::clone(&fetch), token.clone(), Arc::clone(&busy));
            let served = sioul_core::thread_names::try_spawn_named("map-tile", move || {
                serve(stream, &token, &*fetch);
                done.fetch_sub(1, Ordering::AcqRel);
            });
            if served.is_err() {
                busy.fetch_sub(1, Ordering::AcqRel);
            }
        }
    })
    .map(|_| ())
    .map_err(|e| SyncError::Network(e.to_string()))
}

/// One connection: its request read (`request_line`), its tile fetched
/// when it asks one of this relay's (`asked`), else a 404 with nothing fetched.
fn serve(mut stream: TcpStream, token: &str, fetch: &dyn Fn(u8, u32, u32) -> Tile) {
    let _ = stream.set_read_timeout(Some(HEAD_TIME));
    let _ = stream.set_write_timeout(Some(ANSWER_TIME));
    let Some(line) = request_line(&mut stream) else {
        return;
    };
    let tile = asked(&line, token).map_or_else(|| Tile::status(404), |(z, x, y)| fetch(z, x, y));
    let _ = stream.write_all(&tile.answer());
    let _ = stream.flush();
}

/// The request's first line (`head_of`).
fn request_line(stream: &mut impl Read) -> Option<String> {
    head_of(stream)?.split("\r\n").next().filter(|line| !line.is_empty()).map(str::to_string)
}

/// A request's head, read whole (to its blank line), at most `HEAD_BYTES`:
/// None for a connection that says nothing in time, or too much.
fn head_of(stream: &mut impl Read) -> Option<String> {
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        head.extend_from_slice(&chunk[..n]);
        if head.len() > HEAD_BYTES {
            return None;
        }
    }
    String::from_utf8(head).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// What the requests through an agent were named, as a middleware after the door's reads it.
    struct Heard(Arc<Mutex<Vec<Option<Said>>>>);

    impl ureq::middleware::Middleware for Heard {
        fn handle(&self, request: ureq::http::Request<ureq::SendBody>, next: ureq::middleware::MiddlewareNext) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
            self.0.lock().unwrap().push(request.extensions().get::<Said>().copied());
            next.handle(request)
        }
    }

    /// A stand-in tile server on this computer: each request's head kept, `answer` given to each.
    fn tile_server(answer: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        let heads = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&heads);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                if let Some(head) = head_of(&mut stream) {
                    kept.lock().unwrap().push(head);
                }
                let _ = stream.write_all(&answer);
            }
        });
        (address, heads)
    }

    /// A relay whose agents tell what they send (`Heard`), plain HTTP allowed for the stand-in.
    fn relay(upstream: String, heard: &Arc<Mutex<Vec<Option<Said>>>>) -> Relay {
        let agent = |https_only: bool| -> ureq::Agent { crate::http::config_builder(SAID, policy(https_only)).middleware(Heard(Arc::clone(heard))).build().into() };
        start_with(Fetcher { secure: agent(true), plain: agent(false), upstream: Box::new(move || upstream.clone()) }).unwrap()
    }

    /// A GET of `address`, as Qt's map sends it: its status and type, and its body.
    fn get(address: &str) -> (String, Vec<u8>) {
        let agent: ureq::Agent = crate::http::config_builder(Said::new("test"), Policy::new().http_status_as_error(false).max_redirects(0)).build().into();
        let mut answer = agent.get(address).call().unwrap();
        let status = answer.status().as_u16().to_string();
        let kind = answer.headers().get("Content-Type").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        (format!("{status} {kind}").trim().to_string(), answer.body_mut().read_to_vec().unwrap())
    }

    /// Only `GET /<token>/<z>/<x>/<y>.png` within the zoom's bounds is a
    /// tile: a wrong or missing token, a path that climbs, a host in the
    /// path, a zoom past 19, a tile past its zoom's side, a query, signs in a
    /// number, another method or protocol: none.
    #[test]
    fn the_relay_answers_only_its_own_tiles() {
        let token = "t0k3n";
        assert_eq!(asked("GET /t0k3n/3/4/2.png HTTP/1.1", token), Some((3, 4, 2)));
        assert_eq!(asked("GET /t0k3n/0/0/0.png HTTP/1.0", token), Some((0, 0, 0)));
        assert_eq!(asked("GET /t0k3n/19/524287/524287.png HTTP/1.1", token), Some((19, 524_287, 524_287)));
        for refused in [
            "GET /wrong/3/4/2.png HTTP/1.1",
            "GET /t0k3n0/3/4/2.png HTTP/1.1",
            "GET //3/4/2.png HTTP/1.1",
            "GET /3/4/2.png HTTP/1.1",
            "GET /t0k3n/../3/4/2.png HTTP/1.1",
            "GET /t0k3n/3/../2.png HTTP/1.1",
            "GET /t0k3n/tile.example.org/3/4/2.png HTTP/1.1",
            "GET http://tile.example.org/t0k3n/3/4/2.png HTTP/1.1",
            "GET /t0k3n/20/0/0.png HTTP/1.1",
            "GET /t0k3n/3/8/2.png HTTP/1.1",
            "GET /t0k3n/3/4/8.png HTTP/1.1",
            "GET /t0k3n/3/4/2.png?host=tile.example.org HTTP/1.1",
            "GET /t0k3n/3/+4/2.png HTTP/1.1",
            "GET /t0k3n/3/-4/2.png HTTP/1.1",
            "GET /t0k3n/3/4/2.jpg HTTP/1.1",
            "GET /t0k3n/3/4/2/1.png HTTP/1.1",
            "GET /t0k3n/99999999999/4/2.png HTTP/1.1",
            "POST /t0k3n/3/4/2.png HTTP/1.1",
            "GET /t0k3n/3/4/2.png HTTP/2",
            "GET /t0k3n/3/4/2.png",
            "GET /t0k3n/3/4/2.png HTTP/1.1 more",
            "",
        ] {
            assert_eq!(asked(refused, token), None, "{refused:?}");
        }
        assert_eq!(address_of("https://tile.example.org/", 3, 4, 2), "https://tile.example.org/3/4/2.png");
        assert_eq!(address_of("https://tile.example.org", 3, 4, 2), "https://tile.example.org/3/4/2.png");
        assert_eq!(address_of("https://tile.example.org/{z}/{x}/{y}.png?key=k", 3, 4, 2), "https://tile.example.org/3/4/2.png?key=k");
    }

    /// A tile asked of the relay goes to the server set through the HTTP
    /// door, named `map-tiles`, with Sioul's user agent: one GET of its
    /// path, its picture and its type handed back. A path that is no tile of
    /// the relay's asks the server nothing; no server set asks nothing.
    #[test]
    fn a_tile_goes_through_the_door_named_map_tiles() {
        let picture = b"\x89PNG stand-in".to_vec();
        let mut answer = format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nCache-Control: max-age=604800\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", picture.len()).into_bytes();
        answer.extend_from_slice(&picture);
        let (server, heads) = tile_server(answer);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let tiles = relay(server.clone(), &heard);
        assert!(tiles.address().starts_with("http://127.0.0.1:"), "a port of the loopback");
        let (status, body) = get(&format!("{}3/4/2.png", tiles.address()));
        assert_eq!((status.as_str(), body.as_slice()), ("200 image/png", picture.as_slice()));
        let asked_of_server = heads.lock().unwrap().clone();
        assert_eq!(asked_of_server.len(), 1, "{asked_of_server:?}");
        assert!(asked_of_server[0].starts_with("GET /3/4/2.png HTTP/1.1\r\n"), "one GET of the tile's path: {}", asked_of_server[0]);
        assert!(asked_of_server[0].to_ascii_lowercase().contains(&format!("user-agent: {}\r\n", crate::suggest::AGENT.to_ascii_lowercase())), "Sioul's user agent: {}", asked_of_server[0]);
        assert_eq!(*heard.lock().unwrap(), [Some(Said::new("map-tiles"))], "named at the door");
        // One line in the connection log: the server's name, never the tile, which says the place.
        let host = server.trim_start_matches("http://").trim_end_matches('/').to_string();
        let rows = sioul_core::connections::Log::here().rows(&sioul_core::connections::Asked { most: 20, host, ..Default::default() });
        assert_eq!(rows.iter().map(|r| (r.line.part.as_str(), r.line.requests(), r.line.down, r.line.err.as_str())).collect::<Vec<_>>(), [("map-tiles", 1, picture.len() as u64, "")]);
        assert!(!format!("{rows:?}").contains("3/4"), "never which tile: {rows:?}");
        // Not a tile of the relay's: refused, nothing asked of the server.
        let token = tiles.address().trim_end_matches('/').rsplit('/').next().unwrap().to_string();
        assert_eq!(get(&format!("{}3/4/2.png", tiles.address().replace(&token, "another"))).0, "404");
        assert_eq!(get(&format!("{}20/0/0.png", tiles.address())).0, "404");
        assert_eq!(heads.lock().unwrap().len(), 1, "nothing more asked of the server");
        // No server may be asked: nothing fetched.
        let none = relay(String::new(), &heard);
        assert_eq!(get(&format!("{}3/4/2.png", none.address())).0, "503");
        assert_eq!(heard.lock().unwrap().len(), 1, "nothing went through the door");
    }

    /// An answer that is no picture (a page saying the server refuses) is
    /// never handed to the map as a tile; an error status is handed back
    /// as it came, with no body.
    #[test]
    fn an_answer_that_is_no_picture_is_refused() {
        let page = b"<html>blocked</html>";
        let mut answer = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", page.len()).into_bytes();
        answer.extend_from_slice(page);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (server, _) = tile_server(answer);
        let pages = relay(server, &heard);
        let (status, body) = get(&format!("{}3/4/2.png", pages.address()));
        assert_eq!((status.as_str(), body.len()), ("502", 0));
        let (server, _) = tile_server(b"HTTP/1.1 403 Forbidden\r\nContent-Type: text/html\r\nContent-Length: 7\r\nConnection: close\r\n\r\nrefused".to_vec());
        let refusing = relay(server, &heard);
        let (status, body) = get(&format!("{}3/4/2.png", refusing.address()));
        assert_eq!((status.as_str(), body.len()), ("403", 0));
    }

    /// A request that never ends its head, or says too much, gets no line.
    #[test]
    fn a_request_head_is_read_to_its_end_and_no_further() {
        assert_eq!(request_line(&mut &b"GET /t/1/0/0.png HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"[..]), Some("GET /t/1/0/0.png HTTP/1.1".to_string()));
        assert_eq!(request_line(&mut &b""[..]), None);
        let long = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(HEAD_BYTES));
        assert_eq!(request_line(&mut long.as_bytes()), None);
    }
}
