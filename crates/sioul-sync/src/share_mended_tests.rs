// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Files whose current copy is damaged while changes made here were not shared
//! yet, while others come, and while what was lost is looked for; then the same
//! over many generated sequences. Invented data only.

use super::super::switch_more_tests::seeds;
use super::*;

/// The bookmark's file, by the name it travels by.
const PAGE_RECORD: &str = "files/bookmarks/0123456789abcdef.md";

/// The desk's bookmarks, each with its text.
fn pages(device: &Computer) -> Vec<String> {
    files::read_dir(device.path(PAGE).parent().unwrap()).unwrap().flatten().map(|e| files::read_to_string(e.path()).unwrap()).collect()
}

/// Every kind of file with two changes made between two exchanges, the copy
/// that holds both damaged: the first change, whole in the version that still
/// opens, goes to the other device like any change. So too when the last
/// exchange itself wrote the files, whichever way they are written again.
#[test]
fn a_change_no_exchange_had_seen_goes_out_from_the_earlier_version() {
    for (received, how) in [(false, "check"), (true, "check"), (false, "edit"), (true, "edit")] {
        let what = format!("{how}, {}", if received { "written by the exchange" } else { "looked at" });
        let mut pair = Pair::new(&format!("behind-unsent-{how}-{received}"), true);
        bookmarks_read(&pair);
        let versions = [
            [(MEDICINES, medicine("iron", "one")), (SETTINGS, "[planning]\nwindow_days = 5\nmorning = 61\n".into()), (BLOCKED, "a@example.org\nb@example.org\n".into()), (ADDRESSES, "FN:First\n".into()), (PAGE, bookmark("First"))],
            [(MEDICINES, medicine("iron", "two") + &medicine("magnesium", "two")), (SETTINGS, "[planning]\nwindow_days = 6\n".into()), (BLOCKED, "a@example.org\nc@example.org\n".into()), (ADDRESSES, "FN:Second\n".into()), (PAGE, bookmark("Second"))],
            [(MEDICINES, medicine("iron", "two") + &medicine("magnesium", "two") + &medicine("zinc", "two")), (SETTINGS, "[planning]\nwindow_days = 6\nevening = 81\n".into()), (BLOCKED, "a@example.org\nc@example.org\nd@example.org\n".into()), (ADDRESSES, "FN:Third\n".into()), (PAGE, bookmark("Third"))],
        ];
        for (file, text) in &versions[0] {
            put(if received { &pair.phone } else { &pair.desk }, file, text);
        }
        if received {
            pair.exchange(&pair.phone);
            pair.exchange(&pair.desk);
        } else {
            pair.settle();
        }
        for texts in &versions[1..] {
            std::thread::sleep(std::time::Duration::from_millis(3));
            for (file, text) in texts {
                put(&pair.desk, file, text);
            }
        }
        for (file, text) in &versions[1] {
            read_as_earlier(&mut pair, file, text);
        }
        desk_starts_again(&pair);
        if how == "edit" {
            put(&pair.desk, MEDICINES, &(read(&pair.desk, MEDICINES) + &medicine("zinc", "three")));
            put(&pair.desk, SETTINGS, &(read(&pair.desk, SETTINGS) + "evening = 83\n"));
            put(&pair.desk, BLOCKED, &(read(&pair.desk, BLOCKED) + "e@example.org\n"));
        }
        pair.sealed[0].check(true).unwrap();
        pair.settle();
        both_hold(&pair, MEDICINES, &["iron", "\"two\"", "magnesium"], &["\"one\""], &what);
        both_hold(&pair, SETTINGS, &["window_days = 6"], &["morning"], &what);
        both_hold(&pair, BLOCKED, &["a@", "c@"], &["b@"], &what);
        both_hold(&pair, ADDRESSES, &["Second"], &[], &what);
        both_hold(&pair, PAGE, &["Second"], &[], &what);
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(pages(device).len(), 1, "{what}: no copy beside");
        }
        if how == "edit" {
            both_hold(&pair, MEDICINES, &["zinc", "\"three\""], &[], &what);
            both_hold(&pair, SETTINGS, &["evening = 83"], &[], &what);
            both_hold(&pair, BLOCKED, &["e@"], &[], &what);
        }
    }
}

/// The same with a memory an older Sioul wrote, which does not say when the
/// exchange wrote a file: a later value made here over one said here goes,
/// nothing is taken out, and a bookmark stays beside what comes.
#[test]
fn where_the_last_look_is_not_known_nothing_is_taken_out() {
    let mut pair = Pair::new("behind-no-look", true);
    bookmarks_read(&pair);
    put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 5\nmorning = 61\n");
    put(&pair.desk, PAGE, &bookmark("First"));
    pair.settle();
    for text in ["[planning]\nwindow_days = 6\n", "[planning]\nwindow_days = 6\nevening = 81\n"] {
        put(&pair.desk, SETTINGS, text);
    }
    for title in ["Second", "Third"] {
        put(&pair.desk, PAGE, &bookmark(title));
    }
    read_as_earlier(&mut pair, SETTINGS, "[planning]\nwindow_days = 6\n");
    read_as_earlier(&mut pair, PAGE, &bookmark("Second"));
    let mut memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
    memory.files.remove(SETTINGS);
    memory.files.remove(PAGE_RECORD);
    for (key, known) in &mut memory.entries {
        // As dated by the desk's own clock, where the tests' is another.
        if key.starts_with(SETTINGS) {
            known.c = 1 << 16;
        }
    }
    memory.save(&pair.desk.memory).unwrap();
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    pair.settle();
    both_hold(&pair, SETTINGS, &["window_days = 6", "morning = 61"], &[], "not known");
    assert!(pages(&pair.desk).iter().any(|text| text.contains("Second")), "{:?}", pages(&pair.desk));
}

/// What was changed in the version that still opens is dated by it: what the
/// other device said after it wins, what it said before does not.
#[test]
fn a_change_no_exchange_had_seen_is_dated_by_its_version() {
    for phone_later in [true, false] {
        let mut pair = Pair::new(&format!("behind-dated-{phone_later}"), true);
        pair.now.set(clock_ms() - HOUR);
        put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 5\n");
        pair.settle();
        let wait = || std::thread::sleep(std::time::Duration::from_millis(20));
        let real = |pair: &Pair| pair.now.set(clock_ms() - MINUTE);
        let phone = |pair: &Pair| put(&pair.phone, SETTINGS, "[planning]\nwindow_days = 9\n");
        wait();
        if !phone_later {
            phone(&pair);
            wait();
        }
        put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 6\n");
        put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 6\nevening = 81\n");
        if phone_later {
            wait();
            phone(&pair);
        }
        read_as_earlier(&mut pair, SETTINGS, "[planning]\nwindow_days = 6\n");
        desk_starts_again(&pair);
        real(&pair);
        pair.exchange(&pair.phone);
        real(&pair);
        // Read while the desk's file is behind: it waits.
        pair.exchange(&pair.desk);
        pair.sealed[0].check(true).unwrap();
        pair.settle();
        both_hold(&pair, SETTINGS, &[if phone_later { "window_days = 9" } else { "window_days = 6" }], &[], "the later one");
    }
}

/// A change made between an exchange's look and its writes, in a file that
/// exchange writes: no look read it. The copy damaged then, by that write or by
/// a later change, the version that opens gives it back whole, and what the
/// exchange wrote of the other device's stays on both.
#[test]
fn a_change_made_while_an_exchange_runs_goes_out_from_the_earlier_version() {
    for changed_after in [false, true] {
        let what = format!("changed after: {changed_after}");
        let mut pair = Pair::new(&format!("behind-while-it-ran-{changed_after}"), true);
        put(&pair.desk, MEDICINES, &(medicine("iron", "one") + &medicine("iodine", "one")));
        pair.settle();
        put(&pair.phone, MEDICINES, &(read(&pair.phone, MEDICINES) + &medicine("magnesium", "three")));
        pair.exchange(&pair.phone);
        let pressed = medicine("iron", "two") + &medicine("zinc", "two");
        let (path, text) = (pair.desk.path(MEDICINES), pressed.clone());
        super::super::tests::PRESS_BEFORE_WRITES.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(move || {
                let wait = || std::thread::sleep(std::time::Duration::from_millis(3));
                wait();
                files::write(&path, text).unwrap();
                wait();
            }));
        });
        pair.exchange(&pair.desk);
        assert!(super::super::tests::PRESS_BEFORE_WRITES.with(|hook| hook.borrow().is_none()), "changed while it ran");
        let written = read(&pair.desk, MEDICINES);
        assert!(["\"two\"", "zinc", "magnesium"].iter().all(|one| written.contains(one)) && !written.contains("iodine"), "{written}");
        if changed_after {
            put(&pair.desk, MEDICINES, &(written.clone() + &medicine("copper", "two")));
            read_as_earlier(&mut pair, MEDICINES, &written);
        } else {
            read_as_earlier(&mut pair, MEDICINES, &pressed);
        }
        desk_starts_again(&pair);
        pair.sealed[0].check(true).unwrap();
        pair.settle();
        both_hold(&pair, MEDICINES, &["iron", "\"two\"", "zinc", "magnesium"], &["\"one\"", "iodine"], &what);
    }
}

/// A file carried whole, changed twice here since the last exchange, its last
/// copy damaged: an older word of the other device, a change or a take-out,
/// waits for the file to be mended, and the change made here later wins.
#[test]
fn an_older_word_never_goes_over_a_whole_file_changed_here_since() {
    for taken_out in [false, true] {
        let what = format!("taken out: {taken_out}");
        let mut pair = Pair::new(&format!("behind-whole-{taken_out}"), true);
        pair.now.set(clock_ms() - HOUR);
        put(&pair.desk, ADDRESSES, "FN:First\n");
        pair.settle();
        let wait = || std::thread::sleep(std::time::Duration::from_millis(20));
        let real = |pair: &Pair| pair.now.set(clock_ms() - MINUTE);
        wait();
        if taken_out {
            files::remove_file(pair.phone.path(ADDRESSES)).unwrap();
        } else {
            put(&pair.phone, ADDRESSES, "FN:Phone\n");
        }
        real(&pair);
        pair.exchange(&pair.phone);
        wait();
        for name in ["Second", "Third"] {
            put(&pair.desk, ADDRESSES, &format!("FN:{name}\n"));
        }
        read_as_earlier(&mut pair, ADDRESSES, "FN:Second\n");
        desk_starts_again(&pair);
        real(&pair);
        let desk = pair.exchange(&pair.desk);
        assert!(desk.received == 0 && desk.pending == 1, "{what}: it waits: {desk:?}");
        pair.sealed[0].check(true).unwrap();
        pair.settle();
        both_hold(&pair, ADDRESSES, &["Second"], &[], &what);
    }
}

/// The phone's first round read by the desk no more, and the desk's own first
/// round away: an older value of an entry comes while its later one is looked for.
fn looked_for(name: &str) -> (Pair, impl Fn() + use<>) {
    let mut pair = Pair::new(name, true);
    put(&pair.phone, MEDICINES, &(medicine("iron", "one") + &medicine("iodine", "one")));
    pair.settle();
    let old = read(&pair.desk, MEDICINES);
    put(&pair.desk, MEDICINES, &(medicine("iron", "two") + &medicine("iodine", "one")));
    pair.settle();
    fill_first_round(&pair);
    read_as_earlier(&mut pair, MEDICINES, &old);
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    let back = hide_round(&pair, &pair.desk.id, 1);
    pair.exchange(&pair.desk);
    let memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
    let iron = format!("{MEDICINES}#medicine{SEP}{MARK}iron");
    assert!(memory.lacked.contains_key(&iron) && memory.entries.contains_key(&iron), "the older one came, the later one is looked for: {:?}", memory.lacked);
    (pair, back)
}

/// An entry changed here, added, or taken out while its later value is looked
/// for: what was said here last holds everywhere, once the round opens or if
/// it never does.
#[test]
fn what_is_said_here_while_an_entry_is_looked_for_goes_out() {
    for (n, comes_back) in [(1, true), (2, false)] {
        for taken_out in [false, true] {
            let (pair, back) = looked_for(&format!("behind-said-{n}-{taken_out}"));
            put(&pair.desk, MEDICINES, &((if taken_out { String::new() } else { medicine("iron", "three") }) + &medicine("iodine", "one") + &medicine("zinc", "three")));
            desk_starts_again(&pair);
            pair.exchange(&pair.desk);
            pair.exchange(&pair.phone);
            let phone = read(&pair.phone, MEDICINES);
            assert!(phone.contains("zinc") && !phone.contains("\"two\"") && phone.contains("iron") != taken_out, "at once: {phone}");
            if comes_back {
                back();
            } else {
                for _ in 0..20 {
                    pair.now.set(pair.now.get() + 4 * MINUTE);
                    pair.exchange(&pair.desk);
                }
            }
            desk_starts_again(&pair);
            pair.settle();
            both_hold(&pair, MEDICINES, if taken_out { &["zinc", "iodine"] } else { &["iron", "\"three\"", "zinc"] }, if taken_out { &["iron", "\"two\""] } else { &["\"two\""] }, "said here last");
        }
    }
}

/// An entry of which nothing came yet, taken out here while it is looked for:
/// gone on the other device too, also when the round never opens. A file of no
/// bytes takes nothing out at once.
#[test]
fn an_entry_taken_out_while_it_is_looked_for_goes_everywhere() {
    for emptied in [false, true] {
        let mut pair = Pair::new(&format!("behind-out-{emptied}"), true);
        let (old, new) = ("[planning]\nwindow_days = 5\nmorning = 61\n", "[planning]\nwindow_days = 6\nmorning = 61\n");
        put(&pair.desk, SETTINGS, old);
        put(&pair.desk, SETTINGS, new);
        pair.settle();
        fill_first_round(&pair);
        read_as_earlier(&mut pair, SETTINGS, old);
        desk_starts_again(&pair);
        pair.sealed[0].check(true).unwrap();
        let _back = hide_round(&pair, &pair.desk.id, 1);
        pair.exchange(&pair.desk);
        if emptied {
            put(&pair.desk, SETTINGS, "");
            pair.exchange(&pair.desk);
            pair.exchange(&pair.phone);
            assert!(read(&pair.phone, SETTINGS).contains("window_days = 6"), "a file being written");
        }
        put(&pair.desk, SETTINGS, "[planning]\nmorning = 61\n");
        for _ in 0..20 {
            pair.now.set(pair.now.get() + 4 * MINUTE);
            pair.exchange(&pair.desk);
            pair.exchange(&pair.phone);
        }
        both_hold(&pair, SETTINGS, &["morning = 61"], &["window_days"], "taken out");
    }
}

/// The letters' list gone blank while its later version is looked for: never
/// taken out, however long it stays so, and back once the round opens.
#[test]
fn a_list_gone_blank_while_it_is_looked_for_is_never_taken_out() {
    let config = Config { storage: sioul_core::storage::Storage { moved: 1_700_000_000, ..Default::default() }, ..Config::default() };
    let list = "data/records/letters/letters.toml";
    let texts = ["one", "two"].map(|title| format!("[[letter]]\nid = \"l1\"\ntitle = \"{title}\"\n"));
    let mut pair = Pair::new("behind-list-blank", true);
    let exchange = |pair: &Pair, device: &Computer| {
        pair.now.set(pair.now.get() + 4 * MINUTE);
        std::thread::sleep(std::time::Duration::from_millis(2));
        let stores = stores_of(&config, &device.roots, &|_| true);
        exchange(&Sharing { folder: &pair.folder, computer: &device.id, key: &pair.key, memory: &device.memory, files: true, hurry: None }, &stores, pair.now.get()).unwrap()
    };
    let both = |pair: &Pair| {
        for _ in 0..3 {
            exchange(pair, &pair.desk);
            exchange(pair, &pair.phone);
        }
    };
    for text in &texts {
        put(&pair.desk, list, text);
        both(&pair);
    }
    assert_eq!(read(&pair.phone, list), texts[1]);
    for more in [(100..900).map(|n| line(n) + "\n").collect::<String>(), text(&[901]), text(&[904])] {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(NOTICES)), &more).unwrap();
        both(&pair);
    }
    read_as_earlier(&mut pair, list, &texts[0]);
    forget_held(&pair.desk.memory, &stores_of(&config, &pair.desk.roots, &|_| true));
    pair.sealed[0].check(true).unwrap();
    let back = hide_round(&pair, &pair.desk.id, 1);
    exchange(&pair, &pair.desk);
    assert!(Memory::read_all(&pair.desk.memory, &pair.desk.id).lacked.contains_key(&format!("{LETTERS_LIST}#")));
    put(&pair.desk, list, "\n");
    for turn in 0..6 {
        exchange(&pair, &pair.desk);
        exchange(&pair, &pair.phone);
        assert_eq!(files::read_to_string(pair.phone.path(list)).ok().as_ref(), Some(&texts[1]), "turn {turn}: still on the phone");
    }
    // No longer a list caught while it is written.
    std::thread::sleep(LIST_SETTLES);
    for _ in 0..3 {
        exchange(&pair, &pair.desk);
        exchange(&pair, &pair.phone);
    }
    back();
    forget_held(&pair.desk.memory, &stores_of(&config, &pair.desk.roots, &|_| true));
    both(&pair);
    for device in [&pair.desk, &pair.phone] {
        assert_eq!(read(device, list), texts[1]);
        assert_eq!(files::read_dir(device.path(list).parent().unwrap()).unwrap().flatten().count(), 1, "no copy beside");
    }
}

/// A file damaged again while what it lacked is looked for, a change made over
/// its first earlier version whole in the version that opens now: that change
/// goes out, and what is found then is older.
#[test]
fn a_change_made_while_an_entry_is_looked_for_outlives_a_second_damage() {
    for taken_out in [false, true] {
        let mut pair = Pair::new(&format!("behind-twice-{taken_out}"), true);
        let (old, new) = ("[planning]\nwindow_days = 5\nmorning = 61\n", "[planning]\nwindow_days = 6\nmorning = 61\n");
        put(&pair.desk, SETTINGS, old);
        put(&pair.desk, SETTINGS, new);
        pair.settle();
        fill_first_round(&pair);
        read_as_earlier(&mut pair, SETTINGS, old);
        desk_starts_again(&pair);
        pair.sealed[0].check(true).unwrap();
        let back = hide_round(&pair, &pair.desk.id, 1);
        pair.now.set(clock_ms() - MINUTE);
        pair.exchange(&pair.desk);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let changed = if taken_out { "[planning]\nmorning = 61\n" } else { "[planning]\nwindow_days = 7\nmorning = 61\n" };
        put(&pair.desk, SETTINGS, changed);
        put(&pair.desk, SETTINGS, &format!("{changed}evening = 81\n"));
        read_as_earlier(&mut pair, SETTINGS, changed);
        desk_starts_again(&pair);
        pair.sealed[0].check(true).unwrap();
        pair.exchange(&pair.desk);
        back();
        desk_starts_again(&pair);
        pair.settle();
        if taken_out {
            both_hold(&pair, SETTINGS, &["morning = 61"], &["window_days"], "taken out");
        } else {
            both_hold(&pair, SETTINGS, &["window_days = 7", "morning = 61"], &[], "changed");
        }
    }
}

/// What the earlier version holds and no record gives, found at the last look
/// without being sent, or in a file that joins again: dated by that version,
/// never by its mending, so that what the other device said since wins.
#[test]
fn a_value_not_sent_before_the_damage_is_dated_by_its_version() {
    for joins_again in [true, false] {
        let what = format!("joins again: {joins_again}");
        let mut pair = Pair::new(&format!("behind-dated-unsent-{joins_again}"), true);
        pair.now.set(clock_ms() - HOUR);
        put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 5\n");
        pair.settle();
        let wait = || std::thread::sleep(std::time::Duration::from_millis(5));
        wait();
        let second = if joins_again { "[planning]\nwindow_days = 5\nmorning = 61\n" } else { "[planning]\nwindow_days = 6\n" };
        put(&pair.desk, SETTINGS, second);
        wait();
        let mut memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
        if joins_again {
            memory.rejoin.insert(SETTINGS.into());
        } else {
            let (_, stores) = desk_here(&pair);
            let (store, _) = locate(&stores, SETTINGS).unwrap();
            let stat = memory.files.get_mut(SETTINGS).unwrap();
            stat.entries = entries_of(store, second.as_bytes()).unwrap().into_iter().map(|(entry, value)| (entry, hash(&value))).collect();
            stat.seen = clock_ms();
        }
        memory.save(&pair.desk.memory).unwrap();
        wait();
        put(&pair.desk, SETTINGS, &format!("{second}evening = 81\n"));
        read_as_earlier(&mut pair, SETTINGS, second);
        wait();
        put(&pair.phone, SETTINGS, if joins_again { "[planning]\nwindow_days = 5\nmorning = 73\n" } else { "[planning]\nwindow_days = 9\n" });
        wait();
        pair.sealed[0].check(true).unwrap();
        desk_starts_again(&pair);
        pair.now.set(clock_ms() - MINUTE);
        assert_eq!(pair.exchange(&pair.desk).sent, 1, "{what}");
        pair.settle();
        both_hold(&pair, SETTINGS, &[if joins_again { "morning = 73" } else { "window_days = 9" }], &[], &what);
    }
}

/// A part no longer shared from here while something of it is looked for: the
/// device is at rest, and it comes back once the part is shared again.
#[test]
fn a_part_switched_off_leaves_nothing_looked_for() {
    let mut pair = Pair::new("behind-part-off", true);
    put(&pair.desk, MEDICINES, &medicine("iron", "one"));
    put(&pair.desk, MEDICINES, &(medicine("iron", "two") + &medicine("zinc", "one")));
    pair.settle();
    fill_first_round(&pair);
    read_as_earlier(&mut pair, MEDICINES, &medicine("iron", "one"));
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    let back = hide_round(&pair, &pair.desk.id, 1);
    pair.exchange(&pair.desk);
    assert!(!Memory::read_all(&pair.desk.memory, &pair.desk.id).lacked.is_empty());
    for _ in 0..20 {
        pair.now.set(pair.now.get() + 5 * MINUTE);
        let stores = stores_of(&Config::default(), &pair.desk.roots, &|part| part != "health");
        let desk = exchange(&Sharing { folder: &pair.folder, computer: &pair.desk.id, key: &pair.key, memory: &pair.desk.memory, files: true, hurry: None }, &stores, pair.now.get()).unwrap();
        assert!(!desk.problems.iter().any(|p| p.contains("lines-lost")), "{:?}", desk.problems);
        assert!(Memory::read_all(&pair.desk.memory, &pair.desk.id).lacked.is_empty());
    }
    back();
    desk_starts_again(&pair);
    pair.settle();
    both_hold(&pair, MEDICINES, &["iron", "\"two\"", "zinc"], &[], "shared again");
}

/// Small numbers from a seed, always the same.
struct Dice(u64);

impl Dice {
    fn of(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// The kinds of files of the sequences: a list of lines, settings, entries by
/// their ids, a file carried whole, one sealed apart.
const KINDS: [&str; 5] = [BLOCKED, SETTINGS, MEDICINES, ADDRESSES, PAGE];

/// An entry of a file, as the sequences name them: the file, the entry.
type Entry = (usize, usize);

/// What a file holds of its entries: each one's number, none when absent.
/// Of a list of lines, 0: there.
fn held(kind: usize, text: &str) -> [Option<u32>; 3] {
    let number = |text: &str, mark: &str| text.split(mark).nth(1).map(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap());
    let doses = || {
        let doc: toml::Value = toml::from_str(text).unwrap();
        let doses: BTreeMap<String, u32> = doc["medicine"].as_array().unwrap().iter().filter_map(|m| Some((m["id"].as_str()?.to_string(), m["dose"].as_str()?.parse().ok()?))).collect();
        doses
    };
    std::array::from_fn(|n| match kind {
        0 => text.contains(&format!("e{n}@example.org")).then_some(0),
        1 => number(text, &format!("value_{n} = ")),
        2 => doses().get(&format!("e{n}")).copied(),
        _ => (n == 0).then(|| number(text, "number ")).flatten(),
    })
}

/// The file's text for what it holds: one more entry always there, so that no file is ever without any.
fn worded(kind: usize, held: [Option<u32>; 3]) -> String {
    let each = |word: &dyn Fn(usize, u32) -> String| held.iter().enumerate().filter_map(|(n, v)| v.map(|v| word(n, v))).collect::<String>();
    match kind {
        0 => format!("always@example.org\n{}", each(&|n, _| format!("e{n}@example.org\n"))),
        1 => format!("[planning]\nalways = 1\n{}", each(&|n, v| format!("value_{n} = {v}\n"))),
        2 => medicine("always", "one") + &medicine("always-too", "one") + &each(&|n, v| medicine(&format!("e{n}"), &v.to_string())),
        3 => format!("FN:number {}\n", held[0].unwrap()),
        _ => bookmark(&format!("number {}", held[0].unwrap())),
    }
}

/// A change made by a person on one device, at a step of the sequence.
#[derive(Clone, Debug)]
struct Made {
    step: usize,
    entry: Entry,
    /// None: taken out.
    value: Option<u32>,
    desk: bool,
    /// Gone with a damaged copy before any exchange saw it.
    lost: bool,
    /// Made over an earlier version, what that one lacked not asked for yet.
    over: bool,
    /// Told, then in a copy that was damaged.
    hit: bool,
    /// Taken out on the desk again: the version read had given it back.
    again: bool,
}

/// The changes made on the desk to an entry since a step, put back as they were: none a word any more.
fn undo(made: &mut [Made], entry: Entry, since: usize) -> Vec<usize> {
    let undone: Vec<usize> = (0..made.len()).filter(|n| made[*n].desk && made[*n].entry == entry && made[*n].step > since && !made[*n].lost).collect();
    undone.iter().for_each(|n| made[*n].lost = true);
    undone
}

/// Whether `value` takes out on the desk an entry its last word there took out already.
fn out_already(made: &[Made], entry: Entry, value: Option<u32>) -> bool {
    value.is_none() && made.iter().rfind(|one| one.desk && !one.lost && one.entry == entry).is_some_and(|one| one.value.is_none())
}

/// Each exchange of a sequence: its step, whether the desk's, the files it read.
type Exchanges = [(usize, bool, [bool; 5])];

/// The last word each device told of an entry, the desk's then the phone's:
/// what an exchange finds otherwise than the device knew it. Changed then put
/// back between two exchanges, it is no word. And whether the desk took out
/// one it had added with nothing ever told of it.
fn last_words<'a>(made: &'a [Made], exchanges: &Exchanges, (kind, n): Entry) -> (Option<&'a Made>, Option<&'a Made>, bool) {
    // By device, the phone first: what it knows, what it last told, how far its changes were looked at.
    let (mut known, mut told, mut looked): ([Option<&Made>; 2], [Option<&Made>; 2], [usize; 2]) = ([None; 2], [None; 2], [0; 2]);
    let mut untold = false;
    for (at, desk, _) in exchanges.iter().filter(|(_, desk, reads)| !desk || reads[kind]) {
        let (me, other) = (usize::from(*desk), usize::from(!desk));
        let own = |one: &&Made| one.entry == (kind, n) && one.desk == *desk && !one.lost && one.step < *at && one.step >= looked[me];
        if let Some(word) = made.iter().filter(own).next_back() {
            if word.value != known[me].and_then(|known| known.value) || (known[me].is_none() && word.again) {
                known[me] = Some(word);
                told[me] = Some(word);
            } else if *desk && known[me].is_none() {
                untold = told[other].is_none();
            }
        }
        looked[me] = *at;
        if let Some(theirs) = told[other].filter(|theirs| known[me].is_none_or(|known| theirs.step > known.step)) {
            known[me] = Some(theirs);
        }
    }
    (told[1], told[0], untold)
}

/// One generated sequence, every kind of file at once: changes, take-outs and
/// exchanges on two devices, a change made between an exchange's look and its
/// writes, the desk's copies damaged, mended by the check or by an edit over
/// the earlier version, its own round away a while. At the end: both devices
/// hold the same, each entry as the person last left it, nothing taken out
/// that nobody took out, nothing back that was taken out, and of a bookmark
/// changed on both, each text somewhere. Where neither device had read the
/// other's word, the later one: a word is dated between when it was said and
/// the exchange that told it, and two whose times meet so may go either way.
///
/// `damage` false: the same sequence on a healthy profile.
///
/// What damage may change, and nothing else: an entry added then taken out on
/// the desk, of which no exchange ever told anything, and that the version read
/// again holds, stays on the desk alone; a bookmark changed over an earlier
/// version is kept beside the one that version lacked, whichever holds the
/// name; one told, its copy on the desk damaged then, is not kept beside the
/// one the phone had made without reading it; an entry changed over an earlier version, then put as that version had
/// it before any exchange read the file, counts as not changed (the file holds
/// what was read: what was lost comes back).
///
/// What an exchange writes over a change made to the same entry since its look
/// is lost on a healthy profile too: that change is not asked for.
fn sequence(seed: u64, steps: usize, damage: bool) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5);
    let mut pair = Pair::new(&format!("mended-{seed}-{damage}"), true);
    bookmarks_read(&pair);
    let mut made: Vec<Made> = Vec::new();
    let mut number = 0;
    for kind in 0..KINDS.len() {
        number += 1;
        put(&pair.desk, KINDS[kind], &worded(kind, [Some(if kind == 0 { 0 } else { number }), None, None]));
        made.push(Made { step: 0, entry: (kind, 0), value: Some(if kind == 0 { 0 } else { number }), desk: true, lost: false, over: false, hit: false, again: false });
    }
    pair.settle();
    fill_first_round(&pair);
    // The tests' clock put at this computer's, which dates the files.
    let exchange = |pair: &Pair, desk: bool| {
        std::thread::sleep(std::time::Duration::from_millis(3));
        pair.now.set(clock_ms() - MINUTE);
        let out = pair.exchange(if desk { &pair.desk } else { &pair.phone });
        std::thread::sleep(std::time::Duration::from_millis(3));
        format!("{} exchanges: sent {}, received {}, {:?}", if desk { "desk" } else { "phone" }, out.sent, out.received, out.problems)
    };
    // When each device exchanged; of the desk, the files it read then.
    let mut exchanges: Vec<(usize, bool, [bool; 5])> = vec![(1, true, [true; 5]), (2, false, [true; 5])];
    let mut behind = [false; 5];
    let mut mended = [false; 5];
    // What the earlier version read on the desk held, and since when.
    let mut read_then: [([Option<u32>; 3], usize); 5] = [([None; 3], 0); 5];
    // The change the desk's current copy of a file came by, while no exchange saw it.
    let mut last: [Option<usize>; 5] = [None; 5];
    // What the last change to a file put back as the earlier version had it.
    let mut undid: [Vec<usize>; 5] = Default::default();
    let mut said: Vec<String> = Vec::new();
    let mut back: Option<Box<dyn Fn()>> = None;
    // Another value for one entry of what a file holds, or none: the entry, its value.
    let another = |dice: &mut Dice, kind: usize, now: &[Option<u32>; 3], number: u32| {
        let n = if kind < 3 { dice.of(3) } else { 0 };
        (n, if kind < 3 && now[n].is_some() && (kind == 0 || dice.of(3) == 0) { None } else { Some(if kind == 0 { 0 } else { number }) })
    };
    // Of two: an exchange is at the first, what was changed while it ran at the second.
    // One kind of file half the time, by the seed, so that much happens to the same one.
    let most = (seed % KINDS.len() as u64) as usize;
    for step in (4..2 * steps + 4).step_by(2) {
        let kind = if dice.of(2) == 0 { most } else { dice.of(KINDS.len()) };
        match dice.of(20) {
            0..=8 => {
                let desk = dice.of(5) > 1;
                let device = if desk { &pair.desk } else { &pair.phone };
                let mut now = held(kind, &read(device, KINDS[kind]));
                number += 1;
                let (n, value) = another(&mut dice, kind, &now, number);
                now[n] = value;
                std::thread::sleep(std::time::Duration::from_millis(2));
                put(device, KINDS[kind], &worded(kind, now));
                if desk {
                    behind[kind] = false;
                    last[kind] = Some(made.len());
                }
                said.push(format!("{step}: {} sets {}/{n} to {value:?}", if desk { "desk" } else { "phone" }, KINDS[kind]));
                let over = desk && mended[kind];
                let undone = over && read_then[kind].0[n] == value;
                if desk {
                    undid[kind].clear();
                }
                if undone {
                    undid[kind] = undo(&mut made, (kind, n), read_then[kind].1);
                }
                let again = desk && out_already(&made, (kind, n), value);
                made.push(Made { step, entry: (kind, n), value, desk, lost: undone, over, hit: false, again });
            }
            9..=11 => {
                // Changed between this exchange's look and its writes, one time in three.
                let pressed = (dice.of(3) == 0).then(|| {
                    let mut now = held(kind, &read(&pair.desk, KINDS[kind]));
                    number += 1;
                    let (n, value) = another(&mut dice, kind, &now, number);
                    now[n] = value;
                    let (path, text) = (pair.desk.path(KINDS[kind]), worded(kind, now));
                    let written = text.clone();
                    super::super::tests::PRESS_BEFORE_WRITES.with(|hook| {
                        *hook.borrow_mut() = Some(Box::new(move || {
                            std::thread::sleep(std::time::Duration::from_millis(3));
                            files::write(&path, written).unwrap();
                            std::thread::sleep(std::time::Duration::from_millis(3));
                        }));
                    });
                    (n, value, text)
                });
                let out = exchange(&pair, true);
                exchanges.push((step, true, behind.map(|b| !b)));
                let (over, looked_for) = (mended[kind] && behind[kind], mended[kind]);
                for kind in (0..KINDS.len()).filter(|kind| !behind[*kind]) {
                    last[kind] = None;
                    mended[kind] = false;
                }
                said.push(format!("{step}: {out}"));
                // None made when the exchange ended at once, nothing having changed.
                let made_then = super::super::tests::PRESS_BEFORE_WRITES.with(|hook| hook.borrow_mut().take()).is_none();
                if let Some((n, value, text)) = pressed.filter(|_| made_then) {
                    let after = read(&pair.desk, KINDS[kind]);
                    let undone = over && read_then[kind].0[n] == value;
                    undid[kind] = if undone { undo(&mut made, (kind, n), read_then[kind].1) } else { Vec::new() };
                    behind[kind] = false;
                    // The exchange wrote the file after it: it is in the version before too.
                    last[kind] = (after == text).then_some(made.len());
                    let again = out_already(&made, (kind, n), value);
                    // A bookmark changed before what the version lacked was written here: over that version too.
                    made.push(Made { step: step + 1, entry: (kind, n), value, desk: true, lost: undone || held(kind, &after)[n] != value, over: over || (kind == 4 && looked_for), hit: false, again });
                    said.push(format!("{step}: while it ran, desk sets {}/{n} to {value:?}", KINDS[kind]));
                }
                // A file carried whole takes what came over its damaged copy.
                behind[3] &= files::read_current(&pair.desk.path(ADDRESSES)).is_err();
            }
            12..=14 => {
                let out = exchange(&pair, false);
                exchanges.push((step, false, [true; 5]));
                said.push(format!("{step}: {out}"));
            }
            15 | 16 if damage && !behind[kind] => {
                let place = sioul_core::sealed::LogicalPath::new(KINDS[kind]).unwrap();
                let versions = pair.sealed[0].versions(&place).unwrap();
                let Some(before) = versions.iter().find(|v| !v.current).map(|v| v.generation) else { continue };
                let Ok(earlier) = pair.sealed[0].read_version(&place, before) else { continue };
                let earlier = String::from_utf8(earlier.bytes).unwrap();
                let current = held(kind, &read(&pair.desk, KINDS[kind]));
                read_as_earlier(&mut pair, KINDS[kind], &earlier);
                desk_starts_again(&pair);
                behind[kind] = true;
                // Damaged again before an exchange read it: judged by the first version read.
                if !std::mem::replace(&mut mended[kind], true) {
                    read_then[kind] = (held(kind, &earlier), step);
                }
                if let Some(n) = last[kind].take() {
                    made[n].lost = true;
                    // What it had put back as before is as it was made again.
                    undid[kind].drain(..).for_each(|n| made[n].lost = false);
                } else if let Some(one) = made.iter_mut().rfind(|one| one.desk && !one.lost && one.entry == (kind, 0) && one.value == current[0]) {
                    one.hit = true;
                }
                said.push(format!("{step}: desk's {} damaged, reads {:?}", KINDS[kind], held(kind, &earlier)));
            }
            17 | 18 => {
                pair.sealed[0].check(true).unwrap();
                behind = [false; 5];
                said.push(format!("{step}: check"));
            }
            _ => {
                match back.take() {
                    Some(back) => back(),
                    None => back = Some(Box::new(hide_round(&pair, &pair.desk.id, 1))),
                }
                said.push(format!("{step}: desk's first round {}", if back.is_some() { "away" } else { "back" }));
            }
        }
    }
    if let Some(back) = back.take() {
        back();
    }
    pair.sealed[0].check(true).unwrap();
    for round in 0..4 {
        for desk in [true, false] {
            said.push(exchange(&pair, desk));
            exchanges.push((2 * steps + 4 + 2 * round + usize::from(!desk), desk, [true; 5]));
        }
    }
    let story = || format!("seed {seed}, damage {damage}:\n{}", said.join("\n"));
    for (kind, file) in KINDS.iter().enumerate() {
        let (desk, phone) = (held(kind, &read(&pair.desk, file)), held(kind, &read(&pair.phone, file)));
        for n in 0..if kind < 3 { 3 } else { 1 } {
            let words = || made.iter().filter(|one| one.entry == (kind, n) && !one.lost);
            // The exchange that told a word, or would have: the first of its device that read the file after it.
            let told = |one: &Made| exchanges.iter().filter(|(at, desk, reads)| *at > one.step && *desk == one.desk && (!one.desk || reads[kind])).map(|(at, ..)| *at).next().unwrap_or(usize::MAX);
            // Whether one device had read the other's word when it said its own.
            let seen = |first: &Made, then: &Made| exchanges.iter().filter(|(at, desk, _)| *at > first.step && *desk == first.desk).any(|(at, ..)| exchanges.iter().any(|(got, desk, reads)| got > at && *got < then.step && *desk == then.desk && (!then.desk || reads[kind])));
            let (here, there, untold) = last_words(&made, &exchanges, (kind, n));
            let last: Vec<&Made> = match (here, there) {
                (Some(here), Some(there)) if seen(here, there) || there.step > told(here) => vec![there],
                (Some(here), Some(there)) if seen(there, here) || here.step > told(there) => vec![here],
                (here, there) => here.into_iter().chain(there).collect(),
            };
            // Nobody's word is left: never there.
            let mut allowed: Vec<Option<u32>> = if last.is_empty() { vec![None] } else { last.iter().map(|one| one.value).collect() };
            if kind == 4 {
                // Of two last words, one is kept beside the other, whichever holds the name.
                let all: Vec<Option<u32>> = pages(&pair.desk).iter().chain(&pages(&pair.phone)).map(|text| held(4, text)[0]).collect();
                let apart: Vec<&Made> = match (here, there) {
                    (Some(here), Some(there)) if !seen(here, there) && !seen(there, here) => [here, there].into_iter().filter(|one| !one.hit || allowed == [one.value]).collect(),
                    _ => last.clone(),
                };
                assert!(apart.iter().all(|one| all.contains(&one.value)), "{file}: {:?} not all in {all:?}\n{}", apart.iter().map(|one| one.value).collect::<Vec<_>>(), story());
                // One written over an earlier version, and the one that version lacked.
                allowed.extend(words().filter(|one| one.over).flat_map(|one| words().filter(|word| word.step < one.step && told(word) < one.step).next_back()).map(|one| one.value));
            }
            let alone = damage && phone[n].is_none() && untold;
            assert!(desk[n] == phone[n] || alone, "{file}/{n}: the desk {:?}, the phone {:?}\n{}", desk[n], phone[n], story());
            assert!(allowed.contains(&phone[n]), "{file}/{n}: {:?}, not one of {allowed:?}\n{}", phone[n], story());
        }
    }
}

#[test]
fn generated_sequences_with_damage_lose_nothing() {
    for seed in seeds(1..=60, 2, &[28, 132]) {
        sequence(seed, 40, true);
    }
}

#[test]
fn the_same_sequences_on_a_healthy_profile_hold_the_same() {
    for seed in seeds(1..=12, 2, &[]) {
        sequence(seed, 40, false);
    }
}
