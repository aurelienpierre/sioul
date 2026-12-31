// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One writer at a time on a file that two parts of Sioul change: the window
//! marks a dose in the doses' record while the sharing writes in it what your
//! other devices marked. One writing an older copy over the other would lose a
//! dose taken, and the sharing would then take it out on every device. An
//! advisory lock on a hidden file beside it (`.<name>.lock`, which the
//! sharing never carries), held while the file is read, changed and written.

use crate::files::{self, Metadata};
use std::path::{Path, PathBuf};

// This module keeps the system's own calls (`std::fs`): it is what a file of
// the system needs (written beside and renamed, overwritten before it goes,
// read through its descriptor). A file inside the sealed store (`files`)
// takes the door's way at each entry below: written whole and atomically by
// the store, purged rather than overwritten, its lock opaque. A file of the
// system inside Sioul's folders (one the move has not taken yet) is written
// under the profile's lock (`files::while_plain`), its route asked again
// there, so that the move never removes it under the write (review-finish G3).

/// What tells a file from another of the same name, size and time: on Unix
/// its inode and its inode's change time; on Windows its file index and its
/// change time (`GetFileInformationByHandle`, `GetFileInformationByHandleEx`),
/// never its creation time, which NTFS gives back to a name made again within
/// fifteen seconds; (0, 0) elsewhere, or when Windows could not be asked. The
/// change time is in nanoseconds since 1970: any write moves it, whatever the
/// file's own time is set back to, and a rename moves it too. On Windows the
/// file is opened for its attributes alone, shared every way.
pub fn identity(path: &Path, meta: &Metadata) -> (u64, i128) {
    match (meta.identity(), meta.plain()) {
        (Some(sealed), _) => sealed,
        (None, Some(plain)) => identity_plain(path, plain),
        (None, None) => (0, 0),
    }
}

/// [`identity`] of a file of the system, from what the system says of it.
pub fn identity_plain(path: &Path, meta: &std::fs::Metadata) -> (u64, i128) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let _ = path;
        (meta.ino(), i128::from(meta.ctime()) * 1_000_000_000 + i128::from(meta.ctime_nsec()))
    }
    #[cfg(windows)]
    {
        let _ = meta;
        windows_identity(path).unwrap_or((0, 0))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, meta);
        (0, 0)
    }
}

#[cfg(windows)]
fn windows_identity(path: &Path) -> Option<(u64, i128)> {
    windows_whole(path).map(|(_, _, index, changed)| (index, changed))
}

/// A file of the system's size, time, index and change time (nanoseconds
/// since 1970), as `std::fs::metadata` and [`identity_plain`] give them
/// together, from one opening of the file for its attributes, where the two
/// made two: each opening of a file costs a call to the antivirus on
/// Windows, and the sealed store asks this twice for every read
/// (`sealed::disk::identity`; issue #5, 8 December 2026). None when it is
/// not there or cannot be asked.
#[cfg(windows)]
pub(crate) fn windows_whole(path: &Path) -> Option<(u64, i128, u64, i128)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FileBasicInfo, FileIdInfo, GetFileInformationByHandle, GetFileInformationByHandleEx};
    // Its attributes alone, shared for reading, writing and deleting: never in a writer's way.
    let file = std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?;
    let handle = file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
    // SAFETY: plain C structures, zeroed, filled by the system through a handle held open here.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: as above.
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0 {
        return None;
    }
    // SAFETY: as above.
    let mut basic: FILE_BASIC_INFO = unsafe { std::mem::zeroed() };
    let size = u32::try_from(std::mem::size_of::<FILE_BASIC_INFO>()).ok()?;
    // SAFETY: the buffer is a FILE_BASIC_INFO of the size said.
    if unsafe { GetFileInformationByHandleEx(handle, FileBasicInfo, (&raw mut basic).cast(), size) } == 0 {
        return None;
    }
    // The file's 128-bit identifier where the system gives one, folded to 64
    // bits: on ReFS (a Windows Dev Drive) the 64-bit index above is not
    // unique (Microsoft's BY_HANDLE_FILE_INFORMATION); on NTFS the upper half
    // is zero, and the fold is that index.
    // SAFETY: a plain C structure, zeroed, filled by the system through the handle held open here.
    let mut id: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    let id_size = u32::try_from(std::mem::size_of::<FILE_ID_INFO>()).ok()?;
    // SAFETY: the buffer is a FILE_ID_INFO of the size said.
    let index = if unsafe { GetFileInformationByHandleEx(handle, FileIdInfo, (&raw mut id).cast(), id_size) } != 0 {
        let (low, high) = id.FileId.Identifier.split_at(8);
        u64::from_le_bytes(low.try_into().ok()?) ^ u64::from_le_bytes(high.try_into().ok()?)
    } else {
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)
    };
    // 100-nanosecond ticks since 1601, made nanoseconds since 1970.
    let since_1970 = |ticks: i64| (i128::from(ticks) - 116_444_736_000_000_000) * 100;
    let length = (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow);
    Some((length, since_1970(basic.LastWriteTime), index, since_1970(basic.ChangeTime)))
}

/// How a file a writer reads before it writes is written: TOML or JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Toml,
    Json,
}

/// A file as a writer reads it before it writes it again (the audit of
/// 24 December 2026: review 38's R38-2 made one rule for every such file).
/// `None` for a file missing: there is nothing to keep. A file there that
/// cannot be read (its rights, a disk that failed one read) or does not read
/// as `T` (a hand edit cut short, a half-written copy, a shape this version
/// does not know) is an error, and the caller writes nothing: its lenient
/// reader (`load`) would have taken it for empty, and the write that follows
/// would have replaced all it holds with the one change. What only shows a
/// file may stay lenient.
pub fn read_to_write<T: serde::de::DeserializeOwned>(path: &Path, form: Form) -> Result<Option<T>, String> {
    let text = match files::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(not_written(path, &e.to_string())),
    };
    let read = match form {
        Form::Toml => toml::from_str(&text).map_err(|e| e.message().to_string()),
        Form::Json => serde_json::from_str(&text).map_err(|e| e.to_string()),
    };
    read.map(Some).map_err(|why| not_written(path, &why))
}

/// `read_to_write` of a TOML file, a file missing read as empty (`T::default()`).
pub fn load_to_write<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    read_to_write(path, Form::Toml).map(Option::unwrap_or_default)
}

/// `read_to_write` of a JSON file, a file missing read as empty.
pub fn load_json_to_write<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    read_to_write(path, Form::Json).map(Option::unwrap_or_default)
}

/// Whether a writer may write `path` whole: missing, or reading as `T`. The
/// guard a type's `save` takes first, so that every writer of it, whatever it
/// read, never writes over a file that does not read.
pub fn writable_over<T: serde::de::DeserializeOwned>(path: &Path, form: Form) -> Result<(), String> {
    read_to_write::<T>(path, form).map(drop)
}

/// The guard a writer of Sioul's own memory or cache takes before it writes
/// `path` whole (review 40 R40-2): such a file rebuilds itself, so one that
/// does not read never blocks its feature for good. The days' changes of
/// meals and naps take it too (`needs::Days::change_file`, R40-3): their copy
/// aside, then the press written, as before the audit. Missing, empty (no
/// bytes, or white space alone: a device that stopped mid-write; JSON
/// refuses an empty text where TOML reads it as empty) or reading as `T`:
/// written as it is (`None`). There but not reading: moved aside whole,
/// byte for byte, as `<name>.broken-<time>` (as `save_state_merged` does),
/// said once in the log, and written new (`Some(copy)`). Only when it cannot
/// even be moved aside is the write refused. The person's own content (ties,
/// own time, meeting lines, « not the same », mappings, the invoice journal)
/// keeps the strict refusal of `writable_over`.
pub fn set_aside_if_unreadable<T: serde::de::DeserializeOwned>(path: &Path, form: Form) -> Result<Option<PathBuf>, String> {
    if files::read_to_string(path).is_ok_and(|text| text.trim_start_matches('\u{feff}').trim().is_empty()) {
        return Ok(None);
    }
    match read_to_write::<T>(path, form) {
        Ok(_) => Ok(None),
        Err(why) if files::exists(path) => {
            let copy = move_broken(path).map_err(|e| format!("{why} (it could not be moved aside: {e})"))?;
            eprintln!("sioul: {} did not read: moved aside whole as {}, and written new.", crate::logline::file(&path), crate::logline::file(&copy));
            Ok(Some(copy))
        }
        Err(why) => Err(why),
    }
}

/// The error a writer gives for a file that does not read: nothing written.
pub(crate) fn not_written(path: &Path, why: &str) -> String {
    format!("{} does not read ({}){NOT_WRITTEN}", path.display(), why.trim())
}

/// What ends `not_written`'s error, by which the window tells it and says it in its own words.
const NOT_WRITTEN: &str = ": nothing was written, so that nothing it holds is lost. Mend or move the file, and try again.";

/// Whether `error` is a writer's refusal of a file that does not read (`read_to_write`).
pub fn is_not_written(error: &str) -> bool {
    error.ends_with(NOT_WRITTEN)
}

/// The file a writer's refusal names (`not_written`), when `error` is one.
pub fn not_written_path(error: &str) -> Option<PathBuf> {
    if !is_not_written(error) {
        return None;
    }
    error.find(" does not read (").map(|at| PathBuf::from(&error[..at])).filter(|p| !p.as_os_str().is_empty())
}

/// Why « Set it aside » left a file where it is (`set_aside_refused`), for the window to say
/// in its own words (review 41 R41-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotSetAside {
    /// The line names no file a writer refused.
    NoFile,
    /// Not in Sioul's own folders, or a path that climbs out of them.
    NotOwn,
    /// Not there any more.
    Gone,
    /// It reads as text in its form (TOML or JSON) again: a writer that still refuses it reads
    /// a shape this version does not know, most likely written by a later Sioul.
    ReadsAgain,
    /// It cannot be opened now (its rights, a disk): never moved for that, since what it holds
    /// may be whole.
    CannotOpen,
    /// The move itself failed, or its lock could not be taken: the error.
    NotMoved(String),
}

impl From<LockRefused> for NotSetAside {
    fn from(refused: LockRefused) -> Self {
        NotSetAside::NotMoved(refused.to_string())
    }
}

/// At the person's word (« Set it aside » on the status line, review 40
/// R40-3): the file a writer refused (`error`, `not_written`) moved aside
/// whole, byte for byte, as `<name>.broken-<time>`, so that the next write
/// starts it new; nothing of it is lost, and in a sealed store, where no
/// file can be mended by hand, this is what the person can do. Only a file
/// in one of Sioul's own folders (`roots`), still there and still not
/// reading as text in its form (TOML or JSON) is moved: bytes that are not
/// text, or text that does not parse. A file that cannot be opened (its
/// rights, a disk) is never moved, and the check is made under the file's
/// lock, right before the move, so that no writer mends it in between
/// (review 41 R41-4). Where it went. The window offers it only for a file
/// the sharing does not carry (sioul-app's `pim::unreadable_answer`).
pub fn set_aside_refused(error: &str, roots: &[PathBuf]) -> Result<PathBuf, NotSetAside> {
    let path = not_written_path(error).ok_or(NotSetAside::NoFile)?;
    if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) || !roots.iter().any(|root| !root.as_os_str().is_empty() && path.starts_with(root)) {
        return Err(NotSetAside::NotOwn);
    }
    with_lock(&path, || {
        let reads = match files::read_to_string(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(NotSetAside::Gone),
            // Bytes that are not text: it does not read.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => false,
            Err(_) => return Err(NotSetAside::CannotOpen),
            Ok(text) if path.extension().is_some_and(|e| e == "json") => serde_json::from_str::<serde_json::Value>(&text).is_ok(),
            Ok(text) => text.parse::<toml::Table>().is_ok(),
        };
        if reads {
            return Err(NotSetAside::ReadsAgain);
        }
        move_broken(&path).map_err(|e| NotSetAside::NotMoved(e.to_string()))
    })
}

/// Bytes written beside `path` under a hidden name of their own, then renamed
/// over it: a reader never finds the file empty or half written (the sharing
/// reads without the lock), and a full disk leaves the file as it was rather
/// than empty (review of 5 October 2026, F10).
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Sealed: the store writes beside and renames itself.
    if files::is_sealed(path) {
        return files::write(path, bytes);
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let written = files::while_plain(path, |path| {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let temporary = path.with_file_name(format!(".{name}.{}-{}.new", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let written = std::fs::write(&temporary, bytes).and_then(|()| rename_over(&temporary, path));
        if written.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        written
    })?;
    match written {
        Some(()) => Ok(()),
        None => files::write(path, bytes),
    }
}

/// `source`'s bytes as a new file in `folder`, under the first name of
/// `names(1)`, `names(2)`… that nothing holds there, never over a file
/// (a file a site offers, a paper's scan, a letter's: docs/sites.md,
/// "Downloads"): `Pending::prepare`, then `Pending::name`. A name that is
/// not one plain name (a separator, ".", "..", nothing) is refused: the file
/// never lands outside `folder`. Returns its path.
pub fn place_new(source: &Path, folder: &Path, names: &dyn Fn(u32) -> String, moved: bool) -> std::io::Result<PathBuf> {
    let first = names(1);
    if !plain_name(&first) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{first}: not one file name")));
    }
    // A folder placed inside Sioul's (sealed): the first free name, the bytes sealed there, the source taken away if moved.
    if files::is_sealed(folder) || files::is_sealed(source) {
        for n in 1..=u32::MAX {
            let name = names(n);
            if !plain_name(&name) {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{name}: not one file name")));
            }
            let target = folder.join(&name);
            if files::exists(&target) {
                continue;
            }
            files::create_dir_all(folder)?;
            files::copy(source, &target)?;
            if moved {
                files::remove_file(source)?;
            }
            return Ok(target);
        }
    }
    Pending::prepare(source, folder, moved)?.name(names)
}

/// `from` moved to `to`, where nothing is: renamed, else copied whole beside
/// the place under a hidden name, named, then `from` removed, so that no part
/// of a copy and no second copy stays behind. Failed, `from` is as it was.
pub fn move_whole(from: &Path, to: &Path) -> std::io::Result<()> {
    if files::rename(from, to).is_ok() {
        return Ok(());
    }
    let part = to.with_file_name(format!("{PART_PREFIX}{}-move{PART_SUFFIX}", std::process::id()));
    let copied = files::copy(from, &part).and_then(|_| files::rename(&part, to));
    if let Err(e) = copied {
        let _ = files::remove_file(&part);
        return Err(e);
    }
    files::remove_file(from).inspect_err(|_| {
        let _ = files::remove_file(to);
    })
}

/// One plain file name: no separator, not "." nor "..", not empty; no ":"
/// on Windows (a stream's name).
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']) && !(cfg!(windows) && name.contains(':'))
}

/// The hidden files `Pending` writes beside a place: `.sioul-<process>-<n>.part`,
/// short whatever the file's name (an encrypted home takes some 143 bytes a name).
const PART_PREFIX: &str = ".sioul-";
const PART_SUFFIX: &str = ".part";

/// A file on its way into a folder (`place_new`): its bytes whole beside
/// the place under a short hidden name of its own, synced through a handle
/// that may write (Windows refuses to flush a file opened to read), before
/// any name is chosen; so a caller may prepare it outside a lock and only
/// name it under the lock (the notes'). `moved`: `source` is renamed rather
/// than copied when it is on the same file system (a download held in
/// Sioul's cache), and put back if the placing fails. A copy keeps the
/// source's permissions (on Unix) and its mark of origin (Windows' zone).
/// Where the hidden file cannot be made at all (a folder handed by a
/// sandbox's portal, which exposes one file), the final name is created new
/// and written directly. Dropped unnamed, whatever was made in `folder` goes
/// and a moved source is put back: whatever fails, nothing is left there.
pub struct Pending {
    source: PathBuf,
    folder: PathBuf,
    /// The hidden file; None where none could be made (written directly).
    hidden: Option<PathBuf>,
    /// `source` was renamed to `hidden`.
    renamed: bool,
    named: bool,
}

impl Pending {
    pub fn prepare(source: &Path, folder: &Path, moved: bool) -> std::io::Result<Pending> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::fs::create_dir_all(folder)?;
        let hidden = folder.join(format!("{PART_PREFIX}{}-{}{PART_SUFFIX}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let mut pending = Pending { source: source.to_path_buf(), folder: folder.to_path_buf(), hidden: None, renamed: false, named: false };
        if moved && std::fs::rename(source, &hidden).is_ok() {
            pending.hidden = Some(hidden.clone());
            pending.renamed = true;
            std::fs::OpenOptions::new().write(true).open(&hidden).and_then(|f| f.sync_all())?;
            return Ok(pending);
        }
        if !source.is_file() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("{}: no such file", source.display())));
        }
        // No hidden file here (a portal's folder): written directly under its name.
        let Ok(mut to) = std::fs::OpenOptions::new().write(true).create_new(true).open(&hidden) else { return Ok(pending) };
        pending.hidden = Some(hidden.clone());
        copy_into(source, &mut to, &hidden)?;
        Ok(pending)
    }

    /// Named the first of `names(1)`, `names(2)`… free in its folder: by a
    /// link, which fails when the name is taken, so that a file appearing
    /// meanwhile is never replaced; where the file system makes no links
    /// (FAT, some shares, a phone's shared storage), by creating the name new
    /// (which fails when it is taken too) and copying the bytes in. Never a
    /// rename over a name. Any other error (no room, a quota) fails it.
    pub fn name(self, names: &dyn Fn(u32) -> String) -> std::io::Result<PathBuf> {
        // Android never lets an app link (its SELinux policy answers EACCES): a name created new at once.
        self.name_by(names, &|from, to| if cfg!(target_os = "android") { Err(std::io::Error::from(std::io::ErrorKind::Unsupported)) } else { std::fs::hard_link(from, to) })
    }

    /// `name`, its links made by `link` (the system's; a test's own).
    fn name_by(mut self, names: &dyn Fn(u32) -> String, link: &dyn Fn(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<PathBuf> {
        for n in 1..=9999 {
            let name = names(n);
            if !plain_name(&name) {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{name}: not one file name")));
            }
            let target = self.folder.join(&name);
            let Some(hidden) = self.hidden.clone() else {
                // Written directly: the name created new, the source's bytes in it.
                match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
                    Ok(mut to) => {
                        if let Err(e) = copy_into(&self.source, &mut to, &target) {
                            let _ = std::fs::remove_file(&target);
                            return Err(e);
                        }
                        self.named = true;
                        sync_folder(&self.folder);
                        return Ok(target);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e),
                }
            };
            match link(&hidden, &target) {
                Ok(()) => {
                    let _ = std::fs::remove_file(&hidden);
                    self.named = true;
                    sync_folder(&self.folder);
                    return Ok(target);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) if no_links(&e) => match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
                    Ok(mut to) => {
                        if let Err(e) = copy_into(&hidden, &mut to, &target) {
                            let _ = std::fs::remove_file(&target);
                            return Err(e);
                        }
                        let _ = std::fs::remove_file(&hidden);
                        self.named = true;
                        sync_folder(&self.folder);
                        return Ok(target);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e),
                },
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{}: no free name for {}", self.folder.display(), names(1))))
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.named {
            return;
        }
        if let Some(hidden) = &self.hidden {
            if self.renamed {
                let _ = std::fs::rename(hidden, &self.source);
            } else {
                let _ = std::fs::remove_file(hidden);
            }
        }
    }
}

/// `from`'s bytes into `to` (a file just created at `at`), synced; on Unix
/// with `from`'s permissions, on Windows with its mark of origin.
fn copy_into(from: &Path, to: &mut std::fs::File, at: &Path) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    std::io::copy(&mut source, to)?;
    #[cfg(unix)]
    if let Ok(meta) = source.metadata() {
        let _ = to.set_permissions(meta.permissions());
    }
    #[cfg(windows)]
    copy_zone(from, at);
    #[cfg(not(windows))]
    let _ = at;
    to.sync_all()
}

/// Windows' mark of where a file came from (its `Zone.Identifier` stream,
/// which Windows reads to warn before opening a file from the internet),
/// carried to its copy; nothing when it has none. A rename or a link keeps it by itself.
#[cfg(windows)]
fn copy_zone(from: &Path, to: &Path) {
    let stream = |path: &Path| {
        let mut named = path.as_os_str().to_owned();
        named.push(":Zone.Identifier");
        PathBuf::from(named)
    };
    if let Ok(mark) = std::fs::read(stream(from)) {
        let _ = std::fs::write(stream(to), mark);
    }
}

/// The errors of a link that mean this file system makes none (FAT, exFAT,
/// some network shares and phones' storage), rather than no room or a quota.
/// EACCES too: Android's SELinux policy forbids an app to make hard links in
/// its own storage and answers "Permission denied" (4 December 2026: every
/// file chosen in Android's picker to attach to a message failed so, the
/// copy moved into `handed/files/` never named). A folder that really may
/// not be written fails the same at the name created new, with its error.
#[cfg(unix)]
const NO_LINKS: &[i32] = &[libc::EPERM, libc::EACCES, libc::EOPNOTSUPP, libc::ENOTSUP, libc::ENOSYS, libc::EMLINK, libc::EXDEV];
/// ERROR_INVALID_FUNCTION, ERROR_NOT_SAME_DEVICE, ERROR_NOT_SUPPORTED, ERROR_TOO_MANY_LINKS.
#[cfg(windows)]
const NO_LINKS: &[i32] = &[1, 17, 50, 1142];
#[cfg(not(any(unix, windows)))]
const NO_LINKS: &[i32] = &[];

/// Whether a link failed because this file system makes none (`NO_LINKS`).
fn no_links(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::Unsupported || e.raw_os_error().is_some_and(|code| NO_LINKS.contains(&code))
}

/// The hidden files `Pending` left in `folder` a day ago or more: a Sioul
/// stopped while placing a file (a crash, a power cut). Taken away at start
/// in Sioul's own places (the papers' folder, where scans arrive); nothing
/// else is touched.
pub fn sweep_parts(folder: &Path) {
    if files::is_sealed(folder) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        let ours = name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX) && name[PART_PREFIX.len()..name.len() - PART_SUFFIX.len()].chars().all(|c| c.is_ascii_digit() || c == '-');
        let old = entry.metadata().ok().filter(std::fs::Metadata::is_file).and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() >= 24 * 3600);
        if ours && old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// A folder's new name made to last; nothing to do where folders cannot be opened.
fn sync_folder(folder: &Path) {
    #[cfg(unix)]
    if let Ok(opened) = std::fs::File::open(folder) {
        let _ = opened.sync_all();
    }
    #[cfg(not(unix))]
    let _ = folder;
}

/// `from` renamed over `to`. On Windows a file another thread or program has
/// open for a moment (a reader of the same state) refuses to be replaced:
/// tried again a few times, for a tenth of a second at most (CI's Windows job
/// of 22 October 2026: a calendar's kinds lost so). NTFS replaces a file held
/// open with a reader's leave (Rust falls back to a rename with POSIX
/// semantics); ReFS (a Dev Drive), FAT and network shares never do, so there
/// every reader's moment is waited for (CI's Dev Drive, 5 December 2026);
/// never a writer's, whose save it would replace unread (the store's
/// `sealed::disk::rename_over`, which this is).
fn rename_over(from: &Path, to: &Path) -> std::io::Result<()> {
    crate::sealed::rename_over(from, to)
}

/// `bytes` in place of `path`'s content, what it held overwritten where the
/// filesystem lets it be (docs/client.md, "What a disk keeps"): [`Prepared`],
/// [`Prepared::place`] and [`Placed::finish`] at once, for a file no other
/// part of Sioul reads meanwhile but through [`read_whole`]. A file that
/// readers take a lock for is replaced in those three steps, the place alone
/// under that lock (`draftcopies`: the sharing's exchange lock).
pub fn replace_wiping(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Sealed: nothing of the old bytes is in clear on the disk to overwrite.
    if files::is_sealed(path) {
        return files::write(path, bytes);
    }
    if let Some(placed) = Prepared::new(path, bytes)?.place(None)? {
        placed.finish();
    }
    Ok(())
}

/// A file as it was when it was read, to know before replacing it that it
/// still is (its device and number, its size and time; size and time only
/// where a file has no number: Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileStamp {
    dev: u64,
    ino: u64,
    len: u64,
    modified: u128,
}

impl FileStamp {
    /// What `meta` says of a file (a descriptor's, after reading through it).
    pub fn of(meta: &Metadata) -> FileStamp {
        // Sealed: its generation stands for the file's number (it changes at every write).
        let (dev, ino) = match (meta.identity(), meta.plain()) {
            (Some((generation, _)), _) => (0, generation),
            #[cfg(unix)]
            (None, Some(plain)) => (std::os::unix::fs::MetadataExt::dev(plain), std::os::unix::fs::MetadataExt::ino(plain)),
            _ => (0, 0),
        };
        let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        FileStamp { dev, ino, len: meta.len(), modified }
    }

    /// The file `path` names now; none when there is none.
    pub fn now(path: &Path) -> Option<FileStamp> {
        files::metadata(path).ok().map(|meta| FileStamp::of(&meta))
    }
}

/// New bytes for a file, written beside it under a hidden name (which the
/// sharing and the watcher pass over), yours alone, and on the disk, waiting
/// to take its place; taken out if they never do. The slow part of a
/// replacement, done before any lock is taken.
#[derive(Debug)]
pub struct Prepared {
    path: PathBuf,
    temporary: PathBuf,
    placed: bool,
    /// A sealed file's new bytes, held until they take its place (the store writes beside itself).
    sealed: Option<Vec<u8>>,
    /// The new file as written: the same once it takes the path's place (a
    /// rename keeps its device, number, size and time).
    stamp: Option<FileStamp>,
}

impl Prepared {
    pub fn new(path: &Path, bytes: &[u8]) -> std::io::Result<Prepared> {
        use std::io::Write;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let temporary = path.with_file_name(format!(".{name}.{}-{}.new", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        if files::is_sealed(path) {
            return Ok(Prepared { path: path.to_path_buf(), temporary, placed: false, sealed: Some(bytes.to_vec()), stamp: None });
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        // Made first, so that a failure below takes it out (`Drop`).
        let mut prepared = Prepared { path: path.to_path_buf(), temporary, placed: false, sealed: None, stamp: None };
        let mut file = options.open(&prepared.temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        prepared.stamp = file.metadata().ok().map(|meta| FileStamp::of(&Metadata::from(meta)));
        Ok(prepared)
    }

    /// The new bytes in the file's place, when it is still as `was` says
    /// (None: whatever it is now); else nothing is done and None returned (the
    /// file changed since it was read, or went). Quick, no byte written: meant
    /// to run under the lock its readers take. On Unix the old file is held
    /// open across the rename, to overwrite it once it has no name
    /// ([`Placed::finish`]); elsewhere it is not held, and never overwritten:
    /// Windows renames a file held open only at times, and nothing there can
    /// read zeros. A reader holding it a moment is waited for (`rename_over`).
    pub fn place(mut self, was: Option<FileStamp>) -> std::io::Result<Option<Placed>> {
        if let Some(was) = was
            && FileStamp::now(&self.path) != Some(was)
        {
            return Ok(None);
        }
        if let Some(bytes) = self.sealed.take() {
            files::write(&self.path, &bytes)?;
            self.placed = true;
            return Ok(Some(Placed { path: self.path.clone(), old: None, stamp: FileStamp::now(&self.path) }));
        }
        let temporary = self.temporary.clone();
        let placed = files::while_plain(&self.path.clone(), |path| {
            // Held for its overwrite; a file yours but read-only (a message copied
            // with its mode) made writable first, else its old bytes would stay
            // (review of 19 October 2026, F17).
            #[cfg(unix)]
            let old = std::fs::OpenOptions::new().write(true).open(path).ok().or_else(|| {
                let mut permissions = std::fs::metadata(path).ok()?.permissions();
                std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o600);
                std::fs::set_permissions(path, permissions).ok()?;
                std::fs::OpenOptions::new().write(true).open(path).ok()
            });
            #[cfg(not(unix))]
            let old: Option<std::fs::File> = None;
            rename_over(&temporary, path)?;
            Ok(old)
        })?;
        match placed {
            Some(old) => {
                self.placed = true;
                Ok(Some(Placed { path: self.path.clone(), old, stamp: self.stamp }))
            }
            None => {
                // The move sealed the file meanwhile (and maybe the new bytes waiting beside it): written through the door.
                let bytes = files::read(&self.temporary)?;
                files::write(&self.path, &bytes)?;
                self.placed = true;
                let _ = files::purge(&self.temporary);
                Ok(Some(Placed { path: self.path.clone(), old: None, stamp: FileStamp::now(&self.path) }))
            }
        }
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.placed && self.sealed.is_none() {
            let _ = std::fs::remove_file(&self.temporary);
        }
    }
}

/// A replacement made: what is left once the lock is let go. No reader that
/// takes that lock holds the old file then (it reads within its own hold,
/// by the file's name, which names the new file), and a reader that does not
/// reads through [`read_whole`], which never returns what follows.
#[derive(Debug)]
pub struct Placed {
    path: PathBuf,
    old: Option<std::fs::File>,
    stamp: Option<FileStamp>,
}

impl Placed {
    /// The file that took the path's place, as it was written: what the path
    /// names after another version replaces it is another file.
    pub fn stamp(&self) -> Option<FileStamp> {
        self.stamp
    }

    /// The new name on the disk (after a crash, the folder names the new
    /// file); then the old file, without a name now, overwritten with zeros
    /// and on the disk before it goes. Kept whole while it has another name
    /// (a hard link): that name's own replacement overwrites it. A filesystem
    /// that writes each change elsewhere (copy on write: Btrfs, ZFS, APFS;
    /// F2FS on phones; snapshots) and a flash disk's own remapping keep the old
    /// blocks until they are reused: only the disk's encryption makes those
    /// unreadable.
    pub fn finish(mut self) {
        if files::is_sealed(&self.path) {
            return;
        }
        #[cfg(unix)]
        if let Some(folder) = self.path.parent().and_then(|p| std::fs::File::open(if p.as_os_str().is_empty() { Path::new(".") } else { p }).ok()) {
            let _ = folder.sync_all();
        }
        if let Some(old) = self.old.as_mut() {
            overwrite(old);
        }
    }
}

/// A file taken away, its bytes overwritten with zeros first, where the
/// filesystem lets them be (what [`Placed::finish`] says of copy on write
/// and flash disks holds here too): a decrypted attachment leaving the cache
/// (docs/client.md, "What a disk keeps"). A link is taken away alone, never
/// what it points to; a file with another name is left whole for that name.
pub fn remove_wiping(path: &Path) -> std::io::Result<()> {
    // Sealed: purged, every version and copy with it.
    if files::is_sealed(path) {
        return files::purge(path);
    }
    match files::while_plain(path, remove_wiping_plain)? {
        Some(()) => Ok(()),
        None => files::purge(path),
    }
}

fn remove_wiping_plain(path: &Path) -> std::io::Result<()> {
    if !std::fs::symlink_metadata(path)?.file_type().is_file() {
        return std::fs::remove_file(path);
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NOFOLLOW);
    let Ok(mut file) = options.open(path) else { return std::fs::remove_file(path) };
    // Its name first where a file lives on without one (Unix): no reader finds the zeros.
    #[cfg(unix)]
    {
        std::fs::remove_file(path)?;
        overwrite(&mut file);
        Ok(())
    }
    #[cfg(not(unix))]
    {
        overwrite(&mut file);
        drop(file);
        std::fs::remove_file(path)
    }
}

/// A folder taken away, each file in it overwritten first ([`remove_wiping`]).
/// On Unix the files are reached through the folders' own descriptors, each
/// opened without following a link (`openat`, `O_NOFOLLOW`): a folder
/// swapped for a link meanwhile leads nowhere else; then the folder goes
/// through the standard library's `remove_dir_all`, which is safe against
/// the same swap (review of wt/mail, F9). A file with another name is left
/// whole for that name.
pub fn remove_dir_wiping(dir: &Path) -> std::io::Result<()> {
    if files::is_sealed(dir) {
        return files::purge_dir(dir);
    }
    if !std::fs::symlink_metadata(dir)?.file_type().is_dir() {
        return std::fs::remove_file(dir);
    }
    #[cfg(unix)]
    {
        if let Some(folder) = beneath::open_folder(None, dir.as_os_str()) {
            beneath::wipe(&folder, dir, 0);
        }
        std::fs::remove_dir_all(dir)
    }
    #[cfg(not(unix))]
    {
        for entry in std::fs::read_dir(dir)?.filter_map(Result::ok) {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => remove_dir_wiping(&path)?,
                _ => remove_wiping(&path)?,
            }
        }
        std::fs::remove_dir(dir)
    }
}

/// Files under a folder reached by descriptors (`remove_dir_wiping`).
#[cfg(unix)]
mod beneath {
    use std::ffi::{CString, OsStr};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    /// How deep folders are followed.
    const DEEPEST: usize = 16;

    fn at(parent: Option<&OwnedFd>, name: &OsStr, flags: libc::c_int) -> Option<OwnedFd> {
        let name = CString::new(name.as_bytes()).ok()?;
        let base = parent.map_or(libc::AT_FDCWD, AsRawFd::as_raw_fd);
        // SAFETY: a valid descriptor or AT_FDCWD, and a zero-terminated name living through the call.
        let fd = unsafe { libc::openat(base, name.as_ptr(), flags | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        // SAFETY: a descriptor openat just gave, owned by nothing else.
        (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
    }

    /// A folder, opened without following a link.
    pub(super) fn open_folder(parent: Option<&OwnedFd>, name: &OsStr) -> Option<OwnedFd> {
        at(parent, name, libc::O_RDONLY | libc::O_DIRECTORY)
    }

    /// Each file under `folder` overwritten where it has no other name; the
    /// names read at `path`, every file and folder opened from `folder` itself.
    pub(super) fn wipe(folder: &OwnedFd, path: &Path, depth: usize) {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if depth < DEEPEST
                        && let Some(inner) = open_folder(Some(folder), &name)
                    {
                        wipe(&inner, &path.join(&name), depth + 1);
                    }
                }
                Ok(kind) if kind.is_file() => {
                    if let Some(fd) = at(Some(folder), &name, libc::O_WRONLY) {
                        let mut file = std::fs::File::from(fd);
                        super::overwrite_with_links(&mut file, 1);
                    }
                }
                // A link, a socket: taken away whole by remove_dir_all, never followed.
                _ => {}
            }
        }
    }
}

/// A file without a name left, its bytes overwritten with zeros, on the disk.
fn overwrite(file: &mut std::fs::File) {
    overwrite_with_links(file, 0);
}

/// A file with `links` names (0: none left; 1: the one it is reached by),
/// its bytes overwritten with zeros, on the disk; one with more names is
/// left whole for the others.
fn overwrite_with_links(file: &mut std::fs::File, links: u64) {
    use std::io::{Seek, Write};
    let Ok(meta) = file.metadata() else { return };
    if !meta.is_file() {
        return;
    }
    // Another name still holds it: left whole for that name.
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&meta) > links {
        return;
    }
    #[cfg(not(unix))]
    let _ = links;
    let zeros = [0u8; 64 * 1024];
    let mut left = meta.len();
    if file.seek(std::io::SeekFrom::Start(0)).is_err() {
        return;
    }
    while left > 0 {
        let n = usize::try_from(left.min(zeros.len() as u64)).unwrap_or(zeros.len());
        if file.write_all(&zeros[..n]).is_err() {
            return;
        }
        left -= n as u64;
    }
    let _ = file.sync_all();
}

/// How many times a file replaced while it was read is read again before
/// that is said ("Interrupted").
const READ_AGAIN: usize = 8;

/// A file's bytes as one of its versions held them whole, never the zeros
/// [`Placed::finish`] writes over the file it replaced: read through its
/// descriptor, then checked that the file read still has a name and that
/// `path` names it (`still_named`); else read again, a few times. A file
/// replaced while it was read has no name, and its bytes may be zeros by
/// then; one replaced after it was read is an older version: both are read
/// again. Where a file has no number to tell (Windows), read once: there
/// nothing is overwritten.
pub fn read_whole(path: &Path) -> std::io::Result<Vec<u8>> {
    read_whole_with(path).map(|(bytes, _)| bytes)
}

/// [`read_whole`], with what the descriptor said of the file read, after the
/// read: its size and time are those of the bytes returned.
pub fn read_whole_with(path: &Path) -> std::io::Result<(Vec<u8>, Metadata)> {
    // Sealed: a read is of one generation whole already.
    if files::is_sealed(path) {
        return files::read_with_metadata(path);
    }
    read_through(path, &mut |path| std::fs::File::open(path)).map(|(bytes, meta)| (bytes, Metadata::from(meta)))
}

/// [`read_whole_with`], and never an earlier version in the file's place
/// (`files::read_current_with_metadata`).
pub fn read_whole_current_with(path: &Path) -> std::io::Result<(Vec<u8>, Metadata)> {
    if files::is_sealed(path) {
        return files::read_current_with_metadata(path);
    }
    read_whole_with(path)
}

/// [`read_whole_with`], each file opened by `open` (a test replaces the file
/// between its opening and its reading).
fn read_through(path: &Path, open: &mut dyn FnMut(&Path) -> std::io::Result<std::fs::File>) -> std::io::Result<(Vec<u8>, std::fs::Metadata)> {
    use std::io::Read;
    for _ in 0..READ_AGAIN {
        let mut file = open(path)?;
        let mut bytes = Vec::with_capacity(file.metadata().map_or(0, |m| usize::try_from(m.len()).unwrap_or(0)));
        file.read_to_end(&mut bytes)?;
        let held = file.metadata()?;
        if still_named(path, &held) {
            return Ok((bytes, held));
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::Interrupted, format!("{}: replaced each time it was read", path.display())))
}

/// `from` copied to `to` as one of its versions held it whole, with
/// [`read_whole`]'s check: through its descriptor, then again, a few times,
/// when the file copied lost its name meanwhile or `from` names another one.
/// `to` is made yours alone (on Unix). Returns the bytes copied.
pub fn copy_whole(from: &Path, to: &Path) -> std::io::Result<u64> {
    if files::is_sealed(from) || files::is_sealed(to) {
        return files::copy(from, to);
    }
    for _ in 0..READ_AGAIN {
        let mut source = std::fs::File::open(from)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut target = options.open(to)?;
        let copied = std::io::copy(&mut source, &mut target)?;
        let held = source.metadata()?;
        if still_named(from, &held) {
            return Ok(copied);
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::Interrupted, format!("{}: replaced each time it was copied", from.display())))
}

/// Whether the file read through a descriptor (`held`: what it says after
/// the read) still has a name, and `path` is it.
fn still_named(path: &Path, held: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        held.nlink() > 0 && std::fs::metadata(path).is_ok_and(|named| named.dev() == held.dev() && named.ino() == held.ino())
    }
    #[cfg(not(unix))]
    {
        let _ = (path, held);
        true
    }
}

/// Whether a writer of `path` takes its lock here (its hidden lock file is
/// there): for files the sharing writes without it otherwise (a note, which
/// most writers do not lock), so that a file one of Sioul's own writers
/// changes under its lock (the letters' list) is written under it too.
pub fn has_lock(path: &Path) -> bool {
    lock_path(path).exists()
}

/// Where `path`'s lock is: beside it (`.<name>.lock`), or, for a sealed file,
/// under its store's `sealed/.locks/` with an opaque name.
fn lock_path(path: &Path) -> PathBuf {
    if let Some(place) = files::lock_place(path) {
        return place;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    path.with_file_name(format!(".{name}.lock"))
}

thread_local! {
    /// The locks this thread holds: one taken again inside (a writer calling
    /// another of the same file) is already held, never waited for.
    static HELD: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Why `with_lock` did not run a write: its lock could not be taken where
/// the write itself could still have gone through (a folder Sioul may write
/// in, a lock file it cannot open there, or a file system that refuses
/// locks). Writing then could let two writers each write over the other's
/// change, so nothing is written and this is said instead.
#[derive(Debug)]
pub struct LockRefused {
    path: PathBuf,
    error: std::io::Error,
}

impl LockRefused {
    /// The file whose write was refused.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl std::fmt::Display for LockRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} was left as it is: Sioul could not make sure that nothing else writes it at the same time ({}). Nothing was lost; try again in a moment.", self.path.display(), self.error)
    }
}

impl std::error::Error for LockRefused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl From<LockRefused> for String {
    fn from(refused: LockRefused) -> String {
        refused.to_string()
    }
}

impl From<LockRefused> for std::io::Error {
    fn from(refused: LockRefused) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::ResourceBusy, refused)
    }
}

/// What a writer under a lock gives back when the lock is refused
/// (`LockRefused`): an error of its own kind. Implemented for every `Result`
/// whose error a `LockRefused` turns into (`String`, `std::io::Error`, …), so
/// that a write that matters can never run without its lock.
pub trait Refusable {
    /// The lock on `refused.path()` could not be taken: `f` did not run.
    fn refused(refused: LockRefused) -> Self;
}

impl<T, E: From<LockRefused>> Refusable for Result<T, E> {
    fn refused(refused: LockRefused) -> Self {
        Err(refused.into())
    }
}

/// `then`, told what taking the lock on `path` (its file at `lock`), waited
/// for, found: `Ok(true)` held until `then` returns; `Ok(false)` moot, no
/// lock and no write of `path` that could go through either (each case below);
/// `Err` refused, where a write could go through without it.
///
/// A lock is refused, and the write with it, wherever the write could still
/// go through without it. It is moot, and the writer runs, only where the
/// write of `path` is bound to fail as well, so that running it costs
/// nothing and lets it say the failure in its own words:
///
/// - `path`'s folder is missing and is not one of Sioul's own (a drive not
///   plugged in): it is never made by a lock, and a write finds it missing
///   (`files::unreachable`);
/// - the file system is read-only: no write goes through on it;
/// - the folder refuses to be written (its rights): nothing can be made,
///   renamed or removed in it, and `path` itself is missing or cannot be
///   written either (checked), so neither a write beside and renamed nor a
///   write in place goes through. With `path` writable in place there, the
///   lock is refused.
///
/// Everything else that keeps the lock from being made or taken (a lock file
/// another user made, a file system that does not lock, a full disk, a sealed
/// file whose store is not open here) is a refusal.
fn take<R>(path: &Path, lock: &Path, then: impl FnOnce(std::io::Result<bool>) -> R) -> R {
    // A sealed file while its store is not open here (a step that runs before
    // the keyring opens): refused, and nothing made. A lock beside it would
    // make its folder and name the file in clear, and a writer of somewhere
    // else under it (a lock named after a step) would run without a lock.
    let sealed = match files::lock_place_or_closed(path) {
        Ok(place) => place.is_some(),
        Err(closed) => return then(Err(closed)),
    };
    // A plain file's lock is beside it, in its folder; a sealed one's in its
    // store's `.locks/`, one of Sioul's own: only that one is made, never a
    // folder of the file's own name in clear.
    let folder = match (sealed, path.parent()) {
        (true, _) => lock.parent(),
        (false, Some(parent)) if files::exists(parent) || files::inside_sioul(parent) => Some(parent),
        // Missing and the person's own: never made by a lock (a write finds it missing).
        (false, _) => return then(Ok(false)),
    };
    if let Some(folder) = folder
        && let Err(e) = std::fs::create_dir_all(folder)
    {
        return then(moot_or_refused(path, folder, e));
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    // Empty, it says nothing; yours alone all the same, as what it guards is (0600 on Unix).
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    #[cfg(test)]
    let opened = if REFUSE_OPEN.with(std::cell::Cell::get) { Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)) } else { options.open(lock) };
    #[cfg(not(test))]
    let opened = options.open(lock);
    let file = match opened {
        Ok(file) => file,
        Err(e) => return then(moot_or_refused(path, lock.parent().unwrap_or(Path::new(".")), e)),
    };
    if let Err(e) = lock_waiting(|| file.try_lock(), || file.lock(), lock, crate::sealed::on_window_thread()) {
        return then(Err(e));
    }
    let out = then(Ok(true));
    let _ = file.unlock();
    out
}

/// How long the window's thread waits for a lock another thread or program
/// holds: then the lock is refused, so that the window never stops
/// answering on a file (the Windows hang of 8 December 2026).
pub const WINDOW_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// How long any other thread waits for a lock before the log says which
/// one it waits for (it goes on waiting).
pub const SAID_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

/// A lock file locked (`try_lock`, else `lock` that waits), `lock` being its
/// place. On the window's thread (`window`), `WINDOW_WAIT` at most, then a
/// refusal that says the file is busy; elsewhere as long as it takes, the log
/// saying so past `SAID_AFTER` (the lock's place, never what it guards).
fn lock_waiting(try_lock: impl Fn() -> Result<(), files::TryLockError>, lock_now: impl Fn() -> std::io::Result<()>, lock: &Path, window: bool) -> std::io::Result<()> {
    let begin = std::time::Instant::now();
    loop {
        match try_lock() {
            Ok(()) => break,
            Err(files::TryLockError::WouldBlock) => {}
            Err(files::TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(files::TryLockError::Error(e)) => return Err(e),
        }
        let waited = begin.elapsed();
        if window && waited >= WINDOW_WAIT {
            eprintln!("sioul-lock: the window's thread did not wait for {} (held elsewhere for over {} ms)", crate::logline::file(&lock), WINDOW_WAIT.as_millis());
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the file is busy: another part of Sioul, or another Sioul program, is using it"));
        }
        if !window && waited >= SAID_AFTER {
            // Said once: the wait below lasts until the lock is taken.
            eprintln!("sioul-lock: waiting for {} for {} s: another thread or program holds it", crate::logline::file(&lock), waited.as_secs());
            // Long held: waited for as before, without looking again and again.
            loop {
                match lock_now() {
                    Ok(()) => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                }
            }
            eprintln!("sioul-lock: {} taken after {} s", crate::logline::file(&lock), begin.elapsed().as_secs());
            break;
        }
        // Short first, so that a lock held a moment costs a moment.
        std::thread::sleep(std::time::Duration::from_millis(if waited < std::time::Duration::from_millis(50) { 1 } else { 10 }));
    }
    Ok(())
}

/// For a writer's test (the audit of 24 December 2026): `path` made a file
/// that does not read, in each way one can (text cut short, bytes that are
/// no text), and `write` run over it: each must be refused with the
/// writers' error, and the file left byte for byte.
#[cfg(test)]
pub(crate) fn assert_left_whole<R: std::fmt::Debug>(path: &Path, write: impl Fn() -> Result<R, String>) {
    let kinds: [&[u8]; 3] = [b"[[[ a hand edit cut short = \"", b"{\"cut short\": [1, 2", b"\xff\xfe\x00 not text \xc3"];
    for bytes in kinds {
        if let Some(parent) = path.parent() {
            files::create_dir_all(parent).unwrap();
        }
        files::write(path, bytes).unwrap();
        let refused = write();
        assert!(refused.as_ref().is_err_and(|e| e.contains("nothing was written")), "{}: {refused:?}", path.display());
        assert_eq!(files::read(path).unwrap(), bytes, "{}: left byte for byte", path.display());
    }
    let _ = files::remove_file(path);
}

#[cfg(test)]
thread_local! {
    /// A test's lock files that cannot be opened, as one another user made.
    static REFUSE_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A lock that could not be made in `folder` (`error`): moot (`Ok(false)`)
/// where no write of `path` can go through there either (`take`), refused
/// (`Err`) elsewhere.
fn moot_or_refused(path: &Path, folder: &Path, error: std::io::Error) -> std::io::Result<bool> {
    match error.kind() {
        std::io::ErrorKind::ReadOnlyFilesystem => Ok(false),
        // `path` missing, or there and refusing writes itself.
        std::io::ErrorKind::PermissionDenied if !writable(folder) && !(files::exists(path) && writable(path)) => Ok(false),
        _ => Err(error),
    }
}

/// Whether this user may write `place`: make files in a folder, or write a
/// file in place (its rights).
fn writable(place: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(name) = std::ffi::CString::new(place.as_os_str().as_bytes()) else { return true };
        // SAFETY: a C string this function owns, alive for the call.
        unsafe { libc::access(name.as_ptr(), libc::W_OK) == 0 }
    }
    #[cfg(not(unix))]
    {
        // Windows' rights are not read here: a place is taken as writable,
        // so that a lock it refuses is a refusal, never moot.
        let _ = place;
        true
    }
}

/// `f`, with the lock on `path` held: other threads and programs wait for it.
/// Taken again by the thread holding it, it is held already.
///
/// Where the lock cannot be taken, `f` runs only when no write of `path` can
/// go through anyway (`take` lists those cases: a missing folder that is the
/// person's own, a read-only file system, a folder and a file that refuse to
/// be written): `f` then fails as it would have, in its own words. Everywhere
/// else `f` does not run, and the caller gets a calm error (`LockRefused`):
/// a write that matters never goes through without its lock.
pub fn with_lock<T: Refusable>(path: &Path, f: impl FnOnce() -> T) -> T {
    let lock = lock_path(path);
    if HELD.with(|held| held.borrow().contains(&lock)) {
        return f();
    }
    struct Holding(PathBuf);
    impl Drop for Holding {
        fn drop(&mut self) {
            HELD.with(|held| held.borrow_mut().retain(|p| *p != self.0));
        }
    }
    take(path, &lock.clone(), |taken| match taken {
        Err(error) => T::refused(LockRefused { path: path.to_path_buf(), error }),
        Ok(_) => {
            HELD.with(|held| held.borrow_mut().push(lock.clone()));
            let holding = Holding(lock);
            let out = f();
            drop(holding);
            out
        }
    })
}

/// `with_lock` for a writer of the window that returns what went wrong, ""
/// when it went through: a refused lock is its sentence.
pub fn with_lock_said(path: &Path, f: impl FnOnce() -> String) -> String {
    let said: Result<String, LockRefused> = with_lock(path, || Ok(f()));
    said.unwrap_or_else(|refused| refused.to_string())
}

/// `f`, with the lock on `path` held where it can be taken, and run all the
/// same where it cannot: only for a file that saves work and holds nothing
/// of the person's own (a cache rebuilt from what it caches, a memory of
/// when a look was made). Each one is written whole beside and renamed, so
/// two writers without the lock leave one of their two copies whole, never
/// a mix; what the other one added is worked out again on the next look.
/// Each caller says, where it calls, why its file is such a one.
pub fn with_lock_or_unlocked<T>(path: &Path, f: impl FnOnce() -> T) -> T {
    let mut f = Some(f);
    let held: Result<Option<T>, LockRefused> = with_lock(path, || Ok(f.take().map(|f| f())));
    if let Ok(Some(out)) = held {
        return out;
    }
    // Refused: `f` did not run, and runs now without the lock.
    match f {
        Some(f) => f(),
        None => unreachable!("f ran under the lock"),
    }
}

/// A TOML file as it was read, kept beside the state read from it (a field
/// that serde skips): saved, only what changed since it was read is written
/// over what the file holds then (`save_merged`), so that a change your other
/// devices brought in meanwhile (the sharing writes under the same lock)
/// stays. Equal to any other, so that it changes no comparison of the state.
#[derive(Clone, Default)]
pub struct Read(Option<std::sync::Arc<toml::Table>>);

impl Read {
    /// The file's text, as read.
    pub fn of(text: &str) -> Read {
        Read(text.parse::<toml::Table>().ok().map(std::sync::Arc::new))
    }
}

impl PartialEq for Read {
    fn eq(&self, _: &Read) -> bool {
        true
    }
}

impl Eq for Read {}

impl std::fmt::Debug for Read {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Read")
    }
}

/// `state` written into `path`, under its lock, the file read again first:
/// what changed from `read` (the file as it was read) to `state` is set over
/// what the file holds now, field by field (a list as a set: what was added
/// added, what was taken out taken out; a list or table missing on one side
/// is an empty one, as a state skips an empty field); the rest stays as the
/// file holds it. A file missing when it was read is read as empty. Nothing
/// read before that could be merged (a file that did not read): `state`
/// whole. Written beside, then moved. A file there now that cannot be read
/// or parsed is never written over: an error says so, and what would have
/// been written is set aside beside it (`set_aside`).
pub fn save_merged<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, read: &Read, state: &T) -> Result<(), String> {
    save_merged_by(path, read, state, |_, _| {})
}

/// The same, `settle` then given the merged table and the file as it was
/// just before (none when missing): for what a field-by-field merge cannot
/// say (a mark that must never go backwards).
pub fn save_merged_by<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, read: &Read, state: &T, settle: impl FnOnce(&mut toml::Table, Option<&toml::Table>)) -> Result<(), String> {
    saved(path, read, state, settle, Whose::Yours).map(|_| ())
}

/// `save_merged` for a state file of Sioul's own (its memory of where the
/// Porch was closed, of today's choices, of a pause: `state::PorchState`,
/// `today::Today`, `quiet::Overrides`), never for what you wrote or said
/// (tasks, notes, money, configuration). A file there that will never parse
/// (its text is not TOML, not text at all, or a sealed copy that is damaged)
/// would refuse every later save: it is moved aside once, whole, as
/// `<name>.broken-<time>`, and the new state written in its place.
/// `Ok(Some(copy))` names where it went, to be said once
/// (`broken_set_aside`); a file that could not be read for another reason
/// (its rights, a disk that failed one read) is refused as `save_merged`
/// refuses it, since it may read again.
pub fn save_state_merged<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, read: &Read, state: &T) -> Result<Option<PathBuf>, String> {
    save_state_merged_by(path, read, state, |_, _| {})
}

/// `save_state_merged` with a `settle`, as `save_merged_by`.
pub fn save_state_merged_by<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, read: &Read, state: &T, settle: impl FnOnce(&mut toml::Table, Option<&toml::Table>)) -> Result<Option<PathBuf>, String> {
    saved(path, read, state, settle, Whose::Sioul)
}

/// The sentence that says a state file of Sioul's own was moved aside
/// (`save_state_merged` gave `copy`), in the words of `tr`.
pub fn broken_set_aside(tr: &crate::i18n::Translator, path: &Path, copy: &Path) -> String {
    let mut args = crate::i18n::args();
    args.set("file", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    args.set("copy", copy.display().to_string());
    tr.text("state-file-set-aside", Some(&args))
}

/// Whose a file `saved` writes is: Sioul's own state, moved aside when it
/// never parses, or yours, never written over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whose {
    Sioul,
    Yours,
}

fn saved<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, read: &Read, state: &T, settle: impl FnOnce(&mut toml::Table, Option<&toml::Table>), whose: Whose) -> Result<Option<PathBuf>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let new = match toml::Value::try_from(state).map_err(|e| e.to_string())? {
        toml::Value::Table(table) => table,
        _ => return Err(format!("{}: not a table", path.display())),
    };
    // What of the file as read this Sioul knows: read into `T` and written
    // again. A field it does not know (a newer Sioul's) is never taken out.
    let known: Option<toml::Table> = read.0.as_ref().and_then(|base| T::deserialize(toml::Value::Table((**base).clone())).ok()).and_then(|t| toml::Value::try_from(&t).ok()).and_then(|v| match v {
        toml::Value::Table(table) => Some(table),
        _ => None,
    });
    with_lock(path, || {
        // Missing, it is written whole. There but unreadable or unparseable
        // (a disk that failed a read, a hand edit cut short, a newer format),
        // yours is never written over: what this one would have written is
        // set aside beside it, and said. Sioul's own that will never parse
        // is moved aside whole, and the state written new.
        let mut broken = None;
        let current = match files::read_to_string(path) {
            Ok(text) => match text.parse::<toml::Table>() {
                Ok(table) => Some(table),
                Err(e) if whose == Whose::Sioul => {
                    broken = Some(move_broken(path).map_err(|moved| set_aside(path, &new, &format!("it does not read as Sioul writes it ({}), and it could not be moved aside ({moved})", e.message().trim())))?);
                    None
                }
                Err(e) => return Err(set_aside(path, &new, &format!("it does not read as Sioul writes it ({})", e.message().trim()))),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            // Not text, or a sealed copy whose seal does not open: it will never read.
            Err(e) if whose == Whose::Sioul && e.kind() == std::io::ErrorKind::InvalidData => {
                broken = Some(move_broken(path).map_err(|moved| set_aside(path, &new, &format!("it could not be read ({e}), and it could not be moved aside ({moved})")))?);
                None
            }
            Err(e) => return Err(set_aside(path, &new, &format!("it could not be read ({e})"))),
        };
        let mut table = match (&read.0, &current) {
            (Some(base), Some(current)) => {
                let mut merged = current.clone();
                merge(&mut merged, base, &new, known.as_ref());
                merged
            }
            _ => new.clone(),
        };
        settle(&mut table, current.as_ref());
        if let Some(parent) = path.parent() {
            files::create_dir_all(parent).map_err(fail)?;
        }
        let text = toml::to_string(&table).map_err(|e| e.to_string())?;
        if files::is_sealed(path) {
            let done = files::write(path, text).map(|()| broken).map_err(fail);
            if let Ok(Some(copy)) = &done {
                eprintln!("{} did not read and was moved aside as {}; a new one was written.", crate::logline::file(&path), crate::logline::file(&copy));
            }
            return done;
        }
        let written = files::while_plain(path, |path| {
            let temporary = path.with_file_name(format!(".{}.sioul.tmp", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            std::fs::write(&temporary, &text)?;
            rename_over(&temporary, path)
        })
        .map_err(fail)?;
        let done = match written {
            Some(()) => Ok(broken),
            None => files::write(path, text).map(|()| broken).map_err(fail),
        };
        // In the log too, whatever the caller says: a caller in the background says nothing.
        if let Ok(Some(copy)) = &done {
            eprintln!("{} did not read and was moved aside as {}; a new one was written.", crate::logline::file(&path), crate::logline::file(&copy));
        }
        done
    })
}

/// A state file of Sioul's own that will never parse, moved aside whole as
/// `<name>.broken-<time>` (`-<n>` added when that name is taken): where it went.
fn move_broken(path: &Path) -> std::io::Result<PathBuf> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut copy = path.with_file_name(format!("{name}.broken-{stamp}"));
    let mut n = 1;
    while files::exists(&copy) {
        copy = path.with_file_name(format!("{name}.broken-{stamp}-{n}"));
        n += 1;
    }
    files::rename(path, &copy)?;
    Ok(copy)
}

/// What a save would have written to `path` (`new`) set aside beside it,
/// in a file of its own that nothing reads as a list (`<name>.not-saved-<time>`),
/// since `path` could not be read (`why`): the sentence that says so. The
/// file stays as it is, for the person or the next read to settle. When the
/// newest copy set aside already holds the same text, no other is made:
/// saves refused one after the other leave one copy each time it changes,
/// not one per save.
fn set_aside(path: &Path, new: &toml::Table, why: &str) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let text = match toml::to_string(new) {
        Ok(text) => text,
        Err(e) => return format!("{} was left as it is, since {why}: nothing was written over it. What was to be saved could not be kept beside it either ({e}).", path.display()),
    };
    let same = newest_set_aside(path, &name).filter(|copy| files::read_to_string(copy).is_ok_and(|kept| kept == text));
    let (copy, kept) = match same {
        Some(copy) => (copy, Ok(())),
        None => {
            let copy = path.with_file_name(format!("{name}.not-saved-{stamp}"));
            let kept = files::write(&copy, &text).map_err(|e| e.to_string());
            (copy, kept)
        }
    };
    match kept {
        Ok(()) => format!("{} was left as it is, since {why}: nothing was written over it. What was to be saved is kept beside it, in {}.", path.display(), copy.display()),
        Err(e) => format!("{} was left as it is, since {why}: nothing was written over it. What was to be saved could not be kept beside it either ({e}).", path.display()),
    }
}

/// The newest `<name>.not-saved-<time>` beside `path`, if any.
fn newest_set_aside(path: &Path, name: &str) -> Option<PathBuf> {
    let folder = path.parent()?;
    let prefix = format!("{name}.not-saved-");
    files::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file = entry.file_name().to_string_lossy().to_string();
            let stamp: u64 = file.strip_prefix(&prefix)?.parse().ok()?;
            Some((stamp, entry.path()))
        })
        .max_by_key(|(stamp, _)| *stamp)
        .map(|(_, copy)| copy)
}

static EMPTY: std::sync::LazyLock<toml::Table> = std::sync::LazyLock::new(toml::Table::new);

/// What changed from `base` to `new`, set over `current`. A list or a table
/// on one side only stands against an empty one on the other: emptied, it
/// takes out what it held, never what another writer added since; filled
/// from nothing, it adds to what another writer put there.
///
/// `known`: the base as the state's type reads it (none: all of it); a key of
/// the base it does not hold, nor `new`, is one that type does not know,
/// left as `current` holds it.
fn merge(current: &mut toml::Table, base: &toml::Table, new: &toml::Table, known: Option<&toml::Table>) {
    let keys: std::collections::BTreeSet<String> = base.keys().chain(new.keys()).filter(|key| new.contains_key(*key) || known.is_none_or(|known| known.contains_key(*key)) || !base.contains_key(*key)).cloned().collect();
    let no_list = toml::Value::Array(Vec::new());
    let no_table = toml::Value::Table(toml::Table::new());
    for key in keys {
        let (before, after) = match (base.get(&key), new.get(&key)) {
            (Some(before @ toml::Value::Array(_)), None) => (Some(before), Some(&no_list)),
            (None, Some(after @ toml::Value::Array(_))) => (Some(&no_list), Some(after)),
            (Some(before @ toml::Value::Table(_)), None) => (Some(before), Some(&no_table)),
            (None, Some(after @ toml::Value::Table(_))) => (Some(&no_table), Some(after)),
            pair => pair,
        };
        match (before, after) {
            (before, after) if before == after => {}
            (Some(toml::Value::Table(before)), Some(toml::Value::Table(after))) => match current.get_mut(&key) {
                Some(toml::Value::Table(inner)) => {
                    merge(inner, before, after, known.map(|k| k.get(&key).and_then(toml::Value::as_table).unwrap_or(&*EMPTY)));
                    if inner.is_empty() && !new.contains_key(&key) {
                        current.remove(&key);
                    }
                }
                _ if after.is_empty() && !new.contains_key(&key) => {}
                _ => {
                    current.insert(key, toml::Value::Table(after.clone()));
                }
            },
            (Some(toml::Value::Array(before)), Some(toml::Value::Array(after))) => match current.get_mut(&key) {
                Some(toml::Value::Array(inner)) => {
                    inner.retain(|item| !before.contains(item) || after.contains(item));
                    for item in after.iter().filter(|item| !before.contains(item)) {
                        if !inner.contains(item) {
                            inner.push(item.clone());
                        }
                    }
                    if inner.is_empty() && !new.contains_key(&key) {
                        current.remove(&key);
                    }
                }
                _ if after.is_empty() && !new.contains_key(&key) => {}
                _ => {
                    current.insert(key, toml::Value::Array(after.clone()));
                }
            },
            (_, Some(after)) => {
                current.insert(key, after.clone());
            }
            (_, None) => {
                current.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The audit of 24 December 2026 (review 38's R38-2 made one rule): each
    /// writer whose reader takes a file that does not read for empty refuses
    /// to write over it, with the writers' error, and leaves it byte for byte;
    /// a file missing is empty, and written. One case per file guarded at its
    /// `save` (those guarded where they read — meeting lines, the days of
    /// health, the sleep record, the lists left, the import mappings, your
    /// own time — have their own test beside them).
    #[test]
    fn every_writer_refuses_a_file_that_does_not_read() {
        crate::config::stand_ins_only();
        let dir = crate::config::data_dir().join(format!("load-to-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let at = |name: &str| dir.join(name);
        // Sioul's own memories and caches (places, the children's questions, the stars) are moved
        // aside instead (`set_aside_if_unreadable`, review 40 R40-2: `own_memories_that_do_not_read_are_moved_aside`).
        let switch = at("everywhere.toml");
        assert_left_whole(&switch, || crate::everywhere::Switch::default().save(&switch));
        let people = at("dnd-people.toml");
        assert_left_whole(&people, || crate::everywhere::People::default().save(&people));
        let filter = at("contact-filter.toml");
        assert_left_whole(&filter, || crate::contactfilter::Filter::default().save(&filter));
        let phone = at("phone-messages.toml");
        assert_left_whole(&phone, || crate::phonemsgs::Choices::default().save(&phone));
        let not_same = at("not-the-same.toml");
        assert_left_whole(&not_same, || crate::duplicates::NotTheSame::default().save(&not_same));
        let apps = at("app-notes.toml");
        assert_left_whole(&apps, || crate::appnotes::Choices::default().save(&apps));
        let aside = at("overlaps-set-aside.toml");
        assert_left_whole(&aside, || crate::overlaps::SetAside::default().save(&aside));
        let links = at("links.toml");
        assert_left_whole(&links, || crate::links::LocalLinks::default().save(&links));
        let mappings = at("contact-mappings.toml");
        assert_left_whole(&mappings, || crate::contactimport::Mappings::keep(&mappings, "bank", &["Name".to_string()], &[]));
        let journal = crate::invoice::series::Journal::own_path(&dir, "this-device");
        assert_left_whole(&journal, || crate::invoice::series::Journal::default().save(&dir, "this-device"));
        // Missing: empty, and written.
        assert!(crate::invoice::series::Journal::default().save(&dir, "this-device").is_ok() && journal.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 40 R40-3: a writer's refusal names its file, and the person's
    /// « Set it aside » moves that file aside whole, only inside Sioul's own
    /// folders, only while it does not read; the next write starts it new.
    #[test]
    fn a_refused_file_is_set_aside_at_the_person_s_word() {
        crate::config::stand_ins_only();
        let root = crate::config::data_dir();
        let dir = root.join(format!("set-aside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        files::create_dir_all(&dir).unwrap();
        let links = dir.join("links.toml");
        let bytes: &[u8] = b"[[[ a hand edit cut short";
        files::write(&links, bytes).unwrap();
        let refused = crate::links::LocalLinks::default().save(&links).unwrap_err();
        assert!(is_not_written(&refused), "{refused}");
        assert_eq!(not_written_path(&refused), Some(links.clone()));
        assert_eq!(not_written_path("Something else went wrong."), None);
        assert_eq!(set_aside_refused(&refused, &[dir.join("elsewhere")]), Err(NotSetAside::NotOwn), "outside Sioul's folders: refused");
        assert_eq!(set_aside_refused("Something else went wrong.", std::slice::from_ref(&root)), Err(NotSetAside::NoFile));
        let copy = set_aside_refused(&refused, std::slice::from_ref(&root)).unwrap();
        assert!(!links.exists() && files::read(&copy).unwrap() == bytes, "kept whole, byte for byte");
        assert_eq!(set_aside_refused(&refused, std::slice::from_ref(&root)), Err(NotSetAside::Gone), "moved already: not there");
        assert!(crate::links::LocalLinks::default().save(&links).is_ok(), "the next write starts it new");
        assert_eq!(set_aside_refused(&refused, std::slice::from_ref(&root)), Err(NotSetAside::ReadsAgain), "it reads again: nothing moved");
        // Bytes that are not text do not read: moved.
        files::write(&links, b"\xff\xfe not text").unwrap();
        assert!(set_aside_refused(&refused, std::slice::from_ref(&root)).is_ok(), "not text: moved aside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 41 R41-4: a refused file that cannot be opened (its rights: a file restored as
    /// another user) is never moved aside, whatever it holds: only a file that does not parse
    /// is.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_opened_is_never_set_aside() {
        use std::os::unix::fs::PermissionsExt as _;
        crate::config::stand_ins_only();
        let root = crate::config::data_dir();
        let dir = root.join(format!("set-aside-rights-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        files::create_dir_all(&dir).unwrap();
        let links = dir.join("links.toml");
        std::fs::write(&links, "[[[ cut short").unwrap();
        let refused = crate::links::LocalLinks::default().save(&links).unwrap_err();
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Run as the system's administrator, the rights stop nothing: nothing to test there.
        if std::fs::read(&links).is_err() {
            assert_eq!(set_aside_refused(&refused, std::slice::from_ref(&root)), Err(NotSetAside::CannotOpen));
            assert!(links.exists(), "left where it is");
            let moved = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().contains(".broken-")).count();
            assert_eq!(moved, 0, "nothing moved aside");
        }
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o600)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 40 R40-2: Sioul's own memories and caches that do not read are
    /// moved aside whole (`.broken-<time>`, byte for byte) and written new,
    /// so that the feature works again at once; an empty file (a 0-byte
    /// JSON, which serde refuses) is written over, nothing in it to keep;
    /// a missing one is written.
    #[test]
    fn own_memories_that_do_not_read_are_moved_aside() {
        crate::config::stand_ins_only();
        let dir = crate::config::data_dir().join(format!("own-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        files::create_dir_all(&dir).unwrap();
        let broken_beside = |path: &Path| -> Vec<PathBuf> {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let mut found: Vec<PathBuf> = std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{name}.broken-"))).collect();
            found.sort();
            found
        };
        let check = |path: &Path, write: &dyn Fn() -> Result<(), String>, reads: &dyn Fn() -> bool| {
            let kinds: [&[u8]; 3] = [b"[[[ a hand edit cut short = \"", b"{\"cut short\": [1, 2", b"\xff\xfe\x00 not text \xc3"];
            for bytes in kinds {
                for old in broken_beside(path) {
                    std::fs::remove_file(old).unwrap();
                }
                files::write(path, bytes).unwrap();
                assert!(write().is_ok(), "{}: written new", path.display());
                let aside = broken_beside(path);
                assert_eq!(aside.len(), 1, "{}: moved aside once", path.display());
                assert_eq!(files::read(&aside[0]).unwrap(), bytes, "{}: kept byte for byte", path.display());
                assert!(reads(), "{}: the new one reads, and keeps what was written", path.display());
            }
            // Empty: nothing to keep, written over; missing: written.
            for old in broken_beside(path) {
                std::fs::remove_file(old).unwrap();
            }
            files::write(path, b"").unwrap();
            assert!(write().is_ok() && broken_beside(path).is_empty() && reads(), "{}: an empty file is written over", path.display());
            files::remove_file(path).unwrap();
            assert!(write().is_ok() && reads(), "{}: a missing file is written", path.display());
        };
        let places = dir.join("places.toml");
        let mut found = crate::places::Places::default();
        found.set("1 rue de la Paix, Paris", None);
        check(&places, &|| found.save(&places), &|| crate::places::Places::load(&places).asked("1 rue de la Paix, Paris"));
        let asked = dir.join("holder-questions.toml");
        let mut questions = crate::holders::Asked::default();
        questions.said.insert("one".into());
        check(&asked, &|| questions.save(&asked), &|| crate::holders::Asked::load(&asked).said.contains("one"));
        let stars = dir.join("stars.json");
        let memory = crate::stars::Memory { unmatched: 3, ..crate::stars::Memory::default() };
        check(&stars, &|| memory.save(&stars), &|| crate::stars::Memory::load(&stars).unmatched == 3);
        // A 0-byte JSON reads as empty (a first look), and is no error to write over.
        files::write(&stars, b"").unwrap();
        assert_eq!(crate::stars::Memory::load(&stars), crate::stars::Memory::default());
        assert_eq!(set_aside_if_unreadable::<crate::stars::Memory>(&stars, Form::Json), Ok(None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// TODO §4 (10 November 2026): a decrypted attachment leaving the cache
    /// is overwritten first. A reader that held it open reads zeros; a link
    /// goes alone, what it named left whole; a file with another name stays
    /// whole for it; a folder goes with each file in it overwritten.
    #[cfg(unix)]
    #[test]
    fn a_file_taken_away_is_overwritten_first() {
        use std::io::Read;
        let base = std::env::temp_dir().join(format!("sioul-remove-wiping-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let cache = base.join("cache").join("0123");
        std::fs::create_dir_all(cache.join("inner")).unwrap();
        let (file, inner) = (cache.join("lease.pdf"), cache.join("inner").join("scan.png"));
        std::fs::write(&file, "The secret clause is on page four.").unwrap();
        std::fs::write(&inner, "The second secret.").unwrap();
        let mut held = std::fs::File::open(&file).unwrap();
        let mut held_inner = std::fs::File::open(&inner).unwrap();
        // A link to a file of yours elsewhere, and a file with a second name.
        let yours = base.join("yours.txt");
        std::fs::write(&yours, "Yours, untouched.").unwrap();
        std::os::unix::fs::symlink(&yours, cache.join("link.txt")).unwrap();
        let kept = base.join("kept.txt");
        std::fs::write(&kept, "Kept by its other name.").unwrap();
        std::fs::hard_link(&kept, cache.join("twice.txt")).unwrap();
        remove_dir_wiping(&base.join("cache").join("0123")).unwrap();
        assert!(!cache.exists());
        let mut read = String::new();
        held.read_to_string(&mut read).unwrap();
        assert!(!read.is_empty() && read.bytes().all(|b| b == 0), "{read:?}");
        let mut read = String::new();
        held_inner.read_to_string(&mut read).unwrap();
        assert!(read.bytes().all(|b| b == 0), "{read:?}");
        assert_eq!(std::fs::read_to_string(&yours).unwrap(), "Yours, untouched.");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "Kept by its other name.");
        // One file alone, and one already gone: said.
        std::fs::write(base.join("one.txt"), "x").unwrap();
        remove_wiping(&base.join("one.txt")).unwrap();
        assert!(!base.join("one.txt").exists() && remove_wiping(&base.join("one.txt")).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// The race main's final pass met (19 October 2026), made to happen: a
    /// reader opens a copy, the copy is replaced and its old bytes overwritten
    /// before the reader reads. Read through that descriptor alone, the
    /// reader gets the zeros; `read_whole` sees that the file it read has no
    /// name any more, and reads again: the new bytes, never the zeros.
    #[cfg(unix)]
    #[test]
    fn a_file_replaced_between_its_opening_and_its_reading_is_read_again() {
        use std::io::Read;
        let base = std::env::temp_dir().join(format!("sioul-read-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("a1.eml");
        std::fs::write(&path, "The secret clause is on page four.").unwrap();
        let mut plain = std::fs::File::open(&path).unwrap();
        let mut opened = 0;
        let (bytes, held) = read_through(&path, &mut |path| {
            let file = std::fs::File::open(path)?;
            opened += 1;
            if opened == 1 {
                replace_wiping(path, b"sealed")?;
            }
            Ok(file)
        })
        .unwrap();
        assert_eq!(bytes, b"sealed");
        assert_eq!((opened, held.len()), (2, 6), "read again once, the new file's size recorded");
        let mut old = Vec::new();
        plain.read_to_end(&mut old).unwrap();
        assert!(!old.is_empty() && old.iter().all(|&b| b == 0), "a plain read gets the zeros: {old:?}");
        // Replaced each time: said, never returned.
        let again = || {
            let file = std::fs::File::open(&path)?;
            replace_wiping(&path, b"sealed")?;
            Ok(file)
        };
        assert_eq!(read_through(&path, &mut |_| again()).unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        // A copy through the same check.
        let copied = base.join("copy");
        assert_eq!(copy_whole(&path, &copied).unwrap(), 6);
        assert_eq!(std::fs::read(&copied).unwrap(), b"sealed");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The window's thread never waits long on a lock another thread holds
    /// (the Windows hang of 8 December 2026): a write is refused after
    /// `WINDOW_WAIT`, in words that say the file is busy, and a work that may
    /// run without its lock (`with_lock_or_unlocked`) runs; any other thread
    /// waits until the lock is let go, as before. A lock let go in time is
    /// taken on the window's thread too.
    #[test]
    fn the_window_s_thread_waits_a_second_at_most_for_a_lock() {
        let base = std::env::temp_dir().join(format!("sioul-window-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("projects.toml");
        let (taken_tx, taken_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let holder = {
            let path = path.clone();
            std::thread::spawn(move || {
                with_lock(&path, || -> Result<(), String> {
                    taken_tx.send(()).unwrap();
                    let _ = go_rx.recv();
                    Ok(())
                })
            })
        };
        taken_rx.recv().unwrap();
        crate::sealed::mark_window_thread();
        let begin = std::time::Instant::now();
        let refused: Result<(), String> = with_lock(&path, || Ok(()));
        let ran_anyway = with_lock_or_unlocked(&path, || true);
        crate::sealed::unmark_window_thread();
        let waited = begin.elapsed();
        let said = refused.expect_err("refused once the second is over");
        assert!(said.contains("busy"), "{said}");
        assert!(ran_anyway, "a cache's work runs without its lock");
        assert!(waited >= WINDOW_WAIT * 2, "waited its second each time: {waited:?}");
        // Elsewhere, waited for until let go.
        let waiting = {
            let path = path.clone();
            std::thread::spawn(move || with_lock(&path, || -> Result<bool, String> { Ok(true) }))
        };
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!waiting.is_finished(), "another thread waits");
        go_tx.send(()).unwrap();
        assert_eq!(waiting.join().unwrap(), Ok(true));
        holder.join().unwrap().unwrap();
        // Free: taken at once on the window's thread.
        crate::sealed::mark_window_thread();
        let free: Result<bool, String> = with_lock(&path, || Ok(true));
        crate::sealed::unmark_window_thread();
        assert_eq!(free, Ok(true));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A file a reader holds open a moment is still replaced, by a copy
    /// taking its place and by the sharing's writes (`files::rename`,
    /// `files::write_whole`): ReFS (a Windows Dev Drive), FAT and network
    /// shares refuse to rename over a file held open, where NTFS and Unix let
    /// it go (CI's Dev Drive, 5 December 2026: a draft's copy failed to take
    /// its place while the writing window read it).
    #[test]
    fn a_file_held_open_a_moment_is_still_replaced() {
        let base = std::env::temp_dir().join(format!("sioul-held-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("a1.eml");
        let held = |path: &Path| {
            std::fs::write(path, "Fine by me.").unwrap();
            let reader = std::fs::File::open(path).unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(30));
                drop(reader);
            })
        };
        let reading = held(&path);
        let placed = Prepared::new(&path, b"sealed").unwrap().place(FileStamp::now(&path)).unwrap().expect("placed");
        placed.finish();
        reading.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"sealed");
        let reading = held(&path);
        let beside = base.join(".a1.eml.new");
        std::fs::write(&beside, "Agreed.").unwrap();
        files::rename(&beside, &path).unwrap();
        reading.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"Agreed.");
        let reading = held(&path);
        files::write_whole(&path, &base.join(".a1.eml.whole"), "Signed.").unwrap();
        reading.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"Signed.");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A copy yours but read-only (a message kept with the mode it came
    /// with) is made writable to be overwritten: once replaced, its old bytes
    /// are zeros (review of 19 October 2026, F17, probe P10a: they stayed,
    /// silently, since it could not be opened for writing).
    #[cfg(unix)]
    #[test]
    fn a_read_only_copy_is_overwritten_too() {
        use std::io::Read;
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("sioul-read-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("a1.eml");
        std::fs::write(&path, "The secret clause is on page four.").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).unwrap();
        let mut reader = std::fs::File::open(&path).unwrap();
        let placed = Prepared::new(&path, b"sealed").unwrap().place(FileStamp::now(&path)).unwrap().expect("placed");
        placed.finish();
        let mut old = Vec::new();
        reader.read_to_end(&mut old).unwrap();
        assert!(!old.is_empty() && old.iter().all(|&b| b == 0), "the old bytes overwritten: {:?}", String::from_utf8_lossy(&old));
        assert_eq!(std::fs::read(&path).unwrap(), b"sealed");
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "the new copy yours alone");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Quiet {
        work_until: Option<i64>,
    }

    /// The copies `save_merged` set aside beside `path`.
    fn set_aside_beside(path: &Path) -> Vec<PathBuf> {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let mut found: Vec<PathBuf> = std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{name}.not-saved-"))).collect();
        found.sort();
        found
    }

    /// ChatGPT's review of 3 December 2026, 2: a file there now that does
    /// not parse is never written over; what was to be saved is set aside
    /// beside it, and said.
    #[test]
    fn a_save_never_writes_over_a_file_that_does_not_parse() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        // A hand edit cut short, or a newer Sioul's format.
        std::fs::write(&path, "work_until = 10\nrest = [\n").unwrap();
        let said = save_merged(&path, &read, &Quiet { work_until: Some(11) }).unwrap_err();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "work_until = 10\nrest = [\n", "kept as it is");
        let aside = set_aside_beside(&path);
        assert_eq!(aside.len(), 1, "{said}");
        assert!(said.contains("does not read") && said.contains(&aside[0].display().to_string()), "{said}");
        assert_eq!(std::fs::read_to_string(&aside[0]).unwrap().trim(), "work_until = 11");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file there now that cannot be read (its rights) is never written
    /// over either.
    #[cfg(unix)]
    #[test]
    fn a_save_never_writes_over_a_file_that_does_not_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sioul-merge-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10\nother = 1\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Run as root, rights are not checked: nothing to see then.
        if std::fs::read(&path).is_ok() {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let said = save_merged(&path, &read, &Quiet { work_until: Some(11) }).unwrap_err();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "work_until = 10\nother = 1\n", "kept as it is");
        assert!(said.contains("could not be read"), "{said}");
        assert_eq!(set_aside_beside(&path).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `.broken-` copies beside `path`.
    fn broken_beside(path: &Path) -> Vec<PathBuf> {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let mut found: Vec<PathBuf> = std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{name}.broken-"))).collect();
        found.sort();
        found
    }

    /// B63, decided on 3 December 2026: a state file of Sioul's own that
    /// never parses is moved aside once, whole, and the new state written;
    /// the next save is an ordinary one, said nothing. Yours (`save_merged`)
    /// keeps the strict refusal.
    #[test]
    fn a_state_file_of_sioul_s_own_that_never_parses_is_moved_aside_once() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-state-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        std::fs::write(&path, "work_until = 10\nrest = [\n").unwrap();
        let copy = save_state_merged(&path, &read, &Quiet { work_until: Some(11) }).unwrap().expect("moved aside");
        assert_eq!(broken_beside(&path), vec![copy.clone()]);
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "work_until = 10\nrest = [\n", "kept whole, byte for byte");
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "work_until = 11", "the new state written");
        assert!(set_aside_beside(&path).is_empty(), "no not-saved copy");
        // Said once: the next save finds a file that reads.
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(save_state_merged(&path, &read, &Quiet { work_until: Some(12) }), Ok(None));
        assert_eq!(broken_beside(&path).len(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "work_until = 12");
        // Not text at all (a cut write in the middle of a character).
        std::fs::write(&path, [0x77, 0xff, 0xfe, 0x0a]).unwrap();
        let read = Read::default();
        let copy = save_state_merged(&path, &read, &Quiet { work_until: Some(13) }).unwrap().expect("moved aside");
        assert_eq!(std::fs::read(&copy).unwrap(), vec![0x77, 0xff, 0xfe, 0x0a]);
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "work_until = 13");
        assert_eq!(broken_beside(&path).len(), 2, "a second breakage, a second copy");
        // The sentence names the file and where it went, in the session's words.
        let said = broken_set_aside(&crate::i18n::Translator::new("en"), &path, &copy);
        assert!(said.contains("quiet.toml") && said.contains(&copy.display().to_string()), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A state file of Sioul's own that cannot be read for a reason that may
    /// pass (its rights) is refused as yours is: it may read again.
    #[cfg(unix)]
    #[test]
    fn a_state_file_that_may_read_again_is_never_moved() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sioul-merge-state-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("today.toml");
        std::fs::write(&path, "work_until = 10\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_ok() {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let said = save_state_merged(&path, &Read::default(), &Quiet { work_until: Some(11) }).unwrap_err();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(said.contains("could not be read"), "{said}");
        assert!(broken_beside(&path).is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "work_until = 10\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Yours that does not parse is refused at every save, but the copies
    /// set aside do not pile up: one more only when what was to be saved changed.
    #[test]
    fn refused_saves_of_the_same_state_keep_one_copy() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-one-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("money.toml");
        std::fs::write(&path, "work_until = [\n").unwrap();
        assert!(save_merged(&path, &Read::default(), &Quiet { work_until: Some(11) }).is_err());
        // Made a while ago (its time in its name), so that a new one would get a name of its own.
        let first = set_aside_beside(&path).pop().unwrap();
        let older = dir.join("money.toml.not-saved-1");
        std::fs::rename(&first, &older).unwrap();
        for _ in 0..3 {
            let said = save_merged(&path, &Read::default(), &Quiet { work_until: Some(11) }).unwrap_err();
            assert!(said.contains(&older.display().to_string()), "{said}");
        }
        assert_eq!(set_aside_beside(&path), vec![older]);
        assert!(save_merged(&path, &Read::default(), &Quiet { work_until: Some(12) }).is_err());
        assert_eq!(set_aside_beside(&path).len(), 2, "what changed is kept too");
        assert!(broken_beside(&path).is_empty(), "yours is never moved");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "work_until = [\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file missing now is written whole, as before: nothing to keep.
    #[test]
    fn a_save_writes_a_missing_file_whole() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        std::fs::remove_file(&path).unwrap();
        save_merged(&path, &read, &Quiet { work_until: Some(11) }).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "work_until = 11");
        assert!(set_aside_beside(&path).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A state saved after another writer changed the file since it was read
    /// keeps that writer's change: only what this one changed is written.
    #[test]
    fn a_save_keeps_what_another_writer_changed_since_it_was_read() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10
lighter = [2026-10-01]
").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        // Another writer (the sharing) adds a day and sets a field.
        std::fs::write(&path, "work_until = 10
rest_until = 20
lighter = [2026-10-01, 2026-10-02]
").unwrap();
        // This one, from what it read, changes work_until and adds another day.
        let mine: toml::Table = "work_until = 11
lighter = [2026-10-01, 2026-10-03]
".parse().unwrap();
        save_merged(&path, &read, &mine).unwrap();
        let now: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(now["work_until"].as_integer(), Some(11));
        assert_eq!(now["rest_until"].as_integer(), Some(20), "the other writer's field stays");
        assert_eq!(now["lighter"].as_array().unwrap().len(), 3, "both days added stay: {now:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A list the window empties (a state skips an empty field) takes out
    /// what it held, never what another writer added since; a list written
    /// into a file that was missing when read adds to what another writer put
    /// there since (third review, T9).
    #[test]
    fn an_emptied_or_new_list_keeps_what_another_writer_added() {
        let dir = std::env::temp_dir().join(format!("sioul-merge-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "lighter = [2026-10-12]\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        std::fs::write(&path, "lighter = [2026-10-12, 2026-10-14]\n").unwrap();
        save_merged(&path, &read, &toml::Table::new()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "lighter = [2026-10-14]");
        // Emptied with nothing added since: the field goes.
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        save_merged(&path, &read, &toml::Table::new()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), "");
        // Missing when read; the other writer makes it; this one adds its own.
        std::fs::remove_file(&path).unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap_or_default());
        std::fs::write(&path, "ignored = [\"a\"]\n[seen]\nx = 1\n").unwrap();
        let mine: toml::Table = "ignored = [\"b\"]\n[seen]\ny = 2\n".parse().unwrap();
        save_merged(&path, &read, &mine).unwrap();
        let now: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(now["ignored"].as_array().unwrap().len(), 2, "{now:?}");
        assert_eq!((now["seen"].get("x").and_then(toml::Value::as_integer), now["seen"].get("y").and_then(toml::Value::as_integer)), (Some(1), Some(2)), "{now:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A field the state's type does not know (a newer Sioul's) stays, saved
    /// over by an older one.
    #[test]
    fn a_field_a_newer_sioul_wrote_stays() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Older {
            #[serde(default)]
            work_until: Option<i64>,
        }
        let dir = std::env::temp_dir().join(format!("sioul-merge-newer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "work_until = 10\nnewer = \"kept\"\n[table]\nnewer = 1\n").unwrap();
        let read = Read::of(&std::fs::read_to_string(&path).unwrap());
        save_merged(&path, &read, &Older { work_until: Some(11) }).unwrap();
        let now: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!((now["work_until"].as_integer(), now["newer"].as_str(), now.get("table").is_some()), (Some(11), Some("kept"), true), "{now:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writers_take_turns() {
        let dir = std::env::temp_dir().join(format!("sioul-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("count.txt");
        std::fs::write(&path, "0").unwrap();
        // Eight threads add one each, a hundred times: read, wait, write. Locked, none is lost.
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for _ in 0..100 {
                        let written: Result<(), LockRefused> = with_lock(&path, || {
                            let n: u32 = std::fs::read_to_string(&path).unwrap().trim().parse().unwrap();
                            std::thread::yield_now();
                            std::fs::write(&path, (n + 1).to_string()).unwrap();
                            Ok(())
                        });
                        written.unwrap();
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "800");
        assert!(dir.join(".count.txt.lock").exists(), "hidden, so never shared");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ChatGPT's review of 3 December 2026, 1: a lock that cannot be taken
    /// where the write could still go through refuses the write, said
    /// calmly; the writer never runs.
    #[test]
    fn a_lock_refused_refuses_the_write() {
        let dir = std::env::temp_dir().join(format!("sioul-lock-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("budget.toml");
        std::fs::write(&path, "kept = true\n").unwrap();
        REFUSE_OPEN.with(|refuse| refuse.set(true));
        let mut ran = false;
        let written: Result<(), String> = with_lock(&path, || {
            ran = true;
            std::fs::write(&path, "lost = true\n").map_err(|e| e.to_string())
        });
        REFUSE_OPEN.with(|refuse| refuse.set(false));
        let said = written.unwrap_err();
        assert!(!ran, "the writer never runs without its lock");
        assert!(said.contains("budget.toml") && said.contains("Nothing was lost"), "{said}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept = true\n");
        // An io::Error says it too, as "busy".
        REFUSE_OPEN.with(|refuse| refuse.set(true));
        let io: std::io::Result<()> = with_lock(&path, || Ok(()));
        REFUSE_OPEN.with(|refuse| refuse.set(false));
        assert_eq!(io.unwrap_err().kind(), std::io::ErrorKind::ResourceBusy);
        // A cache runs without it all the same.
        REFUSE_OPEN.with(|refuse| refuse.set(true));
        let cached = with_lock_or_unlocked(&path, || 7);
        REFUSE_OPEN.with(|refuse| refuse.set(false));
        assert_eq!(cached, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder that is writable, where no lock can be made (its lock's name
    /// taken by a folder): refused, never written without it.
    #[test]
    fn a_writable_folder_without_a_lock_refuses_the_write() {
        let dir = std::env::temp_dir().join(format!("sioul-lock-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".tasks.toml.lock")).unwrap();
        let path = dir.join("tasks.toml");
        let written: Result<(), String> = with_lock(&path, || std::fs::write(&path, "x = 1\n").map_err(|e| e.to_string()));
        assert!(written.is_err(), "{written:?}");
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where no write can go through either, the writer runs and says its
    /// own failure: a folder and a file that refuse to be written. A file
    /// writable in place in such a folder is refused instead.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_refuses_writes_lets_the_writer_say_so() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("sioul-lock-readonly-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let writable = dir.join("open.toml");
        std::fs::write(&writable, "a = 1\n").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Run as root, rights are not checked: nothing to see then.
        if std::fs::write(dir.join("probe"), "").is_ok() {
            let _ = std::fs::remove_file(dir.join("probe"));
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let missing = dir.join("new.toml");
        let mut ran = false;
        let written: Result<(), String> = with_lock(&missing, || {
            ran = true;
            std::fs::write(&missing, "b = 2\n").map_err(|e| format!("own words: {e}"))
        });
        assert!(ran, "moot: the writer runs");
        assert!(written.unwrap_err().starts_with("own words"));
        // The file itself writable in place: a write could go through, so refused.
        let mut ran = false;
        let written: Result<(), String> = with_lock(&writable, || {
            ran = true;
            Ok(())
        });
        assert!(!ran && written.is_err(), "{written:?}");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The names a test folder holds, hidden ones included, sorted.
    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).map(|r| r.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    /// A file placed whole under a free name: a name taken gets its number,
    /// never replaced; copied or moved; nothing hidden left behind.
    #[test]
    fn a_file_is_placed_under_a_free_name_never_over_one() {
        let base = std::env::temp_dir().join(format!("sioul-place-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (held, folder) = (base.join("held"), base.join("Downloads"));
        std::fs::create_dir_all(&held).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("statement.pdf"), b"older").unwrap();
        let names = |n: u32| if n == 1 { "statement.pdf".to_string() } else { format!("statement ({n}).pdf") };
        let source = held.join("statement.pdf");
        std::fs::write(&source, b"%PDF-new").unwrap();
        let placed = place_new(&source, &folder, &names, false).unwrap();
        assert_eq!(placed, folder.join("statement (2).pdf"));
        assert_eq!(std::fs::read(&placed).unwrap(), b"%PDF-new");
        assert_eq!(std::fs::read(folder.join("statement.pdf")).unwrap(), b"older", "never replaced");
        assert!(source.exists(), "copied: the source stays");
        // Moved: the source goes, its bytes in the third name.
        let placed = place_new(&source, &folder, &names, true).unwrap();
        assert_eq!(placed, folder.join("statement (3).pdf"));
        assert!(!source.exists());
        assert_eq!(names_in(&folder), ["statement (2).pdf", "statement (3).pdf", "statement.pdf"], "nothing hidden left");
        // A folder not there yet is made.
        std::fs::write(&source, b"x").unwrap();
        assert_eq!(place_new(&source, &base.join("new/inside"), &names, false).unwrap(), base.join("new/inside/statement.pdf"));
        // A copy keeps the source's permissions: a private file stays private.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o600)).unwrap();
            let placed = place_new(&source, &folder, &names, false).unwrap();
            assert_eq!(std::fs::metadata(&placed).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Prepared outside a lock, named under it; the hidden file's name is
    /// short whatever the file's; dropped unnamed, nothing stays and a moved
    /// source goes back. Only "no links here" falls back to a name created
    /// new; a full disk or a quota fails.
    #[test]
    fn a_file_prepared_then_named_leaves_nothing_when_dropped() {
        let base = std::env::temp_dir().join(format!("sioul-pending-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (held, folder) = (base.join("held"), base.join("Notes"));
        std::fs::create_dir_all(&held).unwrap();
        let source = held.join(format!("{}.pdf", "long name ".repeat(12)));
        std::fs::write(&source, b"%PDF").unwrap();
        let pending = Pending::prepare(&source, &folder, true).unwrap();
        let hidden = names_in(&folder);
        assert_eq!(hidden.len(), 1);
        assert!(hidden[0].starts_with(".sioul-") && hidden[0].ends_with(".part") && hidden[0].len() < 32, "{hidden:?}");
        assert!(!source.exists(), "moved");
        drop(pending);
        assert!(names_in(&folder).is_empty(), "nothing left");
        assert!(source.exists(), "put back");
        let pending = Pending::prepare(&source, &folder, false).unwrap();
        assert_eq!(pending.name(&|n| format!("statement-{n}.pdf")).unwrap(), folder.join("statement-1.pdf"));
        assert_eq!(names_in(&folder), ["statement-1.pdf"]);
        assert!(source.exists(), "copied");
        #[cfg(unix)]
        {
            assert!(no_links(&std::io::Error::from_raw_os_error(libc::EPERM)) && no_links(&std::io::Error::from_raw_os_error(libc::EOPNOTSUPP)));
            assert!(!no_links(&std::io::Error::from_raw_os_error(libc::ENOSPC)) && !no_links(&std::io::Error::from_raw_os_error(libc::EDQUOT)), "no room is no fallback");
        }
        assert!(no_links(&std::io::Error::from(std::io::ErrorKind::Unsupported)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Where links are refused as Android refuses them to an app ("Permission
    /// denied", EACCES), a file moved in is named by a name created new and
    /// its bytes, never lost nor left half way (4 December 2026: attaching a
    /// file chosen on a phone failed so).
    #[cfg(unix)]
    #[test]
    fn a_file_is_placed_where_links_are_refused_as_android_refuses_them() {
        let base = std::env::temp_dir().join(format!("sioul-no-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (held, folder) = (base.join("chosen/hold"), base.join("handed/files/dialog"));
        std::fs::create_dir_all(&held).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let source = held.join("photo.jpg");
        std::fs::write(&source, b"\xff\xd8 a picture").unwrap();
        let refused = |_: &Path, _: &Path| Err(std::io::Error::from_raw_os_error(libc::EACCES));
        let placed = Pending::prepare(&source, &folder, true).unwrap().name_by(&|n| sioul_core_numbered("photo.jpg", n), &refused).unwrap();
        assert_eq!(placed, folder.join("photo.jpg"));
        assert_eq!(std::fs::read(&placed).unwrap(), b"\xff\xd8 a picture");
        assert_eq!(names_in(&folder), ["photo.jpg"], "no hidden file left");
        assert!(!source.exists(), "moved");
        // A second with the same name: the next free one.
        std::fs::write(&source, b"another").unwrap();
        let placed = Pending::prepare(&source, &folder, true).unwrap().name_by(&|n| sioul_core_numbered("photo.jpg", n), &refused).unwrap();
        assert_eq!(placed, folder.join("photo (2).jpg"));
        assert!(no_links(&std::io::Error::from_raw_os_error(libc::EACCES)));
        let _ = std::fs::remove_dir_all(&base);
    }

    fn sioul_core_numbered(name: &str, n: u32) -> String {
        crate::downloads::numbered(name, n, crate::downloads::Numbering::Paren)
    }

    /// A hidden file left a day ago by a Sioul stopped while placing is swept
    /// at start; a newer one, and anything else, stays.
    #[test]
    fn hidden_files_a_day_old_are_swept() {
        let folder = std::env::temp_dir().join(format!("sioul-sweep-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let day_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 3600);
        for name in [".sioul-123-4.part", ".sioul-56-7.part", "scan.pdf", ".sioul-notes.part", ".other.part"] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        for old in [".sioul-123-4.part", "scan.pdf", ".sioul-notes.part", ".other.part"] {
            std::fs::File::options().write(true).open(folder.join(old)).unwrap().set_modified(day_ago).unwrap();
        }
        sweep_parts(&folder);
        assert_eq!(names_in(&folder), [".other.part", ".sioul-56-7.part", ".sioul-notes.part", "scan.pdf"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Windows: a copy carries the file's zone mark, which Windows reads to
    /// warn before opening a file from the internet.
    #[cfg(windows)]
    #[test]
    fn a_copy_keeps_its_zone_mark() {
        let base = std::env::temp_dir().join(format!("sioul-zone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let source = base.join("statement.pdf");
        std::fs::write(&source, b"%PDF").unwrap();
        std::fs::write(base.join("statement.pdf:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        let placed = place_new(&source, &base.join("Papers"), &|n| format!("statement-{n}.pdf"), false).unwrap();
        let mut stream = placed.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        assert_eq!(std::fs::read_to_string(stream).unwrap(), "[ZoneTransfer]\r\nZoneId=3\r\n");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Whatever fails leaves nothing in the folder: a source that does not
    /// read, a name that is not one plain name, a folder that refuses writes.
    #[test]
    fn a_failed_placing_leaves_nothing() {
        let base = std::env::temp_dir().join(format!("sioul-place-fails-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folder = base.join("Notes");
        std::fs::create_dir_all(&folder).unwrap();
        let source = base.join("held.pdf");
        assert!(place_new(&source, &folder, &|_| "held.pdf".into(), false).is_err(), "no source");
        assert!(place_new(&source, &folder, &|_| "held.pdf".into(), true).is_err(), "no source to move");
        assert_eq!(names_in(&folder), Vec::<String>::new());
        std::fs::write(&source, b"bytes").unwrap();
        for name in ["../out.pdf", "a/b.pdf", "..", ".", "", "a\\b"] {
            assert!(place_new(&source, &folder, &|_| name.to_string(), true).is_err(), "{name:?}");
        }
        // A first name that is plain and a numbered one that is not: refused at that name, the source put back.
        std::fs::write(folder.join("held.pdf"), b"there").unwrap();
        assert!(place_new(&source, &folder, &|n| if n == 1 { "held.pdf".into() } else { "../held.pdf".into() }, true).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"bytes", "moved back where it was");
        assert_eq!(names_in(&folder), ["held.pdf"]);
        assert_eq!(names_in(&base), ["Notes", "held.pdf"], "nothing outside the folder either");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let closed = base.join("closed");
            std::fs::create_dir_all(&closed).unwrap();
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o500)).unwrap();
            // Root writes anyway: the check means something only for a user.
            if std::fs::write(closed.join("probe"), b"").is_err() {
                assert!(place_new(&source, &closed, &|_| "held.pdf".into(), true).is_err());
                assert_eq!(names_in(&closed), Vec::<String>::new());
                assert!(source.exists(), "the held file kept where it was");
            }
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
