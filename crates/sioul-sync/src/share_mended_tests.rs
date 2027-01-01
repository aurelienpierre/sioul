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
    /// In a copy that was damaged since.
    hit: bool,
}

/// One generated sequence, every kind of file at once: changes, take-outs and
/// exchanges on two devices, the desk's copies damaged, mended by the check or
/// by an edit over the earlier version, its own round away a while. At the
/// end: both devices hold the same, each entry as the person last left it (one
/// of the two last words where neither device had seen the other's), nothing
/// taken out that nobody took out, and of a bookmark changed on both, each
/// text somewhere.
///
/// `damage` false: the same sequence on a healthy profile.
///
/// What damage may change, and nothing else: an entry taken out on the desk,
/// whose take-out no record says, and that the version read again holds, stays
/// on the desk alone; a bookmark changed over an earlier version is kept beside
/// the one shared; a bookmark changed on both, its copy on the desk damaged, is
/// not kept beside the phone's; an entry changed over an earlier version, then
/// put as that version had it before any exchange read the file, counts as not
/// changed (the file holds what was read: what was lost comes back).
fn sequence(seed: u64, steps: usize, damage: bool) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5);
    let mut pair = Pair::new(&format!("mended-{seed}-{damage}"), true);
    bookmarks_read(&pair);
    let mut made: Vec<Made> = Vec::new();
    let mut number = 0;
    for kind in 0..KINDS.len() {
        number += 1;
        put(&pair.desk, KINDS[kind], &worded(kind, [Some(if kind == 0 { 0 } else { number }), None, None]));
        made.push(Made { step: 0, entry: (kind, 0), value: Some(if kind == 0 { 0 } else { number }), desk: true, lost: false, over: false, hit: false });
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
    let mut said: Vec<String> = Vec::new();
    let mut back: Option<Box<dyn Fn()>> = None;
    for step in 3..steps + 3 {
        let kind = dice.of(KINDS.len());
        match dice.of(20) {
            0..=8 => {
                let desk = dice.of(5) > 1;
                let device = if desk { &pair.desk } else { &pair.phone };
                let mut now = held(kind, &read(device, KINDS[kind]));
                let n = if kind < 3 { dice.of(3) } else { 0 };
                number += 1;
                let value = if kind < 3 && now[n].is_some() && (kind == 0 || dice.of(3) == 0) { None } else { Some(if kind == 0 { 0 } else { number }) };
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
                if undone {
                    made.iter_mut().filter(|one| one.desk && one.entry == (kind, n) && one.step > read_then[kind].1).for_each(|one| one.lost = true);
                }
                made.push(Made { step, entry: (kind, n), value, desk, lost: undone, over, hit: false });
            }
            9..=11 => {
                let out = exchange(&pair, true);
                exchanges.push((step, true, behind.map(|b| !b)));
                for kind in (0..KINDS.len()).filter(|kind| !behind[*kind]) {
                    last[kind] = None;
                    mended[kind] = false;
                }
                // A file carried whole takes what came over its damaged copy.
                behind[3] &= files::read_current(&pair.desk.path(ADDRESSES)).is_err();
                said.push(format!("{step}: {out}"));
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
                read_as_earlier(&mut pair, KINDS[kind], &earlier);
                desk_starts_again(&pair);
                behind[kind] = true;
                mended[kind] = true;
                read_then[kind] = (held(kind, &earlier), step);
                if let Some(one) = made.iter_mut().rfind(|one| one.desk && !one.lost && one.entry.0 == kind) {
                    one.hit = true;
                }
                if let Some(n) = last[kind].take() {
                    made[n].lost = true;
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
    for _ in 0..4 {
        said.push(exchange(&pair, true));
        said.push(exchange(&pair, false));
    }
    let told = || format!("seed {seed}, damage {damage}:\n{}", said.join("\n"));
    for (kind, file) in KINDS.iter().enumerate() {
        let (desk, phone) = (held(kind, &read(&pair.desk, file)), held(kind, &read(&pair.phone, file)));
        for n in 0..if kind < 3 { 3 } else { 1 } {
            let of = |desk: bool| made.iter().filter(move |one| one.entry == (kind, n) && one.desk == desk && !one.lost).next_back();
            let (here, there) = (of(true), of(false));
            // Whether one device had read the other's word when it said its own.
            let seen = |first: &Made, then: &Made| exchanges.iter().filter(|(at, desk, _)| *at > first.step && *desk == first.desk).any(|(at, ..)| exchanges.iter().any(|(got, desk, reads)| got > at && *got < then.step && *desk == then.desk && (!then.desk || reads[kind])));
            let last: Vec<&Made> = match (here, there) {
                (Some(here), Some(there)) if seen(here, there) => vec![there],
                (Some(here), Some(there)) if seen(there, here) => vec![here],
                (here, there) => here.into_iter().chain(there).collect(),
            };
            // Nobody's word is left: never there.
            let mut allowed: Vec<Option<u32>> = if last.is_empty() { vec![None] } else { last.iter().map(|one| one.value).collect() };
            if kind == 4 {
                // Written over an earlier version, a bookmark stays beside the one shared.
                let all: Vec<Option<u32>> = pages(&pair.desk).iter().chain(&pages(&pair.phone)).map(|text| held(4, text)[0]).collect();
                assert!(last.iter().all(|one| one.hit || all.contains(&one.value)), "{file}: {allowed:?} not all in {all:?}\n{}", told());
                if made.iter().any(|one| one.entry == (4, 0) && one.over) {
                    allowed.extend(made.iter().filter(|one| one.entry == (4, 0) && !one.lost).map(|one| one.value));
                }
            }
            let alone = phone[n].is_none() && allowed.contains(&None) && made.iter().any(|one| one.entry == (kind, n) && one.desk && one.value.is_none());
            assert!(desk[n] == phone[n] || (damage && alone), "{file}/{n}: the desk {:?}, the phone {:?}\n{}", desk[n], phone[n], told());
            assert!(allowed.contains(&phone[n]), "{file}/{n}: {:?}, not one of {allowed:?}\n{}", phone[n], told());
        }
    }
}

#[test]
fn generated_sequences_with_damage_lose_nothing() {
    for seed in seeds(1..=60, 2, &[4, 28, 37]) {
        sequence(seed, 40, true);
    }
}

#[test]
fn the_same_sequences_on_a_healthy_profile_hold_the_same() {
    for seed in seeds(1..=12, 2, &[]) {
        sequence(seed, 40, false);
    }
}
