// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sealed store's bench (docs/store.md, "Bench"), beside the sharing's
//! idle bench: a made-up profile of a real one's size (about 6 000 files and
//! 600 MB, one folder of 3 700 messages), sealed, opened, listed, changed and
//! checked. Invented data only. Run on demand, in a folder given by
//! `SIOUL_STORE_BENCH_DIR` (else the system's temporary folder: on Linux
//! often memory, which leaves the disk out of the figures):
//!
//!     SIOUL_STORE_BENCH_DIR=/some/disk/folder cargo test --release -p sioul-core --lib sealed::bench::bench -- --ignored --nocapture
//!
//! And the window's own reads on a copy of a real profile (`real_profile`, below):
//! the same reads plain and sealed, one way per process, so that no cache of
//! the process carries from one to the other.

use super::*;
use std::path::Path;
use std::time::Instant;

const WORDS: &[&str] = &["bonjour", "votre", "facture", "rendez-vous", "merci", "le", "la", "de", "pour", "dossier", "mutuelle", "remboursement", "semaine", "prochaine", "cordialement", "the", "your", "invoice", "meeting", "thanks", "attached", "please", "find", "account", "payment"];

/// Bytes like a file's: text of words (compresses as mail's text does), or noise (as attachments and media).
fn content(n: usize, seed: u64, text: bool) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::with_capacity(n + 16);
    if text {
        while out.len() < n {
            out.extend_from_slice(WORDS[(next() % WORDS.len() as u64) as usize].as_bytes());
            out.push(if next() % 12 == 0 { b'\n' } else { b' ' });
        }
    } else {
        // Base64-like noise: an attachment as mail carries it.
        const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        while out.len() < n {
            out.push(B64[(next() % 64) as usize]);
            if out.len() % 77 == 76 {
                out.push(b'\n');
            }
        }
    }
    out.truncate(n);
    out
}

/// The made-up profile: (path, size, text or not), about 6 000 files and 600 MB.
fn profile() -> Vec<(String, usize, bool)> {
    let mut files = Vec::new();
    let mut seed = 1u64;
    let mut pick = |lo: usize, hi: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (seed >> 33) as usize % (hi - lo)
    };
    // One folder of 3 700 messages, 46 KB on average (171 MB): most short, some with attachments.
    for i in 0..3700 {
        let attached = i % 5 == 0;
        let size = if attached { pick(80_000, 300_000) } else { pick(2_000, 22_000) };
        files.push((format!("data/mail/acc/INBOX/17000{i:05}.M{i}P1.host"), size, !attached));
    }
    for i in 0..40 {
        files.push((format!("data/texts/media/{i}.bin"), 3_900_000, false));
    }
    for i in 0..4 {
        files.push((format!("data/spam/corpus-{i}.txt"), 25_500_000, true));
    }
    for i in 0..585 {
        files.push((format!("data/calendars/perso/{i:04}.ics"), pick(1_500, 6_500), true));
    }
    for i in 0..268 {
        files.push((format!("data/contacts/main/{i:04}.vcf"), pick(2_000, 10_000), true));
    }
    for i in 0..300 {
        files.push((format!("state/share/history/notes/{i:03}"), pick(200_000, 740_000), true));
    }
    for i in 0..300 {
        files.push((format!("state/misc/{i:03}.toml"), pick(200, 4_000), true));
    }
    for i in 0..300 {
        files.push((format!("cache/index/{i:03}"), pick(50_000, 410_000), i % 2 == 0));
    }
    for i in 0..488 {
        files.push((format!("data/records/r{i:03}.toml"), pick(500, 3_000), true));
    }
    for i in 0..15 {
        files.push((format!("config/c{i:02}.toml"), pick(500, 12_000), true));
    }
    files
}

fn rate(bytes: u64, seconds: f64) -> String {
    format!("{:.0} MB/s", bytes as f64 / 1e6 / seconds.max(1e-9))
}

#[test]
#[ignore = "a bench: run on demand (docs/store.md, \"Bench\")"]
fn bench() {
    let root = std::env::var_os("SIOUL_STORE_BENCH_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let base = root.join(format!("sioul-store-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let folders = Folders::under(&base);
    let files = profile();
    let total: u64 = files.iter().map(|(_, size, _)| *size as u64).sum();
    println!("profile: {} files, {:.0} MB, in {}", files.len(), total as f64 / 1e6, root.display());

    // Sealing: every file written once (each flushed, as a write is).
    let store = Store::create(&folders, &RootKey::test(), Options::default()).unwrap();
    let started = Instant::now();
    for (i, (path, size, text)) in files.iter().enumerate() {
        store.write(&LogicalPath::new(path).unwrap(), &content(*size, i as u64, *text), How::default()).unwrap();
    }
    let sealing = started.elapsed().as_secs_f64();
    let sealed_bytes: u64 = Root::ALL.iter().map(|r| du(&folders.sealed(*r))).sum();
    println!("sealing: {sealing:.1} s, {} plain, {:.0} files/s; on the disk {:.0} MB ({:.0} % of plain)", rate(total, sealing), files.len() as f64 / sealing, sealed_bytes as f64 / 1e6, sealed_bytes as f64 * 100.0 / total as f64);

    // Opening: every file read whole, in a store opened anew (manifests read from the disk; the files from the system's cache).
    let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
    let started = Instant::now();
    let mut read = 0u64;
    for (path, _, _) in &files {
        read += store.read(&LogicalPath::new(path).unwrap()).unwrap().unwrap().bytes.len() as u64;
    }
    let opening = started.elapsed().as_secs_f64();
    assert_eq!(read, total);
    println!("opening: {opening:.1} s, {}, {:.0} files/s", rate(total, opening), files.len() as f64 / opening);

    // Listing the folder of 3 700 messages from its manifest: first in a process (read from the disk), then again (kept).
    let inbox = LogicalPath::new("data/mail/acc/INBOX").unwrap();
    let fresh = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
    let started = Instant::now();
    let listed = fresh.list(&inbox).unwrap();
    let first = started.elapsed().as_secs_f64();
    let started = Instant::now();
    for _ in 0..20 {
        assert_eq!(fresh.list(&inbox).unwrap().len(), listed.len());
    }
    let again = started.elapsed().as_secs_f64() / 20.0;
    let manifest_size = std::fs::metadata(fresh.manifest_place(&inbox, 0)).map_or(0, |m| m.len());
    println!("listing {} messages: {:.1} ms first in a process, {:.2} ms once kept; its manifest {:.0} KB sealed", listed.len(), first * 1e3, again * 1e3, manifest_size as f64 / 1e3);

    // One flag changed through the journal, a hundred times (some folds among them).
    let started = Instant::now();
    for i in 0..100 {
        let message = &listed[i * 37 % listed.len()].path;
        fresh.set_attrs(message, &[("flags", Some(if i % 2 == 0 { "S" } else { "RS" }))]).unwrap();
    }
    let flag = started.elapsed().as_secs_f64() / 100.0;
    // And listed by another process after them: the journal's new lines alone are read.
    let started = Instant::now();
    store.list(&inbox).unwrap();
    let after = started.elapsed().as_secs_f64();
    println!("one flag changed: {:.2} ms (one journal line, flushed); listed after by another process: {:.1} ms", flag * 1e3, after * 1e3);

    // A write with n = 2: a configuration file and a message rewritten, a hundred times each.
    for (label, path, size) in [("a configuration file (4 KB)", "config/c00.toml", 4_000), ("a message (46 KB)", "data/mail/acc/INBOX/1700000001.M1P1.host", 46_000)] {
        let path = LogicalPath::new(path).unwrap();
        let started = Instant::now();
        for i in 0..100 {
            fresh.write(&path, &content(size, 10_000 + i, true), How::default()).unwrap();
        }
        println!("a write with n = 2, {label}: {:.2} ms", started.elapsed().as_secs_f64() * 10.0);
    }

    // The check's full pass: every piece of every copy opened.
    let started = Instant::now();
    let report = fresh.check(false).unwrap();
    let checking = started.elapsed().as_secs_f64();
    let whole: usize = report.folders.iter().map(|f| f.whole).sum();
    let counted: usize = report.folders.iter().map(|f| f.files).sum();
    assert_eq!(whole, counted, "{report:?}");
    println!("check, full pass: {checking:.1} s for {counted} files and their versions, {}", rate(sealed_bytes, checking));
    let _ = std::fs::remove_dir_all(&base);
}

/// What a folder takes on the disk, its files' sizes summed.
fn du(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(entry.path()),
                Ok(_) => total += entry.metadata().map_or(0, |m| m.len()),
                Err(_) => {}
            }
        }
    }
    total
}

/// What the window reads at its start and as its pages are shown, on a copy
/// of a real profile, plain or sealed (docs/store.md, "Bench"). The copy is
/// a folder holding `plain/{config,data,state,cache}/sioul` (Sioul's four
/// folders in clear, as `sioul store unseal --any --clients` writes them, its
/// files kept in clear beside them); the sealed way seals a copy of it once,
/// under the test key, into `sealed-test/` beside it, as the move does. Both
/// ways write to their copy (a task ticked and unticked): never point it at a
/// profile in use. Times only are printed, never a name or a content.
///
///     SIOUL_STORE_BENCH_PROFILE=~/.cache/some-copy SIOUL_STORE_BENCH_WAY=sealed \
///         cargo test -p sioul-core --lib sealed::bench::real_profile -- --ignored --nocapture
#[test]
#[ignore = "a bench on a copy of a real profile: run on demand (docs/store.md, \"Bench\")"]
fn real_profile() {
    let Some(base) = std::env::var_os("SIOUL_STORE_BENCH_PROFILE").map(std::path::PathBuf::from) else {
        println!("SIOUL_STORE_BENCH_PROFILE is not set: nothing measured");
        return;
    };
    let sealed = std::env::var("SIOUL_STORE_BENCH_WAY").is_ok_and(|w| w == "sealed");
    let plain = base.join("plain");
    let here = if sealed { base.join("sealed-test") } else { plain.clone() };
    let folders = Folders { config: here.join("config/sioul"), data: here.join("data/sioul"), state: here.join("state/sioul"), cache: here.join("cache/sioul") };
    if sealed && !here.exists() {
        let copied = std::process::Command::new("cp").arg("-a").arg(&plain).arg(&here).status().unwrap();
        assert!(copied.success());
        let started = Instant::now();
        let store = Store::create(&folders, &RootKey::test(), Options::default()).unwrap();
        let moved = store.move_plain_files().unwrap();
        println!("sealed once under the test key: {moved:?} in {:.1} s", started.elapsed().as_secs_f64());
    }
    // Folders made for tests, as the crate's guard asks (config::stand_in_guard).
    for folder in ["config", "data", "state", "cache"] {
        std::fs::create_dir_all(here.join(folder)).unwrap();
        std::fs::write(here.join(folder).join(crate::config::STAND_IN_MARK), "A folder made for Sioul's tests.\n").unwrap();
    }
    // SAFETY: set before any other thread of this test reads the environment; the bench runs alone (`--ignored`, its own filter).
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", here.join("config"));
        std::env::set_var("XDG_DATA_HOME", here.join("data"));
        std::env::set_var("XDG_STATE_HOME", here.join("state"));
        std::env::set_var("XDG_CACHE_HOME", here.join("cache"));
    }
    println!("way: {}", if sealed { "sealed" } else { "plain" });
    let timed = |label: &str, work: &mut dyn FnMut() -> usize| {
        let started = Instant::now();
        let n = work();
        println!("{label}: {:.1} ms ({n})", started.elapsed().as_secs_f64() * 1e3);
    };
    let _mounted = sealed.then(|| {
        let started = Instant::now();
        let store = super::install(Store::open(&folders, &RootKey::test(), Options::default()).unwrap());
        println!("the store opened: {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
        files::mount(store)
    });
    let zone = crate::zone::current();
    let config_path = crate::config::default_path();
    let config = crate::config::Config::load(&config_path).unwrap_or_default();
    for round in ["first", "again", "a third time"] {
        println!("-- {round}");
        timed("the configuration read", &mut || crate::config::Config::load(&config_path).map_or(0, |_| 1));
        timed("the tasks read (tasks::all)", &mut || crate::tasks::all(&zone).len());
        let now = jiff::Zoned::now();
        let stamp = now.timestamp().as_second();
        timed("the agenda's coming weeks (agenda::occurrences)", &mut || crate::agenda::occurrences(stamp - 86_400, stamp + 61 * 86_400).len());
        timed("the window's minute (reach::Clock::load)", &mut || {
            let _ = crate::reach::Clock::load(&config, &now);
            1
        });
        timed("every calendar file's metadata, one by one", &mut || {
            let mut n = 0;
            for calendar in crate::vdir::collections(crate::vdir::Kind::Calendars) {
                for path in calendar.items() {
                    n += usize::from(files::metadata(&path).is_ok());
                }
            }
            n
        });
        let inbox = biggest_mail_folder(&folders.data.join("mail"));
        timed("the largest mail folder listed, each entry's metadata", &mut || {
            files::read_dir(&inbox).map_or(0, |entries| entries.filter_map(Result::ok).filter(|e| e.metadata().is_ok()).count())
        });
        let message = newest(&inbox);
        timed("a message read (the newest of that folder)", &mut || message.as_ref().and_then(|p| files::read(p).ok()).map_or(0, |b| b.len()));
    }
    // A task ticked and unticked: its file read, changed and written, twice.
    let task = crate::tasks::all(&zone).into_iter().find(|t| t.status == crate::tasks::Status::NeedsAction && !t.key.is_empty());
    if let Some(task) = task {
        let path = std::path::PathBuf::from(&task.key);
        for (label, status) in [("a task ticked", crate::tasks::Status::Completed), ("the task unticked", crate::tasks::Status::NeedsAction)] {
            timed(label, &mut || {
                let text = files::read_to_string(&path).unwrap();
                let changed = crate::tasks::set_status(&text, status, &zone, &jiff::Zoned::now()).unwrap();
                files::write(&path, changed.as_bytes()).unwrap();
                1
            });
        }
    }
}

/// The mail folder of the profile holding the most messages (`cur` and `new` together).
fn biggest_mail_folder(mail: &Path) -> std::path::PathBuf {
    let mut best = (0usize, mail.to_path_buf());
    let mut stack = vec![mail.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = files::read_dir(&dir) else { continue };
        let mut count = 0;
        for entry in entries.filter_map(Result::ok) {
            if entry.metadata().is_ok_and(|m| m.is_dir()) {
                stack.push(entry.path());
            } else {
                count += 1;
            }
        }
        if count > best.0 {
            best = (count, dir);
        }
    }
    best.1
}

/// The newest file of a folder.
fn newest(dir: &Path) -> Option<std::path::PathBuf> {
    files::read_dir(dir).ok()?.filter_map(Result::ok).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).max().map(|(_, p)| p)
}

/// A phone-shaped profile (about 8 000 files, 300 MB: mail of one account,
/// calendars, contacts, records, texts' media, the sharing's memory) in
/// clear, then sealed by the move as a phone's offer seals it, then put back
/// in clear where it lies (`unseal_in_place`), each timed; the files read
/// back the same at the end.
#[test]
#[ignore = "a bench: run on demand (docs/store.md, \"Bench\")"]
fn phone_sealing_and_back() {
    let root = std::env::var_os("SIOUL_STORE_BENCH_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let base = root.join(format!("sioul-phone-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let folders = Folders::under(&base);
    let mut files: Vec<(String, usize, bool)> = Vec::new();
    let mut seed = 7u64;
    let mut pick = |lo: usize, hi: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (seed >> 33) as usize % (hi - lo)
    };
    for i in 0..4500 {
        let attached = i % 6 == 0;
        files.push((format!("data/mail/acc/INBOX/cur/17000{i:05}.M{i}P1.host:2,S"), if attached { pick(60_000, 200_000) } else { pick(2_000, 20_000) }, !attached));
    }
    for i in 0..1500 {
        files.push((format!("data/calendars/acc/perso/{i:04}.ics"), pick(1_000, 5_000), true));
    }
    for i in 0..900 {
        files.push((format!("data/contacts/acc/main/{i:04}.vcf"), pick(1_500, 8_000), true));
    }
    for i in 0..400 {
        files.push((format!("data/records/r{i:03}.toml"), pick(300, 3_000), true));
    }
    for i in 0..300 {
        files.push((format!("state/share/history/notes/{i:03}"), pick(5_000, 60_000), true));
    }
    for i in 0..300 {
        files.push((format!("state/misc/{i:03}.toml"), pick(200, 4_000), true));
    }
    for i in 0..60 {
        files.push((format!("data/texts/media/{i}.bin"), 1_500_000, false));
    }
    for i in 0..40 {
        files.push((format!("config/c{i:02}.toml"), pick(300, 8_000), true));
    }
    let total: u64 = files.iter().map(|(_, size, _)| *size as u64).sum();
    for (i, (path, size, text)) in files.iter().enumerate() {
        let (top, rest) = path.split_once('/').unwrap();
        let root = Root::ALL.into_iter().find(|r| r.name() == top).unwrap();
        let place = folders.of(root).join(rest);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(&place, content(*size, i as u64, *text)).unwrap();
    }
    println!("phone profile: {} files, {:.0} MB, in clear, in {}", files.len(), total as f64 / 1e6, root.display());

    let store = Store::create(&folders, &RootKey::test(), Options::for_profile("bench")).unwrap();
    let started = Instant::now();
    let moved = store.move_plain_files().unwrap();
    let sealing = started.elapsed().as_secs_f64();
    println!("sealed by the move: {} files in {sealing:.1} s ({:.0} files/s, {}), {} left in clear", moved.files, files.len() as f64 / sealing, rate(total, sealing), moved.left.len());

    let store = Store::open(&folders, &RootKey::test(), Options::for_profile("bench")).unwrap();
    let started = Instant::now();
    let back = store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap();
    let unsealing = started.elapsed().as_secs_f64();
    println!("back in clear: {back} files in {unsealing:.1} s ({:.0} files/s)", back as f64 / unsealing);
    for (i, (path, size, text)) in files.iter().enumerate().step_by(97) {
        let (top, rest) = path.split_once('/').unwrap();
        let root = Root::ALL.into_iter().find(|r| r.name() == top).unwrap();
        assert_eq!(std::fs::read(folders.of(root).join(rest)).unwrap(), content(*size, i as u64, *text), "{path}");
    }
    let _ = std::fs::remove_dir_all(&base);
}
