// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the system tells of changes in folders (`Told`): the window's
//! watchers (the sharing's files, `share::watcher`; the stamps other programs
//! leave, `changes::watch`) look at their files when one of their folders
//! changed, and once a minute whatever, rather than every second or two.
//! Each look stats every shared file (thousands, with years of events and an
//! address book): some 4 µs each on Linux, 18 ms for 5,000 files, which every
//! two seconds made close to one percent of a core at rest; on Windows each
//! stat opens the file, which the antivirus looks at, and the window's CPU
//! climbed 1.7 s every 10 s at rest (issue #5, 8 December 2026).
//!
//! - Linux and Android: inotify, one watch per folder.
//! - Windows: `ReadDirectoryChangesW` on each folder, opened for listing and
//!   shared every way (never in a writer's way, nor in the way of its
//!   removal), its answers gathered on one completion port, so that any
//!   number of folders is waited for at once.
//! - Elsewhere (macOS): nothing told, and the watchers look every second or
//!   two, as before.
//!
//! On Windows a folder cannot be renamed or moved while a handle is open on
//! a folder below it, whatever its share mode ("a file in it is open"):
//! while Sioul runs, the sharing folder and the folders holding it stay where
//! they are. Every way Windows tells of a folder's changes needs a
//! handle open on it (`ReadDirectoryChangesW`, `FindFirstChangeNotificationW`);
//! watching a parent moves the block one level up; the change journal (USN)
//! needs an administrator; a handle-caching oplock on each folder, broken by
//! the rename, is not documented for a parent's rename and could not be tried
//! (review of 0.3.0, W4). So the guide says to quit Sioul before moving the
//! sharing folder, and the watchers let every watch go while they look at
//! nothing (`let_go`: a phone's Sioul put away, no sharing set up).

/// Linux's and Android's: inotify, one watch per folder.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub struct Told {
    fd: std::os::fd::OwnedFd,
    /// Each folder watched, by its watch.
    watched: std::collections::BTreeMap<std::path::PathBuf, i32>,
    /// The folders told of a change since `take_told` (`Heard`).
    heard: Heard,
}

/// The folders a watch was told of a change in, since they were last taken
/// (`Told::take_told`): a watcher of many folders looks at those alone.
/// `all`: the system could not say which (its queue overflowed).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heard {
    pub folders: std::collections::BTreeSet<std::path::PathBuf>,
    pub all: bool,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
impl Told {
    /// What a folder's watch hears: a file made, written, closed, moved in or
    /// out, its times or rights changed, gone; the folder itself gone or moved.
    const HEARS: u32 = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MODIFY | libc::IN_CLOSE_WRITE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_ATTRIB | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_ONLYDIR;

    /// None when the system refuses (no inotify, too many instances).
    pub fn new() -> Option<Told> {
        use std::os::fd::FromRawFd;
        // SAFETY: no pointer; the flags are inotify's.
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        // SAFETY: a descriptor just made, owned here alone from now on.
        (fd >= 0).then(|| Told { fd: unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) }, watched: std::collections::BTreeMap::new(), heard: Heard::default() })
    }

    /// Watches exactly `dirs`, those no longer wanted let go; whether each is watched.
    pub fn watch(&mut self, dirs: &std::collections::BTreeSet<std::path::PathBuf>) -> bool {
        use std::os::fd::AsRawFd;
        use std::os::unix::ffi::OsStrExt;
        let fd = self.fd.as_raw_fd();
        let gone: Vec<std::path::PathBuf> = self.watched.keys().filter(|dir| !dirs.contains(*dir)).cloned().collect();
        for dir in gone {
            if let Some(wd) = self.watched.remove(&dir) {
                // SAFETY: this instance's own descriptor and one of its watches (Android's libc takes the watch as u32, glibc as int).
                unsafe { libc::inotify_rm_watch(fd, wd as _) };
            }
        }
        let mut all = true;
        let new: Vec<&std::path::PathBuf> = dirs.iter().filter(|dir| !self.watched.contains_key(*dir)).collect();
        for dir in new {
            let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
                all = false;
                continue;
            };
            // SAFETY: a zero-terminated path valid for the call, this instance's descriptor.
            let wd = unsafe { libc::inotify_add_watch(fd, path.as_ptr(), Told::HEARS) };
            if wd < 0 {
                all = false;
            } else {
                self.watched.insert(dir.clone(), wd);
            }
        }
        all
    }

    /// Every watch let go: nothing held while nothing waits to be told
    /// (review of 0.3.0, W5).
    pub fn let_go(&mut self) {
        self.watch(&std::collections::BTreeSet::new());
    }

    /// The folders told of a change since the last call (none hidden alone).
    pub fn take_told(&mut self) -> Heard {
        std::mem::take(&mut self.heard)
    }

    /// Whether `dir` is watched now.
    pub fn watches(&self, dir: &std::path::Path) -> bool {
        self.watched.contains_key(dir)
    }

    /// Waits for a change in a folder watched, `most` at most: whether one
    /// came (or the wait was cut short: a look then costs nothing wrong).
    /// What came is read whole, so that many changes make one look; a folder
    /// gone, or moved away (its watch would follow it wherever it went, a
    /// trash or a backup's name: the review of wt/perf, P4), lets its watch
    /// go, for the next `watch` to make it again on whatever has its name.
    /// A change to a hidden name alone (`hidden`: a lock taken, a file half
    /// written) is not one, and the wait goes on: every change Sioul makes
    /// takes the profile's lock, `.profile.lock` in the configuration's
    /// folder, and its closing woke the sharing's watcher for a whole look
    /// after each write anywhere (perf/idle, 12 December 2026).
    pub fn wait(&mut self, most: std::time::Duration) -> bool {
        use std::os::fd::AsRawFd;
        let fd = self.fd.as_raw_fd();
        let until = std::time::Instant::now() + most;
        loop {
            let mut poll = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            // Rounded up: a wait cut to whole milliseconds below would end before its time.
            let ms = i32::try_from(until.saturating_duration_since(std::time::Instant::now()).as_micros().div_ceil(1000)).unwrap_or(i32::MAX);
            // SAFETY: one pollfd, valid for the call.
            let ready = unsafe { libc::poll(&mut poll, 1, ms) };
            if ready == 0 {
                return false;
            }
            // An interrupted wait: told, as before (a look then costs nothing wrong).
            if ready < 0 || self.read_all() {
                return true;
            }
            if std::time::Instant::now() >= until {
                return false;
            }
        }
    }

    /// Every event waiting, read: whether one says a change a look may see
    /// (any but one of a hidden name's alone). A folder gone or moved away
    /// lets its watch go.
    fn read_all(&mut self) -> bool {
        use std::os::fd::AsRawFd;
        let fd = self.fd.as_raw_fd();
        let header = std::mem::size_of::<libc::inotify_event>();
        let mut buffer = [0u8; 8192];
        let mut told = false;
        loop {
            // SAFETY: a buffer of its own length, this instance's descriptor (non-blocking).
            let read = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
            let Ok(read) = usize::try_from(read) else { break };
            if read == 0 {
                break;
            }
            let mut at = 0;
            while at + header <= read {
                // SAFETY: the kernel writes whole events; read unaligned, within the bytes read.
                let event: libc::inotify_event = unsafe { std::ptr::read_unaligned(buffer[at..].as_ptr().cast()) };
                if event.mask & (libc::IN_IGNORED | libc::IN_MOVE_SELF | libc::IN_DELETE_SELF) != 0 {
                    if event.mask & libc::IN_IGNORED == 0 {
                        // SAFETY: this instance's own descriptor and one of its watches.
                        unsafe { libc::inotify_rm_watch(fd, event.wd as _) };
                    }
                    self.watched.retain(|_, wd| *wd != event.wd);
                }
                // Its name, after the header, padded with zeros (none for the folder's own events, or a queue overflowed).
                let name = buffer.get(at + header..(at + header + event.len as usize).min(read)).unwrap_or(&[]);
                let name = name.split(|b| *b == 0).next().unwrap_or(&[]);
                if !hidden(name) {
                    told = true;
                    if event.mask & libc::IN_Q_OVERFLOW != 0 {
                        self.heard.all = true;
                    } else if let Some(dir) = self.watched.iter().find(|(_, wd)| **wd == event.wd).map(|(dir, _)| dir.clone()) {
                        self.heard.folders.insert(dir);
                    }
                }
                at += header + event.len as usize;
            }
        }
        told
    }
}

/// Whether a change to the name `name` (a file's or folder's own name, as
/// the system says it) is nobody's look: a hidden one, a lock (`.profile.lock`,
/// `filelock`'s `.<name>.lock`) or a file half written (`.~<name>.tmp`),
/// which no watcher's look reads (`share`'s stamps and `changes`' leave
/// hidden names out). No name (the folder's own event, too many changes to
/// say) is told.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn hidden(name: &[u8]) -> bool {
    name.first() == Some(&b'.')
}

/// Whether a `ReadDirectoryChangesW` answer (`FILE_NOTIFY_INFORMATION`
/// records, `answer` its bytes) names a change that is not a hidden name's
/// alone (`hidden`); an empty answer (changes too many to say) is told.
#[cfg(any(windows, test))]
fn windows_told(answer: &[u8]) -> bool {
    let word = |at: usize| answer.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut at = 0;
    loop {
        let (Some(next), Some(length)) = (word(at), word(at + 8)) else { return at == 0 };
        // The name's first character, UTF-16 little-endian: a dot is hidden.
        let first = answer.get(at + 12..at + 14).map(|c| u16::from_le_bytes([c[0], c[1]]));
        if length == 0 || first != Some(u16::from(b'.')) {
            return true;
        }
        if next == 0 {
            return false;
        }
        at += next;
    }
}

/// Windows': `ReadDirectoryChangesW` on each folder watched, its answers on one completion port.
#[cfg(windows)]
pub struct Told {
    port: std::os::windows::io::OwnedHandle,
    /// Each folder watched, by its path.
    watched: std::collections::BTreeMap<std::path::PathBuf, win::Watch>,
    /// The next watch's key on the port: never given twice, so that the
    /// answer of a watch let go (still on its way) is known for none.
    next: usize,
    /// The folders told of a change since `take_told`.
    heard: Heard,
}

#[cfg(windows)]
impl Told {
    /// None when the system refuses a completion port.
    pub fn new() -> Option<Told> {
        win::port().map(|port| Told { port, watched: std::collections::BTreeMap::new(), next: 1, heard: Heard::default() })
    }

    /// Watches exactly `dirs`, those no longer wanted let go; whether each is
    /// watched. A folder moved away since it was watched (its handle follows
    /// it, to a trash or a backup's name) is let go and its name watched again.
    pub fn watch(&mut self, dirs: &std::collections::BTreeSet<std::path::PathBuf>) -> bool {
        self.watched.retain(|dir, watch| dirs.contains(dir) && watch.still_there());
        let mut all = true;
        for dir in dirs {
            if self.watched.contains_key(dir) {
                continue;
            }
            let key = self.next;
            self.next += 1;
            match win::Watch::new(dir, &self.port, key) {
                Some(watch) => {
                    self.watched.insert(dir.clone(), watch);
                }
                None => all = false,
            }
        }
        all
    }

    /// Every watch let go: no folder held open while nothing waits to be told
    /// (a phone's Sioul put away, no sharing set up), so that the folders can
    /// be renamed or moved, and one removed meanwhile is gone at once, never
    /// left "delete pending" with no one taking its answer from the port
    /// (review of 0.3.0, W4 and W5).
    pub fn let_go(&mut self) {
        self.watch(&std::collections::BTreeSet::new());
    }

    /// The folders told of a change since the last call (none hidden alone).
    pub fn take_told(&mut self) -> Heard {
        std::mem::take(&mut self.heard)
    }

    /// Whether `dir` is watched now.
    pub fn watches(&self, dir: &std::path::Path) -> bool {
        self.watched.contains_key(dir)
    }

    /// Waits for a change in a folder watched, `most` at most: whether one
    /// came (or the wait was cut short: a look then costs nothing wrong).
    /// What came is taken whole, so that many changes make one look; a
    /// folder whose watch stopped (gone, or its changes too many to say:
    /// told all the same) is let go, for the next `watch` to make it again.
    pub fn wait(&mut self, most: std::time::Duration) -> bool {
        let until = std::time::Instant::now() + most;
        let (mut told, mut asked) = (false, false);
        loop {
            // Answers that keep coming (a watch's, or those of watches let go)
            // end the wait at its time all the same, once the port was asked.
            if asked && std::time::Instant::now() >= until {
                return told;
            }
            asked = true;
            let left = if told { 0 } else { u32::try_from(until.saturating_duration_since(std::time::Instant::now()).as_millis()).unwrap_or(u32::MAX - 1) };
            match win::next(&self.port, left) {
                win::Next::Nothing => return told,
                // The port itself failed: the rest of the time waited all the same, so
                // that a caller looking after each wait looks once a wait, not without end.
                win::Next::Failed => {
                    std::thread::sleep(until.saturating_duration_since(std::time::Instant::now()));
                    return true;
                }
                win::Next::Came { key, ok, bytes } => {
                    // The answer of a watch let go: nobody's.
                    let Some(dir) = self.watched.iter().find(|(_, w)| w.key == key).map(|(dir, _)| dir.clone()) else { continue };
                    let Some(watch) = self.watched.get_mut(&dir) else { continue };
                    // Its names read before the next call writes the same buffer: a
                    // change to a hidden name alone (a lock, a file half written) is
                    // not one, and the wait goes on (`windows_told`).
                    let this = !ok || watch.told(bytes);
                    if this {
                        // An answer of no names (too many changes to say) says nothing of which file.
                        self.heard.folders.insert(dir.clone());
                    }
                    told |= this;
                    if !ok || !watch.arm() {
                        self.watched.remove(&dir);
                    }
                }
            }
        }
    }
}

/// Windows' calls, as kernel32 declares them (fileapi.h, winbase.h, ioapiset.h).
#[cfg(windows)]
mod win {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    type Handle = *mut std::ffi::c_void;

    #[repr(C)]
    pub(super) struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: Handle,
    }

    /// What `ReadDirectoryChangesW` writes, aligned as it asks (on a DWORD).
    #[repr(C, align(8))]
    struct Buffer([u8; 4096]);

    /// What one call waits on: written by the system while it runs, so kept
    /// at one place in memory (boxed) and let go only once the call ended.
    struct Pending {
        overlapped: Overlapped,
        buffer: Buffer,
    }

    const FILE_LIST_DIRECTORY: u32 = 0x0001;
    const SHARE_ALL: u32 = 0x0007;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    /// A name made, removed or renamed (a file's, a folder's), attributes, size, last write.
    const HEARS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x0010;
    const WAIT_TIMEOUT: i32 = 258;
    /// What a call's `internal` says while it runs.
    const STATUS_PENDING: usize = 0x103;

    #[link(name = "kernel32")]
    // SAFETY: kernel32's own, as fileapi.h, winbase.h and ioapiset.h declare them.
    unsafe extern "system" {
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut std::ffi::c_void, disposition: u32, flags: u32, template: Handle) -> Handle;
        fn ReadDirectoryChangesW(dir: Handle, buffer: *mut std::ffi::c_void, length: u32, subtree: i32, filter: u32, returned: *mut u32, overlapped: *mut Overlapped, routine: *mut std::ffi::c_void) -> i32;
        fn CreateIoCompletionPort(file: Handle, port: Handle, key: usize, threads: u32) -> Handle;
        fn GetQueuedCompletionStatus(port: Handle, bytes: *mut u32, key: *mut usize, overlapped: *mut *mut Overlapped, milliseconds: u32) -> i32;
        fn CancelIoEx(file: Handle, overlapped: *mut Overlapped) -> i32;
        fn GetOverlappedResultEx(file: Handle, overlapped: *mut Overlapped, bytes: *mut u32, milliseconds: u32, alertable: i32) -> i32;
        fn GetFinalPathNameByHandleW(file: Handle, path: *mut u16, length: u32, flags: u32) -> u32;
    }

    /// A new completion port, owned here.
    pub(super) fn port() -> Option<OwnedHandle> {
        // INVALID_HANDLE_VALUE (-1): a port tied to no file yet.
        // SAFETY: no pointer; a new port, or null when refused.
        let port = unsafe { CreateIoCompletionPort(-1_isize as Handle, std::ptr::null_mut(), 0, 1) };
        // SAFETY: a handle the system just gave this process, owned from now on and closed once.
        (!port.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(port) })
    }

    /// What came on the port.
    pub(super) enum Next {
        /// Nothing within the time.
        Nothing,
        /// The port itself failed.
        Failed,
        /// A watch's call ended: its key, whether it ended well, and how many bytes of its buffer it wrote.
        Came { key: usize, ok: bool, bytes: u32 },
    }

    /// The next answer on `port`, `milliseconds` at most.
    pub(super) fn next(port: &OwnedHandle, milliseconds: u32) -> Next {
        let (mut bytes, mut key, mut overlapped) = (0u32, 0usize, std::ptr::null_mut());
        // SAFETY: the port's handle, alive with `port`; the three out-values are this frame's.
        let ok = unsafe { GetQueuedCompletionStatus(port.as_raw_handle(), &mut bytes, &mut key, &mut overlapped, milliseconds) } != 0;
        if overlapped.is_null() {
            return if std::io::Error::last_os_error().raw_os_error() == Some(WAIT_TIMEOUT) { Next::Nothing } else { Next::Failed };
        }
        Next::Came { key, ok, bytes }
    }

    /// One folder watched: its handle, tied to the port under `key`, and its call waiting.
    pub(super) struct Watch {
        pub(super) key: usize,
        dir: OwnedHandle,
        /// Where the system said the folder was when it was watched (empty when it did not say).
        pub(super) place: Vec<u16>,
        pending: *mut Pending,
    }

    // SAFETY: `pending` is this watch's alone, touched by the system and by the thread that owns the watch.
    unsafe impl Send for Watch {}

    impl Watch {
        /// `dir` opened for listing, tied to `port`, its first call made; none when any step is refused.
        pub(super) fn new(dir: &std::path::Path, port: &OwnedHandle, key: usize) -> Option<Watch> {
            use std::os::windows::ffi::OsStrExt;
            let name: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            // SAFETY: `name` ends with a zero and outlives the call; no security attributes, no template.
            let handle = unsafe { CreateFileW(name.as_ptr(), FILE_LIST_DIRECTORY, SHARE_ALL, std::ptr::null_mut(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, std::ptr::null_mut()) };
            if handle as isize == -1 {
                return None;
            }
            // SAFETY: a handle the system just gave this process, owned from now on and closed once.
            let dir = unsafe { OwnedHandle::from_raw_handle(handle) };
            // SAFETY: both handles alive for the call; the folder's answers go to the port under `key`.
            if unsafe { CreateIoCompletionPort(dir.as_raw_handle(), port.as_raw_handle(), key, 0) }.is_null() {
                return None;
            }
            let pending = Box::into_raw(Box::new(Pending { overlapped: Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: std::ptr::null_mut() }, buffer: Buffer([0; 4096]) }));
            let mut watch = Watch { key, place: place_of(&dir), dir, pending };
            watch.arm().then_some(watch)
        }

        /// The next call made: the folder's next changes go to the port. False when refused.
        pub(super) fn arm(&mut self) -> bool {
            let pending = self.pending;
            // SAFETY: `pending` is boxed and lives until this watch's call ended (`drop`); the
            // system writes the buffer and the overlapped until the call's answer is on the port.
            unsafe {
                (*pending).overlapped = Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: std::ptr::null_mut() };
                ReadDirectoryChangesW(self.dir.as_raw_handle(), (&raw mut (*pending).buffer).cast(), 4096, 0, HEARS, std::ptr::null_mut(), &raw mut (*pending).overlapped, std::ptr::null_mut()) != 0
            }
        }

        /// Whether the answer its call just gave (`bytes` of its buffer)
        /// names a change that is not a hidden name's alone
        /// (`windows_told`). Read before `arm`: the next call writes the
        /// same buffer.
        pub(super) fn told(&self, bytes: u32) -> bool {
            // SAFETY: the call ended (its answer came on the port): the system writes the buffer no more until `arm`.
            let buffer: &[u8; 4096] = unsafe { &(*self.pending).buffer.0 };
            super::windows_told(&buffer[..(bytes as usize).min(buffer.len())])
        }

        /// Whether the folder watched is still where it was (not moved away).
        pub(super) fn still_there(&self) -> bool {
            super::same_place(&self.place, &place_of(&self.dir))
        }
    }

    impl Drop for Watch {
        /// Its call cancelled and waited for, a second at most, before its
        /// buffer goes: the system writes no more there. A call still running
        /// then keeps its buffer for good (a few kilobytes), never freed under it,
        /// and the thread is never held.
        fn drop(&mut self) {
            let mut bytes = 0u32;
            // SAFETY: the folder's handle is alive until after this body; `pending` too, freed
            // last, and only once the system said its call ended (not STATUS_PENDING).
            unsafe {
                CancelIoEx(self.dir.as_raw_handle(), &raw mut (*self.pending).overlapped);
                let ended = GetOverlappedResultEx(self.dir.as_raw_handle(), &raw mut (*self.pending).overlapped, &mut bytes, 1000, 0) != 0
                    || std::ptr::read_volatile(&raw const (*self.pending).overlapped.internal) != STATUS_PENDING;
                if ended {
                    drop(Box::from_raw(self.pending));
                }
            }
        }
    }

    /// Where the system says the folder behind `dir` is now (empty when it
    /// does not say). A path longer than the buffer is asked again at the
    /// length the system says it needs (up to Windows' 32,767 characters).
    fn place_of(dir: &OwnedHandle) -> Vec<u16> {
        let mut place = vec![0u16; 1024];
        // The path may grow between two asks (the folder moved meanwhile): three asks at most.
        for _ in 0..3 {
            // SAFETY: a buffer of `place.len()` UTF-16 characters, the handle alive for the call.
            let length = unsafe { GetFinalPathNameByHandleW(dir.as_raw_handle(), place.as_mut_ptr(), place.len() as u32, 0) } as usize;
            if length == 0 {
                break;
            }
            if length < place.len() {
                place.truncate(length);
                return place;
            }
            // Too short: `length` is what it needs, its ending zero counted.
            if length > 32_768 {
                break;
            }
            place.resize(length, 0);
        }
        Vec::new()
    }
}

/// Whether a folder watched is still where the system said it was: a place
/// it did not say (a path it would not give) counts as unchanged, so that a
/// watch is never cancelled and made again at each look for want of an
/// answer (review of 0.3.0, W6). Windows' places, as UTF-16.
#[cfg(any(windows, test))]
fn same_place(was: &[u16], now: &[u16]) -> bool {
    was.is_empty() || now.is_empty() || was == now
}

/// Nothing told elsewhere: the files looked at every second or two, as before.
#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
pub struct Told;

#[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
impl Told {
    pub fn new() -> Option<Told> {
        None
    }

    pub fn take_told(&mut self) -> Heard {
        Heard::default()
    }

    pub fn watches(&self, _: &std::path::Path) -> bool {
        false
    }

    pub fn watch(&mut self, _: &std::collections::BTreeSet<std::path::PathBuf>) -> bool {
        false
    }

    pub fn let_go(&mut self) {}

    pub fn wait(&mut self, _: std::time::Duration) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder whose place the system did not say, when it was watched or
    /// now, counts as still there: its watch is kept, not made again at each
    /// look; one the system says moved is let go (review of 0.3.0, W6).
    #[test]
    fn a_place_not_said_is_taken_as_unchanged() {
        let (here, there): (Vec<u16>, Vec<u16>) = ("C:\\Sync\\a".encode_utf16().collect(), "C:\\Trash\\a".encode_utf16().collect());
        assert!(same_place(&here, &here));
        assert!(!same_place(&here, &there), "moved away");
        assert!(same_place(&here, &[]), "not said now");
        assert!(same_place(&[], &there), "not said when watched");
    }

    /// The system tells of each change in a folder watched (a file made,
    /// written in place, renamed in, removed; a folder made below, watched
    /// once asked), nothing while nothing changes, many changes as one; a
    /// folder let go tells nothing more, and one removed is watched again
    /// once made again (Linux and Android: inotify).
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn the_system_tells_of_changes_in_the_folders_watched() {
        use std::time::Duration;
        let base = std::env::temp_dir().join(format!("sioul-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, below) = (base.join("a"), base.join("a/below"));
        std::fs::create_dir_all(&a).unwrap();
        let mut told = Told::new().expect("inotify");
        let quiet = Duration::from_millis(150);
        let soon = Duration::from_secs(2);
        assert!(told.watch(&[a.clone()].into()));
        assert!(!told.wait(quiet), "nothing changed");
        std::fs::write(a.join("event.ics"), "one").unwrap();
        std::fs::write(a.join("other.ics"), "two").unwrap();
        assert!(told.wait(soon));
        assert!(!told.wait(quiet), "read whole: one look for many changes");
        {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).open(a.join("event.ics")).unwrap().write_all(b" more").unwrap();
        }
        assert!(told.wait(soon), "written in place");
        std::fs::write(base.join("draft.tmp"), "new").unwrap();
        std::fs::rename(base.join("draft.tmp"), a.join("event.ics")).unwrap();
        assert!(told.wait(soon), "renamed in");
        std::fs::remove_file(a.join("other.ics")).unwrap();
        assert!(told.wait(soon), "removed");
        std::fs::create_dir(&below).unwrap();
        assert!(told.wait(soon), "a folder made below");
        assert!(told.watch(&[a.clone(), below.clone()].into()));
        std::fs::write(below.join("contact.vcf"), "three").unwrap();
        assert!(told.wait(soon), "in the folder below, watched");
        std::fs::remove_dir_all(&below).unwrap();
        assert!(told.wait(soon));
        let _ = told.wait(quiet);
        std::fs::create_dir(&below).unwrap();
        let _ = told.wait(soon);
        assert!(told.watch(&[a.clone(), below.clone()].into()), "made again, watched again");
        std::fs::write(below.join("contact.vcf"), "four").unwrap();
        assert!(told.wait(soon), "in the folder made again");
        // Moved away (to a trash, a backup's name) and made again: the new one watched, not the old.
        std::fs::rename(&below, base.join("below.bak")).unwrap();
        assert!(told.wait(soon));
        let _ = told.wait(quiet);
        std::fs::create_dir(&below).unwrap();
        let _ = told.wait(soon);
        assert!(told.watch(&[a.clone(), below.clone()].into()));
        std::fs::write(base.join("below.bak/contact.vcf"), "five").unwrap();
        let _ = told.wait(quiet);
        std::fs::write(below.join("contact.vcf"), "six").unwrap();
        assert!(told.wait(soon), "the folder made again under the name");
        told.let_go();
        assert!(told.watched.is_empty(), "every watch let go");
        // Letting a watch go says so once (IN_IGNORED); then nothing more from it.
        let _ = told.wait(quiet);
        std::fs::write(a.join("event.ics"), "seven").unwrap();
        assert!(!told.wait(quiet), "let go: nothing told");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The system says which folders changed (`take_told`), so that a
    /// watcher of many folders (the notes, live refresh of 13 December 2026)
    /// lists those alone: each folder told once however many changes, none
    /// for a hidden name alone, and nothing more once taken.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn the_system_says_which_folders_changed() {
        use std::time::Duration;
        let base = std::env::temp_dir().join(format!("sioul-told-which-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut told = Told::new().expect("inotify");
        assert!(told.watch(&[a.clone(), b.clone()].into()));
        assert!(told.watches(&a) && told.watches(&b) && !told.watches(&base));
        std::fs::write(b.join("note.md"), "one").unwrap();
        std::fs::write(b.join("other.md"), "two").unwrap();
        std::fs::write(a.join(".hidden.lock"), "").unwrap();
        assert!(told.wait(Duration::from_secs(2)));
        let _ = told.wait(Duration::from_millis(100));
        assert_eq!(told.take_told(), Heard { folders: [b.clone()].into(), all: false }, "b alone: a's change was a hidden name's");
        assert_eq!(told.take_told(), Heard::default(), "taken");
        told.let_go();
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A change to a hidden name alone tells nothing, and the wait goes on
    /// to its end: the profile's lock taken and let go by a write elsewhere
    /// (`.profile.lock`, opened to write and closed), a file half written
    /// (`.~x.tmp`). The same file renamed into its name, or a change beside
    /// a hidden one, is told (perf/idle, 12 December 2026: every write
    /// anywhere woke the sharing's watcher for a whole look).
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn a_hidden_name_s_change_alone_tells_nothing() {
        use std::time::Duration;
        let base = std::env::temp_dir().join(format!("sioul-told-hidden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut told = Told::new().expect("inotify");
        let (quiet, soon) = (Duration::from_millis(300), Duration::from_secs(2));
        assert!(told.watch(&[base.clone()].into()));
        let lock = || drop(std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(base.join(".profile.lock")).unwrap());
        lock();
        assert!(!told.wait(quiet), "a lock made, taken and let go");
        lock();
        assert!(!told.wait(quiet), "a lock taken and let go again");
        std::fs::write(base.join(".~memory.json.1-2.sioul.tmp"), "half").unwrap();
        assert!(!told.wait(quiet), "a file half written");
        let began = std::time::Instant::now();
        lock();
        // Not cut short by the hidden name's change (a bound of half the wait: a test never fails for the machine's speed).
        assert!(!told.wait(quiet) && began.elapsed() >= quiet / 2, "the wait goes on after a hidden name's change");
        std::fs::rename(base.join(".~memory.json.1-2.sioul.tmp"), base.join("memory.json")).unwrap();
        assert!(told.wait(soon), "renamed into its name");
        lock();
        std::fs::write(base.join("config.toml"), "beside").unwrap();
        assert!(told.wait(soon), "a change beside a hidden one");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The names a change is told for: a hidden one alone is nobody's look;
    /// no name (the folder's own, too many to say) is told.
    #[test]
    fn hidden_names_are_locks_and_files_half_written() {
        assert!(hidden(b".profile.lock") && hidden(b".~memory.json.1-2.sioul.tmp") && hidden(b".locks"));
        assert!(!hidden(b"config.toml") && !hidden(b"ab") && !hidden(b""), "a file, a sealed folder's opaque name, no name");
    }

    /// Windows' answers (`FILE_NOTIFY_INFORMATION` records), read on every
    /// system: a hidden name's change alone is nobody's look; a name beside
    /// it, or no answer at all (too many changes to say), is told.
    #[test]
    fn windows_answers_say_hidden_names_apart() {
        let record = |name: &str, last: bool| -> Vec<u8> {
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let length = 12 + name.len();
            let padded = length.div_ceil(4) * 4;
            let mut out = Vec::new();
            out.extend_from_slice(&(if last { 0 } else { padded as u32 }).to_le_bytes());
            out.extend_from_slice(&3u32.to_le_bytes());
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(&name);
            out.resize(padded, 0);
            out
        };
        assert!(windows_told(&[]), "too many changes to say");
        assert!(!windows_told(&record(".profile.lock", true)));
        assert!(windows_told(&record("config.toml", true)));
        assert!(!windows_told(&[record(".~a.tmp", false), record(".profile.lock", true)].concat()), "hidden names alone");
        assert!(windows_told(&[record(".~a.tmp", false), record("a.toml", true)].concat()), "renamed into its name");
        assert!(windows_told(&[record("ab", false), record(".lock", true)].concat()));
    }

    /// Windows tells of each change in a folder watched (a file made,
    /// written, renamed in, removed; a folder made below, watched once
    /// asked), nothing while nothing changes; a folder let go tells nothing
    /// more, and one moved away is let go and its name watched again (issue
    /// #5: the window read the shared files every two seconds there).
    #[cfg(windows)]
    #[test]
    fn windows_tells_of_changes_in_the_folders_watched() {
        // Run on a thread of its own: a wait that never ends fails the test
        // and names its step, never holds the whole run.
        let step = std::sync::Arc::new(std::sync::Mutex::new("start"));
        let (done, ended) = std::sync::mpsc::channel();
        let at = std::sync::Arc::clone(&step);
        std::thread::spawn(move || {
            let _ = done.send(std::panic::catch_unwind(move || windows_steps(&at)));
        });
        match ended.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(Ok(())) => {}
            Ok(Err(panic)) => std::panic::resume_unwind(panic),
            Err(_) => panic!("still waiting after two minutes, at: {}", step.lock().map(|s| *s).unwrap_or("?")),
        }
    }

    #[cfg(windows)]
    fn windows_steps(step: &std::sync::Mutex<&'static str>) {
        use std::time::Duration;
        let at = |name: &'static str| {
            if let Ok(mut step) = step.lock() {
                *step = name;
            }
        };
        let base = std::env::temp_dir().join(format!("sioul-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, below) = (base.join("a"), base.join("a").join("below"));
        std::fs::create_dir_all(&a).unwrap();
        let mut told = Told::new().expect("a completion port");
        let quiet = Duration::from_millis(300);
        let soon = Duration::from_secs(5);
        // What came is taken, then a quiet moment says nothing more comes.
        let settle = |told: &mut Told| {
            let until = std::time::Instant::now() + Duration::from_secs(30);
            while told.wait(quiet) {
                assert!(std::time::Instant::now() < until, "still told of changes after 30 seconds");
            }
        };
        at("first watch");
        assert!(told.watch(&[a.clone()].into()));
        assert!(!told.wait(quiet), "nothing changed");
        at("made");
        std::fs::write(a.join("event.ics"), "one").unwrap();
        assert!(told.wait(soon), "made");
        settle(&mut told);
        at("written in place");
        {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).open(a.join("event.ics")).unwrap().write_all(b" more").unwrap();
        }
        assert!(told.wait(soon), "written in place");
        settle(&mut told);
        at("renamed in");
        std::fs::write(base.join("draft.tmp"), "new").unwrap();
        settle(&mut told);
        std::fs::rename(base.join("draft.tmp"), a.join("event.ics")).unwrap();
        assert!(told.wait(soon), "renamed in");
        settle(&mut told);
        // A hidden name's change alone (a lock made, a file half written) tells nothing.
        at("a hidden name alone");
        std::fs::write(a.join(".profile.lock"), "").unwrap();
        std::fs::write(a.join(".~event.ics.1-2.sioul.tmp"), "half").unwrap();
        assert!(!told.wait(quiet), "a hidden name's change alone");
        std::fs::rename(a.join(".~event.ics.1-2.sioul.tmp"), a.join("event.ics")).unwrap();
        assert!(told.wait(soon), "renamed into its name");
        settle(&mut told);
        at("removed");
        std::fs::remove_file(a.join("event.ics")).unwrap();
        assert!(told.wait(soon), "removed");
        settle(&mut told);
        at("a folder made below");
        std::fs::create_dir(&below).unwrap();
        assert!(told.wait(soon), "a folder made below");
        settle(&mut told);
        at("the folder below watched");
        assert!(told.watch(&[a.clone(), below.clone()].into()));
        std::fs::write(below.join("contact.vcf"), "three").unwrap();
        assert!(told.wait(soon), "in the folder below, watched");
        settle(&mut told);
        // Moved away and made again: the new one watched, not the old.
        at("moved away");
        std::fs::rename(&below, a.join("below.bak")).unwrap();
        settle(&mut told);
        std::fs::create_dir(&below).unwrap();
        settle(&mut told);
        at("made again, watched again");
        assert!(told.watch(&[a.clone(), below.clone()].into()), "made again, watched again");
        std::fs::write(below.join("contact.vcf"), "four").unwrap();
        assert!(told.wait(soon), "the folder made again under the name");
        settle(&mut told);
        // Let go: nothing told of it, nothing held, so that the folder
        // holding the watched one can be renamed (review of 0.3.0, W4).
        at("let go");
        told.let_go();
        assert!(told.watched.is_empty());
        settle(&mut told);
        std::fs::write(a.join("event.ics"), "five").unwrap();
        assert!(!told.wait(quiet), "let go: nothing told");
        at("a parent renamed once let go");
        // A few tries: an antivirus or the indexer may hold a file there a moment, never for good.
        let mut renamed = std::fs::rename(&a, base.join("a-moved"));
        for _ in 0..20 {
            if renamed.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            renamed = std::fs::rename(&a, base.join("a-moved"));
        }
        renamed.expect("no handle of Sioul's left below the folder");
        at("dropped");
        drop(told);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A folder whose path is longer than 1024 characters keeps its watch
    /// from one look to the next: its place is asked at the length the
    /// system needs, and the watch is not made again (review of 0.3.0, W6).
    #[cfg(windows)]
    #[test]
    fn windows_keeps_the_watch_of_a_folder_with_a_long_path() {
        let base = std::env::temp_dir().join(format!("sioul-told-long-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let mut deep = base.clone();
        while deep.as_os_str().len() < 1100 {
            deep.push("a-folder-with-a-name-of-forty-characters");
        }
        std::fs::create_dir_all(&deep).unwrap();
        // Past 260 characters, a path reaches Windows' calls with its `\\?\` prefix alone.
        let dir = std::path::PathBuf::from(format!(r"\\?\{}", deep.display()));
        let dirs: std::collections::BTreeSet<_> = [dir.clone()].into();
        let mut told = Told::new().expect("a completion port");
        assert!(told.watch(&dirs));
        let watch = &told.watched[&dir];
        assert!(watch.place.len() > 1024, "its place said, {} characters", watch.place.len());
        let key = watch.key;
        assert!(told.watch(&dirs));
        assert_eq!(told.watched[&dir].key, key, "the same watch, not made again");
        std::fs::write(deep.join("event.ics"), "one").unwrap();
        assert!(told.wait(std::time::Duration::from_secs(5)), "told of a change there");
        drop(told);
        let _ = std::fs::remove_dir_all(&base);
    }
}
