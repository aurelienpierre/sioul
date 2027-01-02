// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The engine on small modules written for each case (WebAssembly's text
//! form), and on stand-in services: what an extension is given, each limit,
//! each calm end, the log's hiding. No network, no keyring, no window.

use super::engine::{self, Limits, Services, Stop, WebAnswer, WebRequest};
use super::*;
use sioul_core::extensions::manifest::{CredField, Grants};
use std::collections::BTreeSet;

/// Stand-in services: the web answers 200 with what was asked, the secret
/// in memory, the sign-in page returns what the test says; removed once
/// `removed_after` asks were looked at, when it says so.
#[derive(Default)]
struct Stand {
    asked: Vec<WebRequest>,
    secret: Option<String>,
    /// The signing key's own entry (`signing`), its PKCS#8 bytes.
    key: Option<Vec<u8>>,
    returned: Option<String>,
    pages: Vec<String>,
    removed_after: Option<usize>,
    looked: usize,
    /// The keyring and the network refuse, with these words of their own.
    keyring_fails: Option<String>,
    network_fails: Option<String>,
    failure: Option<String>,
    /// The body every request answers, in place of "you asked …".
    body: Option<Vec<u8>>,
    /// How long each request takes to reach the service, and when each did.
    slow: Duration,
    reached: Vec<std::time::Instant>,
}

impl Services for Stand {
    fn web(&mut self, request: &WebRequest, _: Duration, _: usize) -> Result<WebAnswer, &'static str> {
        std::thread::sleep(self.slow);
        self.reached.push(std::time::Instant::now());
        if let Some(words) = &self.network_fails {
            self.failure = Some(words.clone());
            return Err("network");
        }
        self.asked.push(request.clone());
        Ok(WebAnswer { status: 200, headers: vec![("Content-Type".into(), "text/plain".into())], body: self.body.clone().unwrap_or_else(|| format!("you asked {}", request.url).into_bytes()) })
    }
    fn secret(&mut self) -> Result<Option<String>, &'static str> {
        if let Some(words) = &self.keyring_fails {
            self.failure = Some(words.clone());
            return Err("keyring");
        }
        Ok(self.secret.clone())
    }
    fn keep_secret(&mut self, secret: &str) -> Result<(), &'static str> {
        if let Some(words) = &self.keyring_fails {
            self.failure = Some(words.clone());
            return Err("keyring");
        }
        self.secret = Some(secret.to_string());
        Ok(())
    }
    fn last_failure(&mut self) -> Option<String> {
        self.failure.take()
    }
    fn forget_secret(&mut self) -> Result<(), &'static str> {
        self.secret = None;
        Ok(())
    }
    fn key(&mut self) -> Result<Option<Vec<u8>>, &'static str> {
        Ok(self.key.clone())
    }
    fn keep_key(&mut self, der: &[u8]) -> Result<(), &'static str> {
        self.key = Some(der.to_vec());
        Ok(())
    }
    fn forget_key(&mut self) -> Result<(), &'static str> {
        self.key = None;
        Ok(())
    }
    fn sign_in(&mut self, open: &str, _: &str, host: &str, _: Duration) -> Result<Option<String>, &'static str> {
        self.pages.push(format!("{host} {open}"));
        Ok(self.returned.clone())
    }
    fn now(&self) -> i64 {
        1_794_996_000
    }
    fn removed(&mut self) -> bool {
        self.looked += 1;
        self.removed_after.is_some_and(|after| self.looked > after)
    }
}

fn grants(hosts: &[&str], sign_in: Option<&str>) -> Grants {
    Grants { hosts: hosts.iter().map(|h| h.to_string()).collect::<BTreeSet<_>>(), methods: manifest::every_method(), sign_in: sign_in.map(str::to_string), credentials: Vec::new(), acts: BTreeSet::new() }
}

/// A WebAssembly text's string of bytes.
fn data(text: &str) -> String {
    text.bytes().map(|b| format!("\\{b:02x}")).collect()
}

/// A module of the interface: its imports (by name, each `(param i32 i32) (result i32)` but `answer` and `reply`),
/// its asks written at 1024 one after another, and `body`, the code of `sioul_call`.
/// `$at_N` and `$len_N` stand for the Nth ask's place and length.
fn module(imports: &[&str], asks: &[&str], body: &str) -> Vec<u8> {
    let mut text = String::from("(module\n");
    for name in imports {
        let kind = match *name {
            "answer" => "(param i32)",
            "reply" => "(param i32 i32)",
            _ => "(param i32 i32) (result i32)",
        };
        let (module, field) = name.split_once('.').unwrap_or(("sioul", name));
        text.push_str(&format!("  (import \"{module}\" \"{field}\" (func ${} {kind}))\n", field.replace('.', "_")));
    }
    text.push_str("  (memory (export \"memory\") 8)\n");
    let mut body = body.to_string();
    let mut at = 1024;
    for (i, ask) in asks.iter().enumerate() {
        text.push_str(&format!("  (data (i32.const {at}) \"{}\")\n", data(ask)));
        body = body.replace(&format!("$at_{i}"), &at.to_string()).replace(&format!("$len_{i}"), &ask.len().to_string());
        at += ask.len() + 16;
    }
    text.push_str("  (func (export \"sioul_interface\") (result i32) i32.const 1)\n");
    text.push_str("  (func (export \"sioul_alloc\") (param i32) (result i32) i32.const 32768)\n");
    text.push_str(&format!("  (func (export \"sioul_call\") (param i32 i32) (result i32) (local $n i32)\n{body}\n  )\n)\n"));
    wat::parse_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The answer to ask 0 given back as the reply.
const ECHO: &str = "(local.set $n (call $ASK (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (call $reply (i32.const 49152) (local.get $n))
    i32.const 0";

fn echo(import: &str) -> String {
    ECHO.replace("$ASK", &format!("${import}"))
}

fn small() -> Limits {
    Limits { memory: 2 << 20, steps: 200_000_000, slice: 10_000_000, ..Limits::default() }
}

fn run_it(file: &[u8], grants: &Grants, services: Stand, may_sign_in: bool) -> (engine::Outcome, Stand) {
    engine::call(file, grants, &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), services, &small(), may_sign_in)
}

#[test]
fn a_module_replies_through_its_memory() {
    let file = module(&["now", "answer", "reply"], &["{}"], &echo("now"));
    let (outcome, _) = run_it(&file, &grants(&[], None), Stand::default(), false);
    let reply: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!(reply, serde_json::json!({ "now": "2026-11-18T10:00:00Z", "unix": 1_794_996_000 }));
}

/// E1: randomness for every extension (a sign-in's `state`, PKCE), never the
/// same twice, 1 to 64 bytes.
#[test]
fn an_extension_is_given_randomness() {
    let asks = [r#"{"bytes":32}"#, r#"{}"#, r#"{"bytes":65}"#];
    let body = "(local.set $n (call $random (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (drop (call $random (i32.const $at_1) (i32.const $len_1)))
    (call $answer (i32.const 50176))
    (drop (call $random (i32.const $at_2) (i32.const $len_2)))
    (call $answer (i32.const 51200))
    (call $reply (i32.const 49152) (i32.const 3072))
    i32.const 0";
    let file = module(&["random", "answer", "reply"], &asks, body);
    let (outcome, _) = run_it(&file, &grants(&[], None), Stand::default(), false);
    let reply = outcome.reply.unwrap();
    let answers: Vec<serde_json::Value> = reply.split('\0').filter(|a| !a.is_empty()).map(|a| serde_json::from_str(a).unwrap()).collect();
    let (first, second) = (answers[0]["random"].as_str().unwrap(), answers[1]["random"].as_str().unwrap());
    assert_eq!((first.len(), second.len()), (43, 43), "32 bytes each, in URL-safe base64");
    assert_ne!(first, second);
    assert!(first.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    assert_eq!(answers[2], serde_json::json!({ "refused": "form" }));
}

#[test]
fn only_sioul_s_interface_loads_and_the_grants_gate_the_calls() {
    // Every module imports the interface's functions whatever it calls; what it
    // may DO with each is its grants, refused at call time, not gated at load.
    // A web request with no host granted: the module loads, the ask is refused.
    let file = module(&["web", "answer", "reply"], &[r#"{"method":"GET","url":"https://api.example.org/"}"#], &echo("web"));
    let (outcome, stand) = run_it(&file, &grants(&[], None), Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"host"}"#);
    assert!(stand.asked.is_empty());
    // `secret` without a sign-in or credentials in the manifest: loads, refused not-now.
    let file = module(&["secret", "answer", "reply"], &[r#"{"get":true}"#], &echo("secret"));
    let (outcome, stand) = run_it(&file, &grants(&["api.example.org"], None), Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"not-now"}"#);
    assert_eq!(stand.secret, None);
    // But an import outside Sioul's interface is still refused at load.
    // Another module (no WASI, no undefined host call).
    let file = module(&["env.clock", "answer", "reply"], &[], "i32.const 0");
    assert_eq!(run_it(&file, &grants(&["api.example.org"], None), Stand::default(), false).0.reply, Err(Stop::AsksMore("env.clock".into())));
    // A `sioul` name that is not one of the nine.
    let file = module(&["sioul.clock", "answer", "reply"], &[], "i32.const 0");
    assert_eq!(run_it(&file, &grants(&["api.example.org"], None), Stand::default(), false).0.reply, Err(Stop::AsksMore("sioul.clock".into())));
    // A `sioul` import that is not a function (a global of an interface name).
    let non_func = wat::parse_str("(module (import \"sioul\" \"now\" (global i32)) (memory (export \"memory\") 1) (func (export \"sioul_interface\") (result i32) i32.const 1) (func (export \"sioul_alloc\") (param i32) (result i32) i32.const 64) (func (export \"sioul_call\") (param i32 i32) (result i32) i32.const 0))").unwrap();
    assert_eq!(run_it(&non_func, &grants(&["api.example.org"], None), Stand::default(), false).0.reply, Err(Stop::AsksMore("sioul.now".into())));
}

/// The regression the stand-in host never caught: every extension wasm imports
/// all nine interface functions whatever it calls (the shared crate's
/// `&mut dyn Host` vtable pins every method, so LLD cannot strip an unused
/// import). The load must therefore not gate on the grants — a module importing
/// all nine loads and runs under grants that allow only some. The grants gate
/// the calls, at call time.
#[test]
fn a_module_importing_all_nine_loads_whatever_its_grants() {
    const ALL: [&str; 9] = ["now", "log", "hide", "random", "web", "secret", "sign_in", "answer", "reply"];
    let file = module(&ALL, &["{}"], &echo("now"));
    // Credentials grants (no redirect `sign_in`): the real Planity shape. It loads
    // and runs, replying the `now` answer, though it also imports `sign_in` and `web`.
    let credentials = Grants { hosts: ["api.example.org"].iter().map(|h| h.to_string()).collect(), methods: manifest::every_method(), sign_in: None, credentials: vec![CredField::Email, CredField::Password], acts: BTreeSet::new() };
    let (outcome, _) = run_it(&file, &credentials, Stand::default(), false);
    let reply: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!(reply["unix"], 1_794_996_000, "loads and runs under credentials grants: {reply}");
    // Hosts-only grants (no secret, no sign-in): the same module loads and runs.
    let (outcome, _) = run_it(&file, &grants(&["api.example.org"], None), Stand::default(), false);
    assert!(outcome.reply.unwrap().contains("\"unix\""), "loads and runs under hosts-only grants");
    // Under hosts-only grants, `secret` and `sign_in` are refused at call time.
    let secret = module(&ALL, &[r#"{"get":true}"#], &echo("secret"));
    assert_eq!(run_it(&secret, &grants(&["api.example.org"], None), Stand::default(), false).0.reply.unwrap(), r#"{"refused":"not-now"}"#);
    let signs = module(&ALL, &[r#"{"open":"https://api.example.org/","watch":"x://y"}"#], &echo("sign_in"));
    let out = engine::call(&signs, &grants(&["api.example.org"], None), &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &small(), true).0;
    assert_eq!(out.reply.unwrap(), r#"{"refused":"not-now"}"#, "sign_in without a redirect grant: not-now");
}

#[test]
fn a_web_request_reaches_only_the_hosts_named() {
    let named = grants(&["api.example.org"], None);
    let ask = |url: &str| module(&["web", "answer", "reply"], &[&format!(r#"{{"method":"GET","url":"{url}","headers":[["Accept","text/plain"]]}}"#)], &echo("web"));
    let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let (outcome, stand) = run_it(&ask("https://API.example.org/a?b=c"), &named, Stand::default(), false);
    // The age of the data: when its last answer came, never before the call.
    assert!(outcome.answered.is_some_and(|at| at >= before), "{:?}", outcome.answered);
    let reply: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!((reply["status"].as_u64(), reply["headers"][0][0].as_str()), (Some(200), Some("content-type")));
    assert_eq!(stand.asked[0].host, "api.example.org");
    // W3: Sioul's line holds the method, the host, the path, the status and the time, never the query.
    assert!(outcome.log.iter().any(|l| l.contains("sioul: GET api.example.org/a answered 200 in ") && l.ends_with(" ms (39 bytes)")), "{:?}", outcome.log);
    assert!(!outcome.log.iter().any(|l| l.contains("b=c") || l.contains('?')), "{:?}", outcome.log);
    for (url, why) in [
        ("https://evil.example.net/", "host"),
        ("https://sub.api.example.org/", "host"),
        ("http://api.example.org/", "scheme"),
        ("https://api.example.org:8443/", "address"),
        ("https://user@api.example.org/", "address"),
        ("file:///etc/passwd", "scheme"),
    ] {
        let (outcome, stand) = run_it(&ask(url), &named, Stand::default(), false);
        assert_eq!(outcome.answered, None, "nothing answered: {url}");
        assert_eq!(outcome.reply.unwrap(), format!(r#"{{"refused":"{why}"}}"#), "{url}");
        assert!(stand.asked.is_empty(), "{url}");
    }
    // A header Sioul sets, a body over 256 KiB, a method other than GET and POST.
    for ask in [r#"{"method":"GET","url":"https://api.example.org/","headers":[["Host","evil.example.net"]]}"#.to_string(), format!(r#"{{"method":"POST","url":"https://api.example.org/","body":"{}"}}"#, "x".repeat(300_000)), r#"{"method":"DELETE","url":"https://api.example.org/"}"#.to_string()] {
        let file = module(&["web", "answer", "reply"], &[&ask], &echo("web"));
        let (outcome, stand) = run_it(&file, &named, Stand::default(), false);
        assert!(outcome.reply.unwrap().starts_with(r#"{"refused""#));
        assert!(stand.asked.is_empty());
    }
}

/// The grants of a manifest's offer that brings invoices from `api.example.org`, `methods` as given.
fn offered(methods: &str) -> Grants {
    let text = format!(
        "format = 1\nserial = 1\n[[extension]]\nid = \"ledger\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"L\" }}\nabout = {{ en = \"L\" }}\nbrings = [\"invoices\"]\nhosts = [\"api.example.org\"]\n{methods}file = \"l.wasm\"\nsha256 = \"{}\"\n",
        "0".repeat(64)
    );
    manifest::parse(&text).unwrap().offers.remove(0).grants()
}

/// The methods the person accepted are the host's to hold, not the
/// extension's (the review of 15 December 2026, B1): an offer that says
/// `methods = ["GET"]` has a POST refused before anything is sent, its
/// token never leaving, whatever the token could do; its GET goes. One
/// without `methods` sends GET and POST as before. A method named in another
/// case is the same method; an ask's method in lower case is none of the
/// host's; a list that names nothing this Sioul sends, or does not read,
/// gives no method, and nothing is sent.
#[test]
fn a_request_by_a_method_not_accepted_is_refused_before_anything_is_sent() {
    let post = module(&["web", "answer", "reply"], &[r#"{"method":"POST","url":"https://api.example.org/v2/customer_invoices/1/finalize","body":"{}","headers":[["Authorization","Bearer w-r1te-t0ken"]]}"#], &echo("web"));
    let get = module(&["web", "answer", "reply"], &[r#"{"method":"GET","url":"https://api.example.org/v2/customer_invoices","headers":[["Authorization","Bearer w-r1te-t0ken"]]}"#], &echo("web"));
    let reading = offered("methods = [\"GET\"]\n");
    assert_eq!(reading.methods, BTreeSet::from(["GET".to_string()]));
    let (outcome, stand) = run_it(&post, &reading, Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#);
    assert!(stand.asked.is_empty(), "nothing sent");
    assert_eq!(outcome.answered, None);
    assert!(!outcome.log.iter().any(|l| l.contains("w-r1te-t0ken")), "{:?}", outcome.log);
    let (outcome, stand) = run_it(&get, &reading, Stand::default(), false);
    let answer: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!((answer["status"].as_u64(), stand.asked.len()), (Some(200), 1), "reading goes");
    // Named in another case, or beside methods this Sioul does not send: GET alone still.
    for same in ["methods = [\"get\"]\n", "methods = [\"Get\", \"TRACE\", \"PATCH\"]\n"] {
        let given = offered(same);
        assert_eq!(given.methods, reading.methods, "{same}");
        let (outcome, stand) = run_it(&post, &given, Stand::default(), false);
        assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#, "{same}");
        assert!(stand.asked.is_empty(), "{same}");
    }
    // An ask's method in lower case is no method of the host's, even where POST is given.
    let lower = module(&["web", "answer", "reply"], &[r#"{"method":"post","url":"https://api.example.org/v2/customer_invoices/1/finalize"}"#], &echo("web"));
    for given in [&reading, &offered("")] {
        let (outcome, stand) = run_it(&lower, given, Stand::default(), false);
        assert!(outcome.reply.unwrap().starts_with(r#"{"refused""#));
        assert!(stand.asked.is_empty());
    }
    // None named: GET and POST, as before the field.
    let before = offered("");
    assert_eq!(before.methods, manifest::every_method());
    let (_, stand) = run_it(&post, &before, Stand::default(), false);
    assert_eq!(stand.asked.len(), 1, "an offer without methods posts as before");
    // Nothing this Sioul sends, or a list that does not read: no method, nothing sent.
    for none in ["methods = []\n", "methods = [\"PATCH\"]\n", "methods = \"GET\"\n", "methods = [1]\n"] {
        let given = offered(none);
        assert!(given.methods.is_empty(), "{none}");
        for file in [&get, &post] {
            let (outcome, stand) = run_it(file, &given, Stand::default(), false);
            assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#, "{none}");
            assert!(stand.asked.is_empty(), "{none}");
        }
    }
    // Grants made in code without methods (their default): no method either.
    let bare = Grants { hosts: ["api.example.org".to_string()].into(), ..Grants::default() };
    let (outcome, stand) = run_it(&get, &bare, Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#);
    assert!(stand.asked.is_empty());
}

/// An act on the service, the person's own (28 December 2026): PUT and
/// DELETE go only in an act's call, and only for an offer that names them;
/// an offer that offers acts reads alone, GET only, in every other call,
/// whatever its token could do; one that offers none never sends PUT nor
/// DELETE outside an act either. The act's call names the act and the
/// service's id of what it acts on.
#[test]
fn put_and_delete_go_only_in_an_act_s_call() {
    let put = module(&["web", "answer", "reply"], &[r#"{"method":"PUT","url":"https://api.example.org/v2/customer_invoices/1/finalize","headers":[["Authorization","Bearer w-r1te-t0ken"]]}"#], &echo("web"));
    let delete = module(&["web", "answer", "reply"], &[r#"{"method":"DELETE","url":"https://api.example.org/v2/customer_invoices/1"}"#], &echo("web"));
    let post = module(&["web", "answer", "reply"], &[r#"{"method":"POST","url":"https://api.example.org/v2/customers","body":"{}"}"#], &echo("web"));
    let acting = offered("methods = [\"GET\", \"POST\", \"PUT\", \"DELETE\"]\nacts = [\"finalize\", \"delete\"]\n");
    for file in [&put, &delete, &post] {
        // A refresh: reading alone, nothing sent, the token never in the log.
        let (outcome, stand) = run_it(file, &acting.for_call(false), Stand::default(), false);
        assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#);
        assert!(stand.asked.is_empty() && !outcome.log.iter().any(|l| l.contains("w-r1te-t0ken")));
        // The person's act: sent.
        let (outcome, stand) = run_it(file, &acting.for_call(true), Stand::default(), false);
        assert_eq!(stand.asked.len(), 1, "{:?}", outcome.reply);
    }
    // No acts offered: DELETE named still goes in no other call.
    let plain = offered("methods = [\"GET\", \"DELETE\"]\n");
    let (outcome, stand) = run_it(&delete, &plain.for_call(false), Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"method"}"#);
    assert!(stand.asked.is_empty());
    // The act's call as the extension reads it.
    let text: serde_json::Value = serde_json::from_str(&call_text(Call::Act { act: "finalize", invoice: "1001", allowed: true }, true)).unwrap();
    assert_eq!(text, serde_json::json!({ "interface": sioul_core::extensions::INTERFACE, "call": "act", "lang": "fr", "act": "finalize", "invoice": "1001" }), "the person's switch is never sent");
}

/// The person's switch holds every act (review R-MONEY-7, 28 December 2026):
/// with `[extensions.writes]` off for the extension, an act its offer names
/// is refused before its file is read, nothing sent; with it on, an act the
/// offer does not name is still refused. Allowed and offered, the call goes
/// on to the file (none is installed here: it then stops as not read).
#[test]
fn an_act_is_refused_while_the_person_s_switch_is_off() {
    let text = format!(
        "format = 1\nserial = 1\n[[extension]]\nid = \"ledger-acts\"\nversion = \"1\"\ninterface = 1\nname = {{ en = \"L\" }}\nabout = {{ en = \"L\" }}\nbrings = [\"invoices\"]\nhosts = [\"api.example.org\"]\nmethods = [\"GET\", \"POST\", \"PUT\", \"DELETE\"]\nacts = [\"finalize\", \"delete\"]\nfile = \"l.wasm\"\nsha256 = \"{}\"\n",
        "0".repeat(64)
    );
    let offer = manifest::parse(&text).unwrap().offers.remove(0);
    assert_eq!(offer.acts, ["finalize", "delete"]);
    let ran = |act: &str, allowed: bool| run(&offer, Call::Act { act, invoice: "1001", allowed }, false, Real::new(&offer.id, None)).0;
    for act in ["finalize", "delete"] {
        let outcome = ran(act, false);
        assert!(matches!(&outcome.reply, Err(Stop::AsksMore(why)) if why.contains("has not let it make")), "{act}: {:?}", outcome.reply);
        assert_eq!(outcome.log.len(), 1, "one line of Sioul's, nothing of the extension's");
    }
    assert!(matches!(ran("send", true).reply, Err(Stop::AsksMore(why)) if why.contains("does not offer")));
    assert!(matches!(ran("finalize", true).reply, Err(Stop::NotRead(_))), "past both refusals, to the file");
}

#[test]
fn a_sign_in_is_shown_only_on_a_sign_in_call_and_hidden_from_the_log() {
    let given = grants(&["sso.example.org"], Some("example-app://cb"));
    let imports = ["sign_in", "log", "answer", "reply"];
    let asks = [r#"{"open":"https://sso.example.org/authorize?x=1","watch":"example-app://cb"}"#, r#"{"line":"got the code OC-secret-1234 and the rest"}"#];
    let body = "(local.set $n (call $sign_in (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (drop (call $log (i32.const $at_1) (i32.const $len_1)))
    (call $reply (i32.const 49152) (local.get $n))
    i32.const 0";
    let file = module(&imports, &asks, body);
    let stand = Stand { returned: Some("example-app://cb?code=OC-secret-1234&state=s".into()), ..Stand::default() };
    // K4: a fragment's values too, with no query before it.
    {
        let fragment = module(&imports, &[asks[0], r#"{"line":"token AT-fragment-5678 seen"}"#], body);
        let stand = Stand { returned: Some("example-app://cb#access_token=AT-fragment-5678&state=s".into()), ..Stand::default() };
        let (outcome, _) = engine::call(&fragment, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), stand, &small(), true);
        assert!(outcome.log.iter().any(|l| l.contains("token [hidden] seen")), "{:?}", outcome.log);
    }
    // In a refresh: refused, nothing shown.
    let (outcome, stand) = run_it(&file, &given, stand, false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"not-now"}"#);
    assert!(stand.pages.is_empty());
    // In a sign-in: the page shown with its site's name, the return given back, the code hidden from the log.
    let (outcome, stand) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), stand, &small(), true);
    assert_eq!(outcome.reply.unwrap(), r#"{"returned":"example-app://cb?code=OC-secret-1234&state=s"}"#);
    assert_eq!(stand.pages, vec!["sso.example.org https://sso.example.org/authorize?x=1".to_string()]);
    let log = outcome.log.join("\n");
    assert!(log.contains("got the code [hidden]") && !log.contains("OC-secret-1234"), "{log}");
    // D3: an address that begins alike but names another host is no return: the page counts as closed.
    let stand = Stand { returned: Some("example-app://cb.other.example/?code=OC-other".into()), ..Stand::default() };
    let (outcome, _) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), stand, &small(), true);
    assert_eq!(outcome.reply.unwrap(), r#"{"cancelled":true}"#);
    // A page on a host not named, or a return not the one declared: refused.
    for ask in [r#"{"open":"https://evil.example.net/","watch":"example-app://cb"}"#, r#"{"open":"https://sso.example.org/","watch":"other-app://cb"}"#] {
        let file = module(&["sign_in", "answer", "reply"], &[ask], &echo("sign_in"));
        let (outcome, _) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &small(), true);
        assert!(outcome.reply.unwrap().starts_with(r#"{"refused""#), "{ask}");
    }
}

/// A sign-in that returns to an `https` page of another host than the
/// manifest's (a bank's consent, `manifest::https_return`): the page shown,
/// the return given back whole; a return on one of the manifest's own hosts,
/// or without a path, refused before anything is shown.
#[test]
fn a_sign_in_may_return_to_an_https_page_of_another_host() {
    let given = grants(&["auth.example.org"], Some("https://app.example.net/bank-return"));
    let ask = r#"{"open":"https://auth.example.org/start","watch":"https://app.example.net/bank-return"}"#;
    let file = module(&["sign_in", "answer", "reply"], &[ask], &echo("sign_in"));
    let stand = Stand { returned: Some("https://app.example.net/bank-return?code=C-1&state=s".into()), ..Stand::default() };
    let (outcome, stand) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), stand, &small(), true);
    assert_eq!(outcome.reply.unwrap(), r#"{"returned":"https://app.example.net/bank-return?code=C-1&state=s"}"#);
    assert_eq!(stand.pages, vec!["auth.example.org https://auth.example.org/start".to_string()]);
    for (prefix, watch) in [("https://auth.example.org/return", "https://auth.example.org/return"), ("https://app.example.net/bank-return", "https://app.example.net")] {
        let given = grants(&["auth.example.org"], Some(prefix));
        let ask = format!(r#"{{"open":"https://auth.example.org/start","watch":"{watch}"}}"#);
        let file = module(&["sign_in", "answer", "reply"], &[ask.as_str()], &echo("sign_in"));
        let (outcome, stand) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &small(), true);
        assert!(outcome.reply.unwrap().starts_with(r#"{"refused""#), "{watch}");
        assert!(stand.pages.is_empty(), "{watch}");
    }
}

/// Why a refresh runs: Sioul's own rhythm says nothing, as a Sioul before
/// it never did; a mail and the person say so (`Call::Refresh::asked`).
#[test]
fn a_refresh_says_why_it_runs_unless_it_is_sioul_s_rhythm() {
    let text = |asked| call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked }, false);
    assert!(!text(Asked::Timer).contains("asked"), "{}", text(Asked::Timer));
    assert!(text(Asked::Mail).contains(r#""asked":"mail""#), "{}", text(Asked::Mail));
    assert!(text(Asked::Person).contains(r#""asked":"person""#), "{}", text(Asked::Person));
}

/// The person's own application's signing key (`signing`): handed once
/// through `secret`'s `keep_key`, kept apart from the secret as PKCS#8 bytes,
/// never handed back; `sign` gives an RS256 signature that the log never
/// shows, nor the key; with no key kept, none; `forget` forgets it too; an
/// extension that keeps no sign-in may not keep one.
#[test]
fn a_signing_key_is_kept_apart_and_signs_what_it_is_asked() {
    let given = Grants { hosts: ["api.example.org"].iter().map(|h| h.to_string()).collect(), methods: manifest::every_method(), sign_in: None, credentials: vec![CredField::Token], acts: BTreeSet::new() };
    let pem = super::signing::stand_in_pem();
    let keep = serde_json::json!({ "keep_key": pem }).to_string();
    let sign = r#"{"sign":"eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJleGFtcGxlIn0"}"#;
    let body = "(drop (call $secret (i32.const $at_0) (i32.const $len_0)))
    (local.set $n (call $secret (i32.const $at_1) (i32.const $len_1)))
    (call $answer (i32.const 49152))
    (call $reply (i32.const 49152) (local.get $n))
    i32.const 0";
    let file = module(&["secret", "answer", "reply"], &[keep.as_str(), sign], body);
    let (outcome, stand) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &Limits::default(), true);
    let reply: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    let signature = reply["signature"].as_str().unwrap().to_string();
    assert_eq!(signature.len(), 342, "256 bytes in URL-safe base64 without padding");
    let der = stand.key.clone().unwrap();
    assert_eq!(super::signing::sign(&der, b"eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJleGFtcGxlIn0").unwrap(), signature);
    assert!(stand.secret.is_none(), "the key is never the secret");
    let log = outcome.log.join("\n");
    assert!(log.contains("signing key kept") && log.contains("signed with its signing key"), "{log}");
    assert!(!log.contains(&signature) && !log.contains("PRIVATE KEY"), "{log}");
    // With no key kept: no signature, nothing refused.
    let file = module(&["secret", "answer", "reply"], &[sign], &echo("secret"));
    let (outcome, _) = engine::call(&file, &given, &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand::default(), &Limits::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"signature":null}"#);
    // Forgotten with the secret.
    let file = module(&["secret", "answer", "reply"], &[r#"{"forget":true}"#], &echo("secret"));
    let (_, stand) = engine::call(&file, &given, &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand { key: Some(der), ..Stand::default() }, &Limits::default(), false);
    assert!(stand.key.is_none());
    // Not a key: refused, nothing kept.
    let file = module(&["secret", "answer", "reply"], &[r#"{"keep_key":"not a key"}"#], &echo("secret"));
    let (outcome, stand) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &Limits::default(), true);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"form"}"#);
    assert!(stand.key.is_none());
    // An extension that keeps no sign-in keeps no key either.
    let file = module(&["secret", "answer", "reply"], &[keep.as_str()], &echo("secret"));
    let (outcome, stand) = engine::call(&file, &grants(&["api.example.org"], None), &call_text(Call::SignIn { choice: None, credentials: &[] }, false), Stand::default(), &Limits::default(), true);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"not-now"}"#);
    assert!(stand.key.is_none());
}

/// A credentials sign-in: Sioul's form collected the fields and they travel
/// in the call's JSON; the extension reads them, keeps its refresh token with
/// `secret` (never the password), and the values are in the call's hidden set,
/// so no log line carries them. Sioul keeps nothing of them.
#[test]
fn a_credentials_sign_in_carries_the_values_and_hides_them() {
    let given = Grants { hosts: ["api.example.org"].iter().map(|h| h.to_string()).collect(), methods: manifest::every_method(), sign_in: None, credentials: vec![CredField::Email, CredField::Password], acts: BTreeSet::new() };
    // The module logs a line holding the password, keeps a refresh token, and
    // replies the call it was handed (so the test can read what reached it).
    let imports = ["log", "secret", "answer", "reply"];
    let asks = [r#"{"line":"typed hunter2-secret just now"}"#, r#"{"keep":"RT-planity-9999"}"#];
    let body = "(local.set $n (call $log (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (drop (call $secret (i32.const $at_1) (i32.const $len_1)))
    (call $reply (local.get 0) (local.get 1))
    i32.const 0";
    let file = module(&imports, &asks, body);
    let credentials = [(CredField::Email, "alex@example.org".to_string()), (CredField::Password, "hunter2-secret".to_string())];
    let call = call_text(Call::SignIn { choice: None, credentials: &credentials }, false);
    let (outcome, stand) = engine::call(&file, &given, &call, Stand::default(), &small(), true);
    // The values reached the extension in the call's JSON.
    let reached: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!(reached["call"], "sign-in");
    assert_eq!(reached["credentials"]["email"], "alex@example.org");
    assert_eq!(reached["credentials"]["password"], "hunter2-secret");
    // The extension kept its token, never the password.
    assert_eq!(stand.secret.as_deref(), Some("RT-planity-9999"));
    // The password is hidden from every log line, whatever the extension wrote.
    let log = outcome.log.join("\n");
    assert!(log.contains("typed [hidden] just now") && !log.contains("hunter2-secret"), "{log}");
    // A credentials offer keeps its `secret` (above) but cannot sign in by a
    // redirect: the `sign_in` import loads (every module imports it), the call
    // is refused `not-now` at call time.
    let signs = module(&["sign_in", "answer", "reply"], &[r#"{"open":"https://api.example.org/","watch":"x://y"}"#], &echo("sign_in"));
    let out = engine::call(&signs, &given, &call, Stand::default(), &small(), true).0;
    assert_eq!(out.reply.unwrap(), r#"{"refused":"not-now"}"#, "a credentials offer may not sign in by redirect");
}

/// A web address beside the email and the password (a calendar's private
/// feed the person pastes): it reaches the extension under `web-address`, and
/// neither the link nor the key in its query reaches the log, whatever the
/// extension writes.
#[test]
fn a_web_address_reaches_the_extension_and_is_hidden_with_its_key() {
    let given = Grants {
        hosts: ["api.example.org", "calendar.example.org"].iter().map(|h| h.to_string()).collect(),
        methods: manifest::every_method(),
        sign_in: None,
        credentials: vec![CredField::Email, CredField::Password, CredField::WebAddress],
        acts: BTreeSet::new(),
    };
    let link = "https://calendar.example.org/feed?calendarId=cal-4821&businessId=biz-7730&key=k7f3a9e2b1c";
    let asks = [
        r#"{"line":"reading https://calendar.example.org/feed?calendarId=cal-4821&businessId=biz-7730&key=k7f3a9e2b1c now"}"#,
        r#"{"line":"the key k7f3a9e2b1c alone"}"#,
        r#"{"line":"business biz-7730, calendar cal-4821"}"#,
    ];
    let body = "(drop (call $log (i32.const $at_0) (i32.const $len_0)))
    (drop (call $log (i32.const $at_1) (i32.const $len_1)))
    (drop (call $log (i32.const $at_2) (i32.const $len_2)))
    (call $reply (local.get 0) (local.get 1))
    i32.const 0";
    let file = module(&["log", "reply"], &asks, body);
    let credentials = [(CredField::Email, "alex@example.org".to_string()), (CredField::Password, "hunter2-secret".to_string()), (CredField::WebAddress, link.to_string())];
    let call = call_text(Call::SignIn { choice: None, credentials: &credentials }, false);
    let (outcome, _) = engine::call(&file, &given, &call, Stand::default(), &small(), true);
    let reached: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    assert_eq!(reached["credentials"]["web-address"], link, "the link under its kind's key");
    assert_eq!(reached["credentials"]["email"], "alex@example.org");
    let log = outcome.log.join("\n");
    assert!(log.contains("reading [hidden] now"), "the link hidden whole: {log}");
    assert!(log.contains("the key [hidden] alone"), "its key hidden alone: {log}");
    assert!(log.contains("business [hidden], calendar [hidden]"), "each value of its query hidden: {log}");
    for secret in [link, "k7f3a9e2b1c", "biz-7730", "cal-4821", "calendar.example.org/feed"] {
        assert!(!log.contains(secret), "{secret} in {log}");
    }
}

#[test]
fn the_secret_kept_never_reaches_the_log() {
    let given = grants(&["sso.example.org"], Some("example-app://cb"));
    let asks = [r#"{"keep":"{\"refresh\":\"RT-kept-0000\"}"}"#, r#"{"line":"renewed with RT-kept-0000"}"#];
    let body = "(local.set $n (call $secret (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (drop (call $log (i32.const $at_1) (i32.const $len_1)))
    (call $reply (i32.const 49152) (local.get $n))
    i32.const 0";
    let file = module(&["secret", "log", "answer", "reply"], &asks, body);
    let (outcome, stand) = run_it(&file, &given, Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"kept":true}"#);
    assert_eq!(stand.secret.as_deref(), Some(r#"{"refresh":"RT-kept-0000"}"#));
    assert!(outcome.log.iter().any(|l| l.ends_with("renewed with [hidden]")), "{:?}", outcome.log);
    // K3: too long for every system's keyring: refused whole, never cut, and said.
    let long = format!(r#"{{"keep":"{}"}}"#, "k".repeat(2401));
    let file = module(&["secret", "answer", "reply"], &[&long], &echo("secret"));
    let (outcome, stand) = run_it(&file, &given, Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"size"}"#);
    assert_eq!(stand.secret, None);
    assert!(outcome.log.iter().any(|l| l.contains("refused a secret of 2401 bytes")), "{:?}", outcome.log);
}

/// What happens outside the extension's code is in its log, with the time:
/// what the keyring did (its entry read with its size, none kept, kept, or
/// the keyring's own words when it failed: never the value), a request that
/// failed with the network's words; a problem's detail comes back for the
/// card with each value the call hid replaced; a line the extension writes
/// with a query or a token it never hid is scrubbed all the same.
#[test]
fn the_log_says_each_step_outside_the_extension() {
    let given = Grants { hosts: ["api.example.org"].iter().map(|h| h.to_string()).collect(), methods: manifest::every_method(), sign_in: None, credentials: vec![CredField::Email, CredField::Password], acts: BTreeSet::new() };
    let get = module(&["secret", "answer", "reply"], &[r#"{"get":true}"#], &echo("secret"));
    // None kept here.
    let (outcome, _) = run_it(&get, &given, Stand::default(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"secret":null}"#);
    assert!(outcome.log.iter().any(|l| l.ends_with("sioul: keyring: no entry kept for it on this device")), "{:?}", outcome.log);
    // Kept: its size, never its value.
    let (outcome, _) = run_it(&get, &given, Stand { secret: Some(r#"{"r":"RT-kept-0001"}"#.into()), ..Stand::default() }, false);
    assert!(outcome.log.iter().any(|l| l.ends_with("sioul: keyring: its entry read (20 bytes)")) && !outcome.log.join("\n").contains("RT-kept-0001"), "{:?}", outcome.log);
    // The keyring failed: its own words.
    let fails = || Stand { keyring_fails: Some("Platform secure storage failure: Java exception was thrown".into()), ..Stand::default() };
    let (outcome, _) = run_it(&get, &given, fails(), false);
    assert_eq!(outcome.reply.unwrap(), r#"{"refused":"keyring"}"#);
    assert!(outcome.log.iter().any(|l| l.ends_with("sioul: keyring: reading its entry failed: keyring (Platform secure storage failure: Java exception was thrown)")), "{:?}", outcome.log);
    let keep = module(&["secret", "answer", "reply"], &[r#"{"keep":"RT-new-0002"}"#], &echo("secret"));
    let (outcome, stand) = run_it(&keep, &given, Stand::default(), false);
    assert_eq!(stand.secret.as_deref(), Some("RT-new-0002"));
    assert!(outcome.log.iter().any(|l| l.ends_with("sioul: keyring: its entry kept (11 bytes)")), "{:?}", outcome.log);
    let (outcome, _) = run_it(&keep, &given, fails(), false);
    assert!(outcome.log.iter().any(|l| l.contains("sioul: keyring: keeping its entry failed: keyring (")), "{:?}", outcome.log);
    // A request the network refused: its path, its time, the network's words; never its query.
    let web = module(&["web", "answer", "reply"], &[r#"{"method":"POST","url":"https://api.example.org/v1/token?key=k7f3a9e2b1c"}"#], &echo("web"));
    let (outcome, _) = run_it(&web, &given, Stand { network_fails: Some("io: Connection refused".into()), ..Stand::default() }, false);
    let line = outcome.log.iter().find(|l| l.contains("POST api.example.org/v1/token failed after ")).unwrap_or_else(|| panic!("{:?}", outcome.log));
    assert!(line.ends_with(" ms: network (io: Connection refused)") && !line.contains("k7f3a9e2b1c"), "{line}");
    // A problem's detail, its hidden value replaced; a line the extension never hid, scrubbed.
    let asks = [
        r#"{"values":["RT-hidden-0003"]}"#,
        r#"{"line":"GET https://api.example.org/p?token=abc123 with RT-hidden-0003, bearer AT-plain-0004"}"#,
        r#"{"problem":{"kind":"sign-in","detail":"the refresh RT-hidden-0003 answered HTTP 400 with TOKEN_EXPIRED"}}"#,
    ];
    let body = "(drop (call $hide (i32.const $at_0) (i32.const $len_0)))
    (drop (call $log (i32.const $at_1) (i32.const $len_1)))
    (call $reply (i32.const $at_2) (i32.const $len_2))
    i32.const 0";
    let file = module(&["hide", "log", "answer", "reply"], &asks, body);
    let (outcome, _) = run_it(&file, &given, Stand::default(), false);
    assert_eq!(outcome.detail.as_deref(), Some("the refresh [hidden] answered HTTP 400 with TOKEN_EXPIRED"));
    let log = outcome.log.join("\n");
    assert!(log.contains("GET https://api.example.org/p?[hidden] with [hidden], bearer [hidden]"), "{log}");
    for secret in ["abc123", "RT-hidden-0003", "AT-plain-0004"] {
        assert!(!log.contains(secret), "{secret} in {log}");
    }
    // A call that went well has no detail; one that stopped says why, a panic of the extension plainly.
    assert_eq!(run_it(&get, &given, Stand::default(), false).0.detail, None);
    let trapping = module(&["answer", "reply"], &[], "unreachable");
    assert_eq!(run_it(&trapping, &given, Stand::default(), false).0.detail.as_deref(), Some("it ended in an error of its own: it panicked (it reached WebAssembly's `unreachable`)"));
    // Its stack overflowed: said so, in the log too.
    let deep = wat::parse_str("(module (import \"sioul\" \"reply\" (func $reply (param i32 i32))) (memory (export \"memory\") 1) (func $down call $down) (func (export \"sioul_interface\") (result i32) i32.const 1) (func (export \"sioul_alloc\") (param i32) (result i32) i32.const 64) (func (export \"sioul_call\") (param i32 i32) (result i32) call $down i32.const 0))").unwrap();
    let (outcome, _) = run_it(&deep, &given, Stand::default(), false);
    assert_eq!(outcome.reply, Err(Stop::Trapped("its stack overflowed".into())));
    assert!(outcome.log.iter().any(|l| l.ends_with("sioul: stopped: it ended in an error of its own: its stack overflowed")), "{:?}", outcome.log);
    // Sioul's own side panicked: the call ends calmly, said with its message.
    let (outcome, _) = caught("planity", || panic!("a stand-in panic at engine.rs:1"));
    assert_eq!(outcome.reply, Err(Stop::Panicked("a stand-in panic at engine.rs:1".into())));
    assert_eq!(outcome.reply.as_ref().unwrap_err().word(), "stopped-panicked");
    assert!(outcome.log[0].ends_with("sioul: stopped: Sioul's side of the call panicked: a stand-in panic at engine.rs:1"), "{:?}", outcome.log);
}

/// K1: an extension removed while a call runs (a refresh renewing its
/// token): the call ends at its next ask, and the secret is never written
/// back after Remove forgot it.
#[test]
fn a_call_removed_meanwhile_keeps_nothing() {
    let given = grants(&["sso.example.org"], Some("example-app://cb"));
    let asks = [r#"{"keep":"RT-first-0000"}"#, r#"{"keep":"RT-renewed-0000"}"#];
    let body = "(drop (call $secret (i32.const $at_0) (i32.const $len_0)))
    (drop (call $secret (i32.const $at_1) (i32.const $len_1)))
    (call $reply (i32.const 0) (i32.const 2))
    i32.const 0";
    let file = module(&["secret", "answer", "reply"], &asks, body);
    let (outcome, stand) = run_it(&file, &given, Stand { removed_after: Some(1), ..Stand::default() }, false);
    assert_eq!(outcome.reply, Err(Stop::Removed));
    assert_eq!(stand.secret.as_deref(), Some("RT-first-0000"), "the renewed token is never kept");
    assert!(outcome.log.iter().any(|l| l.contains("stopped: it was removed meanwhile")), "{:?}", outcome.log);
    // A module that only computes ends at its next slice.
    let looping = module(&["answer", "reply"], &[], "(loop $forever (br $forever)) i32.const 0");
    let (outcome, _) = run_it(&looping, &grants(&[], None), Stand { removed_after: Some(0), ..Stand::default() }, false);
    assert_eq!(outcome.reply, Err(Stop::Removed));
}

/// Wherever a slice of steps ends, the call goes on: as the memory grows too.
#[test]
fn a_slice_that_ends_as_the_memory_grows_stops_nothing() {
    let growing = module(&["answer", "reply"], &[], "(loop $more (br_if $more (i32.lt_u (memory.grow (i32.const 1)) (i32.const 24)))) (i32.store (i32.const 0) (i32.const 0x7d7b)) (call $reply (i32.const 0) (i32.const 2)) i32.const 0");
    for slice in [1_100, 1_500, 2_500, 10_000_000] {
        let (outcome, _) = engine::call(&growing, &grants(&[], None), "{}", Stand::default(), &Limits { slice, ..small() }, false);
        assert_eq!(outcome.reply.as_deref(), Ok("{}"), "slices of {slice}");
    }
}

/// At the first call of a long function, translated only then, too.
#[test]
fn a_slice_that_ends_at_a_function_s_first_call_stops_nothing() {
    let (mut text, mut calls) = (String::from("(module (import \"sioul\" \"reply\" (func $reply (param i32 i32))) (memory (export \"memory\") 1) (data (i32.const 0) \"{}\") (global $sum (mut i32) (i32.const 0))"), String::new());
    for n in 0..200 {
        text += &format!("(func $f{n} {})", "(global.set $sum (i32.add (global.get $sum) (i32.const 1)))".repeat(50 + n % 7));
        calls += &format!("call $f{n} ");
    }
    text += &format!("(func (export \"sioul_interface\") (result i32) i32.const 1) (func (export \"sioul_alloc\") (param i32) (result i32) i32.const 64) (func (export \"sioul_call\") (param i32 i32) (result i32) {calls} (call $reply (i32.const 0) (i32.const 2)) i32.const 0))");
    let file = wat::parse_str(&text).unwrap();
    for slice in [3_000, 5_000, 20_000] {
        let (outcome, _) = engine::call(&file, &grants(&[], None), "{}", Stand::default(), &Limits { slice, ..small() }, false);
        assert_eq!(outcome.reply.as_deref(), Ok("{}"), "slices of {slice}");
    }
}

#[test]
fn a_module_that_loops_grows_traps_or_says_nonsense_ends_calmly() {
    let none = grants(&[], None);
    let looping = module(&["answer", "reply"], &[], "(loop $forever (br $forever)) i32.const 0");
    let started = std::time::Instant::now();
    assert_eq!(run_it(&looping, &none, Stand::default(), false).0.reply, Err(Stop::TooLong));
    assert!(started.elapsed() < Duration::from_secs(60));
    // Its time, rather than its steps.
    let short = Limits { time: Duration::from_millis(200), steps: u64::MAX, ..small() };
    assert_eq!(engine::call(&looping, &none, "{}", Stand::default(), &short, false).0.reply, Err(Stop::TooLong));
    let growing = module(&["answer", "reply"], &[], "(loop $more (br_if $more (i32.ne (memory.grow (i32.const 16)) (i32.const -1)))) i32.const 0");
    assert_eq!(run_it(&growing, &none, Stand::default(), false).0.reply, Err(Stop::Memory));
    let trapping = module(&["answer", "reply"], &[], "unreachable");
    assert!(matches!(run_it(&trapping, &none, Stand::default(), false).0.reply, Err(Stop::Trapped(_))));
    let silent = module(&["answer", "reply"], &[], "i32.const 0");
    assert!(matches!(run_it(&silent, &none, Stand::default(), false).0.reply, Err(Stop::Nonsense(_))));
    let outside = module(&["now", "answer", "reply"], &["{}"], "(drop (call $now (i32.const 1000000) (i32.const 10))) i32.const 0");
    assert!(matches!(run_it(&outside, &none, Stand::default(), false).0.reply, Err(Stop::Trapped(_))));
    let twice = module(&["answer", "reply"], &[], "(call $reply (i32.const 0) (i32.const 1)) (call $reply (i32.const 0) (i32.const 1)) i32.const 0");
    assert!(matches!(run_it(&twice, &none, Stand::default(), false).0.reply, Err(Stop::Nonsense(_))));
    assert!(matches!(run_it(b"not wasm", &none, Stand::default(), false).0.reply, Err(Stop::NotRead(_))));
    let other = wat::parse_str("(module (memory (export \"memory\") 1) (func (export \"sioul_interface\") (result i32) i32.const 2) (func (export \"sioul_alloc\") (param i32) (result i32) i32.const 64) (func (export \"sioul_call\") (param i32 i32) (result i32) i32.const 0))").unwrap();
    assert_eq!(run_it(&other, &none, Stand::default(), false).0.reply, Err(Stop::Interface(2)));
    // Each end said in the log, in one line of Sioul's.
    let (outcome, _) = run_it(&trapping, &none, Stand::default(), false);
    assert!(outcome.log.iter().any(|l| l.contains("sioul: stopped: it ended in an error of its own")), "{:?}", outcome.log);
}

#[test]
fn a_file_runs_only_with_the_hash_the_manifest_names() {
    let folder = std::env::temp_dir().join(format!("sioul-extensions-store-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = module(&["now", "answer", "reply"], &["{}"], &echo("now"));
    std::fs::write(folder.join("timetable-0.1.0.wasm"), &file).unwrap();
    let manifest_text = format!(
        "format = 1\nserial = 3\n\n[[extension]]\nid = \"timetable\"\nversion = \"0.1.0\"\ninterface = 1\nname = {{ en = \"A timetable\", fr = \"Un emploi du temps\" }}\nabout = {{ en = \"Lessons.\", fr = \"Des cours.\" }}\nbrings = [\"agenda\"]\nhosts = []\nfile = \"timetable-0.1.0.wasm\"\nsha256 = \"{}\"\n",
        sha256_hex(&file)
    );
    let manifest_path = folder.join("manifest.toml");
    std::fs::write(&manifest_path, &manifest_text).unwrap();
    let address = manifest_path.display().to_string();
    // A file on this device: read only once the person trusts that very address.
    assert!(read_manifest(&address, "").unwrap_err().contains("not been told to trust"));
    assert!(read_manifest(&address, "/elsewhere/manifest.toml").is_err());
    // No signature beside it, and none asked: read, from a path or a file:// address alike.
    assert!(!folder.join("manifest.toml.sig").exists());
    assert_eq!(read_manifest(&address, &address).unwrap().serial, 3);
    let file_address = format!("file://{address}");
    let manifest = read_manifest(&file_address, &file_address).unwrap();
    assert_eq!(manifest.serial, 3);
    // A signature left beside an older list changes nothing: it is never read.
    std::fs::write(folder.join("manifest.toml.sig"), b"not a signature at all").unwrap();
    assert_eq!(read_manifest(&address, &address).unwrap(), manifest);
    let offer = manifest.offers[0].clone();
    // Installed and run (the data folder is the tests' own: cargo-apart.sh's XDG folders).
    let kept = install(&address, &offer).unwrap();
    assert_eq!(std::fs::read(&kept).unwrap(), file);
    let (outcome, _) = run(&offer, Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false, Real::new(&offer.id, None));
    assert!(outcome.reply.unwrap().contains("\"unix\""));
    // A file changed after it was checked is not run.
    std::fs::write(&kept, b"(changed)").unwrap();
    assert!(matches!(run(&offer, Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false, Real::new(&offer.id, None)).0.reply, Err(Stop::NotRead(_))));
    // A file whose hash is not the manifest's is not kept.
    let mut wrong = offer.clone();
    wrong.sha256 = "0".repeat(64);
    assert!(install(&address, &wrong).is_err());
    discard_file(&offer);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A stand-in of the web for the list: each address asked is noted, and
/// answers as `served` says (an address it does not hold: a network failure).
fn web_of(served: &[(&str, Answer)]) -> (std::rc::Rc<std::cell::RefCell<Vec<String>>>, impl FnMut(&str) -> Result<Answer, String> + use<>) {
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let served: Vec<(String, Answer)> = served.iter().map(|(a, b)| (a.to_string(), b.clone())).collect();
    let noted = asked.clone();
    (asked, move |address: &str| {
        noted.borrow_mut().push(address.to_string());
        served.iter().find(|(a, _)| a == address).map(|(_, b)| b.clone()).ok_or_else(|| format!("{address}: unreachable"))
    })
}

/// The list as the repository serves it: no signature, a serial.
fn unsigned_list(serial: u64) -> Vec<u8> {
    format!("format = 1\nserial = {serial}\n").into_bytes()
}

/// The list is trusted by its origin: unsigned from the repository's address
/// (or a GitHub host it sends Sioul on to), taken; from another host, or
/// after an answer that sends Sioul elsewhere, refused before anything is
/// asked there; an older serial refused once read; the signature never
/// fetched, so its absence never blocks.
#[test]
fn the_list_is_taken_from_its_origin_alone() {
    use sioul_core::config::EXTENSIONS_MANIFEST;
    // Unsigned, from the repository: taken, and nothing but the list asked (no `.sig`).
    let (asked, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::Body(unsigned_list(5)))]);
    assert_eq!(read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap().serial, 5);
    assert_eq!(*asked.borrow(), vec![EXTENSIONS_MANIFEST.to_string()], "the signature is never fetched");
    // Sent on within GitHub (a repository renamed): followed, and taken.
    let moved = "https://raw.githubusercontent.com/someone/sioul-extensions/main/manifest.toml";
    let page = "https://github.com/someone/sioul-extensions/raw/main/manifest.toml";
    let (asked, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::SendsTo(page.into())), (page, Answer::SendsTo(moved.into())), (moved, Answer::Body(unsigned_list(6)))]);
    assert_eq!(read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap().serial, 6);
    assert_eq!(*asked.borrow(), vec![EXTENSIONS_MANIFEST.to_string(), page.to_string(), moved.to_string()]);
    // A path from the root stays on the host that sent it.
    let (asked, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::SendsTo("/someone/sioul-extensions/main/manifest.toml".into())), (moved, Answer::Body(unsigned_list(6)))]);
    assert_eq!(read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap().serial, 6);
    assert_eq!(asked.borrow().last().map(String::as_str), Some(moved));
    // Sent elsewhere: refused, and the other host never asked.
    for elsewhere in ["https://example.org/manifest.toml", "//example.org/manifest.toml", "http://raw.githubusercontent.com/x/manifest.toml", "https://raw.githubusercontent.com.example.org/manifest.toml", "manifest.toml"] {
        let (asked, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::SendsTo(elsewhere.into())), ("https://example.org/manifest.toml", Answer::Body(unsigned_list(9)))]);
        let refused = read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap_err();
        assert!(refused.starts_with("the list's origin"), "{elsewhere}: {refused}");
        assert_eq!(asked.borrow().len(), 1, "{elsewhere}: nothing asked after the refusal");
    }
    // Sent on without end: refused after `MOST_HOPS`.
    let (asked, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::SendsTo(EXTENSIONS_MANIFEST.into()))]);
    assert!(read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap_err().contains("too many"));
    assert_eq!(asked.borrow().len(), sioul_core::extensions::origin::MOST_HOPS + 1);
    // Another host set as the list's address: never asked until trusted on this device.
    let mine = "https://lists.example.org/manifest.toml";
    let (asked, mut web) = web_of(&[(mine, Answer::Body(unsigned_list(7))), ("https://cdn.example.net/manifest.toml", Answer::Body(unsigned_list(8)))]);
    assert!(read_manifest_by(mine, "", &mut web).unwrap_err().contains("not been told to trust"));
    assert!(asked.borrow().is_empty(), "not asked at all");
    assert_eq!(read_manifest_by(mine, mine, &mut web).unwrap().serial, 7);
    // Once trusted, from its own host alone: GitHub is another host for it.
    let (asked, mut web) = web_of(&[(mine, Answer::SendsTo("https://cdn.example.net/manifest.toml".into())), ("https://cdn.example.net/manifest.toml", Answer::Body(unsigned_list(8)))]);
    assert!(read_manifest_by(mine, mine, &mut web).unwrap_err().contains("another host (cdn.example.net)"));
    assert_eq!(asked.borrow().len(), 1);
    // An older list, served again by a mirror or a cache: read, then refused by the serial
    // (counted from the floor compiled in, which each release raises).
    let five = sioul_core::extensions::LOWEST_SERIAL + 5;
    let mut state = state::State::default();
    let (_, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::Body(unsigned_list(five)))]);
    let five_list = read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap();
    state.accept(five_list.serial, &five_list.sha256).unwrap();
    let (_, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::Body(unsigned_list(five - 1)))]);
    let four = read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap();
    assert!(state.accept(four.serial, &four.sha256).unwrap_err().contains("an older manifest"));
    // Another list under the serial taken: refused too; the same list again: taken.
    let (_, mut web) = web_of(&[(EXTENSIONS_MANIFEST, Answer::Body(format!("format = 1\nserial = {five}\n\n").into_bytes()))]);
    let other_five = read_manifest_by(EXTENSIONS_MANIFEST, "", &mut web).unwrap();
    assert!(state.accept(other_five.serial, &other_five.sha256).unwrap_err().contains(&format!("another manifest under serial {five}")));
    assert!(state.accept(five_list.serial, &five_list.sha256).is_ok());
    assert_eq!(state.serial, five);
}

/// X1: a module that stays inside every stated limit (asks of 1 MiB at
/// most, 5,000 asks, 50 lines, its memory) tries to make Sioul hold its
/// log and its hidden values without end: a host of 100,000 letters asked
/// forty times, forty values of 100,000 letters each hidden, a long line.
/// What Sioul holds for the call stays small, and nothing of it reaches the
/// log uncut or unhidden.
#[test]
fn what_sioul_holds_for_a_call_is_bounded_in_bytes() {
    const N: usize = 100_000;
    let far = format!(r#"{{"method":"GET","url":"https://{}.example.org/"}}"#, "a".repeat(N));
    let hidden = format!(r#"{{"values":["{}"]}}"#, "b".repeat(N));
    let line = format!(r#"{{"line":"{}"}}"#, "b".repeat(N));
    let (at_far, at_hidden, at_line, at_reply, answers) = (65_536, 196_608, 327_680, 458_752, 917_504);
    let changed = at_hidden + hidden.find('b').unwrap();
    let text = format!(
        r#"(module
  (import "sioul" "web" (func $web (param i32 i32) (result i32)))
  (import "sioul" "hide" (func $hide (param i32 i32) (result i32)))
  (import "sioul" "log" (func $log (param i32 i32) (result i32)))
  (import "sioul" "answer" (func $answer (param i32)))
  (import "sioul" "reply" (func $reply (param i32 i32)))
  (memory (export "memory") 16)
  (data (i32.const {at_far}) "{far}")
  (data (i32.const {at_hidden}) "{hidden}")
  (data (i32.const {at_line}) "{line}")
  (data (i32.const {at_reply}) "{{}}")
  (func (export "sioul_interface") (result i32) i32.const 1)
  (func (export "sioul_alloc") (param i32) (result i32) i32.const 1024)
  (func (export "sioul_call") (param i32 i32) (result i32) (local $i i32)
    (loop $more
      (drop (call $web (i32.const {at_far}) (i32.const {far_len})))
      (call $answer (i32.const {answers}))
      (i32.store8 (i32.const {changed}) (i32.add (i32.const 65) (local.get $i)))
      (drop (call $hide (i32.const {at_hidden}) (i32.const {hidden_len})))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $more (i32.lt_u (local.get $i) (i32.const 40))))
    (drop (call $log (i32.const {at_line}) (i32.const {line_len})))
    (call $reply (i32.const {at_reply}) (i32.const 2))
    i32.const 0))"#,
        far = data(&far),
        hidden = data(&hidden),
        line = data(&line),
        far_len = far.len(),
        hidden_len = hidden.len(),
        line_len = line.len(),
    );
    let file = wat::parse_str(&text).unwrap();
    let limits = Limits { memory: 2 << 20, ..Limits::default() };
    let (outcome, stand) = engine::call(&file, &grants(&["api.example.org"], None), &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand::default(), &limits, false);
    assert_eq!(outcome.reply.as_deref(), Ok("{}"));
    assert!(stand.asked.is_empty(), "no request left");
    // 40 requests of 100 kB and 40 values of 100 kB: about 8 MB if each were kept.
    assert!(outcome.held < 256 * 1024, "Sioul held {} bytes for one call", outcome.held);
    let log = outcome.log.join("\n");
    assert!(outcome.log.iter().all(|l| l.chars().count() <= 301), "{log}");
    assert!(!log.contains(&"b".repeat(40)), "a line holding what could not be hidden: {log}");
    let refused: Vec<&String> = outcome.log.iter().filter(|l| l.contains("does not name")).collect();
    assert_eq!(refused.len(), 1, "a refused host said once a call: {log}");
    assert!(refused[0].contains("40") && !refused[0].contains(&"a".repeat(100)), "with its count, its name cut short: {log}");
}

/// A memo at its bound (64 KiB as the call carries it, escaped) goes back
/// to the extension in a refresh that runs: the call's own bound is twice it.
#[test]
fn a_memo_at_its_bound_goes_back_in_a_call_that_runs() {
    let bound = sioul_core::extensions::reply::MOST_MEMO;
    // Quotes and new lines, each weighing two escaped: the heaviest memo a reply may leave.
    let memo: String = "\"\n".repeat((bound - 2) / 4);
    assert!(sioul_core::extensions::reply::memo_weight(&memo) <= bound);
    let brought = vec!["t".repeat(48); 16];
    let text = call_text(Call::Refresh { memo: Some(&memo), brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, true);
    assert!(text.len() <= Limits::default().call, "{} bytes", text.len());
    let file = module(&["now", "answer", "reply"], &["{}"], &echo("now"));
    let (outcome, _) = engine::call(&file, &grants(&[], None), &text, Stand::default(), &small(), false);
    assert!(outcome.reply.is_ok(), "{:?}", outcome.reply);
}

/// The invoices whose files Sioul asks again ride on the refresh call, short ids alone, 200 at most;
/// with a memo at its bound, and every set brought, the call still fits.
#[test]
fn a_refresh_asks_again_for_the_files_it_wants() {
    let wanted = ["inv-1001".to_string(), "inv-1002".to_string()];
    assert_eq!(call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &wanted, issues: &[], asked: Asked::Timer }, false), r#"{"brought":[],"call":"refresh","interface":1,"lang":"en","memo":null,"wanted_files":["inv-1001","inv-1002"]}"#);
    let odd = ["a\"b".to_string(), "x".repeat(129), String::new()];
    assert!(!call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &odd, issues: &[], asked: Asked::Timer }, false).contains("wanted_files"), "none that fits: no key");
    let many: Vec<String> = (0..300).map(|i| format!("{i:0>128}")).collect();
    let memo: String = "\"\n".repeat((sioul_core::extensions::reply::MOST_MEMO - 2) / 4);
    let brought = vec!["t".repeat(48); 16];
    let text = call_text(Call::Refresh { memo: Some(&memo), brought: &brought, wanted_files: &many, issues: &[], asked: Asked::Timer }, false);
    let read: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(read["wanted_files"].as_array().map(Vec::len), Some(sioul_core::extensions::reply::MOST_WANTED));
    assert!(text.len() <= Limits::default().call, "{} bytes", text.len());
}

/// A web answer's bytes: as text, bytes that are not UTF-8 replaced (as
/// before), and as they came in base64 to an ask that says `binary`.
#[test]
fn a_web_answer_may_come_as_bytes() {
    let bytes = b"%PDF-1.7\n\xff\xfe\x00binary".to_vec();
    let stand = || Stand { body: Some(bytes.clone()), ..Stand::default() };
    let file = module(&["web", "answer", "reply"], &[r#"{"method":"GET","url":"https://api.example.org/f","binary":true}"#], &echo("web"));
    let (outcome, _) = run_it(&file, &grants(&["api.example.org"], None), stand(), false);
    let answer: serde_json::Value = serde_json::from_str(&outcome.reply.unwrap()).unwrap();
    use base64::Engine;
    assert_eq!(base64::engine::general_purpose::STANDARD.decode(answer["body_base64"].as_str().unwrap()).unwrap(), bytes, "the bytes as they came");
    assert!(answer["body"].as_str().unwrap().starts_with("%PDF-1.7\n\u{fffd}"), "the text as before");
    let file = module(&["web", "answer", "reply"], &[r#"{"method":"GET","url":"https://api.example.org/f"}"#], &echo("web"));
    let answer: serde_json::Value = serde_json::from_str(&run_it(&file, &grants(&["api.example.org"], None), stand(), false).0.reply.unwrap()).unwrap();
    assert_eq!(answer.get("body_base64"), None, "only when asked");
    let file = module(&["web", "answer", "reply"], &[r#"{"method":"GET","url":"https://api.example.org/f","binary":"yes"}"#], &echo("web"));
    assert_eq!(run_it(&file, &grants(&["api.example.org"], None), stand(), false).0.reply.unwrap(), r#"{"refused":"form"}"#);
}

/// Three web asks, their answers side by side in the reply.
const THREE_ASKS: &str = "(drop (call $web (i32.const $at_0) (i32.const $len_0)))
    (call $answer (i32.const 49152))
    (drop (call $web (i32.const $at_1) (i32.const $len_1)))
    (call $answer (i32.const 50176))
    (drop (call $web (i32.const $at_2) (i32.const $len_2)))
    (call $answer (i32.const 51200))
    (call $reply (i32.const 49152) (i32.const 3072))
    i32.const 0";

/// The manifest's pace: a request past it waits until the span lets it go;
/// one the call has no time to wait for is refused, never slept.
#[test]
fn the_service_s_pace_makes_a_request_wait() {
    let ask = r#"{"method":"GET","url":"https://api.example.org/x"}"#;
    let file = module(&["web", "answer", "reply"], &[ask, ask, ask], THREE_ASKS);
    let answers = |outcome: engine::Outcome| -> Vec<serde_json::Value> { outcome.reply.unwrap().split('\0').filter(|a| !a.is_empty()).map(|a| serde_json::from_str(a).unwrap()).collect() };
    let paced = Limits { pace: Some((2, Duration::from_millis(400))), ..small() };
    let started = std::time::Instant::now();
    let (outcome, stand) = engine::call(&file, &grants(&["api.example.org"], None), &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand::default(), &paced, false);
    assert!(started.elapsed() >= Duration::from_millis(350), "the third waited for the span: {:?}", started.elapsed());
    assert_eq!(stand.asked.len(), 3);
    assert!(answers(outcome).iter().all(|a| a["status"] == 200));
    // Counted as the service counts, when requests arrive: a first request slow to arrive (its
    // connection opened) leaves the span there later than it was sent here.
    let one = Limits { pace: Some((1, Duration::from_millis(200))), ..small() };
    let stand = Stand { slow: Duration::from_millis(120), ..Stand::default() };
    let (_, stand) = engine::call(&file, &grants(&["api.example.org"], None), &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), stand, &one, false);
    assert_eq!(stand.reached.len(), 3);
    // From one arrival to the next: the span, and the way of the second (counted from the sending, 200 ms in all).
    assert!(stand.reached.windows(2).all(|two| two[1].duration_since(two[0]) >= Duration::from_millis(300)), "{:?}", stand.reached);
    // A wait longer than the call has left: refused at once, said in the log.
    let short = Limits { pace: Some((1, Duration::from_secs(3_600))), ..small() };
    let started = std::time::Instant::now();
    let (outcome, stand) = engine::call(&file, &grants(&["api.example.org"], None), &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand::default(), &short, false);
    assert!(started.elapsed() < Duration::from_secs(60), "never slept");
    assert_eq!(stand.asked.len(), 1);
    assert!(outcome.log.iter().any(|l| l.contains("waited for the service's pace")), "{:?}", outcome.log);
    let said = answers(outcome);
    assert_eq!((said[1].clone(), said[2].clone()), (serde_json::json!({ "refused": "time" }), serde_json::json!({ "refused": "time" })));
}

#[test]
fn calls_are_written_as_the_interface_says() {
    assert_eq!(call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, true), r#"{"brought":[],"call":"refresh","interface":1,"lang":"fr","memo":null}"#);
    let brought = ["assigned".to_string(), "reviews".to_string(), "people".to_string()];
    assert_eq!(call_text(Call::Refresh { memo: Some("etag=\"1\""), brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, false), r#"{"brought":["assigned","reviews","people"],"call":"refresh","interface":1,"lang":"en","memo":"etag=\"1\""}"#, "the memo handed back as it was kept, the sets brought said");
    // A sign-in's call carries neither.
    assert!(!call_text(Call::SignIn { choice: None, credentials: &[] }, false).contains("brought"));
    assert_eq!(call_text(Call::SignIn { choice: Some("example"), credentials: &[] }, false), r#"{"call":"sign-in","choice":"example","interface":1,"lang":"en"}"#);
    assert_eq!(call_text(Call::SignIn { choice: None, credentials: &[] }, false), r#"{"call":"sign-in","choice":null,"interface":1,"lang":"en"}"#);
    // A credentials sign-in carries the fields, keyed by their fixed kind.
    let credentials = [(CredField::Email, "a@example.org".to_string()), (CredField::Password, "p".to_string())];
    assert_eq!(call_text(Call::SignIn { choice: None, credentials: &credentials }, false), r#"{"call":"sign-in","choice":null,"credentials":{"email":"a@example.org","password":"p"},"interface":1,"lang":"en"}"#);
    // A web address is keyed `web-address`; the interface stays 1.
    let credentials = [(CredField::Email, "a@example.org".to_string()), (CredField::Password, "p".to_string()), (CredField::WebAddress, "https://calendar.example.org/feed?key=k".to_string())];
    assert_eq!(
        call_text(Call::SignIn { choice: None, credentials: &credentials }, false),
        r#"{"call":"sign-in","choice":null,"credentials":{"email":"a@example.org","password":"p","web-address":"https://calendar.example.org/feed?key=k"},"interface":1,"lang":"en"}"#
    );
}

/// The real Skolengo extension's file, built in the extensions' repository
/// (`tools/build.sh`), through this engine against stand-in answers: the
/// interface end to end. Run on demand, with the file's path in
/// `SIOUL_EXTENSIONS_SKOLENGO`: `cargo test -p sioul-sync skolengo_s_file -- --ignored`.
#[test]
#[ignore = "needs the built skolengo.wasm (SIOUL_EXTENSIONS_SKOLENGO)"]
fn skolengo_s_file_through_the_engine() {
    let path = std::env::var("SIOUL_EXTENSIONS_SKOLENGO").expect("SIOUL_EXTENSIONS_SKOLENGO names the built file");
    let file = std::fs::read(path).unwrap();
    // Neither call below makes a request: the hosts are the tests' own.
    let given = grants(&["api.example.org", "sso.example.org"], Some("skoapp-prod://sign-in-callback"));
    // The platforms first, each with its id and its name.
    let (outcome, _) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &[] }, true), Stand::default(), &Limits::default(), true);
    let reply = sioul_core::extensions::reply::sign_in_reply(&outcome.reply.unwrap()).unwrap();
    let sioul_core::extensions::reply::SignInReply::Choose(choices) = reply else { panic!("{reply:?}") };
    assert!(choices.len() > 1 && choices.iter().all(|(id, name)| !id.is_empty() && !name.is_empty()), "{choices:?}");
    // No sign-in kept: a refresh says so, nothing asked.
    let (outcome, stand) = engine::call(&file, &given, &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Stand::default(), &Limits::default(), false);
    let reply = sioul_core::extensions::reply::refresh_reply(&outcome.reply.unwrap()).unwrap();
    assert_eq!(reply.problem.map(|p| p.kind), Some(sioul_core::extensions::reply::ProblemKind::SignIn));
    assert!(stand.asked.is_empty());
}

/// GitHub answered in memory for `github_s_file_through_the_engine`: an
/// invented account, `octo--dev` (9990001), one issue assigned to it, one
/// pull request whose review it is asked, one issue mentioning it; nothing
/// closed; every request kept. It never reaches the network and knows no
/// real token: it takes the one the test types.
#[derive(Default)]
struct Forge {
    asked: Vec<WebRequest>,
    secret: Option<String>,
}

const FORGE_TOKEN: &str = "token-made-for-a-test";

/// An issue or a pull request as GitHub's search writes it, updated a day before the stand-in's now.
fn forge_item(id: u64, repo: &str, number: u64, pull: bool, assigned: bool) -> serde_json::Value {
    let api = format!("https://api.github.com/repos/{repo}/issues/{number}");
    let page = format!("https://github.com/{repo}/{}/{number}", if pull { "pull" } else { "issues" });
    let me = serde_json::json!({ "login": "octo--dev", "id": 9_990_001, "type": "User", "html_url": "https://github.com/octo--dev" });
    let reporter = serde_json::json!({ "login": "octo--reporter", "id": 9_990_002, "type": "User", "html_url": "https://github.com/octo--reporter" });
    let mut item = serde_json::json!({
        "url": api, "repository_url": format!("https://api.github.com/repos/{repo}"), "comments_url": format!("{api}/comments"), "html_url": page,
        "id": id, "number": number, "title": format!("Invented item {number}"), "user": reporter,
        "labels": [{ "name": "bug" }], "state": "open", "locked": false,
        "assignee": if assigned { me.clone() } else { serde_json::Value::Null }, "assignees": if assigned { vec![me] } else { Vec::new() },
        "comments": 0, "created_at": "2026-11-01T09:00:00Z", "updated_at": "2026-11-17T09:00:00Z", "closed_at": null,
        "author_association": "CONTRIBUTOR", "body": "Invented for tests.", "state_reason": null,
    });
    if pull {
        item["pull_request"] = serde_json::json!({ "url": format!("https://api.github.com/repos/{repo}/pulls/{number}"), "html_url": page, "merged_at": null });
    }
    item
}

impl Services for Forge {
    fn web(&mut self, request: &WebRequest, _: Duration, _: usize) -> Result<WebAnswer, &'static str> {
        self.asked.push(request.clone());
        assert_eq!(request.method, "GET", "the extension only reads");
        assert_eq!(request.host, "api.github.com");
        let authorised = request.headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("authorization") && *v == format!("Bearer {FORGE_TOKEN}"));
        let json = |status: u16, body: serde_json::Value| Ok(WebAnswer { status, headers: vec![("content-type".into(), "application/json; charset=utf-8".into()), ("x-ratelimit-remaining".into(), "4990".into())], body: body.to_string().into_bytes() });
        if !authorised {
            return json(401, serde_json::json!({ "message": "Bad credentials", "status": "401" }));
        }
        let path = request.url.strip_prefix("https://api.github.com").expect("api.github.com only");
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let q: String = query.split('&').find_map(|p| p.strip_prefix("q=")).map(|q| q.replace('+', " ").replace("%3A", ":").replace("%40", "@").replace("%3E", ">").replace("%3D", "=").replace("%20", " ")).unwrap_or_default();
        match path {
            "/user" => json(200, serde_json::json!({ "login": "octo--dev", "id": 9_990_001, "type": "User", "html_url": "https://github.com/octo--dev" })),
            "/search/issues" => {
                let mut items = Vec::new();
                if q.contains("is:open") {
                    if q.contains("assignee:@me") && q.contains("is:issue") {
                        items.push(forge_item(7_000_012, "octo--org/project", 12, false, true));
                    }
                    if q.contains("review-requested:@me") && q.contains("is:pr") {
                        items.push(forge_item(7_000_020, "octo--org/tools", 20, true, false));
                    }
                    if q.contains("mentions:@me") && q.contains("is:issue") {
                        items.push(forge_item(7_000_030, "octo--org/tools", 30, false, false));
                    }
                }
                json(200, serde_json::json!({ "total_count": items.len(), "incomplete_results": false, "items": items }))
            }
            p if p.ends_with("/comments") || p.ends_with("/reviews") => json(200, serde_json::json!([])),
            p if p.starts_with("/users/") => json(200, serde_json::json!({ "login": &p[7..], "id": 9_990_002, "type": "User", "name": "Octo Reporter", "company": null, "email": null, "html_url": format!("https://github.com/{}", &p[7..]) })),
            _ => json(404, serde_json::json!({ "message": "Not Found", "status": "404" })),
        }
    }
    fn secret(&mut self) -> Result<Option<String>, &'static str> {
        Ok(self.secret.clone())
    }
    fn keep_secret(&mut self, secret: &str) -> Result<(), &'static str> {
        self.secret = Some(secret.to_string());
        Ok(())
    }
    fn forget_secret(&mut self) -> Result<(), &'static str> {
        self.secret = None;
        Ok(())
    }
    fn sign_in(&mut self, _: &str, _: &str, _: &str, _: Duration) -> Result<Option<String>, &'static str> {
        panic!("GitHub's extension signs in with a token, never a page")
    }
    fn now(&self) -> i64 {
        1_794_996_000
    }
}

/// The real GitHub extension's file, built in the extensions' repository
/// (`tools/build.sh github`), through this engine against GitHub answered in
/// memory (`Forge`): a token typed into Sioul's form signs in, a first
/// refresh brings the sets given a place, which read as Sioul reads them
/// (only tasks and contacts, only GitHub's own sites), with a memo within
/// its bound, and a second refresh hands that memo back and asks only the
/// searches of those sets. Never the real API, never a real token. Run on
/// demand, with the file's path in `SIOUL_EXTENSIONS_GITHUB`:
/// `cargo test -p sioul-sync github_s_file -- --ignored`.
#[test]
#[ignore = "needs the built github-0.1.0.wasm (SIOUL_EXTENSIONS_GITHUB)"]
fn github_s_file_through_the_engine() {
    use sioul_core::extensions::reply;
    let path = std::env::var("SIOUL_EXTENSIONS_GITHUB").expect("SIOUL_EXTENSIONS_GITHUB names the built file");
    let file = std::fs::read(&path).unwrap();
    // A manifest beside the file (a trial's folder) names it as this Sioul reads it: offered, usable, its hash the file's.
    let beside = std::path::Path::new(&path).with_file_name("manifest.toml");
    if beside.exists() {
        let manifest = sioul_core::extensions::manifest::parse(&std::fs::read_to_string(&beside).unwrap()).unwrap();
        assert!(manifest.left_out.is_empty(), "{:?}", manifest.left_out);
        let offer = manifest.offers.iter().find(|o| o.id == "github").expect("GitHub offered");
        assert!(offer.usable());
        assert_eq!(offer.sha256, sha256_hex(&file));
        assert_eq!((offer.credentials.clone(), offer.hosts.clone(), offer.woken_by.clone()), (vec![CredField::Token], vec!["api.github.com".to_string()], vec!["notifications@github.com".to_string()]));
        assert!(offer.make_token.as_deref().is_some_and(|a| a.starts_with("https://github.com/settings/personal-access-tokens/new?")));
        assert_eq!(manifest::file_address(&beside.display().to_string(), &offer.file), std::path::Path::new(&path).display().to_string(), "the file read beside the manifest");
    }
    let given = Grants { hosts: ["api.github.com".to_string()].into(), methods: manifest::every_method(), sign_in: None, credentials: vec![CredField::Token], acts: BTreeSet::new() };
    let hosts = vec!["api.github.com".to_string()];
    // Signed in by the token as typed: GitHub's `/user` asked, the account kept in its secret.
    let typed = [(CredField::Token, format!("  {FORGE_TOKEN}\n"))];
    let (outcome, forge) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &typed }, false), Forge::default(), &Limits::default(), true);
    let signed = reply::sign_in_reply(&outcome.reply.unwrap()).unwrap();
    assert!(matches!(signed, reply::SignInReply::SignedIn), "{signed:?}");
    assert_eq!(forge.asked.len(), 1);
    assert!(forge.asked[0].url.ends_with("/user"));
    let secret = forge.secret.clone().expect("the account kept");
    assert!(!outcome.log.iter().any(|l| l.contains(FORGE_TOKEN)), "the token never in the log: {:?}", outcome.log);
    // A first refresh, two sets given a list and the people a book.
    let brought = ["assigned".to_string(), "reviews".to_string(), "people".to_string()];
    let services = Forge { secret: Some(secret.clone()), ..Forge::default() };
    let (outcome, forge) = engine::call(&file, &given, &call_text(Call::Refresh { memo: None, brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, false), services, &Limits::default(), false);
    let text = outcome.reply.unwrap();
    let read = reply::refresh_reply(&text).unwrap();
    reply::check_brought(&read, &["tasks".to_string(), "contacts".to_string()]).unwrap();
    reply::check_sites(&read, &hosts).unwrap();
    assert_eq!(read.problem, None, "{:?}", outcome.log);
    let set = |id: &str| read.tasks.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("the set {id}: {:?}", read.tasks));
    assert_eq!(read.tasks.len(), 4, "every set handed, so that its line shows");
    assert!(set("assigned").whole && set("assigned").items.iter().any(|i| i.address == "https://github.com/octo--org/project/issues/12" && i.state == reply::ItemState::Open));
    assert!(set("reviews").items.iter().any(|i| i.address == "https://github.com/octo--org/tools/pull/20"));
    assert!(set("mentioned").items.is_empty() && !set("mentioned").whole, "a set not brought is handed empty, not whole");
    assert!(!forge.asked.iter().any(|r| r.url.contains("mentions")), "a set not brought is not searched");
    let memo = read.memo.clone().expect("a memo for the next run");
    assert!(reply::memo_weight(&memo) <= reply::MOST_MEMO);
    for word in ["Invented item", "octo--reporter", FORGE_TOKEN] {
        assert!(!memo.contains(word), "the memo keeps no title, no one's login and no token (a repository's name, yes): {word}");
    }
    // The second: the memo handed back as kept; only the searches of the sets brought.
    let services = Forge { secret: Some(secret), ..Forge::default() };
    let (outcome, forge) = engine::call(&file, &given, &call_text(Call::Refresh { memo: Some(&memo), brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, false), services, &Limits::default(), false);
    let again = reply::refresh_reply(&outcome.reply.unwrap()).unwrap();
    assert_eq!(again.problem, None);
    assert!(forge.asked.iter().all(|r| r.url.contains("/search/issues")), "nothing but searches: {:?}", forge.asked.iter().map(|r| &r.url).collect::<Vec<_>>());
    assert_eq!(forge.asked.len(), 3, "two searches for the assigned, one for the reviews");
    // A token GitHub refuses: `sign-in`, and the extension asks nothing more until a new one.
    let refused = Forge { secret: Some(serde_json::json!({ "t": "a-token-github-refuses", "l": "octo--dev", "i": 9_990_001 }).to_string()), ..Forge::default() };
    let (outcome, forge) = engine::call(&file, &given, &call_text(Call::Refresh { memo: Some(&memo), brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, false), refused, &Limits::default(), false);
    let said = reply::refresh_reply(&outcome.reply.unwrap()).unwrap();
    assert_eq!(said.problem.map(|p| p.kind), Some(reply::ProblemKind::SignIn));
    let (outcome, forge) = engine::call(&file, &given, &call_text(Call::Refresh { memo: Some(&memo), brought: &brought, wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Forge { secret: forge.secret, ..Forge::default() }, &Limits::default(), false);
    assert_eq!(reply::refresh_reply(&outcome.reply.unwrap()).unwrap().problem.map(|p| p.kind), Some(reply::ProblemKind::SignIn));
    assert!(forge.asked.is_empty(), "a refused token is never sent again");
}

/// Pennylane answered in memory for `pennylane_s_file_through_the_engine`,
/// in the shapes of its API's reference (29 December 2026): an invented
/// company, one customer, a paid invoice, a credit note answering it and a
/// draft; the invoices' lines beside their list. Every request kept; it
/// never reaches the network and knows no real token.
#[derive(Default)]
struct Books {
    asked: Vec<WebRequest>,
    secret: Option<String>,
}

const BOOKS_TOKEN: &str = "books-token-made-for-a-test";
/// 17 November 2026, 10:00 UTC, as GitHub's stand-in.
const BOOKS_NOW: i64 = 1_794_996_000;

impl Services for Books {
    fn web(&mut self, request: &WebRequest, _: Duration, _: usize) -> Result<WebAnswer, &'static str> {
        self.asked.push(request.clone());
        assert_eq!((request.method.as_str(), request.host.as_str()), ("GET", "app.pennylane.com"), "it only reads, there alone");
        let json = |status: u16, body: serde_json::Value| Ok(WebAnswer { status, headers: vec![("content-type".into(), "application/json; charset=utf-8".into())], body: body.to_string().into_bytes() });
        if !request.headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("authorization") && *v == format!("Bearer {BOOKS_TOKEN}")) {
            return json(401, serde_json::json!({ "error": "unauthorized", "message": "The access token is invalid" }));
        }
        let path = request.url.strip_prefix("https://app.pennylane.com/api/external/v2").expect("its second version only");
        let (path, _) = path.split_once('?').unwrap_or((path, ""));
        let list = |items: serde_json::Value| serde_json::json!({ "items": items, "has_more": false, "next_cursor": null });
        let bill = |id: u64, number: &str, status: &str, total: &str| {
            serde_json::json!({
                "id": id, "invoice_number": number, "label": "Atelier", "draft": status == "draft", "status": status, "paid": status == "paid",
                "date": "2026-10-20", "deadline": "2026-11-20", "currency": "EUR", "currency_amount": total, "amount": total, "remaining_amount_with_tax": "0.00",
                "customer": { "id": 7 }, "credited_invoice": if status == "credit_note" { serde_json::json!({ "id": 1001 }) } else { serde_json::Value::Null },
                "public_file_url": format!("https://app.pennylane.com/public/invoice/pdf?encrypted_id=invented-{id}"),
                "invoice_lines": { "url": format!("https://app.pennylane.com/api/external/v2/customer_invoices/{id}/invoice_lines") },
            })
        };
        let lines = serde_json::json!({ "items": [{ "id": 1, "label": "Séance", "quantity": "1", "raw_currency_unit_price": "100.00", "vat_rate": "FR_200", "rank": 0 }], "has_more": false, "next_url": null });
        match path {
            "/me" => json(200, serde_json::json!({ "user": { "id": 1 }, "company": { "id": 501, "name": "Exemple SARL" }, "scopes": ["customer_invoices", "customers"] })),
            "/customers" => json(200, list(serde_json::json!([{ "id": 7, "customer_type": "company", "name": "Exemple Cliente SAS", "emails": ["cliente@example.org"], "phone": "+33 1 99 00 12 34" }]))),
            "/customer_invoices" => {
                let mut all = list(serde_json::json!([bill(1001, "F-2026-0001", "paid", "120.00"), bill(1002, "A-2026-0001", "credit_note", "-120.00"), bill(1003, "", "draft", "60.00")]));
                all["included"] = serde_json::json!({ "invoice_lines": { "1001": lines, "1002": lines, "1003": lines } });
                json(200, all)
            }
            "/customer_invoices/1001/matched_transactions" => json(200, list(serde_json::json!([{ "id": 9, "date": "2026-11-02", "label": "WORDS OF THE BANK", "amount": "120.00" }]))),
            "/changelogs/customers" | "/changelogs/customer_invoices" => json(200, list(serde_json::json!([]))),
            _ => json(404, serde_json::json!({ "error": "Not Found", "status": 404 })),
        }
    }
    fn secret(&mut self) -> Result<Option<String>, &'static str> {
        Ok(self.secret.clone())
    }
    fn keep_secret(&mut self, secret: &str) -> Result<(), &'static str> {
        self.secret = Some(secret.to_string());
        Ok(())
    }
    fn forget_secret(&mut self) -> Result<(), &'static str> {
        self.secret = None;
        Ok(())
    }
    fn sign_in(&mut self, _: &str, _: &str, _: &str, _: Duration) -> Result<Option<String>, &'static str> {
        panic!("Pennylane's extension signs in with a token, never a page")
    }
    fn now(&self) -> i64 {
        BOOKS_NOW
    }
}

/// The real Pennylane extension's file, built in the extensions' repository
/// (`tools/build.sh pennylane`), through this engine against Pennylane
/// answered in memory (`Books`): a token typed signs in, the company's
/// number left empty; a first refresh hands the customers and the invoices
/// whole, as Sioul reads them, by GET alone, with a memo within its bound; a
/// second asks the change logs alone; a refused token says `sign-in`. Never
/// the real service. On demand, with the file's path in
/// `SIOUL_EXTENSIONS_PENNYLANE`, the trial's manifest beside it when there is
/// one (`tools/trial-manifest.sh`): `cargo test -p sioul-sync pennylane_s_file -- --ignored`.
#[test]
#[ignore = "needs the built pennylane-0.1.0.wasm (SIOUL_EXTENSIONS_PENNYLANE)"]
fn pennylane_s_file_through_the_engine() {
    use sioul_core::extensions::reply;
    let path = std::env::var("SIOUL_EXTENSIONS_PENNYLANE").expect("SIOUL_EXTENSIONS_PENNYLANE names the built file");
    let file = std::fs::read(&path).unwrap();
    let hosts = vec!["app.pennylane.com".to_string()];
    let fields = vec![CredField::Token, CredField::Username];
    let beside = std::path::Path::new(&path).with_file_name("manifest.toml");
    if beside.exists() {
        let manifest = sioul_core::extensions::manifest::parse(&std::fs::read_to_string(&beside).unwrap()).unwrap();
        assert!(manifest.left_out.is_empty(), "{:?}", manifest.left_out);
        let offer = manifest.offers.iter().find(|o| o.id == "pennylane").expect("Pennylane offered");
        assert!(offer.usable());
        assert_eq!(offer.sha256, sha256_hex(&file));
        assert_eq!((offer.credentials.clone(), offer.hosts.clone(), offer.brings.clone()), (fields.clone(), hosts.clone(), vec!["contacts".to_string(), "invoices".to_string()]));
        assert_eq!(offer.methods_given(), BTreeSet::from(["GET".to_string()]), "it only reads");
        assert_eq!(offer.pace.map(|p| (p.requests, p.seconds)), Some((25, 5)));
    }
    let given = Grants { hosts: hosts.iter().cloned().collect(), methods: ["GET".to_string()].into(), sign_in: None, credentials: fields, acts: BTreeSet::new() };
    let typed = [(CredField::Token, format!(" {BOOKS_TOKEN}\n")), (CredField::Username, String::new())];
    let (outcome, books) = engine::call(&file, &given, &call_text(Call::SignIn { choice: None, credentials: &typed }, false), Books::default(), &Limits::default(), true);
    let signed = reply::sign_in_reply(&outcome.reply.unwrap()).unwrap();
    assert!(matches!(signed, reply::SignInReply::SignedIn), "{signed:?}");
    assert!(!outcome.log.iter().any(|l| l.contains(BOOKS_TOKEN)), "the token never in the log: {:?}", outcome.log);
    let secret = books.secret.clone().expect("the token kept");
    // The first refresh: everything, whole.
    let refresh = |memo: Option<&str>, secret: &str| engine::call(&file, &given, &call_text(Call::Refresh { memo, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), Books { secret: Some(secret.to_string()), ..Books::default() }, &Limits::default(), false);
    let (outcome, _) = refresh(None, &secret);
    let read = reply::refresh_reply(&outcome.reply.unwrap()).unwrap();
    reply::check_brought(&read, &["contacts".to_string(), "invoices".to_string()]).unwrap();
    reply::check_sites(&read, &hosts).unwrap();
    assert_eq!(read.problem, None, "{:?}", outcome.log);
    assert!(!read.more && read.contacts.len() == 1 && read.contacts[0].clients && read.contacts[0].people.len() == 1);
    let invoices = read.invoices.clone().expect("the invoices");
    assert!(invoices.whole && invoices.customers == read.contacts[0].id);
    let said: Vec<(&str, &str, bool, usize, usize, bool)> = invoices.items.iter().map(|i| (i.number.as_str(), i.total.as_str(), i.draft, i.lines.len(), i.paid_on.len(), i.file.is_some())).collect();
    assert_eq!(said, [("F-2026-0001", "120.00", false, 1, 1, true), ("A-2026-0001", "-120.00", false, 1, 0, true), ("", "60.00", true, 1, 0, false)]);
    assert_eq!((invoices.items[1].kind, invoices.items[1].credits.as_str()), (reply::InvoiceKind::CreditNote, "1001"));
    let memo = read.memo.clone().expect("a memo for the next run");
    assert!(reply::memo_weight(&memo) <= reply::MOST_MEMO);
    for word in ["Cliente", "WORDS OF THE BANK", BOOKS_TOKEN] {
        assert!(!memo.contains(word) && !outcome.log.iter().any(|l| l.contains(word)), "kept nowhere: {word}");
    }
    // The second: what changed alone.
    let (outcome, books) = refresh(Some(&memo), &secret);
    let again = reply::refresh_reply(&outcome.reply.unwrap()).unwrap();
    assert_eq!(again.problem, None);
    assert!(books.asked.len() == 2 && books.asked.iter().all(|r| r.url.contains("/changelogs/")), "{:?}", books.asked.iter().map(|r| &r.url).collect::<Vec<_>>());
    // A token refused.
    let (outcome, _) = refresh(Some(&memo), r#"{"t":"a-token-pennylane-refuses"}"#);
    assert_eq!(reply::refresh_reply(&outcome.reply.unwrap()).unwrap().problem.map(|p| p.kind), Some(reply::ProblemKind::SignIn));
}

/// Planity answered in memory for `planity_s_file_through_the_engine`, in the
/// shapes of its recorded answers: an invented salon's documents, in the
/// order of their start, 300 a page, and its calendar's feed. The engine's
/// turns (each ask, each slice of steps) are counted.
#[derive(Default, Clone)]
struct Salon {
    /// Each document's start (its local wall clock) and its JSON.
    documents: Vec<(String, String)>,
    feed: String,
    secret: Option<String>,
    asked: usize,
    turns: u64,
}

/// 22 November 2026, 10:00 UTC.
const SALON_NOW: i64 = 1_795_341_600;
const SALON_LINK: &str = "https://product.api.euwest1.prod.planityapp.com/getCalendarIcalEvents?calendarId=-Cinvented0000000000&businessId=-Binvented0000000000&key=KEYinvented000000000000000000000";

impl Salon {
    /// A salon whose `window` appointments fall from fifty-nine days back to
    /// a year ahead and `past` before, back to two years, and whose feed also
    /// holds the window's, `daily` breaks each day without end, begun three
    /// years ago, and `cancelled` weekly series cancelled as a whole.
    fn of(window: i64, past: i64, daily: u32, cancelled: u32) -> Self {
        let day = 86_400;
        let clock = |at: i64, form: &str| jiff::Timestamp::from_second(at).unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Paris").unwrap()).strftime(form).to_string();
        let mut salon = Self { secret: Some(serde_json::json!({ "r": "RT-invented", "b": "-Binvented0000000000", "l": SALON_LINK }).to_string()), ..Self::default() };
        let mut events = String::new();
        let spread = |i: i64, count: i64, from: i64, until: i64| SALON_NOW + from * day + (until - from) * day * i / count.max(1);
        let all = (0..past).map(|i| (i, spread(i, past, -729, -61))).chain((0..window).map(|i| (past + i, spread(i, window, -59, 364))));
        for (n, at) in all {
            let (id, who, start) = (format!("-Vinvented{n:010}"), format!("clientinvented{:014}", n % 400), clock(at, "%Y-%m-%d %H:%M"));
            let text = |t: &str| serde_json::json!({ "stringValue": t });
            let whole = |t: &str| serde_json::json!({ "integerValue": t });
            let document = serde_json::json!({ "document": { "name": format!("projects/planity-production/databases/(default)/documents/businesses/-Binvented0000000000/vevents/{id}"), "fields": {
                "s": text(&start), "st": whole("840"), "d": whole("30"), "se": text("-Sinvented0000000001"), "p": whole("4500"),
                "cu": { "mapValue": { "fields": { "id": text(&who), "name": text(&format!("Cliente Inventée {}", n % 400)), "email": text("cliente@example.org"), "phone": text(&format!("+331990{:05}", n % 400)) } } },
                "ca": text("-Cinvented0000000000"), "sca": text("-Cinvented0000000000"), "cby": text("website"), "t": text("Cheveux longs"), "cat": whole("1794813600000"), "uat": whole("1794900000000"),
            }, "createTime": "2026-11-01T09:00:00.000000Z", "updateTime": "2026-11-20T09:00:00.000000Z" }, "readTime": "2026-11-22T10:00:00.000000Z" });
            salon.documents.push((start, document.to_string()));
            if n >= past {
                events += &format!("BEGIN:VEVENT\r\nUID:{id}\r\nSEQUENCE:0\r\nDTSTAMP:20261122T090000Z\r\nDTSTART;TZID=Europe/Paris:{}\r\nDTEND;TZID=Europe/Paris:{}\r\nSUMMARY:Institut Exemple - Coupe\r\nX-SERVICE-NAME:Coupe\r\nX-PLANITY-SERVICE-ID:-Sinvented0000000001\r\nX-PRICE:4500\r\nX-PREPAID:false\r\nX-BOOKED-ONLINE:true\r\nX-PLANITY-CALENDAR-ID:-Cinvented0000000000\r\nX-PLANITY-DATA:{{\"sq\":\"{id}\",\"id\":\"{id}\",\"ca\r\n \":\"-Cinvented0000000000\",\"uat\":1795000000000,\"cuId\":\"{who}\"}}\r\nEND:VEVENT\r\n", clock(at, "%Y%m%dT%H%M00"), clock(at + 1800, "%Y%m%dT%H%M00"));
            }
        }
        for n in 0..daily + cancelled {
            let id = format!("-Qinvented{n:010}");
            let (rule, state) = if n < daily { ("FREQ=DAILY", "") } else { ("FREQ=DAILY;INTERVAL=7", "STATUS:CANCELLED\r\n") };
            events += &format!("BEGIN:VEVENT\r\nUID:{id}\r\nDTSTAMP:20261122T090000Z\r\nDTSTART;TZID=Europe/Paris:202311{:02}T{:02}0000\r\nDTEND;TZID=Europe/Paris:202311{0:02}T{1:02}3000\r\nSUMMARY:Institut Exemple - Massage\r\nX-SERVICE-NAME:Massage\r\nX-PLANITY-SERVICE-ID:-Sinvented0000000002\r\nX-PRICE:6000\r\nRRULE:{rule}\r\n{state}X-PLANITY-CALENDAR-ID:-Cinvented0000000000\r\nX-PLANITY-DATA:{{\"sq\":\"{id}\",\"id\":\"{id}\",\"ca\":\"-Cinvented0000000000\",\"uat\":1717200000000}}\r\nEND:VEVENT\r\n", 1 + n % 28, 8 + n % 10);
        }
        salon.feed = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Planity//Planity appointments//EN\r\nX-WR-CALNAME:Institut Exemple\r\nX-WR-TIMEZONE:Europe/Paris\r\n{events}END:VCALENDAR\r\n");
        salon.documents.sort();
        salon
    }
}

impl Services for Salon {
    fn web(&mut self, request: &WebRequest, _: Duration, _: usize) -> Result<WebAnswer, &'static str> {
        self.asked += 1;
        let answer = |body: String| Ok(WebAnswer { status: 200, headers: vec![("content-type".into(), "application/json; charset=utf-8".into())], body: body.into_bytes() });
        match request.host.as_str() {
            "product.api.euwest1.prod.planityapp.com" if request.url == SALON_LINK => answer(self.feed.clone()),
            "securetoken.googleapis.com" => answer(serde_json::json!({ "access_token": "AT-invented", "expires_in": "3600", "token_type": "Bearer", "refresh_token": "RT-invented", "id_token": "AT-invented", "user_id": "user-invented", "project_id": "0" }).to_string()),
            "firestore.googleapis.com" => {
                let query: serde_json::Value = serde_json::from_str(request.body.as_deref().unwrap_or_default()).unwrap();
                let query = &query["structuredQuery"];
                let from = query["where"]["fieldFilter"]["value"]["stringValue"].as_str().unwrap();
                let after = query["startAt"]["values"].as_array().map(|v| (v[0]["stringValue"].as_str().unwrap(), v[1]["referenceValue"].as_str().unwrap()));
                let name = |json: &str| json.split("\"name\":\"projects/").nth(1).and_then(|n| n.split('"').next()).map(|n| format!("projects/{n}")).unwrap();
                let page: Vec<&str> = self.documents.iter().filter(|(s, json)| s.as_str() >= from && after.is_none_or(|(at, last)| (s.as_str(), name(json).as_str()) > (at, last))).take(query["limit"].as_u64().unwrap() as usize).map(|(_, json)| json.as_str()).collect();
                answer(format!("[{}]", page.join(",")))
            }
            host => panic!("not a host of Planity's: {host}"),
        }
    }
    fn secret(&mut self) -> Result<Option<String>, &'static str> {
        Ok(self.secret.clone())
    }
    fn keep_secret(&mut self, secret: &str) -> Result<(), &'static str> {
        self.secret = Some(secret.to_string());
        Ok(())
    }
    fn forget_secret(&mut self) -> Result<(), &'static str> {
        self.secret = None;
        Ok(())
    }
    fn sign_in(&mut self, _: &str, _: &str, _: &str, _: Duration) -> Result<Option<String>, &'static str> {
        panic!("Planity's extension signs in with a form, never a page")
    }
    fn now(&self) -> i64 {
        SALON_NOW
    }
    fn removed(&mut self) -> bool {
        self.turns += 1;
        false
    }
}

/// The real Planity extension's file, built in the extensions' repository
/// (`tools/build.sh planity`), through this engine with its real limits,
/// against a salon answered in memory (`Salon`): a full agenda, a long past
/// and many series without end, those cancelled as a whole included. Every
/// refresh ends well within the steps of a call, and the past is read whole
/// after some of them. Never the real service. On demand, with the file's
/// path in `SIOUL_EXTENSIONS_PLANITY`:
/// `cargo test -p sioul-sync planity_s_file -- --ignored --nocapture`, which
/// also says the steps of each refresh.
#[test]
#[ignore = "needs the built planity.wasm (SIOUL_EXTENSIONS_PLANITY)"]
fn planity_s_file_through_the_engine() {
    use sioul_core::extensions::reply;
    let path = std::env::var("SIOUL_EXTENSIONS_PLANITY").expect("SIOUL_EXTENSIONS_PLANITY names the built file");
    let file = std::fs::read(&path).unwrap();
    let hosts = ["identitytoolkit.googleapis.com", "securetoken.googleapis.com", "firestore.googleapis.com", "product.api.euwest1.prod.planityapp.com"];
    let given = Grants { hosts: hosts.iter().map(|h| h.to_string()).collect(), methods: ["GET".to_string(), "POST".to_string()].into(), sign_in: None, credentials: vec![CredField::Email, CredField::Password, CredField::WebAddress], acts: BTreeSet::new() };
    // Its steps are measured, never its seconds: a busy machine stops no call here.
    let limits = Limits { time: Duration::from_secs(600), ..Limits::default() };
    for (window, past, daily, cancelled) in [(2_400, 1_500, 0, 0), (100, 300, 1, 0), (900, 5_000, 0, 0), (900, 5_000, 4, 30), (1_700, 1_500, 4, 30), (1_200, 2_000, 8, 60)] {
        let mut salon = Salon::of(window, past, daily, cancelled);
        let mut refreshes = 0;
        loop {
            refreshes += 1;
            (salon.turns, salon.asked) = (0, 0);
            let refresh = |salon: Salon, limits: &Limits| engine::call(&file, &given, &call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &[], asked: Asked::Timer }, false), salon, limits, false);
            // The same call in slices half as long: as many turns more as it took slices.
            let (half, halves) = refresh(salon.clone(), &Limits { slice: limits.slice / 2, ..limits.clone() });
            assert!(half.reply.is_ok(), "in half slices: {:?}", half.reply.err());
            let (outcome, after) = refresh(salon, &limits);
            salon = after;
            let steps = (halves.turns - salon.turns) * limits.slice;
            println!("{window} ahead, {past} past, {daily} daily, {cancelled} cancelled, refresh {refreshes}: {:.2} billion steps, {} requests", steps as f64 / 1e9, salon.asked);
            let read = reply::refresh_reply(&outcome.reply.unwrap_or_else(|stop| panic!("{stop:?}: {:?}", outcome.log))).unwrap();
            assert_eq!(read.problem, None, "{:?}", outcome.log);
            assert!(steps < limits.steps / 10 * 9, "a margin left: {steps}");
            if salon.secret.as_deref().is_some_and(|kept| kept.contains("\"h\":")) {
                break;
            }
            // A window that fills a refresh by itself leaves nothing to the past.
            if window == 2_400 {
                assert!(outcome.log.iter().any(|l| l.contains("fill this refresh")), "{:?}", outcome.log);
                break;
            }
            assert!(refreshes < 60, "the past comes to its end: {:?}", outcome.log);
        }
    }
}

/// What an extension files in a reply comes out without the values its call
/// hid, scrubbed and cut; one that does not read as it should is counted,
/// and never makes the reply nonsense.
#[test]
fn an_extension_s_issues_come_out_without_what_the_call_hid() {
    let long = "a word ".repeat(60);
    let reply = serde_json::json!({ "agendas": [], "issues": [
        { "code": "feed-refused", "severity": "error", "words": "listing bob-secret: 406, token=abc", "touches": ["shift-4", "bob-secret"], "retries": true },
        { "code": "feed-refused", "severity": "error", "words": "again" },
        { "code": "slow", "severity": "warning", "words": long },
        { "code": "bob-secret", "severity": "error" },
        { "code": "Not A Code", "severity": "error" },
        { "code": "no-severity" },
    ] })
    .to_string();
    let body = "(drop (call $hide (i32.const $at_0) (i32.const $len_0)))
    (call $reply (i32.const $at_1) (i32.const $len_1))
    i32.const 0";
    let file = module(&["hide", "reply"], &[r#"{"values":["bob-secret"]}"#, &reply], body);
    let (outcome, _) = run_it(&file, &grants(&[], None), Stand::default(), false);
    let (issues, more) = &outcome.issues;
    assert_eq!((issues.len(), *more), (2, 3), "{issues:?}");
    assert_eq!((issues[0].code.as_str(), issues[0].error, issues[0].retries, issues[0].touches.clone()), ("feed-refused", true, true, vec!["shift-4".to_string()]));
    assert!(issues[0].words.contains("406") && !issues[0].words.contains("bob-secret") && !issues[0].words.contains("abc"), "{}", issues[0].words);
    assert_eq!(issues[1].words.chars().count(), sioul_core::extensions::reply::MOST_ISSUE_WORDS);
    // The reply itself reads as ever.
    assert!(sioul_core::extensions::reply::refresh_reply(outcome.reply.as_ref().unwrap()).is_ok());
}

/// A `refresh` call hands an extension its own open issues, sixteen at most,
/// and no such key when it has none.
#[test]
fn a_refresh_says_the_extension_s_own_issues() {
    let known = vec![Known { code: "feed-refused".into(), since: "2026-12-30T08:00:00Z".into(), count: 3, by: "extension" }; 20];
    let text = call_text(Call::Refresh { memo: None, brought: &[], wanted_files: &[], issues: &known, asked: Asked::Timer }, false);
    let read: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(read["issues"].as_array().map(Vec::len), Some(MOST_KNOWN));
    assert_eq!(read["issues"][0], serde_json::json!({ "code": "feed-refused", "since": "2026-12-30T08:00:00Z", "count": 3, "by": "extension" }));
}
