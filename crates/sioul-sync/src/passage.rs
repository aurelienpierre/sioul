// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the doors that are not HTTP write in the connection log
//! (`sioul_core::connections`, docs/connections.md): a session with a mail
//! server, its bytes counted as they pass (`Passage`), and a failure of
//! Sioul's own words as the log's reasons (`why`).

use crate::SyncError;
use sioul_core::connections::{Line, Log};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// A failure as the log says it: its reason (`connections::ERRORS`), and
/// the server's words or the library's.
pub(crate) fn why(e: &SyncError) -> (&'static str, String) {
    let detail = e.detail().to_string();
    match e {
        SyncError::Network(d) if d.contains("no answer within") || d.contains("timed out") => ("timeout", String::new()),
        SyncError::Network(d) if d.contains("lookup address") || d.contains("nodename") => ("dns", String::new()),
        SyncError::Network(d) if d.contains("refused") => ("refused", String::new()),
        SyncError::Network(_) => ("network", detail),
        SyncError::Tls(_) | SyncError::TlsName { .. } => ("tls", detail),
        SyncError::Login(_) | SyncError::AppPassword(..) => ("login", detail),
        SyncError::Wait { status, .. } if *status > 0 => ("status", String::new()),
        SyncError::Wait { .. } | SyncError::NoPassword | SyncError::NoServer | SyncError::Keyring(_) | SyncError::Elsewhere(_) | SyncError::Said(..) => ("not-sent", String::new()),
        _ => ("server", detail),
    }
}

/// A sign-in page opened in the browser, once it came back or was given up:
/// its server's name, never the address, which holds the login. What the
/// page loads there is the browser's.
pub(crate) fn page<T>(url: &str, login: &str, opened: Instant, came: &Result<T, SyncError>) {
    let line = Line::new("sign-in-page").of(login).asked("browser").at_host(url).since(opened);
    Log::here().write(match came {
        Err(SyncError::Message(said)) if said == "google-timeout" => line.failed("timeout", "", &[]),
        Err(SyncError::Said(said, _)) if *said == crate::microsoft::TIMEOUT || *said == crate::yahoo::TIMEOUT => line.failed("timeout", "", &[]),
        Err(SyncError::Login(_)) => line.failed("login", "", &[]),
        _ => line,
    });
}

/// Sessions with one mail server: a line when they end, or sooner
/// (`arrived`), once signed in. Every clone writes the same.
#[derive(Clone, Debug)]
pub struct Passage(Arc<Passing>);

#[derive(Debug)]
struct Passing {
    line: Line,
    up: AtomicU64,
    down: AtomicU64,
    signed_in: AtomicBool,
    since: Mutex<(i64, Instant)>,
}

impl Passage {
    /// To `host`, for `login`: nothing written until it is signed in, or failed.
    pub(crate) fn begin(part: &str, host: &str, login: &str) -> Passage {
        let line = Line::new(part).of(login).at_host(host).asked("IMAP");
        let since = Mutex::new((line.at, Instant::now()));
        Passage(Arc::new(Passing { line, up: AtomicU64::new(0), down: AtomicU64::new(0), signed_in: AtomicBool::new(false), since }))
    }

    /// Signed in: what passes from now on has its line.
    pub(crate) fn signed_in(&self) {
        self.0.signed_in.store(true, Ordering::Relaxed);
    }

    /// The sign-in did not go through; `secrets` never in its line.
    pub(crate) fn failed(&self, e: &SyncError, secrets: &[String]) {
        let (err, detail) = why(e);
        Log::here().write(self.0.line.clone().since(self.0.since.lock().unwrap_or_else(PoisonError::into_inner).1).failed(err, &detail, secrets));
    }

    /// What passed until now, said in a session that goes on (new mail came).
    pub(crate) fn arrived(&self) {
        self.0.write();
    }
}

impl Passing {
    fn write(&self) {
        if !self.signed_in.load(Ordering::Relaxed) {
            return;
        }
        let (up, down) = (self.up.swap(0, Ordering::Relaxed), self.down.swap(0, Ordering::Relaxed));
        if up + down == 0 {
            return;
        }
        let (at, started) = std::mem::replace(&mut *self.since.lock().unwrap_or_else(PoisonError::into_inner), (sioul_core::connections::now(), Instant::now()));
        Log::here().write(Line { at, up, down, ..self.line.clone().since(started) });
    }
}

impl Drop for Passing {
    fn drop(&mut self) {
        self.write();
    }
}

/// A connection whose bytes are counted in its passage.
#[derive(Debug)]
pub struct Counted<T> {
    stream: T,
    passage: Passage,
}

impl<T> Counted<T> {
    pub(crate) fn new(stream: T, passage: &Passage) -> Counted<T> {
        Counted { stream, passage: passage.clone() }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Counted<T> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        ready!(Pin::new(&mut self.stream).poll_read(cx, buf))?;
        self.passage.0.down.fetch_add((buf.filled().len() - before) as u64, Ordering::Relaxed);
        Poll::Ready(Ok(()))
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Counted<T> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        let n = ready!(Pin::new(&mut self.stream).poll_write(cx, buf))?;
        self.passage.0.up.fetch_add(n as u64, Ordering::Relaxed);
        Poll::Ready(Ok(n))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
