// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A folder's pass against a server that refuses, or that closes the
//! connection, in the middle: nothing here goes, nothing is passed over.

use super::*;
use crate::asked::tests::{Says, run, session};
use std::sync::{Arc, Mutex};

/// What the server holds, and what it does wrong.
#[derive(Default, Clone)]
struct Server {
    holds: BTreeSet<u32>,
    /// It says NO to a FETCH of a message's text that names one of these, after those before it.
    unreadable: BTreeSet<u32>,
    /// It closes the connection there instead.
    cuts: Option<u32>,
    /// Words of the commands it says NO to.
    refuses: Vec<&'static str>,
}

impl Server {
    fn holding(uids: impl IntoIterator<Item = u32>) -> Server {
        Server { holds: uids.into_iter().collect(), ..Server::default() }
    }

    fn named(&self, set: &str) -> Vec<u32> {
        let newest = self.holds.last().copied().unwrap_or(0);
        let mut named = BTreeSet::new();
        for part in set.split(',') {
            let (from, to) = part.split_once(':').unwrap_or((part, part));
            let from: u32 = from.parse().unwrap();
            let to = if to == "*" { newest } else { to.parse().unwrap() };
            named.extend(self.holds.range(from.min(to)..=to.max(from)));
        }
        named.into_iter().collect()
    }

    fn says(&self, command: &str) -> Says {
        if self.refuses.iter().any(|word| command.contains(word)) {
            return Says::No(String::new());
        }
        if command.starts_with("EXAMINE") {
            let next = self.holds.last().map_or(1, |uid| uid + 1);
            return Says::Ok(format!("* {} EXISTS\r\n* 0 RECENT\r\n* FLAGS ()\r\n* OK [UIDVALIDITY 7] v\r\n* OK [UIDNEXT {next}] n\r\n", self.holds.len()));
        }
        if let Some(query) = command.strip_prefix("UID SEARCH ") {
            let found: Vec<u32> = query.strip_prefix("UID ").map_or_else(|| self.holds.iter().copied().collect(), |set| self.named(set));
            return Says::Ok(format!("* SEARCH{}\r\n", found.iter().map(|uid| format!(" {uid}")).collect::<String>()));
        }
        let Some((set, query)) = command.strip_prefix("UID FETCH ").and_then(|c| c.split_once(' ')) else { return Says::No(String::new()) };
        let mut said = String::new();
        for uid in self.named(set) {
            if query.contains("BODY.PEEK[]") {
                if self.cuts == Some(uid) {
                    return Says::Closes(said);
                }
                if self.unreadable.contains(&uid) {
                    return Says::No(said);
                }
                let text = format!("Subject: {uid}\r\n\r\nText.\r\n");
                said += &format!("* 1 FETCH (UID {uid} FLAGS (\\Seen) INTERNALDATE \"05-Dec-2026 09:08:07 +0000\" BODY[] {{{}}}\r\n{text})\r\n", text.len());
            } else {
                said += &format!("* 1 FETCH (UID {uid} FLAGS (\\Seen) RFC822.SIZE 20)\r\n");
            }
        }
        Says::Ok(said)
    }
}

/// An account of its own, and its folder here.
struct Bench {
    account: Account,
    root: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Bench {
        crate::dav::stand_in::home();
        let id = format!("refused-{name}-{}", std::process::id());
        let root = state_dir().join(&id);
        let mut account = Account::imap(&id, "me@example.org", "localhost", 993, sioul_core::config::Security::Tls, None);
        account.maildir = Some(root.display().to_string());
        Bench { account, root }
    }

    /// One whole pass of the inbox on a new connection.
    fn pass(&self, server: &Server) -> Result<Report, SyncError> {
        self.heard(server).0
    }

    fn heard(&self, server: &Server) -> (Result<Report, SyncError>, Vec<String>) {
        let server = server.clone();
        run(async {
            let (mut open, heard): (_, Arc<Mutex<Vec<String>>>) = session(move |command| server.says(command)).await;
            let report = fetch_folder(&mut open, &self.account, &folders::folder(INBOX, None, None), true).await;
            let heard = heard.lock().unwrap().clone();
            (report, heard)
        })
    }

    fn here(&self) -> Vec<u32> {
        local_uids(&self.root, 7).into_iter().collect()
    }

    fn path(&self) -> PathBuf {
        state_dir().join("sync").join(format!("{}.toml", self.account.id))
    }

    fn state(&self) -> FolderState {
        SyncState::load(&self.path()).folders[INBOX]
    }

    /// Every message the connection was cut at, as if it were `seconds` ago.
    fn age(&self, seconds: i64) {
        let mut state = SyncState::load(&self.path());
        for stopped in &mut state.stopped {
            stopped.at -= seconds;
        }
        state.save(&self.path()).unwrap();
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// One message the server cannot read holds back no other, and is asked for again until it comes.
#[test]
fn a_message_refused_is_asked_for_again() {
    let bench = Bench::new("one");
    let mut server = Server::holding(1..=60);
    server.unreadable = [10].into();
    let report = bench.pass(&server).unwrap();
    let but_ten: Vec<u32> = (1..=60).filter(|uid| *uid != 10).collect();
    assert_eq!((report.new.len(), bench.here()), (59, but_ten.clone()));
    assert_eq!(bench.state().last_uid, 9, "never past it");
    server.holds.insert(61);
    assert_eq!(bench.pass(&server).unwrap().new.len(), 1, "the mail that comes since");
    assert!(!bench.state().everything);
    server.unreadable.clear();
    assert_eq!(bench.pass(&server).unwrap().new.len(), 1);
    assert_eq!(bench.state().last_uid, 61);
    assert_eq!(bench.here(), (1..=61).collect::<Vec<u32>>());
    bench.pass(&server).unwrap();
    assert!(bench.state().everything && bench.state().sure);
}

/// Every command refused, one at a time: what is here stays, and nothing is marked as fetched.
#[test]
fn a_refusal_takes_nothing_away() {
    let bench = Bench::new("each");
    let mut server = Server::holding(1..=5);
    bench.pass(&server).unwrap();
    server.holds.insert(6);
    server.refuses = vec!["UID SEARCH UID"];
    assert!(matches!(bench.pass(&server), Err(SyncError::Server(_))));
    assert_eq!((bench.here().len(), bench.state().last_uid), (5, 5));
    server.refuses = vec!["BODY.PEEK[]"];
    bench.pass(&server).unwrap();
    assert_eq!((bench.here().len(), bench.state().last_uid), (5, 5), "one alone refused: the pass goes on");
    server.refuses = vec!["(UID FLAGS)", "UID SEARCH ALL"];
    let report = bench.pass(&server).unwrap();
    assert_eq!((report.new.len(), bench.here().len()), (1, 6), "the new mail said, though the looks were refused");
    assert!(!bench.state().everything);
    // Said gone by the server's own OK, and only then.
    server.refuses.clear();
    server.holds.remove(&3);
    bench.pass(&server).unwrap();
    assert_eq!(bench.here(), [1, 2, 4, 5, 6]);
    assert!(bench.state().everything);
}

/// The older mail refused, then a folder a version before marked whole by mistake: both looked at again.
#[test]
fn older_mail_refused_is_not_everything() {
    let bench = Bench::new("older");
    let mut server = Server::holding([40]);
    bench.pass(&server).unwrap();
    server.holds.extend(1..=5);
    server.unreadable = [2].into();
    bench.pass(&server).unwrap();
    assert_eq!(bench.here(), [1, 3, 4, 5, 40]);
    assert!(!bench.state().everything);
    let mut state = SyncState::load(&bench.path());
    let folder = state.folders.get_mut(INBOX).unwrap();
    (folder.everything, folder.sure) = (true, false);
    state.save(&bench.path()).unwrap();
    assert!(matches!(kept(&bench.account, INBOX), Kept::Since(_)));
    server.unreadable.clear();
    bench.pass(&server).unwrap();
    assert_eq!(bench.here(), [1, 2, 3, 4, 5, 40]);
    assert_eq!(kept(&bench.account, INBOX), Kept::Everything);
    let (_, heard) = bench.heard(&server);
    assert!(!heard.iter().any(|c| c == "UID SEARCH ALL"), "whole for good: {heard:?}");
}

/// A server that closes the connection at a message: what came before is kept, and from the third
/// time the others go first.
#[test]
fn a_message_that_cuts_the_connection_waits() {
    let bench = Bench::new("cut");
    let mut server = Server::holding(1..=8);
    server.cuts = Some(4);
    for round in 1..=3 {
        assert!(matches!(bench.pass(&server), Err(SyncError::Network(_))), "round {round}");
        assert_eq!((bench.here(), bench.state().last_uid), (vec![1, 2, 3], 3), "round {round}");
    }
    bench.pass(&server).unwrap();
    assert_eq!((bench.here(), bench.state().last_uid), (vec![1, 2, 3, 5, 6, 7, 8], 3));
    assert!(!bench.state().everything);
    server.cuts = None;
    bench.pass(&server).unwrap();
    assert_eq!(bench.here().len(), 7, "not asked yet");
    bench.age(600);
    bench.pass(&server).unwrap();
    assert_eq!((bench.here().len(), bench.state().last_uid), (8, 8));
    assert!(SyncState::load(&bench.path()).stopped.is_empty());
    // Its wait grows, a day at most; a clock set back asks at once.
    let stopped = |times, at| Stopped { folder: INBOX.into(), validity: 7, uid: 4, times, at };
    assert!(!stopped(2, 1000).waits(1000) && stopped(3, 1000).waits(1479) && !stopped(3, 1000).waits(1480));
    assert!(stopped(400, 0).waits(86_399) && !stopped(400, 0).waits(86_400) && !stopped(9, 1000).waits(999));
}

/// Mail here already after a stop, newer than some that is not: the one missing is not passed over.
#[test]
fn a_stop_never_passes_over_a_message() {
    let bench = Bench::new("stop");
    let mut server = Server::holding(1..=120);
    // The third batch cut; meanwhile a newer message put here by a move.
    server.cuts = Some(101);
    let raw = b"Subject: moved\r\n\r\nText.\r\n";
    maildir::store(&bench.root, &Fetched { origin: ImapOrigin { validity: 7, uid: 119 }, flags: String::new(), received: None, raw }).unwrap();
    assert!(bench.pass(&server).is_err());
    assert_eq!(bench.state().last_uid, 100);
    server.cuts = None;
    bench.pass(&server).unwrap();
    assert_eq!((bench.here().len(), bench.state().last_uid), (120, 120));
}
