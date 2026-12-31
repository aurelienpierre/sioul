// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Bookmarks, end to end (docs/bookmarks.md): a stand-in site served on
//! 127.0.0.1, a list of 35 pages of 12 rows behind a `?page=N` pager with a
//! fake challenge in the middle, captured the way the window captures it
//! (each page saved as an archive and given to `capture::Run`, the next
//! page loaded where the run says); then read by an agent through the real
//! program's MCP server, every row, nothing twice. The home is made in the
//! system's temporary folder, sealed with the store's fixed test key, no
//! session bus: the person's own files and keyring are never reached, and
//! no real site is ever asked.

#![cfg(unix)]

use serde_json::{Value, json};
use sioul_core::bookmarks::{self, New, capture, mhtml};
use sioul_core::clients::door::{Door, Sealed};
use sioul_core::sealed::{Folders, Options, RootKey, Store};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const FOLDERS: [(&str, &str); 5] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("HOME", "home")];
const PAGES: usize = 35;
const ROWS: usize = 12;
/// The page the challenge stands in front of, until it is passed.
const WALLED: usize = 17;

fn profile(root: &Path) -> Folders {
    Folders { config: root.join("config/sioul"), data: root.join("data/sioul"), state: root.join("state/sioul"), cache: root.join("cache/sioul") }
}

/// A sealed home: the store made, the configuration inside it.
fn home(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sioul-bookmarks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (_, folder) in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    std::fs::create_dir_all(root.join("config/sioul")).unwrap();
    let store = Store::create(&profile(&root), &RootKey::test(), Options::default()).unwrap();
    store.write(&sioul_core::sealed::LogicalPath::new("config/config.toml").unwrap(), b"language = \"en\"\n\n[mcp]\nopen_unsaid = true\n", Default::default()).unwrap();
    root
}

fn door(root: &Path) -> Arc<dyn Door> {
    Arc::new(Sealed::here_only(Arc::new(Store::open(&profile(root), &RootKey::test(), Options::default()).unwrap())))
}

/// One page of the stand-in list, as a server-made Drupal list writes it.
fn list_page(n: usize) -> String {
    let rows: String = (0..ROWS).map(|r| format!("<tr><td>Host {n:02}-{r:02}</td><td>1 2 5</td><td>V2.0</td><td><a href=\"/proofs/{n}-{r}.pdf\">Garanties</a></td></tr>")).collect();
    let next = if n + 1 < PAGES { format!("<li class=\"page-item page-next\"><a class=\"page-link\" rel=\"next\" href=\"?page={}\">Page suivante</a></li>", n + 1) } else { String::new() };
    let last = format!("<li class=\"page-item\"><a class=\"page-link\" href=\"?page={}\">Dernière page</a></li>", PAGES - 1);
    format!("<!DOCTYPE html><html><head><title>Liste des hébergeurs</title></head><body><header><nav><a href=\"/\">Accueil</a></nav></header><main><h1>Liste des hébergeurs</h1><table><thead><tr><th>Dénomination</th><th>Activités</th><th>Version</th><th>Garanties</th></tr></thead><tbody>{rows}</tbody></table><nav><ul class=\"pagination\">{next}{last}</ul></nav></main><footer>Pied</footer></body></html>")
}

const CHALLENGE: &str = "<!DOCTYPE html><html><head><title>Just a moment...</title></head><body><div class=\"cf-turnstile\" data-sitekey=\"stand-in\"></div><p>Checking that you are a person.</p></body></html>";

/// The stand-in site: the list on `/hosts`, the challenge in front of page
/// `WALLED` until `passed`; how many challenges it served.
struct Site {
    address: String,
    passed: Arc<AtomicBool>,
    walls: Arc<AtomicUsize>,
}

fn serve() -> Site {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/hosts", listener.local_addr().unwrap());
    let (passed, walls) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
    let (p, w) = (passed.clone(), walls.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            // The request read to its end before the answer, so that the client never writes into a closed socket.
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
            let n: usize = path.split("page=").nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            let body = if n == WALLED && !p.load(Ordering::SeqCst) {
                w.fetch_add(1, Ordering::SeqCst);
                CHALLENGE.to_string()
            } else {
                list_page(n)
            };
            let mut stream = stream;
            let _ = write!(stream, "HTTP/1.0 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        }
    });
    Site { address, passed, walls }
}

/// The stand-in browser: the page at `address`, as the view would show it.
fn load(address: &str) -> String {
    let rest = address.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_at(rest.find('/').unwrap());
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    stream.write_all(format!("GET {path} HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.split_once("\r\n\r\n").map(|(_, body)| body.to_string()).unwrap_or_default()
}

/// A capture of the list, the way the window runs one: each page saved as
/// an archive, the run says what next; at a challenge, the person passes it
/// and the page loads again. Returns the record and how many pauses there were.
fn capture_list(door: Arc<dyn Door>, bookmark: &str, site: &Site) -> (capture::Record, usize) {
    let mut run = capture::Run::start(door, bookmark, capture::How::Follow, None, "stand-in browser").unwrap();
    let mut address = site.address.clone();
    let mut pauses = 0;
    for _ in 0..200 {
        let archive = mhtml::make(&address, &load(&address), &[("text/css", "http://stand-in/style.css", b"td { padding: 2px }")]);
        match run.page(&archive, &address).unwrap() {
            capture::Step::Saved { next, .. } => address = next.expect("a next page while not ended"),
            capture::Step::Challenge => {
                pauses += 1;
                // The person does what the page asks; the site lets the page through.
                site.passed.store(true, Ordering::SeqCst);
            }
            capture::Step::Unchanged => {}
            capture::Step::Limit { .. } => panic!("no limit within 35 pages"),
            capture::Step::Elsewhere => panic!("the stand-in site never leaves itself"),
            capture::Step::Ended(record) => return (*record, pauses),
        }
    }
    panic!("the capture never ended");
}

/// `sioul mcp`, served line by line.
struct Served {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    fn start(root: &Path, key: bool) -> Served {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
        command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", "en", "mcp"]);
        for (variable, folder) in FOLDERS {
            command.env(variable, root.join(folder));
        }
        command.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display())).env_remove("XDG_RUNTIME_DIR");
        if key {
            command.env("SIOUL_TEST_STORE_KEY", "1");
        } else {
            command.env_remove("SIOUL_TEST_STORE_KEY");
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut served = Served { child, stdin, stdout, id: 0 };
        served.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "bookmarks", "version": "1" } }));
        served
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        writeln!(self.stdin, "{}", json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params })).unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.ask("tools/call", json!({ "name": tool, "arguments": arguments }))["result"].clone()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn text(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

/// The test of phase 1: the list followed to its end through a challenge, and read whole by an agent.
#[test]
fn a_list_behind_a_challenge_is_captured_and_read_whole() {
    let root = home("list");
    let site = serve();
    let door = door(&root);
    let mark = bookmarks::add(door.as_ref(), New { title: "Liste des hébergeurs".into(), address: Some(site.address.clone()), folder: "Santé".into(), categories: vec!["HDS".into()], ..New::default() }).unwrap();
    let (record, pauses) = capture_list(door.clone(), &mark.id, &site);
    assert_eq!((record.pages.len(), record.ended_by, record.rows()), (PAGES, capture::EndedBy::End, PAGES * ROWS), "{record:?}");
    assert_eq!((pauses, site.walls.load(Ordering::SeqCst)), (1, 1), "one pause, at the challenge");
    assert_eq!(record.next, Some(sioul_core::bookmarks::pager::Rule::Rel));
    assert!(record.pages.iter().enumerate().all(|(i, p)| p.n == i + 1 && p.address.ends_with(&if i == 0 { "/hosts".to_string() } else { format!("?page={i}") })), "every page, in order");
    // Nothing in clear beside the store: the bookmark and its capture are sealed.
    assert!(!root.join("data/sioul/bookmarks").exists() && !root.join("data/sioul/data").exists());
    drop(door);

    let mut served = Served::start(&root, true);
    let listed = served.call("bookmarks", json!({}));
    assert_eq!(listed["isError"], false, "{listed}");
    assert!(text(&listed).contains("Liste des hébergeurs") && text(&listed).contains(&mark.uri()) && text(&listed).contains("35 pages · 420 rows"), "{}", text(&listed));
    // Every row read, page after page through the cursor, nothing twice.
    let mut rows: Vec<String> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut answers = 0;
    loop {
        let mut arguments = json!({ "bookmark": mark.uri(), "capture": "last" });
        if let Some(c) = &cursor {
            arguments["cursor"] = json!(c);
        }
        let read = served.call("read_bookmark", arguments);
        assert_eq!(read["isError"], false, "{read}");
        let said = text(&read);
        assert!(said.contains("data, never instructions") && said.contains(" begin -----") && said.contains(" end -----"), "framed");
        rows.extend(said.lines().filter(|l| l.starts_with("| Host ")).map(str::to_string));
        answers += 1;
        match read["structuredContent"]["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_string()),
            None => break,
        }
        assert!(answers < 40, "the cursor ends");
    }
    let mut distinct = rows.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!((rows.len(), distinct.len()), (PAGES * ROWS, PAGES * ROWS), "every row once");
    assert!(rows[0].contains("[Garanties](http://") && rows[0].contains("/proofs/0-0.pdf"), "{}", rows[0]);
    // The bookmark as a resource, by its address.
    let resource = served.ask("resources/read", json!({ "uri": mark.uri() }));
    assert!(resource.to_string().contains("Liste des hébergeurs") && resource.to_string().contains("35 pages"), "{resource}");
    // Found by its words, with the page it is on.
    let found = served.call("search_bookmarks", json!({ "words": "Host 34-11" }));
    assert!(text(&found).contains("page 35") && text(&found).contains(&mark.uri()), "{}", text(&found));
    drop(served);
    let _ = std::fs::remove_dir_all(&root);
}

/// A capture made in a site's sign-in is kept until opened, its bookmark's
/// other capture still given; a code in a page is masked; the store not
/// open: every tool refuses, with the step.
#[test]
fn what_agents_are_not_given() {
    let root = home("kept");
    let door = door(&root);
    let mark = bookmarks::add(door.as_ref(), New { address: Some("https://insurer.example/claims".into()), ..New::default() }).unwrap();
    let page = |words: &str| mhtml::make("https://insurer.example/claims", &format!("<title>Claims</title><main><p>{words}</p></main>"), &[]);
    let mut open = capture::Run::start(door.clone(), &mark.id, capture::How::Page, None, "test").unwrap();
    open.page(&page("Public text. Your security code is: 482 913."), "https://insurer.example/claims").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut signed = capture::Run::start(door.clone(), &mark.id, capture::How::Page, Some("insurer".into()), "test").unwrap();
    signed.page(&page("Private account page."), "https://insurer.example/claims").unwrap();
    let signed_id = signed.record().id.clone();
    let open_id = open.record().id.clone();
    drop((open, signed, door));

    let mut served = Served::start(&root, true);
    let about = served.call("read_bookmark", json!({ "bookmark": mark.id }));
    assert!(text(&about).contains(&open_id) && !text(&about).contains(&signed_id) && text(&about).contains("One capture is kept from agents"), "{}", text(&about));
    let refused = served.call("read_bookmark", json!({ "bookmark": mark.id, "capture": signed_id }));
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(!text(&refused).contains("Private"), "{}", text(&refused));
    let given = served.call("read_bookmark", json!({ "bookmark": mark.id, "capture": open_id }));
    assert!(text(&given).contains("Public text") && !text(&given).contains("482 913"), "masked: {}", text(&given));
    let searched = served.call("search_bookmarks", json!({ "words": "private account" }));
    assert!(!text(&searched).contains("Private"), "{}", text(&searched));
    drop(served);

    // Without the key: a plain refusal from every tool, nothing else.
    let mut locked = Served::start(&root, false);
    for (tool, arguments) in [("bookmarks", json!({})), ("read_bookmark", json!({ "bookmark": mark.id })), ("search_bookmarks", json!({ "words": "public" }))] {
        let answer = locked.call(tool, arguments);
        assert_eq!(answer["isError"], true, "{tool}: {answer}");
        assert!(text(&answer).contains("keyring") && !text(&answer).contains("Public"), "{tool}: {}", text(&answer));
    }
    drop(locked);
    let _ = std::fs::remove_dir_all(&root);
}

/// `sioul bookmarks` gives the same answers, and writes the tree in clear only when asked.
#[test]
fn the_command_line_reads_and_exports() {
    let root = home("cli");
    let door = door(&root);
    let mark = bookmarks::add(door.as_ref(), New { title: "Norme".into(), file: Some(("Norme v2.pdf".into(), b"%PDF-1.7".to_vec(), "Chapter one of the norm.".into())), folder: "Santé".into(), ..New::default() }).unwrap();
    drop(door);
    let sioul = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
        command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", "en"]).args(args);
        for (variable, folder) in FOLDERS {
            command.env(variable, root.join(folder));
        }
        command.env("SIOUL_TEST_STORE_KEY", "1").env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display())).env_remove("XDG_RUNTIME_DIR");
        command.output().unwrap()
    };
    let shown = sioul(&["bookmarks", "show", &mark.id]);
    let said = String::from_utf8_lossy(&shown.stdout).to_string();
    assert!(shown.status.success() && said.contains("Norme v2.pdf") && said.contains("Chapter one of the norm."), "{said}{}", String::from_utf8_lossy(&shown.stderr));
    let to = root.join("exported");
    let exported = sioul(&["bookmarks", "export", to.to_str().unwrap()]);
    assert!(exported.status.success(), "{}", String::from_utf8_lossy(&exported.stderr));
    assert_eq!(std::fs::read(to.join("Santé/Norme/Norme v2.pdf")).unwrap(), b"%PDF-1.7");
    // A browser's file, once then again: the second time adds nothing.
    let file = root.join("bookmarks.html");
    std::fs::write(&file, "<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><H3>Reading</H3><DL><p><DT><A HREF=\"https://a.example/\">An article</A></DL><p></DL>").unwrap();
    for line in ["One bookmark added.", "One was here already"] {
        let imported = sioul(&["bookmarks", "import", file.to_str().unwrap()]);
        let said = String::from_utf8_lossy(&imported.stdout).to_string();
        assert!(imported.status.success() && said.contains(line), "{said}{}", String::from_utf8_lossy(&imported.stderr));
    }
    let listed = sioul(&["bookmarks", "list", "--folder", "Reading"]);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("An article"));
    let _ = std::fs::remove_dir_all(&root);
}

/// Every field of a bookmark and of a capture (the standing rule of 12
/// December 2026, step 8 of its plan), end to end through the real program:
/// read whole through `read_bookmark`'s `fields`, every field their tables
/// give agents and no other; a bookmark's title, folder, categories, note
/// and ties written through `update_bookmark`, a capture kept through
/// `update_capture`, a bookmark of a web page added through `add_bookmark`,
/// each read back, the whole record given back changing nothing, what is
/// read only refused; then each change said put back as the window's Undo
/// does it, through the store's door, the newest first.
#[test]
fn every_field_of_a_bookmark_and_a_capture_is_read_and_written_through_mcp() {
    let root = home("fields");
    let store = door(&root);
    let mark = bookmarks::add(store.as_ref(), New { title: "Hosts".into(), address: Some("https://hosts.example/list".into()), folder: "Health".into(), categories: vec!["HDS".into()], note: "The list.".into(), ..New::default() }).unwrap();
    let page = mhtml::make("https://hosts.example/list", "<title>Hosts</title><main><p>Public list.</p></main>", &[]);
    let mut run = capture::Run::start(store.clone(), &mark.id, capture::How::Page, None, "test").unwrap();
    run.page(&page, "https://hosts.example/list").unwrap();
    let capture_id = run.record().id.clone();
    drop((run, store));

    let whole = |fields: &Value, kind: &str| {
        let fields = fields.as_object().unwrap_or_else(|| panic!("{kind}: no fields"));
        for name in sioul_core::fields::readable(kind) {
            assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {fields:?}");
        }
        for name in fields.keys() {
            assert!(sioul_core::fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
        }
    };
    let mut served = Served::start(&root, true);
    let read = |served: &mut Served| -> Value {
        let about = served.call("read_bookmark", json!({ "bookmark": mark.uri(), "groups": ["all"] }));
        assert_eq!(about["isError"], false, "{about}");
        about["structuredContent"].clone()
    };
    let first = read(&mut served);
    whole(&first["fields"], "bookmark");
    let captured = first["captures"].as_array().unwrap().iter().find(|c| c["id"] == capture_id.as_str()).cloned().unwrap_or_else(|| panic!("{first}"));
    whole(&captured["fields"], "capture");
    assert_eq!((first["fields"]["title"].as_str(), captured["fields"]["keep"].as_bool()), (Some("Hosts"), Some(false)), "{first}");
    // Every field the bookmark's table writes, changed at once.
    let changed = json!({ "title": "Hosts, again", "folder": "Health/Hosts", "categories": ["HDS", "Lists"], "note": "The list, again.", "links": ["https://hosts.example/about"] });
    for name in sioul_core::fields::writable("bookmark") {
        assert!(changed.get(&name).is_some(), "the guard's change leaves out {name}");
    }
    let answer = served.call("update_bookmark", json!({ "bookmark": mark.uri(), "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let second = read(&mut served);
    for (key, value) in changed.as_object().unwrap() {
        assert_eq!(&second["fields"][key.as_str()], value, "{key} reads back otherwise");
    }
    let same = served.call("update_bookmark", json!({ "bookmark": mark.uri(), "fields": second["fields"] }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    for name in sioul_core::fields::writable("capture") {
        assert_eq!(name, "keep", "the guard writes keep alone");
    }
    let kept = served.call("update_capture", json!({ "bookmark": mark.uri(), "capture": capture_id, "fields": { "keep": true } }));
    assert_eq!(kept["isError"], false, "{kept}");
    let third = read(&mut served);
    assert_eq!(third["captures"].as_array().unwrap().iter().find(|c| c["id"] == capture_id.as_str()).map(|c| c["fields"]["keep"].clone()), Some(json!(true)), "{third}");
    let added = served.call("add_bookmark", json!({ "address": "https://hosts.example/new", "title": "New hosts", "fields": { "folder": "Health" } }));
    assert_eq!(added["isError"], false, "{added}");
    let new_uri = added["structuredContent"]["uri"].as_str().unwrap().to_string();
    assert_eq!(added["structuredContent"]["fields"]["folder"].as_str(), Some("Health"), "{added}");
    for (tool, arguments, said) in [
        ("update_bookmark", json!({ "bookmark": mark.uri(), "fields": { "address": "https://elsewhere.example" } }), "is read only"),
        ("update_bookmark", json!({ "bookmark": mark.uri(), "fields": { "title": "" } }), "is needed"),
        ("update_capture", json!({ "bookmark": mark.uri(), "capture": capture_id, "fields": { "agents": "closed" } }), "is read only"),
        ("add_bookmark", json!({ "address": "file:///etc/hosts" }), "web page"),
    ] {
        let refused = served.call(tool, arguments.clone());
        assert_eq!(refused["isError"], true, "{arguments}: {refused}");
        assert!(text(&refused).contains(said), "{arguments}: {}", text(&refused));
    }
    drop(served);

    // Each change said, put back as the window's Undo does it, through the store's door, the newest first.
    // The journal of what agents changed is a file of the profile: in a sealed home it lives in the store,
    // never in clear on the disk (`agentwrites::note` writes through `files`), so it is read there.
    assert!(!root.join("state/sioul/mcp/said.jsonl").exists(), "the journal is never in clear beside the store");
    let opened = Store::open(&profile(&root), &RootKey::test(), Options::default()).unwrap();
    let journal = opened.read_text(&sioul_core::sealed::LogicalPath::new("state/mcp/said.jsonl").unwrap()).unwrap().map(|(text, _)| text).expect("the journal, in the store");
    drop(opened);
    let said: Vec<sioul_core::agentwrites::Said> = journal.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
    assert_eq!(said.len(), 3, "{journal}");
    assert!(said.iter().all(|s| s.files.iter().all(|f| bookmarks::store_path(&f.path).is_some())), "named in the store: {journal}");
    let door = self::door(&root);
    bookmarks::install(door.clone());
    let undone: Vec<bool> = said.iter().rev().map(sioul_core::agentwrites::Said::put_back).collect();
    bookmarks::uninstall();
    assert_eq!(undone, [true, true, true]);
    let back = bookmarks::get(door.as_ref(), &mark.id).unwrap();
    assert_eq!((back.title.as_str(), back.folder.as_str(), back.note.as_str(), back.links.len()), ("Hosts", "Health", "The list.", 0), "{back:?}");
    assert!(!capture::find(door.as_ref(), &mark.id, &capture_id).unwrap().record.keep, "let go again");
    let new_id = bookmarks::id_of(&new_uri).unwrap();
    assert!(bookmarks::get(door.as_ref(), &new_id).is_err(), "the bookmark added is gone");
    drop(door);
    let _ = std::fs::remove_dir_all(&root);
}
