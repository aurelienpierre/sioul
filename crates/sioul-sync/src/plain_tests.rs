// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `plain` against a WebDAV server in memory that keeps bytes as they are
//! (`Files`: `PROPFIND`, `GET`, `PUT`, `DELETE`, `MKCOL` and `MOVE`, with
//! `If-Match`, `If-None-Match` and ETags that change at each write, as
//! Nextcloud's), two devices' folders made for the test beside it; and,
//! when `SIOUL_PLAIN_WEBDAV` names one, against a real server in a folder of
//! its own (`rclone serve webdav`, `against_a_real_server`).

use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// The server's files and folders, by their paths from its root ("dav/Notes/a.md").
#[derive(Default)]
struct Stored {
    files: BTreeMap<String, (Vec<u8>, u64)>,
    folders: BTreeSet<String>,
    version: u64,
    seen: Vec<String>,
    /// The SHA-1 each file was sent with (`OC-Checksum`), as Nextcloud keeps
    /// it: a write by another program (`Files::put`) leaves it as it was.
    sums: BTreeMap<String, String>,
    /// Requests answered with a status, doing nothing: ("DELETE", 503).
    refused: Vec<(String, u16)>,
    /// Each folder's last change below it, at any depth: its ETag, as Nextcloud's follows what it holds.
    touched: BTreeMap<String, u64>,
}

impl Stored {
    /// A change at `path`: a new version, every folder above it changed.
    fn touch(&mut self, path: &str) -> u64 {
        self.version += 1;
        let mut folder = path;
        while let Some((above, _)) = folder.rsplit_once('/') {
            self.touched.insert(above.to_string(), self.version);
            folder = above;
        }
        self.version
    }
}

#[derive(Default, Clone)]
struct Files(Arc<Mutex<Stored>>);

fn decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn encode(path: &str) -> String {
    path.split('/').map(crate::remote::encode_path).collect::<Vec<_>>().join("/")
}

impl Files {
    fn serve(&self) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let files = self.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let files = files.clone();
                std::thread::spawn(move || files.exchange(stream));
            }
        });
        let mut held = self.0.lock().unwrap();
        held.folders.insert("dav".into());
        format!("{base}/dav/")
    }

    fn exchange(&self, mut stream: TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let mut words = line.split_whitespace();
        let (Some(method), Some(target)) = (words.next().map(str::to_string), words.next().map(str::to_string)) else { return };
        let mut headers: Vec<(String, String)> = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                return;
            }
            let Some((name, value)) = line.trim_end().split_once(':') else { break };
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
        let header = |name: &str| headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
        let length: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        // Names kept in NFC, as Nextcloud keeps them.
        let path = nfc(&decode(target.trim_start_matches('/').trim_end_matches('/')));
        let (status, extra, reply) = self.answer(&method, &path, &header, body);
        let extra: String = extra.iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
        let head = format!("HTTP/1.1 {status} Stand-in\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n", reply.len());
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&reply);
    }

    fn etag(version: u64) -> String {
        format!("\"v{version}\"")
    }

    fn answer(&self, method: &str, path: &str, header: &dyn Fn(&str) -> Option<String>, body: Vec<u8>) -> (u16, Vec<(&'static str, String)>, Vec<u8>) {
        let mut held = self.0.lock().unwrap();
        if let Some((_, status)) = held.refused.iter().find(|(m, _)| m == method).cloned() {
            held.seen.push(format!("{method} {path} refused"));
            return (status, Vec::new(), Vec::new());
        }
        let parent = path.rsplit_once('/').map_or("", |(p, _)| p).to_string();
        let matches = |held: &Stored| match header("if-match") {
            Some(etag) => held.files.get(path).is_some_and(|(_, v)| Files::etag(*v) == etag),
            None => true,
        };
        let status = match method {
            "PROPFIND" => {
                let depth = header("depth").unwrap_or_default();
                let response = |p: &str, held: &Stored| -> Option<String> {
                    if let Some((bytes, v)) = held.files.get(p) {
                        let sum = held.sums.get(p).map(|s| format!("<oc:checksums><oc:checksum>SHA1:{s}</oc:checksum></oc:checksums>")).unwrap_or_default();
                        Some(format!("<d:response><d:href>/{}</d:href><d:propstat><d:prop><d:resourcetype/><d:getetag>{}</d:getetag><d:getcontentlength>{}</d:getcontentlength>{sum}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>", encode(p), Files::etag(*v), bytes.len()))
                    } else if held.folders.contains(p) {
                        // A folder's ETag follows what it holds, at any depth, as Nextcloud's.
                        let latest = held.touched.get(p).copied().unwrap_or(0);
                        Some(format!("<d:response><d:href>/{}/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype><d:getetag>\"f{latest}\"</d:getetag></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>", encode(p)))
                    } else {
                        None
                    }
                };
                let Some(own) = response(path, &held) else { return (404, Vec::new(), Vec::new()) };
                let mut out = String::from("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\" xmlns:oc=\"http://owncloud.org/ns\">");
                out.push_str(&own);
                if depth == "1" && held.folders.contains(path) {
                    let prefix = format!("{path}/");
                    let children: Vec<String> = held.files.keys().chain(held.folders.iter()).filter(|p| p.strip_prefix(&prefix).is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))).cloned().collect();
                    for child in children {
                        out.push_str(&response(&child, &held).unwrap());
                    }
                }
                out.push_str("</d:multistatus>");
                held.seen.push(format!("PROPFIND {path}"));
                return (207, Vec::new(), out.into_bytes());
            }
            "GET" => {
                held.seen.push(format!("GET {path}"));
                return match held.files.get(path) {
                    Some((bytes, v)) => (200, vec![("ETag", Files::etag(*v))], bytes.clone()),
                    None => (404, Vec::new(), Vec::new()),
                };
            }
            "PUT" if !held.folders.contains(&parent) => 409,
            "PUT" if header("if-none-match").as_deref() == Some("*") && held.files.contains_key(path) => 412,
            "PUT" if !matches(&held) => 412,
            "PUT" => {
                let v = held.touch(path);
                held.files.insert(path.to_string(), (body, v));
                if let Some(sum) = header("oc-checksum").and_then(|c| c.strip_prefix("SHA1:").map(str::to_string)) {
                    held.sums.insert(path.to_string(), sum);
                }
                held.seen.push(format!("PUT {path}"));
                return (201, vec![("ETag", Files::etag(v))], Vec::new());
            }
            "DELETE" if !held.files.contains_key(path) => 404,
            "DELETE" if !matches(&held) => 412,
            "DELETE" => {
                held.files.remove(path);
                held.touch(path);
                held.seen.push(format!("DELETE {path}"));
                204
            }
            "MKCOL" if held.folders.contains(path) || held.files.contains_key(path) => 405,
            "MKCOL" if !held.folders.contains(&parent) => 409,
            "MKCOL" => {
                held.folders.insert(path.to_string());
                held.touch(path);
                held.seen.push(format!("MKCOL {path}"));
                201
            }
            "MOVE" => {
                let to = header("destination").unwrap_or_default();
                let to = decode(to.split_once("://").and_then(|(_, rest)| rest.split_once('/')).map_or("", |(_, p)| p).trim_end_matches('/'));
                if !held.files.contains_key(path) {
                    404
                } else if !matches(&held) || held.files.contains_key(&to) {
                    412
                } else {
                    let (bytes, _) = held.files.remove(path).unwrap();
                    let to = nfc(&to);
                    held.touch(path);
                    let v = held.touch(&to);
                    held.files.insert(to.clone(), (bytes, v));
                    if let Some(sum) = held.sums.remove(path) {
                        held.sums.insert(to.clone(), sum);
                    }
                    held.seen.push(format!("MOVE {path} {to}"));
                    201
                }
            }
            _ => 405,
        };
        (status, Vec::new(), Vec::new())
    }

    /// A file there, written by another program (the server's web pages, another device).
    fn put(&self, path: &str, bytes: &[u8]) {
        let mut held = self.0.lock().unwrap();
        let v = held.touch(path);
        let mut folder = String::new();
        for part in path.split('/').collect::<Vec<_>>().split_last().unwrap().1 {
            folder = if folder.is_empty() { part.to_string() } else { format!("{folder}/{part}") };
            held.folders.insert(folder.clone());
        }
        held.files.insert(path.to_string(), (bytes.to_vec(), v));
    }

    fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().files.get(path).map(|(b, _)| b.clone())
    }

    fn remove(&self, path: &str) {
        let mut held = self.0.lock().unwrap();
        held.files.remove(path);
        held.touch(path);
    }

    fn rename(&self, from: &str, to: &str) {
        let mut held = self.0.lock().unwrap();
        let (bytes, _) = held.files.remove(from).unwrap();
        held.touch(from);
        let v = held.touch(to);
        held.files.insert(to.to_string(), (bytes, v));
    }

    fn refuse(&self, method: &str, status: u16) {
        self.0.lock().unwrap().refused = vec![(method.to_string(), status)];
    }

    fn welcome(&self) {
        self.0.lock().unwrap().refused.clear();
    }

    fn seen(&self, what: &str) -> usize {
        self.0.lock().unwrap().seen.iter().filter(|s| s.starts_with(what)).count()
    }

    fn names(&self, under: &str) -> Vec<String> {
        self.0.lock().unwrap().files.keys().filter_map(|p| p.strip_prefix(&format!("{under}/")).map(str::to_string)).collect()
    }

    fn folders(&self) -> BTreeSet<String> {
        self.0.lock().unwrap().folders.clone()
    }
}

/// A test's own folders: two devices' notes, their state, made empty.
struct Bench {
    dir: PathBuf,
    login: Login,
    base: String,
    place: String,
    /// How far apart its steps are (minutes); each step's time.
    apart: i64,
    clock: std::cell::Cell<i64>,
    frugal: bool,
}

impl Bench {
    fn new(name: &str, base: String) -> Bench {
        let dir = crate::dav::stand_in::home().join("plain").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["a/notes", "a/state", "b/notes", "b/state"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let login = Login { account: "cloud".into(), url: format!("{base}remote.php/dav/"), user: "me".into(), password: Some("stand-in".into()) };
        Bench { dir, login, base, place: "Notes".into(), apart: 1, clock: std::cell::Cell::new(NOW), frugal: false }
    }

    fn pair(&self, device: &str) -> Pair {
        Pair { name: "notes".into(), local: self.dir.join(device).join("notes"), base: self.base.clone(), place: self.place.clone(), left_out: ["sioul-shared"].iter().chain(crate::share::not_notes()).map(|s| s.to_string()).collect(), frugal: self.frugal, typed: true }
    }

    fn step(&self, device: &str) -> Outcome {
        let pair = self.pair(device);
        self.clock.set(self.clock.get() + self.apart * 60_000);
        step(&self.dir.join(device).join("state"), &pair, &self.login, if device == "a" { "Phone" } else { "Laptop" }, self.clock.get())
    }

    fn path(&self, device: &str, relative: &str) -> PathBuf {
        self.dir.join(device).join("notes").join(relative)
    }

    fn write(&self, device: &str, relative: &str, bytes: &[u8]) {
        let path = self.path(device, relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        // A new time each write, as an editor's save a moment later has.
        let later = std::time::SystemTime::now() + Duration::from_secs(TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();
    }

    fn read(&self, device: &str, relative: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(device, relative)).ok()
    }

    fn names(&self, device: &str) -> Vec<String> {
        let mut out = Vec::new();
        let root = self.dir.join(device).join("notes");
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap().filter_map(Result::ok) {
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                if entry.file_type().unwrap().is_dir() {
                    folders.push(entry.path());
                } else {
                    out.push(entry.path().strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.sort();
        out
    }
}

static TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
const NOW: i64 = 1_796_220_000_000;

fn server() -> (Files, String) {
    let files = Files::default();
    let base = files.serve();
    (files, base)
}

/// The first step sends every note, its folders made there, bytes as they
/// are (a PDF too); hidden files, Sioul's own lists and the sharing folder
/// stay; a second step with nothing changed sends nothing.
#[test]
fn a_first_step_sends_every_file_as_it_is() {
    let (files, base) = server();
    let bench = Bench::new("first", base);
    let pdf: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
    bench.write("a", "Plan.md", b"# Plan\r\n\r\n- [ ] Call\r\n");
    bench.write("a", "admin/Lease.md", "# Bail\n\nÉté.".as_bytes());
    bench.write("a", "scans/scan.pdf", &pdf);
    bench.write("a", ".obsidian/app.json", b"{}");
    bench.write("a", "sioul-projects.toml", b"[[project]]");
    bench.write("a", "sioul-shared/seal.toml", b"seal");
    bench.write("a", "draft.md~", b"backup");
    let outcome = bench.step("a");
    assert_eq!(outcome.held, None, "{outcome:?}");
    assert_eq!(outcome.sent, 3, "{outcome:?}");
    assert!(outcome.problems.is_empty(), "{outcome:?}");
    assert_eq!(files.names("dav/Notes"), ["Plan.md", "admin/Lease.md", "scans/scan.pdf"]);
    assert_eq!(files.get("dav/Notes/Plan.md").unwrap(), b"# Plan\r\n\r\n- [ ] Call\r\n");
    assert_eq!(files.get("dav/Notes/scans/scan.pdf").unwrap(), pdf);
    assert!(files.folders().contains("dav/Notes/admin"));
    let again = bench.step("a");
    assert_eq!((again.sent, again.fetched), (0, 0), "{again:?}");
}

/// A place whose name the person did not type (the default "Notes") is
/// used when it is there, never made (the hard rule of 3 December 2026):
/// missing, nothing is made nor sent, and the step says so; typed, it is
/// made; a server that refuses to make it (403) is said calmly too.
#[test]
fn a_place_is_made_only_under_a_typed_name() {
    let (files, base) = server();
    let bench = Bench::new("untyped", base);
    bench.write("a", "Plan.md", b"# Plan\n");
    let mut pair = bench.pair("a");
    pair.typed = false;
    let outcome = step(&bench.dir.join("a").join("state"), &pair, &bench.login, "Phone", NOW);
    assert_eq!(outcome.held, Some(Held::NoPlace), "{outcome:?}");
    assert_eq!((files.seen("MKCOL"), outcome.sent), (0, 0), "nothing made, nothing sent");
    files.refuse("MKCOL", 403);
    pair.typed = true;
    let outcome = step(&bench.dir.join("a").join("state"), &pair, &bench.login, "Phone", NOW + 60_000);
    assert_eq!(outcome.held, Some(Held::NoRight), "{outcome:?}");
    // No room there (507): said as such, asked again at the next step.
    files.refuse("MKCOL", 507);
    let outcome = step(&bench.dir.join("a").join("state"), &pair, &bench.login, "Phone", NOW + 120_000);
    assert_eq!(outcome.held, Some(Held::NoRoom), "{outcome:?}");
}

/// A blank profile beside a server that holds notes: every one comes, byte
/// for byte; a change on each side goes to the other.
#[test]
fn a_blank_profile_fetches_everything_then_changes_go_both_ways() {
    let (files, base) = server();
    let bench = Bench::new("blank", base);
    files.put("dav/Notes/Plan.md", b"# Plan\n");
    files.put("dav/Notes/Recettes/Pain.txt", "Farine, eau, sel.".as_bytes());
    let outcome = bench.step("b");
    assert_eq!(outcome.fetched, 2, "{outcome:?}");
    assert_eq!(bench.names("b"), ["Plan.md", "Recettes/Pain.txt"]);
    assert_eq!(bench.read("b", "Recettes/Pain.txt").unwrap(), "Farine, eau, sel.".as_bytes());
    // Changed here: sent over the version there as seen.
    bench.write("b", "Plan.md", b"# Plan\n\n- [x] Call\n");
    let outcome = bench.step("b");
    assert_eq!((outcome.sent, outcome.fetched), (1, 0), "{outcome:?}");
    assert_eq!(files.get("dav/Notes/Plan.md").unwrap(), b"# Plan\n\n- [x] Call\n");
    // Changed there (Nextcloud Notes, the web): fetched over the file here as seen.
    files.put("dav/Notes/Plan.md", b"# Plan\n\nEdited on the web.\n");
    let outcome = bench.step("b");
    assert_eq!((outcome.sent, outcome.fetched), (0, 1), "{outcome:?}");
    assert_eq!(bench.read("b", "Plan.md").unwrap(), b"# Plan\n\nEdited on the web.\n");
    assert!(outcome.conflicts.is_empty());
}

/// Changed on both sides: the server's keeps the name, this device's goes
/// beside as "name (conflict, device, date).md", and is sent too; both
/// devices end with both versions.
#[test]
fn a_conflict_keeps_both_versions() {
    let (files, base) = server();
    let bench = Bench::new("conflict", base);
    bench.write("a", "Plan.md", b"one\n");
    bench.step("a");
    bench.step("b");
    assert_eq!(bench.read("b", "Plan.md").unwrap(), b"one\n");
    bench.write("a", "Plan.md", b"one\nfrom the phone\n");
    bench.write("b", "Plan.md", b"one\nfrom the laptop\n");
    assert_eq!(bench.step("a").sent, 1);
    let outcome = bench.step("b");
    assert_eq!(outcome.conflicts.len(), 1, "{outcome:?}");
    let copy = &outcome.conflicts[0];
    assert!(copy.starts_with("Plan (conflict, Laptop, ") && copy.ends_with(").md"), "{copy}");
    assert_eq!(bench.read("b", "Plan.md").unwrap(), b"one\nfrom the phone\n", "the server's keeps the name");
    assert_eq!(bench.read("b", copy).unwrap(), b"one\nfrom the laptop\n", "this device's beside it");
    assert_eq!(files.get(&format!("dav/Notes/{copy}")).unwrap(), b"one\nfrom the laptop\n", "and sent");
    bench.step("a");
    assert_eq!(bench.read("a", copy).unwrap(), b"one\nfrom the laptop\n", "the other device has both");
    // Both sides the same content, changed apart: no conflict.
    bench.write("a", "Same.md", b"same\n");
    bench.write("b", "Same.md", b"same\n");
    bench.step("a");
    let outcome = bench.step("b");
    assert!(outcome.conflicts.is_empty(), "{outcome:?}");
}

/// Taken out by Sioul here: taken out there. Missing for another reason
/// (another app): it comes back from the server, said. Taken out there:
/// taken out here while as both sides agreed; changed here meanwhile, sent again.
#[test]
fn deletions_on_each_side() {
    let (files, base) = server();
    let bench = Bench::new("deletions", base);
    for name in ["Sioul.md", "Other.md", "There.md", "Changed.md"] {
        bench.write("a", name, name.as_bytes());
    }
    bench.step("a");
    // Sioul's own Delete.
    deleted_by_sioul(&bench.dir.join("a/state"), &bench.path("a", "Sioul.md")).unwrap();
    std::fs::remove_file(bench.path("a", "Sioul.md")).unwrap();
    // Another app's.
    std::fs::remove_file(bench.path("a", "Other.md")).unwrap();
    // The server's web pages.
    files.remove("dav/Notes/There.md");
    files.remove("dav/Notes/Changed.md");
    bench.write("a", "Changed.md", b"changed here meanwhile");
    let outcome = bench.step("a");
    assert_eq!(outcome.removed_there, 1, "{outcome:?}");
    assert!(files.get("dav/Notes/Sioul.md").is_none(), "taken out there");
    assert_eq!(outcome.came_back, ["Other.md"], "{outcome:?}");
    assert_eq!(bench.read("a", "Other.md").unwrap(), b"Other.md", "it came back");
    assert_eq!(outcome.removed_here, 1, "{outcome:?}");
    assert!(bench.read("a", "There.md").is_none(), "taken out here");
    assert_eq!(files.get("dav/Notes/Changed.md").unwrap(), b"changed here meanwhile", "a change wins over a deletion");
    let again = bench.step("a");
    assert_eq!((again.sent, again.fetched, again.removed_here, again.removed_there), (0, 0, 0, 0), "{again:?}");
}

/// Renamed by another app here (moved into a folder): moved there too, no
/// copy sent; renamed there: the new name comes, the old one goes here.
#[test]
fn a_file_renamed_by_another_app() {
    let (files, base) = server();
    let bench = Bench::new("renamed", base);
    bench.write("a", "Lease.md", b"# Lease\n");
    bench.step("a");
    std::fs::create_dir_all(bench.path("a", "admin")).unwrap();
    std::fs::rename(bench.path("a", "Lease.md"), bench.path("a", "admin/Lease 2026.md")).unwrap();
    let outcome = bench.step("a");
    assert_eq!((outcome.moved, outcome.sent), (1, 0), "{outcome:?}");
    assert_eq!(files.names("dav/Notes"), ["admin/Lease 2026.md"]);
    assert!(files.0.lock().unwrap().seen.iter().any(|s| s == "MOVE dav/Notes/Lease.md dav/Notes/admin/Lease 2026.md"));
    files.rename("dav/Notes/admin/Lease 2026.md", "dav/Notes/admin/Bail.md");
    let outcome = bench.step("a");
    assert_eq!((outcome.fetched, outcome.removed_here), (1, 1), "{outcome:?}");
    assert_eq!(bench.names("a"), ["admin/Bail.md"]);
    assert_eq!(bench.read("a", "admin/Bail.md").unwrap(), b"# Lease\n");
}

/// Held: the folder here unreadable, the folder there gone, most files gone
/// on one side at once: nothing written, nothing taken out, on either side.
#[test]
fn nothing_is_taken_out_when_a_side_is_missing() {
    let (files, base) = server();
    let bench = Bench::new("held", base);
    for n in 0..20 {
        bench.write("a", &format!("n{n}.md"), format!("{n}").as_bytes());
    }
    bench.step("a");
    assert_eq!(files.names("dav/Notes").len(), 20);
    // The notes folder not there (a drive not plugged in).
    std::fs::rename(bench.dir.join("a/notes"), bench.dir.join("a/away")).unwrap();
    assert_eq!(bench.step("a").held, Some(Held::Unreachable));
    assert_eq!(files.names("dav/Notes").len(), 20);
    std::fs::rename(bench.dir.join("a/away"), bench.dir.join("a/notes")).unwrap();
    // Most notes missing here (an access taken back), none taken out by Sioul.
    for n in 0..15 {
        std::fs::rename(bench.path("a", &format!("n{n}.md")), bench.dir.join(format!("a/state/n{n}.md"))).unwrap();
    }
    assert_eq!(bench.step("a").held, Some(Held::ManyGoneHere(15)));
    assert_eq!(files.names("dav/Notes").len(), 20, "nothing taken out there");
    for n in 0..15 {
        std::fs::rename(bench.dir.join(format!("a/state/n{n}.md")), bench.path("a", &format!("n{n}.md"))).unwrap();
    }
    // Most gone there at once, nothing in their place (a folder emptied on the web).
    for n in 0..15 {
        files.remove(&format!("dav/Notes/n{n}.md"));
    }
    assert_eq!(bench.step("a").held, Some(Held::ManyGoneThere(15)));
    assert_eq!(bench.names("a").len(), 20, "nothing taken out here");
    // The folder there gone whole.
    {
        let mut held = files.0.lock().unwrap();
        held.files.clear();
        held.folders.remove("dav/Notes");
        held.touch("dav/Notes");
    }
    assert_eq!(bench.step("a").held, Some(Held::GoneThere));
    assert_eq!(bench.names("a").len(), 20);
}

/// B1: what a Sioul writer can leave in the notes, papers or letters folder
/// never goes, by what it is: every list of the sharing's registry
/// (`share::LISTS`, `share::not_notes`) under its name, its copies before a
/// rename (`-2` and on), its conflicted copies of either form, the `.new` its
/// writer leaves, a lock, a temporary file, at the top and in a folder; and
/// Sioul's own writers run for real in the folder (`files::write_whole`, a
/// projects' list renamed twice) leave nothing a step sends. A note named
/// like one of them but not starting so (`Budget sioul-notes.md`) goes.
#[test]
fn nothing_a_sioul_writer_leaves_is_sent() {
    let (files, base) = server();
    let bench = Bench::new("sioul-own", base);
    let pair = bench.pair("a");
    let mut names: Vec<String> = crate::share::LISTS.iter().map(|l| l.trim_start_matches("files/").trim_start_matches("notes/").to_string()).collect();
    names.extend(crate::share::not_notes().iter().filter(|n| n.starts_with("sioul-")).map(|n| n.to_string()));
    names.extend([sioul_core::projects::BEFORE_RENAME.to_string()]);
    for name in names.clone() {
        let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s).to_string();
        let extension = name.rsplit_once('.').map_or(String::new(), |(_, e)| format!(".{e}"));
        let made = [
            name.clone(),
            format!("{name}.before-rename"),
            format!("{name}.before-rename-2"),
            format!("{name}.before-rename-37"),
            format!("{name}.new"),
            format!(".{name}.lock"),
            crate::share::temporary(Path::new(&name)).display().to_string(),
            format!("{}{extension}", crate::share::conflict_name(&stem, NOW)),
            conflict_name(&name, "Phone", NOW),
        ];
        for made in made {
            let deeper = if name.contains('/') { vec![] } else { vec![format!("admin/{made}")] };
            for at in std::iter::once(made.clone()).chain(deeper) {
                assert!(pair.left_out(&nfc(&at)), "{at} would go");
            }
        }
    }
    // Every entry of the notes' registry that is no `sioul-` name is a folder the caller leaves out.
    for entry in crate::share::not_notes().iter().filter(|n| !sioul_own(n)) {
        assert!(["papers", "letters"].contains(entry), "{entry}: neither Sioul's own by its name nor a folder left out");
    }
    // The writers themselves, in the folder.
    let notes = bench.dir.join("a/notes");
    for name in &names {
        std::fs::create_dir_all(notes.join(name).parent().unwrap()).unwrap();
        sioul_core::sealed::files::write_whole(&notes.join(name), &notes.join(format!("{name}.new")), b"[[project]]\nname = \"private\"\n").unwrap();
    }
    std::fs::write(notes.join("sioul-cases.toml"), "[[case]]\nname = \"private\"\n").unwrap();
    for _ in 0..2 {
        let _ = sioul_core::projects::rename_file(&notes);
        std::fs::write(notes.join("sioul-cases.toml"), "[[case]]\nname = \"private\"\n").unwrap();
        let _ = std::fs::remove_file(notes.join("sioul-projects.toml"));
    }
    bench.write("a", "Plan.md", b"# Plan\n");
    bench.write("a", "Budget sioul-notes.md", b"words");
    let outcome = bench.step("a");
    assert_eq!(files.names("dav/Notes"), ["Budget sioul-notes.md", "Plan.md"], "{outcome:?}");
}

/// S1: a deletion by Sioul is used up only once the server confirmed it: a
/// failed DELETE, a held step and a stop keep it, and the note never comes back.
#[test]
fn a_deletion_by_sioul_survives_a_failure_a_hold_and_a_stop() {
    let (files, base) = server();
    let bench = Bench::new("deletion-kept", base);
    bench.write("a", "Gone.md", b"bye");
    bench.write("a", "Stays.md", b"hi");
    bench.step("a");
    deleted_by_sioul(&bench.dir.join("a/state"), &bench.path("a", "Gone.md")).unwrap();
    std::fs::remove_file(bench.path("a", "Gone.md")).unwrap();
    // The server refuses the DELETE (a lock, a 5xx).
    files.refuse("DELETE", 503);
    let failed = bench.step("a");
    assert!(failed.came_back.is_empty() && bench.read("a", "Gone.md").is_none(), "{failed:?}");
    assert!(!failed.problems.is_empty(), "{failed:?}");
    files.welcome();
    // A held step (the folder here away a moment): kept.
    std::fs::rename(bench.dir.join("a/notes"), bench.dir.join("a/away")).unwrap();
    assert_eq!(bench.step("a").held, Some(Held::Unreachable));
    std::fs::rename(bench.dir.join("a/away"), bench.dir.join("a/notes")).unwrap();
    // A stop: the record is a file written whole, read again by the next process.
    let acts = std::fs::read_to_string(bench.dir.join("a/state/share/plain/acts.json")).unwrap();
    assert!(acts.contains("Gone.md"), "{acts}");
    let done = bench.step("a");
    assert_eq!(done.removed_there, 1, "{done:?}");
    assert!(files.get("dav/Notes/Gone.md").is_none() && bench.read("a", "Gone.md").is_none());
    let acts = std::fs::read_to_string(bench.dir.join("a/state/share/plain/acts.json")).unwrap();
    assert!(!acts.contains("Gone.md"), "used up once confirmed: {acts}");
}

/// S2: a note and a folder renamed in Sioul, typed into before the next
/// step: moved there, then the change sent; the old names never come back.
#[test]
fn a_rename_in_sioul_moves_there_whatever_was_typed() {
    let (files, base) = server();
    let bench = Bench::new("renamed-in-sioul", base);
    bench.write("a", "Untitled.md", b"one");
    bench.write("a", "Old/A.md", b"a");
    bench.write("a", "Old/B.md", b"b");
    bench.step("a");
    let state = bench.dir.join("a/state");
    std::fs::rename(bench.path("a", "Untitled.md"), bench.path("a", "Courses.md")).unwrap();
    moved_by_sioul(&state, &bench.path("a", "Untitled.md"), &bench.path("a", "Courses.md")).unwrap();
    bench.write("a", "Courses.md", b"one\n- [ ] bread");
    std::fs::rename(bench.path("a", "Old"), bench.path("a", "New")).unwrap();
    moved_by_sioul(&state, &bench.path("a", "Old"), &bench.path("a", "New")).unwrap();
    bench.write("a", "New/A.md", b"a, and [[New/B]]");
    let outcome = bench.step("a");
    assert_eq!((outcome.moved, outcome.sent), (3, 2), "{outcome:?}");
    assert!(outcome.came_back.is_empty(), "{outcome:?}");
    assert_eq!(files.names("dav/Notes"), ["Courses.md", "New/A.md", "New/B.md"]);
    assert_eq!(files.get("dav/Notes/Courses.md").unwrap(), b"one\n- [ ] bread");
    assert_eq!(bench.names("a"), ["Courses.md", "New/A.md", "New/B.md"]);
    assert!(!std::fs::read_to_string(state.join("share/plain/acts.json")).unwrap_or_default().contains("Untitled"), "used up");
}

/// S3: both sides changed, the server's checksum still the one both agreed
/// on (a writer there that left it stale): the server's file is read, and
/// both versions are kept; never written over on the checksum's word.
#[test]
fn a_stale_checksum_never_lets_a_change_there_be_written_over() {
    let (files, base) = server();
    let bench = Bench::new("stale-sum", base);
    bench.write("a", "Plan.md", b"agreed");
    bench.step("a");
    // Nextcloud Notes on the web: the content changes, the stored checksum stays.
    files.put("dav/Notes/Plan.md", b"changed on the web");
    assert!(files.0.lock().unwrap().sums.contains_key("dav/Notes/Plan.md"), "the stale checksum is said");
    bench.write("a", "Plan.md", b"changed on the phone");
    let outcome = bench.step("a");
    assert_eq!(outcome.conflicts.len(), 1, "{outcome:?}");
    assert_eq!(bench.read("a", "Plan.md").unwrap(), b"changed on the web");
    assert_eq!(files.get("dav/Notes/Plan.md").unwrap(), b"changed on the web");
    assert_eq!(bench.read("a", &outcome.conflicts[0]).unwrap(), b"changed on the phone");
    // As both agreed there (its ETag alone moved), this device's change goes.
    bench.write("a", "Plan.md", b"changed on the phone again");
    {
        let mut held = files.0.lock().unwrap();
        let v = held.touch("dav/Notes/Plan.md");
        held.files.get_mut("dav/Notes/Plan.md").unwrap().1 = v;
    }
    let outcome = bench.step("a");
    assert!(outcome.conflicts.is_empty(), "{outcome:?}");
    assert_eq!(files.get("dav/Notes/Plan.md").unwrap(), b"changed on the phone again");
}

/// S4: a name written in NFD here (from a Mac) is one with its NFC form
/// there: sent under NFC, its edit goes over it, nothing fetched twice; a
/// send refused twice is said and not tried at each step.
#[test]
fn names_are_compared_in_nfc_and_a_refusal_is_said_once() {
    let (files, base) = server();
    let bench = Bench::new("nfc", base);
    let decomposed = "Re\u{301}sume\u{301}.md";
    bench.write("a", decomposed, b"one");
    let first = bench.step("a");
    assert_eq!(first.sent, 1, "{first:?}");
    assert_eq!(files.names("dav/Notes"), ["R\u{e9}sum\u{e9}.md"], "NFC there");
    bench.write("a", decomposed, b"one, edited");
    let second = bench.step("a");
    assert_eq!((second.sent, second.fetched), (1, 0), "{second:?}");
    assert_eq!(files.get("dav/Notes/R\u{e9}sum\u{e9}.md").unwrap(), b"one, edited");
    assert_eq!(bench.names("a"), [decomposed], "the file here keeps its own name, and no second one");
    // A server that refuses every send: tried, compared once, then said and left.
    files.refuse("PUT", 412);
    bench.write("a", decomposed, b"one, edited again");
    let refused = bench.step("a");
    assert_eq!(refused.stuck.len(), 1, "{refused:?}");
    let puts = files.seen("PUT");
    let again = bench.step("a");
    assert_eq!(again.stuck.len(), 1, "{again:?}");
    assert_eq!(files.seen("PUT"), puts, "not tried at each step");
    files.welcome();
    bench.write("a", decomposed, b"one, edited a third time");
    let free = bench.step("a");
    assert_eq!((free.sent, free.stuck.len()), (1, 0), "{free:?}");
}

/// S5: most files gone there at once wait for the person's word, said in
/// `held.json`; "put them back" sends them again, "remove them here too"
/// puts them in the trash here; the word ends the hold. Most files missing
/// here: "remove" takes them off the server.
#[test]
fn a_hold_ends_with_the_person_s_word() {
    let (files, base) = server();
    let bench = Bench::new("hold-word", base);
    let state = bench.dir.join("a/state");
    for n in 0..20 {
        bench.write("a", &format!("n{n}.md"), format!("{n}").as_bytes());
    }
    bench.step("a");
    for n in 0..15 {
        files.remove(&format!("dav/Notes/n{n}.md"));
    }
    assert_eq!(bench.step("a").held, Some(Held::ManyGoneThere(15)));
    let held = waiting(&state);
    assert_eq!((held["notes"].side.as_str(), held["notes"].count), ("there", 15));
    assert_eq!(bench.step("a").held, Some(Held::ManyGoneThere(15)), "nothing done until the word");
    decide(&state, "notes", "restore").unwrap();
    let restored = bench.step("a");
    assert_eq!((restored.held.clone(), restored.sent), (None, 15), "{restored:?}");
    assert_eq!(files.names("dav/Notes").len(), 20);
    assert!(waiting(&state).is_empty(), "the hold ended");
    for n in 0..15 {
        files.remove(&format!("dav/Notes/n{n}.md"));
    }
    let again = bench.step("a");
    assert!(again.held.is_some(), "{again:?}");
    decide(&state, "notes", "remove").unwrap();
    let removed = bench.step("a");
    assert_eq!(removed.removed_here, 15, "{removed:?}");
    assert_eq!(bench.names("a").len(), 5);
    assert_eq!(std::fs::read_dir(bench.path("a", ".trash")).unwrap().count(), 15, "kept in the trash here");
    // Missing here: the word "remove" takes them off the server.
    for n in 15..20 {
        bench.write("a", &format!("m{n}.md"), b"m");
    }
    for n in 0..10 {
        bench.write("a", &format!("k{n}.md"), b"k");
    }
    bench.step("a");
    for n in 0..10 {
        std::fs::remove_file(bench.path("a", &format!("k{n}.md"))).unwrap();
    }
    for n in 15..20 {
        std::fs::remove_file(bench.path("a", &format!("n{n}.md"))).unwrap();
    }
    assert_eq!(bench.step("a").held, Some(Held::ManyGoneHere(15)));
    decide(&state, "notes", "remove").unwrap();
    let gone = bench.step("a");
    assert_eq!(gone.removed_there, 15, "{gone:?}");
    assert_eq!(files.names("dav/Notes").len(), 5);
}

/// S7: a step with nothing changed there lists only the folder itself; a
/// change in one folder lists that folder alone; on a metered line, a file
/// of a megabyte or more waits.
#[test]
fn only_what_changed_there_is_listed_and_a_metered_line_waits() {
    let (files, base) = server();
    let mut bench = Bench::new("etags", base);
    for folder in ["a", "b", "c"] {
        bench.write("a", &format!("{folder}/note.md"), folder.as_bytes());
    }
    bench.step("a");
    bench.step("a");
    let quiet = bench.step("a");
    assert_eq!(quiet.listed, 1, "{quiet:?}");
    files.put("dav/Notes/b/note.md", b"b, edited");
    let one = bench.step("a");
    assert_eq!((one.listed, one.fetched), (2, 1), "the folder itself and b: {one:?}");
    assert_eq!(bench.read("a", "b/note.md").unwrap(), b"b, edited");
    bench.frugal = true;
    let large = vec![b'x'; (METERED_LARGEST + 1) as usize];
    bench.write("a", "scan.pdf", &large);
    let metered = bench.step("a");
    assert_eq!((metered.sent, metered.waiting), (0, 1), "{metered:?}");
    bench.frugal = false;
    assert_eq!(bench.step("a").sent, 1);
}

#[test]
fn a_conflict_copy_is_named_by_device_and_date() {
    let name = conflict_name("admin/Plan.md", "Pixel / 7", NOW);
    assert!(name.starts_with("admin/Plan (conflict, Pixel 7, 2026-") && name.ends_with(").md"), "{name}");
    assert!(conflict_name("Notes", "", NOW).starts_with("Notes (conflict, this device, "));
    assert!(conflict_name("Pain.txt", "Laptop", NOW).ends_with(").txt"));
}

/// The same steps against a real WebDAV server, when one is named
/// (`SIOUL_PLAIN_WEBDAV=http://127.0.0.1:<port>/`, `rclone serve webdav` in
/// a folder made for the test), in a folder of its own there.
#[test]
fn against_a_real_server() {
    let Ok(base) = std::env::var("SIOUL_PLAIN_WEBDAV") else {
        eprintln!("SIOUL_PLAIN_WEBDAV not set: no real server tried");
        return;
    };
    let base = if base.ends_with('/') { base } else { format!("{base}/") };
    let mut bench = Bench::new("real", base);
    // Its folders' ETags may not follow what they hold (rclone's do not): each step lists the whole tree.
    bench.apart = 11;
    // A folder of its own there at each run.
    bench.place = format!("Notes-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis());
    let pdf: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
    bench.write("a", "Plan.md", b"# Plan\n");
    bench.write("a", "scans/scan.pdf", &pdf);
    let first = bench.step("a");
    assert_eq!((first.sent, first.held.clone()), (2, None), "{first:?}");
    let blank = bench.step("b");
    assert_eq!(blank.fetched, 2, "{blank:?}");
    assert_eq!(bench.names("b"), ["Plan.md", "scans/scan.pdf"], "{blank:?}");
    assert_eq!(bench.read("b", "scans/scan.pdf").unwrap(), pdf);
    bench.write("a", "Plan.md", b"# Plan\nfrom a\n");
    bench.write("b", "Plan.md", b"# Plan\nfrom b\n");
    bench.step("a");
    let conflict = bench.step("b");
    assert_eq!(conflict.conflicts.len(), 1, "{conflict:?}");
    assert_eq!(bench.read("b", "Plan.md").unwrap(), b"# Plan\nfrom a\n");
    std::fs::rename(bench.path("a", "scans/scan.pdf"), bench.path("a", "scan.pdf")).unwrap();
    let moved = bench.step("a");
    assert_eq!(moved.moved, 1, "{moved:?}");
    deleted_by_sioul(&bench.dir.join("a/state"), &bench.path("a", "Plan.md")).unwrap();
    std::fs::remove_file(bench.path("a", "Plan.md")).unwrap();
    assert_eq!(bench.step("a").removed_there, 1);
    let b = bench.step("b");
    assert_eq!((b.removed_here, b.fetched), (2, 1), "{b:?}");
    assert!(bench.read("b", "Plan.md").is_none() && bench.read("b", "scan.pdf").unwrap() == pdf);
    // A rename in Sioul, typed into before the step; a name written in NFD.
    let state = bench.dir.join("a/state");
    bench.write("a", "Untitled.md", b"one");
    bench.write("a", "Re\u{301}sume\u{301}.md", b"nfd");
    bench.step("a");
    std::fs::rename(bench.path("a", "Untitled.md"), bench.path("a", "Courses.md")).unwrap();
    moved_by_sioul(&state, &bench.path("a", "Untitled.md"), &bench.path("a", "Courses.md")).unwrap();
    bench.write("a", "Courses.md", b"one, two");
    bench.write("a", "Re\u{301}sume\u{301}.md", b"nfd, edited");
    let renamed = bench.step("a");
    assert_eq!((renamed.moved, renamed.sent, renamed.came_back.len(), renamed.stuck.len()), (1, 2, 0, 0), "{renamed:?}");
    let b = bench.step("b");
    assert!(b.problems.is_empty(), "{b:?}");
    assert_eq!(bench.read("b", "Courses.md").unwrap(), b"one, two");
    assert_eq!(bench.read("b", "R\u{e9}sum\u{e9}.md").unwrap(), b"nfd, edited");
    assert!(bench.read("b", "Untitled.md").is_none());
    eprintln!("tried against {}", bench.base);
}
