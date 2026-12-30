// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every network client of Sioul's programs is made in a door, or named in
//! `tests/network-doors.txt` with why (inventory of 28 December 2026, the
//! connection log's first step): sioul-sync's `http` (every HTTP agent),
//! `stalls` (ureq's transport under the door's configuration), `imap`'s
//! `connect`, `send`'s `smtp_builder` and the sign-ins' loopback; then, until
//! each moves into a door, the other ways out (the resolvers and the names
//! looked up before a connection, discovery's certificate check, ClamAV's
//! `freshclam`, the map's tiles, the extensions' sign-in window), and what
//! the connection log leaves out by the owner's word (the Sites, where Sioul
//! acts as a browser). A new client fails the scan until it goes through a
//! door or is named there; the list only shrinks: `MOST` counts its names.

use crate::source_scan::lines_of;
use std::path::Path;

/// What makes a network client in Rust: a ureq agent or its configuration
/// outside the door, a socket, a TLS connection, a mail client, a resolver,
/// a name looked up, a program that reaches the network.
const RUST: &[&str] = &[
    "Agent::config_builder(",
    "Agent::new_with_config(",
    "Agent::new_with_defaults(",
    "Agent::with_parts(",
    "ureq::config::Config::builder(",
    "ureq::config::Config::default(",
    "ureq::agent(",
    "ureq::get(",
    "ureq::post(",
    "ureq::put(",
    "ureq::delete(",
    "ureq::head(",
    "ureq::patch(",
    "ureq::options(",
    "ureq::trace(",
    "ureq::run(",
    "TcpStream::connect",
    "TcpListener::bind",
    "UdpSocket::bind",
    "TlsConnector::from(",
    "ClientConnection::new(",
    "SmtpClientBuilder::new(",
    "MessageAuthenticator::new",
    "TokioResolver",
    "AsyncResolver",
    "Resolver::builder",
    "lookup_host(",
    "to_socket_addrs(",
    "\"freshclam\"",
    "\"curl\"",
    "\"wget\"",
    "\"git\"",
];
/// In QML: a web view or its profile, the engine's own requests, the map's tiles, a remote source.
const QML: &[&str] = &["WebEngineView {", "WebView {", "WebEngineProfilePrototype {", "WebEngineProfile {", "XMLHttpRequest", "WebSocket {", "name: \"osm\"", "source: \"http", "url: \"http"];
/// In C++: Qt's network, its sockets, its name lookups, a web profile.
const CPP: &[&str] = &["QNetworkAccessManager", "QNetworkRequest", "QTcpSocket", "QSslSocket", "QUdpSocket", "QWebSocket", "QDnsLookup", "QHostInfo", "QWebEngineProfile", "QQmlNetworkAccessManagerFactory"];
/// In Java (Android): a connection, a socket, a download, a web view, a name looked up.
const JAVA: &[&str] = &["HttpURLConnection", "HttpsURLConnection", "openConnection(", "openStream(", "new Socket(", "SSLSocket", "okhttp3", "DownloadManager", "new WebView(", "InetAddress.getBy", "DnsResolver"];

/// How many names `tests/network-doors.txt` holds: a name taken out lowers
/// it in the same commit, a new one raises it, so that a review sees each.
const MOST: usize = 31;

/// A name of the list: its file under the repository, its function (`-`
/// outside Rust), how many of its lines, the words they hold; its line.
struct Name<'a> {
    file: &'a str,
    function: &'a str,
    count: usize,
    words: &'a str,
    at: usize,
}

/// The names of a list as `tests/network-doors.txt` writes them, `#` lines saying why.
fn names(list: &str) -> Vec<Name<'_>> {
    list.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|(i, l)| match l.split('\t').collect::<Vec<_>>().as_slice() {
            [file, function, count, words] => Name { file: *file, function: *function, count: count.parse().unwrap_or_else(|_| panic!("network-doors.txt:{}: {count}", i + 1)), words: *words, at: i + 1 },
            _ => panic!("network-doors.txt:{}: file, function, lines, words, by tabs: {l}", i + 1),
        })
        .collect()
}

/// What makes a network client in a source of that language.
fn patterns_of(file: &str) -> &'static [&'static str] {
    if file.ends_with(".rs") {
        RUST
    } else if file.ends_with(".qml") || file.ends_with(".js") {
        QML
    } else if file.ends_with(".cpp") || file.ends_with(".h") {
        CPP
    } else if file.ends_with(".java") {
        JAVA
    } else {
        &[]
    }
}

/// The lines of a source that make a network client, with their function:
/// in Rust outside its tests (`lines_of`), elsewhere outside comments.
fn clients(file: &str, text: &str, patterns: &[&str]) -> Vec<(String, String)> {
    if file.ends_with(".rs") {
        lines_of(text).into_iter().filter(|(_, _, line)| patterns.iter().any(|p| line.contains(p))).map(|(_, function, line)| (function, line)).collect()
    } else {
        text.lines()
            .map(str::trim_start)
            .filter(|line| !(line.starts_with("//") || line.starts_with("/*") || line.starts_with('*')))
            .filter(|line| patterns.iter().any(|p| line.contains(p)))
            .map(|line| ("-".to_string(), line.to_string()))
            .collect()
    }
}

/// The sources of Sioul's programs, tests aside, as (file under the
/// repository, text): Rust under a crate's `src`, QML and its scripts, C++
/// (the window's and Android's start) and Java (Android's).
fn programs(root: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut stack = vec![(root.join("crates"), true), (root.join("android").join("package").join("src"), true), (root.join("android"), false)];
    while let Some((dir, deeper)) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if deeper && name != "target" && name != "tests" && !name.starts_with('.') {
                    stack.push((path, true));
                }
                continue;
            }
            let file = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let rust = name.ends_with(".rs") && file.split('/').any(|part| part == "src");
            let other = [".qml", ".js", ".cpp", ".h", ".java"].iter().any(|end| name.ends_with(end));
            if (rust || other) && !name.contains("tests") && !name.contains("bench") {
                found.push((file, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    found.sort();
    found
}

/// Every network client of `sources`: each line counted for the names that
/// cover it, or written as the row that would name it (file, function, how
/// many lines, the words); the rows astray, and how many lines each name covers.
fn scan(sources: &[(String, String)], named: &[Name]) -> (Vec<String>, Vec<usize>) {
    let mut covered = vec![0usize; named.len()];
    let mut astray: Vec<(String, String, &'static str, usize)> = Vec::new();
    for (file, text) in sources {
        let patterns = patterns_of(file);
        for (function, line) in clients(file, text, patterns) {
            let mut found = false;
            for (k, name) in named.iter().enumerate() {
                if name.file == file && name.function == function && line.contains(name.words) {
                    covered[k] += 1;
                    found = true;
                }
            }
            if !found {
                let pattern = patterns.iter().find(|p| line.contains(**p)).copied().unwrap_or_default();
                match astray.iter().position(|row| row.0 == *file && row.1 == function && row.2 == pattern) {
                    Some(at) => astray[at].3 += 1,
                    None => astray.push((file.clone(), function, pattern, 1)),
                }
            }
        }
    }
    (astray.into_iter().map(|(file, function, pattern, count)| format!("{file}\t{function}\t{count}\t{pattern}")).collect(), covered)
}

/// Over the programs' sources (Rust, QML, C++, Java), tests aside: every
/// network client is made in a door or named in `tests/network-doors.txt`
/// with why, each name covering the lines it says; the list holds `MOST`
/// names. The HTTP door itself sets the system's check of certificates and
/// its middleware on every builder it gives, and makes its agent from one.
#[test]
fn no_network_client_outside_the_doors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let named = names(include_str!("../tests/network-doors.txt"));
    assert_eq!(named.len(), MOST, "tests/network-doors.txt holds {} names: MOST says {MOST}. A name taken out lowers MOST in the same commit, a new one raises it", named.len());
    let (astray, covered) = scan(&programs(&root), &named);
    assert!(astray.is_empty(), "a network client outside the doors: through a door (sioul-sync's http::agent, imap::open, send::smtp_builder), or named in tests/network-doors.txt with why, MOST raised:\n{}", astray.join("\n"));
    let wrong: Vec<String> = named.iter().zip(&covered).filter(|(name, found)| name.count != **found).map(|(name, found)| format!("network-doors.txt:{}: {} {} {}: {} named, {found} found", name.at, name.file, name.function, name.words, name.count)).collect();
    assert!(wrong.is_empty(), "each name covers the lines it says, no more, no fewer:\n{}", wrong.join("\n"));
    let http = std::fs::read_to_string(root.join("crates/sioul-sync/src/http.rs")).unwrap();
    let body = |head: &str| http.split(head).nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap_or_default().to_string();
    let builder = body("pub fn config_builder(");
    assert!(builder.contains(".tls_config(crate::tls::ureq_config())") && builder.contains(".middleware(Door { said })"), "every builder the door gives checks certificates the system's way and carries its middleware:\n{builder}");
    assert!(body("pub fn agent(").contains("config_builder(said, policy)"), "the door's agent is made from its own builder");
}

/// The scan itself, on made-up sources: an agent made outside the door
/// fails it, with the row that would name it; a client in a test, or in a
/// comment, does not; a name covers the lines it says, and one that covers
/// nothing counts none.
#[test]
fn a_client_outside_the_doors_fails_the_scan() {
    let list = "# Why.\ncrates/sioul-sync/src/made.rs\tdoor\t1\tureq::config::Config::builder(\n";
    let named = names(list);
    let rust = "fn door() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {\n    ureq::config::Config::builder()\n}\n\n\
                fn around() -> ureq::Agent {\n    // ureq::Agent::config_builder() in a comment\n    ureq::Agent::config_builder().build().into()\n}\n\n\
                #[cfg(test)]\nmod tests {\n    fn stand_in() -> ureq::Agent {\n        ureq::Agent::config_builder().build().into()\n    }\n}\n";
    let (astray, covered) = scan(&[("crates/sioul-sync/src/made.rs".to_string(), rust.to_string())], &named);
    assert_eq!(astray, ["crates/sioul-sync/src/made.rs\taround\t1\tAgent::config_builder("]);
    assert_eq!(covered, [1]);
    let (astray, covered) = scan(&[], &named);
    assert!(astray.is_empty());
    assert_eq!(covered, [0], "a name found nowhere covers no line, which the guard says");
    let qml = "Item {\n    // WebEngineView { in a comment\n    WebEngineView {\n        url: \"https://example.org/\"\n    }\n}\n";
    let java = "/**\n * HttpURLConnection, in a comment\n */\nURLConnection c = new URL(a).openConnection();\n";
    let (astray, _) = scan(&[("crates/sioul-app/qml/Made.qml".to_string(), qml.to_string()), ("android/package/src/Made.java".to_string(), java.to_string())], &[]);
    assert_eq!(astray, ["crates/sioul-app/qml/Made.qml\t-\t1\tWebEngineView {", "crates/sioul-app/qml/Made.qml\t-\t1\turl: \"http", "android/package/src/Made.java\t-\t1\topenConnection("]);
}
