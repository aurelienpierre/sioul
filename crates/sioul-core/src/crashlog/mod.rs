// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A crash log on every system (docs/crash-log.md): when Sioul stops on an
//! error, a plain text report in the state folder's `log`, named calmly at
//! the next start, so that nobody needs the system's event viewer or logcat.
//!
//! While Sioul runs, a short journal beside it (`log/running.txt`) holds
//! Sioul's version, the system, the page in view and the step, Qt's last
//! messages, and the error once there is one: a Rust panic (its hook), Qt's
//! fatal message (the window's handler, cpp/crashlog.cpp), a signal on Linux,
//! macOS and Android (SIGSEGV, SIGBUS, SIGFPE, SIGILL, SIGABRT), Windows'
//! unhandled exception and the C runtime's abort. A signal's or an
//! exception's handler only appends one line, written beforehand, at the
//! journal's end. Every line is cleared before it is kept (`scrub`): no
//! message, address or name ever reaches the disk.
//!
//! At the next start (`Recorder::begin`), a journal still there means the
//! last Sioul did not close: with an error in it, it becomes a report,
//! `log/crash-<when>.txt`, which the window names; without one (the system
//! ended it, the power went), it goes silently. A Sioul that met an error
//! and went on keeps its report too when it closes, unnamed. Five reports at
//! most, 64 KB each.
//!
//! The one process-wide state here: the recorder a crash handler reaches
//! (`arm`), since the system calls those with no way to hand them anything.

mod report;
mod scrub;

pub use report::{Journal, MOST_BYTES};
pub use scrub::{LINE_MOST, Scrubber};

use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError, mpsc};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// The state folder's folder of logs, plain text by rule (`sealed::files::stays_plain`).
pub const FOLDER: &str = "log";
/// The journal of the Sioul running.
pub const LIVE: &str = "running.txt";
/// The reports kept, the newest.
pub const KEPT: usize = 5;
/// Qt's messages written at most this often; the error, the page and the step at once.
const GAP: Duration = Duration::from_millis(100);
/// Qt's levels (QtMsgType): debug 0, warning 1, critical 2, fatal 3, info 4.
pub const QT_FATAL: i32 = 3;
/// No descriptor or handle: a crash handler writes nothing.
const NONE: i64 = -1;

/// The crash log's folder of this profile.
pub fn folder() -> PathBuf {
    crate::config::state_dir().join(FOLDER)
}

/// The clearing of this profile: Sioul's four folders and the home by their
/// names, the account's name.
pub fn scrubber() -> Scrubber {
    scrubber_of(true)
}

/// The same for the system's own log (`logline`), the account's name taken
/// only as the system says it: on a phone the home's folder is `files`, a word
/// the measures use.
pub fn log_scrubber() -> Scrubber {
    scrubber_of(false)
}

fn scrubber_of(by_home: bool) -> Scrubber {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let user = ["USER", "USERNAME", "LOGNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .or_else(|| home.as_ref().filter(|_| by_home).and_then(|h| h.file_name()).map(|n| n.to_string_lossy().into_owned()));
    let folders = [(crate::config::config_dir(), "<config>"), (crate::config::data_dir(), "<data>"), (crate::config::state_dir(), "<state>"), (crate::config::cache_dir(), "<cache>")];
    let mut places: Vec<(&Path, &'static str)> = folders.iter().map(|(p, n)| (p.as_path(), *n)).collect();
    if let Some(home) = &home {
        places.push((home.as_path(), "~"));
    }
    Scrubber::new(&places, user.as_deref())
}

/// What a running Sioul keeps of itself, for the report of a stop.
pub struct Recorder {
    folder: PathBuf,
    scrub: Scrubber,
    inner: Mutex<Inner>,
    /// The journal's descriptor (Unix) or handle (Windows), for a crash handler; `NONE` once closed.
    raw: AtomicI64,
    /// The journal's length, where a crash handler appends.
    length: AtomicU64,
    /// Wakes the journal's own writer (`write_behind`): the page in view and
    /// Qt's messages are written by it, never on the thread that says them
    /// (the window's: the rule of 15 December 2026, every I/O on a thread of
    /// its own). None once its thread could not start: written at once.
    wake: Option<mpsc::Sender<()>>,
}

struct Inner {
    journal: Journal,
    file: Option<crate::files::File>,
    saved: Option<Instant>,
    /// Changed since it was last written.
    dirty: bool,
    /// The thread that last wrote it (tests).
    #[cfg(test)]
    saved_by: String,
}

impl Recorder {
    /// A new journal in `folder` (made if missing), after the last one was
    /// taken: the report of the last Sioul's stop when it stopped on an
    /// error, which the window names. Sioul's version as `sioul` says it.
    pub fn begin(folder: &Path, scrub: Scrubber, sioul: &str) -> (Arc<Recorder>, Option<PathBuf>) {
        let _ = crate::files::create_dir_all(folder);
        let last = take_last(folder);
        prune(folder, KEPT);
        let file = crate::files::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(folder.join(LIVE)).ok();
        let raw = file.as_ref().map_or(NONE, raw_of);
        // Sioul's own version, as it is: never cleared (its commit could read as a number).
        let journal = Journal { sioul: sioul.replace(['\t', '\n', '\r'], " "), system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), started: said(&jiff::Timestamp::now()), ..Journal::default() };
        let (wake, wakes) = mpsc::channel();
        let inner = Inner {
            journal,
            file,
            saved: None,
            dirty: false,
            #[cfg(test)]
            saved_by: String::new(),
        };
        let recorder = Arc::new(Recorder { folder: folder.to_path_buf(), scrub, inner: Mutex::new(inner), raw: AtomicI64::new(raw), length: AtomicU64::new(0), wake: Some(wake) });
        recorder.save(&mut recorder.lock());
        let writer = Arc::downgrade(&recorder);
        crate::thread_names::spawn_named("crash-log", move || write_behind(&writer, &wakes));
        (recorder, last)
    }

    /// The journal changed: written by its own thread (`write_behind`), at once when there is none.
    fn later(&self, inner: &mut Inner) {
        inner.dirty = true;
        if !self.wake.as_ref().is_some_and(|wake| wake.send(()).is_ok()) {
            self.save(inner);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The journal written again whole, where a crash handler finds it.
    fn save(&self, inner: &mut Inner) {
        let text = inner.journal.text();
        if let Some(file) = inner.file.as_mut() {
            let written = file.seek(SeekFrom::Start(0)).and_then(|_| file.write_all(text.as_bytes())).and_then(|()| file.set_len(text.len() as u64));
            if written.is_ok() {
                self.length.store(text.len() as u64, Ordering::SeqCst);
            }
        }
        inner.saved = Some(Instant::now());
        inner.dirty = false;
        #[cfg(test)]
        {
            inner.saved_by = std::thread::current().name().unwrap_or_default().to_string();
        }
    }

    /// The page in view, by its id (`ui-mail`), never what it shows: written
    /// by the journal's own thread, never the window's, which says it at each
    /// page shown. A stop within a few milliseconds of a page shown may name
    /// the page before.
    pub fn page(&self, id: &str) {
        let id = self.scrub.line(id);
        let mut inner = self.lock();
        if inner.journal.page != id {
            inner.journal.page = id;
            self.later(&mut inner);
        }
    }

    /// The step of the start or of the work, by its id (`window`, `running`):
    /// written at once, a stop just after it names it (the steps are said by
    /// the program's start and close, before and after the window).
    pub fn step(&self, id: &str) {
        let id = self.scrub.line(id);
        let mut inner = self.lock();
        if inner.journal.step != id {
            inner.journal.step = id;
            self.save(&mut inner);
        }
    }

    /// A message of Qt's (`level` as QtMsgType), cleared; its fatal one is the error too.
    pub fn qt(&self, level: i32, category: &str, text: &str) {
        let words = self.scrub.line(text);
        let line = format!("{} {}: {words}", level_word(level), self.scrub.line(category));
        let mut inner = self.lock();
        inner.journal.push_qt(line);
        if level == QT_FATAL {
            inner.journal.push_error(format!("Qt's fatal message: {words}"));
            self.save(&mut inner);
        } else if inner.saved.is_none_or(|at| at.elapsed() >= GAP) {
            // Said on any thread, the window's most often: written by the journal's own.
            self.later(&mut inner);
        } else {
            inner.dirty = true;
        }
    }

    /// An error that does not stop Sioul by itself, said by the program, cleared.
    pub fn error(&self, words: &str) {
        let line = self.scrub.line(words);
        let mut inner = self.lock();
        inner.journal.push_error(line);
        self.save(&mut inner);
    }

    /// A Rust panic: its thread, its place and its words, cleared, and where
    /// in the code it was (its backtrace, the first panic's).
    pub fn panicked(&self, info: &std::panic::PanicHookInfo<'_>) {
        let payload = info.payload();
        let words = payload.downcast_ref::<&str>().map(|s| (*s).to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no words)".to_string());
        let place = info.location().map_or_else(String::new, |l| format!(" at {}:{}:{}", l.file(), l.line(), l.column()));
        let thread = std::thread::current();
        let head = self.scrub.line(&format!("Rust panic on the thread {}{place}", thread.name().unwrap_or("without a name")));
        let line = format!("{head}: {}", self.scrub.line(&words));
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let places: Vec<String> = report::innermost(&trace).into_iter().map(|l| self.scrub.line(l)).collect();
        // The lock may be held by the thread that panicked (inside this log's own writing):
        // tried a while, never waited on for good.
        for _ in 0..20 {
            let mut inner = match self.inner.try_lock() {
                Ok(inner) => inner,
                Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
            };
            inner.journal.push_error(line);
            if inner.journal.trace.is_empty() {
                inner.journal.trace = places;
            }
            self.save(&mut inner);
            return;
        }
        // Still held: appended where a crash handler would.
        append(self.raw.load(Ordering::SeqCst), &self.length, format!("error\t{line}\n").as_bytes());
    }

    /// Sioul closes as it should: its journal goes, kept as a report only
    /// when it met an error and went on (never named at the next start).
    pub fn finish(&self) {
        // A crash handler writes nothing from now on.
        self.raw.store(NONE, Ordering::SeqCst);
        let mut inner = self.lock();
        inner.file = None;
        if !inner.journal.errors.is_empty() {
            let now = jiff::Timestamp::now();
            let _ = crate::files::write(free_name(&self.folder, &now), inner.journal.report(&said(&now), true));
        }
        let _ = crate::files::remove_file(self.folder.join(LIVE));
        prune(&self.folder, KEPT);
    }

    /// The journal as it holds now.
    pub fn journal(&self) -> Journal {
        self.lock().journal.clone()
    }
}

/// The journal's own writer: woken by each change (`Recorder::later`),
/// it writes the journal whole once for all the wakes waiting, and ends
/// with its recorder.
fn write_behind(recorder: &std::sync::Weak<Recorder>, wakes: &mpsc::Receiver<()>) {
    while wakes.recv().is_ok() {
        while wakes.try_recv().is_ok() {}
        let Some(recorder) = recorder.upgrade() else { return };
        let mut inner = recorder.lock();
        if inner.dirty {
            recorder.save(&mut inner);
        }
    }
}

/// Qt's level in a word.
fn level_word(level: i32) -> &'static str {
    match level {
        0 => "debug",
        1 => "warning",
        2 => "critical",
        3 => "fatal",
        4 => "info",
        _ => "message",
    }
}

/// A time as the report says it, in UTC.
fn said(when: &jiff::Timestamp) -> String {
    when.strftime("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// The last journal taken: its report written when it holds an error, then the journal removed.
fn take_last(folder: &Path) -> Option<PathBuf> {
    let live = folder.join(LIVE);
    let bytes = crate::files::read(&live).ok()?;
    // Its last write, when the error was appended: when Sioul stopped.
    let ended = crate::files::metadata(&live)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| jiff::Timestamp::from_second(i64::try_from(d.as_secs()).unwrap_or(0)).ok())
        .unwrap_or_else(jiff::Timestamp::now);
    let journal = Journal::read(&String::from_utf8_lossy(&bytes));
    let mut named = None;
    if !journal.errors.is_empty() {
        let path = free_name(folder, &ended);
        if crate::files::write(&path, journal.report(&said(&ended), false)).is_ok() {
            named = Some(path);
        }
    }
    let _ = crate::files::remove_file(&live);
    named
}

/// A report's name for `when`, free in `folder`: `crash-20261213-094200.txt`, then `…b.txt`.
fn free_name(folder: &Path, when: &jiff::Timestamp) -> PathBuf {
    let stamp = when.strftime("%Y%m%d-%H%M%S").to_string();
    std::iter::once(String::new())
        .chain(('b'..='z').map(String::from))
        .map(|more| folder.join(format!("crash-{stamp}{more}.txt")))
        .find(|path| !crate::files::exists(path))
        .unwrap_or_else(|| folder.join(format!("crash-{stamp}z.txt")))
}

/// The reports in `folder`, the oldest first.
pub fn reports(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = crate::files::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("crash-") && n.ends_with(".txt")))
        .collect();
    found.sort();
    found
}

/// The newest `keep` reports kept, the others removed.
fn prune(folder: &Path, keep: usize) {
    let all = reports(folder);
    for old in &all[..all.len().saturating_sub(keep)] {
        let _ = crate::files::remove_file(old);
    }
}

/// Each panic told to `recorder` first, then on the error output, cleared
/// (`logline`): Rust's own hook writes its words whole there. Where in the
/// code it was is in the report.
pub fn hook_panics(recorder: Arc<Recorder>) {
    std::panic::set_hook(Box::new(move |info| {
        recorder.panicked(info);
        crate::logline::said(format_args!("thread {} {info}", std::thread::current().name().unwrap_or("unnamed")));
    }));
}

/// The same where no report is kept (a phone's background, the command line): its words cleared.
/// Never over a hook that keeps reports.
pub fn hook_panics_said() {
    if ARMED.get().is_none() {
        std::panic::set_hook(Box::new(|info| crate::logline::said(format_args!("thread {} {info}", std::thread::current().name().unwrap_or("unnamed")))));
    }
}

/// The recorder the crash handlers reach (`arm`).
static ARMED: OnceLock<Arc<Recorder>> = OnceLock::new();

/// The crash handlers of this system given `recorder`: signals on Unix,
/// the unhandled exception and the C runtime's abort on Windows. Once per
/// process; whether this call armed them.
pub fn arm(recorder: &Arc<Recorder>) -> bool {
    if ARMED.set(Arc::clone(recorder)).is_err() {
        return false;
    }
    #[cfg(unix)]
    signals::catch();
    #[cfg(windows)]
    windows::catch();
    true
}

/// `bytes` written at the journal's end through its descriptor or handle,
/// the length moved past them; nothing that allocates or locks, so that a
/// signal's handler may call it.
fn append(raw: i64, length: &AtomicU64, bytes: &[u8]) {
    if raw == NONE {
        return;
    }
    let at = length.fetch_add(bytes.len() as u64, Ordering::SeqCst);
    #[cfg(unix)]
    // SAFETY: pwrite reads `bytes`, alive for the call, and writes to a descriptor of this process; async-signal-safe.
    unsafe {
        libc::pwrite(raw as libc::c_int, bytes.as_ptr().cast(), bytes.len(), at as libc::off_t);
    }
    #[cfg(windows)]
    windows::write_at(raw, at, bytes);
    #[cfg(not(any(unix, windows)))]
    let _ = at;
}

#[cfg(unix)]
fn raw_of(file: &crate::files::File) -> i64 {
    use std::os::unix::io::AsRawFd;
    file.as_plain().map_or(NONE, |f| i64::from(f.as_raw_fd()))
}

#[cfg(windows)]
fn raw_of(file: &crate::files::File) -> i64 {
    use std::os::windows::io::AsRawHandle;
    file.as_plain().map_or(NONE, |f| f.as_raw_handle() as i64)
}

#[cfg(not(any(unix, windows)))]
fn raw_of(_file: &crate::files::File) -> i64 {
    NONE
}

/// Signals on Linux, macOS and Android: the line appended, then the action
/// that was there before (the system's crash report, Android's tombstone,
/// Rust's word on a stack overflow) takes the signal.
#[cfg(unix)]
mod signals {
    use std::sync::OnceLock;

    const CAUGHT: [libc::c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGFPE, libc::SIGILL, libc::SIGABRT];

    /// The actions there before Sioul's, by signal.
    static BEFORE: OnceLock<Vec<(libc::c_int, libc::sigaction)>> = OnceLock::new();

    /// Each signal's line, written beforehand: a handler makes nothing.
    fn line(signal: libc::c_int) -> &'static [u8] {
        match signal {
            libc::SIGSEGV => b"error\tsignal SIGSEGV: a memory fault\n",
            libc::SIGBUS => b"error\tsignal SIGBUS: a memory fault on a mapped file or the bus\n",
            libc::SIGFPE => b"error\tsignal SIGFPE: an arithmetic fault\n",
            libc::SIGILL => b"error\tsignal SIGILL: an instruction the processor refused\n",
            libc::SIGABRT => b"error\tsignal SIGABRT: the program ended itself (abort)\n",
            _ => b"error\ta signal stopped Sioul\n",
        }
    }

    pub(super) fn catch() {
        let mut before = Vec::new();
        for signal in CAUGHT {
            // SAFETY: sigaction structs zeroed then filled, given to sigaction, which reads and writes them alone.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = heard;
                action.sa_sigaction = handler as libc::sighandler_t;
                // On the thread's own signal stack where it has one: a stack overflow is heard too.
                action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
                libc::sigemptyset(&mut action.sa_mask);
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(signal, &action, &mut old) == 0 {
                    before.push((signal, old));
                }
            }
        }
        let _ = BEFORE.set(before);
    }

    extern "C" fn heard(signal: libc::c_int, info: *mut libc::siginfo_t, _context: *mut libc::c_void) {
        if let Some(recorder) = super::ARMED.get() {
            super::append(recorder.raw.load(std::sync::atomic::Ordering::SeqCst), &recorder.length, line(signal));
        }
        let before = BEFORE.get().and_then(|all| all.iter().find(|(s, _)| *s == signal)).map(|(_, a)| *a);
        // SAFETY: async-signal-safe calls alone: sigaction puts back the action before (the default when none was kept), raise sends the signal again.
        unsafe {
            match before {
                Some(action) => libc::sigaction(signal, &action, std::ptr::null_mut()),
                None => {
                    let mut default: libc::sigaction = std::mem::zeroed();
                    default.sa_sigaction = libc::SIG_DFL;
                    libc::sigaction(signal, &default, std::ptr::null_mut())
                }
            };
            // A fault the processor raised comes again as the instruction runs again, under the
            // action before; a signal sent (abort, kill) is sent again.
            if info.is_null() || (*info).si_code <= 0 {
                libc::raise(signal);
            }
        }
    }
}

/// Windows: the unhandled exception (a memory fault in Qt's or a driver's
/// code) and the C runtime's abort (Qt's fatal message ends with it): the
/// line appended, then Windows Error Reporting as before.
#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[repr(C)]
    #[allow(dead_code, reason = "Windows' own layout, read in part")]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        record: *mut ExceptionRecord,
        address: *mut c_void,
        count: u32,
        information: [usize; 15],
    }

    #[repr(C)]
    #[allow(dead_code, reason = "Windows' own layout, read in part")]
    struct ExceptionPointers {
        record: *mut ExceptionRecord,
        context: *mut c_void,
    }

    #[repr(C)]
    #[allow(dead_code, reason = "Windows' own layout, written for WriteFile")]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: *mut c_void,
    }

    type Filter = Option<unsafe extern "system" fn(*const ExceptionPointers) -> i32>;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Filter) -> Filter;
        fn WriteFile(file: *mut c_void, buffer: *const u8, length: u32, written: *mut u32, overlapped: *mut Overlapped) -> i32;
        fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }

    // The C runtime's, which every Rust program on Windows links.
    unsafe extern "C" {
        fn signal(signal: i32, handler: usize) -> usize;
    }

    const SIGABRT: i32 = 22;
    /// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT.
    const FROM_ADDRESS: u32 = 0x4 | 0x2;
    /// EXCEPTION_CONTINUE_SEARCH: Windows goes on as without Sioul's filter.
    const GO_ON: i32 = 0;

    /// The filter that was there before Sioul's, as a number (0: none).
    static BEFORE: AtomicUsize = AtomicUsize::new(0);

    pub(super) fn catch() {
        // SAFETY: the filter is a function of this program that lives as long as it.
        let before = unsafe { SetUnhandledExceptionFilter(Some(heard)) };
        BEFORE.store(before.map_or(0, |f| f as usize), Ordering::SeqCst);
        let aborted: extern "C" fn(i32) = abort_heard;
        // SAFETY: the C runtime's signal(), given a function of this program.
        unsafe { signal(SIGABRT, aborted as usize) };
    }

    /// `bytes` written at `at` through the handle, a synchronous one.
    pub(super) fn write_at(raw: i64, at: u64, bytes: &[u8]) {
        let mut overlapped = Overlapped { internal: 0, internal_high: 0, offset: at as u32, offset_high: (at >> 32) as u32, event: std::ptr::null_mut() };
        let mut written = 0u32;
        // SAFETY: the journal's handle, `bytes` alive for the call, the OVERLAPPED giving the offset alone.
        unsafe { WriteFile(raw as isize as *mut c_void, bytes.as_ptr(), bytes.len() as u32, &mut written, &mut overlapped) };
    }

    /// The exception's code in words.
    fn words(code: u32) -> &'static str {
        match code {
            0xC000_0005 => "an access violation",
            0xC000_00FD => "a stack overflow",
            0xC000_0409 => "a stack buffer overrun or a fast fail",
            0xC000_001D => "an illegal instruction",
            0xC000_0094 => "an integer division by zero",
            0xC000_0374 => "a damaged heap",
            0xE06D_7363 => "a C++ exception nobody caught",
            0x8000_0003 => "a breakpoint",
            _ => "an exception",
        }
    }

    /// The module an address lies in, its file's name alone, and the offset inside it.
    fn module_of(address: *mut c_void) -> String {
        let mut module: *mut c_void = std::ptr::null_mut();
        // SAFETY: the address is read as a number by Windows, the module written to `module`.
        if unsafe { GetModuleHandleExW(FROM_ADDRESS, address as *const u16, &mut module) } == 0 || module.is_null() {
            return format!("{address:p}");
        }
        let mut name = [0u16; 512];
        // SAFETY: `name` holds 512 wide characters, which Windows fills at most.
        let length = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&name[..length.min(name.len())]);
        let file = path.rsplit(['\\', '/']).next().unwrap_or("a module");
        format!("{file}+{:#x}", (address as usize).wrapping_sub(module as usize))
    }

    unsafe extern "system" fn heard(pointers: *const ExceptionPointers) -> i32 {
        // SAFETY: Windows gives the exception's pointers, alive for the call.
        let record = unsafe { pointers.as_ref().and_then(|p| p.record.as_ref()) };
        if let (Some(record), Some(recorder)) = (record, super::ARMED.get()) {
            let line = format!("error\tWindows exception 0x{:08X} ({}) at {}\n", record.code, words(record.code), module_of(record.address));
            super::append(recorder.raw.load(Ordering::SeqCst), &recorder.length, line.as_bytes());
        }
        let before = BEFORE.load(Ordering::SeqCst);
        if before == 0 {
            return GO_ON;
        }
        // SAFETY: the number is the filter Windows gave back, a function of this process.
        let before: unsafe extern "system" fn(*const ExceptionPointers) -> i32 = unsafe { std::mem::transmute(before) };
        // SAFETY: the same pointers, handed on as Windows gave them.
        unsafe { before(pointers) }
    }

    extern "C" fn abort_heard(_signal: i32) {
        if let Some(recorder) = super::ARMED.get() {
            super::append(recorder.raw.load(Ordering::SeqCst), &recorder.length, b"error\tthe C runtime's abort (SIGABRT): the program ended itself\n");
        }
    }
}

#[cfg(test)]
mod tests;
