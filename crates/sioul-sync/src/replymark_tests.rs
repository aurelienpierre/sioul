// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The mark before an automatic reply (`replymark`), against a stand-in of
//! a mail server: an IMAP server without TLS on this computer, its folders
//! and messages in memory, invented. It offers CONDSTORE or not, keeps
//! mod-sequences or not (NOMODSEQ), keeps keywords or not, tells the flags
//! of a message whose conditional store failed or not (RFC 7162 §3.1.3
//! recommends it), and can hold the answers to the first FETCH of several
//! connections, each read when it was asked, until all asked: the instant
//! two devices race, the same on every system. No real server is asked.

use super::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Barrier;

/// One message of the stand-in.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    pub uid: u32,
    pub flags: BTreeSet<String>,
    pub modseq: u64,
    pub message_id: String,
}

/// A message, unread and unmarked.
pub(crate) fn kept(uid: u32, message_id: &str) -> Kept {
    Kept { uid, flags: BTreeSet::new(), modseq: 1, message_id: message_id.to_string() }
}

/// One folder of the stand-in.
#[derive(Debug, Clone)]
pub(crate) struct Folder {
    pub validity: u32,
    pub messages: Vec<Kept>,
    /// It keeps mod-sequences; without, SELECT (CONDSTORE) says NOMODSEQ.
    pub modseqs: bool,
    /// It keeps keywords of its own (`\*` in PERMANENTFLAGS).
    pub keywords: bool,
}

impl Folder {
    pub(crate) fn of(validity: u32, messages: Vec<Kept>) -> Folder {
        Folder { validity, messages, modseqs: true, keywords: true }
    }
}

/// The stand-in's folders, and how it behaves.
#[derive(Debug, Default)]
pub(crate) struct Server {
    pub folders: BTreeMap<String, Folder>,
    /// CONDSTORE offered.
    pub condstore: bool,
    /// A conditional store that fails still sends the message's flags in an
    /// untagged FETCH, with its UID and mod-sequence, as RFC 7162 §3.1.3
    /// recommends (its Example 6).
    pub tells_failed: bool,
    /// So many conditional stores find the message read by someone else just
    /// before (its mod-sequence raised): a change meanwhile.
    pub changed_before: usize,
    /// The highest mod-sequence given.
    pub highest: u64,
    /// Every line the clients sent.
    pub heard: Vec<String>,
}

impl Server {
    /// An inbox holding `messages`, under UIDVALIDITY 3.
    pub(crate) fn inbox(condstore: bool, tells_failed: bool, messages: Vec<Kept>) -> Server {
        Server { folders: BTreeMap::from([("INBOX".to_string(), Folder::of(3, messages))]), condstore, tells_failed, highest: 1, ..Server::default() }
    }

    /// The flags of the message `uid` in `folder`.
    pub(crate) fn flags(&self, folder: &str, uid: u32) -> BTreeSet<String> {
        self.folders[folder].messages.iter().find(|m| m.uid == uid).map(|m| m.flags.clone()).unwrap_or_default()
    }
}

/// The stand-in, serving every connection on a thread of its own.
pub(crate) struct StandIn {
    pub port: u16,
    pub server: Arc<Mutex<Server>>,
    hold: Arc<Mutex<Option<Arc<Barrier>>>>,
}

impl StandIn {
    pub(crate) fn start(server: Server) -> StandIn {
        let server = Arc::new(Mutex::new(server));
        let hold: Arc<Mutex<Option<Arc<Barrier>>>> = Arc::new(Mutex::new(None));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let (serving, holding) = (Arc::clone(&server), Arc::clone(&hold));
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::from_std(listener).unwrap();
                while let Ok((stream, _)) = listener.accept().await {
                    let barrier = holding.lock().unwrap().clone();
                    tokio::spawn(serve(stream, Arc::clone(&serving), barrier));
                }
            });
        });
        StandIn { port, server, hold }
    }

    /// The connections made from now on each have their first FETCH answered
    /// as the folder stands when they ask, the answer sent once `n` of them
    /// asked: their flags read in the same instant, before any of them stores.
    pub(crate) fn race(&self, n: usize) {
        *self.hold.lock().unwrap() = Some(Arc::new(Barrier::new(n)));
    }

    /// Connections made from now on wait for nobody.
    pub(crate) fn calm(&self) {
        *self.hold.lock().unwrap() = None;
    }

    /// A session on it, signed in, as a device opens one.
    pub(crate) async fn session(&self) -> Session<TcpStream> {
        let tcp = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        let mut client = async_imap::Client::new(tcp);
        client.read_response().await.unwrap();
        client.login("me@example.org", "stand-in").await.map_err(|(e, _)| e).unwrap()
    }

    /// `marking`'s message marked by a device on a connection of its own, as `mark` does.
    pub(crate) async fn mark_now(&self, marking: &Marking) -> Mark {
        let mut session = self.session().await;
        let mark = mark_in(&mut session, marking).await;
        let _ = session.logout().await;
        mark
    }

    /// `mark_now` from code that does not wait (a device's send, `filters::send_reply`).
    pub(crate) fn mark(&self, marking: &Marking) -> Mark {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(self.mark_now(marking))
    }

    pub(crate) fn heard(&self) -> Vec<String> {
        self.server.lock().unwrap().heard.clone()
    }
}

async fn serve(stream: TcpStream, server: Arc<Mutex<Server>>, hold: Option<Arc<Barrier>>) {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let greeting = format!("* OK [CAPABILITY {}] Stand-in ready\r\n", capabilities(&server.lock().unwrap()));
    if write.write_all(greeting.as_bytes()).await.is_err() {
        return;
    }
    let mut selected: Option<String> = None;
    let mut fetched = false;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
            return;
        }
        let line = line.trim_end().to_string();
        server.lock().unwrap().heard.push(line.clone());
        let Some((tag, command)) = line.split_once(' ') else { continue };
        let upper = command.to_ascii_uppercase();
        // The first FETCH of a racing connection is answered as the folder
        // stands when it is asked, and the answer held until every racing
        // connection asked its own: so each reads the flags before any of
        // them stores, whatever order the system wakes them in. (Answering
        // after the wait let one connection store before the other's answer
        // was read, on Windows, and the race was no race.)
        let held = upper.starts_with("UID FETCH") && !fetched;
        fetched |= held;
        let answer = answer(&mut server.lock().unwrap(), tag, command, &upper, &mut selected);
        if held && let Some(barrier) = &hold {
            barrier.wait().await;
        }
        if write.write_all(answer.as_bytes()).await.is_err() || upper.starts_with("LOGOUT") {
            return;
        }
    }
}

fn capabilities(server: &Server) -> &'static str {
    if server.condstore { "IMAP4rev1 UIDPLUS CONDSTORE" } else { "IMAP4rev1 UIDPLUS" }
}

/// Whether `uid` is in the UID set `set` ("7", "3,7", "2:9", "1:*").
fn in_set(set: &str, uid: u32) -> bool {
    set.split(',').any(|part| match part.split_once(':') {
        Some((a, b)) => {
            let low: u32 = a.parse().unwrap_or(u32::MAX);
            let high: u32 = if b == "*" { u32::MAX } else { b.parse().unwrap_or(0) };
            (low.min(high)..=low.max(high)).contains(&uid)
        }
        None => part.parse::<u32>().ok() == Some(uid),
    })
}

fn joined(flags: &BTreeSet<String>) -> String {
    flags.iter().cloned().collect::<Vec<_>>().join(" ")
}

/// The answer to one command.
fn answer(server: &mut Server, tag: &str, command: &str, upper: &str, selected: &mut Option<String>) -> String {
    if upper.starts_with("LOGIN") {
        return format!("{tag} OK Logged in\r\n");
    }
    if upper.starts_with("CAPABILITY") {
        return format!("* CAPABILITY {}\r\n{tag} OK Capability\r\n", capabilities(server));
    }
    if upper.starts_with("LOGOUT") {
        return format!("* BYE\r\n{tag} OK Logged out\r\n");
    }
    if upper.starts_with("SELECT") {
        let name = command.split('"').nth(1).unwrap_or_default().to_string();
        let Some(folder) = server.folders.get(&name) else {
            *selected = None;
            return format!("{tag} NO Mailbox does not exist\r\n");
        };
        let permanent = if folder.keywords { "\\Answered \\Flagged \\Deleted \\Seen \\Draft \\*" } else { "\\Answered \\Flagged \\Deleted \\Seen \\Draft" };
        let mut out = format!("* FLAGS (\\Answered \\Flagged \\Deleted \\Seen \\Draft)\r\n* OK [PERMANENTFLAGS ({permanent})] Flags permitted\r\n* {} EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY {}] UIDs valid\r\n", folder.messages.len(), folder.validity);
        if server.condstore && upper.contains("(CONDSTORE)") {
            out += &if folder.modseqs { format!("* OK [HIGHESTMODSEQ {}] Highest\r\n", server.highest) } else { "* OK [NOMODSEQ] No mod-sequences in this mailbox\r\n".to_string() };
        }
        *selected = Some(name);
        return out + &format!("{tag} OK [READ-WRITE] Select completed\r\n");
    }
    let Some(name) = selected.clone() else { return format!("{tag} BAD No mailbox selected\r\n") };
    if upper.starts_with("UID SEARCH") {
        // HEADER Message-ID "<id>": the quoted string, its escapes undone.
        let quoted = command.split_once('"').map(|(_, rest)| rest.rsplit_once('"').map_or(rest, |(q, _)| q)).unwrap_or_default();
        let wanted = quoted.replace("\\\"", "\"").replace("\\\\", "\\");
        let found: Vec<String> = server.folders[&name].messages.iter().filter(|m| !wanted.is_empty() && m.message_id.contains(&wanted)).map(|m| format!(" {}", m.uid)).collect();
        return format!("* SEARCH{}\r\n{tag} OK Search completed\r\n", found.concat());
    }
    if upper.starts_with("UID FETCH") {
        let set = command.split_whitespace().nth(2).unwrap_or_default();
        let modseq = upper.contains("MODSEQ");
        let mut out = String::new();
        for (seq, m) in server.folders[&name].messages.iter().enumerate().filter(|(_, m)| in_set(set, m.uid)) {
            let tail = if modseq { format!(" MODSEQ ({})", m.modseq) } else { String::new() };
            out += &format!("* {} FETCH (UID {} FLAGS ({}){tail})\r\n", seq + 1, m.uid, joined(&m.flags));
        }
        return out + &format!("{tag} OK Fetch completed\r\n");
    }
    if upper.starts_with("UID STORE") {
        // UID STORE <set> [(UNCHANGEDSINCE <n>)] (+|-)FLAGS[.SILENT] (<flags>)
        let set = command.split_whitespace().nth(2).unwrap_or_default().to_string();
        let unchanged: Option<u64> = upper.split_once("(UNCHANGEDSINCE ").and_then(|(_, rest)| rest.split(')').next()?.trim().parse().ok());
        if unchanged.is_some() && !server.condstore {
            return format!("{tag} BAD UNCHANGEDSINCE without CONDSTORE\r\n");
        }
        let adding = upper.contains("+FLAGS");
        let flags: Vec<String> = command.rsplit_once('(').map(|(_, f)| f.trim_end_matches(')').split_whitespace().map(str::to_string).collect()).unwrap_or_default();
        let changed_now = unchanged.is_some() && server.changed_before > 0;
        if changed_now {
            server.changed_before -= 1;
        }
        let (condstore, tells, mut highest) = (server.condstore, server.tells_failed, server.highest);
        let mut out = String::new();
        let mut failed: Vec<String> = Vec::new();
        let folder = server.folders.get_mut(&name).unwrap();
        for (seq, m) in folder.messages.iter_mut().enumerate().filter(|(_, m)| in_set(&set, m.uid)) {
            if changed_now {
                // Someone read it on another device just before.
                highest += 1;
                m.modseq = highest;
                m.flags.insert("\\Seen".to_string());
            }
            if let Some(limit) = unchanged
                && m.modseq > limit
            {
                failed.push(m.uid.to_string());
                if tells {
                    out += &format!("* {} FETCH (UID {} FLAGS ({}) MODSEQ ({}))\r\n", seq + 1, m.uid, joined(&m.flags), m.modseq);
                }
                continue;
            }
            for flag in &flags {
                if adding {
                    m.flags.insert(flag.clone());
                } else {
                    m.flags.remove(flag);
                }
            }
            highest += 1;
            m.modseq = highest;
            if condstore {
                out += &format!("* {} FETCH (UID {} MODSEQ ({}))\r\n", seq + 1, m.uid, m.modseq);
            }
        }
        server.highest = highest;
        return if failed.is_empty() { out + &format!("{tag} OK Store completed\r\n") } else { out + &format!("{tag} OK [MODIFIED {}] Conditional STORE failed\r\n", failed.join(",")) };
    }
    format!("{tag} BAD Not in this stand-in\r\n")
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
}

const ID: &str = "<m1@friend.example>";

fn in_inbox(uid: u32) -> Marking {
    Marking { place: Some(Place { folder: "INBOX".into(), validity: 3, uid }), message_id: Some(ID.into()) }
}

/// Two devices mark one message in the same instant, their flags read
/// together before either stores: one mark is made, the other device finds
/// it and sends nothing. With a server that tells the flags of the store
/// that failed (RFC 7162's recommendation) too, whose untagged FETCH looks
/// like a success's. A device that comes later (a takeover) finds the mark.
/// The mark is a keyword of Sioul's own, never `\Answered`.
#[test]
fn two_devices_racing_on_one_message_answer_once() {
    for tells_failed in [true, false] {
        let stand_in = StandIn::start(Server::inbox(true, tells_failed, vec![kept(7, ID)]));
        stand_in.race(2);
        let marking = in_inbox(7);
        let (a, b) = runtime().block_on(async { tokio::join!(stand_in.mark_now(&marking), stand_in.mark_now(&marking)) });
        stand_in.calm();
        let marks = [a, b];
        assert_eq!(marks.iter().filter(|m| **m == Mark::Won).count(), 1, "one device marks it (the server tells failed stores: {tells_failed}): {marks:?}");
        assert_eq!(marks.iter().filter(|m| **m == Mark::Taken).count(), 1, "{marks:?}");
        let flags = stand_in.server.lock().unwrap().flags("INBOX", 7);
        assert!(flags.contains(rules::REPLIED) && !flags.contains("\\Answered"), "{flags:?}");
        let heard = stand_in.heard();
        assert_eq!(heard.iter().filter(|l| l.contains("(UNCHANGEDSINCE 1) +FLAGS.SILENT ($SioulReplied)")).count(), 2, "both stores conditional: {heard:?}");
        assert_eq!(stand_in.mark(&marking), Mark::Taken, "a device that takes the reply over later");
    }
}

/// Without CONDSTORE, or in a folder that keeps no mod-sequences
/// (NOMODSEQ): the flags are read, then the mark added, never
/// UNCHANGEDSINCE. A device after the first finds the mark. Two devices
/// that read the flags in the same instant both mark it, and both would
/// send: the window docs/rules.md and `replymark` say, which a takeover
/// (45 minutes at least after the claim it takes over) never comes near.
#[test]
fn without_condstore_the_flags_are_read_then_the_mark_added() {
    for (condstore, modseqs) in [(false, true), (true, false)] {
        let mut server = Server::inbox(condstore, true, vec![kept(7, ID)]);
        server.folders.get_mut("INBOX").unwrap().modseqs = modseqs;
        let stand_in = StandIn::start(server);
        assert_eq!(stand_in.mark(&in_inbox(7)), Mark::Won, "condstore {condstore}, modseqs {modseqs}");
        assert_eq!(stand_in.mark(&in_inbox(7)), Mark::Taken, "condstore {condstore}, modseqs {modseqs}");
        let heard = stand_in.heard();
        assert!(!heard.iter().any(|l| l.contains("UNCHANGEDSINCE")) && heard.iter().any(|l| l.contains("UID STORE 7 +FLAGS.SILENT ($SioulReplied)")), "{heard:?}");
        assert_eq!(heard.iter().any(|l| l.contains("(CONDSTORE)")), condstore, "{heard:?}");
    }
    let stand_in = StandIn::start(Server::inbox(false, false, vec![kept(7, ID)]));
    stand_in.race(2);
    let (first, second) = (in_inbox(7), in_inbox(7));
    let (a, b) = runtime().block_on(async { tokio::join!(stand_in.mark_now(&first), stand_in.mark_now(&second)) });
    stand_in.calm();
    assert_eq!([a, b], [Mark::Won, Mark::Won], "the documented window of a server without CONDSTORE");
}

/// The message is looked for where it was last known, then in INBOX, by
/// its place and by its Message-ID: moved by a rule without COPYUID,
/// renumbered, kept twice (the lowest UID is marked, a mark on either
/// counts). Not found: nothing to mark. A folder without keywords: nothing
/// can be marked. A Message-ID a quoted string cannot carry is not searched.
#[test]
fn a_message_is_found_where_it_went_or_said_missing() {
    let banque = "INBOX.Banque";
    let mut server = Server::inbox(true, true, vec![kept(7, "<other@friend.example>"), kept(12, ID)]);
    // Renumbered since the fetch: the inbox's UIDVALIDITY is 4 now, the message's UID 12, its old UID another's.
    server.folders.get_mut("INBOX").unwrap().validity = 4;
    server.folders.insert(banque.to_string(), Folder::of(9, vec![kept(2, "<moved@friend.example>"), kept(3, "<twice@friend.example>"), kept(5, "<twice@friend.example>")]));
    server.folders.insert("Plain".to_string(), Folder { keywords: false, ..Folder::of(2, vec![kept(1, "<plain@friend.example>")]) });
    let stand_in = StandIn::start(server);
    assert_eq!(stand_in.mark(&in_inbox(7)), Mark::Won, "found by its Message-ID");
    assert!(stand_in.server.lock().unwrap().flags("INBOX", 12).contains(rules::REPLIED));
    assert!(!stand_in.server.lock().unwrap().flags("INBOX", 7).contains(rules::REPLIED), "the UID it had before is another message's now");
    let moved = |id: &str| Marking { place: Some(Place { folder: banque.into(), validity: 0, uid: 0 }), message_id: Some(id.into()) };
    assert_eq!(stand_in.mark(&moved("<moved@friend.example>")), Mark::Won, "moved by a rule, the server not saying where");
    assert_eq!(stand_in.mark(&moved("<twice@friend.example>")), Mark::Won);
    let banque_flags = |uid| stand_in.server.lock().unwrap().flags(banque, uid);
    assert!(banque_flags(3).contains(rules::REPLIED) && !banque_flags(5).contains(rules::REPLIED), "the lowest of two copies");
    // A device that knows only the other copy's place finds the mark on the first.
    let other_copy = Marking { place: Some(Place { folder: banque.into(), validity: 9, uid: 5 }), message_id: Some("<twice@friend.example>".into()) };
    assert_eq!(stand_in.mark(&other_copy), Mark::Taken);
    // Its folder gone: looked for in INBOX.
    let gone = Marking { place: Some(Place { folder: "Old".into(), validity: 1, uid: 1 }), message_id: Some("<other@friend.example>".into()) };
    assert_eq!(stand_in.mark(&gone), Mark::Won);
    assert_eq!(stand_in.mark(&Marking { place: None, message_id: Some("<nowhere@friend.example>".into()) }), Mark::Missing, "deleted, or moved by hand elsewhere");
    assert_eq!(stand_in.mark(&Marking::default()), Mark::Missing, "no place, no Message-ID");
    let plain = Marking { place: Some(Place { folder: "Plain".into(), validity: 2, uid: 1 }), message_id: None };
    assert_eq!(stand_in.mark(&plain), Mark::Unkept);
    assert_eq!(search_of("<a\"b\\c@friend.example>").as_deref(), Some("HEADER Message-ID \"<a\\\"b\\\\c@friend.example>\""));
    assert_eq!(search_of("<é@friend.example>"), None);
    assert_eq!(search_of("<a\r\nb@friend.example>"), None);
}

/// A store refused because someone changed the message meanwhile (read it
/// on another device) is read again and tried again on its new
/// mod-sequence; refused every time, the reply does not go, and nothing is
/// marked.
#[test]
fn a_change_meanwhile_is_read_again_and_tried_again() {
    let mut server = Server::inbox(true, true, vec![kept(7, ID)]);
    server.changed_before = 1;
    let stand_in = StandIn::start(server);
    assert_eq!(stand_in.mark(&in_inbox(7)), Mark::Won);
    assert_eq!(stand_in.heard().iter().filter(|l| l.contains("UNCHANGEDSINCE")).count(), 2, "tried again once");
    let mut server = Server::inbox(true, true, vec![kept(7, ID)]);
    server.changed_before = TRIES;
    let stand_in = StandIn::start(server);
    assert!(matches!(stand_in.mark(&in_inbox(7)), Mark::Failed(SyncError::Server(_))));
    assert!(!stand_in.server.lock().unwrap().flags("INBOX", 7).contains(rules::REPLIED));
}

/// Whether a tagged answer says a store failed (RFC 7162's MODIFIED code).
#[test]
fn modified_reads_the_tagged_answer() {
    assert!(mailbox::modified("[MODIFIED 7] Conditional STORE failed", 7));
    assert!(mailbox::modified("[MODIFIED 3,5:9] Conditional STORE failed", 7));
    assert!(!mailbox::modified("[MODIFIED 3,8:9] Conditional STORE failed", 7));
    assert!(!mailbox::modified("Store completed", 7));
    assert!(mailbox::modified("[modified 1:*]", 7));
    assert!(mailbox::modified("[MODIFIED x] unreadable", 7), "a set it cannot read counts as failed");
}

/// The mark seen by a Sioul that does not know it: its copies keep no
/// letter for it (`maildir::KEYWORDS`), so the message reads and files as
/// before; its filters look for `$SioulFiltered` alone (`filters::claimed`,
/// unchanged there): a message marked only as answered is filtered as any,
/// and one marked by another device's filters too stays that device's.
#[test]
fn the_mark_is_harmless_to_an_older_device() {
    assert_eq!(sioul_core::maildir::keyword_letter(rules::REPLIED), None);
    let mut answered = kept(7, ID);
    answered.flags.insert(rules::REPLIED.to_string());
    let mut both = kept(8, "<m2@friend.example>");
    both.flags.extend([rules::REPLIED.to_string(), rules::FILTERED.to_string()]);
    let stand_in = StandIn::start(Server::inbox(true, true, vec![answered, both]));
    let job = |name: &str| crate::filters::Job { file: std::path::PathBuf::from(name), plan: rules::Plan::default(), again: false, claimed_since: None };
    let mut done = crate::filters::Done::default();
    let mine = runtime().block_on(async {
        let mut session = stand_in.session().await;
        imap::within(COMMAND, session.select_condstore("INBOX")).await.unwrap().unwrap();
        let mine = crate::filters::claimed(&mut session, vec![(7, job("answered")), (8, job("both"))], true, true, &mut done).await.unwrap();
        let _ = session.logout().await;
        mine
    });
    assert_eq!(mine.iter().map(|(uid, _)| *uid).collect::<Vec<_>>(), [7], "filtered as any message");
    assert_eq!(done.elsewhere.len(), 1, "{done:?}");
    let flags = stand_in.server.lock().unwrap().flags("INBOX", 7);
    assert!(flags.contains(rules::FILTERED) && flags.contains(rules::REPLIED), "{flags:?}");
}

/// The filters' own claim, `$SioulFiltered`, on a server that tells the
/// flags of a conditional store that failed (RFC 7162's recommendation):
/// of two devices reading one message's flags in the same instant, one
/// acts and the other leaves it. Until 13 December 2026 the claim read the
/// untagged FETCH of the failed store as its own success, and both acted.
#[test]
fn filters_claim_a_message_once_whatever_the_server_tells() {
    let stand_in = StandIn::start(Server::inbox(true, true, vec![kept(7, ID)]));
    stand_in.race(2);
    let stand_in = &stand_in;
    let device = move || async move {
        let mut session = stand_in.session().await;
        imap::within(COMMAND, session.select_condstore("INBOX")).await.unwrap().unwrap();
        let job = crate::filters::Job { file: std::path::PathBuf::from("m1"), plan: rules::Plan::default(), again: false, claimed_since: None };
        let mut done = crate::filters::Done::default();
        let mine = crate::filters::claimed(&mut session, vec![(7, job)], true, true, &mut done).await.unwrap();
        let _ = session.logout().await;
        (mine.len(), done.elsewhere.len())
    };
    let (a, b) = runtime().block_on(async { tokio::join!(device(), device()) });
    stand_in.calm();
    let mut both = [a, b];
    both.sort_unstable();
    assert_eq!(both, [(0, 1), (1, 0)], "one device acts, the other leaves it");
}
