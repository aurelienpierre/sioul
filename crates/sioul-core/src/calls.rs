// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Calls screened on a phone (docs/android.md, "Calls";
//! docs/research/call-screening.md, section 8).
//!
//! Android asks Sioul about each call, as its "Caller ID & spam app", and
//! waits for the answer before the phone rings: the answer must come in
//! milliseconds, from Java alone (android/…/Calls.java), never from Sioul's
//! library. So Sioul writes ahead, in its state folder, a **table**
//! (`calls/table.json`): who each number is (by `phones::key`), the floors
//! that always ring, Expecting a call as your devices last said it,
//! and the coming days cut into **frames**, each with whether each row of the
//! people you know rings then (the Calls rows of the matrix of what reaches
//! you, `attention`: the times, Free time's cells, and the layers, today's
//! slots of time for you and do-not-disturb from its switch or a focus
//! session) and whether it is work or admin time; and, from version 2, the
//! call screening (`screening`): what becomes of the numbers nobody knows,
//! apart from the matrix, from do-not-disturb and from every state of yours.
//! Java decides in this order (version 2): what always rings (an emergency
//! number or its callback; a day after you call an emergency number); your
//! blocked numbers, refused; a second call within 15 minutes, which rings;
//! the people you know, by the frame for now; everyone else by the
//! screening, its hours and Expecting a call. No table, or past its frames:
//! it rings. Always through (`everywhere::People`) is no floor: its people's
//! numbers are written as rows of their own ("always-safe", their own row
//! read where Always through says "as their list"), never a blocked one:
//! blocked beats Always through (docs/attention.md, Q3). A table of version 1
//! (an older Sioul's, until this one writes its own) is still read in its own
//! order: "Let every call through" before a second call, then strangers and
//! hidden numbers by their frame's rows as everyone else.
//!
//! A refused call goes to your voicemail. Java writes **every incoming call it
//! screened**, declined or let ring (`rang`), in a file of its own
//! (`calls/held.jsonl`); Rust copies each into this phone's own **log**,
//! `calls/log/<device>.jsonl` (`carry_into`), which the sharing carries,
//! sealed, a line at a time, to your other devices (the part "Calls"). Every
//! device reads every phone's log (`read_logs`): the Porch lists the declined
//! calls calmly, at the next time those callers may reach you, never counted
//! (`lines`); a person's sheet shows their calls of the month (`history`).
//! **Seen** is each device's own log of lines (`calls/seen/<device>.jsonl`,
//! `mark_seen`), every device's read together (`read_seen`): seen on one,
//! gone from all. A call is kept `KEPT_DAYS`: each device takes its own lines
//! out after that (`trim_own`), and the sharing takes them out everywhere.
//!
//! **The phone's call history** (`HISTORY_FOLDER`), once you let Sioul read
//! it: Java reads Android's call log (Calls.history) and Rust keeps each call
//! in this phone's own history (`carry_history`), carried as the log is:
//! which way, answered or not, how long (`Logged`), from when Sioul may read
//! it. Every device reads every phone's (`read_histories`), each a `Call`: the
//! Porch lists the missed calls and those of yours that did not reach them
//! (`history_lines`); the phone that had a call writes the call-back tasks
//! (`callback`).
//!
//! **Expecting a call** (once "Let every call through", the same press) is
//! pressed on any device: each device's own table in do-not-disturb's switch
//! file (`state/do-not-disturb.toml`, shared) carries its last press,
//! `[device.<id>.calls]`; the latest press anywhere holds. While it lasts,
//! numbers nobody knows and hidden numbers ring; never the blocked, an
//! automated caller, a number that cannot be a caller's or one whose
//! verification failed. The phone's notification writes its press in a file
//! of its own (`calls/through-here.json`) that Java reads at once and Rust
//! carries into the switch (`merge_local`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::attention::{self, Attention, Level, Person};
use crate::everywhere::{Device, People, Switch};
use crate::i18n::Translator;
use crate::phones::{self, Region};
use crate::reach::{Channel, Clock, Who};
use crate::screening::{self, Spam};
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The calls' folder, in the state folder.
pub const FOLDER: &str = "calls";
/// The table Java decides from.
pub const TABLE: &str = "table.json";
/// The calls screened, declined or let ring, one JSON line each (Java's,
/// this phone's alone: Rust copies them into its log, `LOG`).
pub const HELD: &str = "held.jsonl";
/// The folder of the phones' logs of the calls they screened, one file per
/// phone (`<device>.jsonl`), written by that phone alone; shared.
pub const LOG: &str = "log";
/// The folder of the calls marked seen, one file per device, written by
/// that device alone; shared.
pub const SEEN_LOG: &str = "seen";
/// This phone's press of Expecting a call (once "Let every call through") on the notification (Java's).
pub const THROUGH_HERE: &str = "through-here.json";
/// When this phone last called an emergency number (Java's).
pub const EMERGENCY: &str = "emergency.json";
/// The numbers this phone called lately, by their key, with when (ms; Java's,
/// never shared): kept only while the screening counts them, and only for
/// the days they count (`prune_called`).
pub const CALLED: &str = "called.json";
/// The calls seen on the list, as this phone kept them before Seen was
/// shared: read once into its own seen log, then gone (`adopt_older_seen`).
pub const SEEN: &str = "seen.toml";
/// The table's shape: Java reads this one and version 1 (another one: every
/// call rings). Version 2 carries the screening apart (`screening`), Expecting
/// a call (`expecting`), and frames with the people you know only.
pub const VERSION: u32 = 2;
/// A second call within this many minutes rings (research 7.3).
pub const REPEAT_MINUTES: i64 = 15;
/// Every call rings this many hours after you call an emergency number (research 7.1).
pub const AFTER_EMERGENCY_HOURS: i64 = 24;
/// How many days the table's frames cover, from today's midnight: it is
/// written again long before, at each change and each step.
pub const TABLE_DAYS: i64 = 4;
/// A call refused stays on the list this long at most (days), seen or not.
pub const LISTED_DAYS: i64 = 14;
/// A call is kept this long (days), on every device: its phone takes it out
/// of its log after that, and the sharing takes it out everywhere.
pub const KEPT_DAYS: i64 = 31;
/// Another device's line kept this long past `KEPT_DAYS` (days) is taken out
/// by any device: its phone, gone for good, never will (`trim_others`).
pub const LATE_DAYS: i64 = 14;
/// A day, in milliseconds.
const DAY_MS: i64 = 86_400_000;
/// The key of the calls' own part in a device's table of the switch's file.
const DEVICE_PART: &str = "calls";
/// The French plan's overseas numbers, by the three digits after the 0 (as `phones` reads them).
const FRENCH_OVERSEAS: [(&str, &str); 14] = [
    ("262", "262"),
    ("263", "262"),
    ("269", "262"),
    ("639", "262"),
    ("692", "262"),
    ("693", "262"),
    ("590", "590"),
    ("690", "590"),
    ("691", "590"),
    ("594", "594"),
    ("694", "594"),
    ("596", "596"),
    ("696", "596"),
    ("697", "596"),
];

/// The calls' folder.
pub fn folder() -> PathBuf {
    crate::config::state_dir().join(FOLDER)
}

// ---------------------------------------------------------------- the table

/// What Java reads (Calls.Table). Times are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub v: u32,
    pub made: i64,
    /// How the country of numbers written without one writes them; none: as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<RegionRules>,
    /// The country codes whose numbers lose a trunk "0" written after them ("+33 06…").
    #[serde(default)]
    pub trunk_zero: Vec<String>,
    /// Each number known, by its key: "safe", "neutral", "restricted", "blocked".
    #[serde(default)]
    pub numbers: BTreeMap<String, String>,
    /// The prefixes on your lists (`tel:+3346571*`), for a number no card and no
    /// entry of its own names: the longest first, then blocked before
    /// restricted before neutral before safe (`porch::Senders::judge_number`).
    #[serde(default)]
    pub prefixes: Vec<Prefix>,
    /// Who a number in the phone's own contacts is, when this table does not know it (research CS6).
    pub phone_contacts: String,
    pub floors: Floors,
    /// "Let every call through", the latest press of your devices (version 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Through>,
    /// Expecting a call, the latest press of your devices (version 2): numbers
    /// nobody knows and hidden numbers ring while it lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expecting: Option<Through>,
    /// The call screening (version 2): what becomes of numbers nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screening: Option<screening::TablePart>,
    /// A person's own row (decision 16 of 18 October 2026), by each number it
    /// covers: its row in the frames ("own-0", "own-1"…), read before their
    /// list's. No name: rows by number. An older Java reads their list's row.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub own: BTreeMap<String, String>,
    /// Made from this phone's own line (`calls_line`, 18 November 2026):
    /// the frames name numbers nobody knows ("stranger") and hidden numbers
    /// ("hidden") as rows of their own, read in place of the screening's
    /// rule; none of the shared screening's "never beyond your contacts".
    /// Unsaid: a table made from the shared screening, as before.
    #[serde(default, skip_serializing_if = "is_false")]
    pub line: bool,
    /// From this phone's own line: a group's row by each number of its
    /// cards ("group-0"), read after a person's own row and before their
    /// list's. No name: rows by number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, String>,
    pub frames: Vec<Frame>,
    pub repeat_minutes: i64,
    pub emergency_hours: i64,
}

/// A country's way of writing numbers, as Java needs it (`phones::Region`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionRules {
    pub code: String,
    pub calling: String,
    pub trunk: String,
    pub international: String,
    pub digits: [usize; 2],
    #[serde(default)]
    pub french: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub overseas: BTreeMap<String, String>,
}

impl RegionRules {
    pub fn of(region: &Region) -> RegionRules {
        RegionRules {
            code: region.code.to_string(),
            calling: region.calling.to_string(),
            trunk: region.trunk.to_string(),
            international: region.international.to_string(),
            digits: [region.digits.0, region.digits.1],
            french: region.french,
            overseas: if region.french { FRENCH_OVERSEAS.iter().map(|(p, c)| (p.to_string(), c.to_string())).collect() } else { BTreeMap::new() },
        }
    }
}

/// A prefix on a list, and who a number starting with it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefix {
    /// A key's start: "+3346571".
    pub prefix: String,
    pub who: String,
}

/// The numbers that always ring.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Floors {
    /// Emergency numbers and the emergency services' callback numbers, every country's.
    pub emergency: Vec<String>,
    /// Numbers that ring whatever else says, the blocked's aside: none written
    /// since Always through has rows of its own; kept for the Java that reads it.
    pub people: Vec<String>,
}

/// A press of Expecting a call (once "Let every call through"): when (ms, the pressing device's
/// hybrid clock), on or off, until when (ms; 0: until turned off).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Through {
    #[serde(default)]
    pub pressed: i64,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub until: i64,
}

impl Through {
    /// Whether it lets every call through at `now` (ms).
    pub fn holds(&self, now: i64) -> bool {
        self.on && (self.until <= 0 || now < self.until)
    }
}

/// A stretch of time and, for each row of the Calls matrix, whether it rings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub from: i64,
    pub until: i64,
    /// "work", "admin", "leisure", "meals", "sleep", "pause", "free"; a layer
    /// above them, "slot", "dnd": for the list's words.
    pub column: String,
    /// Work or admin time then, whatever its layers (version 2): for the
    /// screening's hours.
    #[serde(default)]
    pub hours: bool,
    /// `ROWS` → rings.
    pub ring: BTreeMap<String, bool>,
}

/// The rows a frame says, as Java looks a caller up (version 2): the people
/// you know, your people among them ("people", a number of a card of
/// Contacts ▸ Your people: Java reads any row a frame names, so the same
/// Java decides them), and Always through read against each state
/// ("always-neutral": someone on the list whose own row is neutral;
/// "always-stranger": someone on the list in none of your address books,
/// known by the list). Numbers nobody knows and hidden numbers are the
/// screening's. A table of version 1 also said "stranger" and "hidden".
pub const ROWS: [&str; 9] = ["people", "safe", "neutral", "restricted", "always-people", "always-safe", "always-neutral", "always-restricted", "always-stranger"];

/// A frame's row: its person, on the Always through list or not.
fn person_of(row: &str) -> (Person, bool) {
    let (always, own) = match row.strip_prefix("always-") {
        Some(own) => (true, own),
        None => (false, row),
    };
    (Person::read(own).unwrap_or(Person::Stranger), always)
}

/// What holds on top of the clock's times, ahead (docs/attention.md, §1.6):
/// today's slots of time for you (`attention::Slots`), and do-not-disturb
/// from its switch or a focus session, from, and until when (none: until
/// turned off; the table is written again when it changes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layers {
    pub slots: Vec<(i64, i64)>,
    pub dnd: Option<(i64, Option<i64>)>,
    /// Reachable, from when, until when (Unix seconds; none: until turned
    /// off): the people you know ring then, whatever the time (part 3).
    pub reachable: Option<(i64, Option<i64>)>,
    /// Do-not-disturb's layer holds by a busy stretch alone (its box "While
    /// busy"): a phone's own line reads its busy column then (H2), the table
    /// of before its layer as ever.
    pub dnd_busy: bool,
}

/// The column a moment is said by: a layer that holds, else the time's (the
/// pause, sleep, Free time, the hours; work when work and admin are both
/// open, or no hours are set).
fn column_of(now: &attention::Now) -> &'static str {
    if now.reachable {
        "reachable"
    } else if now.dnd {
        "dnd"
    } else if now.slot {
        "slot"
    } else {
        now.times.first().map_or("", |c| c.id())
    }
}

/// The frames from `from` to `until`, each with whether each row rings then
/// (`ROWS`): the clock's own frames (`reach::Clock::frames`), cut where a
/// layer begins or ends; two in a row that say the same are one.
pub fn frames(attention: &Attention, clock: &Clock, layers: &Layers, from: &Zoned, until: &Zoned) -> Vec<Frame> {
    frames_with(attention, clock, layers, from, until, &[])
}

/// A row of the calls' table for the people's own rows: its name in the
/// frames ("own-0"), the own rows a number reads in their order
/// (`porch::Senders::person_rows` of that number: its cards' first, then the
/// number's), who its list makes that number, and whether its card is one
/// of your people's (`porch::Judged::circle`: "As their list" then reads the
/// row Your people). Numbers that read the same rows with the same list share one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnRow {
    pub row: String,
    pub ids: Vec<String>,
    pub who: Who,
    pub circle: bool,
}

/// The people's own rows for the calls' table (decision 16; review of part 6,
/// F2 to F4), number by number, as a text from that number reads them: each
/// number a person's row covers (a card's every one, a `tel:` row's), judged
/// alone (`judge_number`), the rows it reads (`person_rows`, those set), one
/// table row per distinct rows and list. A blocked number, or one nobody
/// knows, drops only itself. In the numbers' order: never a map's.
pub fn own_rows(attention: &Attention, senders: &crate::porch::Senders) -> (Vec<(String, String)>, Vec<OwnRow>) {
    let set: BTreeSet<&String> = attention.sources().keys().filter(|id| attention::is_person(id)).collect();
    let keys: BTreeSet<String> = set.iter().flat_map(|id| senders.numbers_of_person(id.strip_prefix(attention::PERSON_ROW).unwrap_or_default())).collect();
    let (mut numbers, mut rows): (Vec<(String, String)>, Vec<OwnRow>) = (Vec::new(), Vec::new());
    for key in keys {
        let judged = senders.judge_number(&key);
        let (who, circle) = (judged.who, judged.circle);
        if matches!(who, Who::Blocked | Who::Stranger) {
            continue;
        }
        let ids: Vec<String> = senders.person_rows(std::slice::from_ref(&key), &[]).into_iter().filter(|id| set.contains(id)).collect();
        if ids.is_empty() {
            continue;
        }
        let row = match rows.iter().find(|r| r.ids == ids && r.who == who && r.circle == circle) {
            Some(r) => r.row.clone(),
            None => {
                let row = format!("own-{}", rows.len());
                rows.push(OwnRow { row: row.clone(), ids, who, circle });
                row
            }
        };
        numbers.push((key, row));
    }
    (numbers, rows)
}

/// `frames`, with a row for each person's own row too (`own`): whether their
/// call rings then, their row read over their list's (`Attention::decide`).
pub fn frames_with(attention: &Attention, clock: &Clock, layers: &Layers, from: &Zoned, until: &Zoned, own: &[OwnRow]) -> Vec<Frame> {
    let mut out: Vec<Frame> = Vec::new();
    for f in clock.frames(from, until) {
        let mut cuts = vec![f.start, f.end];
        let edges = layers.slots.iter().flat_map(|&(a, b)| [a, b]).chain([layers.dnd, layers.reachable].into_iter().flatten().flat_map(|(a, b)| [Some(a), b]).flatten());
        cuts.extend(edges.filter(|t| *t > f.start && *t < f.end));
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let slot = layers.slots.iter().any(|&(a, b)| a <= start && start < b);
            let dnd = layers.dnd.is_some_and(|(a, b)| a <= start && b.is_none_or(|b| start < b));
            let mut now = attention::Now::of_moment(&f.moment).layers(slot, dnd);
            now.reachable = layers.reachable.is_some_and(|(a, b)| a <= start && b.is_none_or(|b| start < b));
            let hours = now.times.iter().any(|c| matches!(c, attention::Column::Work | attention::Column::Admin));
            let mut ring: BTreeMap<String, bool> = ROWS
                .iter()
                .map(|row| {
                    let (person, always) = person_of(row);
                    (row.to_string(), attention.person(Channel::Calls, person, always, &now) == Level::Now)
                })
                .collect();
            for o in own {
                let call = attention::Event::of(attention::Source::Call { who: Some(o.who), circle: o.circle, always: false, emergency: false, repeat: false }).from_sources(o.ids.clone());
                ring.insert(o.row.clone(), attention.decide(&call, &now).level == Level::Now);
            }
            let column = column_of(&now).to_string();
            let (from_ms, until_ms) = (start.saturating_mul(1000), end.saturating_mul(1000));
            match out.last_mut() {
                Some(last) if last.until == from_ms && last.column == column && last.hours == hours && last.ring == ring => last.until = until_ms,
                _ => out.push(Frame { from: from_ms, until: until_ms, column, hours, ring }),
            }
        }
    }
    out
}

/// The numbers of the people Always through, each as a row of its own read
/// against the row the number has (`judge`, `porch::Judged::row`:
/// "always-safe", "always-people"), whole numbers only; never a blocked
/// number: blocked beats Always through.
pub fn always_numbers(people: &People, region: Option<&Region>, judge: &dyn Fn(&str) -> Person) -> Vec<(String, String)> {
    people_keys(people, region).into_iter().filter_map(|key| match judge(&key) {
        Person::Blocked => None,
        person => Some((key, format!("always-{}", person.id()))),
    }).collect()
}

/// What a table is made of.
pub struct Made {
    /// When (ms).
    pub made: i64,
    pub region: Option<&'static Region>,
    /// Every number known, by key, and its row ("people", "safe"…, "blocked"; `porch::Senders::numbers`).
    pub numbers: Vec<(String, String)>,
    /// The lists' prefixes ("+3346571*") and who they make a number (`porch::Senders::prefixes`), in the order ties are decided.
    pub prefixes: Vec<(String, String)>,
    /// The Always through list's numbers, as rows of their own (`always_numbers`): after `numbers`, they win.
    pub always: Vec<(String, String)>,
    /// A person's own row by each of its numbers ("own-0"; `frames_with`); none on Always through, none blocked.
    pub own: Vec<(String, String)>,
    /// Expecting a call, the latest press of your devices.
    pub expecting: Option<Through>,
    /// The screening and the numbers it needs (`screening::TablePart::of`);
    /// none: a table of version 1, as an older Sioul wrote it (tests).
    pub screening: Option<screening::TablePart>,
    pub frames: Vec<Frame>,
}

/// The table, as Java reads it.
pub fn table(made: Made) -> Table {
    let mut numbers = BTreeMap::new();
    for (key, who) in made.numbers {
        if !key.is_empty() && !who.is_empty() && who != "stranger" {
            numbers.insert(key, who);
        }
    }
    // Always through: its people's numbers, as their rows; the blocked kept blocked.
    for (key, row) in made.always {
        if !key.is_empty() && numbers.get(&key).is_none_or(|who| who != "blocked") {
            numbers.insert(key, row);
        }
    }
    // The longest first; at one length, as given (blocked before restricted before neutral before safe).
    let mut prefixes: Vec<Prefix> = made.prefixes.iter().filter_map(|(p, who)| Some(Prefix { prefix: p.trim_end_matches('*').to_string(), who: who.clone() }).filter(|p| !p.prefix.is_empty() && !p.prefix.contains('*') && !p.who.is_empty() && p.who != "stranger")).collect();
    prefixes.sort_by_key(|p| std::cmp::Reverse(p.prefix.len()));
    let older = made.screening.is_none();
    // A person's own row, for a number their list knows, neither blocked nor Always through.
    let own: BTreeMap<String, String> = made.own.into_iter().filter(|(key, row)| !key.is_empty() && !row.is_empty() && numbers.get(key).is_some_and(|who| !who.starts_with("always-") && who != "blocked")).collect();
    Table {
        v: if older { 1 } else { VERSION },
        made: made.made,
        region: made.region.map(RegionRules::of),
        trunk_zero: trunk_zero(),
        numbers,
        prefixes,
        phone_contacts: "neutral".to_string(),
        floors: Floors { emergency: emergency_keys(made.region), people: Vec::new() },
        through: if older { made.expecting } else { None },
        expecting: if older { None } else { made.expecting },
        screening: made.screening,
        own,
        line: false,
        groups: BTreeMap::new(),
        frames: made.frames,
        repeat_minutes: REPEAT_MINUTES,
        emergency_hours: AFTER_EMERGENCY_HOURS,
    }
}

/// What a phone's table is made of (`build`), each read once by its caller.
pub struct Inputs<'a> {
    /// When (ms).
    pub made: i64,
    pub senders: &'a crate::porch::Senders,
    pub attention: &'a Attention,
    pub clock: &'a Clock,
    pub layers: &'a Layers,
    /// The Always through list.
    pub people: &'a People,
    /// Expecting a call, the latest press of your devices.
    pub expecting: Option<Through>,
    /// The shared call screening, `[screening]`.
    pub screening: screening::Screening,
    /// The numbers the screening knows by their kind.
    pub numbers: &'a screening::Numbers,
    /// From today's midnight to `TABLE_DAYS` later.
    pub from: &'a Zoned,
    pub until: &'a Zoned,
    /// The stretches you are busy in, from and to (Unix seconds:
    /// `busy::stretches`); asked only for a phone whose line says something.
    pub busy: &'a dyn Fn(i64, i64) -> Vec<(i64, i64)>,
    /// The switch's latest press: a busy stretch it holds off (As usual
    /// pressed after it began, `everywhere::pressed_off`) is no busy stretch
    /// for the line either, as for do-not-disturb (review of `phones`, H1).
    pub press: Option<&'a crate::everywhere::Press>,
    /// Being busy turns do-not-disturb on (the box "While busy" among what
    /// turns it on, the Busy rule's): a busy cell as usual then reads as
    /// do-not-disturb; off, as the moment.
    pub busy_is_dnd: bool,
    /// The night (the box "While you sleep") and a pause or Free time (the
    /// box "A pause or Free time") turn do-not-disturb on: on a phone's own
    /// line they then decide as on every phone (M4).
    pub sleep_is_dnd: bool,
    pub pauses_is_dnd: bool,
}

/// A phone's table (docs/android.md, "Calls, per phone"). Its line saying
/// nothing this Sioul reads (`calls_line::Said::says`), the table is made as
/// before any line existed: the shared screening and the matrix's Calls rows,
/// every byte the same. Its line saying something, the table is that line's
/// (`line_frames`): each row's cell for the moment (work hours, the rest of
/// the day, the night, while busy), Always through ringing at every moment;
/// in a pause and under do-not-disturb's layer (its switch, a focus session)
/// only Always through and a person's own row as it says; while Reachable,
/// every row of the people you know; As Android does, everything but the
/// blocked. Unchanged whatever the line says (`decide`): emergency numbers
/// ring, and every call for a day after you called one; the blocked never;
/// no table, or past its frames, the call rings.
pub fn build(inputs: &Inputs, line: Option<&crate::calls_line::Said>) -> Table {
    let i = inputs;
    let region = i.senders.region();
    let always = always_numbers(i.people, region, &|key| i.senders.judge_number(key).row());
    let (own_numbers, own) = own_rows(i.attention, i.senders);
    // Each number by its row: your people's "people" (safe to everything else of Sioul).
    let numbers: Vec<(String, String)> = i.senders.numbers().into_iter().map(|(key, judged)| (key, judged.row().id().to_string())).collect();
    let prefixes: Vec<(String, String)> = i.senders.prefixes().into_iter().map(|(prefix, who)| (prefix, who.id().to_string())).collect();
    let today = i.from.date();
    let Some(grid) = line.filter(|l| l.says()).map(crate::calls_line::Said::grid) else {
        // Nothing said on this phone's line: as before.
        return table(Made {
            made: i.made,
            region,
            numbers,
            prefixes,
            always,
            own: own_numbers,
            expecting: i.expecting,
            screening: Some(screening::TablePart::of(&i.screening, i.numbers, today)),
            frames: frames_with(i.attention, i.clock, i.layers, i.from, i.until, &own),
        });
    };
    let android = grid.screens_nothing();
    // The busy stretches as do-not-disturb reads them: none that a press holds off (H1).
    let busy: Vec<(i64, i64)> = if android { Vec::new() } else { (i.busy)(i.from.timestamp().as_second(), i.until.timestamp().as_second()).into_iter().filter(|(since, _)| !crate::everywhere::pressed_off(i.press, *since)).collect() };
    let (group_numbers, groups) = if android { (Vec::new(), Vec::new()) } else { group_rows(&grid, i.senders, &numbers) };
    // The screening's part, from the line: what it keeps out whatever else, each switch its one
    // setting (commercial callers, numbers that cannot be a caller's, a failed verification: M3), numbers called.
    let spam = |on: bool| if on { screening::Spam::Voicemail } else { screening::Spam::Unknown };
    let line_screening = screening::Screening {
        on: !android,
        hours: screening::Hours::Always,
        unknown: screening::Rule::Voicemail,
        hidden: screening::Rule::Voicemail,
        automated: spam(grid.switches.commercial),
        impossible: spam(grid.switches.impossible),
        unverified: spam(grid.switches.unverified),
        called: grid.switches.called,
    };
    let frames = line_frames(
        &LineMoments { attention: i.attention, clock: i.clock, layers: i.layers, busy: &busy, busy_is_dnd: i.busy_is_dnd, sleep_is_dnd: i.sleep_is_dnd, pauses_is_dnd: i.pauses_is_dnd, press: i.press, screening: &i.screening, own: &own, grid: &grid, groups: &groups },
        i.from,
        i.until,
    );
    let mut made = table(Made {
        made: i.made,
        region,
        numbers,
        prefixes,
        always,
        own: own_numbers,
        expecting: i.expecting,
        screening: Some(screening::TablePart::of(&line_screening, i.numbers, today)),
        frames,
    });
    made.line = true;
    made.repeat_minutes = if grid.switches.twice { REPEAT_MINUTES } else { 0 };
    // A group's row for a number of your contacts (neither on Safe or Restricted by hand, nor blocked, nor
    // Always through), read after a person's own row (M11).
    made.groups = group_numbers.into_iter().filter(|(key, _)| made.numbers.get(key).is_some_and(|who| who == "neutral")).collect();
    made
}

/// A row of the table for the groups given a row on a phone's line: its name
/// in the frames ("group-0") and the groups it stands for (their places in
/// `Grid::groups`): a number in several rings when one of them rings then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    pub row: String,
    pub groups: Vec<usize>,
}

/// Each number of your address books in a group given a row, with its table
/// row; numbers in the same groups share one. Blocked numbers and numbers
/// nobody knows aside. In the numbers' order. A card is in a group as the
/// lists read its groups, through their index (`Book::categories_of`, each
/// card's `porch::deciding_groups`): a card of a book whose groups are held
/// back is in none (`addressbooks::groups_held_back`, read by `Senders::load`).
/// Java is handed the numbers alone, each with its row.
pub fn group_rows(grid: &crate::calls_line::Grid, senders: &crate::porch::Senders, numbers: &[(String, String)]) -> (Vec<(String, String)>, Vec<GroupRow>) {
    let keys: Vec<String> = grid.groups.iter().map(|(name, _)| crate::porch::category_key(name)).collect();
    let (mut out, mut rows): (Vec<(String, String)>, Vec<GroupRow>) = (Vec::new(), Vec::new());
    if keys.is_empty() {
        return (out, rows);
    }
    for (key, who) in numbers {
        if who == "blocked" || who == "stranger" {
            continue;
        }
        let categories = senders.contacts.categories_of(senders.contacts.cards_of_number(key));
        let groups: Vec<usize> = keys.iter().enumerate().filter(|(_, k)| categories.contains(k)).map(|(n, _)| n).collect();
        if groups.is_empty() {
            continue;
        }
        let row = match rows.iter().find(|r| r.groups == groups) {
            Some(r) => r.row.clone(),
            None => {
                let row = format!("group-{}", rows.len());
                rows.push(GroupRow { row: row.clone(), groups });
                row
            }
        };
        out.push((key.clone(), row));
    }
    (out, rows)
}

/// What a phone's line's frames are made from (`line_frames`).
pub struct LineMoments<'a> {
    pub attention: &'a Attention,
    pub clock: &'a Clock,
    pub layers: &'a Layers,
    /// Busy stretches (Unix seconds).
    pub busy: &'a [(i64, i64)],
    /// Being busy turns do-not-disturb on (`Inputs::busy_is_dnd`).
    pub busy_is_dnd: bool,
    /// The night, a pause or Free time turn do-not-disturb on (`Inputs`).
    pub sleep_is_dnd: bool,
    pub pauses_is_dnd: bool,
    /// The switch's latest press: a night or a Free time it holds off is no do-not-disturb.
    pub press: Option<&'a crate::everywhere::Press>,
    /// The shared call screening: numbers nobody knows and hidden numbers where the line gives way (M4).
    pub screening: &'a screening::Screening,
    /// The people's own rows (`own_rows`), read as the matrix says them.
    pub own: &'a [OwnRow],
    pub grid: &'a crate::calls_line::Grid,
    pub groups: &'a [GroupRow],
}

/// The frames of a phone whose line says something: the clock's frames cut
/// where do-not-disturb's layer, Reachable or a busy stretch begins or ends.
/// A busy stretch is one do-not-disturb reads: none while Reachable lasts,
/// none a press held off (`build`, H1). In this order (the decision on the
/// review of `phones`): Reachable, every row of the people you know; a
/// pause, do-not-disturb's switch (or a focus session), "Nothing at all" in
/// Free time, the night and Free time where their boxes turn do-not-disturb
/// on: as every phone, from the matrix's cells and the shared screening,
/// the line left aside (M4); then, during a busy stretch, the
/// column "while busy": a cell Rings or Voicemail decides, even where being
/// busy turns do-not-disturb on (`busy_is_dnd`), and a cell as usual reads
/// as the moment's column, or as do-not-disturb where being busy turns it
/// on (H2, M1); else the moment's column (`When::of`: the night, work
/// hours, the rest of the day). Numbers nobody knows and hidden numbers by
/// their cells, never opened by Reachable. As Android does: every row rings.
/// Slots of time for you are no part of it.
pub fn line_frames(m: &LineMoments, from: &Zoned, until: &Zoned) -> Vec<Frame> {
    use crate::calls_line::{Cell, Row, When};
    let android = m.grid.screens_nothing();
    let mut out: Vec<Frame> = Vec::new();
    for f in m.clock.frames(from, until) {
        let mut cuts = vec![f.start, f.end];
        let edges = m.busy.iter().flat_map(|&(a, b)| [a, b]).chain([m.layers.dnd, m.layers.reachable].into_iter().flatten().flat_map(|(a, b)| [Some(a), b]).flatten());
        cuts.extend(edges.filter(|t| *t > f.start && *t < f.end));
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let holds = |layer: Option<(i64, Option<i64>)>| layer.is_some_and(|(a, b)| a <= start && b.is_none_or(|b| start < b));
            // Do-not-disturb's layer from its switch (or a focus session); held by a busy stretch alone, the busy column decides (H2).
            let dnd = holds(m.layers.dnd) && !m.layers.dnd_busy;
            let mut now = attention::Now::of_moment(&f.moment).layers(false, dnd);
            now.reachable = holds(m.layers.reachable);
            // While Reachable lasts no busy stretch holds, as for do-not-disturb (`everywhere::now`; H1).
            let busy = !now.reachable && m.busy.iter().any(|&(a, b)| a <= start && start < b);
            // As on every phone (M4): a pause, do-not-disturb's switch, "Nothing at all" in Free time, the night and
            // Free time where their boxes turn do-not-disturb on (none held off by a press, none while Reachable).
            let boxed = |on: bool| on && !now.reachable && !crate::everywhere::pressed_off(m.press, f.start);
            let held = dnd
                || now.is(attention::Column::Pause)
                || (now.nothing && now.is(attention::Column::Free))
                || (now.is(attention::Column::Sleep) && boxed(m.sleep_is_dnd))
                || (now.is(attention::Column::Free) && boxed(m.pauses_is_dnd));
            let when = When::of(&now);
            let hours = now.times.iter().any(|c| matches!(c, attention::Column::Work | attention::Column::Admin));
            // What every phone does now, and under do-not-disturb (a busy cell as usual where being busy turns it on).
            let every = |person: Person, dnd: bool| m.attention.person(Channel::Calls, person, false, &now.clone().layers(false, dnd || now.dnd)) == Level::Now;
            let every_unknown = |hidden: bool, dnd: bool| m.screening.rings(hidden, hours) && every(Person::Neutral, dnd);
            // A row's cell now: its moment's, or while busy its busy cell (H2); as usual while busy
            // reads as the moment, or as do-not-disturb where being busy turns it on; held: as every phone.
            let cell = |cells: Option<crate::calls_line::Cells>, held_as: bool, dnd_as: bool| -> bool {
                if android {
                    return true;
                }
                if held {
                    return held_as;
                }
                let Some(cells) = cells else { return false };
                match (busy, cells[When::Busy.index()]) {
                    (true, Cell::Rings) => true,
                    (true, Cell::Voicemail) => false,
                    (true, Cell::Usual) if m.busy_is_dnd => dnd_as,
                    _ => cells[when.index()] == Cell::Rings,
                }
            };
            let known = |cells: Option<crate::calls_line::Cells>, person: Person| {
                // The people you know: every one while Reachable (the rule every phone follows, before do-not-disturb).
                if now.reachable {
                    return true;
                }
                cell(cells, every(person, false), every(person, true))
            };
            let mut ring: BTreeMap<String, bool> = BTreeMap::new();
            for row in ROWS {
                let rings = match row {
                    // Your people: the matrix's row on every phone, a line or none (a line's value keeps no
                    // row of theirs: 0.0.12 rewrites it whole with the rows it knows, docs/attention.md
                    // §7); while busy as do-not-disturb where being busy turns it on, as a person's own row.
                    "people" => android || now.reachable || every(Person::People, busy && m.busy_is_dnd),
                    "safe" => known(m.grid.cells(&Row::Safe), Person::Safe),
                    "neutral" => known(m.grid.cells(&Row::Contacts), Person::Neutral),
                    "restricted" => known(m.grid.cells(&Row::Restricted), Person::Restricted),
                    // Always through: a row of its own that always rings.
                    _ => true,
                };
                ring.insert(row.to_string(), rings);
            }
            // Numbers nobody knows and hidden numbers: their cell, never opened by a state; held, as every phone.
            ring.insert("stranger".to_string(), cell(m.grid.cells(&Row::Unknown), every_unknown(false, false), every_unknown(false, true)));
            ring.insert("hidden".to_string(), cell(m.grid.cells(&Row::Hidden), every_unknown(true, false), every_unknown(true, true)));
            for g in m.groups {
                // A group's row stands for your contacts (M11): held, as every phone rings them.
                let rings = if now.reachable { true } else { g.groups.iter().any(|n| m.grid.groups.get(*n).is_some_and(|(_, cells)| cell(Some(*cells), every(Person::Neutral, false), every(Person::Neutral, true)))) };
                ring.insert(g.row.clone(), rings);
            }
            // A person's own row as the matrix says it, a busy stretch that turns do-not-disturb on read as do-not-disturb (H1).
            let mut own_now = now.clone();
            own_now.dnd = dnd || (busy && m.busy_is_dnd);
            for o in m.own {
                let call = attention::Event::of(attention::Source::Call { who: Some(o.who), circle: o.circle, always: false, emergency: false, repeat: false }).from_sources(o.ids.clone());
                ring.insert(o.row.clone(), android || m.attention.decide(&call, &own_now).level == Level::Now);
            }
            let column = if busy && !held && !android { "busy" } else { column_of(&now) }.to_string();
            let (from_ms, until_ms) = (start.saturating_mul(1000), end.saturating_mul(1000));
            match out.last_mut() {
                Some(last) if last.until == from_ms && last.column == column && last.hours == hours && last.ring == ring => last.until = until_ms,
                _ => out.push(Frame { from: from_ms, until: until_ms, column, hours, ring }),
            }
        }
    }
    out
}

/// The table as written, without its time: two tables that say the same are the same.
pub fn content(table: &Table) -> String {
    serde_json::to_string(&Table { made: 0, ..table.clone() }).unwrap_or_default()
}

/// The country codes whose numbers drop a trunk "0" (`phones`' table).
pub fn trunk_zero() -> Vec<String> {
    let mut codes: Vec<String> = phones::REGIONS.iter().filter(|r| r.trunk == "0").map(|r| r.calling.to_string()).collect();
    codes.sort();
    codes.dedup();
    codes
}

/// Emergency numbers, crisis lines and callback numbers of every country
/// Sioul knows (`data/crisis-lines.toml`), keyed as each country writes them,
/// and as the person's country would.
pub fn emergency_keys(region: Option<&Region>) -> Vec<String> {
    let lines = crate::pause::CrisisLines::built_in();
    let mut keys = BTreeSet::new();
    for country in &lines.country {
        let own = phones::region_named(&country.code);
        for line in &country.line {
            for key in [phones::key(&line.number, own.or(region)), phones::key(&line.number, region), line.number.chars().filter(char::is_ascii_digit).collect()] {
                if !key.is_empty() {
                    keys.insert(key);
                }
            }
        }
    }
    keys.into_iter().collect()
}

/// The numbers of the people on the do-not-disturb list, whole numbers only (`People::admits_number`).
pub fn people_keys(people: &People, region: Option<&Region>) -> Vec<String> {
    let keys: BTreeSet<String> = people.people.iter().flat_map(|p| p.phones.iter()).map(|n| phones::key(n, region)).filter(|k| phones::is_whole(k)).collect();
    keys.into_iter().collect()
}

/// Written beside, then put in place: Java never reads half a table.
pub fn write(path: &Path, table: &Table) -> Result<(), String> {
    let text = serde_json::to_string(table).map_err(|e| e.to_string())?;
    write_whole(path, &text)
}

fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let fresh = path.with_file_name(format!(".{name}.{}.new", std::process::id()));
    crate::files::write(&fresh, text).map_err(fail)?;
    crate::files::rename(&fresh, path).map_err(|e| {
        let _ = crate::files::remove_file(&fresh);
        fail(e)
    })
}

// ---------------------------------------------------------------- the decision, as Java makes it

/// A call as Java sees it (Calls.decide), what it knows beside the table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Incoming {
    /// The caller ID as the network gave it; "" for none.
    pub number: String,
    /// No number shown (restricted, unknown, payphone, or no digits).
    pub hidden: bool,
    /// Placed by the person, not received.
    pub outgoing: bool,
    /// Now (ms).
    pub now: i64,
    /// When the person last called an emergency number (ms), as this phone saw it; 0 never.
    pub emergency_at: i64,
    /// This phone's own press of Expecting a call (`through-here.json`).
    pub local: Option<Through>,
    /// The number's last call before this one (ms); 0 none.
    pub last_call: i64,
    /// The number is in the phone's own contacts (Android's), whatever Sioul's address books say.
    pub phone_contact: bool,
    /// Android's own list of emergency numbers has it (`TelephonyManager.isEmergencyNumber`).
    pub system_emergency: bool,
    /// The network's verification of the number (Android 11 and later):
    /// "passed", "failed"; "" not verified, or not said.
    pub verified: String,
    /// When the person last called this number from this phone (ms); 0 never.
    pub called: i64,
}

/// What Java answers, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub refuse: bool,
    /// "outgoing", "no-table", "emergency", "after-emergency", "people",
    /// "blocked", "repeat", "no-frame", "no-row", "matrix", "own" (their own
    /// row decided, decision 16), "group" (their group's row on this phone's
    /// own line); the screening's
    /// (version 2): "screening-off", "work-hours", "impossible", "unverified",
    /// "automated", "expecting", "screening"; version 1's "through".
    pub why: &'static str,
    /// The row decided by: "safe", "neutral", "restricted", "stranger", "hidden", "blocked"; "" before.
    pub who: String,
    pub column: String,
    /// Judged as your contacts are because you called this number lately
    /// (version 2); beyond their row, let ring only while you expect a call.
    pub called: bool,
}

impl Table {
    /// Who a prefix on your lists makes this number (the longest first).
    pub fn by_prefix(&self, key: &str) -> Option<&str> {
        self.prefixes.iter().find(|p| key.starts_with(&p.prefix)).map(|p| p.who.as_str())
    }

    /// The frame `now` (ms) falls in; none before the first or past the last.
    pub fn frame_at(&self, now: i64) -> Option<&Frame> {
        self.frames.iter().find(|f| f.from <= now && now < f.until)
    }
}

/// Java's decision (Calls.decide), step for step: the order's reference,
/// tested here. Outgoing: rings (to an emergency number, Java marks the
/// moment). Incoming, version 2: what always rings (an emergency number, a
/// day after you called one, an older table's do-not-disturb list); the
/// blocked; for a number nobody knows, what the screening keeps out whatever
/// else (a number never shown as a caller's, a failed verification, an
/// automated caller); a second call within 15 minutes; the people you know
/// (your lists, your address books, the phone's contacts, a number you called
/// lately, Always through), by the frame for now, a number called lately
/// beyond its row only while you expect a call; everyone else by the
/// screening: Expecting a call, then what the screening lets ring by itself
/// (off, resting in your work and admin hours, its rule), never where your
/// contacts' row declines (review of part 2, 19 October 2026: F3, F4, F7,
/// F8). Version 1: the blocked, "Let every call through", a second call, the
/// frame's row for everyone. Nothing to decide from: it rings.
pub fn decide(table: Option<&Table>, call: &Incoming) -> Decision {
    let ring = |why: &'static str| Decision { refuse: false, why, who: String::new(), column: String::new(), called: false };
    if call.outgoing {
        return ring("outgoing");
    }
    let Some(table) = table else { return ring("no-table") };
    let key = if call.hidden { String::new() } else { incoming_key(&call.number, table.region.as_ref(), &table.trunk_zero) };
    // 1. What always rings.
    if !call.hidden && (call.system_emergency || table.floors.emergency.contains(&key)) {
        return ring("emergency");
    }
    if call.emergency_at > 0 && call.now >= call.emergency_at && call.now - call.emergency_at < table.emergency_hours * 3_600_000 {
        return ring("after-emergency");
    }
    if !call.hidden && table.floors.people.contains(&key) {
        return ring("people");
    }
    // Who: the number's own, a prefix of your lists, a contact of the phone's
    // only; from version 2, a number you called lately; else a stranger.
    let screening = table.screening.as_ref();
    let listed = if call.hidden { None } else { table.numbers.get(&key).cloned().filter(|w| !w.is_empty()).or_else(|| table.by_prefix(&key).map(str::to_string)) };
    let lately = screening.is_some_and(|s| s.called_days > 0 && call.called > 0 && call.now >= call.called && call.now - call.called < s.called_days * DAY_MS);
    let (who, called) = match listed {
        _ if call.hidden => ("hidden".to_string(), false),
        Some(who) => (who, false),
        None if call.phone_contact => (table.phone_contacts.clone(), false),
        None if lately => (table.phone_contacts.clone(), true),
        None => ("stranger".to_string(), false),
    };
    // Proof first for your people too (review M4): a number the network says it could not verify is
    // no one of your people's, as forged mail is a stranger's: the circle's row read as a stranger's
    // (on Always through, against a stranger's row). Absence of a verdict changes nothing. Java's
    // `decideFor` alike.
    let failed = call.verified == "failed";
    let who = if failed && who == "people" {
        "stranger".to_string()
    } else if failed && who == "always-people" {
        "always-stranger".to_string()
    } else {
        who
    };
    let decided = |refuse: bool, why: &'static str, column: &str| Decision { refuse, why, who: who.clone(), column: column.to_string(), called };
    // 2. Blocked ("blocked entirely": every call let through but theirs).
    if who == "blocked" {
        return decided(true, "blocked", "");
    }
    // A second call: never while this phone's own line says it does not ring (`repeat_minutes` 0).
    let repeat = !call.hidden && table.repeat_minutes > 0 && call.last_call > 0 && call.now - call.last_call <= table.repeat_minutes * 60_000;
    let frame = table.frame_at(call.now);
    // A person's own row, by this number, before their list's (from version 2, decision 16).
    let own = if call.hidden || called { None } else { table.own.get(&key) };
    // A group's row on this phone's own line, after their own and before their list's, for your contacts
    // alone: someone you placed on Safe or Restricted by hand follows that circle's row (review of `phones`, M11).
    let group = if call.hidden || called || who != "neutral" { None } else { table.groups.get(&key) };
    let by_frame = |frame: Option<&Frame>| match frame {
        None => decided(false, "no-frame", ""),
        // Decided by their own row: "own", for the Porch's sentence (review of part 6, F7); by their group's: "group".
        Some(frame) => match own.and_then(|row| frame.ring.get(row).map(|r| (r, "own"))).or_else(|| group.and_then(|row| frame.ring.get(row).map(|r| (r, "group")))).or_else(|| frame.ring.get(&who).map(|r| (r, "matrix"))) {
            Some((rings, why)) => decided(!rings, why, &frame.column),
            None => decided(false, "no-row", &frame.column),
        },
    };
    let Some(screening) = screening else {
        // Version 1: Let every call through, the later press of this phone's and the table's; a second call; the frame's row.
        if later(call.local, table.through).is_some_and(|t| t.holds(call.now)) {
            return decided(false, "through", "");
        }
        if repeat {
            return decided(false, "repeat", "");
        }
        return by_frame(frame);
    };
    let column = frame.map_or("", |f| f.column.as_str());
    // 3. What the screening keeps out of a number nobody knows (no list, no
    // address book, not called lately) whatever else, while it screens and the
    // table is current: a number never shown as a caller's (089), a failed
    // verification, an automated caller, each while it goes to voicemail. No
    // second call, no hours and no rule let them ring; Expecting a call neither.
    if screening.on && frame.is_some() && who == "stranger" {
        if let Some(why) = spam(screening, &key, &call.verified) {
            return decided(true, why, column);
        }
    }
    // 4. A second call within 15 minutes rings, the blocked's and that aside; and a
    // number called lately whose verification failed, a borrowed caller ID of
    // it calling twice (the re-check of part 2, R1).
    let borrowed = called && screening.on && screening.unverified == Spam::Voicemail && call.verified == "failed";
    if repeat && !borrowed {
        return decided(false, "repeat", "");
    }
    // Expecting a call: the later press of this phone's and the table's (all devices').
    let expecting = later(call.local, table.expecting).is_some_and(|t| t.holds(call.now));
    // 5. The people you know: the matrix, the time and its layers. A number
    // you called lately counts as your contacts do: declined by their row, only
    // Expecting a call lets it ring, never when the network could not verify it
    // (a borrowed caller ID of a number you called).
    if who != "stranger" && who != "hidden" {
        let known = by_frame(frame);
        if !(called && known.refuse && expecting) {
            return known;
        }
        if screening.on && screening.unverified == Spam::Voicemail && call.verified == "failed" {
            return decided(true, "unverified", column);
        }
        return decided(false, "expecting", column);
    }
    // 6. Everyone else, by the screening, which no state of yours switches
    // off; past the frames, it rings. Expecting a call opens to them.
    let Some(frame) = frame else { return decided(false, "no-frame", "") };
    if expecting {
        return decided(false, "expecting", &frame.column);
    }
    // This phone's own line: numbers nobody knows and hidden numbers by their rows, as the person set them.
    if table.line {
        return match frame.ring.get(if call.hidden { "hidden" } else { "stranger" }) {
            Some(rings) => decided(!rings, "matrix", &frame.column),
            None => decided(false, "no-row", &frame.column),
        };
    }
    // What the screening lets ring by itself: off, resting in your work and admin hours, its rule.
    let opened = if !screening.on {
        Some("screening-off")
    } else if screening.hours == screening::Hours::OutsideWork && frame.hours {
        Some("work-hours")
    } else {
        screening.screening().rings(call.hidden, frame.hours).then_some("screening")
    };
    match opened {
        None => decided(true, "screening", &frame.column),
        // Never beyond your contacts: where their row declines (do-not-disturb, the night, a pause), so does it.
        Some(_) if frame.ring.get(&table.phone_contacts) == Some(&false) => decided(true, "matrix", &frame.column),
        Some(why) => decided(false, why, &frame.column),
    }
}

/// What the screening keeps out of a number nobody knows whatever else
/// (`decide`, its step 3): a number never shown as a caller's, a failed
/// verification, an automated caller, each while set to voicemail.
fn spam(screening: &screening::TablePart, key: &str, verified: &str) -> Option<&'static str> {
    let national = screening::national(key);
    let among = |prefixes: &[String]| national.as_deref().is_some_and(|n| screening::starts_with_any(n, prefixes));
    if screening.impossible == Spam::Voicemail && among(&screening.impossible_prefixes) {
        Some("impossible")
    } else if screening.unverified == Spam::Voicemail && verified == "failed" {
        Some("unverified")
    } else if screening.automated == Spam::Voicemail && among(&screening.automated_prefixes) {
        Some("automated")
    } else {
        None
    }
}

/// Java's numbers called lately (`CALLED`) pruned to the days that count
/// (`days`, the table's `called_days`): never more than
/// `screening::CALLED_DAYS`, and none while the screening counts none, the
/// file then gone; gone too when nothing is left or it does not read (review
/// of part 2, 19 October 2026, F5). Java prunes it at each call; this, at each
/// table made, so that nothing stays its days out while no call comes.
pub fn prune_called(path: &Path, now_ms: i64, days: i64) -> std::io::Result<()> {
    let gone = || match crate::files::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    };
    let text = if days.clamp(0, screening::CALLED_DAYS) == 0 {
        None
    } else {
        match crate::files::read_to_string(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        }
    };
    match called_pruned(text.as_deref(), now_ms, days) {
        Pruned::Same => Ok(()),
        Pruned::Gone => gone(),
        Pruned::Write(kept) => {
            let fresh = path.with_extension(format!("json.{}", std::process::id()));
            crate::files::write(&fresh, kept)?;
            crate::files::rename(&fresh, path)
        }
    }
}

/// What becomes of Java's numbers called lately (`prune_called`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pruned {
    /// Nothing to change (none there, or all still counted).
    Same,
    /// The file goes: nothing counts, or it does not read.
    Gone,
    /// Written again with what still counts.
    Write(String),
}

/// `prune_called`'s decision on the file's text (none: no file, or the
/// screening counting no days, which removes it), wherever the file lies
/// (a computer's state folder, Java's own sealed files on a phone).
pub fn called_pruned(text: Option<&str>, now_ms: i64, days: i64) -> Pruned {
    let days = days.clamp(0, screening::CALLED_DAYS);
    if days == 0 {
        return Pruned::Gone;
    }
    let Some(text) = text else { return Pruned::Same };
    let Ok(serde_json::Value::Object(called)) = serde_json::from_str::<serde_json::Value>(text) else { return Pruned::Gone };
    let all = called.len();
    let kept: serde_json::Map<String, serde_json::Value> = called.into_iter().filter(|(_, at)| at.as_i64().is_some_and(|at| at <= now_ms && now_ms - at < days * DAY_MS)).collect();
    if kept.is_empty() {
        return Pruned::Gone;
    }
    if kept.len() == all {
        return Pruned::Same;
    }
    Pruned::Write(serde_json::Value::Object(kept).to_string())
}

/// The later of this phone's own press and your devices' latest (by when each was pressed).
fn later(local: Option<Through>, shared: Option<Through>) -> Option<Through> {
    match (local, shared) {
        (Some(local), Some(shared)) => Some(if local.pressed > shared.pressed { local } else { shared }),
        (local, shared) => local.or(shared),
    }
}

// ---------------------------------------------------------------- numbers as Java keys them

/// A caller ID as Java keys it (Calls.key, the same steps): `phones::key`
/// for what a caller ID holds (no extension, no "(0)"). The tests check that
/// the two agree.
pub fn incoming_key(raw: &str, region: Option<&RegionRules>, trunk_zero: &[String]) -> String {
    let mut value = raw.trim_matches(|c: char| c.is_whitespace() || spacing(c));
    if value.len() >= 4 && value.is_char_boundary(4) && value[..4].eq_ignore_ascii_case("tel:") {
        value = value[4..].trim();
    }
    let as_written = || value.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let mut digits = String::new();
    for (i, c) in value.chars().enumerate() {
        match c {
            '+' if i == 0 => digits.push('+'),
            '0'..='9' => digits.push(c),
            '(' | ')' => {}
            c if spacing(c) => {}
            _ => return as_written(),
        }
    }
    if digits.is_empty() || digits == "+" {
        return as_written();
    }
    let drop_trunk = |digits: &str| -> String {
        for length in 1..=3usize.min(digits.len().saturating_sub(1)) {
            let (calling, rest) = digits.split_at(length);
            if rest.starts_with('0') && trunk_zero.iter().any(|t| t == calling) {
                return format!("{calling}{}", &rest[1..]);
            }
        }
        digits.to_string()
    };
    if let Some(international) = digits.strip_prefix('+') {
        return format!("+{}", drop_trunk(international));
    }
    let Some(region) = region else { return digits };
    for prefix in [region.international.as_str(), "00"] {
        if prefix.is_empty() {
            continue;
        }
        if let Some(rest) = digits.strip_prefix(prefix).filter(|rest| rest.len() >= 6 && !rest.starts_with('0')) {
            return format!("+{}", drop_trunk(rest));
        }
    }
    let length = digits.len();
    if length < region.digits[0] || length > region.digits[1] {
        return digits;
    }
    match region.trunk.as_str() {
        "" => format!("+{}{digits}", region.calling),
        "1" => match length {
            10 if !digits.starts_with(['0', '1']) => format!("+1{digits}"),
            11 if digits.starts_with('1') => format!("+{digits}"),
            _ => digits,
        },
        trunk => match digits.strip_prefix(trunk) {
            Some(national) if !national.is_empty() && !national.starts_with('0') => {
                let calling = if region.french { national.get(..3).and_then(|p| region.overseas.get(p)).cloned().unwrap_or_else(|| region.calling.clone()) } else { region.calling.clone() };
                format!("+{calling}{national}")
            }
            _ => digits,
        },
    }
}

/// The characters that only space a number out (as `phones` reads them).
fn spacing(c: char) -> bool {
    matches!(c, ' ' | '\t' | '.' | '-' | '/' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}' | '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}')
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// A key as shown: "01 99 00 12 34" for a number of your own country's
/// ten-digit plan, else its international form.
pub fn shown_number(key: &str, region: Option<&Region>) -> String {
    let Some(region) = region else { return key.to_string() };
    if region.french {
        // France and its overseas departments share one ten-digit plan.
        for calling in ["33", "262", "590", "594", "596"] {
            if let Some(national) = key.strip_prefix('+').and_then(|k| k.strip_prefix(calling))
                && national.len() == 9
                && national.chars().all(|c| c.is_ascii_digit())
                && (calling == "33" || FRENCH_OVERSEAS.iter().any(|(p, c)| *c == calling && national.starts_with(p)))
            {
                let digits = format!("0{national}");
                return digits.as_bytes().chunks(2).map(|pair| String::from_utf8_lossy(pair).to_string()).collect::<Vec<_>>().join(" ");
            }
        }
        return key.to_string();
    }
    match key.strip_prefix('+').and_then(|k| k.strip_prefix(region.calling)) {
        Some(national) if !region.trunk.is_empty() && region.trunk != "1" && national.chars().all(|c| c.is_ascii_digit()) => format!("{}{national}", region.trunk),
        _ => key.to_string(),
    }
}

// ---------------------------------------------------------------- Expecting a call

/// The calls' part of one device's table in the switch's file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevicePart {
    /// This device's last press (ms, hybrid clock); 0 never.
    #[serde(default)]
    pub pressed: i64,
    #[serde(default)]
    pub on: bool,
    /// Its end (ms); 0 until turned off.
    #[serde(default)]
    pub until: i64,
    /// The last press of the phone's notification carried here (ms, Java's stamp).
    #[serde(default)]
    pub local: i64,
    /// This device screens calls (a phone holding the role).
    #[serde(default)]
    pub screens: bool,
}

/// A device's calls part; nothing there: none pressed.
pub fn part_of(device: &Device) -> DevicePart {
    device.other.get(DEVICE_PART).and_then(|v| v.clone().try_into().ok()).unwrap_or_default()
}

/// A device's calls part written; a part with nothing to say is taken out.
pub fn set_part(device: &mut Device, part: DevicePart) {
    if part == DevicePart::default() {
        device.other.remove(DEVICE_PART);
        return;
    }
    if let Ok(value) = toml::Value::try_from(part) {
        device.other.insert(DEVICE_PART.to_string(), value);
    }
}

/// Expecting a call as your devices say it: the latest press of any
/// (an "on" wins a tie); none when none pressed.
pub fn through_of(switch: &Switch) -> Option<Through> {
    switch
        .device
        .iter()
        .map(|(id, d)| (id, part_of(d)))
        .filter(|(_, p)| p.pressed > 0)
        .max_by_key(|(id, p)| (p.pressed, p.on, (*id).clone()))
        .map(|(_, p)| Through { pressed: p.pressed, on: p.on, until: if p.on { p.until } else { 0 } })
}

/// Expecting a call as the phone's table reads it: as said (`through_of`), or
/// while everything is let through (`open`: since when, until when, Unix
/// seconds; no end, until stopped), whichever lasts longer. "Let everything
/// through" lets numbers nobody knows and hidden numbers ring too, never a
/// blocked one, an automated caller, nor a number that cannot be a caller's.
/// Stamped after what was said, so that a press the table knows never hides it.
pub fn expecting_with(said: Option<Through>, open: Option<(i64, Option<i64>)>, now: i64) -> Option<Through> {
    let Some((since, until)) = open else { return said };
    let open = Through { pressed: since.saturating_mul(1000), on: true, until: until.map_or(0, |u| u.saturating_mul(1000)) };
    if !open.holds(now) {
        return said;
    }
    let ends = |t: &Through| if t.until <= 0 { i64::MAX } else { t.until };
    let longest = match said.filter(|s| s.holds(now) && ends(s) > ends(&open)) {
        Some(said) => said,
        None => open,
    };
    Some(Through { pressed: longest.pressed.max(said.map_or(0, |s| s.pressed.saturating_add(1))), ..longest })
}

/// Whether some device screens calls: the switch's tables say.
pub fn screens_anywhere(switch: &Switch) -> bool {
    switch.device.values().any(|d| part_of(d).screens)
}

/// A press here (ms): stamped after every press known, so that the latest
/// wins everywhere whatever the clocks. Returns its stamp.
pub fn press(switch: &mut Switch, here: &str, on: bool, until: i64, now: i64) -> i64 {
    let latest = switch.device.values().map(|d| part_of(d).pressed).max().unwrap_or(0);
    let stamp = now.max(latest + 1);
    let own = switch.device.entry(here.to_string()).or_default();
    let mut part = part_of(own);
    part.pressed = stamp;
    part.on = on;
    part.until = if on { until.max(0) } else { 0 };
    set_part(own, part);
    stamp
}

/// The phone's own press, from its notification (`through-here.json`),
/// carried into its table once: with Java's stamp, which came after every
/// press the phone knew then. Whether anything changed.
pub fn merge_local(switch: &mut Switch, here: &str, local: &Through) -> bool {
    let own = switch.device.entry(here.to_string()).or_default();
    let mut part = part_of(own);
    if local.pressed <= part.local {
        return false;
    }
    part.local = local.pressed;
    if local.pressed > part.pressed {
        part.pressed = local.pressed;
        part.on = local.on;
        part.until = if local.on { local.until.max(0) } else { 0 };
    }
    set_part(own, part);
    true
}

/// This device screens calls, or no longer: written when it changed.
pub fn set_screens(switch: &mut Switch, here: &str, screens: bool) -> bool {
    let own = switch.device.entry(here.to_string()).or_default();
    let mut part = part_of(own);
    if part.screens == screens {
        return false;
    }
    part.screens = screens;
    set_part(own, part);
    true
}

/// A small JSON file of Java's; none when it is not there or does not read.
pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&crate::files::read_to_string(path).ok()?).ok()
}

// ---------------------------------------------------------------- the calls screened

/// A call screened, as Java wrote it (Calls.held) and as a phone's log keeps
/// it: declined (held, sent to voicemail) or let ring (`rang`). The log's line
/// leaves out what stays on the phone (the number as the network gave it, its
/// presentation) and every empty field (`logged`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// When (ms).
    pub at: i64,
    /// The number as Sioul keys it (`phones::key`); "" for a hidden number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// As the network gave it; "" hidden. In Java's file only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Android's presentation of the number. In Java's file only.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub presentation: i32,
    /// The row it was judged by: "safe", "neutral", "restricted", "stranger",
    /// "hidden", "blocked", or "always-" and its own ("always-neutral"); ""
    /// when it rang before anyone was judged (an emergency number).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// The phone's contacts' name for it, when Sioul's address books did not know it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The time of day: a column of the matrix ("work", "sleep"…) or a layer
    /// ("slot", "dnd"); "" when no frame held (no table).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub column: String,
    /// Why it rang or not, as Java decided (`Decision::why`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// Let ring; false, declined and sent to voicemail (a line of Java's from
    /// before calls that rang were logged too was declined).
    #[serde(default)]
    pub rang: bool,
    /// The network's verification of the number: "passed", "failed"; "" not said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub verified: String,
    /// Judged as your contacts are because you had called this number in
    /// the last `screening::CALLED_DAYS` days.
    #[serde(default, skip_serializing_if = "is_false")]
    pub called: bool,
    /// The phone that screened it: its name in the sharing, its log's file's
    /// name; "" as read from Java's file. Never written in a line.
    #[serde(skip)]
    pub device: String,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

impl Held {
    /// Its name on the list: when, and who.
    pub fn id(&self) -> String {
        format!("{}-{}", self.at, if self.hidden { "hidden" } else { self.key.as_str() })
    }

    /// The line a phone's log keeps of it: without the number as the network
    /// gave it, nor its presentation; keyed as `region` writes numbers when
    /// Java could not key it (it had no table then).
    pub fn logged(&self, region: Option<&Region>) -> Held {
        let key = if self.hidden || !self.key.is_empty() { self.key.clone() } else { phones::key(&self.number, region) };
        Held { key, number: String::new(), presentation: 0, device: String::new(), ..self.clone() }
    }
}

/// The calls of one file, oldest first; a line that does not read (half written) is passed over.
pub fn read_held(path: &Path) -> Vec<Held> {
    held_in(&log_text(path).unwrap_or_default())
}

/// The calls screened of a log's text (`read_held`).
fn held_in(text: &str) -> Vec<Held> {
    held_of(&text.lines().map(str::to_string).collect::<Vec<_>>())
}

/// The calls screened of Java's lines (`read_held`), wherever they were read.
pub fn held_of(lines: &[String]) -> Vec<Held> {
    let mut held: Vec<Held> = lines.iter().filter(|l| !l.trim().is_empty()).filter_map(|l| serde_json::from_str::<Held>(l).ok()).filter(|h| h.at > 0).collect();
    held.sort_by_key(|h| h.at);
    held
}

/// Every line of a file of JSON lines that reads; a line cut by a crash, or
/// written by a later Sioul in a shape this one does not know, is passed over.
pub(crate) fn read_lines<T: serde::de::DeserializeOwned>(path: &Path) -> Vec<T> {
    lines_in(&log_text(path).unwrap_or_default())
}

/// Every line of a log's text that reads (`read_lines`).
pub(crate) fn lines_in<T: serde::de::DeserializeOwned>(text: &str) -> Vec<T> {
    text.lines().filter(|l| !l.trim().is_empty()).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// A log's text, for who shows its lines or compares what comes with them;
/// "" when there is no log yet. A sealed log with a line that does not open
/// gives none of its text to the calls that read a file (the sharing's: a
/// line not there would be one taken out): here the lines that do open are
/// given, as they are shown, and what is compared with them is at worst
/// written once more. A log that does not read at all is an error, never an
/// empty one: taken for empty, everything still known elsewhere would be
/// written into it again, at each look.
pub(crate) fn log_text(path: &Path) -> Result<String, String> {
    match crate::files::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => match log_read(path) {
            Ok(Some(read)) => Ok(read.text),
            _ => Err(format!("{}: {e}", path.display())),
        },
    }
}

/// A log as it reads: its lines that open, and why it lost others, if it did.
pub(crate) struct LogRead {
    pub text: String,
    pub damaged: Option<String>,
}

/// A log read, and whether it lost lines, for who must not take what is left
/// for the whole (the rules' acts, the mending). Lost: a line that does not
/// open or is missing, or is no text; in a store, also the last lines of a log
/// sealed whole (as before 29 December 2026) whose current copy does not
/// open, an earlier version of it being all that does. Not lost, in clear: a
/// last line without its line end that is no text, an append cut short, which
/// the next append cuts back; in a store such a log takes no more lines until
/// it is mended. None: no such log. An error: nothing of it opens
/// (`InvalidData`), or a passing reason.
pub(crate) fn log_read(path: &Path) -> std::io::Result<Option<LogRead>> {
    let bytes = match crate::files::read_current(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            return Ok(crate::files::read_lines(path)?.map(|read| LogRead { text: read.lines.iter().map(|line| format!("{line}\n")).collect(), damaged: Some(e.to_string()) }));
        }
        Err(e) => return Err(e),
    };
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return Ok(Some(LogRead { text, damaged: None })),
        Err(e) => e.into_bytes(),
    };
    let (mut text, mut lost) = (String::new(), 0);
    for piece in bytes.split_inclusive(|&b| b == b'\n') {
        match std::str::from_utf8(piece) {
            Ok(line) => text.push_str(line),
            Err(_) if !piece.ends_with(b"\n") && !crate::files::is_sealed(path) => {}
            Err(_) => lost += 1,
        }
    }
    Ok(Some(LogRead { text, damaged: (lost > 0).then(|| format!("{lost} of its lines are not text")) }))
}

/// A log of lines (one of the five the sharing carries line by line) that
/// lost lines (`log_read`), written again from those that open; empty when
/// none does. The damaged file is copied aside first (`files::copy_aside`);
/// where that fails, nothing is written. What is lost comes back from the
/// other devices' records, once the sharing is told to join it again
/// (`share::mend_logs`, the one caller). How many lines it kept; none when it
/// is whole, or is not there: nothing is written then, nor when it could not
/// be read for a passing reason (a lock, a disk that does not answer), an error.
pub fn mend_log(path: &Path) -> Result<Option<usize>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    crate::filelock::with_lock(path, || {
        let kept = match log_read(path) {
            Ok(Some(LogRead { text, damaged: Some(_) })) => text,
            Ok(_) => return Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => String::new(),
            Err(e) => return Err(fail(e)),
        };
        crate::files::copy_aside(path).map_err(fail)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let fresh = path.with_file_name(format!(".{name}.{}.new", std::process::id()));
        crate::files::write_whole(path, &fresh, &kept).map_err(fail)?;
        Ok(Some(kept.lines().count()))
    })
}

/// Whether a log is there and is damaged: some of its lines lost (`log_read`),
/// or all of it. One that cannot be read for a passing reason is not.
pub fn log_damaged(path: &Path) -> bool {
    match log_read(path) {
        Ok(read) => read.is_some_and(|read| read.damaged.is_some()),
        Err(e) => e.kind() == std::io::ErrorKind::InvalidData,
    }
}

/// Whether a damaged log still reads, as an earlier version of itself without
/// its last lines (`log_read`): the store's check puts that version in its
/// place, after which nothing says that lines are lost.
pub fn log_behind(path: &Path) -> bool {
    crate::files::read_to_string(path).is_ok() && log_damaged(path)
}

/// The folders of this profile's logs that travel a line at a time: those
/// the sharing adds lines to (`share::Store::appended`), which `mend_log`
/// mends; a folder's own folders belong to it (the calls' history).
pub fn log_folders() -> Vec<PathBuf> {
    let (calls, messages) = (folder(), crate::phonemsgs::folder());
    vec![
        calls.join(LOG),
        calls.join(SEEN_LOG),
        messages.join(crate::phonemsgs::LOG),
        messages.join(crate::phonemsgs::SEEN_LOG),
        crate::notices::folder(),
        crate::wiring::acts::folder(),
        crate::texts::folder().join(crate::texts::LOG),
    ]
}

/// A folder of logs, and the folders in it.
fn with_its_folders(folder: &Path) -> Vec<PathBuf> {
    let below = crate::files::read_dir(folder).into_iter().flatten().filter_map(Result::ok).filter(|e| e.file_type().is_ok_and(|t| t.present_dir())).map(|e| e.path());
    std::iter::once(folder.to_path_buf()).chain(below).collect()
}

/// Every device's log in a folder of `log_folders`, and in the folders in it.
pub fn logs_in(folder: &Path) -> Vec<PathBuf> {
    with_its_folders(folder).iter().flat_map(|folder| device_files(folder)).map(|(_, path)| path).collect()
}

/// Whether a log of `folders` lost lines (`log_damaged`): what the check would mend.
pub fn any_log_damaged(folders: &[PathBuf]) -> bool {
    folders.iter().flat_map(|folder| logs_in(folder)).any(|path| log_damaged(&path))
}

/// When Sioul put aside this copy of a damaged log (milliseconds), by its
/// name alone: `.<device>.jsonl.<milliseconds>.damaged` (`files::copy_aside`),
/// or `.new` where the copying was cut short. None: not such a copy.
fn set_aside_at(name: &str) -> Option<i64> {
    let (rest, last) = name.strip_prefix('.')?.rsplit_once('.')?;
    let (log, at) = rest.rsplit_once('.')?;
    // Milliseconds have 13 digits; what stands there in another name (a process's number) has fewer.
    let ours = matches!(last, "damaged" | "new") && log.len() > ".jsonl".len() && log.ends_with(".jsonl") && at.len() == 13 && at.bytes().all(|b| b.is_ascii_digit());
    ours.then(|| at.parse().ok()).flatten()
}

/// The damaged copies the mending put beside the logs of `folders` in clear
/// gone for good `sealed::ASIDE_DAYS` after they were put there: of a profile
/// sealed since too, no earlier version kept. Nothing else is touched. Returns
/// how many went.
pub fn sweep_damaged(folders: &[PathBuf], now_ms: i64) -> usize {
    let old = |path: &Path| path.file_name().and_then(|n| n.to_str()).and_then(set_aside_at).is_some_and(|at| now_ms - at > crate::sealed::ASIDE_DAYS * DAY_MS);
    let found = folders.iter().flat_map(|folder| with_its_folders(folder)).filter_map(|folder| crate::files::read_dir(folder).ok()).flatten().filter_map(Result::ok);
    let copies: Vec<PathBuf> = found.filter(|entry| entry.file_type().is_ok_and(|t| t.present_file())).map(|entry| entry.path()).filter(|path| old(path)).collect();
    copies.iter().filter(|path| crate::files::purge(path).is_ok()).count()
}

/// Every damaged copy the check and the mending put aside on this device,
/// sealed (`Store::sweep_aside`) or in clear (`sweep_damaged`), gone once its
/// days are past. Run once a day by the window, and by `sioul store check
/// --repair`. Returns how many went.
pub fn forget_put_aside(now_ms: i64) -> usize {
    crate::sealed::opened().map_or(0, |store| store.sweep_aside(now_ms)) + sweep_damaged(&log_folders(), now_ms)
}

/// A device's own file in one of the calls' shared folders (`LOG`,
/// `SEEN_LOG`) under `root`, the calls' folder: `<folder>/<device>.jsonl`,
/// its name in the sharing (a UUID made once).
pub fn own_file(root: &Path, folder: &str, device: &str) -> PathBuf {
    root.join(folder).join(format!("{}.jsonl", file_safe(device)))
}

/// A device's name as a file's: letters, digits, `-` and `_`.
pub(crate) fn file_safe(device: &str) -> String {
    let safe: String = device.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if safe.is_empty() { "this-device".to_string() } else { safe }
}

/// Every device's file of a shared folder (`*.jsonl`), each with its device's name, by name.
pub(crate) fn device_files(folder: &Path) -> Vec<(String, PathBuf)> {
    // A file by its listing's entry (a link alone asked of the disk): each view of calls and
    // texts asked every entry apart (perf, 16 December 2026).
    let mut files: Vec<(String, PathBuf)> = crate::files::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| if t.is_symlink() { e.path().present_file() } else { t.present_file() }))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().to_string(), p)))
        .collect();
    files.sort();
    files
}

/// Every phone's log under `root` (the calls' folder), each call with its
/// phone (`device`), oldest first: never a blocked caller's (their calls never
/// leave their phone), never one kept past `KEPT_DAYS` before `now_ms` (a
/// phone that stopped sharing never takes its own out).
pub fn read_logs(root: &Path, now_ms: i64) -> Vec<Held> {
    let mut calls: Vec<Held> = device_files(&root.join(LOG))
        .into_iter()
        .flat_map(|(device, path)| read_held(&path).into_iter().map(move |h| Held { device: device.clone(), ..h }))
        .filter(|h| h.who != "blocked" && now_ms - h.at <= KEPT_DAYS * DAY_MS)
        .collect();
    calls.sort_by(|a, b| (a.at, &a.device).cmp(&(b.at, &b.device)));
    calls
}

/// Java's new calls copied into this phone's own log (`own`), under its lock,
/// read again there: those whose line is not in it yet (by its id), never a
/// blocked caller's, nor one past `KEPT_DAYS` (taken out already, it would
/// come back). Two processes copying at once never write a line twice.
/// Returns how many lines were written.
pub fn carry_into(own: &Path, java: &[Held], region: Option<&Region>, now_ms: i64) -> Result<usize, String> {
    let fresh: Vec<Held> = java.iter().filter(|h| h.at > 0 && h.who != "blocked" && now_ms - h.at <= KEPT_DAYS * DAY_MS).map(|h| h.logged(region)).collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    crate::filelock::with_lock(own, || {
        let mut known: BTreeSet<String> = held_in(&log_text(own)?).iter().map(Held::id).collect();
        let mut text = String::new();
        let mut written = 0;
        for line in fresh {
            if known.insert(line.id()) {
                text.push_str(&serde_json::to_string(&line).map_err(|e| e.to_string())?);
                text.push('\n');
                written += 1;
            }
        }
        if written > 0 {
            append_log(own, &text)?;
        }
        Ok(written)
    })
}

/// Adds lines at the end of a file of this device's own, made yours alone
/// (0600, in a 0700 folder, on Unix). The caller holds its lock. A last line
/// left half written (an append cut short: a dead battery, Sioul killed) is
/// cut back first, as the sharing's own records are (`share::append`), so
/// that the next line is never glued to it into one that never opens: in the
/// texts' log, such a line held every device's cleanup back (the A4 check,
/// #19).
pub fn append_private(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    private_folder_of(path)?;
    if let Some(whole) = unfinished(path) {
        crate::files::OpenOptions::new().write(true).open(path).and_then(|file| file.set_len(whole)).map_err(fail)?;
    }
    let mut options = crate::files::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    options.mode(0o600);
    options.open(path).and_then(|mut file| file.write_all(text.as_bytes())).map_err(fail)
}

/// The folder a file of this device's own is in, made with its parents, yours alone (0700, on Unix).
fn private_folder_of(path: &Path) -> Result<(), String> {
    let Some(folder) = path.parent() else { return Ok(()) };
    let mut builder = crate::files::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(folder).map_err(|e| format!("{}: {e}", path.display()))
}

/// Adds lines (`text`, a line end after each) at the end of one of the logs
/// that travel between devices a line at a time: the calls' (screened, seen,
/// history), the phone's messages' and those seen, the notices' words, the
/// rules' acts, the texts'. On a sealed profile each line is sealed alone and
/// added at the end (`files::append_lines`): a line costs a line, where
/// `append_private` reads the whole log and seals it again. The first one
/// turns a log sealed whole into a file of lines, its own lines first, one
/// for one, whole or not at all; its readers go on reading the same text. In
/// clear, `append_private`. The caller holds the log's lock.
pub fn append_log(path: &Path, text: &str) -> Result<(), String> {
    if !crate::files::is_sealed(path) {
        return append_private(path, text);
    }
    private_folder_of(path)?;
    let lines: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
    crate::files::append_lines(path, &lines).map_err(|e| format!("{}: {e}", path.display()))
}

/// Where a file's last whole line ends, when it does not end one: its end
/// read back a piece at a time, never the file whole. None when it ends a
/// line, or is empty or not there.
fn unfinished(path: &Path) -> Option<u64> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = crate::files::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let mut last = [0u8];
    file.seek(SeekFrom::Start(size.checked_sub(1)?)).ok()?;
    file.read_exact(&mut last).ok()?;
    if last[0] == b'\n' {
        return None;
    }
    let mut end = size;
    while end > 0 {
        let from = end.saturating_sub(64 << 10);
        let mut piece = vec![0u8; (end - from) as usize];
        file.seek(SeekFrom::Start(from)).ok()?;
        file.read_exact(&mut piece).ok()?;
        if let Some(at) = piece.iter().rposition(|b| *b == b'\n') {
            return Some(from + at as u64 + 1);
        }
        end = from;
    }
    Some(0)
}

/// A file of the calls' kept but for the lines `drop` names: written whole or
/// not at all, under its lock (`files::write_whole`): in clear beside under a
/// hidden name (yours alone), flushed, then put in place; in the sealed store
/// one sealed write in place, never the kept lines sealed under the hidden
/// name then sealed again by the rename. One that does not read whole stays as
/// it is, an earlier version of it never read in its place
/// (`files::read_current`): written back, that version would be the log, and
/// the last lines it lacks taken out on every device. Returns how many lines went.
pub(crate) fn rewrite_lines(path: &Path, drop: impl Fn(&str) -> bool) -> Result<usize, String> {
    crate::filelock::with_lock(path, || {
        let Some(text) = crate::files::read_current(path).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else { return Ok(0) };
        let (kept, gone): (Vec<&str>, Vec<&str>) = text.lines().filter(|l| !l.trim().is_empty()).partition(|l| !drop(l));
        if gone.is_empty() {
            return Ok(0);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let fresh = path.with_file_name(format!(".{name}.{}.new", std::process::id()));
        let _ = crate::files::remove_file(&fresh);
        let body: String = kept.iter().map(|l| format!("{l}\n")).collect();
        crate::files::write_whole(path, &fresh, body).map_err(|e| {
            let _ = crate::files::remove_file(&fresh);
            format!("{}: {e}", path.display())
        })?;
        Ok(gone.len())
    })
}

/// This device's own lines kept past `KEPT_DAYS` taken out of its log, of
/// its seen log and of its call history under `root` (the calls' folder):
/// the sharing then takes them out on every device. A line that does not read stays. Returns how many went.
pub fn trim_own(root: &Path, device: &str, now_ms: i64) -> Result<usize, String> {
    let old = older_than(KEPT_DAYS, now_ms);
    Ok(rewrite_lines(&own_file(root, LOG, device), &old)? + rewrite_lines(&own_file(root, SEEN_LOG, device), &old)? + rewrite_lines(&own_file(root, HISTORY_FOLDER, device), &old)?)
}

/// Another device's lines kept `LATE_DAYS` past their month taken out here
/// (`here`: this device): a phone gone for good never takes its own out, and
/// its calls must not stay on your other devices for ever. While it shares,
/// it took them out long before (`trim_own`), and nothing differs. Returns
/// how many went.
pub fn trim_others(root: &Path, here: &str, now_ms: i64) -> Result<usize, String> {
    let old = older_than(KEPT_DAYS + LATE_DAYS, now_ms);
    let mut gone = 0;
    for folder in [LOG, SEEN_LOG, HISTORY_FOLDER] {
        for (device, path) in device_files(&root.join(folder)) {
            if device != file_safe(here) {
                gone += rewrite_lines(&path, &old)?;
            }
        }
    }
    Ok(gone)
}

/// A line older than `days` before `now_ms`, by its `at`; a line that does not read is kept.
fn older_than(days: i64, now_ms: i64) -> impl Fn(&str) -> bool {
    move |line: &str| serde_json::from_str::<serde_json::Value>(line).ok().and_then(|v| v["at"].as_i64()).is_some_and(|at| now_ms - at > days * DAY_MS)
}

/// One press of Seen on a device: when (ms), and the calls of its line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenLine {
    pub at: i64,
    #[serde(default)]
    pub ids: Vec<String>,
}

/// The calls seen, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    #[serde(default)]
    pub seen: BTreeSet<String>,
}

impl Seen {
    /// Those calls marked seen; ids older than the list forgotten (`now` in ms).
    pub fn add(&mut self, ids: &[String], now: i64) {
        self.seen.extend(ids.iter().cloned());
        let oldest = now - (LISTED_DAYS + 1) * DAY_MS;
        self.seen.retain(|id| id.split('-').next().and_then(|at| at.parse::<i64>().ok()).is_some_and(|at| at >= oldest));
    }
}

/// The calls seen on any device: every device's seen log under `root` (the
/// calls' folder), read together. Seen on one device, gone from the Porch of
/// every device.
pub fn read_seen(root: &Path) -> Seen {
    let mut seen = Seen::default();
    for (_, path) in device_files(&root.join(SEEN_LOG)) {
        for line in read_lines::<SeenLine>(&path) {
            seen.seen.extend(line.ids);
        }
    }
    seen
}

/// Calls marked seen on this device: one line in its own seen log under
/// `root`, which the sharing carries to the others. Returns the line's time,
/// to undo it (`unmark_seen`).
pub fn mark_seen(root: &Path, device: &str, ids: &[String], now_ms: i64) -> Result<i64, String> {
    let path = own_file(root, SEEN_LOG, device);
    let text = serde_json::to_string(&SeenLine { at: now_ms, ids: ids.to_vec() }).map_err(|e| e.to_string())? + "\n";
    crate::filelock::with_lock(&path, || append_log(&path, &text))?;
    Ok(now_ms)
}

/// A press of Seen undone: this device's own line written at `at` taken out
/// of its seen log, and so out of every device's once the sharing carries it.
/// Another device's Seen of the same calls stays. Whether a line went.
pub fn unmark_seen(root: &Path, device: &str, at: i64) -> Result<bool, String> {
    Ok(rewrite_lines(&own_file(root, SEEN_LOG, device), |line| serde_json::from_str::<SeenLine>(line).is_ok_and(|s| s.at == at))? > 0)
}

/// This phone's calls seen before Seen was shared (`SEEN`): one line of its
/// own seen log, then the older file goes. Nothing to do once it is gone. One
/// that does not read stays: it is never an empty one.
pub fn adopt_older_seen(root: &Path, device: &str, now_ms: i64) -> Result<(), String> {
    let older = root.join(SEEN);
    if !older.present() {
        return Ok(());
    }
    let not_read = |e: String| format!("{}: {e}", older.display());
    let text = crate::files::read_to_string(&older).map_err(|e| not_read(e.to_string()))?;
    let ids: Vec<String> = toml::from_str::<Seen>(&text).map_err(|e| not_read(e.message().to_string()))?.seen.into_iter().collect();
    if !ids.is_empty() {
        mark_seen(root, device, &ids, now_ms)?;
    }
    crate::files::remove_file(&older).map_err(|e| format!("{}: {e}", older.display()))
}

/// A voicemail left, as the list says it (`voicemail::Voicemail`, linked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    /// "They left a message (0:42)."
    pub text: String,
    /// The mail that carries it, and its sound's place among the attachments; none in a notice without it.
    pub path: String,
    pub sound: Option<u32>,
}

/// One line of the list: a caller, in one context, one day, on one phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// The calls it says, to mark them seen.
    pub ids: Vec<String>,
    /// "While you slept, a number not in your contacts called at 09:30."; on
    /// another device, "…called your phone at 09:30."
    pub text: String,
    /// "01 99 00 12 34"; "" for a hidden number.
    pub number: String,
    /// What Call back and Text back dial ("+33199001234"); "" hidden.
    pub dial: String,
    /// In your address books or the phone's: no "Add to contacts".
    pub known: bool,
    pub hidden: bool,
    /// "They may have left a message.", when no voicemail is linked.
    pub doubt: String,
    pub message: Option<Message>,
    /// Why it went to voicemail, on request: "Numbers not in your contacts go to voicemail in your leisure time."
    pub why: String,
    /// "The same number called again at 06:48, and that call rang.": a call
    /// that rang from the same number after the line's last, the same day; "" none.
    pub again: String,
    /// The line as the Porch's row says it (`notices`): who called ("Noa",
    /// "A number not in your contacts"), what ("While you slept, twice"),
    /// when its last call came, as Mail's rows say a date, and that time (ms).
    pub who: String,
    pub what: String,
    pub when: String,
    pub at: i64,
    /// "declined" (the screening sent it to voicemail), "missed" (it rang,
    /// nobody answered), "unreached" (a call of yours that did not reach them).
    pub kind: &'static str,
    /// The address of its last call (`address`): what its card opens.
    pub address: String,
}

/// What the list needs besides the calls.
pub struct Lister<'a> {
    pub now: &'a Zoned,
    pub tr: &'a Translator,
    pub region: Option<&'static Region>,
    /// The name your address books give a number's key; none: not in them.
    pub name_of: &'a dyn Fn(&str) -> Option<String>,
    /// Whether this call's caller may reach you now (by phone or in writing).
    pub shows: &'a dyn Fn(&Held) -> bool,
    /// The phone a call came to, as this device says it (`Held::device`,
    /// `Call::phone`): `phone_words`, the one place that decides it for every
    /// list of calls.
    pub phone: &'a dyn Fn(&str) -> PhoneWords,
}

/// The list, oldest first: the declined calls not seen yet on any device,
/// of the last two weeks, whose callers may reach you now; never the blocked;
/// one line per phone, caller, context and day. A call that rang is never a
/// line: it is said under the line of the declined calls it followed.
/// `calls` are every phone's (`read_logs`), oldest first; `messages` maps a
/// call's id to its voicemail.
pub fn lines(calls: &[Held], seen: &Seen, messages: &BTreeMap<String, Message>, l: &Lister) -> Vec<Line> {
    let now_ms = l.now.timestamp().as_millisecond();
    let mut shown: Vec<&Held> = calls.iter().filter(|h| !h.rang && h.who != "blocked" && !seen.seen.contains(&h.id()) && now_ms - h.at <= LISTED_DAYS * DAY_MS && h.at <= now_ms + 60_000 && (l.shows)(h)).collect();
    shown.sort_by_key(|h| h.at);
    // One line per phone, caller, context and day, in the order of their first call.
    let mut groups: Vec<(&str, String, &str, jiff::civil::Date, Vec<&Held>)> = Vec::new();
    for h in shown {
        let date = local(h.at, l.now).date();
        let caller = if h.hidden { "hidden".to_string() } else { h.key.clone() };
        match groups.iter_mut().find(|(d, c, col, day, _)| *d == h.device && *c == caller && *col == h.column && *day == date) {
            Some((_, _, _, _, group)) => group.push(h),
            None => groups.push((h.device.as_str(), caller, h.column.as_str(), date, vec![h])),
        }
    }
    groups.into_iter().map(|(device, _, column, date, group)| line(&group, calls, device, column, date, messages, l)).collect()
}

pub fn local(at_ms: i64, now: &Zoned) -> Zoned {
    jiff::Timestamp::from_millisecond(at_ms).map_or_else(|_| now.clone(), |t| t.to_zoned(now.time_zone().clone()))
}

/// The first call that rang from the same number after the last of `group`,
/// the same day, on any phone: none for a hidden number (two hidden calls
/// cannot be told apart).
fn rang_after<'a>(calls: &'a [Held], group: &[&Held], date: jiff::civil::Date, l: &Lister) -> Option<&'a Held> {
    let last = group.last()?;
    if last.hidden {
        return None;
    }
    let now_ms = l.now.timestamp().as_millisecond();
    calls.iter().filter(|h| h.rang && !h.hidden && h.key == last.key && h.at > last.at && h.at <= now_ms + 60_000).min_by_key(|h| h.at).filter(|h| local(h.at, l.now).date() == date)
}

/// "Monday 5 October", "yesterday", "today": a day, as the lines say it before
/// a capital is put to the sentence.
pub(crate) fn day_words(tr: &Translator, date: jiff::civil::Date, today: jiff::civil::Date) -> String {
    if date == today {
        tr.text("calls-day-today", None)
    } else if today.yesterday().is_ok_and(|y| y == date) {
        tr.text("calls-day-yesterday", None)
    } else {
        format!("{} {}", tr.text(&format!("weekday-{}", date.weekday().to_monday_one_offset()), None), tr.day_month(date))
    }
}

fn line(group: &[&Held], calls: &[Held], device: &str, column: &str, date: jiff::civil::Date, messages: &BTreeMap<String, Message>, l: &Lister) -> Line {
    let tr = l.tr;
    let first = group[0];
    let name = if first.hidden { None } else { (l.name_of)(&first.key).or_else(|| group.iter().map(|h| h.name.trim()).find(|n| !n.is_empty()).map(str::to_string)) };
    // A number nobody knows, as the screening judged it: an automated caller, a number that cannot be a caller's, one the network could not verify.
    let unknown = match first.why.as_str() {
        "automated" | "impossible" | "unverified" => format!("calls-who-{}", first.why),
        _ => "calls-who-stranger".to_string(),
    };
    let who = if first.hidden {
        tr.text("calls-who-hidden", None)
    } else {
        name.clone().unwrap_or_else(|| tr.text(&unknown, None))
    };
    let context_words = context(tr, column);
    let today = l.now.date();
    let context_said = if date == today {
        context_words.clone()
    } else {
        let mut args = crate::i18n::args();
        args.set("day", day_words(tr, date, today));
        args.set("context", context_words.clone());
        tr.text("calls-context-day", Some(&args))
    };
    let time = |h: &Held| local(h.at, l.now).strftime("%H:%M").to_string();
    // This phone's own calls say "called at" while it alone shares its calls; else which
    // phone it was: by its name, or "called you on" its number.
    let phone = (l.phone)(device);
    let on = if phone.words.is_empty() {
        ""
    } else if phone.number {
        "-number"
    } else {
        "-on"
    };
    let mut args = crate::i18n::args();
    args.set("context", context_said);
    args.set("who", who);
    args.set("phone", phone.words.clone());
    let text = match group.len() {
        1 => {
            args.set("time", time(first));
            tr.text(&format!("calls-line-once{on}"), Some(&args))
        }
        2 => {
            args.set("first", time(first));
            args.set("second", time(group[1]));
            tr.text(&format!("calls-line-twice{on}"), Some(&args))
        }
        n => {
            args.set("count", tr.count(n, false, false));
            args.set("time", time(group[n - 1]));
            tr.text(&format!("calls-line-more{on}"), Some(&args))
        }
    };
    // The row's own words: who, what (the time of day, which phone: always among
    // several phones that share their calls, else by its name alone, the section
    // saying "From your phone" already; how many times), when.
    let row_phone = phone.row(tr);
    let row_on = if row_phone.is_empty() { "" } else { "-on" };
    let mut row_args = crate::i18n::args();
    row_args.set("context", context_words.clone());
    row_args.set("phone", row_phone);
    row_args.set("count", tr.count(group.len(), false, false));
    let times = match group.len() {
        1 => "",
        2 => "-twice",
        _ => "-more",
    };
    let what = capitalized(&tr.text(&format!("calls-row{times}{row_on}"), Some(&row_args)));
    let last = group[group.len() - 1];
    let when = jiff::Timestamp::from_millisecond(last.at).map(|t| tr.date(&t.to_zoned(l.now.time_zone().clone()), true)).unwrap_or_default();
    let rang = rang_after(calls, group, date, l);
    let again = rang
        .map(|h| {
            let mut args = crate::i18n::args();
            args.set("time", time(h));
            tr.text("calls-again-rang", Some(&args))
        })
        .unwrap_or_default();
    let ids: Vec<String> = group.iter().map(|h| h.id()).collect();
    // A message left after the declined calls, or after the call that rang next.
    let message = ids.iter().chain(rang.map(Held::id).iter()).find_map(|id| messages.get(id)).cloned();
    // Someone Always through, declined: their own row held them ("always-neutral": as the neutral).
    let row = if first.hidden { "hidden" } else if name.is_none() { "stranger" } else { first.who.trim_start_matches("always-") };
    let mut why_args = crate::i18n::args();
    why_args.set("context", context_words);
    let why = match (first.why.as_str(), row) {
        // A number you called lately, declined as your contacts were then (the screening declining it too).
        ("matrix", _) if first.called => tr.text("calls-why-called", Some(&why_args)),
        // Their own times held them, never their list (review of part 6, F7).
        ("own", _) => tr.text("calls-why-own", Some(&why_args)),
        // Their group's row on this phone's own line.
        ("group", _) => tr.text("calls-why-group", Some(&why_args)),
        // The screening's own (a table of version 2): what it is, never the time.
        ("automated" | "impossible" | "unverified", _) => tr.text(&format!("calls-why-{}", first.why), None),
        ("screening", "hidden") => tr.text("calls-why-screening-hidden", None),
        ("screening", _) => tr.text("calls-why-screening-stranger", None),
        (_, "people" | "safe" | "neutral" | "restricted" | "stranger" | "hidden") => tr.text(&format!("calls-why-{row}"), Some(&why_args)),
        _ => String::new(),
    };
    // A number nobody knows from a block ARCEP had given to no operator, while
    // that list counts: said, deciding nothing (it may be a new line; review
    // of part 2, F1).
    let unattributed = (!first.hidden && name.is_none() && !first.called && matches!(first.why.as_str(), "screening" | "matrix")).then(|| screening::shipped().unattributed_since(&first.key, today)).flatten();
    let why = match unattributed {
        Some(read) if !why.is_empty() => {
            let mut args = crate::i18n::args();
            args.set("date", format!("{} {}", tr.day_month(read), read.year()));
            format!("{why} {}", tr.text("calls-why-unattributed", Some(&args)))
        }
        _ => why,
    };
    Line {
        ids,
        text: capitalized(&text),
        number: if first.hidden { String::new() } else { shown_number(&first.key, l.region) },
        dial: if first.hidden { String::new() } else { first.key.clone() },
        known: name.is_some(),
        hidden: first.hidden,
        doubt: if message.is_none() { tr.text("calls-may-have-left", None) } else { String::new() },
        message,
        why,
        again,
        who: capitalized(&args_who(tr, first.hidden, name.as_deref(), &unknown)),
        what,
        when,
        at: last.at,
        kind: "declined",
        address: address(&last.device, last.at, false),
    }
}

/// Who called, as a row says it: a hidden number, the name your address books give, else what the screening judged.
fn args_who(tr: &Translator, hidden: bool, name: Option<&str>, unknown: &str) -> String {
    if hidden {
        tr.text("calls-who-hidden", None)
    } else {
        name.map_or_else(|| tr.text(unknown, None), str::to_string)
    }
}

/// "while you slept", "during work": what the time was, in a few words.
pub fn context(tr: &Translator, column: &str) -> String {
    match column {
        "work" | "admin" | "leisure" | "meals" | "sleep" | "pause" | "free" | "slot" | "dnd" | "reachable" | "busy" => tr.text(&format!("calls-context-{column}"), None),
        _ => tr.text("calls-context-any", None),
    }
}

/// One of your phones, as the lists of calls name it (`phone_words`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Phone {
    /// Its id in the sharing.
    pub id: String,
    /// Its name: the one you gave it, else as its system names it (its
    /// model); "" none known. Outside words: drawn as plain text.
    pub name: String,
    /// Its own number as Sioul keys numbers: the one you said on its card,
    /// else the one its entry says Android gives (`device_said::Said::number`,
    /// sioul-sync's `devices::Entry::number`); "" none known, never guessed.
    pub number: String,
}

/// What a device knows of your phones to say which one a call came to.
#[derive(Debug, Clone, Default)]
pub struct Phones {
    /// This device's id in the sharing.
    pub here: String,
    /// This device is a phone: another one is "your other phone".
    pub this_is_a_phone: bool,
    /// Your phones among your devices, with their names and numbers.
    pub known: Vec<Phone>,
    /// The phones whose calls this device lists (`calling`): more than one,
    /// every line of every list of calls says the phone it came to.
    pub calling: BTreeSet<String>,
    /// How numbers are written here.
    pub region: Option<&'static Region>,
}

/// The phone a call came to, as the lists of calls say it (`phone_words`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PhoneWords {
    /// In a sentence: "your phone", "your other phone", "your phone (Moss)",
    /// "this phone", or its number as the region writes it ("01 99 00 12
    /// 34"; « le 01 99 00 12 34 » in French); "" for this device's own calls
    /// while a single phone shares its calls.
    pub words: String,
    /// `words` is the phone's number: a line says "called you on" it.
    pub number: bool,
    /// More than one phone shares its calls: every line says the phone, on
    /// the Porch, on the phone's home card and on a person's sheet.
    pub always: bool,
}

impl PhoneWords {
    /// The phone as a row of the Porch says it ("…, on 01 99 00 12 34"):
    /// always among several phones that share their calls; else only by its
    /// name, the section saying "From your phone" already.
    pub fn row(&self, tr: &Translator) -> String {
        let plain = self.words == tr.text("calls-phone-yours", None) || self.words == tr.text("calls-phone-other", None);
        if self.always || !plain { self.words.clone() } else { String::new() }
    }

    /// The phone as a person's sheet says it: only among several phones that share their calls.
    pub fn sheet(&self) -> String {
        if self.always { self.words.clone() } else { String::new() }
    }
}

/// The phone a call came to (`device`), as every list of calls says it: the
/// one place that decides it, so that the Porch, the phone's home card and a
/// person's sheet never differ.
///
/// More than one phone shares its calls (`Phones::calling`): every line says
/// it, this device's own included: by its number when known ("01 99 00 12
/// 34", as the region writes it), else "this phone" for this device's own,
/// else its name ("your phone (Moss)"), else "your phone" ("your other
/// phone" on a phone). A number is never guessed: none known, its name.
///
/// A single phone (or none known): as before numbers were said
/// (`device_words`): nothing for this device's own, else "your phone",
/// "your other phone" on a phone, or its name among several phones of your
/// devices.
pub fn phone_words(tr: &Translator, device: &str, phones: &Phones) -> PhoneWords {
    if phones.calling.len() <= 1 {
        return PhoneWords { words: device_words(tr, device, &phones.here, &phones.known, phones.this_is_a_phone), number: false, always: false };
    }
    let phone = phones.known.iter().find(|p| p.id == device);
    let number = phone.map(|p| p.number.trim()).filter(|n| !n.is_empty());
    let words = match (number, phone.map(|p| p.name.trim()).filter(|n| !n.is_empty())) {
        (Some(key), _) => {
            let mut args = crate::i18n::args();
            args.set("number", shown_number(key, phones.region));
            tr.text("calls-phone-number", Some(&args))
        }
        (None, _) if device == phones.here => tr.text("calls-phone-this", None),
        (None, Some(name)) => {
            let mut args = crate::i18n::args();
            args.set("name", name.to_string());
            tr.text("calls-phone-named", Some(&args))
        }
        (None, None) => tr.text(if phones.this_is_a_phone { "calls-phone-other" } else { "calls-phone-yours" }, None),
    };
    PhoneWords { words, number: number.is_some(), always: true }
}

/// The device a line came from, by its name, as the phone's messages say it
/// (`phonemsgs`) and the calls did while a single phone shares its calls: ""
/// for this device's own, "your phone" when one phone is among your devices
/// besides this one, "your other phone" on a phone when one other is, else
/// "your phone (Moss)" by its name (`phones`: each with its name).
pub fn device_words(tr: &Translator, device: &str, here: &str, phones: &[Phone], this_is_a_phone: bool) -> String {
    if device == here {
        return String::new();
    }
    let others: Vec<&Phone> = phones.iter().filter(|p| p.id != here).collect();
    let name = others.iter().find(|p| p.id == device).map(|p| p.name.trim()).unwrap_or("");
    if others.len() > 1 && !name.is_empty() {
        let mut args = crate::i18n::args();
        args.set("name", name.to_string());
        return tr.text("calls-phone-named", Some(&args));
    }
    tr.text(if this_is_a_phone { "calls-phone-other" } else { "calls-phone-yours" }, None)
}

/// A phone's own number from what Android gives (`Calls.ownNumbers`: one
/// number per active SIM as the SIM carries it, "" where it carries none),
/// for the phone's entry (sioul-sync's `devices::Entry::number`), as Sioul
/// keys numbers. Nothing given (`readable` false: the permissions Sioul
/// already holds do not let Android tell; no SIM; no SIM that carries a
/// number): none, and the entry keeps what it said. One SIM with a number,
/// or every SIM giving the same: that number. Several SIMs that do not all
/// give one number: "" (no number for the phone: a call is never told by
/// its SIM, docs/android.md, "Two SIMs"), never one of them guessed. A
/// number that is no whole one counts as none.
pub fn own_number(readable: bool, sims: &[String], region: Option<&Region>) -> Option<String> {
    if !readable {
        return None;
    }
    let keys: Vec<Option<String>> = sims
        .iter()
        .map(|n| n.trim())
        .map(|n| (!n.is_empty()).then(|| phones::key(n, region)).filter(|k| phones::is_whole(k) && !k.contains(';') && k.trim_start_matches('+').chars().all(|c| c.is_ascii_digit())))
        .collect();
    let known: BTreeSet<&String> = keys.iter().flatten().collect();
    match (known.len(), keys.iter().all(Option::is_some)) {
        (0, _) => None,
        (1, true) => known.into_iter().next().cloned(),
        _ => Some(String::new()),
    }
}

/// The phones whose calls a device lists: each with a call of the month in
/// a log (`read_logs`) or a history (`read_histories`) given. More than one,
/// every line says its phone (`phone_words`).
pub fn calling(held: &[Held], history: &[Logged]) -> BTreeSet<String> {
    held.iter().map(|h| h.device.clone()).chain(history.iter().map(|l| l.device.clone())).filter(|d| !d.is_empty()).collect()
}

/// A person's calls of the last month (`keys`, their numbers as Sioul keys
/// them), newest first, from every phone, rang or declined: one sentence each,
/// for their sheet, never a count. Each says the phone only when several
/// phones share their calls (`PhoneWords::sheet`). A blocked caller's never
/// come: their calls never leave their phone.
pub fn history(calls: &[Held], keys: &BTreeSet<String>, l: &Lister) -> Vec<String> {
    let now_ms = l.now.timestamp().as_millisecond();
    calls.iter().rev().filter(|h| !h.hidden && keys.contains(&h.key) && h.who != "blocked" && now_ms - h.at <= KEPT_DAYS * DAY_MS && h.at <= now_ms + 60_000).map(|h| history_line(h, l)).collect()
}

/// A call on a person's sheet: its sentence, and the call it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetCall {
    pub text: String,
    /// Its address (`address`): its card.
    pub address: String,
}

/// A person's calls of the last month (`keys`, their numbers as Sioul keys
/// them), newest first, from every phone (`objects`): each call of a phone's
/// history (missed, answered, yours, how long) and each a screening declined
/// or let ring, one sentence each with the call it opens, for their sheet,
/// never a count. Each says the phone only when several phones share their
/// calls (`PhoneWords::sheet`). A blocked caller's never come.
pub fn sheet(objects: &[Object], keys: &BTreeSet<String>, threshold: u32, l: &Lister) -> Vec<SheetCall> {
    let now_ms = l.now.timestamp().as_millisecond();
    let tr = l.tr;
    objects
        .iter()
        .rev()
        .filter(|o| !o.hidden && keys.contains(&o.key) && o.screened.as_ref().is_none_or(|h| h.who != "blocked") && now_ms - o.at <= KEPT_DAYS * DAY_MS && o.at <= now_ms + 60_000)
        .map(|o| {
            let text = match &o.screened {
                // Screened, and no history read holds it: what the screening did, as before.
                Some(held) if matches!(o.kind.as_str(), "declined" | "rang") => history_line(held, l),
                _ => {
                    let at = local(o.at, l.now);
                    let mut args = crate::i18n::args();
                    args.set("day", day_words(tr, at.date(), l.now.date()));
                    args.set("time", at.strftime("%H:%M").to_string());
                    let head = tr.text("calls-history-when", Some(&args));
                    let call = o.call(None);
                    let mut args = crate::i18n::args();
                    args.set("length", length(u32::try_from(o.seconds).unwrap_or(0)));
                    let id = if call.missed() {
                        "calls-sheet-missed"
                    } else if o.out && !o.answered {
                        "calls-sheet-out-unanswered"
                    } else if o.out && call.not_reached(threshold) {
                        "calls-sheet-out-short"
                    } else if o.out {
                        "calls-sheet-out"
                    } else {
                        "calls-sheet-in"
                    };
                    let mut what = tr.text(id, Some(&args));
                    let phone = (l.phone)(&o.phone).sheet();
                    if !phone.is_empty() {
                        let mut args = crate::i18n::args();
                        args.set("what", what);
                        args.set("phone", phone);
                        what = tr.text("calls-sheet-on", Some(&args));
                    }
                    let mut args = crate::i18n::args();
                    args.set("head", head);
                    args.set("outcome", format!("{what}."));
                    capitalized(&tr.text("calls-history-line", Some(&args)))
                }
            };
            SheetCall { text, address: o.address.clone() }
        })
        .collect()
}

/// "Tuesday 6 October at 23:10, while you slept: declined, sent to
/// voicemail.", "Today at 06:48, while you slept: it rang. A second call
/// within 15 minutes rings."
fn history_line(h: &Held, l: &Lister) -> String {
    let tr = l.tr;
    let at = local(h.at, l.now);
    let mut args = crate::i18n::args();
    args.set("day", day_words(tr, at.date(), l.now.date()));
    args.set("time", at.strftime("%H:%M").to_string());
    let when = tr.text("calls-history-when", Some(&args));
    let head = if h.column.is_empty() {
        when
    } else {
        let mut args = crate::i18n::args();
        args.set("when", when);
        args.set("context", context(tr, &h.column));
        tr.text("calls-history-head", Some(&args))
    };
    let phone = (l.phone)(&h.device).sheet();
    let outcome = if h.rang { "calls-history-rang" } else { "calls-history-declined" };
    let mut args = crate::i18n::args();
    args.set("phone", phone.clone());
    let outcome = tr.text(&format!("{outcome}{}", if phone.is_empty() { "" } else { "-on" }), Some(&args));
    let mut args = crate::i18n::args();
    args.set("head", head);
    args.set("outcome", outcome);
    let mut text = capitalized(&tr.text("calls-history-line", Some(&args)));
    let mut said: Vec<String> = Vec::new();
    said.extend(h.rang.then(|| rang_reason(tr, &h.why)).flatten());
    // A number you called lately, decided as your contacts are (else the
    // screening's reason says it); one the network could not verify rang all
    // the same when you know them (decided before the screening).
    if h.called && h.why == "matrix" {
        said.push(tr.text("calls-history-called", None));
    }
    if h.verified == "failed" && h.why != "unverified" {
        said.push(tr.text("calls-history-unverified", None));
    }
    for reason in said {
        text.push(' ');
        text.push_str(&reason);
    }
    text
}

/// Why a call rang, in words, when its row alone would not say it (`rang_reason`).
pub fn rang_words(tr: &Translator, why: &str) -> Option<String> {
    rang_reason(tr, why)
}

/// Why a call rang when its row alone would not say it: a second call,
/// Expecting a call (once Let every call through), an emergency, the
/// screening off, resting in your work hours or letting such numbers ring,
/// nothing to decide from.
fn rang_reason(tr: &Translator, why: &str) -> Option<String> {
    let key = match why {
        "repeat" => "calls-rang-repeat",
        "through" => "calls-rang-through",
        "expecting" => "calls-rang-expecting",
        "screening-off" => "calls-rang-screening-off",
        "work-hours" => "calls-rang-work-hours",
        "screening" => "calls-rang-screening",
        "emergency" => "calls-rang-emergency",
        "after-emergency" => "calls-rang-after-emergency",
        "no-table" | "no-frame" | "no-row" | "error" => "calls-rang-undecided",
        _ => return None,
    };
    Some(tr.text(key, None))
}

/// The first letter in capital: a sentence that starts with a context's words.
pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// "0:42": a voicemail's length.
pub fn length(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What the list says of a voicemail linked to a call.
pub fn message_words(tr: &Translator, seconds: Option<u32>) -> String {
    match seconds.filter(|s| *s > 0) {
        Some(seconds) => {
            let mut args = crate::i18n::args();
            args.set("length", length(seconds));
            tr.text("calls-left-message", Some(&args))
        }
        None => tr.text("calls-left-message-plain", None),
    }
}

// ---------------------------------------------------------------- the phone's call history

/// The folder of the phones' call histories, inside the log's (`LOG`): one
/// file per phone, `<device>.jsonl`, written by that phone alone. Inside the
/// log's folder, it travels in the calls' own store, which every Sioul's
/// sharing carries whole, folders included, while 0.0.7 and before read only
/// the log's own files (`device_files`), never a folder in it.
pub const HISTORY_FOLDER: &str = "log/history";
/// A history read again goes back this far before the last call kept (ms):
/// a call enters Android's call history when it ends, by when it began.
const HISTORY_OVERLAP_MS: i64 = 6 * 3_600_000;
/// The voicemail threshold's choices (seconds): a call of yours shorter than
/// that reached their voicemail, likely, not them.
pub const VOICEMAIL_SECONDS: [u32; 3] = [60, 90, 120];
/// The voicemail threshold unless said.
pub const VOICEMAIL_DEFAULT: u32 = 90;

/// The voicemail threshold as your settings say it (`[porch] voicemail_seconds`, Porch ⚙ ▸ Calls), seconds.
pub fn threshold(config: &crate::config::Config) -> u32 {
    match config.porch.voicemail_seconds {
        0 => VOICEMAIL_DEFAULT,
        seconds => seconds,
    }
}

/// A row of the phone's own call history (Android's call log) as Java reads
/// it (Calls.history): when it began (ms), how long it lasted (s), its type,
/// the number as the network gave it and its presentation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct HistoryRow {
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub seconds: i64,
    /// `CallLog.Calls.TYPE`: 1 incoming, 2 outgoing, 3 missed, 4 voicemail,
    /// 5 declined by hand, 6 blocked, 7 answered on another device.
    #[serde(default, rename = "type")]
    pub kind: i32,
    #[serde(default)]
    pub number: String,
    /// `CallLog.Calls.NUMBER_PRESENTATION`: 1, the number given.
    #[serde(default)]
    pub presentation: i32,
}

/// A call of a phone's history as it keeps it (`HISTORY_FOLDER`), a line
/// each, carried to your other devices: which way, answered or not, how
/// long; never the number as the network gave it, only its key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logged {
    /// When it began (ms).
    pub at: i64,
    /// The number as Sioul keys it (`phones::key`); "" for a hidden number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// You called; else they did.
    #[serde(default, skip_serializing_if = "is_false")]
    pub out: bool,
    /// Taken: an incoming call answered (here, or on another device of the
    /// line), a call of yours that connected (its time counted).
    #[serde(default, skip_serializing_if = "is_false")]
    pub answered: bool,
    /// How long it lasted once answered (s).
    #[serde(default, skip_serializing_if = "is_no_time")]
    pub seconds: i64,
    /// What the phone's history says it was: "incoming", "outgoing",
    /// "missed", "rejected" (declined by hand), "elsewhere" (answered on
    /// another device of the line).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// The phone it came to or went from: its name in the sharing, its
    /// file's. Never written in a line.
    #[serde(skip)]
    pub device: String,
}

fn is_no_time(value: &i64) -> bool {
    *value == 0
}

impl Logged {
    /// A row of the phone's history as its line: none for a voicemail's row,
    /// nor for a call blocked (Sioul's are in the log already, `Held`;
    /// Android's own blocked list's are nobody's to say), nor one without a
    /// time.
    pub fn of(row: &HistoryRow, region: Option<&Region>) -> Option<Logged> {
        let (kind, out, answered) = match row.kind {
            1 => ("incoming", false, true),
            2 => ("outgoing", true, row.seconds > 0),
            3 => ("missed", false, false),
            5 => ("rejected", false, false),
            7 => ("elsewhere", false, true),
            _ => return None,
        };
        if row.at <= 0 {
            return None;
        }
        let hidden = row.presentation != 1 || !row.number.chars().any(|c| c.is_ascii_digit());
        let key = if hidden { String::new() } else { phones::key(&row.number, region) };
        Some(Logged { at: row.at, key, hidden, out, answered, seconds: if answered { row.seconds.max(0) } else { 0 }, kind: kind.into(), device: String::new() })
    }

    /// Its id on its phone: when, who, which way ("…-in", "…-out"); never
    /// a declined call's (`Held::id`), which says no way.
    pub fn id(&self) -> String {
        format!("{}-{}-{}", self.at, if self.hidden { "hidden" } else { self.key.as_str() }, if self.out { "out" } else { "in" })
    }
}

/// The rows Java read of this phone's call history (`rows`) copied into its
/// own history (`own`), under its lock: those not in it yet (by their id),
/// never a blocked caller's (`blocked`, by their key: their calls never
/// leave their phone), none past `KEPT_DAYS` nor one to come. Two processes
/// copying at once never write a line twice. Returns the calls written,
/// oldest first: what the call-back rules read (`callback`), once.
pub fn carry_history(own: &Path, rows: &[HistoryRow], region: Option<&Region>, blocked: &dyn Fn(&str) -> bool, now_ms: i64) -> Result<Vec<Logged>, String> {
    let mut fresh: Vec<Logged> = rows.iter().filter_map(|r| Logged::of(r, region)).filter(|l| now_ms - l.at <= KEPT_DAYS * DAY_MS && l.at <= now_ms + 60_000 && (l.hidden || !blocked(&l.key))).collect();
    if fresh.is_empty() {
        return Ok(Vec::new());
    }
    fresh.sort_by_key(|l| l.at);
    crate::filelock::with_lock(own, || {
        let mut known: BTreeSet<String> = lines_in::<Logged>(&log_text(own)?).iter().map(Logged::id).collect();
        let mut text = String::new();
        let mut written = Vec::new();
        for line in fresh {
            if known.insert(line.id()) {
                text.push_str(&serde_json::to_string(&line).map_err(|e| e.to_string())?);
                text.push('\n');
                written.push(line);
            }
        }
        if !written.is_empty() {
            append_log(own, &text)?;
        }
        Ok(written)
    })
}

/// Since when this phone's history is read again (ms; `own`, its own file):
/// the last call kept, less `HISTORY_OVERLAP_MS`; with none kept, the same
/// back from now: Sioul reads your call history from when it may, never the
/// months before.
pub fn history_since(own: &Path, now_ms: i64) -> i64 {
    let last = read_lines::<Logged>(own).iter().map(|l| l.at).filter(|at| *at <= now_ms + 60_000).max().unwrap_or(now_ms);
    (last - HISTORY_OVERLAP_MS).max(now_ms - KEPT_DAYS * DAY_MS)
}

/// Every phone's history under `root` (the calls' folder), each call with
/// its phone (`device`), oldest first; none kept past `KEPT_DAYS`, never a
/// blocked caller's (`blocked`, by their key, as your lists say now).
pub fn read_histories(root: &Path, blocked: &dyn Fn(&str) -> bool, now_ms: i64) -> Vec<Logged> {
    let mut calls: Vec<Logged> = device_files(&root.join(HISTORY_FOLDER))
        .into_iter()
        .flat_map(|(device, path)| read_lines::<Logged>(&path).into_iter().map(move |l| Logged { device: device.clone(), ..l }))
        .filter(|l| l.at > 0 && now_ms - l.at <= KEPT_DAYS * DAY_MS && (l.hidden || !blocked(&l.key)))
        .collect();
    calls.sort_by(|a, b| (a.at, &a.device).cmp(&(b.at, &b.device)));
    calls
}

/// Which way a call went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Incoming,
    Outgoing,
}

/// A call (docs/porch.md, "Calls"): what a phone's history says of it, who
/// it was with when your address books have the number, and its notice's
/// state. What the Porch and the call-back rules read (`callback`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Call {
    /// Its id on its phone (`Logged::id`), and that phone, by its name in the sharing.
    pub id: String,
    pub phone: String,
    /// The number as Sioul keys it; "" for a hidden number.
    pub number: String,
    pub hidden: bool,
    /// Their card, when your address books have the number.
    pub contact: Option<crate::tasks::ContactRef>,
    pub direction: Direction,
    pub answered: bool,
    /// When it began (ms), and how long it lasted once answered (s).
    pub at: i64,
    pub seconds: i64,
    /// The phone's word for it (`Logged::kind`).
    pub kind: String,
    /// Its notice's state (`notices::call_id`): New until a word is said of it.
    pub state: crate::notices::State,
}

impl Call {
    pub fn of(logged: &Logged, contact: Option<crate::tasks::ContactRef>, state: crate::notices::State) -> Call {
        Call {
            id: logged.id(),
            phone: logged.device.clone(),
            number: logged.key.clone(),
            hidden: logged.hidden,
            contact,
            direction: if logged.out { Direction::Outgoing } else { Direction::Incoming },
            answered: logged.answered,
            at: logged.at,
            seconds: logged.seconds,
            kind: logged.kind.clone(),
            state,
        }
    }

    /// Its notice's id, the same on every device.
    pub fn notice(&self) -> String {
        crate::notices::call_id(&self.phone, &self.id)
    }

    /// Missed: an incoming call nobody answered, as its phone's history
    /// says (missed, or declined by hand on the phone).
    pub fn missed(&self) -> bool {
        self.direction == Direction::Incoming && !self.answered && matches!(self.kind.as_str(), "missed" | "rejected")
    }

    /// You spoke: a call of theirs you answered, however short (you picked
    /// up), or a call of yours answered and at least as long as the
    /// voicemail threshold (`threshold`, seconds), shorter being their
    /// voicemail, likely.
    pub fn spoke(&self, threshold: u32) -> bool {
        self.answered && (self.direction == Direction::Incoming || self.seconds >= i64::from(threshold))
    }

    /// Not reached: a call of yours not answered, or shorter than the
    /// voicemail threshold (their voicemail, likely).
    pub fn not_reached(&self, threshold: u32) -> bool {
        self.direction == Direction::Outgoing && !self.spoke(threshold)
    }

    /// Who it was with, the same for each of their numbers: their card,
    /// else their number; none for a hidden number.
    pub fn person(&self) -> Option<String> {
        self.contact.as_ref().map(|c| c.uri.clone()).filter(|u| !u.is_empty()).or_else(|| (!self.hidden && !self.number.is_empty()).then(|| self.number.clone()))
    }
}

/// The Porch's rows of the phones' histories (From your phone): the missed
/// calls and those of yours that did not reach them, of the last two weeks
/// (`LISTED_DAYS`), each while no word settled its notice on any device,
/// while its caller may reach you (`Lister::shows`), and until you spoke
/// with them after it (`Call::spoke`, either way); one row per phone,
/// person, kind and day, each time said ("also at 09:41"), never a count.
/// `calls`, oldest first.
pub fn history_lines(calls: &[Call], threshold: u32, l: &Lister) -> Vec<Line> {
    let now_ms = l.now.timestamp().as_millisecond();
    let shows = |c: &Call| (l.shows)(&Held { key: c.number.clone(), hidden: c.hidden, ..Held::default() });
    let spoke_after = |c: &Call| c.person().is_some_and(|p| calls.iter().any(|o| o.at > c.at && o.person().as_deref() == Some(p.as_str()) && o.spoke(threshold)));
    let mut groups: Vec<(&'static str, String, &str, jiff::civil::Date, Vec<&Call>)> = Vec::new();
    for c in calls {
        let kind = if c.missed() {
            "missed"
        } else if c.not_reached(threshold) {
            "unreached"
        } else {
            continue;
        };
        if c.state.mark.settled() || now_ms - c.at > LISTED_DAYS * DAY_MS || c.at > now_ms + 60_000 || !shows(c) || spoke_after(c) {
            continue;
        }
        let person = c.person().unwrap_or_else(|| "hidden".into());
        let day = local(c.at, l.now).date();
        match groups.iter_mut().find(|(k, p, phone, d, _)| *k == kind && *p == person && *phone == c.phone && *d == day) {
            Some((_, _, _, _, group)) => group.push(c),
            None => groups.push((kind, person, c.phone.as_str(), day, vec![c])),
        }
    }
    groups.into_iter().map(|(kind, _, phone, _, group)| row_of_calls(kind, &group, phone, l)).collect()
}

/// A row of calls from a phone's history: who, its times, which phone among several.
fn row_of_calls(kind: &'static str, group: &[&Call], phone: &str, l: &Lister) -> Line {
    let tr = l.tr;
    let first = group[0];
    let last = group[group.len() - 1];
    let time = |c: &Call| local(c.at, l.now).strftime("%H:%M").to_string();
    let name = first.contact.as_ref().map(|c| c.name.trim().to_string()).filter(|n| !n.is_empty()).or_else(|| if first.hidden { None } else { (l.name_of)(&first.number) });
    let number = if first.hidden { String::new() } else { shown_number(&first.number, l.region) };
    let who = if first.hidden { tr.text("calls-who-hidden", None) } else { name.clone().unwrap_or_else(|| number.clone()) };
    let mut args = crate::i18n::args();
    args.set("time", time(first));
    let head = if kind == "missed" {
        tr.text("calls-missed-row", Some(&args))
    } else if first.answered {
        args.set("length", length(u32::try_from(first.seconds).unwrap_or(0)));
        tr.text("calls-unreached-short-row", Some(&args))
    } else {
        tr.text("calls-unreached-row", Some(&args))
    };
    let mut said = vec![head];
    said.extend(group[1..].iter().map(|c| {
        let mut args = crate::i18n::args();
        args.set("time", time(c));
        tr.text("calls-also-at", Some(&args))
    }));
    let mut what = said.join(", ");
    // Which phone: always among several phones that share their calls, else by its name
    // alone, the section saying "From your phone" already (`PhoneWords::row`).
    let on = (l.phone)(phone).row(tr);
    if !on.is_empty() {
        let mut args = crate::i18n::args();
        args.set("what", what);
        args.set("phone", on);
        what = tr.text("calls-history-on", Some(&args));
    }
    let when = jiff::Timestamp::from_millisecond(last.at).map(|t| tr.date(&t.to_zoned(l.now.time_zone().clone()), true)).unwrap_or_default();
    Line {
        ids: group.iter().map(|c| c.id.clone()).collect(),
        text: format!("{}: {what}.", capitalized(&who)),
        number,
        dial: if first.hidden { String::new() } else { first.number.clone() },
        known: name.is_some(),
        hidden: first.hidden,
        doubt: String::new(),
        message: None,
        why: String::new(),
        again: String::new(),
        who: capitalized(&who),
        what: capitalized(&what),
        when,
        at: last.at,
        kind,
        address: last.address(),
    }
}

// ---------------------------------------------------------------- a call as an object of its own

/// How far apart a call screened and the same call in its phone's history
/// may lie (ms): Java notes the moment it screens, Android's history the
/// call's start.
const SAME_CALL_MS: i64 = 120_000;

/// A call's address (`links::call_uri`): the phone that had it, by its name
/// in the sharing, when it began (ms), which way; the same on every device,
/// and never a number.
pub fn address(phone: &str, at_ms: i64, out: bool) -> String {
    crate::links::call_uri(phone, at_ms, out)
}

impl Call {
    /// Its address (`address`), the same on every device.
    pub fn address(&self) -> String {
        address(&self.phone, self.at, self.direction == Direction::Outgoing)
    }
}

/// A call as an object of its own (docs/porch.md, "A call's card"): a line
/// of a phone's history, or a call its screening declined or let ring that
/// no history read here holds. It has an address (`address`), a card in the
/// window, and ties: to the card of whom it was with, and to the task it
/// made (`callback`). Read from what the phones share; never written by an
/// agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Object {
    pub address: String,
    /// The phone it came to or went from, by its name in the sharing.
    pub phone: String,
    /// When it began (ms).
    pub at: i64,
    /// The number as Sioul keys it; "" for a hidden number.
    pub key: String,
    pub hidden: bool,
    /// You called; else they did.
    pub out: bool,
    /// Taken: answered here or on another device of the line; a call of yours that connected.
    pub answered: bool,
    /// How long it lasted once answered (s).
    pub seconds: i64,
    /// What its phone's history says it was ("incoming", "outgoing",
    /// "missed", "rejected", "elsewhere"), or for a call no history read
    /// holds, the screening's word: "declined" (sent to voicemail), "rang".
    pub kind: String,
    /// What the screening noted of it, when it screened it: its row, the
    /// time of day, why it rang or not.
    #[serde(skip)]
    pub screened: Option<Held>,
}

impl Object {
    fn of_history(l: &Logged) -> Object {
        Object { address: address(&l.device, l.at, l.out), phone: l.device.clone(), at: l.at, key: l.key.clone(), hidden: l.hidden, out: l.out, answered: l.answered, seconds: l.seconds, kind: l.kind.clone(), screened: None }
    }

    fn of_held(h: &Held) -> Object {
        Object { address: address(&h.device, h.at, false), phone: h.device.clone(), at: h.at, key: h.key.clone(), hidden: h.hidden, out: false, answered: false, seconds: 0, kind: if h.rang { "rang" } else { "declined" }.into(), screened: Some(h.clone()) }
    }

    /// Declined by the screening and sent to voicemail.
    pub fn declined(&self) -> bool {
        self.screened.as_ref().is_some_and(|h| !h.rang)
    }

    /// The call as the Porch's list and the rules read it (`Call`), with their card.
    pub fn call(&self, contact: Option<crate::tasks::ContactRef>) -> Call {
        let logged = Logged { at: self.at, key: self.key.clone(), hidden: self.hidden, out: self.out, answered: self.answered, seconds: self.seconds, kind: self.kind.clone(), device: self.phone.clone() };
        Call::of(&logged, contact, crate::notices::State::default())
    }
}

/// Every phone's calls as objects (`Object`), oldest first: each line of
/// the phones' histories; each call a screening let ring, as the history's
/// line of the same call when there is one (the same phone and number, an
/// incoming line not declined by hand, `SAME_CALL_MS` apart at most, the
/// nearest), else as a call of its own; each call a screening declined, as
/// a call of its own (Android logs it as blocked, which no history read
/// holds), or as the line a phone logged it as, declined (`rejected`), the
/// nearest. A declined call is never the line of the call that followed it
/// (a second call within 15 minutes rings: two calls, two objects).
pub fn objects_of(held: &[Held], history: &[Logged]) -> Vec<Object> {
    let mut out: Vec<Object> = history.iter().map(Object::of_history).collect();
    let mut screened: Vec<&Held> = held.iter().filter(|h| h.at > 0 && h.who != "blocked").collect();
    screened.sort_by_key(|h| h.at);
    for h in screened {
        let fits = |o: &Object| o.screened.is_none() && !o.out && o.phone == h.device && o.hidden == h.hidden && o.key == h.key && (o.at - h.at).abs() <= SAME_CALL_MS && (o.kind == "rejected") != h.rang;
        let nearest = out.iter().enumerate().filter(|(_, o)| fits(o)).min_by_key(|(_, o)| (o.at - h.at).abs()).map(|(i, _)| i);
        match nearest {
            Some(i) => out[i].screened = Some(h.clone()),
            None => out.push(Object::of_held(h)),
        }
    }
    out.sort_by(|a, b| (a.at, &a.phone).cmp(&(b.at, &b.phone)));
    out
}

/// Every phone's calls under `root` (the calls' folder) as objects, oldest
/// first: the month's, never a blocked caller's (`blocked`, by their key).
pub fn objects(root: &Path, blocked: &dyn Fn(&str) -> bool, now_ms: i64) -> Vec<Object> {
    let held: Vec<Held> = read_logs(root, now_ms).into_iter().filter(|h| h.hidden || !blocked(&h.key)).collect();
    objects_of(&held, &read_histories(root, blocked, now_ms))
}

/// A call by its address, however it was written; none once its phone no
/// longer keeps it (`KEPT_DAYS`).
pub fn object(root: &Path, uri: &str, blocked: &dyn Fn(&str) -> bool, now_ms: i64) -> Option<Object> {
    let (phone, at, out) = crate::links::call_parts(uri)?;
    let wanted = address(&phone, at, out);
    // A call the screening noted is found by its own address too, when its history's line holds it.
    objects(root, blocked, now_ms).into_iter().find(|o| o.address == wanted || o.screened.as_ref().is_some_and(|h| address(&h.device, h.at, false) == wanted))
}

/// A call in a few words, as a tie or a list names it: "Missed call from
/// Noa Linden", "Call to 01 99 00 12 34, not answered", "Call from a hidden
/// number, sent to voicemail". `name`: their card's, when your address books
/// have the number; `threshold`: the voicemail threshold (s).
pub fn object_title(tr: &Translator, o: &Object, name: Option<&str>, region: Option<&Region>, threshold: u32) -> String {
    let who = match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_string(),
        None if o.hidden || o.key.is_empty() => tr.text("calls-who-hidden", None),
        None => shown_number(&o.key, region),
    };
    let call = o.call(None);
    let id = if o.declined() {
        "call-title-declined"
    } else if call.missed() {
        "call-title-missed"
    } else if o.out && call.not_reached(threshold) {
        "call-title-out-unanswered"
    } else if o.out {
        "call-title-out"
    } else {
        "call-title-in"
    };
    let mut args = crate::i18n::args();
    args.set("who", who);
    capitalized(&tr.text(id, Some(&args)))
}

// ---------------------------------------------------------------- what is said of it

/// Expecting a call in words: "Expecting a call until 15:30: numbers nobody
/// knows ring.", "… until you turn it off.", or after an emergency call,
/// "Every call rings until tomorrow at 09:31: you called an emergency
/// number."; "" otherwise. `through` and `emergency_at` in ms; `when` words
/// an instant (ms).
pub fn through_line(tr: &Translator, through: Option<&Through>, emergency_at: i64, now: i64, when: &dyn Fn(i64) -> String) -> String {
    let after = emergency_at + AFTER_EMERGENCY_HOURS * 3_600_000;
    if emergency_at > 0 && emergency_at <= now && now < after {
        let mut args = crate::i18n::args();
        args.set("until", when(after));
        return tr.text("calls-through-emergency", Some(&args));
    }
    match through.filter(|t| t.holds(now)) {
        Some(t) if t.until > 0 => {
            let mut args = crate::i18n::args();
            args.set("until", when(t.until));
            tr.text("calls-expecting-until", Some(&args))
        }
        Some(_) => tr.text("calls-expecting-on", None),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While everything is let through, numbers nobody knows ring as when a call is expected,
    /// until the later of the two ends; stopped or past, what was said of calls alone holds.
    #[test]
    fn letting_everything_through_expects_a_call_too() {
        let now = 1_000_000_000;
        let said = |on: bool, until: i64| Some(Through { pressed: now - 5, on, until });
        assert_eq!(expecting_with(said(false, 0), None, now), said(false, 0), "nothing open: as said");
        let open = Some((now / 1000 - 60, Some(now / 1000 + 600)));
        let table = expecting_with(None, open, now).unwrap();
        assert!(table.holds(now) && !table.holds(now + 600_000), "until its end");
        let over = expecting_with(said(false, 0), open, now).unwrap();
        assert!(over.holds(now) && over.pressed > now - 5, "never hidden by the press the table knows");
        assert!(expecting_with(said(true, now + 3_600_000), open, now).unwrap().holds(now + 1_800_000), "a call expected longer");
        assert!(expecting_with(said(true, now + 1000), open, now).unwrap().holds(now + 60_000));
        assert!(expecting_with(said(true, now + 1000), Some((1, None)), now).unwrap().holds(now + 1_000_000_000), "until stopped");
        assert_eq!(expecting_with(said(false, 0), Some((1, Some(now / 1000 - 1))), now), said(false, 0), "past");
    }

    /// A shared folder's device files, from its listing's entries: the
    /// `.jsonl` files alone, never a hidden one nor a folder so named.
    #[test]
    fn device_files_are_the_listing_s_jsonl_files() {
        let dir = std::env::temp_dir().join(format!("sioul-device-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder.jsonl")).unwrap();
        for name in ["phone-a.jsonl", "notes.txt", ".hidden.jsonl"] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        let names: Vec<String> = device_files(&dir).into_iter().map(|(device, _)| device).collect();
        assert_eq!(names, ["phone-a"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
    use crate::everywhere::Person;

    fn fr() -> Option<&'static Region> {
        phones::region_named("FR")
    }

    #[test]
    fn java_keys_numbers_as_phones_does() {
        let zero = trunk_zero();
        // Numbers lent to fiction only: ARCEP's (01 99 00, 06 39 98), Ofcom's
        // drama ones (020 7946 0xxx, 07700 900xxx), North America's 555-01xx.
        // No country without a trunk prefix (Spain, Italy) lends any: a
        // country code nobody has (999, spare in E.164) reads them as they do,
        // the leading 0 kept as Italy's.
        let spare = Region { code: "XX", calling: "999", trunk: "", international: "00", digits: (9, 10), french: false };
        for (region, numbers) in [
            (phones::region_named("FR"), &["0199001234", "01 99 00 12 34", "+33199001234", "0033199001234", "+330199001234", "0639981234", "0692123456", "0590123456", "0696123456", "0594123456", "112", "15", "3114", "0800112112", "08 00 11 21 12", "+44 20 7946 0018", "0044 20 7946 0018", "+262692123456", "+262 6 39 98 12 34", "tel:+262639981234", "*#06#", "1-555-SIOUL", "639981234", "\u{202a}+33 1 99 00 12 34\u{202c}", "01\u{a0}99\u{202f}00 12 34"][..]),
            (phones::region_named("GB"), &["07700 900123", "020 7946 0018", "+44 20 7946 0018", "0044 7700 900123", "999"][..]),
            (phones::region_named("US"), &["(212) 555-0100", "1 212 555 0100", "011 33 6 39 98 12 34", "911"][..]),
            (Some(&spare), &["639 98 12 34", "0639 98 12 34", "+999 0639 98 12 34", "112"][..]),
        ] {
            let rules = region.map(RegionRules::of);
            let country = region.map_or("none", |r| r.code);
            for number in numbers {
                assert_eq!(incoming_key(number, rules.as_ref(), &zero), phones::key(number, region), "{country}: {number}");
            }
        }
        // The keys the branches give: a trunk 0 dropped, none to drop (the 0 kept), letters as written.
        assert_eq!(phones::key("07700 900123", phones::region_named("GB")), "+447700900123");
        assert_eq!((phones::key("639 98 12 34", Some(&spare)), phones::key("0639 98 12 34", Some(&spare))), ("+999639981234".to_string(), "+9990639981234".to_string()));
        assert_eq!(incoming_key("1-555-SIOUL", None, &zero), "1-555-sioul");
        // No country known: as written, as phones does.
        assert_eq!(incoming_key("06 39 98 12 34", None, &zero), phones::key("06 39 98 12 34", None));
        assert_eq!(incoming_key("+33 05 36 49 12 34", None, &zero), "+33536491234");
        // Every overseas prefix agrees with phones' own reading (Mayotte's 0639 98 is fiction's).
        let rules = RegionRules::of(fr().unwrap());
        for (prefix, calling) in FRENCH_OVERSEAS {
            let number = format!("0{prefix}981234");
            assert_eq!(phones::key(&number, fr()), format!("+{calling}{prefix}981234"), "{number}");
            assert_eq!(incoming_key(&number, Some(&rules), &zero), phones::key(&number, fr()));
        }
    }

    /// A table as Java reads it: Monday 5 October 2026, work 09:00–17:00, then
    /// leisure, the night from 22:00; the usual Calls matrix. The carer and
    /// a blocked number are on the Always through list.
    fn decision_table() -> Table {
        let mut people = People::default();
        people.add(Person { name: "Carer".into(), phones: vec!["01 99 00 00 09".into(), "01 99 00 00 04".into()], ..Person::default() }, fr());
        let blocked = |key: &str| if key == "+33199000004" { attention::Person::Blocked } else { attention::Person::Stranger };
        let work = (ms("2026-10-05T09:00[Europe/Paris]"), ms("2026-10-05T17:00[Europe/Paris]"));
        let leisure = (work.1, ms("2026-10-05T22:00[Europe/Paris]"));
        let sleep = (leisure.1, ms("2026-10-06T07:00[Europe/Paris]"));
        table(Made {
            made: 0,
            region: fr(),
            numbers: vec![
                ("+33199000001".into(), "safe".into()),
                ("+33199000002".into(), "neutral".into()),
                ("+33199000003".into(), "restricted".into()),
                ("+33199000004".into(), "blocked".into()),
            ],
            prefixes: vec![("+3346571*".into(), "blocked".into())],
            always: always_numbers(&people, fr(), &blocked),
            own: Vec::new(),
            expecting: None,
            screening: None,
            frames: vec![
                frame(ms("2026-10-05T00:00[Europe/Paris]"), work.0, "sleep", &["always-stranger"]),
                frame(work.0, work.1, "work", &["safe", "neutral", "restricted", "hidden", "always-stranger"]),
                frame(leisure.0, leisure.1, "leisure", &["safe", "always-stranger"]),
                frame(sleep.0, sleep.1, "sleep", &["always-stranger"]),
            ],
        })
    }

    fn call(number: &str, at: &str) -> Incoming {
        Incoming { number: number.into(), hidden: number.is_empty(), now: ms(&format!("2026-10-05T{at}[Europe/Paris]")), ..Incoming::default() }
    }

    /// A table of version 1, as an older Sioul wrote it (until this one
    /// writes its own): still read, in its own order, strangers and hidden
    /// numbers by their frame's rows, Let every call through before a second call.
    #[test]
    fn who_rings_when_and_what_always_rings() {
        let t = decision_table();
        assert_eq!((t.v, t.screening.is_none()), (1, true));
        let said = |c: &Incoming| {
            let d = decide(Some(&t), c);
            (d.refuse, d.why, d.who)
        };
        // Who × time: the frame's row, as the matrix said it ahead.
        for (number, at, refused, who) in [
            ("01 99 00 00 01", "10:00", false, "safe"),
            ("01 99 00 00 01", "18:00", false, "safe"),
            ("01 99 00 00 01", "23:00", true, "safe"),
            ("01 99 00 00 02", "10:00", false, "neutral"),
            ("01 99 00 00 02", "18:00", true, "neutral"),
            ("+33 1 99 00 00 03", "10:00", false, "restricted"),
            ("0199000003", "18:00", true, "restricted"),
            ("01 99 00 55 55", "10:00", true, "stranger"),
            ("", "10:00", false, "hidden"),
            ("", "18:00", true, "hidden"),
        ] {
            let (refuse, why, w) = said(&call(number, at));
            assert_eq!((refuse, why, w.as_str()), (refused, "matrix", who), "{number} at {at}");
        }
        // Blocked: by its number, or a prefix on a list, at every time, a second call too.
        assert_eq!(said(&call("01 99 00 00 04", "10:00")), (true, "blocked", "blocked".to_string()));
        assert_eq!(said(&call("04 65 71 12 34", "10:00")), (true, "blocked", "blocked".to_string()));
        let again = Incoming { last_call: ms("2026-10-05T09:55[Europe/Paris]"), ..call("01 99 00 00 04", "10:00") };
        assert_eq!(said(&again).1, "blocked");
        // A contact of the phone's only: neutral.
        assert_eq!(said(&Incoming { phone_contact: true, ..call("01 99 00 55 55", "10:00") }), (false, "matrix", "neutral".to_string()));
        assert_eq!(said(&Incoming { phone_contact: true, ..call("01 99 00 55 55", "18:00") }), (true, "matrix", "neutral".to_string()));
        // A second call within 15 minutes rings; after 15, the matrix again; hidden numbers never count.
        let first = ms("2026-10-05T18:00[Europe/Paris]");
        assert_eq!(said(&Incoming { last_call: first, ..call("01 99 00 55 55", "18:10") }).1, "repeat");
        assert_eq!(said(&Incoming { last_call: first, ..call("01 99 00 55 55", "18:16") }), (true, "matrix", "stranger".to_string()));
        assert_eq!(said(&Incoming { last_call: first, ..call("", "18:10") }), (true, "matrix", "hidden".to_string()));
        // The floors: emergency numbers and callbacks, as the table or Android says; the do-not-disturb list.
        for number in ["112", "15", "0 800 112 112", "+33800112112"] {
            assert_eq!(said(&call(number, "23:00")).1, "emergency", "{number}");
        }
        assert_eq!(said(&Incoming { system_emergency: true, ..call("17", "23:00") }).1, "emergency");
        assert_eq!(said(&call("17", "23:00")).0, true, "a short code Android does not call an emergency number: a stranger");
        // Always through: their own row, at night too; blocked beats it (before: the list's floor rang it).
        assert_eq!(said(&call("01 99 00 00 09", "23:00")), (false, "matrix", "always-stranger".to_string()));
        assert_eq!(said(&call("01 99 00 00 04", "23:00")).1, "blocked");
        assert!(t.floors.people.is_empty(), "no floor before the blocked any more");
        // A day after you call an emergency number, every call rings, the blocked too; not after.
        let called = ms("2026-10-05T03:00[Europe/Paris]");
        assert_eq!(said(&Incoming { emergency_at: called, ..call("01 99 00 00 04", "23:00") }).1, "after-emergency");
        assert_eq!(said(&Incoming { emergency_at: called - 86_400_000, ..call("01 99 00 55 55", "23:00") }).1, "matrix");
        // Let every call through: the later press of this phone's and the table's.
        let on = Through { pressed: 10, on: true, until: 0 };
        let mut through = t.clone();
        through.through = Some(on);
        assert_eq!(decide(Some(&through), &call("01 99 00 55 55", "23:00")).why, "through");
        assert_eq!(decide(Some(&through), &call("01 99 00 00 04", "23:00")).why, "blocked", "blocked entirely: never let through");
        let off_here = Through { pressed: 11, on: false, until: 0 };
        assert!(decide(Some(&through), &Incoming { local: Some(off_here), ..call("01 99 00 55 55", "23:00") }).refuse, "turned off on the phone after");
        let ended = Through { pressed: 12, on: true, until: ms("2026-10-05T22:30[Europe/Paris]") };
        assert!(decide(Some(&t), &Incoming { local: Some(ended), ..call("01 99 00 55 55", "23:00") }).refuse, "an hour that ended");
        // Nothing to decide from: it rings.
        assert_eq!(decide(None, &call("01 99 00 55 55", "23:00")).why, "no-table");
        assert_eq!(said(&Incoming { now: ms("2026-10-06T08:00[Europe/Paris]"), ..call("01 99 00 55 55", "23:00") }), (false, "no-frame", "stranger".to_string()));
        assert_eq!(said(&Incoming { outgoing: true, ..call("112", "23:00") }).1, "outgoing");
    }

    /// The table of version 2 these tests decide from: `decision_table`'s
    /// people and frames, the screening as usual (numbers nobody knows to
    /// voicemail at all hours, hidden numbers ringing in work and admin hours),
    /// a fiction number for ARCEP's roots for machines, 02 61 91, and 089,
    /// which the plan never lets be a caller ID.
    fn screening_table() -> Table {
        let base = decision_table();
        let part = screening::TablePart { automated_prefixes: vec!["026191".into()], impossible_prefixes: vec!["089".into()], ..screening::TablePart::of(&screening::Screening::default(), &screening::Numbers::default(), "2026-10-05".parse().unwrap()) };
        Table { v: VERSION, through: None, screening: Some(part), ..base }
    }

    /// Every case of the screening apart (the overrides' part 2, and its
    /// review): what always rings, the blocked, what the screening keeps out
    /// whatever else, the people you know by the matrix, then everyone else by
    /// the screening, never opened by do-not-disturb or any frame of the people
    /// you know, and never ringing where your contacts' row declines but while
    /// you expect a call; a missing or outdated table rings.
    #[test]
    fn the_screening_decides_numbers_nobody_knows_apart() {
        let t = screening_table();
        let decided = |table: &Table, c: &Incoming| {
            let d = decide(Some(table), c);
            (d.refuse, d.why, d.who)
        };
        let said = |c: &Incoming| decided(&t, c);
        let stranger = "01 99 00 55 55";
        let (automated, impossible, other) = ("02 61 91 12 34", "08 99 12 34 56", "05 36 49 12 34");
        // What always rings: an emergency number, its callback, the day after you call one (the blocked too).
        for number in ["112", "15", "0 800 112 112"] {
            assert_eq!(said(&call(number, "23:00")).1, "emergency", "{number}");
        }
        let called_112 = ms("2026-10-05T03:00[Europe/Paris]");
        for number in ["01 99 00 00 04", stranger, automated, impossible, ""] {
            assert_eq!(said(&Incoming { emergency_at: called_112, ..call(number, "23:00") }).1, "after-emergency", "{number}");
        }
        // The blocked: refused, a second call too, Expecting a call too.
        let blocked = call("01 99 00 00 04", "10:00");
        assert_eq!(said(&blocked), (true, "blocked", "blocked".to_string()));
        assert_eq!(said(&Incoming { last_call: ms("2026-10-05T09:55[Europe/Paris]"), ..blocked.clone() }).1, "blocked");
        let expecting = Table { expecting: Some(Through { pressed: 10, on: true, until: 0 }), ..t.clone() };
        assert_eq!(decided(&expecting, &blocked).1, "blocked");
        // A second call within 15 minutes rings, whoever it is but the blocked and what the screening keeps out
        // whatever else (an automated caller here); never a hidden number.
        let first = ms("2026-10-05T18:00[Europe/Paris]");
        assert_eq!(said(&Incoming { last_call: first, ..call(stranger, "18:10") }), (false, "repeat", "stranger".to_string()));
        assert_eq!(said(&Incoming { last_call: first, ..call(automated, "18:10") }), (true, "automated", "stranger".to_string()));
        assert_eq!(said(&Incoming { last_call: first, ..call("", "18:10") }), (true, "screening", "hidden".to_string()));
        // The people you know: by the matrix's frame, the screening never asked. Always through rings at night.
        assert_eq!(said(&call("01 99 00 00 09", "23:00")), (false, "matrix", "always-stranger".to_string()));
        assert_eq!(said(&call("01 99 00 00 01", "10:00")), (false, "matrix", "safe".to_string()));
        assert_eq!(said(&call("01 99 00 00 01", "23:00")), (true, "matrix", "safe".to_string()));
        assert_eq!(said(&call("01 99 00 00 02", "18:00")), (true, "matrix", "neutral".to_string()));
        // A contact of the phone's only: your contacts' row.
        assert_eq!(said(&Incoming { phone_contact: true, ..call(stranger, "10:00") }), (false, "matrix", "neutral".to_string()));
        assert_eq!(said(&Incoming { phone_contact: true, ..call(stranger, "18:00") }), (true, "matrix", "neutral".to_string()));
        // A number you called in the last 14 days counts as your contacts do (at night too as they do); past 14 days, nobody.
        let lately = Incoming { called: ms("2026-10-02T12:00[Europe/Paris]"), ..call(stranger, "10:00") };
        let d = decide(Some(&t), &lately);
        assert_eq!((d.refuse, d.why, d.who.as_str(), d.called), (false, "matrix", "neutral", true));
        assert_eq!(said(&Incoming { now: ms("2026-10-05T23:00[Europe/Paris]"), ..lately.clone() }), (true, "matrix", "neutral".to_string()));
        assert_eq!(said(&Incoming { called: ms("2026-09-20T12:00[Europe/Paris]"), ..lately.clone() }).1, "screening");
        let no_called = Table { screening: t.screening.clone().map(|s| screening::TablePart { called_days: 0, ..s }), ..t.clone() };
        assert_eq!(decided(&no_called, &lately).1, "screening", "switched off: nobody");
        // Declined by your contacts' row, only Expecting a call lets it ring (review of part 2, F3): neither the
        // screening off, nor its rule letting them ring, nor its hours resting under do-not-disturb at work.
        let night = Incoming { now: ms("2026-10-05T23:00[Europe/Paris]"), ..lately.clone() };
        let with = |part: &dyn Fn(screening::TablePart) -> screening::TablePart| Table { screening: t.screening.clone().map(part), ..t.clone() };
        assert_eq!(decided(&expecting, &night), (false, "expecting", "neutral".to_string()));
        assert_eq!(decided(&with(&|s| screening::TablePart { on: false, ..s }), &night), (true, "matrix", "neutral".to_string()));
        assert_eq!(decided(&with(&|s| screening::TablePart { unknown: screening::Rule::Ring, ..s }), &night), (true, "matrix", "neutral".to_string()));
        let mut held_at_work = with(&|s| screening::TablePart { hours: screening::Hours::OutsideWork, ..s });
        for f in held_at_work.frames.iter_mut().filter(|f| f.column == "work") {
            f.column = "dnd".into();
            f.ring.insert("neutral".into(), false);
        }
        assert_eq!(decided(&held_at_work, &lately), (true, "matrix", "neutral".to_string()), "as your contacts, no further");
        assert_eq!(decided(&held_at_work, &Incoming { phone_contact: true, ..call(stranger, "10:00") }), (true, "matrix", "neutral".to_string()), "a contact: their row alone");
        assert_eq!(decided(&held_at_work, &call(stranger, "10:00")), (true, "matrix", "stranger".to_string()), "nobody known: no further either");
        let machine = Incoming { called: lately.called, ..call(automated, "10:00") };
        assert_eq!(said(&machine), (false, "matrix", "neutral".to_string()));
        assert_eq!(said(&Incoming { now: night.now, ..machine.clone() }), (true, "matrix", "neutral".to_string()));
        assert_eq!(said(&Incoming { verified: "failed".into(), ..lately.clone() }).1, "matrix");
        // Numbers nobody knows: to voicemail at all hours, as usual.
        for at in ["03:00", "10:00", "18:00", "23:00"] {
            assert_eq!(said(&call(stranger, at)), (true, "screening", "stranger".to_string()), "{at}");
        }
        // An automated caller, a number that cannot be a caller's, a failed verification: voicemail, whatever else.
        assert_eq!(said(&call(automated, "10:00")).1, "automated");
        assert_eq!(said(&call(impossible, "10:00")).1, "impossible", "089 is never a caller ID");
        let failed = Incoming { verified: "failed".into(), ..call(other, "10:00") };
        assert_eq!(said(&failed), (true, "unverified", "stranger".to_string()));
        // 089 stays out whatever the network says: the plan never lets it be a caller ID.
        assert_eq!(said(&Incoming { verified: "passed".into(), ..call(impossible, "10:00") }).1, "impossible");
        // A failed verification on someone you know: they ring as the matrix says; the line says the network could not verify.
        let known_failed = decide(Some(&t), &Incoming { verified: "failed".into(), ..call("01 99 00 00 01", "10:00") });
        assert_eq!((known_failed.refuse, known_failed.why), (false, "matrix"));
        // Each kind may go as any number nobody knows instead: ringing where your contacts may.
        let lenient = Table { screening: t.screening.clone().map(|s| screening::TablePart { automated: Spam::Unknown, impossible: Spam::Unknown, unverified: Spam::Unknown, unknown: screening::Rule::Ring, ..s }), ..t.clone() };
        for c in [call(automated, "10:00"), call(impossible, "10:00"), failed.clone()] {
            assert_eq!(decided(&lenient, &c), (false, "screening", "stranger".to_string()));
        }
        assert_eq!(decided(&lenient, &call(automated, "23:00")), (true, "matrix", "stranger".to_string()));
        // A hidden number at each hour: ringing in work and admin hours as usual, else voicemail; as you set it.
        for (at, rings) in [("03:00", false), ("10:00", true), ("18:00", false), ("23:00", false)] {
            assert_eq!(said(&call("", at)), (!rings, "screening", "hidden".to_string()), "{at}");
        }
        let held = Table { screening: t.screening.clone().map(|s| screening::TablePart { hidden: screening::Rule::Voicemail, ..s }), ..t.clone() };
        assert!(decided(&held, &call("", "10:00")).0, "voicemail at all hours, as set");
        let open = Table { screening: t.screening.clone().map(|s| screening::TablePart { hidden: screening::Rule::Ring, ..s }), ..t.clone() };
        assert!(!decided(&open, &call("", "10:00")).0);
        assert_eq!(decided(&open, &call("", "23:00")), (true, "matrix", "hidden".to_string()), "never where your contacts wait");
        // Expecting a call: numbers nobody knows and hidden numbers ring; never the blocked, an automated caller,
        // a number that cannot be a caller's or a failed verification; and never the people you know beyond their row.
        for c in [call(stranger, "23:00"), call("", "23:00")] {
            assert_eq!(decided(&expecting, &c).1, "expecting");
        }
        for (c, why) in [(call(automated, "23:00"), "automated"), (call(impossible, "23:00"), "impossible"), (Incoming { now: ms("2026-10-05T23:00[Europe/Paris]"), ..failed.clone() }, "unverified")] {
            assert_eq!(decided(&expecting, &c), (true, why, "stranger".to_string()));
        }
        assert_eq!(decided(&expecting, &call("01 99 00 00 02", "23:00")), (true, "matrix", "neutral".to_string()), "Expecting a call is for numbers nobody knows");
        // This phone's own press, later than your devices', turns it off; one that ended, too.
        assert!(decide(Some(&expecting), &Incoming { local: Some(Through { pressed: 11, on: false, until: 0 }), ..call(stranger, "23:00") }).refuse);
        assert!(decide(Some(&t), &Incoming { local: Some(Through { pressed: 12, on: true, until: ms("2026-10-05T22:30[Europe/Paris]") }), ..call(stranger, "23:00") }).refuse);
        // The screening off: every number nobody knows rings where your contacts may, machines too; the blocked never.
        let off = Table { screening: t.screening.clone().map(|s| screening::TablePart { on: false, ..s }), ..t.clone() };
        for c in [call(stranger, "10:00"), call(automated, "10:00"), call("", "10:00")] {
            assert_eq!(decided(&off, &c).1, "screening-off");
        }
        for c in [call(stranger, "23:00"), call(automated, "23:00"), call("", "18:00")] {
            assert_eq!(decided(&off, &c).1, "matrix", "where your contacts wait");
        }
        assert_eq!(decided(&off, &blocked).1, "blocked");
        // Only outside your work and admin hours: in them, numbers nobody knows and hidden numbers ring; what it
        // keeps out whatever else stays out (review of part 2, F4).
        let outside = Table { screening: t.screening.clone().map(|s| screening::TablePart { hours: screening::Hours::OutsideWork, ..s }), ..t.clone() };
        assert_eq!(decided(&outside, &call(stranger, "10:00")).1, "work-hours");
        assert_eq!(decided(&outside, &call(automated, "10:00")).1, "automated");
        assert_eq!(decided(&outside, &call(stranger, "18:00")), (true, "screening", "stranger".to_string()));
        // Do-not-disturb, or any frame of the people you know (Reachable to come), never opens the screening: a
        // frame where everyone you know rings changes nothing; one where nobody you know rings (do-not-disturb)
        // lets no number nobody knows ring.
        for ringing in [&[][..], &ROWS[..]] {
            let mut moved = t.clone();
            for f in &mut moved.frames {
                f.column = "dnd".into();
                for row in ROWS {
                    f.ring.insert(row.to_string(), ringing.contains(&row));
                }
            }
            for (number, at) in [(stranger, "10:00"), (stranger, "23:00"), ("", "10:00"), ("", "18:00"), (automated, "10:00"), (impossible, "23:00")] {
                let expected = if ringing.is_empty() { true } else { said(&call(number, at)).0 };
                assert_eq!(decided(&moved, &call(number, at)).0, expected, "{number} at {at}, known ringing: {}", !ringing.is_empty());
            }
        }
        // Nothing to decide from: it rings. No table; past the frames, everyone but the blocked.
        assert_eq!(decide(None, &call(automated, "23:00")).why, "no-table");
        let tomorrow = |number: &str| Incoming { now: ms("2026-10-06T08:00[Europe/Paris]"), ..call(number, "00:00") };
        for number in [stranger, automated, "01 99 00 00 01", ""] {
            assert_eq!(said(&tomorrow(number)).1, "no-frame", "{number}");
        }
        assert_eq!(said(&tomorrow("01 99 00 00 04")).1, "blocked");
        assert_eq!(said(&Incoming { outgoing: true, ..call(automated, "23:00") }).1, "outgoing");
    }

    /// Decided on `table`: refused or not, why, the row.
    fn decided_on(table: &Table, c: &Incoming) -> (bool, &'static str, String) {
        let d = decide(Some(table), c);
        (d.refuse, d.why, d.who)
    }

    /// `screening_table` with its screening changed.
    fn screening_with(change: &dyn Fn(screening::TablePart) -> screening::TablePart) -> Table {
        let t = screening_table();
        Table { screening: t.screening.clone().map(change), ..t }
    }

    /// The work frame of `table` under do-not-disturb (a focus session): the
    /// people you know held, Always through ringing, work's hours kept.
    fn focus_at_work(mut table: Table) -> Table {
        for f in table.frames.iter_mut().filter(|f| f.column == "work") {
            f.column = "dnd".into();
            for row in ROWS {
                f.ring.insert(row.to_string(), row.starts_with("always-"));
            }
        }
        table
    }

    /// The review of part 2 (19 October 2026), F3: a number nobody knows, a
    /// hidden number or a number called lately never rings by the screening's
    /// own openings (off, resting in work hours, a rule letting it ring) where
    /// your contacts' row declines: under do-not-disturb, in leisure here, at
    /// night. Expecting a call is the one exception.
    #[test]
    fn nobody_unknown_rings_where_your_contacts_wait() {
        let stranger = "01 99 00 55 55";
        // As usual, hidden numbers ring in work hours; in a focus session at work, where your contacts wait, not.
        let usual = screening_table();
        assert_eq!(decided_on(&usual, &call("", "10:00")), (false, "screening", "hidden".to_string()));
        assert_eq!(decided_on(&focus_at_work(usual.clone()), &call("", "10:00")), (true, "matrix", "hidden".to_string()));
        // Resting in work hours: never under do-not-disturb.
        let resting = screening_with(&|s| screening::TablePart { hours: screening::Hours::OutsideWork, ..s });
        assert_eq!(decided_on(&resting, &call(stranger, "10:00")), (false, "work-hours", "stranger".to_string()));
        assert_eq!(decided_on(&focus_at_work(resting.clone()), &call(stranger, "10:00")), (true, "matrix", "stranger".to_string()));
        // Off: where your contacts ring only.
        let off = screening_with(&|s| screening::TablePart { on: false, ..s });
        assert_eq!(decided_on(&off, &call(stranger, "10:00")), (false, "screening-off", "stranger".to_string()));
        for at in ["18:00", "23:00", "03:00"] {
            assert_eq!(decided_on(&off, &call(stranger, at)), (true, "matrix", "stranger".to_string()), "{at}");
        }
        // Letting such numbers ring: where your contacts ring only.
        let ring = screening_with(&|s| screening::TablePart { unknown: screening::Rule::Ring, hidden: screening::Rule::Ring, ..s });
        for number in [stranger, ""] {
            assert!(!decided_on(&ring, &call(number, "10:00")).0, "{number:?}");
            for at in ["18:00", "23:00"] {
                assert_eq!(decided_on(&ring, &call(number, at)).1, "matrix", "{number:?} at {at}");
            }
        }
        // A number called lately: as your contacts, no further.
        let lately = Incoming { called: ms("2026-10-02T12:00[Europe/Paris]"), ..call(stranger, "10:00") };
        assert_eq!(decided_on(&focus_at_work(resting.clone()), &lately), (true, "matrix", "neutral".to_string()));
        assert_eq!(decided_on(&off, &Incoming { now: ms("2026-10-05T23:00[Europe/Paris]"), ..lately.clone() }), (true, "matrix", "neutral".to_string()));
        // Expecting a call opens beyond them: numbers nobody knows, hidden numbers, numbers called lately.
        let expecting = Table { expecting: Some(Through { pressed: 10, on: true, until: 0 }), ..focus_at_work(screening_table()) };
        for c in [call(stranger, "10:00"), call("", "10:00"), lately.clone(), call(stranger, "23:00"), call("", "18:00")] {
            assert_eq!(decided_on(&expecting, &c).1, "expecting", "{c:?}");
        }
    }

    /// F8: a number called lately keeps the failed-verification check where
    /// only Expecting a call would let it ring: a spoofed caller ID of a number
    /// you called stays out, as the same spoof from a number nobody knows does.
    /// Where your contacts ring, it rings whatever its verification; a machine's
    /// root you called exists, you called it.
    #[test]
    fn a_number_called_lately_keeps_the_failed_verification_check() {
        let expecting = Table { expecting: Some(Through { pressed: 10, on: true, until: 0 }), ..screening_table() };
        let lately = |number: &str, at: &str, verified: &str| Incoming { called: ms("2026-10-03T12:00[Europe/Paris]"), verified: verified.into(), ..call(number, at) };
        assert_eq!(decided_on(&expecting, &lately("01 99 00 55 55", "23:00", "failed")), (true, "unverified", "neutral".to_string()));
        assert_eq!(decided_on(&expecting, &Incoming { verified: "failed".into(), ..call("01 99 00 55 55", "23:00") }), (true, "unverified", "stranger".to_string()));
        assert_eq!(decided_on(&expecting, &lately("01 99 00 55 55", "23:00", "")), (false, "expecting", "neutral".to_string()));
        assert_eq!(decided_on(&expecting, &lately("01 99 00 55 55", "10:00", "failed")), (false, "matrix", "neutral".to_string()));
        assert_eq!(decided_on(&screening_table(), &lately("01 99 00 55 55", "23:00", "failed")), (true, "matrix", "neutral".to_string()));
        assert_eq!(decided_on(&expecting, &lately("02 61 91 12 34", "23:00", "")), (false, "expecting", "neutral".to_string()));
    }

    /// F4 (decided after the review): "only outside work and
    /// admin hours" rests for numbers nobody knows and hidden numbers only;
    /// automated callers, numbers never shown as a caller's (089) and failed
    /// verifications stay screened at all hours, unless set to go as other
    /// numbers nobody knows.
    #[test]
    fn the_hours_rest_for_numbers_nobody_knows_only() {
        let resting = screening_with(&|s| screening::TablePart { hours: screening::Hours::OutsideWork, ..s });
        let said = |table: &Table, c: &Incoming| decided_on(table, c).1;
        assert_eq!(said(&resting, &call("01 99 00 55 55", "10:00")), "work-hours");
        assert_eq!(said(&resting, &call("", "10:00")), "work-hours");
        assert_eq!(decided_on(&resting, &call("02 61 91 12 34", "10:00")), (true, "automated", "stranger".to_string()));
        assert_eq!(decided_on(&resting, &call("08 99 12 34 56", "10:00")), (true, "impossible", "stranger".to_string()));
        assert_eq!(decided_on(&resting, &Incoming { verified: "failed".into(), ..call("05 36 49 12 34", "10:00") }), (true, "unverified", "stranger".to_string()));
        let lenient = screening_with(&|s| screening::TablePart { hours: screening::Hours::OutsideWork, automated: Spam::Unknown, ..s });
        assert_eq!(decided_on(&lenient, &call("02 61 91 12 34", "10:00")), (false, "work-hours", "stranger".to_string()));
    }

    /// F7 (decided after the review): a second call within 15
    /// minutes rings for the people you know and for numbers nobody knows,
    /// never for an automated caller, a failed verification or 089 while their
    /// kind goes to voicemail.
    #[test]
    fn a_second_call_is_no_floor_for_spam() {
        let t = screening_table();
        let again = |number: &str, verified: &str| Incoming { last_call: ms("2026-10-05T02:55[Europe/Paris]"), verified: verified.into(), ..call(number, "03:00") };
        assert_eq!(decided_on(&t, &again("02 61 91 12 34", "")), (true, "automated", "stranger".to_string()));
        assert_eq!(decided_on(&t, &again("08 99 12 34 56", "")), (true, "impossible", "stranger".to_string()));
        assert_eq!(decided_on(&t, &again("05 36 49 12 34", "failed")), (true, "unverified", "stranger".to_string()));
        assert_eq!(decided_on(&t, &again("01 99 00 55 55", "")), (false, "repeat", "stranger".to_string()));
        assert_eq!(decided_on(&t, &again("01 99 00 00 02", "failed")), (false, "repeat", "neutral".to_string()), "someone you know");
        let lenient = screening_with(&|s| screening::TablePart { automated: Spam::Unknown, ..s });
        assert_eq!(decided_on(&lenient, &again("02 61 91 12 34", "")).1, "repeat");
        let off = screening_with(&|s| screening::TablePart { on: false, ..s });
        assert_eq!(decided_on(&off, &again("02 61 91 12 34", "")).1, "repeat");
    }

    /// R1 (the re-check of part 2): a number called lately whose
    /// verification failed calling a second time is no second call that
    /// rings: as your contacts' row says, and while you expect a call kept
    /// out; with its verification unsaid, a second call as before.
    #[test]
    fn a_borrowed_number_called_lately_gets_no_second_call() {
        let lately = |at: &str, verified: &str| Incoming { called: ms("2026-10-03T12:00[Europe/Paris]"), last_call: ms(&format!("2026-10-05T{at}[Europe/Paris]")) - 5 * 60_000, verified: verified.into(), ..call("01 99 00 55 55", at) };
        let t = screening_table();
        assert_eq!(decided_on(&t, &lately("23:00", "failed")), (true, "matrix", "neutral".to_string()));
        let expecting = Table { expecting: Some(Through { pressed: 10, on: true, until: 0 }), ..t.clone() };
        assert_eq!(decided_on(&expecting, &lately("23:00", "failed")), (true, "unverified", "neutral".to_string()));
        assert_eq!(decided_on(&t, &lately("10:00", "failed")), (false, "matrix", "neutral".to_string()), "where your contacts ring");
        assert_eq!(decided_on(&t, &lately("23:00", "")), (false, "repeat", "neutral".to_string()));
        // A phone contact with a failed verification keeps the second call, as the people you know do.
        let contact = Incoming { phone_contact: true, called: 0, ..lately("23:00", "failed") };
        assert_eq!(decided_on(&t, &contact).1, "repeat");
    }

    /// F1: the snapshot of blocks ARCEP had attributed to nobody (a block
    /// attributed since may hold a new line) never declines more than a number
    /// nobody knows: it rings while you expect a call and when such numbers
    /// ring. 089, which the plan never lets be a caller ID, stays out.
    #[test]
    fn the_snapshot_never_declines_more_than_nobody_knows() {
        let snapshot = "03 53 01 12 34";
        let numbers = screening::Numbers::built_in();
        assert!(numbers.group.iter().any(|g| g.kind == "unattributed" && g.prefixes.iter().any(|p| "0353011234".starts_with(p.as_str()))), "a fiction block attributed to nobody in the snapshot");
        let part = |s: screening::Screening| screening::TablePart::of(&s, &numbers, "2026-10-20".parse().unwrap());
        let t = Table { screening: Some(part(screening::Screening::default())), ..screening_table() };
        assert_eq!(decided_on(&t, &call(snapshot, "10:00")), (true, "screening", "stranger".to_string()));
        let expecting = Table { expecting: Some(Through { pressed: 10, on: true, until: 0 }), ..t.clone() };
        assert_eq!(decided_on(&expecting, &call(snapshot, "10:00")), (false, "expecting", "stranger".to_string()));
        assert_eq!(decided_on(&expecting, &call("08 99 12 34 56", "10:00")), (true, "impossible", "stranger".to_string()));
        let ring = Table { screening: Some(part(screening::Screening { unknown: screening::Rule::Ring, ..screening::Screening::default() })), ..screening_table() };
        assert_eq!(decided_on(&ring, &call(snapshot, "10:00")), (false, "screening", "stranger".to_string()));
    }

    #[test]
    fn frames_follow_the_day_and_its_change_of_hour() {
        use crate::needs::{Days, Needs};
        let config: crate::config::Config = toml::from_str(
            &["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| format!("[[window]]\nday = \"{d}\"\nstart = \"09:00\"\nend = \"17:00\"\n\n")).collect::<String>(),
        )
        .unwrap();
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let clock = Clock::new(&config, crate::quiet::Overrides::default(), needs, Days::default(), Vec::new());
        let attention = Attention::usual();
        let none = Layers::default();
        let from = at("2026-10-05T00:00[Europe/Paris]");
        let until = at("2026-10-06T00:00[Europe/Paris]");
        let frames = frames(&attention, &clock, &none, &from, &until);
        // From midnight to midnight, end to end.
        assert_eq!(frames.first().unwrap().from, from.timestamp().as_millisecond());
        assert_eq!(frames.last().unwrap().until, until.timestamp().as_millisecond());
        assert!(frames.windows(2).all(|w| w[0].until == w[1].from), "{frames:?}");
        let table = Table { frames, ..table(Made { made: 0, region: fr(), numbers: Vec::new(), prefixes: Vec::new(), always: Vec::new(), own: Vec::new(), expecting: None, screening: Some(screening::TablePart::of(&screening::Screening::default(), &screening::Numbers::default(), from.date())), frames: Vec::new() }) };
        let at_ = |time: &str| table.frame_at(ms(&format!("2026-10-05T{time}[Europe/Paris]"))).unwrap();
        // The usual Calls matrix: safe all but sleep and the pause; neutral work, admin, leisure and meals; restricted
        // work. Numbers nobody knows and hidden numbers are the screening's: no row of theirs in a frame. Work's hours said.
        for (time, column, hours, ringing) in [
            ("03:00", "sleep", false, vec![]),
            ("08:00", "meals", false, vec!["safe", "neutral"]),
            ("10:00", "work", true, vec!["safe", "neutral", "restricted"]),
            ("12:30", "meals", false, vec!["safe", "neutral"]),
            ("14:10", "sleep", false, vec![]),
            ("18:00", "leisure", false, vec!["safe", "neutral"]),
            ("22:30", "sleep", false, vec![]),
        ] {
            let f = at_(time);
            assert_eq!((f.column.as_str(), f.hours), (column, hours), "{time}");
            let rings: Vec<&str> = ["safe", "neutral", "restricted"].into_iter().filter(|r| f.ring[*r]).collect();
            assert_eq!(rings, ringing, "{time}");
            assert!(f.ring["always-stranger"], "Always through rings at any time: {time}");
            assert!(!f.ring.contains_key("stranger") && !f.ring.contains_key("hidden"), "the screening's, apart: {time}");
        }
        // The layers (Q11): do-not-disturb's switch from 18:00 to 19:00 sends the safe to voicemail, Always through rings;
        // a slot of time for you holds no call.
        let (dnd_from, dnd_until) = (at("2026-10-05T18:00[Europe/Paris]").timestamp().as_second(), at("2026-10-05T19:00[Europe/Paris]").timestamp().as_second());
        let layers = Layers { slots: vec![(dnd_until + 600, dnd_until + 1800)], dnd: Some((dnd_from, Some(dnd_until))), reachable: None, dnd_busy: false };
        let table = Table { frames: super::frames(&attention, &clock, &layers, &from, &until), ..table.clone() };
        let at_ = |time: &str| table.frame_at(ms(&format!("2026-10-05T{time}[Europe/Paris]"))).unwrap();
        assert_eq!((at_("18:30").column.as_str(), at_("18:30").ring["safe"], at_("18:30").ring["always-safe"]), ("dnd", false, true));
        assert_eq!((at_("17:30").column.as_str(), at_("17:30").ring["safe"]), ("leisure", true));
        assert_eq!((at_("19:15").column.as_str(), at_("19:15").ring["safe"]), ("slot", true));
        // A layer over work keeps work's hours: the screening's hours are the time's, never do-not-disturb's.
        let morning = Layers { slots: Vec::new(), dnd: Some((at("2026-10-05T10:00[Europe/Paris]").timestamp().as_second(), None)), reachable: None, dnd_busy: false };
        let table_dnd = Table { frames: super::frames(&attention, &clock, &morning, &from, &until), ..table.clone() };
        let f = table_dnd.frame_at(ms("2026-10-05T10:30[Europe/Paris]")).unwrap();
        assert_eq!((f.column.as_str(), f.hours, f.ring["safe"]), ("dnd", true, false));
        // Reachable (part 3) from 21:00 to waking: the people you know ring, at night too, a frame cut at its edges.
        let evening = Layers { reachable: Some((at("2026-10-05T21:00[Europe/Paris]").timestamp().as_second(), Some(at("2026-10-06T07:00[Europe/Paris]").timestamp().as_second()))), ..Layers::default() };
        let table_open = Table { frames: super::frames(&attention, &clock, &evening, &from, &until), ..table.clone() };
        let f = table_open.frame_at(ms("2026-10-05T23:30[Europe/Paris]")).unwrap();
        assert_eq!(f.column, "reachable");
        assert!(["safe", "neutral", "restricted"].iter().all(|row| f.ring[*row]), "{f:?}");
        assert_eq!(table_open.frame_at(ms("2026-10-05T20:30[Europe/Paris]")).unwrap().column, "leisure");
        // Free time as cells: the safe ring in it, the others not; "Nothing at all", only Always through.
        let free = crate::quiet::Overrides { free_since: Some(at("2026-10-05T10:00[Europe/Paris]").timestamp().as_second()), free_nothing: Some(true), ..crate::quiet::Overrides::default() };
        let clock_free = Clock::new(&config, free, Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }, Days::default(), Vec::new());
        let table = Table { frames: super::frames(&attention, &clock_free, &none, &from, &until), ..table.clone() };
        let f = table.frame_at(ms("2026-10-05T11:00[Europe/Paris]")).unwrap();
        assert_eq!((f.column.as_str(), f.ring["safe"], f.ring["always-neutral"]), ("free", false, true));
        // The night the clocks go back (25 October 2026): no gap, no overlap, 25 hours that day.
        let from = at("2026-10-25T00:00[Europe/Paris]");
        let until = at("2026-10-26T00:00[Europe/Paris]");
        let frames = super::frames(&attention, &clock, &none, &from, &until);
        assert!(frames.windows(2).all(|w| w[0].until == w[1].from));
        assert_eq!(frames.last().unwrap().until - frames.first().unwrap().from, 25 * 3_600_000);
        // In the pause: the pause's column to the end, nobody ringing but Always through and your
        // people, whose calls ring at every time as Sioul ships it (20 November 2026).
        let paused = crate::quiet::Overrides { paused_since: Some(from.timestamp().as_second()), ..crate::quiet::Overrides::default() };
        let clock = Clock::new(&config, paused, Needs::default(), Days::default(), Vec::new());
        let frames = super::frames(&attention, &clock, &none, &from, &until);
        assert!(frames.iter().all(|f| f.column == "pause" && f.ring.iter().all(|(row, r)| *r == (row.starts_with("always-") || row == "people"))), "{frames:?}");
        assert_eq!(frames.last().unwrap().until, until.timestamp().as_millisecond());
    }

    #[test]
    fn numbers_shown_as_people_write_them() {
        assert_eq!(shown_number("+33199001234", fr()), "01 99 00 12 34");
        assert_eq!(shown_number("+262692123456", fr()), "06 92 12 34 56");
        assert_eq!(shown_number("+442079460018", fr()), "+442079460018");
        assert_eq!(shown_number("112", fr()), "112");
        assert_eq!(shown_number("+442079460018", phones::region_named("GB")), "02079460018");
        assert_eq!(shown_number("+33199001234", None), "+33199001234");
    }

    #[test]
    fn the_floors_hold_emergency_numbers_and_the_list_s_people() {
        let keys = emergency_keys(fr());
        for number in ["112", "15", "114", "3114", "+33800112112", "999", "911", "988"] {
            assert!(keys.iter().any(|k| k == number), "{number} in {keys:?}");
        }
        let mut people = People::default();
        people.add(Person { name: "Alice".into(), phones: vec!["01 99 00 00 01".into(), "3114".into()], ..Person::default() }, fr());
        assert_eq!(people_keys(&people, fr()), vec!["+33199000001".to_string()], "a short code is nobody's");
        assert_eq!(always_numbers(&people, fr(), &|_| attention::Person::Neutral), vec![("+33199000001".to_string(), "always-neutral".to_string())]);
        assert!(always_numbers(&people, fr(), &|_| attention::Person::Blocked).is_empty(), "blocked beats Always through");
        // 0639 is Mayotte's plan: its own country code, as phones reads it.
        assert_eq!(phones::key("06 39 98 00 01", fr()), "+262639980001");
    }

    /// The rows a frame of version 1 said, as an older Sioul wrote them.
    const ROWS_V1: [&str; 9] = ["safe", "neutral", "restricted", "stranger", "hidden", "always-safe", "always-neutral", "always-restricted", "always-stranger"];

    /// A frame with version 1's rows (version 2 reads its known rows alone), work's hours by its column.
    fn frame(from: i64, until: i64, column: &str, ringing: &[&str]) -> Frame {
        Frame { from, until, column: column.into(), hours: matches!(column, "work" | "admin"), ring: ROWS_V1.iter().map(|r| (r.to_string(), ringing.contains(r))).collect() }
    }

    /// Decision 16 of 18 October 2026: a person's own row decides their
    /// calls before their list's, by each of their numbers ("own-0"), never
    /// for a blocked number nor one on Always through; the frames say it as
    /// the matrix reads it (`frames_with`). No name in the table.
    #[test]
    fn a_person_s_own_row_rings_before_their_list() {
        use crate::needs::{Days, Needs};
        let config: crate::config::Config = toml::from_str(&["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| format!("[[window]]\nday = \"{d}\"\nstart = \"09:00\"\nend = \"17:00\"\n\n")).collect::<String>()).unwrap();
        let clock = Clock::new(&config, crate::quiet::Overrides::default(), Needs { meals_on: true, sleep_on: true, ..Needs::default() }, Days::default(), Vec::new());
        let mut attention = Attention::usual();
        let id = attention::person_row("contact:card-2");
        attention.set_source(&id, attention::Column::Work, Level::Later).unwrap();
        let own = [OwnRow { row: "own-0".into(), ids: vec![id.clone()], who: Who::Neutral, circle: false }];
        let frames = frames_with(&attention, &clock, &Layers::default(), &at("2026-10-05T00:00[Europe/Paris]"), &at("2026-10-06T00:00[Europe/Paris]"), &own);
        let work = frames.iter().find(|f| f.column == "work").unwrap();
        assert_eq!((work.ring["neutral"], work.ring["own-0"]), (true, false), "their row holds them at work, their list would ring");
        // Reachable over the work morning: they ring, their own row as their list (review of part 6, F1).
        let morning = (at("2026-10-05T09:00[Europe/Paris]").timestamp().as_second(), Some(at("2026-10-05T12:00[Europe/Paris]").timestamp().as_second()));
        let reachable = frames_with(&attention, &clock, &Layers { reachable: Some(morning), ..Layers::default() }, &at("2026-10-05T00:00[Europe/Paris]"), &at("2026-10-06T00:00[Europe/Paris]"), &own);
        let lifted = reachable.iter().find(|f| f.column == "reachable").unwrap();
        assert!(lifted.ring["own-0"] && lifted.ring["neutral"], "{lifted:?}");
        let mut people = People::default();
        people.add(Person { name: "Alice".into(), phones: vec!["01 99 00 00 01".into()], ..Person::default() }, fr());
        let table = table(Made {
            made: 0,
            region: fr(),
            numbers: vec![("+33199000002".into(), "neutral".into()), ("+33199000004".into(), "blocked".into()), ("+33199000001".into(), "safe".into())],
            prefixes: Vec::new(),
            always: always_numbers(&people, fr(), &|_| attention::Person::Safe),
            own: vec![("+33199000002".into(), "own-0".into()), ("+33199000004".into(), "own-0".into()), ("+33199000001".into(), "own-0".into())],
            expecting: None,
            screening: Some(screening::TablePart::of(&screening::Screening::default(), &screening::Numbers::built_in(), "2026-10-05".parse().unwrap())),
            frames: frames.clone(),
        });
        assert_eq!(table.own.keys().collect::<Vec<_>>(), ["+33199000002"], "never a blocked number, nor one on Always through");
        let call = |number: &str| decide(Some(&table), &Incoming { number: number.into(), now: work.from + 1, ..Incoming::default() });
        let held = call("01 99 00 00 02");
        assert!(held.refuse && held.why == "own", "{held:?}");
        assert!(call("01 99 00 00 04").refuse && call("01 99 00 00 04").why == "blocked");
        // Their list's row in a frame that has no row of theirs (an older table).
        let older = Table { frames: frames.iter().map(|f| Frame { ring: f.ring.iter().filter(|(k, _)| !k.starts_with("own-")).map(|(k, v)| (k.clone(), *v)).collect(), ..f.clone() }).collect(), ..table.clone() };
        assert!(!decide(Some(&older), &Incoming { number: "01 99 00 00 02".into(), now: work.from + 1, ..Incoming::default() }).refuse);
        assert!(!serde_json::to_string(&table).unwrap().contains("card-2"), "no card, no name in the table");
    }

    /// Review of part 6, F2 to F4: the table's own rows number by number, as
    /// a text from that number reads them: a card's numbers each judged by
    /// their own list; a blocked one dropping only itself; two cards, or a
    /// card and a number's row, on one number read in the listener's order;
    /// the same table whatever the order things were read in.
    #[test]
    fn the_own_rows_are_made_number_by_number() {
        use crate::porch::{Book, SenderList, Senders};
        let card = |uid: &str, phones: &[&str]| crate::contacts::Contact { uid: uid.into(), key: format!("/books/{uid}.vcf"), name: uid.into(), phones: phones.iter().map(|p| crate::contacts::Labeled { label: String::new(), value: p.to_string() }).collect(), ..Default::default() };
        let contacts = vec![card("a", &["01 99 00 00 21", "01 99 00 00 22", "01 99 00 00 23"]), card("b", &["01 99 00 00 23"]), card("c", &["01 99 00 00 24"])];
        let senders = Senders {
            safe: SenderList::parse("tel:+33199000021"),
            restricted: SenderList::parse("tel:+33199000022"),
            blocked: SenderList::parse("tel:+33199000024"),
            contacts: std::sync::Arc::new(Book::of(&contacts, fr())),
            ..Senders::default()
        };
        let mut attention = Attention::usual();
        for id in ["person.contact:a", "person.contact:b", "person.contact:c", "person.tel:+33199000023"] {
            attention.set_source(id, attention::Column::Work, Level::Later).unwrap();
        }
        let (numbers, rows) = own_rows(&attention, &senders);
        let row_of = |key: &str| numbers.iter().find(|(k, _)| k == key).map(|(_, r)| rows.iter().find(|o| &o.row == r).unwrap().clone());
        let safe = row_of("+33199000021").unwrap();
        let restricted = row_of("+33199000022").unwrap();
        assert_eq!((safe.who, restricted.who), (Who::Safe, Who::Restricted), "each number by its own list");
        assert_ne!(safe.row, restricted.row);
        assert_eq!(row_of("+33199000023").unwrap().ids, ["person.contact:a", "person.contact:b", "person.tel:+33199000023"], "the listener's order: the cards', then the number's");
        assert!(row_of("+33199000024").is_none(), "a blocked number drops itself alone");
        assert_eq!(own_rows(&attention, &senders), (numbers, rows), "the same table each time");
    }

    #[test]
    fn the_table_says_what_java_needs_and_nothing_twice() {
        let mut people = People::default();
        people.add(Person { name: "Alice".into(), phones: vec!["01 99 00 00 01".into()], ..Person::default() }, fr());
        let made = |at: i64| Made {
            made: at,
            region: fr(),
            numbers: vec![("+262639980002".into(), "safe".into()), ("+33199001234".into(), "blocked".into()), ("+33199009999".into(), "stranger".into()), (String::new(), "safe".into())],
            prefixes: vec![("+33465711*".into(), "blocked".into()), ("+3346571*".into(), "safe".into()), ("+334657112*".into(), "neutral".into()), ("*".into(), "blocked".into())],
            always: always_numbers(&people, fr(), &|_| attention::Person::Safe),
            own: Vec::new(),
            expecting: Some(Through { pressed: 5, on: true, until: 0 }),
            screening: Some(screening::TablePart::of(&screening::Screening::default(), &screening::Numbers::built_in(), "2026-10-20".parse().unwrap())),
            frames: vec![frame(0, 1_000, "work", &["safe", "neutral", "restricted", "hidden"]), frame(1_000, 2_000, "sleep", &[])],
        };
        let table = table(made(42));
        assert_eq!(table.v, VERSION);
        assert_eq!(table.numbers.len(), 3, "strangers and empty keys are not written: {:?}", table.numbers);
        assert_eq!((table.numbers["+33199001234"].as_str(), table.numbers["+33199000001"].as_str()), ("blocked", "always-safe"));
        // Prefixes without their star, the longest first; a bare star is nothing.
        assert_eq!(table.prefixes.iter().map(|p| (p.prefix.as_str(), p.who.as_str())).collect::<Vec<_>>(), [("+334657112", "neutral"), ("+33465711", "blocked"), ("+3346571", "safe")]);
        assert!(table.floors.people.is_empty());
        assert!(table.floors.emergency.contains(&"+33800112112".to_string()));
        assert_eq!(table.region.as_ref().map(|r| (r.calling.as_str(), r.trunk.as_str(), r.digits)), Some(("33", "0", [10, 10])));
        assert_eq!(table.region.as_ref().unwrap().overseas.get("692").map(String::as_str), Some("262"));
        assert!(table.trunk_zero.contains(&"33".to_string()) && !table.trunk_zero.contains(&"39".to_string()));
        assert_eq!((table.repeat_minutes, table.emergency_hours, table.phone_contacts.as_str()), (15, 24, "neutral"));
        // Made at another time but saying the same: the same content, not written again.
        assert_eq!(content(&table), content(&self::table(made(43))));
        // As Java reads it: the keys it looks for.
        let json: serde_json::Value = serde_json::from_str(&serde_json::to_string(&table).unwrap()).unwrap();
        for key in ["v", "made", "region", "trunk_zero", "numbers", "prefixes", "phone_contacts", "floors", "expecting", "screening", "frames", "repeat_minutes", "emergency_hours"] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert!(json.get("through").is_none(), "version 2 says Expecting a call");
        assert_eq!((json["frames"][0]["hours"].as_bool(), json["frames"][1]["hours"].as_bool()), (Some(true), Some(false)));
        assert_eq!(json["frames"][1]["column"], "sleep");
        assert_eq!(json["expecting"]["on"], true);
        let s = &json["screening"];
        assert_eq!((s["on"].as_bool(), s["hours"].as_str(), s["unknown"].as_str(), s["hidden"].as_str(), s["automated"].as_str(), s["called_days"].as_i64()), (Some(true), Some("always"), Some("voicemail"), Some("work"), Some("voicemail"), Some(14)));
        assert!(s["automated_prefixes"].as_array().unwrap().iter().any(|p| p == "0162") && s["impossible_prefixes"].as_array().unwrap().iter().any(|p| p == "089"));
        // An older Sioul's table: version 1, Let every call through.
        let older = self::table(Made { screening: None, ..made(42) });
        assert_eq!((older.v, older.through.is_some(), older.expecting.is_none()), (1, true, true));
        // Written whole, read back the same.
        let dir = std::env::temp_dir().join(format!("sioul-calls-table-{}", std::process::id()));
        let path = dir.join(TABLE);
        write(&path, &table).unwrap();
        let back: Table = read_json(&path).unwrap();
        assert_eq!(back, table);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_latest_press_anywhere_lets_calls_through() {
        let mut switch = Switch::default();
        assert_eq!(through_of(&switch), None);
        // The computer: every call for an hour.
        let stamp = press(&mut switch, "desk", true, 1_000 + 3_600_000, 1_000);
        assert_eq!(stamp, 1_000);
        let t = through_of(&switch).unwrap();
        assert!(t.holds(2_000) && !t.holds(1_000 + 3_600_000));
        // The phone's clock is behind: its "off" still comes after the press it knew of.
        let stamp = press(&mut switch, "phone", false, 0, 500);
        assert_eq!(stamp, 1_001);
        assert!(!through_of(&switch).unwrap().holds(2_000));
        // Until turned off.
        press(&mut switch, "desk", true, 0, 9_000);
        assert!(through_of(&switch).unwrap().holds(i64::MAX - 1));
        // The DND part of the device's table is untouched; the calls part reads back.
        assert!(switch.device["desk"].pressed == 0 && !switch.device["desk"].on);
        let text = toml::to_string(&switch).unwrap();
        assert!(text.contains("[device.desk.calls]"), "{text}");
        let back: Switch = toml::from_str(&text).unwrap();
        assert_eq!(through_of(&back), through_of(&switch));
    }

    #[test]
    fn the_phone_s_own_press_is_carried_once_with_its_own_time() {
        let mut switch = Switch::default();
        // The phone's notification pressed at 10:00; the computer turned it off at 10:30.
        let local = Through { pressed: 36_000_000, on: true, until: 36_000_000 + 3_600_000 };
        press(&mut switch, "desk", false, 0, 37_800_000);
        assert!(merge_local(&mut switch, "phone", &local));
        assert!(!merge_local(&mut switch, "phone", &local), "once");
        // Carried with its own time: the later "off" still holds.
        let held = through_of(&switch).unwrap();
        assert!(!held.on && held.pressed == 37_800_000);
        // A press after it, from the phone again: it holds.
        let later = Through { pressed: 38_000_000, on: true, until: 0 };
        assert!(merge_local(&mut switch, "phone", &later));
        assert!(through_of(&switch).unwrap().holds(40_000_000));
        // Which device screens: said in its part.
        assert!(!screens_anywhere(&switch));
        assert!(set_screens(&mut switch, "phone", true) && !set_screens(&mut switch, "phone", true));
        assert!(screens_anywhere(&switch));
    }

    fn held(at: i64, key: &str, who: &str, column: &str) -> Held {
        Held { at, key: key.into(), number: key.into(), hidden: key.is_empty(), who: if key.is_empty() { "hidden".into() } else { who.into() }, column: column.into(), why: "matrix".into(), ..Held::default() }
    }

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    fn ms(text: &str) -> i64 {
        at(text).timestamp().as_millisecond()
    }

    /// The phones' histories on the Porch: a missed call and the calls of
    /// yours that did not reach them, one row per phone, person, kind and
    /// day, each time said ("also at"), never a count; a short call's doubt
    /// said; gone once you spoke with them after, either way, or once
    /// dismissed; never a call you spoke in, nor one older than two weeks.
    #[test]
    fn the_histories_say_what_was_missed_and_what_did_not_reach_them() {
        let now = at("2026-11-04T16:00[Europe/Paris]");
        let row = |time: &str, kind: i32, seconds: i64, number: &str| {
            let logged = Logged { device: "phone-1".into(), ..Logged::of(&HistoryRow { at: ms(&format!("2026-11-04T{time}[Europe/Paris]")), seconds, kind, number: number.into(), presentation: 1 }, fr()).unwrap() };
            let contact = (logged.key == "+33465716325").then(|| crate::tasks::ContactRef { name: "Marc Duval".into(), uri: "sioul:contact/marc".into() });
            Call::of(&logged, contact, crate::notices::State::default())
        };
        let marc = "04 65 71 63 25";
        let calls = vec![
            row("09:12", 3, 0, marc),
            row("09:40", 3, 0, marc),
            row("11:05", 2, 38, "01 99 00 12 34"),
            row("12:00", 2, 0, "01 99 00 12 34"),
            row("12:30", 1, 600, "04 65 71 30 52"),
            Call { at: ms("2026-10-01T09:00[Europe/Paris]"), ..row("09:00", 3, 0, "04 65 71 80 00") },
        ];
        let tr = Translator::new("en");
        let (none, all, here) = (|_: &str| None, |_: &Held| true, |_: &str| PhoneWords::default());
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &here };
        let said: Vec<(String, String, &str)> = history_lines(&calls, 90, &l).into_iter().map(|line| (line.who, line.what, line.kind)).collect();
        assert_eq!(
            said,
            [
                ("Marc Duval".to_string(), "Missed call at 09:12, also at 09:40".to_string(), "missed"),
                ("01 99 00 12 34".to_string(), "Your call at 11:05 lasted 0:38: their voicemail, perhaps, also at 12:00".to_string(), "unreached"),
            ]
        );
        // Spoken with after: gone by itself; dismissed: gone.
        let mut later = calls.clone();
        later.push(row("15:00", 1, 120, marc));
        assert!(history_lines(&later, 90, &l).iter().all(|line| line.who != "Marc Duval"));
        let mut dismissed = calls.clone();
        dismissed[0].state.mark = crate::notices::Mark::Dismissed;
        dismissed[1].state.mark = crate::notices::Mark::Dismissed;
        assert!(history_lines(&dismissed, 90, &l).iter().all(|line| line.who != "Marc Duval"));
        // In French.
        let tr = Translator::new("fr");
        let l = Lister { tr: &tr, ..l };
        assert_eq!(history_lines(&calls[..2], 90, &l)[0].what, "Appel manqué à 09:12, aussi à 09:40");
    }

    #[test]
    fn the_list_says_who_called_when_calmly() {
        let now = at("2026-10-07T10:00[Europe/Paris]");
        let calls = vec![
            held(ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep"),
            held(ms("2026-10-07T06:21[Europe/Paris]"), "+33199001234", "stranger", "sleep"),
            held(ms("2026-10-07T07:00[Europe/Paris]"), "", "hidden", "sleep"),
            held(ms("2026-10-06T23:10[Europe/Paris]"), "+262639980002", "neutral", "sleep"),
            held(ms("2026-10-07T09:30[Europe/Paris]"), "+33199005555", "blocked", "work"),
            held(ms("2026-10-05T12:30[Europe/Paris]"), "+33199007777", "stranger", "meals"),
            held(ms("2026-10-05T12:31[Europe/Paris]"), "+33199007777", "stranger", "meals"),
            held(ms("2026-10-05T12:40[Europe/Paris]"), "+33199007777", "stranger", "meals"),
        ];
        let names = |key: &str| (key == "+262639980002").then(|| "Dr Martin's office".to_string());
        let all = |_: &Held| true;
        let here = |_: &str| PhoneWords::default();
        for (language, expected) in [
            (
                "en",
                [
                    "Monday 5 October, during a meal, a number not in your contacts called three times, the last at 12:40.",
                    "Yesterday, while you slept, Dr Martin's office called at 23:10.",
                    "While you slept, a number not in your contacts called twice, at 06:10 and 06:21.",
                    "While you slept, a hidden number called at 07:00.",
                ],
            ),
            (
                "fr",
                [
                    "Lundi 5 octobre, pendant un repas, un numéro absent de vos contacts a appelé trois fois, la dernière à 12:40.",
                    "Hier, pendant votre sommeil, Dr Martin's office a appelé à 23:10.",
                    "Pendant votre sommeil, un numéro absent de vos contacts a appelé deux fois, à 06:10 et à 06:21.",
                    "Pendant votre sommeil, un numéro masqué a appelé à 07:00.",
                ],
            ),
        ] {
            let tr = Translator::new(language);
            let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &names, shows: &all, phone: &here };
            let lines = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
            assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), expected, "{language}");
            // Never the blocked.
            assert!(lines.iter().all(|l| !l.dial.contains("5555")));
            // The doubt said, never "no message".
            assert!(lines.iter().all(|l| !l.doubt.is_empty()));
        }
        let tr = Translator::new("en");
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &names, shows: &all, phone: &here };
        let lines_en = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
        let stranger = &lines_en[2];
        assert_eq!((stranger.number.as_str(), stranger.dial.as_str(), stranger.known, stranger.hidden), ("01 99 00 12 34", "+33199001234", false, false));
        assert_eq!(stranger.doubt, "They may have left a message.");
        assert_eq!(stranger.why, "Numbers not in your contacts go to voicemail while you slept.");
        assert_eq!(stranger.ids.len(), 2);
        let hidden = &lines_en[3];
        assert!(hidden.hidden && hidden.number.is_empty() && hidden.dial.is_empty());
        assert!(lines_en[1].known);
        assert_eq!(lines_en[1].why, "Calls from your contacts go to voicemail while you slept.");
        // Someone Always through, declined (their row as their own, which held them then): said as their own row.
        let always = [held(ms("2026-10-07T06:40[Europe/Paris]"), "+262639980002", "always-neutral", "sleep")];
        assert_eq!(lines(&always, &Seen::default(), &BTreeMap::new(), &l)[0].why, "Calls from your contacts go to voicemail while you slept.");
        // Seen: gone; the others stay.
        let mut seen = Seen::default();
        seen.add(&stranger.ids, now.timestamp().as_millisecond());
        assert_eq!(lines(&calls, &seen, &BTreeMap::new(), &l).len(), 3);
        // Shown only when their callers may reach you now.
        let contacts_only = |h: &Held| h.who == "neutral";
        let l2 = Lister { shows: &contacts_only, ..l };
        assert_eq!(lines(&calls, &Seen::default(), &BTreeMap::new(), &l2).len(), 1);
        // A voicemail linked: said, and no doubt.
        let mut messages = BTreeMap::new();
        messages.insert(stranger.ids[1].clone(), Message { text: message_words(&tr, Some(42)), path: "/mail/1".into(), sound: Some(0) });
        let with = lines(&calls, &Seen::default(), &messages, &l);
        assert_eq!(with[2].message.as_ref().map(|m| m.text.as_str()), Some("They left a message (0:42)."));
        assert!(with[2].doubt.is_empty());
    }

    #[test]
    fn old_calls_leave_the_list_and_seen_ids_are_forgotten_with_them() {
        let now = at("2026-10-30T10:00[Europe/Paris]");
        let calls = vec![held(ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep")];
        let tr = Translator::new("en");
        let all = |_: &Held| true;
        let none = |_: &str| None;
        let here = |_: &str| PhoneWords::default();
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &here };
        assert!(lines(&calls, &Seen::default(), &BTreeMap::new(), &l).is_empty(), "past two weeks");
        let mut seen = Seen::default();
        seen.add(&["1000-+33199001234".to_string(), format!("{}-x", now.timestamp().as_millisecond())], now.timestamp().as_millisecond());
        assert_eq!(seen.seen.len(), 1);
    }

    #[test]
    fn the_held_file_reads_whatever_java_left_in_it() {
        let dir = std::env::temp_dir().join(format!("sioul-calls-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(HELD);
        std::fs::write(&path, "{\"at\":2000,\"key\":\"+33199001234\",\"number\":\"0199001234\",\"hidden\":false,\"presentation\":1,\"who\":\"stranger\",\"name\":\"\",\"column\":\"sleep\",\"why\":\"matrix\",\"verified\":\"\",\"later\":1}\n{\"at\":1000,\"key\":\"\",\"hidden\":true,\"who\":\"hidden\"}\n{\"at\":30").unwrap();
        let held = read_held(&path);
        assert_eq!(held.iter().map(|h| h.at).collect::<Vec<_>>(), vec![1000, 2000], "oldest first, the half line passed over");
        assert_eq!(held[0].id(), "1000-hidden");
        assert_eq!(held[1].id(), "2000-+33199001234");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A call is an object of its own: each line of a phone's history, and a
    /// call its screening declined, which no history holds; a call screened
    /// and let ring is its history's line, with what the screening noted.
    /// Each by its address (the phone, its start, its way; never a number),
    /// named in words, found by either address.
    #[test]
    fn a_call_is_an_object_with_an_address() {
        let fr = crate::phones::region_named("FR");
        let at = 1_793_000_000_000;
        let row = |at: i64, seconds: i64, kind: i32| Logged { device: "phone-1".into(), ..Logged::of(&HistoryRow { at, seconds, kind, number: "01 99 00 12 34".into(), presentation: 1 }, fr).unwrap() };
        let history = vec![row(at, 0, 3), row(at + 600_000, 95, 2), row(at + 900_000, 30, 2)];
        let held = vec![
            // The same missed call, screened and let ring a moment before its history's start.
            Held { device: "phone-1".into(), at: at - 300, key: "+33199001234".into(), rang: true, who: "neutral".into(), why: "matrix".into(), ..Held::default() },
            // A call the screening declined: no history holds it.
            Held { device: "phone-1".into(), at: at + 3_600_000, hidden: true, who: "hidden".into(), column: "sleep".into(), ..Held::default() },
        ];
        let objects = objects_of(&held, &history);
        assert_eq!(objects.len(), 4);
        // A repeat caller: declined at 10:00, a second call at 10:01 rang and nobody answered. Two
        // calls: the declined one its own, the one that rang its history's line (the nearest).
        let ten = at + 7_200_000;
        let repeat = objects_of(
            &[
                Held { device: "phone-1".into(), at: ten, key: "+33199001234".into(), who: "stranger".into(), column: "work".into(), ..Held::default() },
                Held { device: "phone-1".into(), at: ten + 60_000 - 200, key: "+33199001234".into(), rang: true, who: "stranger".into(), why: "repeat".into(), ..Held::default() },
            ],
            &[row(ten + 60_000, 0, 3)],
        );
        assert_eq!(repeat.len(), 2, "{repeat:?}");
        assert!(repeat[0].declined() && repeat[0].at == ten && repeat[0].address == address("phone-1", ten, false));
        assert!(repeat[1].kind == "missed" && repeat[1].screened.as_ref().is_some_and(|h| h.rang) && !repeat[1].declined());
        assert_eq!(object_title(&Translator::new("en"), &repeat[1], None, fr, 90), "Missed call from 01 99 00 12 34");
        assert_eq!(objects[0].address, format!("sioul:call/phone-1:{at}-in"));
        assert!(objects[0].screened.as_ref().is_some_and(|h| h.rang) && objects[0].kind == "missed" && !objects[0].declined());
        assert_eq!(objects[1].address, format!("sioul:call/phone-1:{}-out", at + 600_000));
        assert!(objects[3].declined() && objects[3].kind == "declined" && objects[3].hidden);
        assert!(objects.iter().all(|o| !o.address.contains('+') && crate::links::kind_of(&o.address) == crate::links::Kind::Call));
        assert_eq!(crate::links::call_parts(&objects[1].address), Some(("phone-1".to_string(), at + 600_000, true)));
        let tr = Translator::new("en");
        let titles: Vec<String> = objects.iter().enumerate().map(|(i, o)| object_title(&tr, o, (i == 0).then_some("Noa Linden"), fr, 90)).collect();
        assert_eq!(titles, ["Missed call from Noa Linden", "Call to 01 99 00 12 34", "Call to 01 99 00 12 34, not answered", "Call from a hidden number, sent to voicemail"]);
        let fr_titles = Translator::new("fr");
        assert!(object_title(&fr_titles, &objects[3], None, fr, 90).starts_with("Appel envoyé sur la messagerie"));
        // Found by its address in the phones' files, the screened one by its own start too.
        let root = scratch("objects");
        carry_into(&own_file(&root, LOG, "phone-1"), &held, fr, at + 3_700_000).unwrap();
        let rows: Vec<HistoryRow> = [(at, 0, 3), (at + 600_000, 95, 2)].iter().map(|&(at, seconds, kind)| HistoryRow { at, seconds, kind, number: "01 99 00 12 34".into(), presentation: 1 }).collect();
        carry_history(&own_file(&root, HISTORY_FOLDER, "phone-1"), &rows, fr, &|_| false, at + 3_700_000).unwrap();
        let found = |uri: &str| object(&root, uri, &|_| false, at + 3_700_000).map(|o| o.address);
        assert_eq!(found(&objects[1].address), Some(objects[1].address.clone()));
        assert_eq!(found(&address("phone-1", at - 300, false)), Some(objects[0].address.clone()), "the screening's own start");
        assert_eq!(found(&address("phone-2", at, false)), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-calls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A call that rang, or was declined, on a phone (`device`).
    fn call_on(device: &str, at: i64, key: &str, who: &str, column: &str, why: &str, rang: bool) -> Held {
        Held { device: device.into(), rang, why: why.into(), ..held(at, key, who, column) }
    }

    /// The line a phone's log keeps: what Java wrote, less the number as the
    /// network gave it and its presentation, every empty field left out; a
    /// line of Java's from before calls that rang were logged was declined.
    #[test]
    fn a_logged_line_reads_back() {
        let java: Held = serde_json::from_str(r#"{"at":1791346200000,"key":"+33199001234","number":"01 99 00 12 34","hidden":false,"presentation":1,"who":"stranger","name":"","column":"sleep","why":"matrix","verified":""}"#).unwrap();
        assert!(!java.rang, "declined, as every line was before");
        let logged = java.logged(fr());
        assert_eq!(serde_json::to_string(&logged).unwrap(), r#"{"at":1791346200000,"key":"+33199001234","who":"stranger","column":"sleep","why":"matrix","rang":false}"#);
        assert_eq!(logged.id(), java.id());
        // Java had no table to key it with: keyed as the country writes numbers.
        let unkeyed = Held { key: String::new(), why: "no-table".into(), rang: true, ..java.clone() };
        assert_eq!(unkeyed.logged(fr()).key, "+33199001234");
        // A hidden number keeps no key; a name and a verification are kept.
        let hidden = Held { at: 5, hidden: true, who: "hidden".into(), why: "matrix".into(), ..Held::default() }.logged(fr());
        assert_eq!(serde_json::to_string(&hidden).unwrap(), r#"{"at":5,"hidden":true,"who":"hidden","why":"matrix","rang":false}"#);
        let named = Held { name: "Cabinet du Dr Martin".into(), verified: "passed".into(), ..java }.logged(fr());
        let back: Held = serde_json::from_str(&serde_json::to_string(&named).unwrap()).unwrap();
        assert_eq!((back.name.as_str(), back.verified.as_str(), back.number.as_str()), ("Cabinet du Dr Martin", "passed", ""));
    }

    /// The lines Java writes (android/jvm-checks/LogCheck.java, where
    /// SIOUL_CALLS_SAMPLE says), read as Java's file is read here: declined; a second call that
    /// rang, its time of day said; hidden; no table, keyed here. Skipped
    /// without the sample.
    #[test]
    fn java_s_lines_read_here() {
        let Some(sample) = std::env::var_os("SIOUL_CALLS_SAMPLE") else { return };
        let calls = read_held(Path::new(&sample));
        assert_eq!(
            calls.iter().map(|h| (h.rang, h.why.as_str(), h.column.as_str(), h.hidden)).collect::<Vec<_>>(),
            [(false, "matrix", "sleep", false), (true, "repeat", "sleep", false), (false, "matrix", "sleep", true), (true, "no-table", "", false), (false, "screening", "work", false), (true, "matrix", "work", false)]
        );
        assert_eq!((calls[0].key.as_str(), calls[0].who.as_str()), ("+33199001234", "stranger"));
        // A table of version 2's: the screening's refusal, and a number called lately said so.
        assert_eq!((calls[4].who.as_str(), calls[4].called, calls[5].who.as_str(), calls[5].called), ("stranger", false, "neutral", true));
        assert_eq!(calls[3].logged(fr()).key, "+33465710042");
        assert_eq!(calls[0].logged(fr()).number, "", "the number as given stays on the phone");
    }

    /// Every phone's log read together, each call with its phone, oldest
    /// first; never a blocked caller's, never one past the month.
    #[test]
    fn every_phone_s_log_is_read() {
        let root = scratch("logs");
        let now = ms("2026-10-07T10:00[Europe/Paris]");
        let write = |device: &str, lines: &[Held]| {
            let text: String = lines.iter().map(|h| serde_json::to_string(&h.logged(fr())).unwrap() + "\n").collect();
            std::fs::create_dir_all(root.join(LOG)).unwrap();
            std::fs::write(own_file(&root, LOG, device), text).unwrap();
        };
        write("phone-a", &[held(ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep"), held(ms("2026-10-07T09:00[Europe/Paris]"), "+33199005555", "blocked", "work")]);
        write("phone-b", &[held(ms("2026-10-07T06:00[Europe/Paris]"), "+33465710042", "safe", "sleep"), held(ms("2026-09-01T09:00[Europe/Paris]"), "+33465710042", "safe", "work")]);
        std::fs::write(root.join(LOG).join(".phone-c.jsonl.lock"), "").unwrap();
        let calls = read_logs(&root, now);
        assert_eq!(calls.iter().map(|h| (h.device.as_str(), h.key.as_str())).collect::<Vec<_>>(), [("phone-b", "+33465710042"), ("phone-a", "+33199001234")]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The phones a device knows (`known`: id, name, number as Sioul keys it,
    /// "" none), whose calls it lists (`calling`).
    fn phones_of(here: &str, this_is_a_phone: bool, known: &[(&str, &str, &str)], calling: &[&str]) -> Phones {
        Phones {
            here: here.into(),
            this_is_a_phone,
            known: known.iter().map(|(id, name, number)| Phone { id: (*id).into(), name: (*name).into(), number: (*number).into() }).collect(),
            calling: calling.iter().map(|d| (*d).to_string()).collect(),
            region: fr(),
        }
    }

    /// While a single phone shares its calls, on the phone that screened, a
    /// line says "called at"; on another device, which phone: "your phone",
    /// "your other phone" on a phone, or its name when several phones are
    /// among your devices; never its number, though known.
    #[test]
    fn the_list_names_the_phone_elsewhere() {
        let now = at("2026-10-07T10:00[Europe/Paris]");
        let calls = vec![call_on("phone-a", ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep", "matrix", false)];
        let none = |_: &str| None;
        let all = |_: &Held| true;
        let one = [("phone-a", "A12", "+33199001234")];
        let two = [("phone-a", "A12", "+33199001234"), ("phone-b", "B7", "")];
        for (language, own, computer, other, named) in [
            (
                "en",
                "While you slept, a number not in your contacts called at 06:10.",
                "While you slept, a number not in your contacts called your phone at 06:10.",
                "While you slept, a number not in your contacts called your other phone at 06:10.",
                "While you slept, a number not in your contacts called your phone (A12) at 06:10.",
            ),
            (
                "fr",
                "Pendant votre sommeil, un numéro absent de vos contacts a appelé à 06:10.",
                "Pendant votre sommeil, un numéro absent de vos contacts a appelé votre téléphone à 06:10.",
                "Pendant votre sommeil, un numéro absent de vos contacts a appelé votre autre téléphone à 06:10.",
                "Pendant votre sommeil, un numéro absent de vos contacts a appelé votre téléphone (A12) à 06:10.",
            ),
        ] {
            let tr = Translator::new(language);
            // One phone shares its calls (its number known all the same): nothing more than before numbers were said.
            let said = |here: &str, known: &[(&str, &str, &str)], phone: bool| {
                let phones = phones_of(here, phone, known, &["phone-a"]);
                let words = |device: &str| phone_words(&tr, device, &phones);
                let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &words };
                lines(&calls, &Seen::default(), &BTreeMap::new(), &l)[0].text.clone()
            };
            assert_eq!(said("phone-a", &one, true), own, "{language}: on the phone that screened");
            assert_eq!(said("desk", &one, false), computer, "{language}: on a computer");
            assert_eq!(said("desk", &[], false), computer, "{language}: without the devices' list");
            assert_eq!(said("phone-b", &two, true), other, "{language}: on the other phone");
            assert_eq!(said("desk", &two, false), named, "{language}: two phones, from a computer");
        }
    }

    /// A call that rang is never a line of its own; after declined calls of
    /// the same number the same day, it is said under their line; never for
    /// a hidden number. A message left after it goes with the line.
    #[test]
    fn a_call_that_rang_is_never_listed_but_said() {
        let now = at("2026-10-07T10:00[Europe/Paris]");
        let calls = vec![
            call_on("phone-a", ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep", "matrix", false),
            call_on("phone-a", ms("2026-10-07T06:40[Europe/Paris]"), "+33199001234", "stranger", "sleep", "matrix", false),
            call_on("phone-a", ms("2026-10-07T06:48[Europe/Paris]"), "+33199001234", "stranger", "sleep", "repeat", true),
            call_on("phone-a", ms("2026-10-07T07:00[Europe/Paris]"), "", "hidden", "sleep", "matrix", false),
            call_on("phone-a", ms("2026-10-07T07:05[Europe/Paris]"), "", "hidden", "sleep", "repeat", true),
            call_on("phone-a", ms("2026-10-07T09:15[Europe/Paris]"), "+33465710042", "safe", "work", "matrix", true),
        ];
        let none = |_: &str| None;
        let all = |_: &Held| true;
        let here = |_: &str| PhoneWords::default();
        for (language, first, again) in [
            ("en", "While you slept, a number not in your contacts called twice, at 06:10 and 06:40.", "The same number called again at 06:48, and that call rang."),
            ("fr", "Pendant votre sommeil, un numéro absent de vos contacts a appelé deux fois, à 06:10 et à 06:40.", "Le même numéro a rappelé à 06:48, et cet appel a sonné."),
        ] {
            let tr = Translator::new(language);
            let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &here };
            let said = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
            assert_eq!(said.len(), 2, "{language}: the stranger's and the hidden number's; never a call that rang");
            assert_eq!((said[0].text.as_str(), said[0].again.as_str()), (first, again), "{language}");
            assert_eq!(said[1].again, "", "{language}: two hidden calls cannot be told apart");
        }
        // The message left after the call that rang goes with the line.
        let tr = Translator::new("en");
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &here };
        let mut messages = BTreeMap::new();
        messages.insert(calls[2].id(), Message { text: message_words(&tr, Some(12)), path: "/mail/2".into(), sound: Some(0) });
        let said = lines(&calls, &Seen::default(), &messages, &l);
        assert_eq!((said[0].message.as_ref().map(|m| m.text.as_str()), said[0].doubt.as_str()), (Some("They left a message (0:12)."), ""));
        // The next day's call that rang is no longer said under that line.
        let later = [calls[0].clone(), call_on("phone-a", ms("2026-10-08T08:00[Europe/Paris]"), "+33199001234", "stranger", "work", "matrix", true)];
        let tomorrow = at("2026-10-08T10:00[Europe/Paris]");
        let l = Lister { now: &tomorrow, ..l };
        assert_eq!(lines(&later, &Seen::default(), &BTreeMap::new(), &l)[0].again, "");
    }

    /// Seen on one device, seen on all: each device's own log, every
    /// device's read together; Undo takes out this device's own line only.
    /// The phone's file from before Seen was shared becomes a line of its own log.
    #[test]
    fn seen_anywhere_is_seen_everywhere() {
        let root = scratch("seen");
        let a = "1791346200000-+33199001234".to_string();
        let b = "1791349200000-hidden".to_string();
        let pressed = mark_seen(&root, "desk", std::slice::from_ref(&a), 1_000).unwrap();
        mark_seen(&root, "phone-a", &[a.clone(), b.clone()], 2_000).unwrap();
        assert_eq!(read_seen(&root).seen, [a.clone(), b.clone()].into());
        // Undo on the desk: the phone's Seen stays.
        assert!(unmark_seen(&root, "desk", pressed).unwrap());
        assert!(!unmark_seen(&root, "desk", pressed).unwrap(), "once");
        assert_eq!(read_seen(&root).seen, [a.clone(), b.clone()].into());
        assert!(unmark_seen(&root, "phone-a", 2_000).unwrap());
        assert!(read_seen(&root).seen.is_empty());
        // The older file, this phone's alone: a line of its own log, then gone.
        std::fs::write(root.join(SEEN), "seen = [\"1791346200000-+33199001234\"]\n").unwrap();
        adopt_older_seen(&root, "phone-a", 3_000).unwrap();
        assert!(!root.join(SEEN).exists());
        assert_eq!(read_seen(&root).seen, [a].into());
        adopt_older_seen(&root, "phone-a", 4_000).unwrap();
        assert_eq!(std::fs::read_to_string(own_file(&root, SEEN_LOG, "phone-a")).unwrap().lines().count(), 1, "nothing twice");
        // One that does not read is never taken for an empty one, nor removed.
        for broken in [&b"seen = [\"17913462"[..], &b"seen = [\"\xff\"]\n"[..]] {
            std::fs::write(root.join(SEEN), broken).unwrap();
            assert!(adopt_older_seen(&root, "phone-a", 5_000).is_err());
            assert_eq!(std::fs::read(root.join(SEEN)).unwrap(), broken);
        }
        std::fs::remove_file(root.join(SEEN)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(own_file(&root, SEEN_LOG, "phone-a")).unwrap().permissions().mode() & 0o777, 0o600, "yours alone");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A person's calls of the month on their sheet: newest first, rang or
    /// declined, why a call rang when its row alone would not say it, the
    /// phone named only when several share their calls; never a blocked
    /// caller's, nothing past the month.
    #[test]
    fn a_person_s_calls_of_the_month() {
        let now = at("2026-10-07T10:30[Europe/Paris]");
        let calls = vec![
            call_on("phone-a", ms("2026-09-01T09:00[Europe/Paris]"), "+262639980002", "neutral", "work", "matrix", true),
            call_on("phone-a", ms("2026-10-06T23:10[Europe/Paris]"), "+262639980002", "neutral", "sleep", "matrix", false),
            call_on("phone-a", ms("2026-10-07T06:48[Europe/Paris]"), "+262639980002", "neutral", "sleep", "repeat", true),
            call_on("phone-a", ms("2026-10-07T08:00[Europe/Paris]"), "+33199005555", "blocked", "work", "blocked", false),
            call_on("phone-a", ms("2026-10-07T10:05[Europe/Paris]"), "+262639980002", "neutral", "work", "matrix", true),
        ];
        let keys: BTreeSet<String> = ["+262639980002".to_string(), "+33199005555".to_string()].into();
        let none = |_: &str| None;
        let all = |_: &Held| true;
        for (language, expected) in [
            ("en", ["Today at 10:05, during work: it rang.", "Today at 06:48, while you slept: it rang. A second call within 15 minutes rings.", "Yesterday at 23:10, while you slept: declined, sent to voicemail."]),
            ("fr", ["Aujourd’hui à 10:05, pendant le travail\u{202f}: l’appel a sonné.", "Aujourd’hui à 06:48, pendant votre sommeil\u{202f}: l’appel a sonné. Un deuxième appel en moins de 15 minutes sonne.", "Hier à 23:10, pendant votre sommeil\u{202f}: refusé, envoyé sur votre messagerie."]),
        ] {
            let tr = Translator::new(language);
            let phones = phones_of("desk", false, &[("phone-a", "A12", "")], &["phone-a"]);
            let words = |device: &str| phone_words(&tr, device, &phones);
            let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &words };
            assert_eq!(history(&calls, &keys, &l), expected, "{language}");
        }
        // Two phones: each line names its phone.
        let mut both = calls.clone();
        both.push(call_on("phone-b", ms("2026-10-07T09:00[Europe/Paris]"), "+262639980002", "neutral", "work", "matrix", false));
        both.sort_by_key(|h| h.at);
        let tr = Translator::new("en");
        let phones = phones_of("desk", false, &[("phone-a", "A12", ""), ("phone-b", "B7", "")], &["phone-a", "phone-b"]);
        let words = |device: &str| phone_words(&tr, device, &phones);
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &none, shows: &all, phone: &words };
        let said = history(&both, &keys, &l);
        assert_eq!(&said[..2], ["Today at 10:05, during work: it rang on your phone (A12).", "Today at 09:00, during work: declined on your phone (B7), sent to voicemail."]);
    }

    /// The one place that says which phone a call came to (`phone_words`):
    /// with one phone that shares its calls, as before numbers were said
    /// (nothing for this device's own, "your phone", "your other phone" on a
    /// phone), its number never said though known; with two, every line,
    /// this device's own included: by its number as the region writes it,
    /// else "this phone" for this device's own, else its name, else "your
    /// phone"; a name is said as written, markup and all (the window draws
    /// it as plain text).
    #[test]
    fn the_phone_a_call_came_to_in_each_case() {
        let said = |language: &str, device: &str, phones: &Phones| {
            let words = phone_words(&Translator::new(language), device, phones);
            (words.words, words.number, words.always)
        };
        let s = |text: &str| text.to_string();
        // One phone shares its calls: its number known changes nothing.
        let one = phones_of("desk", false, &[("phone-a", "A12", "+33199001234")], &["phone-a"]);
        assert_eq!(said("en", "phone-a", &one), (s("your phone"), false, false));
        let on_it = phones_of("phone-a", true, &[("phone-a", "A12", "+33199001234")], &["phone-a"]);
        assert_eq!(said("en", "phone-a", &on_it), (String::new(), false, false), "this phone's own: called at");
        let none_known = phones_of("desk", false, &[], &[]);
        assert_eq!(said("en", "phone-a", &none_known), (s("your phone"), false, false));
        // Two phones, both numbers known: each by its number, on a computer and on each phone.
        let known = [("phone-a", "A12", "+33199001234"), ("phone-b", "B7", "+33639981234")];
        for here in ["desk", "phone-a", "phone-b"] {
            let phones = phones_of(here, here != "desk", &known, &["phone-a", "phone-b"]);
            assert_eq!(said("en", "phone-a", &phones), (s("01 99 00 12 34"), true, true), "{here}");
            assert_eq!(said("en", "phone-b", &phones), (s("06 39 98 12 34"), true, true), "{here}");
            assert_eq!(said("fr", "phone-a", &phones), (s("le 01 99 00 12 34"), true, true), "{here}");
        }
        // Two phones, no number known: by name; this device's own, "this phone"; nameless, "your phone".
        let unknown = [("phone-a", "A12", ""), ("phone-b", "", "")];
        let on_a = phones_of("phone-a", true, &unknown, &["phone-a", "phone-b"]);
        assert_eq!(said("en", "phone-a", &on_a), (s("this phone"), false, true));
        assert_eq!(said("fr", "phone-a", &on_a), (s("ce téléphone"), false, true));
        assert_eq!(said("en", "phone-b", &on_a), (s("your other phone"), false, true));
        let desk = phones_of("desk", false, &unknown, &["phone-a", "phone-b"]);
        assert_eq!(said("en", "phone-a", &desk), (s("your phone (A12)"), false, true));
        assert_eq!(said("en", "phone-b", &desk), (s("your phone"), false, true));
        // A phone whose calls are listed but which is no longer among your devices: none known, never guessed.
        assert_eq!(said("en", "phone-gone", &desk), (s("your phone"), false, true));
        // A name with markup in it: as written.
        let marked = phones_of("desk", false, &[("phone-a", "<b>A12</b> & co", ""), ("phone-b", "B7", "")], &["phone-a", "phone-b"]);
        assert_eq!(said("en", "phone-a", &marked), (s("your phone (<b>A12</b> & co)"), false, true));
        // Another country's number, as that country writes it.
        let london = Phones { region: phones::region_named("GB"), ..phones_of("desk", false, &[("phone-a", "", "+442079460018"), ("phone-b", "", "")], &["phone-a", "phone-b"]) };
        assert_eq!(said("en", "phone-a", &london).0, "02079460018");
        // The phones whose calls are listed: each with a call in a log or a history.
        let held = [call_on("phone-a", 1, "+33199001234", "stranger", "sleep", "matrix", false)];
        let history = [Logged { device: "phone-b".into(), ..Logged::default() }];
        assert_eq!(calling(&held, &history), ["phone-a".to_string(), "phone-b".to_string()].into());
        assert_eq!(calling(&held, &[]).len(), 1);
    }

    /// What Android gives of a phone's own number, kept for its entry: none
    /// without the permissions, with no SIM or none that carries a number
    /// (the entry keeps what it said); one SIM, or every SIM the same, its
    /// number as Sioul keys it; two SIMs with two numbers, or one unknown,
    /// "" (no number: never one of them guessed); a number that is no whole
    /// one counts as none.
    #[test]
    fn a_phone_s_own_number_from_what_android_gives() {
        let s = |list: &[&str]| list.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        assert_eq!(own_number(false, &s(&["+33199001234"]), fr()), None, "not readable: nothing");
        assert_eq!(own_number(true, &[], fr()), None, "no SIM: nothing");
        assert_eq!(own_number(true, &s(&[""]), fr()), None, "a SIM that carries no number: nothing");
        assert_eq!(own_number(true, &s(&["", " "]), fr()), None);
        assert_eq!(own_number(true, &s(&["+33199001234"]), fr()), Some("+33199001234".into()));
        assert_eq!(own_number(true, &s(&["01 99 00 12 34"]), fr()), Some("+33199001234".into()), "as the region reads it");
        assert_eq!(own_number(true, &s(&["+33199001234", "0199001234"]), fr()), Some("+33199001234".into()), "two SIMs, one number");
        assert_eq!(own_number(true, &s(&["+33199001234", "+33639981234"]), fr()), Some(String::new()), "two numbers: none");
        assert_eq!(own_number(true, &s(&["+33199001234", ""]), fr()), Some(String::new()), "one SIM's number unknown: none");
        assert_eq!(own_number(true, &s(&["112"]), fr()), None, "no whole number");
        assert_eq!(own_number(true, &s(&["1-555-SIOUL"]), fr()), None);
    }

    /// Two phones share their calls: every line of every list says the phone
    /// it came to, by its number when known ("called you on 01 99 00 12 34",
    /// "on 01 99 00 12 34"), else by its name, this device's own included
    /// ("this phone"): the Porch's lines and rows, the phone's home card (the
    /// lines' text), the Porch's rows of the histories and a person's sheet,
    /// in English and in French.
    #[test]
    fn every_list_says_the_phone_among_several() {
        let now = at("2026-10-07T10:30[Europe/Paris]");
        let calls = vec![
            call_on("phone-a", ms("2026-10-07T06:10[Europe/Paris]"), "+262639980002", "neutral", "sleep", "matrix", false),
            call_on("phone-b", ms("2026-10-07T06:20[Europe/Paris]"), "+262639980002", "neutral", "sleep", "matrix", false),
        ];
        let keys: BTreeSet<String> = ["+262639980002".to_string()].into();
        let name_of = |key: &str| (key == "+262639980002").then(|| "Noa".to_string());
        let all = |_: &Held| true;
        let known = [("phone-a", "A12", "+33199001234"), ("phone-b", "B7", "")];
        let both = ["phone-a", "phone-b"];
        let history_call = |device: &str| {
            let logged = Logged { device: device.into(), ..Logged::of(&HistoryRow { at: ms("2026-10-07T09:12[Europe/Paris]"), seconds: 0, kind: 3, number: "04 65 71 63 25".into(), presentation: 1 }, fr()).unwrap() };
            Call::of(&logged, None, crate::notices::State::default())
        };
        for (language, here, a_text, a_row, b_text, b_row, a_sheet, b_sheet, missed) in [
            (
                "en",
                "desk",
                "While you slept, Noa called you on 01 99 00 12 34 at 06:10.",
                "While you slept, on 01 99 00 12 34",
                "While you slept, Noa called your phone (B7) at 06:20.",
                "While you slept, on your phone (B7)",
                "Today at 06:10, while you slept: declined on 01 99 00 12 34, sent to voicemail.",
                "Today at 06:20, while you slept: declined on your phone (B7), sent to voicemail.",
                "Missed call at 09:12, on 01 99 00 12 34",
            ),
            (
                "en",
                "phone-b",
                "While you slept, Noa called you on 01 99 00 12 34 at 06:10.",
                "While you slept, on 01 99 00 12 34",
                "While you slept, Noa called this phone at 06:20.",
                "While you slept, on this phone",
                "Today at 06:10, while you slept: declined on 01 99 00 12 34, sent to voicemail.",
                "Today at 06:20, while you slept: declined on this phone, sent to voicemail.",
                "Missed call at 09:12, on 01 99 00 12 34",
            ),
            (
                "fr",
                "phone-a",
                "Pendant votre sommeil, Noa vous a appelé sur le 01 99 00 12 34 à 06:10.",
                "Pendant votre sommeil, sur le 01 99 00 12 34",
                "Pendant votre sommeil, Noa a appelé votre téléphone (B7) à 06:20.",
                "Pendant votre sommeil, sur votre téléphone (B7)",
                "Aujourd’hui à 06:10, pendant votre sommeil\u{202f}: refusé sur le 01 99 00 12 34, envoyé sur votre messagerie.",
                "Aujourd’hui à 06:20, pendant votre sommeil\u{202f}: refusé sur votre téléphone (B7), envoyé sur votre messagerie.",
                "Appel manqué à 09:12, sur le 01 99 00 12 34",
            ),
        ] {
            let tr = Translator::new(language);
            let phones = phones_of(here, here != "desk", &known, &both);
            let words = |device: &str| phone_words(&tr, device, &phones);
            let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &name_of, shows: &all, phone: &words };
            let listed = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
            let said: Vec<(&str, &str)> = listed.iter().map(|line| (line.text.as_str(), line.what.as_str())).collect();
            assert_eq!(said, [(a_text, a_row), (b_text, b_row)], "{language} on {here}");
            assert_eq!(history(&calls, &keys, &l), [b_sheet, a_sheet], "{language} on {here}");
            assert_eq!(history_lines(&[history_call("phone-a")], 90, &l)[0].what, missed, "{language} on {here}");
        }
        // One of the two phones alone shares its calls: nothing more than before, its number known or not.
        let tr = Translator::new("en");
        let phones = phones_of("desk", false, &known, &["phone-a"]);
        let words = |device: &str| phone_words(&tr, device, &phones);
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &name_of, shows: &all, phone: &words };
        let alone = &calls[..1];
        let listed = lines(alone, &Seen::default(), &BTreeMap::new(), &l);
        assert_eq!((listed[0].text.as_str(), listed[0].what.as_str()), ("While you slept, Noa called your phone (A12) at 06:10.", "While you slept, on your phone (A12)"), "two phones among the devices: by name, as before");
        assert_eq!(history(alone, &keys, &l), ["Today at 06:10, while you slept: declined, sent to voicemail."]);
        assert_eq!(history_lines(&[history_call("phone-a")], 90, &l)[0].what, "Missed call at 09:12, on your phone (A12)");
        let phones = phones_of("phone-a", true, &known[..1], &["phone-a"]);
        let words = |device: &str| phone_words(&tr, device, &phones);
        let l = Lister { phone: &words, ..l };
        let listed = lines(alone, &Seen::default(), &BTreeMap::new(), &l);
        assert_eq!((listed[0].text.as_str(), listed[0].what.as_str()), ("While you slept, Noa called at 06:10.", "While you slept"), "this phone's own, alone: called at");
        assert_eq!(history_lines(&[history_call("phone-a")], 90, &l)[0].what, "Missed call at 09:12");
    }

    /// Java's calls copied into this phone's own log once, whoever copies;
    /// never a blocked caller's, nor one past the month; this device's own
    /// lines taken out after the month, and never copied back.
    #[test]
    fn old_lines_leave_with_their_writer() {
        let root = scratch("carry");
        let own = own_file(&root, LOG, "phone-a");
        let now = ms("2026-10-07T10:00[Europe/Paris]");
        let java = vec![
            Held { number: "01 99 00 12 34".into(), ..held(ms("2026-10-07T06:10[Europe/Paris]"), "+33199001234", "stranger", "sleep") },
            Held { key: String::new(), number: "0465710042".into(), rang: true, why: "no-table".into(), ..held(ms("2026-10-07T09:15[Europe/Paris]"), "x", "", "") },
            held(ms("2026-10-07T09:30[Europe/Paris]"), "+33199005555", "blocked", "work"),
            held(ms("2026-08-20T09:30[Europe/Paris]"), "+33199007777", "stranger", "work"),
        ];
        assert_eq!(carry_into(&own, &java, fr(), now).unwrap(), 2);
        assert_eq!(carry_into(&own, &java, fr(), now).unwrap(), 0, "once");
        let logged = read_held(&own);
        assert_eq!(logged.iter().map(|h| (h.key.as_str(), h.rang, h.number.as_str())).collect::<Vec<_>>(), [("+33199001234", false, ""), ("+33465710042", true, "")]);
        // A month and a few days later: taken out of this device's own files, a line that does not read kept.
        mark_seen(&root, "phone-a", &[logged[0].id()], now).unwrap();
        std::fs::write(&own, std::fs::read_to_string(&own).unwrap() + "{\"at\":\n").unwrap();
        let later = now + 33 * DAY_MS;
        assert_eq!(trim_own(&root, "phone-a", later).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "{\"at\":\n");
        assert!(read_seen(&root).seen.is_empty());
        assert_eq!(carry_into(&own, &java, fr(), later).unwrap(), 0, "never copied back");
        // Nobody else's file is touched, until a line of theirs is long past its month (its phone gone for good).
        std::fs::write(own_file(&root, LOG, "phone-b"), serde_json::to_string(&java[0].logged(fr())).unwrap() + "\n").unwrap();
        trim_own(&root, "phone-a", later).unwrap();
        assert_eq!(trim_others(&root, "phone-a", later).unwrap(), 0);
        assert_eq!(read_held(&own_file(&root, LOG, "phone-b")).len(), 1);
        assert_eq!(trim_others(&root, "phone-a", now + (KEPT_DAYS + LATE_DAYS + 1) * DAY_MS).unwrap(), 1);
        assert!(read_held(&own_file(&root, LOG, "phone-b")).is_empty());
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "{\"at\":\n", "its own left to trim_own");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The calls the screening declined, said for what they are: an automated
    /// caller, a number that cannot be a caller's, one the network could not
    /// verify; why, on request, the screening's, never the time's. On a
    /// sheet: a number called lately, someone known the network could not
    /// verify, Expecting a call.
    #[test]
    fn the_screening_s_calls_are_said_for_what_they_are() {
        let now = at("2026-10-07T10:00[Europe/Paris]");
        let tr = Translator::new("en");
        let name_of = |_: &str| None;
        let shows = |_: &Held| true;
        let phone = |_: &str| PhoneWords::default();
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &name_of, shows: &shows, phone: &phone };
        let declined = |time: &str, key: &str, why: &str| Held { why: why.into(), ..held(ms(&format!("2026-10-07T{time}[Europe/Paris]")), key, "stranger", "work") };
        let calls = vec![declined("09:00", "+33261911234", "automated"), declined("09:10", "+33353011234", "impossible"), declined("09:20", "+33536491234", "unverified"), declined("09:30", "+33199005555", "screening"), declined("09:40", "", "screening")];
        let listed = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
        let texts: Vec<&str> = listed.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "During work, an automated caller called at 09:00.",
                "During work, a number that cannot be a caller's called at 09:10.",
                "During work, a number your network could not verify called at 09:20.",
                "During work, a number not in your contacts called at 09:30.",
                "During work, a hidden number called at 09:40."
            ]
        );
        assert!(listed[0].why.starts_with("Automated callers go to your voicemail"), "{}", listed[0].why);
        assert!(listed[1].why.starts_with("This number cannot be a caller's") && listed[2].why.starts_with("Your network could not verify"));
        assert_eq!(listed[3].why, "Your call screening sends numbers not in your contacts to your voicemail.");
        assert_eq!(listed[4].why, "Your call screening sends hidden numbers to your voicemail.");
        // A number you called lately, declined as your contacts were then: said so, never as a stranger's.
        let lately = [Held { called: true, ..held(ms("2026-10-07T09:45[Europe/Paris]"), "+33199005556", "neutral", "sleep") }];
        assert_eq!(lines(&lately, &Seen::default(), &BTreeMap::new(), &l)[0].why, "You had called this number in the last two weeks, so it rings as your contacts do: their calls go to voicemail while you slept.");
        // On a sheet.
        let keys = BTreeSet::from(["+33199000001".to_string()]);
        let mut rang = Held { rang: true, called: true, ..held(ms("2026-10-07T09:50[Europe/Paris]"), "+33199000001", "neutral", "work") };
        assert!(history(std::slice::from_ref(&rang), &keys, &l)[0].ends_with("it rang. You had called this number in the last two weeks: it rings as your contacts do."), "{:?}", history(std::slice::from_ref(&rang), &keys, &l));
        rang.called = false;
        rang.verified = "failed".into();
        assert!(history(std::slice::from_ref(&rang), &keys, &l)[0].ends_with("it rang. Your network could not verify the number."));
        rang.verified = String::new();
        rang.why = "expecting".into();
        assert!(history(std::slice::from_ref(&rang), &keys, &l)[0].ends_with("it rang. You were expecting a call, or letting everything through: numbers nobody knows rang."));
        // Called lately and let ring by the screening: its reason alone.
        rang.called = true;
        rang.why = "screening".into();
        assert!(history(std::slice::from_ref(&rang), &keys, &l)[0].ends_with("it rang. Your call screening lets such numbers ring then."), "{:?}", history(std::slice::from_ref(&rang), &keys, &l));
    }

    /// The review of part 2: a number from a block ARCEP's list of 19 October
    /// 2026 gave to no operator is declined as any number nobody knows, its
    /// line saying what that list said, dated, while it counts (F1); 089 is
    /// said with the plan's date; in French, a machine is « un automate
    /// d'appel » (F12).
    #[test]
    fn the_snapshot_and_the_plan_are_said_with_their_dates() {
        let name_of = |_: &str| None;
        let shows = |_: &Held| true;
        let phone = |_: &str| PhoneWords::default();
        let declined = |key: &str, why: &str| Held { why: why.into(), ..held(ms("2026-10-20T09:00[Europe/Paris]"), key, "stranger", "work") };
        let calls = vec![declined("+33353011234", "screening"), declined("+33899123456", "impossible"), declined("+33261911234", "automated")];
        let now = at("2026-10-20T10:00[Europe/Paris]");
        let tr = Translator::new("en");
        let l = Lister { now: &now, tr: &tr, region: fr(), name_of: &name_of, shows: &shows, phone: &phone };
        let listed = lines(&calls, &Seen::default(), &BTreeMap::new(), &l);
        let why = |key: &str| listed.iter().find(|line| line.dial == key).map(|line| line.why.clone()).unwrap();
        assert_eq!(why("+33353011234"), "Your call screening sends numbers not in your contacts to your voicemail. ARCEP's list of 19 October 2026 gave this number's block to no operator: it may be a new line, or a borrowed number.");
        assert!(why("+33899123456").contains("version of 1 January 2026") && !why("+33899123456").contains("ARCEP had"), "{}", why("+33899123456"));
        // Past the list's days: nothing said of it.
        let later = at("2027-02-20T10:00[Europe/Paris]");
        let l = Lister { now: &later, ..l };
        let old = Held { at: ms("2027-02-20T09:00[Europe/Paris]"), ..calls[0].clone() };
        assert_eq!(lines(&[old], &Seen::default(), &BTreeMap::new(), &l)[0].why, "Your call screening sends numbers not in your contacts to your voicemail.");
        let fr_tr = Translator::new("fr");
        let l = Lister { now: &now, tr: &fr_tr, region: fr(), name_of: &name_of, shows: &shows, phone: &phone };
        let listed = lines(&calls[2..], &Seen::default(), &BTreeMap::new(), &l);
        assert!(listed[0].text.contains("un automate d’appel a appelé"), "{}", listed[0].text);
    }

    /// F5 (review of part 2): the numbers called are kept only for the days
    /// they count, never more than 14, and not at all while the screening
    /// counts none: the file pruned, or gone.
    #[test]
    fn numbers_called_are_kept_their_days_only() {
        let dir = std::env::temp_dir().join(format!("sioul-called-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CALLED);
        let now = ms("2026-10-20T10:00[Europe/Paris]");
        let day = 86_400_000;
        let write = || std::fs::write(&path, format!("{{\"+33199005555\":{},\"+33199005556\":{},\"+33199005557\":{}}}", now - day, now - 20 * day, now + day)).unwrap();
        write();
        prune_called(&path, now, 14).unwrap();
        let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(kept.as_object().unwrap().keys().collect::<Vec<_>>(), ["+33199005555"], "a day ago kept; twenty days and the future out");
        write();
        prune_called(&path, now, 31).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).unwrap()).unwrap().as_object().unwrap().len(), 1, "14 at most");
        prune_called(&path, now, 0).unwrap();
        assert!(!path.exists(), "the setting off: gone");
        prune_called(&path, now, 0).unwrap();
        std::fs::write(&path, format!("{{\"+33199005556\":{}}}", now - 20 * day)).unwrap();
        prune_called(&path, now, 14).unwrap();
        assert!(!path.exists(), "nothing left: gone");
        std::fs::write(&path, "not json").unwrap();
        prune_called(&path, now, 14).unwrap();
        assert!(!path.exists(), "unreadable: gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn letting_calls_through_is_said_with_its_end() {
        let now = 10_000_000;
        let when = |ms: i64| format!("<{ms}>");
        for (language, hour, open, emergency) in [
            ("en", "Expecting a call until <13600000>: numbers nobody knows ring.", "Expecting a call until you turn it off: numbers nobody knows ring.", "Every call rings until <92810000>: you called an emergency number."),
            ("fr", "En attente d’un appel jusqu’à <13600000>\u{202f}: les numéros que personne ne connaît sonnent.", "En attente d’un appel, jusqu’à ce que vous l’arrêtiez\u{202f}: les numéros que personne ne connaît sonnent.", "Tous les appels sonnent jusqu’à <92810000>\u{202f}: vous avez appelé un numéro d’urgence."),
        ] {
            let tr = Translator::new(language);
            let on = Through { pressed: 1, on: true, until: now + 3_600_000 };
            assert_eq!(through_line(&tr, Some(&on), 0, now, &when), hour);
            assert_eq!(through_line(&tr, Some(&Through { until: 0, ..on }), 0, now, &when), open);
            assert_eq!(through_line(&tr, Some(&Through { on: false, ..on }), 0, now, &when), "");
            assert_eq!(through_line(&tr, None, now - 3_590_000, now, &when), emergency);
            assert_eq!(through_line(&tr, None, now - 25 * 3_600_000, now, &when), "", "a day after");
        }
    }

    #[test]
    fn every_word_has_both_languages() {
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let mut keys: Vec<String> = [
                "calls-who-hidden", "calls-who-stranger", "calls-context-day", "calls-day-yesterday", "calls-day-today", "calls-line-once", "calls-line-twice", "calls-line-more", "calls-line-once-on", "calls-line-twice-on", "calls-line-more-on", "calls-may-have-left", "calls-left-message", "calls-left-message-plain", "calls-through-emergency", "calls-expecting-until", "calls-expecting-on", "calls-context-any", "calls-who-automated", "calls-who-impossible", "calls-who-unverified",
                "calls-phone-yours", "calls-phone-other", "calls-phone-named", "calls-phone-this", "calls-again-rang", "calls-history-title", "calls-history-when", "calls-history-head", "calls-history-line", "calls-history-declined", "calls-history-rang", "calls-history-declined-on", "calls-history-rang-on",
                "calls-rang-repeat", "calls-rang-through", "calls-rang-emergency", "calls-rang-after-emergency", "calls-rang-undecided",
                "calls-rang-expecting", "calls-rang-screening-off", "calls-rang-work-hours", "calls-rang-screening", "calls-history-called", "calls-history-unverified",
                "calls-why-automated", "calls-why-impossible", "calls-why-unverified", "calls-why-screening-stranger", "calls-why-screening-hidden", "calls-why-called", "calls-why-own", "calls-why-group",
            ]
            .iter()
            .map(|k| k.to_string())
            .collect();
            keys.extend(["work", "admin", "leisure", "meals", "sleep", "pause", "free", "slot", "dnd", "reachable", "busy"].iter().map(|c| format!("calls-context-{c}")));
            keys.extend(["people", "safe", "neutral", "restricted", "stranger", "hidden"].iter().map(|r| format!("calls-why-{r}")));
            for key in keys {
                let mut args = crate::i18n::args();
                for name in ["context", "day", "who", "time", "first", "second", "count", "length", "until", "phone", "name", "when", "head", "outcome"] {
                    args.set(name, "X");
                }
                let words = tr.text(&key, Some(&args));
                assert!(!words.is_empty() && words != key && !words.contains('{'), "{language}: {key}: {words}");
                // French typography: a narrow no-break space before « : ; ? ! », the apostrophe ’.
                if language == "fr" {
                    assert!(![" :", " ;", " ?", " !", "'"].iter().any(|bad| words.contains(bad)), "{key}: {words}");
                }
            }
        }
    }
}

/// Calls, per phone (`calls_line`, `build`, `line_frames`): what a phone's own
/// line makes of its table, and that a line saying nothing changes nothing.
#[cfg(test)]
mod line_tests {
    use super::*;
    use crate::calls_line::{Cell, Profile, Said};
    use crate::everywhere::Person as Listed;
    use crate::porch::{Book, SenderList, Senders};

    fn fr() -> Option<&'static Region> {
        phones::region_named("FR")
    }

    /// The numbers the screening knows by kind, stood in: one automated
    /// callers' root in a fiction range (01 99 00 7…), never a root ARCEP
    /// gave to real machines (review of `phones`, L21).
    fn numbers() -> screening::Numbers {
        screening::Numbers { group: vec![screening::Group { kind: "automated".into(), prefixes: vec!["0199007".into()], source: "stand-in".into(), checked: "2026-01-01".into(), ..screening::Group::default() }] }
    }

    fn at(text: &str) -> Zoned {
        format!("{text}[Europe/Paris]").parse().unwrap()
    }

    fn ms(text: &str) -> i64 {
        at(text).timestamp().as_millisecond()
    }

    fn s(text: &str) -> i64 {
        at(text).timestamp().as_second()
    }

    fn card(uid: &str, phone: &str, categories: &[&str]) -> crate::contacts::Contact {
        crate::contacts::Contact {
            uid: uid.into(),
            key: format!("/books/{uid}.vcf"),
            name: uid.into(),
            phones: vec![crate::contacts::Labeled { label: String::new(), value: phone.into() }],
            categories: categories.iter().map(|c| c.to_string()).collect(),
            ..crate::contacts::Contact::default()
        }
    }

    /// Fiction numbers: 01 99 00 00 01 safe, …02 a contact, …03 a contact in
    /// the group School, …04 restricted, …05 blocked, …06 Always through (a
    /// contact), …07 restricted and Always through; 01 99 00 55 55 nobody;
    /// 01 99 00 70 01 an automated caller's (a stand-in root, `numbers`).
    fn senders() -> Senders {
        let cards = [card("sam", "01 99 00 00 01", &[]), card("fred", "01 99 00 00 02", &[]), card("teacher", "01 99 00 00 03", &["School"]), card("boss", "01 99 00 00 04", &[]), card("claire", "01 99 00 00 06", &["school"]), card("ann", "01 99 00 00 07", &[])];
        Senders {
            safe: SenderList::parse("contact:sam"),
            restricted: SenderList::parse("contact:boss\ncontact:ann"),
            blocked: SenderList::parse("01 99 00 00 05"),
            contacts: std::sync::Arc::new(Book::of(&cards, fr())),
            ..Senders::default()
        }
    }

    fn people() -> People {
        let mut people = People::default();
        for (name, phone) in [("Claire", "01 99 00 00 06"), ("Ann", "01 99 00 00 07")] {
            people.add(Listed { name: name.into(), phones: vec![phone.into()], ..Listed::default() }, fr());
        }
        people
    }

    /// Weekdays 09:00 to 17:00 at work; the night and a nap after lunch (Needs).
    fn clock() -> Clock {
        let config: crate::config::Config = toml::from_str(&["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| format!("[[window]]\nday = \"{d}\"\nstart = \"09:00\"\nend = \"17:00\"\n\n")).collect::<String>()).unwrap();
        let needs = crate::needs::Needs { meals_on: true, naps_on: true, sleep_on: true, ..crate::needs::Needs::default() };
        Clock::new(&config, crate::quiet::Overrides::default(), needs, crate::needs::Days::default(), Vec::new())
    }

    struct World {
        senders: Senders,
        attention: Attention,
        clock: Clock,
        layers: Layers,
        people: People,
        expecting: Option<Through>,
        screening: screening::Screening,
        busy: Vec<(i64, i64)>,
        /// The stand-in for the box "While busy" among what turns do-not-disturb on.
        busy_is_dnd: bool,
        /// The switch's latest press.
        press: Option<crate::everywhere::Press>,
        /// The stand-in for the box "While you sleep".
        sleep_is_dnd: bool,
    }

    impl World {
        fn new() -> World {
            World { senders: senders(), attention: Attention::usual(), clock: clock(), layers: Layers::default(), people: people(), expecting: None, screening: screening::Screening::default(), busy: Vec::new(), busy_is_dnd: false, press: None, sleep_is_dnd: false }
        }

        /// The table from Monday 16 November 2026, as `build` makes it; whether it asked for the busy stretches.
        fn build(&self, line: Option<&Said>) -> (Table, bool) {
            let (from, until) = (at("2026-11-16T00:00"), at("2026-11-20T00:00"));
            let asked = std::cell::Cell::new(false);
            let busy = |_: i64, _: i64| {
                asked.set(true);
                self.busy.clone()
            };
            let inputs = Inputs { made: 7, senders: &self.senders, attention: &self.attention, clock: &self.clock, layers: &self.layers, people: &self.people, expecting: self.expecting, screening: self.screening, numbers: &numbers(), from: &from, until: &until, busy: &busy, press: self.press.as_ref(), busy_is_dnd: self.busy_is_dnd, sleep_is_dnd: self.sleep_is_dnd, pauses_is_dnd: false };
            (build(&inputs, line), asked.get())
        }

        /// The table as Sioul made it before any phone had a line (main
        /// a467d9cd's `make`, step for step), for the comparison.
        fn as_before(&self) -> Table {
            let (from, until) = (at("2026-11-16T00:00"), at("2026-11-20T00:00"));
            let always = always_numbers(&self.people, self.senders.region(), &|key| self.senders.judge_number(key).row());
            let (own_numbers, own_rows) = own_rows(&self.attention, &self.senders);
            table(Made {
                made: 7,
                region: self.senders.region(),
                numbers: self.senders.numbers().into_iter().map(|(key, judged)| (key, judged.row().id().to_string())).collect(),
                prefixes: self.senders.prefixes().into_iter().map(|(prefix, who)| (prefix, who.id().to_string())).collect(),
                always,
                own: own_numbers,
                expecting: self.expecting,
                screening: Some(screening::TablePart::of(&self.screening, &numbers(), from.date())),
                frames: frames_with(&self.attention, &self.clock, &self.layers, &from, &until, &own_rows),
            })
        }
    }

    fn call(number: &str, time: &str) -> Incoming {
        Incoming { number: number.into(), hidden: number.is_empty(), now: ms(&format!("2026-11-16T{time}")), ..Incoming::default() }
    }

    fn rings(table: &Table, number: &str, time: &str) -> bool {
        !decide(Some(table), &call(number, time)).refuse
    }

    fn line(profile: Profile) -> Said {
        Said { grid: profile.grid() }
    }

    /// Your people's numbers (decision of 20 November 2026): a number of a
    /// card tied to one of your people is written "people" in the table, read
    /// by the frames' row of that name, which rings at every time as Sioul
    /// ships it, under do-not-disturb's switch too, where a safe caller goes to
    /// voicemail; on a phone with a line of its own the same row, the
    /// matrix's (no line keeps a row of theirs); their own entry on a list,
    /// the blocked and Always through come first; their row changed holds
    /// them alone.
    #[test]
    fn your_people_s_calls_ring_by_their_row() {
        use crate::persons::{Circle, Person as Someone, Persons};
        let mut persons = Persons::default();
        persons.put(Someone { name: "Léa".into(), relation: "child".into(), cards: vec!["lea".into(), "claire".into()], ..Someone::default() });
        persons.put(Someone { name: "Fred".into(), relation: "kin".into(), cards: vec!["fred".into(), "boss".into()], ..Someone::default() });
        let mut cards = vec![card("lea", "01 99 00 00 08", &[])];
        cards.extend([card("sam", "01 99 00 00 01", &[]), card("fred", "01 99 00 00 02", &[]), card("teacher", "01 99 00 00 03", &["School"]), card("boss", "01 99 00 00 04", &[]), card("claire", "01 99 00 00 06", &["school"]), card("ann", "01 99 00 00 07", &[])]);
        let senders = Senders { contacts: std::sync::Arc::new(Book::of(&cards, fr())), circle: std::sync::Arc::new(Circle::of(&persons, at("2026-11-16T00:00").date())), ..senders() };
        let dnd = Layers { dnd: Some((s("2026-11-16T18:00"), Some(s("2026-11-16T19:00")))), ..Layers::default() };
        let world = World { senders, layers: dnd, ..World::new() };
        let (table, _) = world.build(None);
        assert_eq!(table.numbers.get("+33199000008").map(String::as_str), Some("people"), "Léa's");
        assert_eq!(table.numbers.get("+33199000002").map(String::as_str), Some("people"), "Fred's, a contact before");
        assert_eq!(table.numbers.get("+33199000004").map(String::as_str), Some("restricted"), "the boss's card's own entry wins, though tied to Fred");
        assert_eq!(table.numbers.get("+33199000006").map(String::as_str), Some("always-people"), "Always through, read against their row");
        assert_eq!(table.numbers.get("+33199000005").map(String::as_str), Some("blocked"));
        assert_eq!(table, world.as_before(), "made as every table is made");
        for time in ["03:00", "10:00", "18:30", "23:30"] {
            assert!(rings(&table, "01 99 00 00 08", time), "Léa at {time}");
        }
        assert!(!rings(&table, "01 99 00 00 01", "03:00") && !rings(&table, "01 99 00 00 01", "18:30"), "a safe caller: voicemail at night and under do-not-disturb");
        assert!(!rings(&table, "01 99 00 00 05", "10:00"), "the blocked never");
        // Review M4: a call whose number the network says it could not verify is no one of your people's: as a
        // stranger's, the screening sends it to voicemail; one it says nothing of rings as theirs; on Always
        // through, the list still rings, read against a stranger's row.
        let verified = |number: &str, time: &str, verdict: &str| decide(Some(&table), &Incoming { verified: verdict.into(), ..call(number, time) });
        let forged = verified("01 99 00 00 08", "03:00", "failed");
        assert_eq!((forged.refuse, forged.why, forged.who.as_str()), (true, "unverified", "stranger"), "{forged:?}");
        assert!(verified("01 99 00 00 08", "10:00", "failed").refuse, "in work hours too");
        for verdict in ["", "passed"] {
            assert!(!verified("01 99 00 00 08", "03:00", verdict).refuse, "{verdict:?}: as theirs");
        }
        let listed = verified("01 99 00 00 06", "03:00", "failed");
        assert_eq!((listed.refuse, listed.who.as_str()), (false, "always-stranger"), "Always through rings, read against a stranger's row");
        assert!(!verified("01 99 00 00 01", "10:00", "failed").refuse, "a safe caller: as before, by their row");
        // Their row changed holds them alone: no call at night.
        let mut quiet = Attention::usual();
        quiet.set(attention::Row::People(Channel::Calls, Person::People), attention::Column::Sleep, Level::Later).unwrap();
        let world = World { attention: quiet, ..world };
        let (held, _) = world.build(None);
        assert!(!rings(&held, "01 99 00 00 08", "03:00") && rings(&held, "01 99 00 00 08", "18:30"));
        assert!(rings(&held, "01 99 00 00 06", "03:00"), "Always through rings whatever their row says");
        // A phone with a line of its own: the matrix's row Your people, the line's for the others.
        for profile in [Profile::Professional, Profile::Personal] {
            let (lined, _) = world.build(Some(&line(profile)));
            assert!(lined.line && lined.numbers.get("+33199000008").map(String::as_str) == Some("people"));
            assert!(!rings(&lined, "01 99 00 00 08", "03:00") && rings(&lined, "01 99 00 00 08", "21:00") && rings(&lined, "01 99 00 00 08", "18:30"), "{profile:?}: the matrix's row");
        }
        // Review M1: Sam's card, put on Safe by hand, once Sam is one of your people: the circle's row,
        // ringing at night where Safe's goes to voicemail; their own times on their sheet still win, cell by
        // cell; a card of one of your people put on Restricted keeps the restricted row.
        let mut persons = Persons::default();
        persons.put(Someone { name: "Sam".into(), relation: "kin".into(), cards: vec!["sam".into(), "ann".into()], ..Someone::default() });
        let senders = Senders { circle: std::sync::Arc::new(Circle::of(&persons, at("2026-11-16T00:00").date())), ..self::senders() };
        let world = World { senders, ..World::new() };
        let (table, _) = world.build(None);
        assert_eq!(table.numbers.get("+33199000001").map(String::as_str), Some("people"), "Safe by hand gives way to the circle");
        assert!(rings(&table, "01 99 00 00 01", "03:00"), "Sam at night, as one of your people");
        assert_eq!(table.numbers.get("+33199000007").map(String::as_str), Some("always-restricted"), "Ann's card on Restricted by hand: the restriction wins over the circle");
        let mut own = Attention::usual();
        own.set_source(&attention::person_row("contact:sam"), attention::Column::Sleep, Level::Later).unwrap();
        let world = World { attention: own, ..world };
        let (table, _) = world.build(None);
        assert!(!rings(&table, "01 99 00 00 01", "03:00") && rings(&table, "01 99 00 00 01", "10:00"), "their own times win where set, the circle's row elsewhere");
        assert_eq!(table, world.as_before(), "made as every table is made");
    }

    /// Nothing changes on any phone until its line is set: over matrices,
    /// layers, screenings and Expecting a call, a phone with no line, or a
    /// line that does not read (from the file: a partial one, or a table of
    /// before), gets the very table it got before, every byte, and Sioul
    /// never asks when you are busy for it.
    #[test]
    fn an_unsaid_line_makes_the_table_as_before() {
        let unread: crate::config::Config = toml::from_str("[device.p.calls]\nprofile = \"loud\"\nfollows = 2\n[device.p.calls.rows.safe]\nwork = true\nnight = \"maybe\"\n").unwrap();
        assert!(unread.devices["p"].calls.is_none(), "nothing readable: no line");
        let partial: crate::config::Config = toml::from_str("[device.p]\ncalls = '{\"rows\":{\"safe\":\"RRVU\"}}'\n").unwrap();
        assert!(partial.devices["p"].calls.is_none(), "a partial line reads as no line");
        let mut quieter = Attention::usual();
        quieter.set(attention::Row::People(Channel::Calls, Person::Neutral), attention::Column::Leisure, Level::Later).unwrap();
        quieter.set(attention::Row::People(Channel::Calls, Person::Safe), attention::Column::Sleep, Level::Now).unwrap();
        let screenings = [
            screening::Screening::default(),
            screening::Screening { on: false, ..screening::Screening::default() },
            screening::Screening { hours: screening::Hours::OutsideWork, unknown: screening::Rule::Ring, hidden: screening::Rule::Work, called: false, ..screening::Screening::default() },
            screening::Screening { automated: screening::Spam::Unknown, ..screening::Screening::default() },
        ];
        let layers = [
            Layers::default(),
            Layers { dnd: Some((s("2026-11-16T18:00"), Some(s("2026-11-16T19:00")))), ..Layers::default() },
            Layers { reachable: Some((s("2026-11-16T21:00"), None)), slots: vec![(s("2026-11-17T10:00"), s("2026-11-17T11:00"))], ..Layers::default() },
        ];
        let mut cases = 0;
        for attention in [Attention::usual(), quieter] {
            for screening in screenings {
                for layer in &layers {
                    for expecting in [None, Some(Through { pressed: ms("2026-11-16T08:00"), on: true, until: ms("2026-11-16T09:00") })] {
                        let world = World { attention: attention.clone(), screening, layers: layer.clone(), expecting, busy: vec![(s("2026-11-16T14:30"), s("2026-11-16T15:30"))], ..World::new() };
                        let before = world.as_before();
                        for said in [None] {
                            let (table, asked) = world.build(said);
                            assert_eq!(table, before, "{said:?}");
                            assert_eq!(content(&table), content(&before));
                            assert!(!asked, "the busy stretches are never asked for an unsaid line");
                            let text = serde_json::to_string(&table).unwrap();
                            assert!(!text.contains("\"line\"") && !text.contains("\"groups\""), "{text}");
                            cases += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 2 * 4 * 3 * 2);
    }

    /// The owner's three examples, decided as Java decides.
    #[test]
    fn each_profile_screens_as_the_owner_said() {
        let world = World::new();
        let (unknown, friend, safe, always) = ("01 99 00 55 55", "01 99 00 00 02", "01 99 00 00 01", "01 99 00 00 06");
        // A professional phone: numbers nobody knows ring in work hours, commercial callers never,
        // everything but Always through (and your people, by the matrix's row) to voicemail outside.
        let (pro, asked) = world.build(Some(&line(Profile::Professional)));
        assert!(pro.line && asked && pro.v == VERSION);
        assert!(rings(&pro, unknown, "10:00") && rings(&pro, "", "10:00"));
        let automated = decide(Some(&pro), &call("01 99 00 70 01", "10:00"));
        assert_eq!((automated.refuse, automated.why), (true, "automated"), "commercial callers never");
        for time in ["18:00", "23:00", "07:30"] {
            assert!(!rings(&pro, unknown, time) && !rings(&pro, friend, time) && !rings(&pro, safe, time) && !rings(&pro, "", time), "outside: {time}");
            assert!(rings(&pro, always, time), "Always through rings: {time}");
        }
        let twice = Incoming { last_call: ms("2026-11-16T18:00"), ..call(unknown, "18:05") };
        assert!(decide(Some(&pro), &twice).refuse, "outside, not even a second call");
        // A personal phone: contacts ring; the group School rings; numbers nobody knows go to voicemail unless they call twice.
        // Contacts to voicemail while busy, set by hand; the safe as usual while busy.
        let mut personal = line(Profile::Personal);
        personal.grid.groups.push(("School".into(), [Cell::Rings; 4]));
        personal.grid.fixed[1][3] = Cell::Voicemail;
        let busy = World { busy: vec![(s("2026-11-16T15:00"), s("2026-11-16T16:00"))], ..World::new() };
        let (table, _) = busy.build(Some(&personal));
        for time in ["10:00", "18:00"] {
            assert!(rings(&table, friend, time) && rings(&table, "01 99 00 00 03", time), "contacts and School ring: {time}");
            assert!(!rings(&table, unknown, time), "nobody known: voicemail at {time}");
            let again = decide(Some(&table), &Incoming { last_call: ms(&format!("2026-11-16T{time}")) - 300_000, ..call(unknown, time) });
            assert_eq!((again.refuse, again.why), (false, "repeat"), "unless they call twice: {time}");
        }
        let school = decide(Some(&table), &call("01 99 00 00 03", "23:00"));
        assert_eq!((school.refuse, school.why, school.column.as_str()), (false, "group", "sleep"), "the group's own row, at night too");
        // While busy: the column "while busy", said as such; contacts to voicemail as set, School rings,
        // the safe as usual: as the moment (work hours) says, ringing (H2).
        let friend_busy = decide(Some(&table), &call(friend, "15:30"));
        assert_eq!((friend_busy.refuse, friend_busy.column.as_str()), (true, "busy"));
        assert!(rings(&table, "01 99 00 00 03", "15:30") && rings(&table, safe, "15:30"));
        assert!(rings(&table, friend, "16:30"), "busy no more");
        // The box "While busy" among what turns do-not-disturb on: as usual reads as do-not-disturb,
        // only Always through ringing, the safe to voicemail; a cell Rings or Voicemail still decides,
        // School ringing, contacts to voicemail: the column is never dead (H2, M1).
        let busy_dnd = World { busy_is_dnd: true, ..busy };
        let (held, _) = busy_dnd.build(Some(&personal));
        let safe_held = decide(Some(&held), &call(safe, "15:30"));
        assert_eq!((safe_held.refuse, safe_held.column.as_str()), (true, "busy"));
        assert!(rings(&held, "01 99 00 00 03", "15:30") && !rings(&held, friend, "15:30") && rings(&held, "01 99 00 00 06", "15:30"));
        assert!(rings(&held, friend, "16:30"), "busy no more: the time's column again");
        // Claire is in the group (written "school") and Always through: Always through rings first, by their number.
        assert_eq!(table.numbers.get("+33199000006").map(String::as_str), Some("always-neutral"));
        assert!(!table.groups.contains_key("+33199000006") && table.groups.contains_key("+33199000003"));
        // One phone for both: work's rows in work hours, the personal ones outside.
        let (both, _) = world.build(Some(&line(Profile::Both)));
        assert!(rings(&both, unknown, "10:00") && !rings(&both, unknown, "18:00") && rings(&both, friend, "18:00") && !rings(&both, friend, "23:00"));
        // As Android does: Sioul screens nothing on that phone, the blocked aside; at night, under do-not-disturb too.
        let dnd = World { layers: Layers { dnd: Some((s("2026-11-16T00:00"), None)), ..Layers::default() }, ..World::new() };
        let (android, asked) = dnd.build(Some(&line(Profile::AsAndroid)));
        assert!(!asked, "nothing is screened: no busy stretch asked");
        for number in [unknown, friend, "", "01 99 00 70 01"] {
            assert!(rings(&android, number, "23:00") && rings(&android, number, "10:00"), "{number}");
        }
        assert!(!rings(&android, "01 99 00 00 05", "10:00"), "the blocked never ring");
    }

    /// Whatever the line says: emergency numbers ring, and every call for a
    /// day after you called one; the blocked never, Always through or not;
    /// no table, or past its frames, the call rings.
    #[test]
    fn what_always_rings_holds_on_every_line() {
        let world = World::new();
        let mut all_voicemail = line(Profile::Own);
        all_voicemail.grid.fixed = [[Cell::Voicemail; 4]; 5];
        for said in [line(Profile::Professional), line(Profile::Personal), all_voicemail] {
            let (table, _) = world.build(Some(&said));
            assert_eq!(decide(Some(&table), &call("112", "23:00")).why, "emergency");
            assert_eq!(decide(Some(&table), &Incoming { system_emergency: true, ..call("01 99 00 77 77", "23:00") }).why, "emergency");
            let after = Incoming { emergency_at: ms("2026-11-16T22:00"), ..call("01 99 00 55 55", "23:00") };
            assert_eq!(decide(Some(&table), &after).why, "after-emergency");
            let blocked = decide(Some(&table), &call("01 99 00 00 05", "10:00"));
            assert_eq!((blocked.refuse, blocked.why), (true, "blocked"));
            assert_eq!(decide(None, &call("01 99 00 55 55", "23:00")).why, "no-table");
            let late = Incoming { now: ms("2026-11-21T10:00"), ..call("01 99 00 55 55", "10:00") };
            assert_eq!((decide(Some(&table), &late).refuse, decide(Some(&table), &late).why), (false, "no-frame"));
            assert!(rings(&table, "01 99 00 00 06", "23:00"), "Always through, on a line that sends all to voicemail");
        }
    }

    /// The moments of a line: a pause and do-not-disturb's layer hold all but
    /// Always through; Reachable lets every row of the people you know ring,
    /// never numbers nobody knows; Expecting a call opens to them, never to
    /// an automated caller; busy beats the night; the frames' column words.
    #[test]
    fn a_line_follows_the_moments() {
        let (friend, unknown) = ("01 99 00 00 02", "01 99 00 55 55");
        let dnd = World { layers: Layers { dnd: Some((s("2026-11-16T09:30"), Some(s("2026-11-16T11:00")))), ..Layers::default() }, ..World::new() };
        let (table, _) = dnd.build(Some(&line(Profile::Personal)));
        assert!(!rings(&table, friend, "10:00") && !rings(&table, "01 99 00 00 01", "10:00") && rings(&table, "01 99 00 00 06", "10:00"));
        assert_eq!(table.frame_at(ms("2026-11-16T10:00")).unwrap().column, "dnd");
        assert!(rings(&table, friend, "11:30"), "the layer over");
        let open = World { layers: Layers { reachable: Some((s("2026-11-16T21:00"), None)), ..Layers::default() }, ..World::new() };
        let (table, _) = open.build(Some(&line(Profile::Personal)));
        assert!(rings(&table, friend, "23:00") && rings(&table, "01 99 00 00 04", "23:00") && !rings(&table, unknown, "23:00"));
        let expecting = World { expecting: Some(Through { pressed: 1, on: true, until: 0 }), ..World::new() };
        let (table, _) = expecting.build(Some(&line(Profile::Professional)));
        assert_eq!(decide(Some(&table), &call(unknown, "23:00")).why, "expecting");
        assert!(decide(Some(&table), &call("01 99 00 70 01", "23:00")).refuse, "never an automated caller");
        // Busy over the night: the busy column.
        let mut night_busy = line(Profile::Personal);
        night_busy.grid.fixed[1][3] = Cell::Rings;
        let late = World { busy: vec![(s("2026-11-16T23:00"), s("2026-11-17T00:00"))], ..World::new() };
        let (table, _) = late.build(Some(&night_busy));
        assert!(rings(&table, friend, "23:30") && !rings(&table, friend, "22:30"));
        assert_eq!(table.frame_at(ms("2026-11-16T23:30")).unwrap().column, "busy");
        // Commercial callers ringing when the switch is off: as any number nobody knows.
        let mut open_line = line(Profile::Professional);
        open_line.grid.switches.commercial = false;
        let (table, _) = World::new().build(Some(&open_line));
        assert!(rings(&table, "01 99 00 70 01", "10:00") && !rings(&table, "01 99 00 70 01", "18:00"));
        // Numbers called lately: as your contacts, or as nobody known once the switch is off.
        let lately = Incoming { called: ms("2026-11-15T12:00"), ..call(unknown, "18:00") };
        let (table, _) = World::new().build(Some(&line(Profile::Personal)));
        assert!(!decide(Some(&table), &lately).refuse && decide(Some(&table), &lately).called);
        let mut forget = line(Profile::Personal);
        forget.grid.switches.called = false;
        let (table, _) = World::new().build(Some(&forget));
        assert!(decide(Some(&table), &lately).refuse);
    }

    /// A table of a phone's own line as Java reads it (android/jvm-checks/
    /// TableCheck.java holds the same table and the same cases): numbers
    /// nobody knows and hidden numbers by their rows, a group's row after a
    /// person's own and before their list's, no second call when the line says so.
    #[test]
    fn a_line_s_table_decides_as_java_does() {
        let work = (ms("2026-10-05T09:00"), ms("2026-10-05T17:00"));
        let night = (work.1, ms("2026-10-06T07:00"));
        let ring = |rows: &[(&str, bool)]| rows.iter().map(|(r, on)| (r.to_string(), *on)).collect::<BTreeMap<String, bool>>();
        let table = Table {
            line: true,
            repeat_minutes: 0,
            numbers: [("+33199000001", "safe"), ("+33199000002", "neutral"), ("+33199000003", "neutral"), ("+33199000004", "blocked")].into_iter().map(|(k, w)| (k.to_string(), w.to_string())).collect(),
            groups: [("+33199000001".to_string(), "group-0".to_string()), ("+33199000003".to_string(), "group-0".to_string())].into_iter().collect(),
            frames: vec![
                Frame { from: work.0, until: work.1, column: "work".into(), hours: true, ring: ring(&[("safe", true), ("neutral", true), ("stranger", true), ("hidden", false), ("group-0", true)]) },
                Frame { from: night.0, until: night.1, column: "sleep".into(), hours: false, ring: ring(&[("safe", false), ("neutral", false), ("stranger", false), ("hidden", false), ("group-0", true)]) },
            ],
            ..table(Made { made: 0, region: fr(), numbers: Vec::new(), prefixes: Vec::new(), always: Vec::new(), own: Vec::new(), expecting: None, screening: Some(screening::TablePart::of(&screening::Screening::default(), &screening::Numbers::default(), "2026-10-05".parse().unwrap())), frames: Vec::new() })
        };
        let on = |number: &str, time: &str| Incoming { number: number.into(), hidden: number.is_empty(), now: ms(&format!("2026-10-05T{time}")), ..Incoming::default() };
        let said = |c: &Incoming| {
            let d = decide(Some(&table), c);
            (d.refuse, d.why, d.who)
        };
        assert_eq!(said(&on("01 99 00 55 55", "10:00")), (false, "matrix", "stranger".to_string()));
        assert_eq!(said(&on("01 99 00 55 55", "20:00")), (true, "matrix", "stranger".to_string()));
        assert_eq!(said(&on("", "10:00")), (true, "matrix", "hidden".to_string()));
        assert_eq!(said(&on("01 99 00 00 02", "20:00")), (true, "matrix", "neutral".to_string()));
        assert_eq!(said(&on("01 99 00 00 03", "20:00")), (false, "group", "neutral".to_string()));
        assert_eq!(said(&on("01 99 00 00 01", "20:00")), (true, "matrix", "safe".to_string()), "Safe by hand in a group: Safe's row (M11)");
        assert_eq!(said(&on("01 99 00 00 04", "10:00")), (true, "blocked", "blocked".to_string()));
        assert_eq!(said(&Incoming { last_call: ms("2026-10-05T19:58"), ..on("01 99 00 55 55", "20:00") }), (true, "matrix", "stranger".to_string()), "no second call on this line");
        assert_eq!(said(&on("01 99 00 55 55", "08:00")), (false, "no-frame", "stranger".to_string()));
    }

    /// Reachable pressed during a busy stretch, with "While busy" turning
    /// do-not-disturb on: the people you know ring on a phone with a line, as
    /// on a phone without one (review of `phones`, H1; the reviewer's test).
    #[test]
    fn reachable_opens_a_busy_stretch_on_a_line() {
        let meeting = (s("2026-11-16T15:00"), s("2026-11-16T16:00"));
        let world = World {
            busy: vec![meeting],
            busy_is_dnd: true,
            // Reachable from 15:10 to 15:50: do-not-disturb's layer holds nothing then.
            layers: Layers { reachable: Some((s("2026-11-16T15:10"), Some(s("2026-11-16T15:50")))), ..Layers::default() },
            ..World::new()
        };
        let (table, _) = world.build(Some(&line(Profile::Personal)));
        assert!(rings(&table, "01 99 00 00 02", "15:30"), "Reachable: a contact rings during the meeting");
        assert!(rings(&table, "01 99 00 00 01", "15:30"), "Reachable: a safe person rings during the meeting");
        assert!(!rings(&table, "01 99 00 00 02", "15:55"), "Reachable over, the meeting holds again");
        let (unsaid, _) = world.build(None);
        assert!(rings(&unsaid, "01 99 00 00 02", "15:30"));
    }

    /// "As usual" pressed during a busy stretch holds that stretch off for
    /// the line as for do-not-disturb, until it ends; the next one holds
    /// (`everywhere::pressed_off`; H1).
    #[test]
    fn as_usual_pressed_during_a_busy_stretch_holds_it_off_on_a_line() {
        let press = crate::everywhere::Press { at: ms("2026-11-16T15:10"), on: false, until: 0, from: "computer".into(), via: String::new(), state: crate::everywhere::State::Usual, open: false, held_off: 0, gone: false };
        let world = World { busy: vec![(s("2026-11-16T15:00"), s("2026-11-16T16:00")), (s("2026-11-17T15:00"), s("2026-11-17T16:00"))], busy_is_dnd: true, press: Some(press), ..World::new() };
        let (table, _) = world.build(Some(&line(Profile::Personal)));
        assert!(rings(&table, "01 99 00 00 02", "15:30"), "held off by As usual: the contact rings");
        let tomorrow = Incoming { now: ms("2026-11-17T15:30"), ..call("01 99 00 00 02", "15:30") };
        assert!(decide(Some(&table), &tomorrow).refuse, "the next stretch, begun after the press, holds");
    }

    /// Someone you placed on Safe by hand follows Safe's row, never a
    /// group's that rings less (review of `phones`, M11): Sam is Safe and in
    /// the group Family, which does not ring at night; Safe rings at night.
    #[test]
    fn a_person_placed_by_hand_comes_before_a_group_s_row() {
        let cards = [card("sam", "01 99 00 00 01", &["Family"]), card("fred", "01 99 00 00 02", &["Family"])];
        let senders = Senders { safe: SenderList::parse("contact:sam"), contacts: std::sync::Arc::new(Book::of(&cards, fr())), ..Senders::default() };
        let world = World { senders, ..World::new() };
        let mut said = line(Profile::Personal);
        said.grid.fixed[0][2] = Cell::Rings;
        said.grid.groups.push(("Family".into(), crate::calls_line::GROUP_CELLS));
        let (table, _) = world.build(Some(&said));
        let sam = decide(Some(&table), &call("01 99 00 00 01", "23:00"));
        assert_eq!((sam.refuse, sam.why), (false, "matrix"), "Safe by hand: Safe's row");
        let fred = decide(Some(&table), &call("01 99 00 00 02", "23:00"));
        assert_eq!((fred.refuse, fred.why), (true, "group"), "a plain contact: the group's row");
        assert!(!table.groups.contains_key("+33199000001"), "no group's row for someone placed by hand");
    }

    /// A group's row reads a card's groups as the lists do
    /// (`porch::deciding_groups`, the owner's answer of 18 November 2026):
    /// the teacher's card with the group School, kept in an address book
    /// someone else can write whose groups were not said to count
    /// (`addressbooks::groups_held_back`), rings as one of your contacts, never
    /// through School's row; the same card in a book of your own rings through
    /// it. School rings at night, your contacts do not.
    #[test]
    fn a_group_s_row_reads_only_the_groups_that_decide() {
        use crate::vdir::{self, Kind, State};
        crate::config::stand_ins_only();
        let account = "calls-groups-cloud";
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(account));
        for (id, writers) in [("mine", Vec::new()), ("team", vec!["sam".to_string()])] {
            vdir::prepare(Kind::Contacts, account, id, id, None).unwrap();
            State { url: format!("https://cloud.example.org/{id}/"), owned: Some(true), writers, writers_known: true, ..State::default() }.save(&vdir::state_path(account, Kind::Contacts, id)).unwrap();
        }
        let held = crate::addressbooks::groups_held_back(&crate::config::Config::default());
        assert!(held.contains(&format!("{account}/team")) && !held.contains(&format!("{account}/mine")), "{held:?}");
        let mut said = line(Profile::Personal);
        said.grid.groups.push(("School".into(), [Cell::Rings; 4]));
        let teacher = "01 99 00 00 03";
        for (book, through) in [("team", false), ("mine", true)] {
            let card = crate::contacts::Contact { place: format!("{account}/{book}"), ..card("teacher", teacher, &["School"]) };
            let world = World { senders: Senders { contacts: std::sync::Arc::new(Book::trusting(&[card], fr(), &held)), ..Senders::default() }, ..World::new() };
            let (table, _) = world.build(Some(&said));
            let night = decide(Some(&table), &call(teacher, "23:00"));
            if through {
                assert_eq!((night.refuse, night.why), (false, "group"), "a book of your own: School's row");
                assert_eq!(table.groups.get("+33199000003").map(String::as_str), Some("group-0"));
            } else {
                assert_eq!((night.refuse, night.why), (true, "matrix"), "groups held back: one of your contacts, never School's row");
                assert!(!table.groups.contains_key("+33199000003"), "no group's row for a card whose groups are held back");
            }
        }
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(account));
    }

    /// A pause, do-not-disturb's switch and the night where its box turns
    /// do-not-disturb on decide on a phone with its own table as on every
    /// phone, from the matrix's cells (review of `phones`, M4): Safe set to
    /// ring under do-not-disturb in the matrix rings under it on the line
    /// too; at night with the box, Safe follows the matrix's Sleep cell, not
    /// the line's night.
    #[test]
    fn a_line_gives_way_as_every_phone_under_do_not_disturb() {
        let safe = "01 99 00 00 01";
        let mut attention = Attention::usual();
        attention.set(attention::Row::People(Channel::Calls, Person::Safe), attention::Column::Dnd, Level::Now).unwrap();
        let dnd = World { attention: attention.clone(), layers: Layers { dnd: Some((s("2026-11-16T09:30"), Some(s("2026-11-16T11:00")))), ..Layers::default() }, ..World::new() };
        let (line_table, _) = dnd.build(Some(&line(Profile::Personal)));
        let before = dnd.as_before();
        assert_eq!(rings(&line_table, safe, "10:00"), rings(&before, safe, "10:00"), "as every phone under do-not-disturb");
        assert!(rings(&line_table, safe, "10:00"), "the matrix lets Safe through do-not-disturb");
        assert!(!rings(&line_table, "01 99 00 00 02", "10:00"), "your contacts do not");
        let mut night_line = line(Profile::Personal);
        night_line.grid.fixed[0][2] = Cell::Rings;
        let boxed = World { sleep_is_dnd: true, ..World::new() };
        let (table, _) = boxed.build(Some(&night_line));
        assert_eq!(rings(&table, safe, "23:30"), rings(&boxed.as_before(), safe, "23:30"), "the night with its box: as every phone");
        let (open, _) = World::new().build(Some(&night_line));
        assert!(rings(&open, safe, "23:30"), "without the box: the line's night");
    }

    /// A screening that lets failed verifications through keeps doing so
    /// after a first, unrelated change of the phone's table (review of
    /// `phones`, M3; the reviewer's test, through `decide`).
    #[test]
    fn a_first_change_keeps_what_the_screening_let_ring() {
        use crate::calls_line::{Row, Today, When, set_cell};
        let screening = screening::Screening { unknown: screening::Rule::Ring, unverified: screening::Spam::Unknown, ..screening::Screening::default() };
        let world = World { screening, ..World::new() };
        let failed = Incoming { verified: "failed".into(), ..call("01 99 00 55 55", "10:00") };
        let (before, _) = world.build(None);
        assert!(!decide(Some(&before), &failed).refuse, "rings today");
        let dir = std::env::temp_dir().join(format!("sioul-review-m3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        let today = Today::of(&world.attention, &world.screening, &world.clock, &at("2026-11-16T00:00"), &at("2026-11-23T00:00"));
        set_cell(&path, "p", &Row::Safe, When::Night, Cell::Rings, &today.grid()).unwrap();
        let said = crate::config::Config::load(&path).unwrap().devices["p"].calls.clone().unwrap();
        let (after, _) = world.build(Some(&said));
        assert!(!decide(Some(&after), &failed).refuse, "an unrelated change: still rings");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
