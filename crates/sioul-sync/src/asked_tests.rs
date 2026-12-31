// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What is read as done, against a server that answers what the test says:
//! a refusal, a partial answer, a connection closed cleanly in the middle.

use super::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

/// What the server does with a command.
pub(crate) enum Says {
    /// These lines, then the tagged OK.
    Ok(String),
    /// These lines, then a tagged NO.
    No(String),
    /// These lines, then a clean close.
    Closes(String),
}

/// A session with a server that answers each command by `answers`, given its words after the tag;
/// and every command it heard.
pub(crate) async fn session(answers: impl Fn(&str) -> Says + Send + 'static) -> (Session<DuplexStream>, Arc<Mutex<Vec<String>>>) {
    let (here, there) = tokio::io::duplex(1 << 20);
    let heard = Arc::new(Mutex::new(Vec::new()));
    let hearing = Arc::clone(&heard);
    tokio::spawn(async move {
        let (read, mut write) = tokio::io::split(there);
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"* OK ready\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            let (tag, command) = line.split_once(' ').unwrap_or((&line, ""));
            if command.starts_with("LOGIN") {
                write.write_all(format!("{tag} OK in\r\n").as_bytes()).await.unwrap();
                continue;
            }
            hearing.lock().unwrap().push(command.to_string());
            let (text, end) = match answers(command) {
                Says::Ok(text) => (text, Some("OK done")),
                Says::No(text) => (text, Some("NO [UNAVAILABLE] not now")),
                Says::Closes(text) => (text, None),
            };
            write.write_all(text.as_bytes()).await.unwrap();
            match end {
                Some(end) => write.write_all(format!("{tag} {end}\r\n").as_bytes()).await.unwrap(),
                None => {
                    let _ = write.shutdown().await;
                    return;
                }
            }
        }
    });
    let mut client = async_imap::Client::new(here);
    client.read_response().await.unwrap();
    (client.login("me", "x").await.map_err(|(e, _)| e).unwrap(), heard)
}

pub(crate) fn run<F: Future>(work: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(work)
}

/// Every command on every kind of end: only the server's own OK is one.
#[test]
fn a_refusal_or_a_close_is_never_an_answer() {
    const ALL: &str = "* SEARCH 4 7\r\n* 1 FETCH (UID 4 FLAGS (\\Seen))\r\n* LIST () \"/\" INBOX\r\n";
    run(async {
        let all = async |answers: fn(&str) -> Says| {
            let mut ends: Vec<Result<usize, SyncError>> = Vec::new();
            ends.push(search(&mut session(answers).await.0, "ALL").await.map(|f| f.len()));
            ends.push(held(&mut session(answers).await.0, "4,7").await.map(|f| f.len()));
            ends.push(list(&mut session(answers).await.0).await.map(|f| f.len()));
            ends.push(store(&mut session(answers).await.0, "4", "+FLAGS.SILENT (\\Seen)").await.map(|()| 0));
            ends.push(expunge(&mut session(answers).await.0, "4").await.map(|()| 0));
            let (mut open, _) = session(answers).await;
            let mut messages = fetch(&mut open, "4,7", "(UID FLAGS)");
            assert_eq!(messages.next().await.unwrap().and_then(|m| m.uid), Some(4), "what came before the end is given");
            ends.push(messages.next().await.map(|m| usize::from(m.is_some())));
            ends
        };
        assert_eq!(all(|_| Says::Ok(ALL.into())).await.into_iter().map(Result::unwrap).collect::<Vec<_>>(), [2, 2, 1, 0, 0, 0]);
        assert!(all(|_| Says::No(ALL.into())).await.iter().all(|end| matches!(end, Err(SyncError::Server(_)))));
        assert!(all(|_| Says::Closes(ALL.into())).await.iter().all(|end| matches!(end, Err(SyncError::Network(_)))));
        // The end of the session said first.
        let ends = search(&mut session(|_| Says::Closes("* SEARCH\r\n* BYE restarting\r\n".into())).await.0, "ALL").await;
        assert!(matches!(ends, Err(SyncError::Network(_))), "{ends:?}");
    });
}

/// A long set goes in pieces, all of it, and one piece refused is the whole refused.
#[test]
fn a_long_set_goes_in_pieces() {
    let uids: Vec<String> = (1..6000).map(|n| (n * 2 + 100_000).to_string()).collect();
    let set = uids.join(",");
    let cut = pieces(&set);
    assert!(cut.len() > 5 && cut.iter().all(|p| p.len() <= LONGEST), "{}", cut.len());
    assert_eq!(cut.iter().map(String::as_str).collect::<Vec<_>>().join(","), set);
    assert_eq!(pieces("4"), ["4"]);
    assert!(pieces("").is_empty());
    run(async {
        let (mut open, heard) = session(|_| Says::Ok("* 1 FETCH (UID 4 FLAGS ())\r\n".into())).await;
        let mut messages = fetch(&mut open, &set, "(UID FLAGS)");
        let mut given = 0;
        while messages.next().await.unwrap().is_some() {
            given += 1;
        }
        assert_eq!((given, heard.lock().unwrap().len()), (cut.len(), cut.len()));
        let last = uids.last().unwrap().clone();
        let (mut open, _) = session(move |command| if command.contains(&last) { Says::No("".into()) } else { Says::Ok("* SEARCH 5\r\n".into()) }).await;
        assert!(held(&mut open, &set).await.is_err());
    });
}

/// What a message's data says, as async-imap read it before.
#[test]
fn a_message_s_data_is_read() {
    run(async {
        let (mut open, _) = session(|_| Says::Ok("* 3 FETCH (UID 9 RFC822.SIZE 512 MODSEQ (77) FLAGS (\\Seen $Junk) INTERNALDATE \" 5-Dec-2026 09:08:07 +0100\" BODY[HEADER] {15}\r\nSubject: Un\r\n\r\n BODY[] {5}\r\nhello)\r\n".into())).await;
        let mut messages = fetch(&mut open, "9", "(ALL)");
        let one = messages.next().await.unwrap().unwrap();
        assert_eq!((one.uid, one.size, one.modseq), (Some(9), Some(512), Some(77)));
        assert_eq!(one.received, Some("2026-12-05T08:08:07Z".parse::<jiff::Timestamp>().unwrap().as_second()));
        assert_eq!(one.flags().count(), 2);
        assert_eq!((one.header.as_deref(), one.body.as_deref()), (Some(&b"Subject: Un\r\n\r\n"[..]), Some(&b"hello"[..])));
        assert!(messages.next().await.unwrap().is_none());
    });
}

/// No other file calls async-imap's own commands, whose refusals read as answers.
#[test]
fn no_command_goes_around() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(folder).unwrap().filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".rs") || name.starts_with("asked") {
            continue;
        }
        let text = std::fs::read_to_string(entry.path()).unwrap();
        for call in [".uid_fetch(", ".uid_search(", ".uid_store(", ".uid_expunge(", ".uid_mv(", ".uid_copy(", ".list(Some(", ".lsub("] {
            assert!(!text.contains(call), "{name} calls async-imap's {call}: asked.rs has its own");
        }
    }
}
