// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The store's caches (docs/store.md, "Caches"): what a process keeps of its
//! folders' lists and of its files' contents is never given once the disk
//! says otherwise, whoever wrote, and the contents kept stay within their
//! bound and go with the store. Invented data only, the fixed test key.

use super::*;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("sioul-sealed-speed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn open(base: &Path) -> Store {
    Store::open(&Folders::under(base), &RootKey::test(), Options::default()).unwrap()
}

fn p(path: &str) -> LogicalPath {
    LogicalPath::new(path).unwrap()
}

fn text(store: &Store, path: &str) -> Option<String> {
    store.read_text(&p(path)).unwrap().map(|(text, _)| text)
}

fn names(store: &Store, folder: &str) -> Vec<String> {
    store.list(&p(folder)).unwrap().into_iter().map(|e| e.path.file_name().to_string()).collect()
}

/// The variable that makes this test binary the second process of `a_write_by_another_process_is_seen_at_the_next_read`.
const SECOND: &str = "SIOUL_SEALED_SPEED_SECOND";

/// This test binary run again as a second process, doing `step` on the store under `base`.
fn second_process(base: &Path, step: &str) {
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "sealed::speed_tests::second_process_writes", "--ignored", "--test-threads=1"])
        .env(SECOND, format!("{step}\u{1f}{}", base.display()))
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "the second process failed its step {step}");
}

/// The second process's side: run only by `second_process`.
#[test]
#[ignore = "the second process of a_write_by_another_process_is_seen_at_the_next_read, run by it"]
fn second_process_writes() {
    let Ok(asked) = std::env::var(SECOND) else { return };
    let (step, base) = asked.split_once('\u{1f}').unwrap();
    let store = open(Path::new(base));
    match step {
        "changes" => {
            store.write(&p("data/lists/a.toml"), b"two", How::default()).unwrap();
            store.write(&p("data/lists/new.toml"), b"new", How::default()).unwrap();
            store.remove(&p("data/lists/gone.toml"), Expect::Any).unwrap();
            store.rename(&p("data/lists/old.toml"), &p("data/lists/renamed.toml"), Expect::Any).unwrap();
            store.set_attrs(&p("data/lists/a.toml"), &[("flags", Some("S"))]).unwrap();
            store.write(&p("data/elsewhere/first.toml"), b"first", How::default()).unwrap();
        }
        // Enough lines that the journal is folded into a new manifest, the last content "folded".
        "fold" => {
            for i in 0..(super::manifest::FOLD_LINES + 5) {
                store.write(&p("data/lists/a.toml"), format!("round {i}").as_bytes(), How::default()).unwrap();
            }
            store.write(&p("data/lists/a.toml"), b"folded", How::default()).unwrap();
        }
        other => panic!("no step {other}"),
    }
}

#[test]
fn a_write_by_another_process_is_seen_at_the_next_read() {
    let base = scratch("second");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    for (name, content) in [("a", "one"), ("gone", "gone"), ("old", "old")] {
        store.write(&p(&format!("data/lists/{name}.toml")), content.as_bytes(), How::default()).unwrap();
    }
    // Everything read once: the lists, the contents and the root's folders are kept here.
    assert_eq!(text(&store, "data/lists/a.toml").as_deref(), Some("one"));
    assert_eq!(text(&store, "data/lists/old.toml").as_deref(), Some("old"));
    let before = store.stat(&p("data/lists/a.toml")).unwrap().unwrap();
    assert_eq!(names(&store, "data/lists"), ["a.toml", "gone.toml", "old.toml"]);
    assert!(!store.folders(&p("data")).unwrap().contains(&p("data/elsewhere")));
    assert!(store.contents_held().0 >= 2);
    // The memory line's count of the lists kept: the folder read, with its three files.
    let (folders, files) = store.lists_held();
    assert!(folders >= 1 && files >= 3, "{folders} {files}");

    second_process(&base, "changes");
    // At the very next call, each one: never what was kept.
    assert_eq!(text(&store, "data/lists/a.toml").as_deref(), Some("two"));
    let after = store.stat(&p("data/lists/a.toml")).unwrap().unwrap();
    assert!(after.generation > before.generation);
    assert_eq!(after.attrs.get("flags").map(String::as_str), Some("S"));
    assert_eq!(names(&store, "data/lists"), ["a.toml", "new.toml", "renamed.toml"]);
    assert_eq!(text(&store, "data/lists/old.toml"), None);
    assert_eq!(text(&store, "data/lists/gone.toml"), None);
    assert_eq!(text(&store, "data/lists/renamed.toml").as_deref(), Some("old"));
    assert!(store.folders(&p("data")).unwrap().contains(&p("data/elsewhere")));
    assert_eq!(text(&store, "data/elsewhere/first.toml").as_deref(), Some("first"));

    // A journal folded into a new manifest by the other process: seen too.
    second_process(&base, "fold");
    assert_eq!(text(&store, "data/lists/a.toml").as_deref(), Some("folded"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_kept_content_is_never_given_after_a_write_a_rename_or_a_removal() {
    let base = scratch("stale");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    // Another store over the same folders: a second process's cache, in this one.
    let other = open(&base);
    store.write(&p("config/a.toml"), b"first", How::default()).unwrap();
    for reader in [&store, &other] {
        assert_eq!(text(reader, "config/a.toml").as_deref(), Some("first"));
    }
    // Written here: this store and the other read the new content at once.
    store.write(&p("config/a.toml"), b"second", How::default()).unwrap();
    for reader in [&store, &other] {
        assert_eq!(text(reader, "config/a.toml").as_deref(), Some("second"));
    }
    // Written by the other, within the same instant: still seen.
    other.write(&p("config/a.toml"), b"third", How::default()).unwrap();
    other.write(&p("config/a.toml"), b"fourth", How::default()).unwrap();
    assert_eq!(text(&store, "config/a.toml").as_deref(), Some("fourth"));
    // Renamed: the old name gives nothing, the new one its content.
    other.rename(&p("config/a.toml"), &p("config/b.toml"), Expect::Any).unwrap();
    assert_eq!(text(&store, "config/a.toml"), None);
    assert_eq!(text(&store, "config/b.toml").as_deref(), Some("fourth"));
    // A file of the old name written again: its own content, never the one kept for that name.
    other.write(&p("config/a.toml"), b"again", How::default()).unwrap();
    assert_eq!(text(&store, "config/a.toml").as_deref(), Some("again"));
    // Removed, then put back from its earlier version.
    other.remove(&p("config/b.toml"), Expect::Any).unwrap();
    assert_eq!(text(&store, "config/b.toml"), None);
    assert!(store.stat(&p("config/b.toml")).unwrap().is_none());
    let version = other.versions(&p("config/b.toml")).unwrap()[0].generation;
    other.restore(&p("config/b.toml"), version).unwrap();
    assert_eq!(text(&store, "config/b.toml").as_deref(), Some("fourth"));
    // A file held open and sealed again in place (`amend`): its new content.
    let generation = store.stat(&p("config/b.toml")).unwrap().unwrap().generation;
    other.amend(&p("config/b.toml"), b"amended", generation, How::default()).unwrap();
    assert_eq!(text(&store, "config/b.toml").as_deref(), Some("amended"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_contents_kept_stay_within_their_bound() {
    let base = scratch("bound");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    store.bound_contents(300_000, 100_000);
    let content = |i: usize, n: usize| -> Vec<u8> { (0..n).map(|j| ((i * 31 + j * 7) % 251) as u8).collect() };
    for i in 0..20 {
        store.write(&p(&format!("data/many/{i:02}")), &content(i, 50_000), How::default()).unwrap();
    }
    store.forget_contents();
    for round in 0..3 {
        for i in 0..20 {
            let read = store.read(&p(&format!("data/many/{i:02}"))).unwrap().unwrap();
            assert_eq!(read.bytes, content(i, 50_000), "round {round}, file {i}");
            let (count, held) = store.contents_held();
            assert!(held <= 300_000 && count <= 6, "{count} contents, {held} bytes held");
        }
    }
    // The most recently read are those kept.
    assert_eq!(store.contents_held(), (6, 300_000));
    // A file over the largest kept is read, never kept.
    store.write(&p("data/many/large"), &content(99, 150_000), How::default()).unwrap();
    assert_eq!(store.read(&p("data/many/large")).unwrap().unwrap().bytes, content(99, 150_000));
    assert_eq!(store.contents_held(), (6, 300_000));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn letting_the_store_go_forgets_the_contents_it_kept() {
    let base = scratch("forget");
    let store = Arc::new(Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap());
    store.write(&p("config/a.toml"), b"kept a moment", How::default()).unwrap();
    // Mounted, read through its path, then unmounted.
    let mounted = files::mount(store.clone());
    assert_eq!(files::read(Folders::under(&base).config.join("a.toml")).unwrap(), b"kept a moment");
    assert_eq!(store.contents_held().0, 1);
    drop(mounted);
    assert_eq!(store.contents_held(), (0, 0));
    // Installed as the process's store, read, then let go.
    let _alone = super::tests::PROCESS_STORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let installed = install(open(&base));
    assert_eq!(text(&installed, "config/a.toml").as_deref(), Some("kept a moment"));
    assert_eq!(installed.contents_held().0, 1);
    uninstall();
    assert_eq!(installed.contents_held(), (0, 0));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn reads_beside_a_writer_never_mark_a_copy_damaged() {
    let base = scratch("beside");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    // A message: never versioned, each write takes the replaced blob out at once.
    store.write(&p("data/mail/a/INBOX/m"), b"round 0", How::unversioned()).unwrap();
    let writing = std::thread::spawn({
        let base = base.clone();
        move || {
            let writer = open(&base);
            for i in 1..=150 {
                writer.write(&p("data/mail/a/INBOX/m"), format!("round {i}").as_bytes(), How::unversioned()).unwrap();
            }
        }
    });
    let mut seen = 0;
    while !writing.is_finished() {
        let read = text(&store, "data/mail/a/INBOX/m").unwrap();
        assert!(read.starts_with("round "), "{read}");
        assert!(store.list(&p("data/mail/a/INBOX")).unwrap().iter().all(|e| !e.damaged));
        seen += 1;
    }
    writing.join().unwrap();
    assert!(seen > 0);
    assert_eq!(text(&store, "data/mail/a/INBOX/m").as_deref(), Some("round 150"));
    let entry = store.stat(&p("data/mail/a/INBOX/m")).unwrap().unwrap();
    assert!(!entry.damaged);
    assert!(store.take_notices().is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_head_is_the_start_of_the_content_and_never_an_older_one() {
    let base = scratch("head");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    // Several pieces of 64 KiB, compressed and not; text and noise.
    let words = b"Subject: hello\r\n\r\nsome words ";
    let text: Vec<u8> = (0..300_000).map(|i| words[i % words.len()]).collect();
    let noise: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    for (name, content, how) in [("text", &text, How::default()), ("noise", &noise, How { uncompressed: true, ..How::default() })] {
        let path = p(&format!("data/mail/a/INBOX/{name}"));
        store.write(&path, content, how).unwrap();
        store.forget_contents();
        for limit in [0, 1, 16 * 1024, 65_536, 70_000, 299_999, 300_000, 1_000_000] {
            let head = store.read_head(&path, limit).unwrap().unwrap();
            assert_eq!(head, content[..limit.min(content.len())], "{name}, {limit}");
        }
        // From a content kept, the same.
        store.read(&path).unwrap();
        assert_eq!(store.read_head(&path, 20).unwrap().unwrap(), content[..20]);
    }
    // Written again (here or by another store): the new content's head.
    let path = p("data/mail/a/INBOX/text");
    open(&base).write(&path, b"Subject: changed\r\n\r\n", How::default()).unwrap();
    assert_eq!(store.read_head(&path, 9).unwrap().unwrap(), b"Subject: ");
    assert_eq!(store.read_head(&path, 100).unwrap().unwrap(), b"Subject: changed\r\n\r\n");
    store.remove(&path, Expect::Any).unwrap();
    assert_eq!(store.read_head(&path, 9).unwrap(), None);
    // Through its path, as `File::open(…)?.take(n)` gives it.
    let _mounted = files::mount(Arc::new(open(&base)));
    let place = Folders::under(&base).data.join("mail/a/INBOX/noise");
    assert_eq!(files::read_head(&place, 1000).unwrap(), noise[..1000]);
    assert_eq!(files::read_head(base.join("plain.txt"), 3).map_err(|e| e.kind()), Err(std::io::ErrorKind::NotFound));
    std::fs::write(base.join("plain.txt"), b"plain bytes").unwrap();
    assert_eq!(files::read_head(base.join("plain.txt"), 5).unwrap(), b"plain");
    let _ = std::fs::remove_dir_all(&base);
}

/// One byte of a file's blob flipped in place, its length kept.
fn flip(store: &Store, path: &LogicalPath, generation: u64, copy: u8, at: usize) {
    let place = store.blob_place(path, super::format::Role::File, generation, copy);
    let mut bytes = std::fs::read(&place).unwrap();
    bytes[at] ^= 0x55;
    std::fs::write(&place, bytes).unwrap();
}

fn noisy(n: usize, seed: u32) -> Vec<u8> {
    (0..n as u32).map(|i| (i.wrapping_add(seed).wrapping_mul(2_654_435_761) >> 13) as u8).collect()
}

#[test]
fn a_head_whose_first_copy_is_damaged_comes_from_its_twin_and_marks_the_copy() {
    let base = scratch("head-twin");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let path = p("data/drafts/d1");
    let content = noisy(200_000, 1);
    store.write(&path, &content, How { only_here: true, uncompressed: true, ..How::default() }).unwrap();
    let generation = store.stat(&path).unwrap().unwrap().generation;
    // In its first piece of content: the head itself does not open from copy 0.
    flip(&store, &path, generation, 0, 2_000);
    assert_eq!(store.read_head(&path, 1_000).unwrap().unwrap(), content[..1_000]);
    assert!(store.stat(&path).unwrap().unwrap().damaged, "copy 0 marked, once read under the lock");
    assert!(store.take_notices().iter().any(|n| matches!(n, Notice::Mended { from: Source::Twin, .. })));
    // Read again: from the twin, never from the damaged copy.
    assert_eq!(store.read_head(&path, 1_000).unwrap().unwrap(), content[..1_000]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_copy_damaged_in_place_is_never_served_without_the_lock() {
    let base = scratch("damaged");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let path = p("config/big.toml");
    let (first, second) = (noisy(100_000, 2), noisy(100_000, 3));
    let how = How { uncompressed: true, ..How::default() };
    store.write(&path, &first, how).unwrap();
    store.write(&path, &second, how).unwrap();
    let generation = store.stat(&path).unwrap().unwrap().generation;
    store.forget_contents();
    // Its kept list unchanged on the disk: the lock-free way is tried first, and refuses it.
    flip(&store, &path, generation, 0, 50_000);
    for _ in 0..3 {
        let opened = store.read(&path).unwrap().unwrap();
        assert_eq!(opened.bytes, first, "its earlier version, never the damaged copy");
        assert!(matches!(opened.from, Source::Earlier { .. }));
    }
    assert!(store.stat(&path).unwrap().unwrap().damaged);
    assert_eq!(store.take_notices().len(), 1, "said once");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn heads_beside_a_writer_are_always_whole() {
    let base = scratch("heads-beside");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let path = p("data/mail/a/INBOX/m");
    let body = |i: usize| format!("round {i:04}\n{}", "x".repeat(100_000)).into_bytes();
    store.write(&path, &body(0), How::unversioned()).unwrap();
    let writing = std::thread::spawn({
        let base = base.clone();
        move || {
            let writer = open(&base);
            for i in 1..=150 {
                writer.write(&p("data/mail/a/INBOX/m"), &body(i), How::unversioned()).unwrap();
            }
        }
    });
    let mut seen = 0;
    while !writing.is_finished() {
        let head = store.read_head(&path, 11).unwrap().unwrap();
        assert!(head.starts_with(b"round ") && head.len() == 11, "{head:?}");
        seen += 1;
    }
    writing.join().unwrap();
    assert!(seen > 0);
    assert_eq!(store.read_head(&path, 10).unwrap().unwrap(), b"round 0150");
    assert!(!store.stat(&path).unwrap().unwrap().damaged);
    assert!(store.take_notices().is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_removed_or_purged_file_leaves_the_contents_at_once() {
    let base = scratch("forget-removed");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    for name in ["data/clients/c1/a", "data/clients/c1/sub/b", "data/clients/c2/a", "config/x"] {
        store.write(&p(name), name.as_bytes(), How::default()).unwrap();
        store.read(&p(name)).unwrap();
    }
    assert_eq!(store.contents_held().0, 4);
    store.remove(&p("config/x"), Expect::Any).unwrap();
    assert_eq!(store.contents_held().0, 3);
    store.purge_under(&p("data/clients/c1")).unwrap();
    assert_eq!(store.contents_held().0, 1, "c2's file alone is left");
    store.purge(&p("data/clients/c2/a")).unwrap();
    assert_eq!(store.contents_held(), (0, 0));
    let _ = std::fs::remove_dir_all(&base);
}

/// A part of a file (a log read on where it grew): the same bytes as the
/// whole file cut there, sealed uncompressed (its pieces read in place) or
/// compressed (read whole), across pieces, past its end, never an older
/// content after a write; a part whose piece is damaged comes from the twin.
#[test]
fn a_part_of_a_file_is_the_same_as_the_whole_cut() {
    let base = scratch("range");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    // 5 pieces of content and a bit, over the contents' largest kept (read from the disk each time).
    let content = noisy(5 * 65_536 + 1_000 + (2 << 20), 3);
    for (path, how) in [("data/texts/log/a.jsonl", How { only_here: true, uncompressed: true, ..How::default() }), ("data/texts/log/b.jsonl", How::only_here())] {
        let path = p(path);
        store.write(&path, &content, how).unwrap();
        let len = content.len() as u64;
        for (from, n) in [(0, 10), (0, 65_536), (65_530, 20), (65_536, 65_536), (3 * 65_536 + 7, 200_000), (len - 5, 5), (len - 5, 100), (len, 10), (len + 10, 10), (17, 0)] {
            let got = store.read_range(&path, from, n).unwrap().unwrap();
            let (a, b) = ((from.min(len)) as usize, ((from + n).min(len)) as usize);
            assert_eq!(got, content[a..b], "{path} {from}+{n}");
        }
        // Written again: the new content, never the one read before.
        let newer = noisy(content.len() + 100, 4);
        store.write(&path, &newer, how).unwrap();
        assert_eq!(store.read_range(&path, 70_000, 30).unwrap().unwrap(), newer[70_000..70_030]);
        store.write(&path, &content, how).unwrap();
    }
    // A damaged piece inside the part asked: never served; read whole under the lock, from the twin, and marked.
    let path = p("data/texts/log/a.jsonl");
    let generation = store.stat(&path).unwrap().unwrap().generation;
    // The clear header (28), piece 0 (4 + 512 + 40), three pieces of content (4 + 65 536 + 40 each): inside the fourth.
    flip(&store, &path, generation, 0, 28 + 556 + 3 * 65_580 + 100);
    assert_eq!(store.read_range(&path, 3 * 65_536, 1_000).unwrap().unwrap(), content[3 * 65_536..3 * 65_536 + 1_000]);
    assert!(store.stat(&path).unwrap().unwrap().damaged, "copy 0 marked, once read under the lock");
    assert_eq!(store.read_range(&path, 3 * 65_536, 1_000).unwrap().unwrap(), content[3 * 65_536..3 * 65_536 + 1_000]);
    let _ = std::fs::remove_dir_all(&base);
}

/// A part of a log whose pieces were cut short or shifted on the disk, by
/// someone without the key: the lengths and the end's flag are sealed only
/// inside each piece, so a part never rests on them alone. The forged copy
/// does not read as a part; read whole, it is found damaged, marked, and the
/// twin gives the right bytes.
#[test]
fn a_forged_cut_or_shift_of_a_part_is_never_served() {
    let base = scratch("range-forged");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let content = noisy(5 * 65_536 + 1_000 + (2 << 20), 5);
    let how = How { only_here: true, uncompressed: true, ..How::default() };
    // The clear header (28), piece 0 (4 + 512 + 40), then content pieces of 4 + 65 536 + 40 bytes each.
    let piece = |i: usize| 28 + 556 + (i - 1) * 65_580;
    let forge = |path: &LogicalPath, change: &dyn Fn(&mut Vec<u8>)| {
        let generation = store.stat(path).unwrap().unwrap().generation;
        let place = store.blob_place(path, super::format::Role::File, generation, 0);
        let mut bytes = std::fs::read(&place).unwrap();
        change(&mut bytes);
        std::fs::write(&place, bytes).unwrap();
    };
    // Cut: the third content piece's length says it is the last.
    let cut = p("data/texts/log/cut.jsonl");
    store.write(&cut, &content, how).unwrap();
    forge(&cut, &|bytes| bytes[piece(3)] |= 0x80);
    let from = 2 * 65_536 + 10;
    assert_eq!(store.read_range(&cut, from as u64, 100).unwrap().unwrap(), content[from..from + 100], "never cut where the forged flag says");
    assert!(store.stat(&cut).unwrap().unwrap().damaged, "copy 0 marked, once read whole");
    assert_eq!(store.read_range(&cut, 0, content.len() as u64 + 10).unwrap().unwrap(), content, "the whole log, from the twin");
    // Shift: the first content piece, passed over, replaced by a shorter one of junk.
    let shifted = p("data/texts/log/shifted.jsonl");
    store.write(&shifted, &content, how).unwrap();
    forge(&shifted, &|bytes| {
        let at = piece(1);
        let junk: Vec<u8> = (1_040u32.to_be_bytes().into_iter()).chain(std::iter::repeat_n(7u8, 1_040)).collect();
        bytes.splice(at..at + 65_580, junk);
    });
    assert_eq!(store.read_range(&shifted, 65_536, 100).unwrap().unwrap(), content[65_536..65_636], "never the bytes of another place");
    assert!(store.stat(&shifted).unwrap().unwrap().damaged, "copy 0 marked, once read whole");
    // Untouched, a part past the end checks the end's size and gives nothing more.
    let whole = p("data/texts/log/whole.jsonl");
    store.write(&whole, &content, how).unwrap();
    assert_eq!(store.read_range(&whole, content.len() as u64 - 3, 50).unwrap().unwrap(), content[content.len() - 3..]);
    assert!(!store.stat(&whole).unwrap().unwrap().damaged);
    let _ = std::fs::remove_dir_all(&base);
}

/// A change that opens the content it changes (an append through a handle,
/// `update`) decrypts on the calling thread: counted as such on the window's.
#[test]
fn a_change_that_opens_its_content_counts_on_the_window_s_thread() {
    let base = scratch("window-update");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let path = p("data/notes/log.txt");
    store.write(&path, b"one\n", How::default()).unwrap();
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                super::mark_window_thread();
                let before = super::window_reads().opened;
                store.update(&path, How::default(), &mut |old| Ok(Some([old.unwrap_or_default(), b"two\n"].concat()))).unwrap();
                let after = super::window_reads().opened;
                super::unmark_window_thread();
                assert!(after > before, "the update's decryption counted");
            })
            .join()
            .unwrap();
    });
    assert_eq!(text(&store, "data/notes/log.txt").as_deref(), Some("one\ntwo\n"));
    let _ = std::fs::remove_dir_all(&base);
}

/// A sealed write, a rename and a removal made on the window's thread are
/// each counted as written (a line of the folder's journal each, docs/store.md,
/// "Threads"); a read given from memory writes nothing; the same write on
/// another thread is not counted.
#[test]
fn a_sealed_write_counts_on_the_window_s_thread() {
    let base = scratch("window-write");
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let (path, moved) = (p("state/sioul/view.toml"), p("state/sioul/view-moved.toml"));
    store.write(&path, b"a = 1\n", How::default()).unwrap();
    let counted = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                super::mark_window_thread();
                let read = super::window_reads();
                let _ = text(&store, "state/sioul/view.toml");
                assert_eq!(super::window_reads().written, read.written, "a read writes nothing");
                store.write(&path, b"a = 2\n", How::default()).unwrap();
                store.rename(&path, &moved, Expect::Any).unwrap();
                store.remove(&moved, Expect::Any).unwrap();
                let after = super::window_reads();
                super::unmark_window_thread();
                after.written - read.written
            })
            .join()
            .unwrap()
    });
    assert!(counted >= 3, "a write, a rename and a removal, each a journal line at least: {counted}");
    let here = super::window_reads();
    store.write(&path, b"a = 3\n", How::default()).unwrap();
    assert_eq!(super::window_reads(), here, "off the window's thread, nothing counted");
    let _ = std::fs::remove_dir_all(&base);
}
