// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Do-not-disturb on every device (docs/do-not-disturb.md): why it holds now,
//! the switch pressed on any device, and the people who may reach you then.
//!
//! - **The reasons**, each read from the one place that already says it, and
//!   shared as it is: the pause and Free time (`quiet.toml`), the night and
//!   naps (Health), a busy stretch (`busy`: an event marked busy, a busy
//!   task's timer in `time/running.toml`), and the switch
//!   (`state/do-not-disturb.toml`, the only new record). Every device reads
//!   the same files and comes to the same answer. The latest change wins: the
//!   switch pressed off after a reason began holds that reason off until it
//!   ends; a reason beginning after the press holds again.
//! - **The switch**: each device writes its own table only, its last press
//!   stamped with a hybrid clock (never before a press already known), so a
//!   press made after seeing another always comes after it, whatever the
//!   clocks. A press asks one of three states (`State`, decisions
//!   6 to 12 of 18 October 2026): Reachable, As usual, Do not disturb. Two
//!   presses that did not know of each other, less than a minute apart: the
//!   quieter state wins (Do not disturb, then As usual, then Reachable); one
//!   more press settles it. A Reachable press writes `on = false`, so that an
//!   older Sioul reads do-not-disturb off.
//! - **Reachable**: while it lasts, never past the night's start (waking, at
//!   night: `reachable_end`), neither a busy stretch, nor the night, nor
//!   Free time turns do-not-disturb on; at its end, what an As usual before
//!   it held off stays off (`held_off`); a pause pressed after it, or that
//!   knew of it, ends it, and it holds no pause off. A device gone from the
//!   sharing reads as As usual (`Switch::counted`). Its press releases what the phone holds, as
//!   "Let what your phone holds through" pressed on a computer does (a
//!   device's `release` stamp, by device: `Switch::release_stamps`).
//! - **The list**, "Who may reach you during do-not-disturb"
//!   (`config/dnd-people.toml`): names, numbers and addresses, kept in the
//!   sharing itself, since the address books of two devices may not be in step.
//! - **Both ways**: each device's own do-not-disturb, turned on or off by
//!   anything there and heard as it happens, presses the switch when it
//!   disagrees with what holds there (`heard`); the press says where it came
//!   from (`via`). A device whose switch "on" came from its own system alone
//!   adds no mode of Sioul's over it (`held_by_system`), so that the end of
//!   what turned it on stays visible.

use crate::config::{config_dir, state_dir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The switch's file, in the state folder; shared with the settings ("state/do-not-disturb.toml").
pub const SWITCH_FILE: &str = "do-not-disturb.toml";
/// The list's file, in the configuration folder; shared with the senders ("config/dnd-people.toml").
pub const PEOPLE_FILE: &str = "dnd-people.toml";
/// Two presses on two devices closer than this (milliseconds), neither knowing
/// of the other: "on" wins. Clocks of devices that set their time from the
/// network differ by less than a second; this covers a clock left a little off.
pub const MARGIN_MS: i64 = 60_000;
/// A focus session holds do-not-disturb this long past the time chosen
/// (seconds): a session forgotten never keeps you unreachable for long.
pub const FOCUS_GRACE: i64 = 30 * 60;
/// …and a session without a time chosen, this long (Sioul's open-ended ceiling).
pub const FOCUS_OPEN: i64 = 180 * 60;
/// Other devices heard from within this many days count for "on every device".
pub const LIVE_DAYS: i64 = 7;
/// Reachable never lasts more than this after it was pressed (seconds),
/// whatever its press says: the longest any of its lengths takes, a press by
/// day "until tonight" (review of part 3, F2).
pub const REACHABLE_MOST: i64 = 24 * 3600;
/// A press stamped further ahead of this device's clock than this
/// (milliseconds) is not followed by its hybrid clock (`Switch::next_stamp`),
/// and reads as not pressed yet (`read_switch`): a garbled stamp, or a clock a
/// year ahead, never wins for ever (review of part 3, R-8). A clock a few
/// hours wrong (a time zone set wrong) still works with the others.
pub const CLOCK_AHEAD_MS: i64 = 24 * 3600 * 1000;
/// A device whose table has not been written for longer than this
/// (milliseconds) is silent: a do-not-disturb it took from its own system
/// (`VIA_SYSTEM`) is read by the other devices as ended this long after its
/// last word (`Switch::silent_ended`; decided 22 December 2026, dnd-stuck
/// finding 4): a phone that died at night with its schedule's press on, a
/// computer that crashed with its own do-not-disturb on, no longer keep
/// every device silenced until they come back.
pub const SILENT_MS: i64 = 12 * 3600 * 1000;
/// A release stamped further ahead than this (milliseconds) is not followed
/// by the hybrid clock (R-3): a release asks nothing of the presses' order.
pub const RELEASE_FOLLOWED_MS: i64 = 3600 * 1000;
/// What a device's Reachable press is asked as among the release stamps
/// (`Switch::release_stamps`): its id and this, apart from its own release.
pub const REACHABLE_RELEASE: &str = "#reachable";
/// The key of a "Let everything through" press's release, beside the device's id.
pub const THROUGH_RELEASE: &str = "#through";
/// A "Let everything through" stopped: its end, long past (`Device::through_until`).
pub const THROUGH_STOPPED: i64 = 1;
/// "Let everything through" for a while: a quarter of an hour (asked for on 2 December 2026).
pub const THROUGH_MINUTES: i64 = 15;
/// The devices gone from the sharing as this device last found them, beside
/// the sharing's memory (`share/`): ids only, never shared (`gone_devices`).
pub const GONE_FILE: &str = "gone-devices.json";

/// When the sharing last heard from each other device (Unix seconds), as this
/// device's window last found it at an exchange (`heard_devices`), beside the
/// sharing's memory, never shared: a device's liveness for `silent_ended`,
/// its switch's table being no heartbeat (review 15 R15-2).
pub const HEARD_FILE: &str = "heard-devices.json";
/// A computer whose news is this old (seconds), its table saying it is
/// silenced, is waiting for its news: its Sioul may have stopped without a
/// word (a crash), and its system's do-not-disturb (Plasma's) ended with it. A
/// running computer exchanges each minute and writes its news at least every
/// fifteen minutes (sioul-sync's `write_seen`). A phone's modes stay while
/// Sioul is closed: its table holds.
pub const COMPUTER_QUIET: i64 = 30 * 60;

fn yes() -> bool {
    true
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

/// One of the three states a press asks (decisions 6 to 12 of 18
/// October 2026), from the least quiet: Reachable (« Joignable »), the people
/// who write and call reach you at once; As usual (« Comme d'habitude »), the
/// matrix by the time; Do not disturb (« Ne pas déranger »).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Reachable,
    #[default]
    Usual,
    Dnd,
}

impl State {
    pub const ALL: [State; 3] = [State::Reachable, State::Usual, State::Dnd];

    pub fn id(self) -> &'static str {
        match self {
            State::Reachable => "reachable",
            State::Usual => "usual",
            State::Dnd => "dnd",
        }
    }

    pub fn read(word: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.id() == word.trim())
    }

    /// The state an older press said by its `on` alone.
    pub fn of(on: bool) -> State {
        if on { State::Dnd } else { State::Usual }
    }
}

/// A press heard from the device's own do-not-disturb, as `Device::via` and `Press::via` say it.
pub const VIA_SYSTEM: &str = "system";

/// What turns do-not-disturb on (`[dnd]` in the configuration, shared with the settings).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DndSettings {
    /// The switch the status line had until 15 December 2026: shown nowhere since, kept as
    /// written for an older Sioul on another device.
    #[serde(default = "yes")]
    pub button: bool,
    /// While busy (`busy`): an event marked busy, a busy task's timer.
    /// The key keeps its name of before, "While I focus on a task", so that
    /// every device and an older Sioul keep their switch: on an older Sioul
    /// it still reads any focus session; here a timer on a task not marked
    /// busy no longer turns do-not-disturb on.
    #[serde(default)]
    pub focus: bool,
    /// During the pause and Free time: the system's do-not-disturb too, beside
    /// Sioul's own notifications, which the pauses hold either way.
    #[serde(default = "yes")]
    pub pauses: bool,
    /// While you sleep: the night from winding down, and naps.
    #[serde(default)]
    pub sleep: bool,
    /// The people on the list got through (on a phone, as starred contacts);
    /// otherwise nobody. Always through's do-not-disturb cells now
    /// (`attention`), read from here once to seed them.
    #[serde(default = "yes")]
    pub people: bool,
    /// Android: this device keeps in step in the background (its own, never shared).
    #[serde(default = "yes")]
    pub background: bool,
    /// Android: for ten minutes after you unlock this phone, while you use
    /// it, mail fetched every two minutes for a code on its way, where the
    /// background's rhythm is fifteen (`steps::code_expected`; its own,
    /// never shared). Off unless you turn it on: its cost on the battery and
    /// the network is not measured yet (the review of 28 November 2026).
    #[serde(default)]
    pub code_fetch: bool,
    /// Starred people both ways (`stars`; the owner's decision of 18
    /// November 2026): a contact starred on a phone, or a favourite on a
    /// server that keeps one, is on the Always through list, and everyone
    /// on it is starred where their contact is. Off: as before, nothing is
    /// starred nor added by Sioul.
    #[serde(default)]
    pub stars: bool,
}

impl Default for DndSettings {
    fn default() -> Self {
        DndSettings { button: true, focus: false, pauses: true, sleep: false, people: true, background: true, code_fetch: false, stars: false }
    }
}

/// Why do-not-disturb holds, in the order the first one is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    Paused,
    FreeTime,
    Sleep,
    /// A busy stretch (`busy`), with `[dnd] focus` on.
    Busy,
    Manual,
}

impl Why {
    pub fn id(self) -> &'static str {
        match self {
            Why::Paused => "paused",
            Why::FreeTime => "free-time",
            Why::Sleep => "sleep",
            Why::Busy => "busy",
            Why::Manual => "manual",
        }
    }

    pub fn parse(id: &str) -> Option<Why> {
        [Why::Paused, Why::FreeTime, Why::Sleep, Why::Busy, Why::Manual].into_iter().find(|w| w.id() == id)
    }

    /// Silenced by the switch's own mode (sleep, busy, the switch), not a pause's.
    pub fn global(self) -> bool {
        matches!(self, Why::Sleep | Why::Busy | Why::Manual)
    }
}

// ---------------------------------------------------------------- the switch

/// One device's table in the switch's file, written by that device alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// "phone" or "computer".
    #[serde(default)]
    pub kind: String,
    /// A computer's host name; "" for a phone.
    #[serde(default)]
    pub name: String,
    /// Its last press of the switch (milliseconds, hybrid clock); 0: never pressed there.
    #[serde(default)]
    pub pressed: i64,
    /// What that press asked.
    #[serde(default)]
    pub on: bool,
    /// The end chosen with it (milliseconds); 0: until turned off.
    #[serde(default)]
    pub until: i64,
    /// The latest press of another device known here when pressing (milliseconds).
    #[serde(default)]
    pub seen: i64,
    /// What holds here now, as this device reads the reasons ("" none).
    #[serde(default)]
    pub why: String,
    /// Its system's do-not-disturb is on for it.
    #[serde(default)]
    pub silenced: bool,
    /// Its system's answer, in its words (the do-not-disturb layer's report).
    #[serde(default)]
    pub line: String,
    /// When this table was written (milliseconds).
    #[serde(default)]
    pub at: i64,
    /// Where its last press came from: "" the switch (in the window, the
    /// tile), `VIA_SYSTEM` the device's own do-not-disturb, heard as it changed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub via: String,
    /// Do-not-disturb holds, but the person turned this device's own
    /// do-not-disturb off, unheard, and Sioul leaves it off until it next turns
    /// it on: `line` says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub turned_off: bool,
    /// Do-not-disturb does not hold, but this device's system is still
    /// silenced (Sioul could not turn it off, or it came on unheard): `line` says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub system_on: bool,
    /// Sioul quit on this computer (`closing`): it follows nothing until it
    /// starts again; `silenced` says what its system still holds without it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub closed: bool,
    /// The state its last press asked (`State`): "reachable", "usual",
    /// "dnd"; none from an older Sioul, which said it by `on` alone, read so
    /// too for a word this version does not know (`state`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mode: String,
    /// Reachable "until you turn it off": `until` is its latest end (the
    /// night's start, or waking), said as such.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    /// "Let what your phone holds through", pressed on this device
    /// (milliseconds, hybrid clock); 0 never: the phone lets through what it
    /// held before it, once (`Switch::release_stamps`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub release: i64,
    /// A Reachable press: the As usual (or the switch's off) it found holding
    /// when pressed, by that press's stamp (milliseconds; 0 none): once
    /// Reachable is over, a reason begun before it stays held off, as it was
    /// under that As usual (review of part 3, F8). An older press has none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub held_off: i64,
    /// "Let everything through", pressed on this device (docs/do-not-disturb.md,
    /// "Let everything through"): the press's stamp (milliseconds, hybrid
    /// clock); 0 never. Apart from `pressed`: it lays over the state, which
    /// comes back as it was once it ends. An older Sioul keeps it (`other`
    /// before, these fields now) and reads nothing of it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub through: i64,
    /// Its end (milliseconds): 0, until you stop it; `THROUGH_STOPPED`, stopped.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub through_until: i64,
    /// Read so here only, never written: a device gone from the sharing
    /// (`Switch::counted`), whose last press ends what came before it and
    /// holds nothing.
    #[serde(skip)]
    pub gone: bool,
    /// What a later version writes here, kept as it is: written back unchanged.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl Device {
    /// The state its last press asked: its `mode`; an older press's, or a
    /// word this version does not know, by its `on`.
    pub fn state(&self) -> State {
        State::read(&self.mode).unwrap_or(State::of(self.on))
    }

    /// Sioul quits on this computer: its table as it then holds. Its system's
    /// do-not-disturb ended with Sioul (Plasma's) unless it outlives it
    /// (`still`: GNOME's switch, a Mac's Focus); nothing more is followed here
    /// until Sioul starts again.
    pub fn closing(&mut self, still: bool) {
        self.closed = true;
        self.silenced = still;
        self.turned_off = false;
        self.system_on = false;
        self.line = String::new();
    }
}

/// The switch's file: a table per device.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Switch {
    #[serde(default)]
    pub device: BTreeMap<String, Device>,
    /// What a later version writes here, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// The press that holds, as every device reads the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// Milliseconds, the pressing device's hybrid clock.
    pub at: i64,
    pub on: bool,
    /// Milliseconds; 0: until turned off.
    pub until: i64,
    /// The device it was pressed on.
    pub from: String,
    /// Where it came from on that device: "" the switch, `VIA_SYSTEM` its own do-not-disturb.
    pub via: String,
    /// The state it asked; `on` is Do not disturb's.
    pub state: State,
    /// Reachable until you turn it off: `until` is its latest end.
    pub open: bool,
    /// Reachable's: the As usual it found holding (`Device::held_off`).
    pub held_off: i64,
    /// A device gone from the sharing pressed it: read as As usual, it ends
    /// what came before it, and holds off, releases and brings back nothing.
    pub gone: bool,
}

impl Switch {
    pub fn default_path() -> PathBuf {
        state_dir().join(SWITCH_FILE)
    }

    /// The file as it is; none there is no press anywhere yet. One that does
    /// not read is an error: never taken for no device at all.
    pub fn read(path: &Path) -> Result<Switch, String> {
        match crate::files::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Switch::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// For a question (the status line, an apply): what cannot be read is no press.
    pub fn load(path: &Path) -> Switch {
        Switch::read(path).unwrap_or_default()
    }

    /// The latest press anywhere wins; one that did not know of a quieter
    /// press made on another device less than `MARGIN_MS` before it gives way
    /// to it: the quietest of those (Do not disturb, then As usual, then
    /// Reachable), as "on" won before there were three states.
    pub fn latest(&self) -> Option<Press> {
        let presses: Vec<(&String, &Device)> = self.device.iter().filter(|(_, d)| d.pressed > 0).collect();
        let (from, last) = presses.iter().max_by_key(|(id, d)| (d.pressed, (*id).clone()))?;
        let mut winner = (*from, *last);
        // A quieter press this one did not know of, close before it: a tie, the quieter wins;
        // never one that a later press knew of and overrode (review of part 3, L1).
        let overridden = |d: &Device| presses.iter().any(|(_, later)| later.pressed > d.pressed && later.seen >= d.pressed);
        let tied = presses
            .iter()
            .filter(|(id, d)| *id != *from && d.state() > last.state() && last.pressed.saturating_sub(d.pressed) <= MARGIN_MS && last.seen < d.pressed && !overridden(d))
            .max_by_key(|(id, d)| (d.state(), d.pressed, (*id).clone()));
        if let Some((id, d)) = tied {
            winner = (*id, *d);
        }
        let d = winner.1;
        let state = d.state();
        let reachable = state == State::Reachable;
        Some(Press { at: d.pressed, on: state == State::Dnd, until: d.until, from: winner.0.clone(), via: d.via.clone(), state, open: reachable && d.open, held_off: if reachable { d.held_off } else { 0 }, gone: d.gone })
    }

    /// The switch as this device reads it, the devices that count (`counts`,
    /// by id; this device's always) as they are; a device gone from the
    /// sharing (it left, you forgot it, another replaces it) read as an As
    /// usual at its last press, and its Expecting a call as "Screen calls
    /// again" at its own, nothing more: it still ends what came
    /// before it, so that a do-not-disturb it ended never comes back (review
    /// of part 3, F1), and it holds off, releases and brings back nothing,
    /// nor is it a device that follows (no table time).
    pub fn counted(&self, here: &str, counts: &dyn Fn(&str) -> bool) -> Switch {
        let device = self
            .device
            .iter()
            .map(|(id, d)| {
                if id.as_str() == here || counts(id) {
                    (id.clone(), d.clone())
                } else {
                    let mut read = Device { pressed: d.pressed, seen: d.seen, mode: State::Usual.id().to_string(), gone: true, ..Device::default() };
                    // Its Expecting a call too: "Screen calls again" at its stamp, which ends what
                    // came before it and opens nothing; nor does it screen calls (review of part 3, R-1).
                    let calls = crate::calls::part_of(d);
                    if calls.pressed > 0 {
                        crate::calls::set_part(&mut read, crate::calls::DevicePart { pressed: calls.pressed, ..crate::calls::DevicePart::default() });
                    }
                    (id.clone(), read)
                }
            })
            .collect();
        Switch { device, other: self.other.clone() }
    }

    /// What the phone is asked to let through, held before then, by the
    /// device that asks (milliseconds, that device's hybrid clock): each
    /// device's "Let what your phone holds through", and the Reachable press
    /// that is the press that holds. The phone applies each device's stamps
    /// once, apart: a stamp from one device, however far ahead, never stands
    /// in the way of another's (review of part 3, F3).
    pub fn release_stamps(&self) -> Vec<(String, i64)> {
        let mut out: Vec<(String, i64)> = self.device.iter().filter(|(_, d)| d.release > 0 && !d.gone).map(|(id, d)| (id.clone(), d.release)).collect();
        // Its Reachable press apart from its release, so that neither masks the other (check of a23cf0c, C-1).
        if let Some(p) = self.latest().filter(|p| p.state == State::Reachable && !p.gone) {
            out.push((format!("{}{REACHABLE_RELEASE}", p.from), p.at));
        }
        // "Let everything through": what was held before it comes at once, once, apart from the rest.
        if let Some(t) = self.lets_through() {
            out.push((format!("{}{THROUGH_RELEASE}", t.from), t.at));
        }
        out.sort();
        out
    }

    /// The stamp of a press or a release made here at `now_ms`: after every
    /// press known within `CLOCK_AHEAD_MS` of this clock and every release
    /// known within `RELEASE_FOLLOWED_MS` (a hybrid clock): a release from a
    /// clock far ahead never drags the presses along, which would then hold
    /// off for hours what begins meanwhile (review of part 3, F3 and R-3); a
    /// press a day ahead or more (a clock gone wrong, a garbled table,
    /// `i64::MAX`) is not followed either. Never overflows.
    pub fn next_stamp(&self, now_ms: i64) -> i64 {
        let (presses, releases) = (now_ms.saturating_add(CLOCK_AHEAD_MS), now_ms.saturating_add(RELEASE_FOLLOWED_MS));
        let pressed = self.device.values().map(|d| d.pressed).filter(|stamp| *stamp <= presses);
        let released = self.device.values().map(|d| d.release).filter(|stamp| *stamp <= releases);
        // "Let everything through" too: a press made after it is stamped after it, whatever the clocks.
        let through = self.device.values().map(|d| d.through).filter(|stamp| *stamp <= presses);
        let known = pressed.chain(released).chain(through).max().unwrap_or(0);
        now_ms.max(known.saturating_add(1))
    }

    /// "Let what your phone holds through", pressed here: a stamp after every
    /// press and release known (a hybrid clock). Returns it.
    pub fn release(&mut self, here: &str, now_ms: i64) -> i64 {
        let stamp = self.next_stamp(now_ms);
        let own = self.device.entry(here.to_string()).or_default();
        own.release = stamp;
        own.at = own.at.max(stamp);
        stamp
    }

    /// "Let everything through" as the latest of its presses says, any
    /// device's but one gone from the sharing: none when never pressed or
    /// stopped. Whether it still lasts is `Lets::lasts`.
    pub fn lets_through(&self) -> Option<Lets> {
        let (from, d) = self.device.iter().filter(|(_, d)| d.through > 0 && !d.gone).max_by_key(|(id, d)| (d.through, (*id).clone()))?;
        (d.through_until != THROUGH_STOPPED).then(|| Lets { at: d.through, until: (d.through_until > 0).then_some(d.through_until), from: from.clone() })
    }

    /// "Let everything through" pressed here at `now_ms`: for `minutes`
    /// (none: until you stop it), or stopped (`on` false). Its stamp after
    /// every press known (a hybrid clock), so that the latest press wins on
    /// every device. Returns it.
    pub fn press_through(&mut self, here: &str, on: bool, minutes: Option<i64>, now_ms: i64) -> i64 {
        let stamp = self.next_stamp(now_ms).max(self.device.values().map(|d| d.through).filter(|t| *t <= now_ms.saturating_add(CLOCK_AHEAD_MS)).max().unwrap_or(0).saturating_add(1));
        let own = self.device.entry(here.to_string()).or_default();
        own.through = stamp;
        own.through_until = match (on, minutes) {
            (false, _) => THROUGH_STOPPED,
            (true, Some(minutes)) => now_ms.saturating_add(minutes.max(1).saturating_mul(60_000)),
            (true, None) => 0,
        };
        own.at = own.at.max(stamp);
        stamp
    }

    /// The latest press known here, of any device but `except` (milliseconds).
    pub fn latest_known(&self, except: Option<&str>) -> i64 {
        self.device.iter().filter(|(id, _)| Some(id.as_str()) != except).map(|(_, d)| d.pressed).max().unwrap_or(0)
    }

    /// A press here, stamped after every press known (a hybrid clock): `until`
    /// in milliseconds, 0 for none. Returns its stamp.
    pub fn press(&mut self, here: &str, on: bool, until: i64, now_ms: i64) -> i64 {
        self.press_via(here, on, until, now_ms, "")
    }

    /// A press here, as `press`, saying where it came from (`VIA_SYSTEM`: this
    /// device's own do-not-disturb, heard as it changed; "": the switch).
    pub fn press_via(&mut self, here: &str, on: bool, until: i64, now_ms: i64, via: &str) -> i64 {
        self.press_state(here, State::of(on), until, false, now_ms, via)
    }

    /// A press of one of the three states here, as `press_via`: `until` its
    /// end (milliseconds; 0 none, never for As usual); `open` for Reachable
    /// "until you turn it off", `until` then its latest end. A Reachable press
    /// writes `on = false`: an older Sioul reads do-not-disturb off.
    pub fn press_state(&mut self, here: &str, state: State, until: i64, open: bool, now_ms: i64, via: &str) -> i64 {
        // After every press and every release known, so that a release seen never shadows this press (F3).
        let stamp = self.next_stamp(now_ms);
        let seen = self.latest_known(Some(here));
        // Reachable carries the As usual it found holding, or the one the Reachable it follows carried (F8);
        // the caller may read it from the readers' reading instead (`held_off_of`, R-5).
        let held_off = held_off_of(self.latest().as_ref(), state);
        let own = self.device.entry(here.to_string()).or_default();
        own.held_off = held_off;
        own.pressed = stamp;
        own.on = state == State::Dnd;
        own.mode = state.id().to_string();
        own.until = if state == State::Usual { 0 } else { until.max(0) };
        own.open = state == State::Reachable && open;
        own.seen = seen;
        own.at = stamp;
        own.via = via.to_string();
        stamp
    }

    /// The switch's "on" this device took from its own do-not-disturb
    /// (`VIA_SYSTEM`: a schedule, one of its modes, turned on there), ended at
    /// `now_ms` by this device's clock, that do-not-disturb having been found
    /// off (`system_cause_ended`). Its end is set (`until`), never a new
    /// press: it ends on every device, an older Sioul included (it reads `on`
    /// and `until`); it holds no reason off, as an As usual would; and a
    /// press made since on another device, not yet known here, still comes
    /// after it. Whether it changed: nothing when this device's last press is
    /// anything else, or has ended already.
    pub fn end_from_system(&mut self, here: &str, now_ms: i64) -> bool {
        let after = self.latest_known(None).saturating_add(1);
        let Some(own) = self.device.get_mut(here) else { return false };
        if own.state() != State::Dnd || own.via != VIA_SYSTEM || (own.until > 0 && own.until <= now_ms) {
            return false;
        }
        own.until = now_ms.max(1);
        // Never before a press already known here: the others read it as written after it.
        own.at = own.at.max(now_ms).max(after);
        true
    }

    /// Written whole, beside it then put in place: never half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Never over a file that does not read: what it holds would be lost (the audit of 24 December 2026).
        crate::filelock::writable_over::<Switch>(path, crate::filelock::Form::Toml)?;
        write_whole(path, &toml::to_string(self).map_err(|e| e.to_string())?)
    }
}

/// What a press of `state` carries of the press that held before it
/// (`Device::held_off`): for Reachable, the As usual it found (its stamp), or
/// the one the Reachable it follows carried; else nothing. A gone device's
/// As usual holds nothing off, so it gives nothing (review of part 3, R-5).
pub fn held_off_of(before: Option<&Press>, state: State) -> i64 {
    match before {
        Some(p) if state == State::Reachable && !p.gone => match p.state {
            State::Usual => p.at,
            State::Reachable => p.held_off,
            State::Dnd => 0,
        },
        _ => 0,
    }
}

/// This device's own table changed under the file's lock, the file read
/// again first: the other devices' tables, brought by the sharing meanwhile,
/// stay as they are. `change` says whether it changed anything; nothing is
/// written otherwise. A file that does not read is left alone, an error.
pub fn change_own(path: &Path, here: &str, change: impl FnOnce(&mut Switch) -> bool) -> Result<Switch, String> {
    crate::filelock::with_lock(path, || {
        let mut switch = Switch::read(path)?;
        if !here.is_empty() && change(&mut switch) {
            // Only this device's table may have changed: the others' are never written from here.
            switch.save(path)?;
        }
        Ok(switch)
    })
}

/// A file written beside its place under a hidden name, then renamed.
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

/// "Let everything through" (docs/do-not-disturb.md): pressed at `at`
/// (milliseconds, the pressing device's hybrid clock), until `until`
/// (milliseconds; none, until you stop it), on the device `from`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lets {
    pub at: i64,
    pub until: Option<i64>,
    pub from: String,
}

impl Lets {
    /// Whether it still lasts at `now_ms` (this device's clock).
    pub fn lasts(&self, now_ms: i64) -> bool {
        self.until.is_none_or(|until| now_ms < until)
    }
}

// ---------------------------------------------------------------- the reasons

/// What each reason's source says now (Unix seconds).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sources {
    /// The pause, since.
    pub paused: Option<i64>,
    /// Free time: since, and when it ends by itself (the night).
    pub free: Option<(i64, i64)>,
    /// Asleep, the night from winding down or a nap: since, until waking.
    pub sleep: Option<(i64, i64)>,
    /// The busy stretch holding now (`busy::holding`): its start and end;
    /// read only while `[dnd] focus` asks for it.
    pub busy: Option<(i64, i64)>,
    /// When the pause was last pressed, on or over (Unix seconds): a pause
    /// pressed after Reachable ends it.
    pub pause_pressed: Option<i64>,
    /// The latest press of the switch the device that pressed the pause knew
    /// of then (milliseconds, `Overrides::pause_saw`): a pause that knew of
    /// Reachable ends it, whatever its clock says (review of part 3, L2).
    pub pause_saw: Option<i64>,
    /// The nights as Health keeps them around now, from winding down to
    /// waking (Unix seconds), naps aside: Reachable's latest end (`reachable_end`).
    pub nights: Vec<(i64, i64)>,
    /// "Let everything through", as the switch says it (`Switch::lets_through`;
    /// `with_switch`): while it lasts, nothing holds and everything comes.
    pub through: Option<Lets>,
}

impl Sources {
    /// The same, with what the switch says of "Let everything through".
    #[must_use]
    pub fn with_switch(mut self, switch: &Switch) -> Sources {
        self.through = switch.lets_through();
        self
    }
}

/// What the reasons' sources say at `now`, from the pauses' overrides and
/// Health's blocks: every reader of the switch builds them so (the window,
/// the listener, the calls' table, `sioul remind --watch`, `sioul watch`,
/// the MCP), a pause ending Reachable in all of them (review of part 3, F7).
pub fn sources_at(overrides: &crate::quiet::Overrides, blocks: &crate::quiet::Blocks, now: &jiff::Zoned) -> Sources {
    sources_for(overrides, blocks, now, &crate::agendas::read_config().dnd)
}

/// `sources_at`, with what turns do-not-disturb on as `settings` says it:
/// the busy stretch read only when it can turn it on (`[dnd] focus`), the
/// agendas being read for it.
pub fn sources_for(overrides: &crate::quiet::Overrides, blocks: &crate::quiet::Blocks, now: &jiff::Zoned, settings: &DndSettings) -> Sources {
    let stamp = now.timestamp().as_second();
    let free = overrides.free_from().map(|since| (since, crate::pause::free_until(since, blocks, now.time_zone())));
    let sleep = blocks.at(stamp, &["sleep", "nap"]).map(|k| (k.start, k.end));
    let busy = if settings.focus { crate::busy::holding(stamp) } else { None };
    let nights = blocks.kept.iter().filter(|k| k.kind == "sleep").map(|k| (k.start, k.end)).collect();
    Sources { paused: overrides.paused_from(), free, sleep, busy, pause_pressed: overrides.paused_since, pause_saw: overrides.pause_saw, nights, through: None }
}

/// The same from the files alone, Health's blocks without the day's events:
/// for what runs without the window (`attention::dnd_from_files`, the MCP).
pub fn sources_from_files(now: &jiff::Zoned) -> Sources {
    sources_from_files_for(now, &crate::agendas::read_config().dnd)
}

/// `sources_from_files`, what turns do-not-disturb on as `settings` says it.
pub fn sources_from_files_for(now: &jiff::Zoned, settings: &DndSettings) -> Sources {
    sources_for(&crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path()), &crate::quiet::Blocks::read(now, &[]), now, settings)
}

/// The devices gone from the sharing by a sealed fact (they left, you forgot
/// them, another replaces them), as this device's window last found them:
/// beside the sharing's memory, ids only, never shared.
pub fn gone_path() -> PathBuf {
    state_dir().join("share").join(GONE_FILE)
}

pub fn gone_devices() -> std::collections::BTreeSet<String> {
    crate::files::read(gone_path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Where `HEARD_FILE` is: beside the sharing's memory.
pub fn heard_path() -> PathBuf {
    state_dir().join("share").join(HEARD_FILE)
}

/// When the sharing last heard from each other device, by id (Unix
/// seconds); none known: empty.
pub fn heard_devices() -> std::collections::BTreeMap<String, i64> {
    crate::files::read(heard_path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// This device's id in the sharing (`share/here.toml`, which the sharing
/// makes once), read only; "" before it shares. What the windowless readers
/// pass to `read_switch` (review 15 R15-3).
pub fn own_id() -> String {
    own_id_in(&state_dir())
}

/// `own_id` of the state folder `state`.
pub fn own_id_in(state: &std::path::Path) -> String {
    #[derive(serde::Deserialize, Default)]
    struct Here {
        #[serde(default)]
        id: String,
    }
    crate::files::read_to_string(state.join("share").join("here.toml")).ok().and_then(|t| toml::from_str::<Here>(&t).ok()).unwrap_or_default().id
}

/// The switch as every reader on this device reads it: the file, the devices
/// gone from the sharing read as `Switch::counted` says (`here`: this
/// device's id, `own_id`; "" where it is not known, the gone being others
/// always, and no device read as silent), another device's own
/// do-not-disturb ended once it is silent (`silent_ended`, by the sharing's
/// heard times). The window, the listener, the calls' table, `sioul remind
/// --watch`, `sioul watch` and the MCP read it so (F1, F7).
pub fn read_switch(here: &str) -> Switch {
    let gone = gone_devices();
    let now = now_ms();
    let switch = Switch::load(&Switch::default_path()).counted(here, &|id| !gone.contains(id)).as_of(now);
    // The heard times, when this device noted them lately; else unknown here, and no device is
    // read as silent (review 16 R16-8: a stale file read a live device as silent).
    let written = crate::files::metadata(heard_path()).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    match heard_if_fresh(written, now, heard_devices) {
        Some(heard) => switch.silent_ended(here, now, &heard),
        None => switch,
    }
}

/// How often this device writes its heard times again even when none changed (`note_heard`),
/// so that a file written within `SILENT_MS` says it exchanged lately.
pub const HEARD_RESTATED_MS: i64 = 3600 * 1000;

/// The heard times (`read`) when their file was written (`written`, Unix milliseconds) within
/// `SILENT_MS` of `now_ms`: this device exchanged lately and wrote them (at least each
/// `HEARD_RESTATED_MS`). None for a file missing or older: whether the others are silent is
/// unknown here, and nothing is ended (review 16 R16-8).
pub fn heard_if_fresh(written: Option<i64>, now_ms: i64, read: impl FnOnce() -> std::collections::BTreeMap<String, i64>) -> Option<std::collections::BTreeMap<String, i64>> {
    let written = written?;
    (now_ms.saturating_sub(written) <= SILENT_MS).then(read)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

impl Switch {
    /// The switch as read at `now_ms` by `here`: another device's
    /// do-not-disturb taken from its own system (`VIA_SYSTEM`), still
    /// holding, from a device silent for longer than `SILENT_MS`, read as
    /// ended `SILENT_MS` after its last word. Its last word: the latest of
    /// its table's write, its press, and when the sharing last heard from it
    /// (`heard`, Unix seconds by id: a device exchanging with its state
    /// steady writes no table, review 15 R15-2), so that a live device is
    /// never read as silent. Never this device's own (its system still
    /// says), nothing when this device is not known (`here` ""), never a
    /// press made with the switch (the person's), nothing written: the
    /// device's next word counts again as it says.
    pub fn silent_ended(mut self, here: &str, now_ms: i64, heard: &std::collections::BTreeMap<String, i64>) -> Switch {
        if here.is_empty() {
            return self;
        }
        for (id, d) in &mut self.device {
            let last = d.at.max(d.pressed).max(heard.get(id).map_or(0, |at| at.saturating_mul(1000)));
            let holding = d.until == 0 || d.until > now_ms;
            if id.as_str() != here && d.pressed > 0 && d.state() == State::Dnd && d.via == VIA_SYSTEM && holding && now_ms.saturating_sub(last) > SILENT_MS {
                d.until = last.saturating_add(SILENT_MS).max(1);
            }
        }
        self
    }

    /// The switch as read at `now_ms` on this device: a press stamped more
    /// than `CLOCK_AHEAD_MS` ahead of this clock (a garbled stamp, a clock a
    /// year ahead) reads as not pressed yet, so that it never wins for ever
    /// (review of part 3, R-8); its Expecting a call too.
    pub fn as_of(mut self, now_ms: i64) -> Switch {
        let bound = now_ms.saturating_add(CLOCK_AHEAD_MS);
        for d in self.device.values_mut() {
            if d.pressed > bound {
                d.pressed = 0;
            }
            if d.through > bound {
                d.through = 0;
            }
            let mut calls = crate::calls::part_of(d);
            if calls.pressed > bound {
                calls.pressed = 0;
                calls.on = false;
                crate::calls::set_part(d, calls);
            }
        }
        self
    }
}

/// A focus session's hold: counting (not paused), from its start until 30
/// minutes past the time chosen (three hours without one); none otherwise.
/// A busy task's timer holds so long (`busy::timer`).
pub fn focus(running: &crate::timelog::Running, now: i64) -> Option<(i64, i64)> {
    if running.paused_at.is_some() || running.start <= 0 {
        return None;
    }
    let lasts = if running.planned > 0 { i64::from(running.planned) * 60 + FOCUS_GRACE } else { FOCUS_OPEN };
    let end = running.start + running.paused.max(0) + lasts;
    (now < end).then_some((running.start, end))
}

/// A reason that holds now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    pub why: Why,
    /// Unix seconds.
    pub since: i64,
    /// When it ends by itself (Unix seconds): the switch's end, waking, Free
    /// time's end, a busy stretch's end; none for the pause and an open switch.
    pub until: Option<i64>,
    /// The device the switch was pressed on; "" for the other reasons.
    pub from: String,
    /// Where the switch's press came from on that device: `VIA_SYSTEM`, its
    /// own do-not-disturb (a schedule, one of its modes, turned on there);
    /// "" the switch, and for the other reasons.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub via: String,
}

/// Why do-not-disturb holds now: every reason that does, the one said first
/// first; and Reachable, while it lasts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Now {
    pub holds: Vec<Held>,
    /// Reachable now: since and until when it lasts (Unix seconds), from
    /// which device, "until you turn it off" or not.
    pub reachable: Option<Reach>,
}

/// Reachable while it lasts (`Now::reachable`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reach {
    /// Unix seconds.
    pub since: i64,
    /// When it ends by itself (Unix seconds); none: until turned off (an older device's press only).
    pub until: Option<i64>,
    /// The device it was pressed on.
    pub from: String,
    /// "Until you turn it off", ending at the latest at `until`.
    pub open: bool,
    /// "Let everything through" (`Sources::through`): every notification
    /// comes at once, the automatons' too, Sioul's own quiet off; `until`
    /// none while it lasts until you stop it.
    pub all: bool,
}

impl Now {
    pub fn on(&self) -> bool {
        !self.holds.is_empty()
    }

    /// The reason said: the first that holds.
    pub fn why(&self) -> Option<Why> {
        self.holds.first().map(|h| h.why)
    }

    pub fn has(&self, why: Why) -> bool {
        self.holds.iter().any(|h| h.why == why)
    }

    /// Whether the switch's own mode holds (sleep, busy, the switch), beside the pauses'.
    pub fn global(&self) -> bool {
        self.holds.iter().any(|h| h.why.global())
    }

    /// The end said: when every reason that holds ends by itself, the last of
    /// them; a busy stretch's end is never said (a timer's is no promise).
    pub fn until(&self) -> Option<i64> {
        if self.holds.is_empty() || self.holds.iter().any(|h| h.until.is_none() || h.why == Why::Busy) {
            return None;
        }
        self.holds.iter().filter_map(|h| h.until).max()
    }

    /// The next time a reason that holds ends by itself (Unix seconds), to look again then.
    pub fn next_end(&self) -> Option<i64> {
        self.holds.iter().filter_map(|h| h.until).min()
    }

    /// The first reason that holds and is not a pause's (sleep, busy, the switch).
    pub fn global_why(&self) -> Option<Why> {
        self.holds.iter().map(|h| h.why).find(|w| w.global())
    }

    /// Whether Sioul's own notifications wait and mail comes only from the
    /// list: the switch or a focus session (sleep and the pauses keep their own
    /// rules, under which nothing is told).
    pub fn gates(&self) -> bool {
        self.has(Why::Busy) || self.has(Why::Manual)
    }
}

/// A change of this device's own do-not-disturb, heard as it happened, against
/// what holds here (`holds`: do-not-disturb on, for any reason): the press it
/// is, `Some(on)`, when the two disagree; none when they agree, which is what
/// Sioul's own changes look like when they come back (docs/do-not-disturb.md,
/// "Both ways"). A change found later, not heard as it happened, is never a
/// press: its time is unknown, and another device may have pressed since.
pub fn heard(holds: bool, system_on: bool) -> Option<bool> {
    (holds != system_on).then_some(system_on)
}

/// Whether the switch's mode is held on this device by its own system alone:
/// the switch's "on", taken from this device's own do-not-disturb (`here`,
/// `VIA_SYSTEM`), is the only reason for that mode (the pause and Free time
/// have modes of their own). Sioul then adds no mode of its own there: the
/// system's cause silences the device already, and a mode of Sioul's would
/// hide its end (Android shows an application only the effective state).
pub fn held_by_system(now: &Now, press: Option<&Press>, here: &str) -> bool {
    let mut global = now.holds.iter().filter(|h| h.why.global());
    let only_manual = matches!((global.next(), global.next()), (Some(h), None) if h.why == Why::Manual);
    only_manual && press.is_some_and(|p| p.on && p.from == here && p.via == VIA_SYSTEM)
}

/// Whether the switch's "on" this device took from its own do-not-disturb
/// has lost its cause, and ends (`Switch::end_from_system`): Sioul's mode is
/// held here by that system alone (`held_by_system`: no mode of Sioul's
/// over it), and the system was found off as Sioul applied it (`found_off`,
/// the do-not-disturb layer's word), whether its change was heard or not.
/// Its end can come unheard: a mode of Sioul's for another reason (the
/// night, a busy stretch) lying over a schedule keeps the system silenced
/// when the schedule ends, so the end shows only once that mode leaves; and
/// a device's word of a change may be lost or late. Until 14 December 2026
/// such an "on" held on every device until someone pressed As usual, and the
/// next night's schedule turned it on again.
pub fn system_cause_ended(now: &Now, press: Option<&Press>, here: &str, found_off: bool) -> bool {
    found_off && held_by_system(now, press, here)
}

/// Whether a reason that began at `since` (Unix seconds) is held off by the
/// switch's latest press: pressed off after it began (As usual, or the
/// switch's off), it is held off until it ends. A press "on" never holds a
/// reason off; Reachable holds the times off while it lasts (`now`), then
/// what the As usual it found held off (`held_off`, F8): what still holds and
/// was not held off turns on again. A gone device's holds nothing. Read by
/// do-not-disturb (`now`) and by each phone's calls' table for a busy
/// stretch (`calls::build`): one rule for both (review of `phones`, H1).
pub fn pressed_off(press: Option<&Press>, since: i64) -> bool {
    press.is_some_and(|p| {
        let off = match p.state {
            _ if p.gone => 0,
            State::Reachable => p.held_off,
            State::Usual => p.at,
            State::Dnd => 0,
        };
        off > since.saturating_mul(1000)
    })
}

/// Why do-not-disturb holds at `now` (Unix seconds), from the reasons'
/// sources, the settings and the switch's latest press. A press "off" made
/// after a reason began holds that reason off until it ends; the pause first,
/// then Free time (never with the pause), sleep, busy, the switch.
pub fn now(settings: &DndSettings, sources: &Sources, press: Option<&Press>, now: i64) -> Now {
    // "Let everything through", while it lasts, lays over everything: nothing holds, every
    // notification comes, as under Reachable and more; what held comes back once it ends.
    // A press of the switch made after it (but a change of the system's own do-not-disturb
    // heard here) or a pause pressed after it ends it: the newer wish wins.
    let ended = |t: &Lets| press.is_some_and(|p| p.at > t.at && p.via != VIA_SYSTEM) || sources.pause_pressed.is_some_and(|at| at.saturating_mul(1000) > t.at);
    if let Some(t) = sources.through.as_ref().filter(|t| t.lasts(now.saturating_mul(1000)) && !ended(t)) {
        let until = t.until.map(|u| (u + 999) / 1000);
        return Now { holds: Vec::new(), reachable: Some(Reach { since: t.at / 1000, until, from: t.from.clone(), open: until.is_none(), all: true }) };
    }
    // Reachable, while it lasts, never past its latest end (F2): never during a pause, and
    // ended by a pause pressed after it, or that knew of it whatever its clock (L2).
    let reachable = press.filter(|p| p.state == State::Reachable && !p.gone).and_then(|p| {
        let end = reachable_end(p.at / 1000, (p.until > 0).then_some(p.until / 1000), &sources.nights);
        let paused_after = sources.pause_pressed.is_some_and(|at| at.saturating_mul(1000) >= p.at) || sources.pause_saw.is_some_and(|saw| saw >= p.at);
        (now < end && sources.paused.is_none() && !paused_after).then(|| Reach { since: p.at / 1000, until: Some(end), from: p.from.clone(), open: p.open, all: false })
    });
    let pressed_off_after = |since: i64| pressed_off(press, since);
    let mut holds = Vec::new();
    let mut add = |why: Why, since: i64, until: Option<i64>| {
        // While Reachable lasts, neither Free time, nor the night, nor a busy stretch turns do-not-disturb on.
        if reachable.is_some() && matches!(why, Why::FreeTime | Why::Sleep | Why::Busy) {
            return;
        }
        if !pressed_off_after(since) {
            holds.push(Held { why, since, until, from: String::new(), via: String::new() });
        }
    };
    if settings.pauses {
        if let Some(since) = sources.paused {
            add(Why::Paused, since, None);
        } else if let Some((since, end)) = sources.free.filter(|(since, end)| *since <= now && now < *end) {
            add(Why::FreeTime, since, Some(end));
        }
    }
    if settings.sleep
        && let Some((since, until)) = sources.sleep.filter(|(_, until)| now < *until)
    {
        add(Why::Sleep, since, Some(until));
    }
    if settings.focus
        && let Some((since, end)) = sources.busy.filter(|(since, end)| *since <= now && now < *end)
    {
        add(Why::Busy, since, Some(end));
    }
    if let Some(p) = press.filter(|p| p.on) {
        let until = (p.until > 0).then_some(p.until / 1000);
        if until.is_none_or(|u| now < u) {
            holds.push(Held { why: Why::Manual, since: p.at / 1000, until, from: p.from.clone(), via: p.via.clone() });
        }
    }
    holds.sort_by_key(|h| h.why);
    Now { holds, reachable }
}

/// The lengths Reachable is pressed for (decision 8 of 18 October 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// Half an hour, an hour, two hours: minutes.
    Minutes(i64),
    /// Until the hours you are in end ("until 17:00").
    HoursEnd,
    /// Until tonight: the night's start.
    Tonight,
    /// Until you turn it off: by day, the night's start at the latest; at night, waking.
    Off,
}

/// When Reachable pressed `now` for `length` ends (Unix seconds), and whether
/// it is "until you turn it off": `hours_end` the end of the hours you are
/// in, `night` the night's start (by day: the next one), `waking` the end of
/// the night you are in (none by day). Pressed at night, "until tonight" and
/// "until you turn it off" last until waking. None when it cannot end: no
/// night known, or an end already past.
pub fn reachable_until(length: Length, now: i64, hours_end: Option<i64>, night: Option<i64>, waking: Option<i64>) -> Option<(i64, bool)> {
    // Its latest end, whatever its length (F2): the night's start by day, waking at night.
    let latest = waking.or(night);
    let end = match (length, waking) {
        (Length::Minutes(minutes), _) => Some(now.saturating_add(minutes.max(1).saturating_mul(60))),
        (Length::HoursEnd, _) => hours_end,
        (Length::Tonight | Length::Off, Some(waking)) => Some(waking),
        (Length::Tonight | Length::Off, None) => night,
    }?;
    let end = latest.map_or(end, |latest| end.min(latest));
    (end > now).then_some((end, length == Length::Off))
}

/// When Reachable pressed at `at` ends at the latest (Unix seconds),
/// whatever its press says, as every reader reads it (decision 8; review of
/// part 3, F2): its own end (`until`; none: an older, a later or a garbled
/// press), and never past the first night's start after it when pressed by
/// day, the waking of the night it was pressed in when pressed at night
/// (`nights`, as Health keeps them), nor `REACHABLE_MOST` after it.
pub fn reachable_end(at: i64, until: Option<i64>, nights: &[(i64, i64)]) -> i64 {
    let night = nights.iter().find(|(start, end)| *start <= at && at < *end).map(|(_, end)| *end).or_else(|| nights.iter().map(|(start, _)| *start).filter(|start| *start > at).min());
    let most = at.saturating_add(REACHABLE_MOST);
    [until, night].into_iter().flatten().fold(most, i64::min)
}

// ---------------------------------------------------------------- where it holds

/// How another device follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Follows {
    /// Do-not-disturb holds there and its system is silenced.
    Silenced,
    /// It holds there, but its system could not be silenced: its own words.
    Cannot(String),
    /// Its news has not come since do-not-disturb began: on its way, at the
    /// sharing's pace (about a minute with a Nextcloud server).
    Behind,
    /// It runs a Sioul that does not know do-not-disturb: no entry in the
    /// devices' registry, no table: it cannot follow until it is updated.
    Older,
    /// Sioul is closed there (a computer, as it quit): it follows nothing
    /// until it starts again.
    Closed,
}

/// Each other device that counts (heard from in the last `LIVE_DAYS` days, by
/// the sharing: `heard`, its id and when, Unix seconds), and how it follows
/// while do-not-disturb holds here, since `since` (milliseconds): a table
/// written before that (by more than `MARGIN_MS`, for clocks that disagree)
/// says what held there before, not now. `registered` says whether a device
/// has its entry in the devices' registry (a Sioul that knows do-not-disturb).
/// A computer as Sioul quit there is closed; a computer said silenced but not
/// heard from for `COMPUTER_QUIET` is waiting for its news (a crash says nothing).
pub fn others(switch: &Switch, here: &str, heard: &[(String, i64)], now: i64, since: i64, registered: &dyn Fn(&str) -> bool) -> Vec<(String, Follows)> {
    let live = |at: i64| now - at <= LIVE_DAYS * 86_400;
    let mut ids: Vec<String> = heard.iter().filter(|(id, at)| id != here && live(*at)).map(|(id, _)| id.clone()).collect();
    // A device whose table here is recent counts too, even if the sharing's notes lag.
    ids.extend(switch.device.iter().filter(|(id, d)| *id != here && d.at > 0 && live(d.at / 1000)).map(|(id, _)| id.clone()));
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .map(|id| {
            // Its latest news: the sharing's note of it, or its table, whichever is later (seconds).
            let news = heard.iter().filter(|(other, _)| *other == id).map(|(_, at)| *at).chain(switch.device.get(&id).map(|d| d.at / 1000)).max().unwrap_or(0);
            let follows = match switch.device.get(&id) {
                Some(d) if d.closed => Follows::Closed,
                Some(d) if d.why.is_empty() || d.at.saturating_add(MARGIN_MS) < since => Follows::Behind,
                Some(d) if d.silenced && d.kind == "computer" && now - news > COMPUTER_QUIET => Follows::Behind,
                Some(d) if d.silenced => Follows::Silenced,
                Some(d) => Follows::Cannot(d.line.clone()),
                None if !registered(&id) => Follows::Older,
                None => Follows::Behind,
            };
            (id, follows)
        })
        .collect()
}

/// What the status line and the details say of do-not-disturb.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Said {
    /// One sentence: "Do not disturb, on every device, until 15:00."; "" when off.
    pub line: String,
    /// Why, in a few words: "While you are busy."
    pub why: String,
    /// A line per device: this one first, then the others.
    pub details: Vec<String>,
    /// Every device that counts follows, and this one is silenced.
    pub everywhere: bool,
    /// This device's system is silenced.
    pub here: bool,
}

/// This device, as `said` words it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Here<'a> {
    /// Its system's do-not-disturb is on for Sioul's.
    pub silenced: bool,
    /// Its system's answer, in its words.
    pub line: &'a str,
    /// The person turned its own do-not-disturb off, unheard, and Sioul leaves
    /// it off until it next turns it on.
    pub turned_off: bool,
}

/// The words of do-not-disturb as it holds now: where (`here`, this device
/// and its system's answer; `others`, as `others` says), until when (`until`,
/// already worded: "15:00", "tomorrow at 07:00"), why. `name_of` names a
/// device by its id, inside a sentence ("your phone", a computer's name,
/// "another device").
pub fn said(now_: &Now, here: Here<'_>, others: &[(String, Follows)], until: &str, name_of: &dyn Fn(&str) -> String, tr: &crate::i18n::Translator) -> Said {
    let (here_silenced, here_line) = (here.silenced, here.line);
    let Some(why) = now_.why() else { return Said::default() };
    let mut args = crate::i18n::args();
    args.set("until", until.to_string());
    let with_until = |key: &str| if until.is_empty() { tr.text(key, None) } else { tr.text(&format!("{key}-until"), Some(&args)) };
    let following = others.iter().filter(|(_, f)| *f == Follows::Silenced).count();
    let everywhere = here_silenced && following == others.len();
    // Every device not silenced yet is one whose news has not come: on its way,
    // not left out. One that cannot be silenced, or an older Sioul, is said as such.
    let not_following: Vec<&Follows> = others.iter().map(|(_, f)| f).filter(|f| **f != Follows::Silenced).collect();
    let waiting = !not_following.is_empty() && not_following.iter().all(|f| **f == Follows::Behind);
    let line = if here.turned_off {
        with_until("dnd-turned-off-here")
    } else if !here_silenced {
        if following > 0 { with_until("dnd-elsewhere") } else { with_until("dnd-own-only") }
    } else if others.is_empty() {
        with_until("dnd-here-only")
    } else if everywhere {
        with_until("dnd-everywhere")
    } else if waiting {
        with_until("dnd-waiting")
    } else if following == 0 {
        with_until("dnd-here-only")
    } else {
        with_until("dnd-not-everywhere")
    };
    // "Here: silenced.", "On your phone: waiting for its news."
    let device = |key: &str, place: String, line: Option<&str>| {
        let mut args = crate::i18n::args();
        args.set("device", place);
        if let Some(line) = line {
            args.set("line", line.to_string());
        }
        tr.text(key, Some(&args))
    };
    let on = |id: &str| {
        let mut args = crate::i18n::args();
        args.set("name", name_of(id));
        tr.text("dnd-device-on", Some(&args))
    };
    let here_name = tr.text("dnd-device-here", None);
    let mut details = vec![if here_silenced { device("dnd-device-silenced", here_name, None) } else { device("dnd-device-cannot", here_name, Some(here_line)) }];
    for (id, follows) in others {
        details.push(match follows {
            Follows::Silenced => device("dnd-device-silenced", on(id), None),
            Follows::Cannot(words) if !words.is_empty() => device("dnd-device-cannot", on(id), Some(words)),
            Follows::Cannot(_) => device("dnd-device-unsilenced", on(id), None),
            Follows::Behind => device("dnd-device-behind", on(id), None),
            Follows::Older => device("dnd-device-older", on(id), None),
            Follows::Closed => device("dnd-device-closed", on(id), None),
        });
    }
    let why_words = match why {
        Why::Manual => {
            let (from, via) = now_.holds.iter().find(|h| h.why == Why::Manual).map(|h| (h.from.clone(), h.via.clone())).unwrap_or_default();
            if from.is_empty() {
                tr.text("dnd-why-manual", None)
            } else {
                let mut args = crate::i18n::args();
                args.set("device", name_of(&from));
                // Taken from that device's own do-not-disturb (a schedule, a mode): said, with how it ends.
                tr.text(if via == VIA_SYSTEM { "dnd-why-system-from" } else { "dnd-why-manual-from" }, Some(&args))
            }
        }
        other => tr.text(&format!("dnd-why-{}", other.id()), None),
    };
    Said { line, why: why_words, details, everywhere, here: here_silenced }
}

// ---------------------------------------------------------------- the list

/// Someone who may reach you during do-not-disturb.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    /// Made once, the same on every device: one entry each in the sharing.
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phones: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emails: Vec<String>,
    /// The contact card they came from (its UID), to find it again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub contact: String,
    /// Where they are starred, as each place said at its last look
    /// (`stars::record`): a phone by its id, a book by "book:" and its
    /// place; "starred", "not-starred" (held there, no star), "absent" (no
    /// contact there holds them).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub starred: std::collections::BTreeMap<String, String>,
    /// What a later version writes here, kept as it is: written back unchanged,
    /// so that this device never sends another version's person as changed.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// "Who may reach you during do-not-disturb".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct People {
    #[serde(default, rename = "person", skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    /// What a later version writes here, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// An address as compared: its address part ("Jane <jane@example.org>"), trimmed, in lower case.
fn address_key(text: &str) -> String {
    let text = text.trim();
    let inner = text.rsplit_once('<').map_or(text, |(_, rest)| rest.trim_end_matches('>'));
    inner.trim().trim_start_matches("mailto:").to_lowercase()
}

/// A new id: the time and a hash keyed at random for this process.
pub fn new_id() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // The time, then 64 bits from the system's secure random source (`ids`):
    // the shape of the ids made before, which stay valid.
    format!("{:x}{:016x}", now.as_secs(), crate::ids::random_u64())
}

impl People {
    pub fn default_path() -> PathBuf {
        config_dir().join(PEOPLE_FILE)
    }

    /// The list as it is; none there is nobody yet. One that does not read is
    /// an error, never an empty list (an edit would otherwise take everyone out
    /// on every device).
    pub fn read(path: &Path) -> Result<People, String> {
        match crate::files::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(People::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// For a question (a mail to tell, a number to look up): what cannot be read is nobody.
    pub fn load(path: &Path) -> People {
        People::read(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Never over a file that does not read: what it holds would be lost (the audit of 24 December 2026).
        crate::filelock::writable_over::<People>(path, crate::filelock::Form::Toml)?;
        write_whole(path, &toml::to_string(self).map_err(|e| e.to_string())?)
    }

    /// Whether mail from this address may come during do-not-disturb.
    pub fn admits_address(&self, address: &str) -> bool {
        let key = address_key(address);
        !key.is_empty() && key.contains('@') && self.people.iter().any(|p| p.emails.iter().any(|e| address_key(e) == key))
    }

    /// Whether this number is someone's on the list (numbers compared as
    /// `phones::key` reads them, `region` for those written without a country).
    pub fn admits_number(&self, number: &str, region: Option<&crate::phones::Region>) -> bool {
        let key = crate::phones::key(number, region);
        crate::phones::is_whole(&key) && self.people.iter().any(|p| p.phones.iter().any(|n| crate::phones::key(n, region) == key))
    }

    /// A person added, or merged into the one already there with one of their
    /// addresses, numbers or their card: their id.
    pub fn add(&mut self, mut person: Person, region: Option<&crate::phones::Region>) -> String {
        person.emails.retain(|e| !address_key(e).is_empty());
        person.phones.retain(|n| !n.trim().is_empty());
        let same = |p: &Person| {
            (!person.contact.is_empty() && p.contact == person.contact)
                || person.emails.iter().any(|e| p.emails.iter().any(|x| address_key(x) == address_key(e)))
                || person.phones.iter().any(|n| {
                    let key = crate::phones::key(n, region);
                    crate::phones::is_whole(&key) && p.phones.iter().any(|x| crate::phones::key(x, region) == key)
                })
        };
        if let Some(known) = self.people.iter_mut().find(|p| same(p)) {
            for email in person.emails {
                if !known.emails.iter().any(|x| address_key(x) == address_key(&email)) {
                    known.emails.push(email.trim().to_string());
                }
            }
            for number in person.phones {
                let key = crate::phones::key(&number, region);
                if !known.phones.iter().any(|x| crate::phones::key(x, region) == key) {
                    known.phones.push(number.trim().to_string());
                }
            }
            if known.name.trim().is_empty() {
                known.name = person.name;
            }
            if known.contact.is_empty() {
                known.contact = person.contact;
            }
            return known.id.clone();
        }
        if person.id.is_empty() {
            person.id = new_id();
        }
        person.emails = person.emails.iter().map(|e| e.trim().to_string()).collect();
        person.phones = person.phones.iter().map(|n| n.trim().to_string()).collect();
        let id = person.id.clone();
        self.people.push(person);
        id
    }

    /// Someone taken off the list; false when they were not on it.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.people.len();
        self.people.retain(|p| p.id != id);
        self.people.len() != before
    }
}

/// Someone blocked comes off Always through (docs/attention.md, Q3: blocked
/// beats Always through, and putting someone on one list takes them off the
/// other): their address and number taken off the people on the list, the
/// person of their card (`card`, its UID) taken off whole; a person left with
/// nothing to reach them by goes. Whether the list changed.
pub fn take_off(people: &mut People, addresses: &[String], numbers: &[String], card: &str, region: Option<&crate::phones::Region>) -> bool {
    let keys: Vec<String> = numbers.iter().map(|n| crate::phones::key(n, region)).filter(|k| crate::phones::is_whole(k)).collect();
    let card = card.trim();
    let mut gone: Vec<String> = Vec::new();
    let mut changed = false;
    for person in &mut people.people {
        let before = (person.emails.len(), person.phones.len());
        person.emails.retain(|e| !addresses.iter().any(|a| address_key(a) == address_key(e)));
        person.phones.retain(|n| !keys.contains(&crate::phones::key(n, region)));
        let whole = !card.is_empty() && person.contact == card;
        if whole || before != (person.emails.len(), person.phones.len()) {
            changed = true;
            if whole || (person.emails.is_empty() && person.phones.is_empty()) {
                gone.push(person.id.clone());
            }
        }
    }
    people.people.retain(|p| !gone.contains(&p.id));
    changed
}

/// The list changed under its lock, read again first: what the sharing
/// brought meanwhile stays. A file that does not read is left alone, an error.
pub fn change_people(path: &Path, change: impl FnOnce(&mut People)) -> Result<People, String> {
    crate::filelock::with_lock(path, || {
        let mut people = People::read(path)?;
        let before = people.clone();
        change(&mut people);
        if people != before {
            people.save(path)?;
        }
        Ok(people)
    })
}

/// Someone from a contact card: their name, numbers and addresses.
pub fn from_contact(contact: &crate::contacts::Contact) -> Person {
    Person {
        id: String::new(),
        name: contact.name.trim().to_string(),
        phones: contact.phones.iter().map(|p| p.value.trim().to_string()).filter(|v| !v.is_empty()).collect(),
        emails: contact.emails.iter().map(|e| e.value.trim().to_string()).filter(|v| !v.is_empty()).collect(),
        contact: contact.uid.clone(),
        starred: std::collections::BTreeMap::new(),
        other: toml::Table::new(),
    }
}

/// People from the Safe list: each address, with its card's name and numbers
/// when a card has it; everyone whose card is in a category on it
/// (`category:Friends`); a card on it (`contact:<UID>`); a number on it
/// (`tel:+33…`). Patterns (`@example.org`, `*@example.org`, `tel:+3319900*`)
/// name nobody: counted, left. A group is read as the lists read it
/// (`porch::in_deciding_group`): the cards of a book whose groups are held
/// back (`held`, `addressbooks::groups_held_back`) are not in it (review V2).
pub fn from_safe(entries: &[String], contacts: &[crate::contacts::Contact], held: &std::collections::BTreeSet<String>) -> (Vec<Person>, usize) {
    let (mut found, mut patterns) = (Vec::new(), 0);
    for entry in entries {
        let entry = entry.trim();
        if let Some(category) = crate::porch::category_of(entry) {
            found.extend(contacts.iter().filter(|c| crate::porch::in_deciding_group(c, category, held)).map(from_contact));
        } else if let Some(uid) = crate::porch::card_of(entry) {
            found.extend(contacts.iter().filter(|c| c.uid.trim() == uid).map(from_contact));
        } else if let Some(number) = crate::porch::number_of(entry).filter(|n| !n.contains('*')) {
            found.push(Person { phones: vec![number.to_string()], ..Person::default() });
        } else if entry.starts_with('@') || !entry.contains('@') || entry.contains('*') {
            patterns += 1;
        } else {
            match crate::contacts::by_address(contacts, entry) {
                Some(card) => found.push(from_contact(card)),
                None => found.push(Person { name: String::new(), emails: vec![entry.to_string()], ..Person::default() }),
            }
        }
    }
    (found, patterns)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decided 22 December 2026 (dnd-stuck finding 4): Sioul closing on a
    /// computer ends the do-not-disturb this computer took from its own
    /// system (`end_from_system`, as `everywhere::closing` asks it before
    /// saying it is closed), and every device reads it ended; a press made
    /// with the switch stays, the person's. A device silent for more than
    /// twelve hours: its own system's do-not-disturb read as ended twelve
    /// hours after its last word by the others, never by itself; eleven
    /// hours, still holding; a press with the switch, still holding.
    #[test]
    fn a_closed_or_silent_device_s_own_do_not_disturb_ends_for_the_others() {
        let h = 3_600_000;
        let none = std::collections::BTreeMap::new();
        // The laptop's Plasma do-not-disturb heard as a press, then Sioul quits there.
        let mut s = Switch::default();
        s.press_via("laptop", true, 0, 10 * h, VIA_SYSTEM);
        assert!(s.latest().is_some_and(|p| p.on && p.until == 0));
        assert!(s.end_from_system("laptop", 11 * h), "closing ends its own system's press");
        s.device.get_mut("laptop").unwrap().closing(false);
        let read = s.clone().silent_ended("phone", 11 * h + 1, &none);
        let p = read.latest().unwrap();
        assert!(p.on && p.until == 11 * h && p.until <= 11 * h + 1, "ended on every device: {p:?}");
        // A press with the switch on the laptop: Sioul quitting leaves it, the person's.
        let mut manual = Switch::default();
        manual.press("laptop", true, 0, 10 * h);
        assert!(!manual.end_from_system("laptop", 11 * h));
        // The phone's schedule heard at 22:00, then the phone dies: silent.
        let mut night = Switch::default();
        night.press_via("phone", true, 0, 22 * h, VIA_SYSTEM);
        let eleven = night.clone().silent_ended("desk", 33 * h, &none);
        assert_eq!(eleven.latest().unwrap().until, 0, "eleven hours: still holding");
        let thirteen = night.clone().silent_ended("desk", 35 * h, &none);
        assert_eq!(thirteen.latest().unwrap().until, 34 * h, "ended twelve hours after its last word");
        assert_eq!(night.clone().silent_ended("phone", 35 * h, &none).latest().unwrap().until, 0, "never by itself: its system still says");
        let mut pressed = Switch::default();
        pressed.press("phone", true, 0, 22 * h);
        assert_eq!(pressed.silent_ended("desk", 40 * h, &none).latest().unwrap().until, 0, "a press with the switch stays");
        // Its next word counts again: a later write of its table.
        let mut written = night.clone();
        written.device.get_mut("phone").unwrap().at = 34 * h + 5;
        assert_eq!(written.silent_ended("desk", 35 * h, &none).latest().unwrap().until, 0);
        // Review 15 R15-2: a live phone kept in do-not-disturb overnight by its bedtime, its table
        // unwritten (its state steady), still exchanging: the sharing heard it an hour ago (Unix
        // seconds), never read as silent; heard thirteen hours ago, silent.
        let heard = std::collections::BTreeMap::from([("phone".to_string(), (35 * h - h) / 1000)]);
        assert_eq!(night.clone().silent_ended("desk", 35 * h, &heard).latest().unwrap().until, 0, "live: held");
        let long_ago = std::collections::BTreeMap::from([("phone".to_string(), (22 * h) / 1000)]);
        assert_eq!(night.clone().silent_ended("desk", 35 * h, &long_ago).latest().unwrap().until, 34 * h, "silent: ended");
        // Review 15 R15-3: a reader that does not know which device it is reads no device as silent.
        assert_eq!(night.silent_ended("", 35 * h, &none).latest().unwrap().until, 0, "unknown here: nothing ended");
    }

    /// Review 16 R16-8: heard times are trusted only from a file this device wrote within
    /// `SILENT_MS`; missing or older, unknown: the phone's own readers, its window not opened for
    /// a day, read no live computer as silent.
    #[test]
    fn an_old_heard_file_is_unknown_never_silent() {
        let h = 3_600_000;
        let map = || std::collections::BTreeMap::from([("desk".to_string(), 1)]);
        assert_eq!(heard_if_fresh(None, 40 * h, map), None, "no file: unknown");
        assert_eq!(heard_if_fresh(Some(40 * h - 13 * h), 40 * h, map), None, "written thirteen hours ago: unknown");
        assert_eq!(heard_if_fresh(Some(40 * h - h), 40 * h, map), Some(map()), "written an hour ago: read");
        assert!(HEARD_RESTATED_MS < SILENT_MS, "restated well within the silence's bound");
        // Unknown: the switch is read as it is, a device's own do-not-disturb held.
        let mut night = Switch::default();
        night.press_via("phone", true, 0, 22 * h, VIA_SYSTEM);
        let read = heard_if_fresh(None, 35 * h, map).map_or_else(|| night.clone(), |heard| night.clone().silent_ended("desk", 35 * h, &heard));
        assert_eq!(read.latest().unwrap().until, 0, "held");
    }

    /// The windowless readers' own id (review 15 R15-3): `share/here.toml`'s, read only; "" before it shares.
    #[test]
    fn the_windowless_readers_know_their_own_device() {
        let state = std::env::temp_dir().join(format!("sioul-own-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        assert_eq!(own_id_in(&state), "");
        std::fs::create_dir_all(state.join("share")).unwrap();
        std::fs::write(state.join("share").join("here.toml"), "id = \"d-1\"\nmachine = \"m\"\n").unwrap();
        assert_eq!(own_id_in(&state), "d-1");
        let _ = std::fs::remove_dir_all(&state);
    }

    use crate::i18n::Translator;

    fn device(pressed: i64, on: bool, seen: i64) -> Device {
        Device { pressed, on, seen, ..Device::default() }
    }

    /// This device as `said` reads it: silenced or not, with its system's words.
    fn at(silenced: bool, line: &str) -> Here<'_> {
        Here { silenced, line, turned_off: false }
    }

    fn switch(devices: &[(&str, Device)]) -> Switch {
        Switch { device: devices.iter().map(|(id, d)| (id.to_string(), d.clone())).collect(), ..Switch::default() }
    }

    #[test]
    fn the_latest_press_wins_whatever_device_made_it() {
        // The desktop turned it on, the phone off later having seen it: off.
        let s = switch(&[("desk", device(1_000_000, true, 0)), ("phone", device(1_200_000, false, 1_000_000))]);
        let latest = s.latest().unwrap();
        assert!(!latest.on && latest.from == "phone");
        // Then the desktop on again: on.
        let s = switch(&[("desk", device(1_300_000, true, 1_200_000)), ("phone", device(1_200_000, false, 1_000_000))]);
        assert!(s.latest().unwrap().on);
        // Nobody pressed: nothing.
        assert_eq!(Switch::default().latest(), None);
    }

    #[test]
    fn a_press_after_seeing_another_comes_after_it_whatever_the_clocks() {
        let mut s = switch(&[("phone", device(5_000_000, true, 0))]);
        // This computer's clock is two minutes behind the phone's: its press
        // still comes after the one it saw.
        let stamp = s.press("desk", false, 0, 5_000_000 - 120_000);
        assert_eq!(stamp, 5_000_001);
        assert_eq!(s.device["desk"].seen, 5_000_000);
        let latest = s.latest().unwrap();
        assert!(!latest.on && latest.from == "desk");
    }

    #[test]
    fn two_presses_that_did_not_see_each_other_within_a_minute_turn_it_on() {
        // On at the desktop, off on the phone 40 s later without having seen it: on.
        let s = switch(&[("desk", device(10_000_000, true, 0)), ("phone", device(10_040_000, false, 0))]);
        let latest = s.latest().unwrap();
        assert!(latest.on && latest.from == "desk");
        // Two minutes apart: the later one.
        let s = switch(&[("desk", device(10_000_000, true, 0)), ("phone", device(10_120_000, false, 0))]);
        assert!(!s.latest().unwrap().on);
        // Within the minute but seen: the later one.
        let s = switch(&[("desk", device(10_000_000, true, 0)), ("phone", device(10_040_000, false, 10_000_000))]);
        assert!(!s.latest().unwrap().on);
        // Off first, on after, within the minute: on, as the later.
        let s = switch(&[("desk", device(10_000_000, false, 0)), ("phone", device(10_040_000, true, 0))]);
        assert!(s.latest().unwrap().on);
    }

    fn pressed(pressed: i64, state: State, seen: i64) -> Device {
        Device { pressed, on: state == State::Dnd, mode: state.id().into(), seen, ..Device::default() }
    }

    fn reachable(at_s: i64, until_s: i64) -> Press {
        Press { at: at_s * 1000, on: false, until: until_s * 1000, from: "phone".into(), via: String::new(), state: State::Reachable, open: false, held_off: 0, gone: false }
    }

    /// Part 3 of "What reaches you" (decisions 6 to 12): presses on two and
    /// three devices, in every order, within the minute's margin and not
    /// knowing each other: the quieter state wins (Do not disturb, then As
    /// usual, then Reachable); a minute apart, or seen, the later.
    #[test]
    fn the_quieter_of_three_states_wins_within_the_minute() {
        for a in State::ALL {
            for b in State::ALL {
                let s = switch(&[("desk", pressed(10_000_000, a, 0)), ("phone", pressed(10_030_000, b, 0))]);
                assert_eq!(s.latest().unwrap().state, a.max(b), "{a:?} then {b:?}, unseen");
                let seen = switch(&[("desk", pressed(10_000_000, a, 0)), ("phone", pressed(10_030_000, b, 10_000_000))]);
                assert_eq!(seen.latest().unwrap().state, b, "{a:?} then {b:?}, seen");
                let far = switch(&[("desk", pressed(10_000_000, a, 0)), ("phone", pressed(10_090_000, b, 0))]);
                assert_eq!(far.latest().unwrap().state, b, "{a:?} then {b:?}, past the minute");
                for c in State::ALL {
                    let three = switch(&[("desk", pressed(10_000_000, a, 0)), ("laptop", pressed(10_020_000, b, 0)), ("phone", pressed(10_040_000, c, 0))]);
                    let latest = three.latest().unwrap();
                    assert_eq!(latest.state, a.max(b).max(c), "{a:?}, {b:?}, {c:?}");
                    assert_eq!(latest.on, latest.state == State::Dnd);
                }
            }
        }
        // The winner's own end and device.
        let s = switch(&[("desk", Device { until: 12_000_000, ..pressed(10_000_000, State::Dnd, 0) }), ("phone", pressed(10_030_000, State::Reachable, 0))]);
        let latest = s.latest().unwrap();
        assert_eq!((latest.from.as_str(), latest.until, latest.state), ("desk", 12_000_000, State::Dnd));
    }

    /// An older Sioul's press says its state by `on` alone; a word this
    /// version does not know reads so too. A Reachable press writes `on =
    /// false`, read as do-not-disturb off by an older Sioul; its words are
    /// written and read back, the rest kept.
    #[test]
    fn an_older_press_reads_by_its_on_and_reachable_writes_off() {
        let old: Switch = toml::from_str("[device.a]\npressed = 5\non = true\n[device.b]\npressed = 3\non = false\nmode = \"later-state\"\n").unwrap();
        assert_eq!((old.device["a"].state(), old.device["b"].state()), (State::Dnd, State::Usual));
        let mut s = Switch::default();
        s.press_state("phone", State::Reachable, 7_200_000, true, 3_600_000, "");
        let own = &s.device["phone"];
        assert_eq!((own.on, own.mode.as_str(), own.until, own.open), (false, "reachable", 7_200_000, true));
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("mode = \"reachable\"") && text.contains("open = true"), "{text}");
        let back: Switch = toml::from_str(&text).unwrap();
        assert_eq!((back.latest().unwrap().state, back.latest().unwrap().open), (State::Reachable, true));
        // As usual has no end; the plain switch writes its state too.
        s.press_state("phone", State::Usual, 9_000_000, true, 3_700_000, "");
        assert_eq!((s.device["phone"].until, s.device["phone"].open, s.device["phone"].mode.as_str()), (0, false, "usual"));
        s.press("desk", true, 0, 3_800_000);
        assert_eq!(s.device["desk"].mode, "dnd");
    }

    /// Reachable while it lasts: neither the night, nor a focus session, nor
    /// Free time turns do-not-disturb on, before or during it; it holds no
    /// pause off and none holds during a pause; a pause pressed after it ends
    /// it for good; past its end, what began meanwhile holds.
    #[test]
    fn reachable_holds_off_the_times_and_a_pause_ends_it() {
        let settings = DndSettings { sleep: true, focus: true, pauses: true, ..DndSettings::default() };
        let press = reachable(1_000, 8_000);
        let before = Sources { sleep: Some((500, 9_000)), busy: Some((600, 9_000)), free: Some((700, 9_000)), ..Sources::default() };
        let held = now(&settings, &before, Some(&press), 2_000);
        assert!(!held.on() && held.reachable.as_ref().is_some_and(|r| r.since == 1_000 && r.until == Some(8_000)), "{held:?}");
        let during = Sources { sleep: Some((1_500, 9_000)), busy: Some((1_600, 9_000)), free: Some((1_700, 9_000)), ..Sources::default() };
        assert!(!now(&settings, &during, Some(&press), 2_000).on());
        // Past its end: what began meanwhile holds, and what began before it and still holds turns on again.
        let after = now(&settings, &during, Some(&press), 8_000);
        assert!(after.reachable.is_none() && after.has(Why::Sleep) && after.has(Why::Busy), "{after:?}");
        let again = now(&settings, &before, Some(&press), 8_000);
        assert!(again.has(Why::Sleep) && again.has(Why::Busy) && again.has(Why::FreeTime), "{again:?}");
        // A pause now: no Reachable, and the pause holds, though begun before the press.
        let paused = Sources { paused: Some(500), pause_pressed: Some(500), ..Sources::default() };
        let held = now(&settings, &paused, Some(&press), 2_000);
        assert!(held.reachable.is_none() && held.has(Why::Paused));
        // A pause pressed after it, over now: Reachable ended for good.
        let over = Sources { pause_pressed: Some(1_500), ..Sources::default() };
        assert!(now(&settings, &over, Some(&press), 2_000).reachable.is_none());
        // A pause before it, over: Reachable holds.
        let earlier = Sources { pause_pressed: Some(900), ..Sources::default() };
        assert!(now(&settings, &earlier, Some(&press), 2_000).reachable.is_some());
        // As usual pressed during the pause holds it off, as the switch's off does.
        let usual = Press { state: State::Usual, ..press.clone() };
        assert!(!now(&settings, &Sources { paused: Some(500), ..Sources::default() }, Some(&usual), 2_000).on());
        // The phone's own do-not-disturb heard on while Reachable: a press of Do not disturb; off: no press.
        assert_eq!((heard(false, true), heard(false, false)), (Some(true), None));
    }

    /// "Let everything through" (asked for on 2 December 2026): for a quarter
    /// of an hour, ending by itself, or until stopped; it lays over every
    /// reason and the switch's own press, which come back as they were; the
    /// latest press of any device wins; what the phone held comes at once,
    /// once; an older table keeps its fields.
    #[test]
    fn letting_everything_through_lays_over_and_ends_by_itself_or_when_stopped() {
        let settings = DndSettings { sleep: true, focus: true, pauses: true, ..DndSettings::default() };
        let dnd = Press { at: 500_000, on: true, until: 0, from: "desk".into(), via: String::new(), state: State::Dnd, open: false, held_off: 0, gone: false };
        let mut s = switch(&[("desk", Device { pressed: 500_000, on: true, mode: "dnd".into(), ..Device::default() })]);
        // Pressed on the phone at 1 000 s for a quarter of an hour.
        let stamp = s.press_through("phone", true, Some(THROUGH_MINUTES), 1_000_000);
        assert!(stamp > 500_000);
        let lets = s.lets_through().unwrap();
        assert_eq!((lets.until, lets.from.as_str()), (Some(1_000_000 + 15 * 60_000), "phone"));
        let sources = Sources { sleep: Some((900, 9_000)), paused: Some(800), ..Sources::default() }.with_switch(&s);
        let during = now(&settings, &sources, Some(&dnd), 1_100);
        assert!(!during.on() && during.holds.is_empty(), "nothing holds: {during:?}");
        let reach = during.reachable.as_ref().unwrap();
        assert!(reach.all && reach.until == Some(1_900) && !reach.open, "{reach:?}");
        // A quarter of an hour on: the pause, sleep and the switch's own press hold again, as they were.
        let after = now(&settings, &sources, Some(&dnd), 1_900);
        assert!(after.reachable.is_none() && after.has(Why::Paused) && after.has(Why::Sleep) && after.has(Why::Manual), "{after:?}");
        // What the phone held before it comes at once, once: its own release key.
        assert!(s.release_stamps().contains(&(format!("phone{THROUGH_RELEASE}"), stamp)));
        // Until stopped: it lasts, a day on too; stopped from the computer, a later press: over.
        s.press_through("phone", true, None, 2_000_000);
        let open = now(&settings, &Sources::default().with_switch(&s), Some(&dnd), 2_000 + 86_400);
        assert!(open.reachable.as_ref().is_some_and(|r| r.all && r.until.is_none() && r.open) && !open.on());
        s.press_through("desk", false, None, 2_500_000);
        assert_eq!(s.lets_through(), None);
        assert!(now(&settings, &Sources::default().with_switch(&s), Some(&dnd), 2_600).has(Why::Manual));
        assert!(!s.release_stamps().iter().any(|(key, _)| key.ends_with(THROUGH_RELEASE)));
        // A press another device made later wins over a stop it did not see.
        s.press_through("phone", true, Some(15), 2_600_000);
        assert_eq!(s.lets_through().map(|l| l.from), Some("phone".to_string()));
        // A press of the switch made after it ends it (the tile's Do not disturb, As usual, Reachable),
        // stamped after it even from a clock behind; the system's own change heard does not.
        let lets = s.lets_through().unwrap();
        let sources = Sources::default().with_switch(&s);
        assert!(s.next_stamp(2_590_000) > lets.at, "a press made after it is stamped after it");
        let later = Press { at: s.next_stamp(2_590_000), from: "desk".into(), ..dnd.clone() };
        assert!(now(&settings, &sources, Some(&later), 2_610).has(Why::Manual), "Do not disturb pressed after it holds");
        let usual = Press { on: false, state: State::Usual, ..later.clone() };
        assert!(!now(&settings, &sources, Some(&usual), 2_610).reachable.is_some_and(|r| r.all), "As usual pressed after it ends it");
        let heard = Press { via: VIA_SYSTEM.into(), ..later.clone() };
        assert!(now(&settings, &sources, Some(&heard), 2_610).reachable.is_some_and(|r| r.all), "the system's own change heard does not end it");
        assert!(now(&settings, &sources, Some(&dnd), 2_610).reachable.is_some_and(|r| r.all), "a press before it does not end it");
        // A pause pressed after it ends it; one going on when it was pressed does not.
        let paused_after = Sources { paused: Some(2_605), pause_pressed: Some(2_605), ..sources.clone() };
        assert!(now(&settings, &paused_after, Some(&dnd), 2_610).has(Why::Paused));
        let paused_before = Sources { paused: Some(2_500), pause_pressed: Some(2_500), ..sources.clone() };
        assert!(now(&settings, &paused_before, Some(&dnd), 2_610).reachable.is_some_and(|r| r.all));
        // A device gone from the sharing lets nothing through.
        let counted = s.counted("desk", &|id| id != "phone");
        assert_eq!(counted.lets_through(), None);
        // An older Sioul (0.1.0 keeps what it does not know beside its table) writes it back unchanged.
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("through = ") && text.contains("through_until = "), "{text}");
        let back: Switch = toml::from_str(&text).unwrap();
        assert_eq!(back.lets_through(), s.lets_through());
    }

    /// Reachable's lengths (decision 8): half an hour to two hours; until
    /// the hours end; until tonight; until you turn it off, by day ending at
    /// the night's start at the latest, said so; pressed at night, until
    /// waking.
    #[test]
    fn reachable_ends_as_its_length_says() {
        let (now_s, hours_end, night, waking) = (36_000, 61_200, 81_000, 111_600);
        assert_eq!(reachable_until(Length::Minutes(30), now_s, Some(hours_end), Some(night), None), Some((now_s + 1_800, false)));
        assert_eq!(reachable_until(Length::Minutes(120), now_s, Some(hours_end), Some(night), None), Some((now_s + 7_200, false)));
        assert_eq!(reachable_until(Length::HoursEnd, now_s, Some(hours_end), Some(night), None), Some((hours_end, false)));
        assert_eq!(reachable_until(Length::Tonight, now_s, Some(hours_end), Some(night), None), Some((night, false)));
        assert_eq!(reachable_until(Length::Off, now_s, Some(hours_end), Some(night), None), Some((night, true)), "by day: at the latest the night's start");
        let asleep = 90_000;
        assert_eq!(reachable_until(Length::Off, asleep, None, Some(night + 86_400), Some(waking)), Some((waking, true)), "at night: until waking");
        assert_eq!(reachable_until(Length::Tonight, asleep, None, Some(night + 86_400), Some(waking)), Some((waking, false)));
        assert_eq!(reachable_until(Length::Off, now_s, None, None, None), None, "no night known: no end, not offered");
        assert_eq!(reachable_until(Length::HoursEnd, now_s, Some(now_s - 1), Some(night), None), None);
    }

    /// The release asked of the phone, by device: a Reachable press while it
    /// is the one that holds, or "Let what your phone holds through" on a
    /// computer, stamped after every press and release known; a device gone
    /// from the sharing releases nothing.
    #[test]
    fn releases_are_asked_by_device_and_the_gone_release_nothing() {
        let mut s = switch(&[("phone", pressed(1_000_000, State::Usual, 0))]);
        assert!(s.release_stamps().is_empty());
        let stamp = s.release("desk", 900_000);
        assert_eq!((stamp, s.release_stamps()), (1_000_001, vec![("desk".to_string(), 1_000_001)]), "after every press known, whatever the clock");
        s.press_state("laptop", State::Reachable, 9_000_000, false, 2_000_000, "");
        assert_eq!(s.release_stamps(), vec![("desk".to_string(), 1_000_001), (format!("laptop{REACHABLE_RELEASE}"), 2_000_000)]);
        // A quieter press unseen within the minute holds: no release from the Reachable one.
        s.device.insert("phone".into(), pressed(1_970_000, State::Dnd, 0));
        assert_eq!((s.latest().unwrap().state, s.release_stamps()), (State::Dnd, vec![("desk".to_string(), 1_000_001)]));
        // The desk gone from the sharing: its release passed over.
        assert!(s.counted("phone", &|id| id != "desk").release_stamps().is_empty());
        assert!(s.counted("phone", &|_| false).device.contains_key("phone"), "this device always");
    }

    /// Review of part 3, F1: the phone pressed Do not disturb until turned
    /// off three days ago; the old laptop pressed As usual two days ago,
    /// having seen it. The old laptop gone from the sharing (forgotten,
    /// replaced, left), its press still ends the phone's: As usual, read as
    /// such, never the Do not disturb nobody chose now. A gone device's
    /// Reachable or Do not disturb is As usual too, holds nothing off, and
    /// is no device that follows.
    #[test]
    fn a_gone_device_s_press_still_ends_what_came_before_it() {
        const DAY: i64 = 86_400_000;
        let t = 1_790_000_000_000;
        let settings = DndSettings { focus: true, ..DndSettings::default() };
        let s = switch(&[("phone", pressed(t - 3 * DAY, State::Dnd, 0)), ("old-laptop", pressed(t - 2 * DAY, State::Usual, t - 3 * DAY))]);
        let gone = s.counted("phone", &|id| id != "old-laptop");
        let latest = gone.latest().unwrap();
        assert_eq!((latest.from.as_str(), latest.state, latest.gone), ("old-laptop", State::Usual, true));
        assert!(!now(&settings, &Sources::default(), Some(&latest), t / 1000).on(), "no Do not disturb back");
        // Its last press was Reachable, or Do not disturb, a minute ago: As usual, nothing held off nor released.
        for state in [State::Reachable, State::Dnd] {
            let mut late = switch(&[("phone", pressed(t - 3 * DAY, State::Usual, 0)), ("old-laptop", Device { until: t + DAY, release: t, at: t, ..pressed(t - MARGIN_MS, state, t - 3 * DAY) })]);
            late.device.get_mut("old-laptop").unwrap().open = true;
            let read = late.counted("phone", &|id| id != "old-laptop");
            let p = read.latest().unwrap();
            let focus = Sources { busy: Some((t / 1000 - 3600, t / 1000 + 3600)), ..Sources::default() };
            let held = now(&settings, &focus, Some(&p), t / 1000);
            assert!(held.reachable.is_none() && held.has(Why::Busy) && !held.has(Why::Manual), "{state:?}: {held:?}");
            assert!(read.release_stamps().is_empty());
            assert!(others(&read, "phone", &[], t / 1000, t, &|_| true).is_empty(), "no device that follows");
        }
    }

    /// Review of part 3, F2: Reachable never lasts past the night's start
    /// when pressed by day, nor past waking at night, nor a day after it was
    /// pressed, whatever its press says (a length of two hours 45 minutes
    /// before the night; a press with no end; one a year ahead).
    #[test]
    fn reachable_never_outlives_its_latest_end() {
        let settings = DndSettings { sleep: true, focus: true, ..DndSettings::default() };
        let night = (90_000, 90_000 + 8 * 3600);
        let nights = vec![night, (night.0 + 86_400, night.1 + 86_400)];
        // Two hours, 45 minutes before the night: until the night's start, said so by its end.
        let at = night.0 - 45 * 60;
        assert_eq!(reachable_until(Length::Minutes(120), at, None, Some(night.0), None), Some((night.0, false)));
        // At night, two hours half an hour before waking: until waking.
        assert_eq!(reachable_until(Length::Minutes(120), night.1 - 1800, None, Some(night.0 + 86_400), Some(night.1)), Some((night.1, false)));
        // A press written before the cap, for two hours: the night's do-not-disturb holds at its start.
        let older = reachable(at, at + 7200);
        let asleep = Sources { sleep: Some(night), nights: nights.clone(), ..Sources::default() };
        let held = now(&settings, &asleep, Some(&older), night.0 + 1800);
        assert!(held.reachable.is_none() && held.has(Why::Sleep), "{held:?}");
        assert_eq!(now(&settings, &Sources { nights: nights.clone(), ..Sources::default() }, Some(&older), at + 60).reachable.and_then(|r| r.until), Some(night.0), "its end said as the night's start");
        // No end (a later or garbled press): the night's start; with no night known, a day.
        let open = reachable(at, 0);
        assert!(now(&settings, &asleep, Some(&open), night.0 + 60).reachable.is_none());
        assert!(now(&settings, &Sources::default(), Some(&open), at + REACHABLE_MOST - 1).reachable.is_some());
        assert!(now(&settings, &Sources::default(), Some(&open), at + REACHABLE_MOST).reachable.is_none());
        // A year ahead: ten nights on, asleep, do-not-disturb holds.
        let far = reachable(at, at + 365 * 86_400);
        let tenth = (night.0 + 10 * 86_400, night.1 + 10 * 86_400);
        let held = now(&settings, &Sources { sleep: Some(tenth), nights: vec![tenth], ..Sources::default() }, Some(&far), tenth.0 + 60);
        assert!(held.reachable.is_none() && held.on(), "{held:?}");
        assert_eq!(reachable_end(at, Some(i64::MAX), &[]), at + REACHABLE_MOST, "never overflows");
        assert_eq!(reachable_end(i64::MAX - 10, None, &[]), i64::MAX);
    }

    /// Review of part 3, F8: Reachable's end goes back to what held before
    /// it was pressed. As usual pressed during a focus session (or at night)
    /// held it off; Reachable pressed after, on the same device or another,
    /// carries that hold-off, so that once Reachable is over the session (or
    /// the night) stays held off until it ends. Without an As usual before,
    /// a reason begun before Reachable holds again at its end (choice 1).
    #[test]
    fn reachable_s_end_keeps_what_as_usual_held_off() {
        let t = 1_790_000_000_000;
        const MIN: i64 = 60_000;
        let settings = DndSettings { focus: true, sleep: true, ..DndSettings::default() };
        let focus = Sources { busy: Some((t / 1000, t / 1000 + 4 * 3600)), ..Sources::default() };
        for other in ["phone", "desk"] {
            let mut s = switch(&[("phone", pressed(t + 30 * MIN, State::Usual, 0))]);
            let at = |s: &Switch, m: i64| now(&settings, &focus, s.latest().as_ref(), (t + m * MIN) / 1000);
            assert!(!at(&s, 45).on());
            s.press_state(other, State::Reachable, t + 90 * MIN, false, t + 60 * MIN, "");
            assert_eq!(s.device[other].held_off, t + 30 * MIN);
            let during = at(&s, 75);
            assert!(!during.on() && during.reachable.is_some());
            assert!(!at(&s, 95).on(), "Reachable over, on {other}: the session stays held off");
            // Reachable pressed again, its length changed: the hold-off carried on.
            s.press_state(other, State::Reachable, t + 120 * MIN, false, t + 100 * MIN, "");
            assert_eq!(s.device[other].held_off, t + 30 * MIN);
        }
        // At night: As usual at 23:00, Reachable 23:30 to 00:00: the night stays held off.
        let night = Sources { sleep: Some((t / 1000 - 1800, t / 1000 + 8 * 3600)), nights: vec![(t / 1000 - 1800, t / 1000 + 8 * 3600)], ..Sources::default() };
        let mut s = switch(&[("phone", pressed(t, State::Usual, 0))]);
        s.press_state("phone", State::Reachable, t + 60 * MIN, false, t + 30 * MIN, "");
        assert!(!now(&settings, &night, s.latest().as_ref(), (t + 65 * MIN) / 1000).on());
        // No As usual before: the session begun before holds again at Reachable's end (choice 1).
        let mut plain = Switch::default();
        plain.press_state("phone", State::Reachable, t + 90 * MIN, false, t + 60 * MIN, "");
        assert_eq!(plain.device["phone"].held_off, 0);
        assert!(now(&settings, &focus, plain.latest().as_ref(), (t + 95 * MIN) / 1000).has(Why::Busy));
        // After Do not disturb, nothing held off either.
        let mut after_dnd = switch(&[("desk", pressed(t, State::Dnd, 0))]);
        after_dnd.press_state("phone", State::Reachable, t + 90 * MIN, false, t + 60 * MIN, "");
        assert_eq!(after_dnd.device["phone"].held_off, 0);
    }

    /// Review of part 3, F3: release stamps never block one another. A
    /// computer ten minutes ahead releases; the phone's Reachable pressed
    /// after it, having seen it, comes after it and releases too; another
    /// device's, which had not seen it, is applied apart. A stamp at the end
    /// of time (a garbled table) is passed over, said once, and never drags
    /// the clock along: the next releases apply, nothing overflows.
    #[test]
    fn release_stamps_never_block_one_another() {
        use crate::appnotes::Ledger;
        let t = 1_790_000_000_000;
        const MIN: i64 = 60_000;
        let now_s = t / 1000;
        let mut s = switch(&[("phone", pressed(t - 86_400_000, State::Usual, 0))]);
        let ahead = s.release("laptop", t + 10 * MIN);
        let mut ledger = Ledger::default();
        assert!(ledger.apply_releases(&s.release_stamps(), now_s).0);
        let pressed_at = s.press_state("phone", State::Reachable, t + 62 * MIN, false, t + 2 * MIN, "");
        assert!(pressed_at > ahead, "the phone's press after the release it saw");
        assert!(ledger.apply_releases(&s.release_stamps(), now_s + 120).0, "and it releases");
        // A tablet that had not seen the laptop's release: its own Reachable, apart.
        let mut unseen = switch(&[("tablet", Device { pressed: t + 3 * MIN, mode: State::Reachable.id().into(), until: t + 60 * MIN, ..Device::default() })]);
        unseen.device.insert("laptop".into(), s.device["laptop"].clone());
        assert!(ledger.apply_releases(&unseen.release_stamps(), now_s + 180).0, "never shadowed by another device's stamp");
        // The end of time.
        let mut odd = switch(&[("phone", pressed(t - 86_400_000, State::Usual, 0)), ("odd", Device { release: i64::MAX, ..pressed(t - 86_400_000, State::Usual, 0) })]);
        let mut ledger = Ledger::default();
        assert_eq!(ledger.apply_releases(&odd.release_stamps(), now_s), (false, vec!["odd".to_string()]), "passed over, said");
        assert_eq!(ledger.apply_releases(&odd.release_stamps(), now_s + 1), (false, vec![]), "said once");
        let desk = odd.release("desk", t + MIN);
        assert_eq!(desk, t + MIN, "the clock never follows a stamp a day ahead");
        assert!(ledger.apply_releases(&odd.release_stamps(), now_s + 60).0);
        let press = odd.press_state("phone", State::Reachable, t + 62 * MIN, false, t + 2 * MIN, "");
        assert!(press < i64::MAX && press > desk);
        assert!(ledger.apply_releases(&odd.release_stamps(), now_s + 120).0);
        assert_eq!(odd.next_stamp(i64::MAX), i64::MAX, "saturates");
    }

    /// Review of part 3, L1: three devices within the minute: A presses Do
    /// not disturb, B Reachable having seen it, C As usual having seen
    /// neither. A's press, which B overrode knowingly, never comes back: C's
    /// As usual holds.
    #[test]
    fn a_press_overridden_knowingly_never_comes_back() {
        let t = 1_790_000_000_000;
        let s = switch(&[("A", pressed(t, State::Dnd, t - 86_400_000)), ("B", Device { until: t + 3_600_000, ..pressed(t + 10_000, State::Reachable, t) }), ("C", pressed(t + 20_000, State::Usual, t - 86_400_000))]);
        assert_eq!(s.latest().map(|p| (p.from, p.state)), Some(("C".to_string(), State::Usual)));
        // Without B, A and C did not know each other: the quieter, A's, as before.
        let two = switch(&[("A", pressed(t, State::Dnd, t - 86_400_000)), ("C", pressed(t + 20_000, State::Usual, t - 86_400_000))]);
        assert_eq!(two.latest().map(|p| p.from), Some("A".to_string()));
    }

    /// Review of part 3, L2: a pause pressed a minute after Reachable on a
    /// device whose clock is two minutes behind, which knew of Reachable,
    /// ends it; one that knew of no such press, its clock before it, does not.
    #[test]
    fn a_pause_that_knew_of_reachable_ends_it_whatever_its_clock() {
        let settings = DndSettings::default();
        let press = reachable(10_000, 20_000);
        let behind = Sources { pause_pressed: Some(10_000 - 60), pause_saw: Some(press.at), ..Sources::default() };
        assert!(now(&settings, &behind, Some(&press), 11_000).reachable.is_none());
        let before = Sources { pause_pressed: Some(10_000 - 60), pause_saw: Some(press.at - 1), ..Sources::default() };
        assert!(now(&settings, &before, Some(&press), 11_000).reachable.is_some());
    }

    /// Re-check of part 3, R-1: a gone device's Expecting a call reads as
    /// "Screen calls again" at its stamp. The phone expected a call until
    /// turned off; the old laptop, since gone, said screen again: ended, as
    /// before it went. The old laptop expected a call until turned off, then
    /// went: nothing expected. A gone phone screens nothing.
    #[test]
    fn a_gone_device_s_expecting_a_call_opens_nothing() {
        const DAY: i64 = 86_400_000;
        let t = 1_790_000_000_000;
        let gone = |id: &str| id != "old-laptop";
        let mut raw = switch(&[("phone", pressed(t - 3 * DAY, State::Usual, 0)), ("old-laptop", pressed(t - 2 * DAY, State::Usual, 0))]);
        crate::calls::press(&mut raw, "phone", true, 0, t - 3 * DAY);
        crate::calls::press(&mut raw, "old-laptop", false, 0, t - 2 * DAY);
        let read = crate::calls::through_of(&raw.counted("phone", &gone)).unwrap();
        assert!(!read.holds(t), "its screen again still ends the phone's: {read:?}");
        let mut other = switch(&[("phone", pressed(t - 3 * DAY, State::Usual, 0))]);
        crate::calls::press(&mut other, "old-laptop", true, 0, t - 2 * DAY);
        assert!(crate::calls::through_of(&other.counted("phone", &gone)).is_none_or(|e| !e.holds(t)), "nothing expected");
        let mut screening = switch(&[("old-laptop", pressed(t - 2 * DAY, State::Usual, 0))]);
        crate::calls::set_screens(&mut screening, "old-laptop", true);
        assert!(crate::calls::screens_anywhere(&screening) && !crate::calls::screens_anywhere(&screening.counted("phone", &gone)));
    }

    /// Check of a23cf0c, C-1: a laptop whose clock was two hours ahead
    /// releases; set right, its Reachable three minutes later and its "Let
    /// what your phone holds through" two minutes after both apply, each
    /// once, never shadowed by its own earlier stamp; another device's too.
    #[test]
    fn a_device_s_clock_set_right_never_shadows_its_own_releases() {
        use crate::appnotes::Ledger;
        let t = 1_790_000_000_000;
        const MIN: i64 = 60_000;
        let mut s = switch(&[("phone", pressed(t - 86_400_000, State::Usual, 0))]);
        s.release("laptop", t + 120 * MIN);
        let mut ledger = Ledger::default();
        assert!(ledger.apply_releases(&s.release_stamps(), t / 1000).0, "applied, at the phone's now");
        assert!(!ledger.apply_releases(&s.release_stamps(), t / 1000 + 60).0, "once");
        s.press_state("laptop", State::Reachable, t + 63 * MIN, false, t + 3 * MIN, "");
        assert!(ledger.apply_releases(&s.release_stamps(), t / 1000 + 180).0, "its Reachable, its clock set right");
        let release = s.release("laptop", t + 5 * MIN);
        assert!(release < t + 120 * MIN, "the clock never follows a release hours ahead");
        assert!(ledger.apply_releases(&s.release_stamps(), t / 1000 + 300).0, "its release, set right");
        assert!(!ledger.apply_releases(&s.release_stamps(), t / 1000 + 360).0, "each once");
        s.press_state("desk", State::Reachable, t + 66 * MIN, false, t + 6 * MIN, "");
        assert!(ledger.apply_releases(&s.release_stamps(), t / 1000 + 360).0, "another device's");
    }

    /// Re-check of part 3, R-3: a release from a clock 23 hours ahead never
    /// drags the presses along: As usual pressed now is stamped now, and a
    /// focus session begun an hour later, or tonight, holds; a release within
    /// the hour is followed, a press within the day too.
    #[test]
    fn a_release_far_ahead_never_drags_the_presses() {
        let t = 1_790_000_000_000;
        let mut s = switch(&[("phone", pressed(t - 86_400_000, State::Usual, 0))]);
        s.release("odd", t + 23 * 3_600_000);
        let usual = s.press_state("phone", State::Usual, 0, false, t, "");
        assert_eq!(usual, t);
        let settings = DndSettings { focus: true, sleep: true, ..DndSettings::default() };
        let later = Sources { busy: Some((t / 1000 + 3600, t / 1000 + 4 * 3600)), ..Sources::default() };
        assert!(now(&settings, &later, s.latest().as_ref(), t / 1000 + 7200).on(), "the session begun an hour later holds");
        let night = Sources { sleep: Some((t / 1000 + 10 * 3600, t / 1000 + 18 * 3600)), ..Sources::default() };
        assert!(now(&settings, &night, s.latest().as_ref(), t / 1000 + 11 * 3600).on(), "tonight holds");
        let mut near = switch(&[("laptop", Device { release: t + 30 * 60_000, ..pressed(t - 86_400_000, State::Usual, 0) })]);
        assert_eq!(near.press_state("phone", State::Usual, 0, false, t, ""), t + 30 * 60_000 + 1, "a release within the hour: after it");
        let mut ahead = switch(&[("laptop", pressed(t + 5 * 3_600_000, State::Dnd, 0))]);
        assert_eq!(ahead.press_state("phone", State::Usual, 0, false, t, ""), t + 5 * 3_600_000 + 1, "a press hours ahead (a time zone set wrong): after it");
    }

    /// Re-check of part 3, R-8: a press stamped more than a day ahead of
    /// this clock (a garbled stamp, a clock a year ahead) reads as not pressed
    /// yet, so that it never wins for ever; its Expecting a call too.
    #[test]
    fn a_press_far_ahead_never_wins_for_ever() {
        let t = 1_790_000_000_000;
        let mut s = switch(&[("phone", pressed(t - 86_400_000, State::Dnd, 0)), ("odd", pressed(t + 365 * 86_400_000, State::Usual, 0))]);
        crate::calls::press(&mut s, "odd", true, 0, t + 365 * 86_400_000);
        assert_eq!(s.latest().map(|p| p.from), Some("odd".to_string()), "as the file says");
        let read = s.clone().as_of(t);
        assert_eq!(read.latest().map(|p| (p.from, p.state)), Some(("phone".to_string(), State::Dnd)));
        assert!(crate::calls::through_of(&read).is_none());
        // A day on, a press made then by the phone comes after the phone's own.
        let mut later = switch(&[("odd", pressed(i64::MAX, State::Dnd, 0))]);
        assert!(later.clone().as_of(t).latest().is_none());
        assert_eq!(later.press_state("phone", State::Usual, 0, false, t, ""), t);
    }

    /// Re-check of part 3, R-5: a gone device's As usual holds nothing off,
    /// so a Reachable pressed after it carries nothing of it.
    #[test]
    fn a_gone_device_s_as_usual_gives_reachable_nothing_to_carry() {
        let t = 1_790_000_000_000;
        let raw = switch(&[("old-laptop", pressed(t, State::Usual, 0))]);
        assert_eq!(held_off_of(raw.latest().as_ref(), State::Reachable), t, "as the file says");
        assert_eq!(held_off_of(raw.counted("phone", &|id| id != "old-laptop").latest().as_ref(), State::Reachable), 0);
    }

    #[test]
    fn until_ends_it_by_each_devices_clock() {
        let settings = DndSettings::default();
        let press = Press { at: 1_000_000, on: true, until: 1_600_000, from: "desk".into(), via: String::new(), state: State::of(true), open: false, held_off: 0, gone: false };
        let held = now(&settings, &Sources::default(), Some(&press), 1_500);
        assert_eq!(held.why(), Some(Why::Manual));
        assert_eq!(held.until(), Some(1_600));
        assert!(!now(&settings, &Sources::default(), Some(&press), 1_600).on());
    }

    #[test]
    fn each_trigger_is_a_setting_and_the_pause_comes_first() {
        let sources = Sources { paused: Some(100), free: Some((50, 900)), sleep: Some((80, 2000)), busy: Some((90, 1000)), pause_pressed: Some(100), ..Sources::default() };
        let none = DndSettings { pauses: false, sleep: false, focus: false, ..DndSettings::default() };
        assert!(!now(&none, &sources, None, 500).on());
        let all = DndSettings { pauses: true, sleep: true, focus: true, ..DndSettings::default() };
        let held = now(&all, &sources, None, 500);
        // Free time never with the pause.
        assert_eq!(held.holds.iter().map(|h| h.why).collect::<Vec<_>>(), vec![Why::Paused, Why::Sleep, Why::Busy]);
        assert_eq!(held.why(), Some(Why::Paused));
        assert!(held.global() && held.global_why() == Some(Why::Sleep));
        // The pause holds without an end: none said.
        assert_eq!(held.until(), None);
        // Free time alone, with its end.
        let free = Sources { free: Some((50, 900)), ..Sources::default() };
        let held = now(&all, &free, None, 500);
        assert_eq!((held.why(), held.until()), (Some(Why::FreeTime), Some(900)));
        assert!(!held.global());
        assert!(!now(&all, &free, None, 900).on(), "Free time over at its end");
    }

    #[test]
    fn pressed_off_after_a_reason_began_holds_it_off_until_it_ends() {
        let settings = DndSettings { focus: true, sleep: true, ..DndSettings::default() };
        let focus = Sources { busy: Some((1_000, 5_000)), ..Sources::default() };
        let off_after = Press { at: 2_000_000, on: false, until: 0, from: "phone".into(), via: String::new(), state: State::of(false), open: false, held_off: 0, gone: false };
        assert!(!now(&settings, &focus, Some(&off_after), 3_000).on(), "the person turned it off during the session");
        // A session begun after the press holds again.
        let later = Sources { busy: Some((2_500, 6_000)), ..Sources::default() };
        assert!(now(&settings, &later, Some(&off_after), 3_000).has(Why::Busy));
        // A press "on" never holds a reason off; an "off" before it began neither.
        let on = Press { on: true, state: State::Dnd, ..off_after.clone() };
        let held = now(&settings, &focus, Some(&on), 3_000);
        assert!(held.has(Why::Busy) && held.has(Why::Manual));
        let off_before = Press { at: 500_000, ..off_after };
        assert!(now(&settings, &focus, Some(&off_before), 3_000).has(Why::Busy));
    }

    #[test]
    fn mail_and_sioul_s_own_notifications_are_gated_by_the_switch_and_focus_only() {
        let settings = DndSettings { focus: true, sleep: true, ..DndSettings::default() };
        let press = Press { at: 1_000_000, on: true, until: 0, from: "desk".into(), via: String::new(), state: State::of(true), open: false, held_off: 0, gone: false };
        assert!(now(&settings, &Sources::default(), Some(&press), 2_000).gates());
        assert!(now(&settings, &Sources { busy: Some((1_000, 9_000)), ..Sources::default() }, None, 2_000).gates());
        // Sleep and the pauses keep their own rules.
        assert!(!now(&settings, &Sources { sleep: Some((1_000, 9_000)), ..Sources::default() }, None, 2_000).gates());
        assert!(!now(&settings, &Sources { paused: Some(1_000), ..Sources::default() }, None, 2_000).gates());
        assert!(!now(&settings, &Sources::default(), None, 2_000).gates());
    }

    #[test]
    fn a_forgotten_focus_session_lets_you_be_reached_again() {
        let mut running = crate::timelog::Running { task: "t".into(), start: 1_000, planned: 25, paused_at: None, paused: 0, busy: false };
        assert_eq!(focus(&running, 1_100), Some((1_000, 1_000 + 25 * 60 + FOCUS_GRACE)));
        assert_eq!(focus(&running, 1_000 + 25 * 60 + FOCUS_GRACE), None);
        // Its own pauses push the limit on; paused, it does not hold.
        running.paused = 600;
        assert_eq!(focus(&running, 1_100).map(|(_, end)| end), Some(1_000 + 600 + 25 * 60 + FOCUS_GRACE));
        running.paused_at = Some(1_200);
        assert_eq!(focus(&running, 1_300), None);
        // Without a time chosen: three hours.
        let open = crate::timelog::Running { task: "t".into(), start: 1_000, ..crate::timelog::Running::default() };
        assert_eq!(focus(&open, 1_100).map(|(_, end)| end), Some(1_000 + FOCUS_OPEN));
    }

    #[test]
    fn the_status_says_where_it_holds() {
        let tr = Translator::new("en");
        let settings = DndSettings::default();
        let press = Press { at: 1_000_000, on: true, until: 0, from: "phone".into(), via: String::new(), state: State::of(true), open: false, held_off: 0, gone: false };
        let held = now(&settings, &Sources::default(), Some(&press), 2_000);
        let name = |id: &str| if id == "phone" { "your phone".to_string() } else { id.to_string() };
        let all = [("phone".to_string(), Follows::Silenced)];
        let s = said(&held, at(true, ""), &all, "15:00", &name, &tr);
        assert_eq!(s.line, "Do not disturb, on every device, until 15:00.");
        assert!(s.everywhere && s.here);
        assert_eq!(s.why, "Turned on from your phone.");
        assert_eq!(s.details, vec!["Here: silenced.", "On your phone: silenced."]);
        let s = said(&held, at(true, ""), &[], "", &name, &tr);
        assert_eq!(s.line, "Do not disturb, here only.");
        // A device whose news has not come yet: on its way, never "here only".
        let behind = [("phone".to_string(), Follows::Behind), ("desk".to_string(), Follows::Silenced)];
        let s = said(&held, at(true, ""), &behind, "", &name, &tr);
        assert_eq!(s.line, "Do not disturb here; your other devices' news is on its way.");
        assert_eq!(s.details[1], "On your phone: waiting for its news.");
        let s = said(&held, at(true, ""), &[("phone".to_string(), Follows::Behind)], "15:00", &name, &tr);
        assert_eq!(s.line, "Do not disturb here until 15:00; your other devices' news is on its way.");
        // An older Sioul cannot follow: said as such, never waited for.
        let s = said(&held, at(true, ""), &[("phone".to_string(), Follows::Older)], "", &name, &tr);
        assert_eq!(s.line, "Do not disturb, here only.");
        assert_eq!(s.details[1], "On your phone: an older Sioul, which cannot follow until it is updated.");
        let cannot = [("phone".to_string(), Follows::Cannot("Your phone is not silenced: Sioul does not have Android's “Do Not Disturb access”.".into()))];
        let s = said(&held, at(true, ""), &cannot, "", &name, &tr);
        assert_eq!(s.line, "Do not disturb, here only.");
        assert_eq!(s.details[1], "On your phone: Your phone is not silenced: Sioul does not have Android's “Do Not Disturb access”.");
        // This device cannot be silenced (Windows): said with its own words.
        let s = said(&held, at(false, "This computer's notifications cannot be silenced by Sioul."), &all, "", &name, &tr);
        assert_eq!(s.line, "Do not disturb, on your other devices; this one keeps only Sioul's own notifications back.");
        assert!(!s.everywhere);
        // Off: nothing said.
        assert_eq!(said(&Now::default(), at(true, ""), &all, "", &name, &tr), Said::default());
        // In French, with its spaces.
        let fr = Translator::new("fr");
        let s = said(&held, at(true, ""), &all, "15:00", &name, &fr);
        assert_eq!(s.line, "Ne pas déranger, sur tous vos appareils, jusqu’à 15:00.");
        assert_eq!(s.details[0], "Ici\u{202f}: en silence.");
        assert_eq!(s.details[1], "Sur your phone\u{202f}: en silence.");
    }

    #[test]
    fn others_count_when_heard_lately_and_follow_by_their_own_table() {
        let now_s = 1_000_000;
        let mut s = Switch::default();
        s.device.insert("phone".into(), Device { why: "manual".into(), silenced: true, at: now_s * 1000, ..Device::default() });
        s.device.insert("old".into(), Device { why: "manual".into(), silenced: true, at: (now_s - 30 * 86_400) * 1000, ..Device::default() });
        s.device.insert("laptop".into(), Device { why: "manual".into(), silenced: false, line: "Windows".into(), at: now_s * 1000, ..Device::default() });
        let heard = vec![("phone".to_string(), now_s - 60), ("tablet".to_string(), now_s - 3600), ("gone".to_string(), now_s - 10 * 86_400), ("desk".to_string(), now_s)];
        let registered = |_: &str| true;
        let followed = others(&s, "desk", &heard, now_s, (now_s - 60) * 1000, &registered);
        assert_eq!(followed, vec![("laptop".to_string(), Follows::Cannot("Windows".into())), ("phone".to_string(), Follows::Silenced), ("tablet".to_string(), Follows::Behind)]);
        // Do-not-disturb begun later than their tables were written, a minute's margin aside: their news is on its way.
        let later = others(&s, "desk", &heard, now_s, (now_s + 120) * 1000, &registered);
        assert!(later.iter().all(|(_, f)| *f == Follows::Behind), "{later:?}");
        let close = others(&s, "desk", &heard, now_s, (now_s + 30) * 1000, &registered);
        assert!(close.iter().any(|(_, f)| *f == Follows::Silenced), "{close:?}");
        // A device with no table and no entry in the devices' registry runs an older Sioul: it cannot follow.
        let older = others(&s, "desk", &heard, now_s, (now_s - 60) * 1000, &|id: &str| id != "tablet");
        assert!(older.contains(&("tablet".to_string(), Follows::Older)), "{older:?}");
    }

    #[test]
    fn only_this_devices_table_is_written_and_a_broken_file_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("sioul-everywhere-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(SWITCH_FILE);
        // Another device's table, as the sharing brought it.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "[device.\"phone-1\"]\nkind = \"phone\"\npressed = 7\non = true\n").unwrap();
        let s = change_own(&path, "desk-1", |s| {
            s.press("desk-1", false, 0, 1_000);
            true
        })
        .unwrap();
        assert_eq!(s.device.len(), 2);
        let again = Switch::read(&path).unwrap();
        assert_eq!(again.device["phone-1"].pressed, 7, "the other's table untouched");
        assert!(!again.device["desk-1"].on && again.device["desk-1"].seen == 7);
        // Broken: never written over.
        std::fs::write(&path, "[device.\"phone-1\"\nbroken").unwrap();
        assert!(change_own(&path, "desk-1", |_| true).is_err());
        assert!(std::fs::read_to_string(&path).unwrap().contains("broken"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_list_admits_its_people_by_address_and_number() {
        let fr = crate::phones::region_named("FR");
        let mut people = People::default();
        let alice = people.add(Person { name: "Alice".into(), phones: vec!["04 65 71 23 45".into()], emails: vec!["Alice@Example.org".into()], ..Person::default() }, fr);
        assert!(people.admits_address("alice@example.org"));
        assert!(people.admits_address("Alice Martin <ALICE@example.org>"));
        assert!(!people.admits_address("bob@example.org"));
        assert!(!people.admits_address(""));
        assert!(people.admits_number("+33 4 65 71 23 45", fr));
        assert!(people.admits_number("0465712345", fr));
        assert!(!people.admits_number("0465712346", fr));
        // A short code is nobody's.
        let mut short = People::default();
        short.add(Person { phones: vec!["3631".into()], ..Person::default() }, fr);
        assert!(!short.admits_number("3631", fr));
        // Added again with a new address: one person, merged.
        let again = people.add(Person { name: "A.".into(), phones: vec!["+33465712345".into()], emails: vec!["alice@work.example".into()], ..Person::default() }, fr);
        assert_eq!(again, alice);
        assert_eq!(people.people.len(), 1);
        assert_eq!(people.people[0].emails, vec!["Alice@Example.org", "alice@work.example"]);
        assert_eq!(people.people[0].name, "Alice", "the name kept");
        assert!(people.remove(&alice) && people.people.is_empty());
    }

    #[test]
    fn someone_blocked_comes_off_the_list() {
        let fr = crate::phones::region_named("FR");
        let mut people = People::default();
        let alice = people.add(Person { name: "Alice".into(), phones: vec!["04 65 71 23 45".into()], emails: vec!["alice@example.org".into(), "alice@work.example".into()], ..Person::default() }, fr);
        people.add(Person { name: "Bob".into(), emails: vec!["bob@example.org".into()], contact: "uid-bob".into(), ..Person::default() }, fr);
        // One address blocked: that address off, the person kept by the rest.
        assert!(take_off(&mut people, &["Alice <ALICE@example.org>".into()], &[], "", fr));
        assert_eq!(people.people.iter().find(|p| p.id == alice).map(|p| p.emails.clone()), Some(vec!["alice@work.example".to_string()]));
        // Nothing of theirs: nothing changes.
        assert!(!take_off(&mut people, &["carol@example.org".into()], &["+33 1 99 00 00 01".into()], "", fr));
        // Their card blocked: the person off whole; the last ways to reach someone gone: the person too.
        assert!(take_off(&mut people, &[], &[], "uid-bob", fr));
        assert!(take_off(&mut people, &["alice@work.example".into()], &["+33465712345".into()], "", fr));
        assert!(people.people.is_empty());
    }

    #[test]
    fn the_list_travels_one_person_at_a_time_and_is_never_read_empty() {
        let dir = std::env::temp_dir().join(format!("sioul-everywhere-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(PEOPLE_FILE);
        change_people(&path, |p| {
            p.add(Person { name: "Alice".into(), emails: vec!["alice@example.org".into()], ..Person::default() }, None);
        })
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[[person]]") && text.contains("alice@example.org"), "{text}");
        // Another device's person, brought by the sharing between two edits here: kept.
        std::fs::write(&path, format!("{text}\n[[person]]\nid = \"b\"\nname = \"Bob\"\nphones = [\"+33536490002\"]\n")).unwrap();
        let people = change_people(&path, |p| {
            p.add(Person { name: "Carol".into(), emails: vec!["carol@example.org".into()], ..Person::default() }, None);
        })
        .unwrap();
        assert_eq!(people.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Alice", "Bob", "Carol"]);
        // Unreadable: an error, never an empty list written over it.
        std::fs::write(&path, "[[person]\nbroken").unwrap();
        assert!(People::read(&path).is_err());
        assert!(change_people(&path, |p| p.people.clear()).is_err());
        assert!(std::fs::read_to_string(&path).unwrap().contains("broken"));
        assert!(People::load(&path).people.is_empty(), "a question gets nobody");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_safe_list_brings_its_people_with_their_cards() {
        let card = |name: &str, email: &str, phone: &str, category: &str| crate::contacts::Contact {
            uid: format!("uid-{name}"),
            name: name.into(),
            emails: vec![crate::contacts::Labeled { label: String::new(), value: email.into() }],
            phones: vec![crate::contacts::Labeled { label: String::new(), value: phone.into() }],
            categories: if category.is_empty() { Vec::new() } else { vec![category.into()] },
            ..crate::contacts::Contact::default()
        };
        let contacts = vec![card("Alice", "alice@example.org", "+33 4 65 71 23 45", ""), card("Bob", "bob@example.org", "+33 1 99 00 00 01", "Famille"), card("Eve", "eve@example.org", "", "")];
        let safe = ["alice@example.org", "category:famille", "@example.com", "*@example.net", "dan@example.net", "contact:uid-Eve", "tel:+33 3 53 01 00 07", "tel:+33899*"].map(String::from).to_vec();
        let (people, patterns) = from_safe(&safe, &contacts, &std::collections::BTreeSet::new());
        assert_eq!(patterns, 3, "a domain, a pattern, a prefix");
        assert_eq!(people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Alice", "Bob", "", "Eve", ""]);
        assert_eq!(people[0].phones, vec!["+33 4 65 71 23 45"]);
        assert_eq!(people[0].contact, "uid-Alice");
        assert_eq!(people[2].emails, vec!["dan@example.net"]);
        assert_eq!((people[3].contact.as_str(), people[4].phones.clone()), ("uid-Eve", vec!["+33 3 53 01 00 07".to_string()]));
        // Review V2: Bob's book is one someone else can write, its groups held back: not brought by his group.
        let mut held_back = contacts.clone();
        held_back[1].place = "cloud/team".into();
        let (people, _) = from_safe(&safe, &held_back, &["cloud/team".to_string()].into_iter().collect());
        assert!(!people.iter().any(|p| p.name == "Bob"), "{people:?}");
    }

    #[test]
    fn settings_have_their_defaults_and_old_files_read() {
        let config: crate::config::Config = toml::from_str("").unwrap();
        assert_eq!(config.dnd, DndSettings::default());
        assert!(config.dnd.button && config.dnd.pauses && config.dnd.people && !config.dnd.focus && !config.dnd.sleep);
        let config: crate::config::Config = toml::from_str("[dnd]\nfocus = true\n").unwrap();
        assert!(config.dnd.focus && config.dnd.pauses);
        // A switch's file with fields this version does not know still reads, and keeps them.
        let s: Switch = toml::from_str("[device.a]\npressed = 5\non = true\nfuture = \"x\"\n").unwrap();
        assert!(s.latest().unwrap().on);
        assert!(toml::to_string(&s).unwrap().contains("future = \"x\""), "a later version's field written back");
        let p: People = toml::from_str("[[person]]\nid = \"a\"\nname = \"A\"\nring = \"loud\"\n").unwrap();
        assert!(toml::to_string(&p).unwrap().contains("ring = \"loud\""));
    }

    #[test]
    fn every_word_has_both_languages() {
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            for key in [
                "dnd-everywhere", "dnd-everywhere-until", "dnd-here-only", "dnd-here-only-until", "dnd-waiting", "dnd-waiting-until", "dnd-not-everywhere", "dnd-not-everywhere-until", "dnd-elsewhere", "dnd-elsewhere-until", "dnd-own-only", "dnd-own-only-until",
                "dnd-device-silenced", "dnd-device-cannot", "dnd-device-unsilenced", "dnd-device-behind", "dnd-device-older", "dnd-device-here", "dnd-device-on", "dnd-device-phone", "dnd-device-other",
                "dnd-why-manual", "dnd-why-manual-from", "dnd-why-system-from", "dnd-why-busy", "dnd-why-sleep", "dnd-why-paused", "dnd-why-free-time",
                "dnd-turned-off-here", "dnd-turned-off-here-until", "dnd-device-closed",
            ] {
                let mut args = crate::i18n::args();
                args.set("until", "15:00");
                args.set("device", "X");
                args.set("line", "Y.");
                args.set("name", "Z");
                let words = tr.text(key, Some(&args));
                assert!(!words.is_empty() && words != key && !words.contains('{'), "{language}: {key}: {words}");
            }
        }
    }

    #[test]
    fn a_change_of_the_system_presses_only_when_it_disagrees() {
        // The person's tile, a schedule, another app: on while nothing holds, a press "on".
        assert_eq!(heard(false, true), Some(true));
        // Off while do-not-disturb holds: a press "off".
        assert_eq!(heard(true, false), Some(false));
        // Sioul's own changes coming back agree with what holds: nothing.
        assert_eq!(heard(true, true), None);
        assert_eq!(heard(false, false), None);
    }

    #[test]
    fn a_press_heard_from_the_system_says_so_and_holds_like_any() {
        let mut s = switch(&[("desk", device(1_000_000, true, 0))]);
        let stamp = s.press_via("phone", false, 0, 900_000, VIA_SYSTEM);
        // Stamped after every press known here, whatever the phone's clock.
        assert_eq!(stamp, 1_000_001);
        let latest = s.latest().unwrap();
        assert!(!latest.on && latest.from == "phone" && latest.via == VIA_SYSTEM);
        // The switch's own press says nothing of the kind, and clears the word.
        s.press("phone", true, 0, 2_000_000);
        assert_eq!(s.latest().unwrap().via, "");
        assert!(!toml::to_string(&s).unwrap().contains("via"), "an empty word is not written");
        // Written and read back; a file without the word reads as the switch's.
        s.press_via("desk", true, 0, 3_000_000, VIA_SYSTEM);
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("via = \"system\""), "{text}");
        let again: Switch = toml::from_str(&text).unwrap();
        assert_eq!(again.latest().unwrap().via, VIA_SYSTEM);
        let old: Switch = toml::from_str("[device.a]\npressed = 5\non = true\n").unwrap();
        assert_eq!(old.latest().unwrap().via, "");
        // A press "off" heard from the system holds off a reason begun before it, as any press.
        let settings = DndSettings { focus: true, ..DndSettings::default() };
        let focus = Sources { busy: Some((1_000, 9_000)), ..Sources::default() };
        let off = Press { at: 2_000_000, on: false, until: 0, from: "phone".into(), via: VIA_SYSTEM.into(), state: State::of(false), open: false, held_off: 0, gone: false };
        assert!(!now(&settings, &focus, Some(&off), 3_000).on());
    }

    #[test]
    fn the_switch_held_by_the_system_alone_adds_no_mode() {
        let settings = DndSettings { sleep: true, focus: true, ..DndSettings::default() };
        let heard_here = Press { at: 1_000_000, on: true, until: 0, from: "phone".into(), via: VIA_SYSTEM.into(), state: State::of(true), open: false, held_off: 0, gone: false };
        let held = now(&settings, &Sources::default(), Some(&heard_here), 2_000);
        // The phone's own do-not-disturb turned the switch on: the phone adds no mode over it.
        assert!(held_by_system(&held, Some(&heard_here), "phone"));
        // The other devices silence themselves with their modes.
        assert!(!held_by_system(&held, Some(&heard_here), "desk"));
        // Pressed with the switch: Sioul's own mode everywhere.
        let pressed = Press { via: String::new(), ..heard_here.clone() };
        assert!(!held_by_system(&held, Some(&pressed), "phone"));
        // Another reason holds too (the night): Sioul's mode, so that it outlasts the system's cause.
        let night = now(&settings, &Sources { sleep: Some((1_500, 9_000)), ..Sources::default() }, Some(&heard_here), 2_000);
        assert!(!held_by_system(&night, Some(&heard_here), "phone"));
        // A pause has its own mode: the switch's alone is held by the system.
        let paused = now(&DndSettings::default(), &Sources { paused: Some(1_500), ..Sources::default() }, Some(&heard_here), 2_000);
        assert!(held_by_system(&paused, Some(&heard_here), "phone"));
        // Nothing holds: nothing to hold.
        assert!(!held_by_system(&Now::default(), Some(&heard_here), "phone"));
    }

    #[test]
    fn a_nightly_schedule_turns_it_on_then_off_on_every_device() {
        let settings = DndSettings::default();
        let mut s = Switch::default();
        // 22:00: the phone's schedule turns its do-not-disturb on; nothing held it: a press "on".
        let night = 22 * 3_600;
        let before = now(&settings, &Sources::default(), s.latest().as_ref(), night);
        assert_eq!(heard(before.on(), true), Some(true));
        s.press_via("phone", true, 0, night * 1000, VIA_SYSTEM);
        // The computer reads the same file and holds it too, with its own mode.
        let held = now(&settings, &Sources::default(), s.latest().as_ref(), night + 60);
        assert!(held.on() && held.has(Why::Manual));
        assert!(!held_by_system(&held, s.latest().as_ref(), "desk"));
        assert!(held_by_system(&held, s.latest().as_ref(), "phone"));
        // 07:00: the schedule ends, the phone's system turns off while it held: a press "off".
        let morning = 31 * 3_600;
        let still = now(&settings, &Sources::default(), s.latest().as_ref(), morning);
        assert_eq!(heard(still.on(), false), Some(false));
        s.press_via("phone", false, 0, morning * 1000, VIA_SYSTEM);
        assert!(!now(&settings, &Sources::default(), s.latest().as_ref(), morning + 60).on(), "off on every device");
        // The next night, again.
        let next = night + 86_400;
        assert_eq!(heard(now(&settings, &Sources::default(), s.latest().as_ref(), next).on(), true), Some(true));
    }

    /// 14 December 2026: do-not-disturb held on every device, day after day,
    /// whatever the time. The phone's nightly schedule (22:00 to 07:00)
    /// pressed it on at 22:00; Sioul's own mode for the night (from winding
    /// down to waking) lay over the schedule, so the schedule's end changed nothing
    /// the phone could tell and its "off" was never heard; and when Sioul's
    /// mode left at waking, the system's fall was Sioul's own change, no
    /// press. Found off once Sioul's mode is gone, the system's "on" ends,
    /// there and on the computer once it has the phone's table.
    #[test]
    fn a_schedule_s_end_hidden_by_the_night_ends_its_on_once_found_off() {
        let settings = DndSettings { sleep: true, ..DndSettings::default() };
        let h = 3_600;
        let none = Sources::default();
        let mut phone = Switch::default();
        // 22:00: the schedule turns the phone's own do-not-disturb on: heard, a press "on" with no end.
        assert_eq!(heard(now(&settings, &none, phone.latest().as_ref(), 22 * h).on(), true), Some(true));
        phone.press_via("phone", true, 0, 22 * h * 1000, VIA_SYSTEM);
        let pressed = phone.latest().unwrap().at;
        // 23:00 to 09:00, the night: two reasons, so Sioul's own mode lies over the schedule.
        let night = Sources { sleep: Some((23 * h, 33 * h)), ..Sources::default() };
        let asleep = now(&settings, &night, phone.latest().as_ref(), 31 * h);
        assert!(!held_by_system(&asleep, phone.latest().as_ref(), "phone"));
        // 07:00: the schedule ends unheard; Sioul's mode keeps the phone silenced, nothing found.
        assert!(!system_cause_ended(&asleep, phone.latest().as_ref(), "phone", false));
        // 09:00, waking: Sioul's mode leaves. What held here all day before the fix:
        let awake = now(&settings, &none, phone.latest().as_ref(), 33 * h);
        assert!(awake.on() && awake.has(Why::Manual) && held_by_system(&awake, phone.latest().as_ref(), "phone"));
        // The schedule still running would be found on: it holds. Only the phone ends its own.
        assert!(!system_cause_ended(&awake, phone.latest().as_ref(), "phone", false));
        assert!(!system_cause_ended(&awake, phone.latest().as_ref(), "desk", true));
        // Found off: its end set at 09:00, once, never a new press.
        assert!(system_cause_ended(&awake, phone.latest().as_ref(), "phone", true));
        assert!(phone.end_from_system("phone", 33 * h * 1000));
        assert!(!phone.end_from_system("phone", 33 * h * 1000 + 5), "ended already");
        assert_eq!((phone.latest().unwrap().at, phone.device["phone"].until), (pressed, 33 * h * 1000));
        assert!(!now(&settings, &none, phone.latest().as_ref(), 33 * h + 60).on(), "off on the phone");
        // The computer gets the phone's table, whole, at the next exchange: off there too.
        let mut desk = switch(&[("desk", Device { pressed: 10 * h * 1000, mode: State::Usual.id().into(), ..Device::default() })]);
        desk.device.insert("phone".into(), phone.device["phone"].clone());
        assert!(!now(&settings, &none, desk.latest().as_ref(), 33 * h + 60).on(), "off on the computer");
        // An older Sioul reads `on` and `until` alone: off there as well.
        let text = toml::to_string(&phone).unwrap().replace("mode = \"dnd\"\n", "");
        assert!(!text.contains("mode") && text.contains("until = "), "{text}");
        let older: Switch = toml::from_str(&text).unwrap();
        assert!(!now(&settings, &none, older.latest().as_ref(), 33 * h + 60).on());
        // It holds nothing off, as an As usual pressed at 09:00 would: a reason begun before it still holds.
        assert!(!pressed_off(phone.latest().as_ref(), 32 * h));
        // The next night, the schedule presses again; the next morning ends it again.
        assert_eq!(heard(now(&settings, &none, phone.latest().as_ref(), 46 * h).on(), true), Some(true));
    }

    /// The reported sequence across two devices: As usual pressed on one while the
    /// other holds do-not-disturb from its own system, then the exchange.
    /// The As usual wins on both, and the phone, finding its system off
    /// later, never writes over it; nor does its end pass over a press of
    /// the computer's that it has not received yet.
    #[test]
    fn as_usual_on_one_device_while_the_other_s_system_holds_it() {
        let settings = DndSettings::default();
        let h = 3_600;
        let none = Sources::default();
        let mut phone = Switch::default();
        phone.press_via("phone", true, 0, 22 * h * 1000, VIA_SYSTEM);
        // 08:00: the computer, which has the phone's table, presses As usual; the exchange carries it.
        let mut desk = phone.clone();
        desk.press_state("desk", State::Usual, 0, false, 32 * h * 1000, "");
        phone.device.insert("desk".into(), desk.device["desk"].clone());
        for s in [&phone, &desk] {
            assert!(!now(&settings, &none, s.latest().as_ref(), 32 * h + 60).on(), "As usual on both");
        }
        // 09:00: the phone finds its system off: the switch's off is the computer's, nothing to end.
        let state = now(&settings, &none, phone.latest().as_ref(), 33 * h);
        assert!(!system_cause_ended(&state, phone.latest().as_ref(), "phone", true));
        // The same morning, the computer pressed Do not disturb at 08:59, not yet known by the phone,
        // which ends its own at 09:00: once both tables meet, the computer's press holds.
        let mut phone = Switch::default();
        phone.press_via("phone", true, 0, 22 * h * 1000, VIA_SYSTEM);
        let mut desk = phone.clone();
        desk.press_state("desk", State::Dnd, 0, false, (33 * h - 60) * 1000, "");
        assert!(phone.end_from_system("phone", 33 * h * 1000));
        desk.device.insert("phone".into(), phone.device["phone"].clone());
        let met = now(&settings, &none, desk.latest().as_ref(), 33 * h + 60);
        assert!(met.on() && met.holds[0].from == "desk", "{met:?}");
    }

    #[test]
    fn a_press_made_off_line_meets_the_latest() {
        // The phone, off-line, hears its system turn on at 10:00 and presses; it has
        // not seen the computer's "off" made at 10:05. Back on line: the later press wins.
        let s = switch(&[
            ("phone", Device { pressed: 36_000_000, on: true, seen: 0, via: VIA_SYSTEM.into(), ..Device::default() }),
            ("desk", device(36_300_000, false, 0)),
        ]);
        assert!(!s.latest().unwrap().on, "the computer's later off");
        // Within a minute of each other, neither seeing the other: on wins, as for any press.
        let s = switch(&[
            ("phone", Device { pressed: 36_000_000, on: true, seen: 0, via: VIA_SYSTEM.into(), ..Device::default() }),
            ("desk", device(36_030_000, false, 0)),
        ]);
        let latest = s.latest().unwrap();
        assert!(latest.on && latest.from == "phone" && latest.via == VIA_SYSTEM);
    }

    #[test]
    fn a_computer_closed_or_quiet_is_said_so() {
        let tr = Translator::new("en");
        let now_s = 1_000_000;
        let since = (now_s - 3_600) * 1000;
        let silenced = |at_s: i64| Device { kind: "computer".into(), name: "laptop".into(), why: "manual".into(), silenced: true, at: at_s * 1000, ..Device::default() };
        // Sioul quit on the laptop: its table as it then holds, read by another device.
        let mut quit = silenced(now_s - 600);
        quit.closing(false);
        assert!(quit.closed && !quit.silenced && quit.line.is_empty());
        let s = Switch { device: [("laptop".to_string(), quit.clone())].into(), ..Switch::default() };
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("closed = true"), "{text}");
        let read: Switch = toml::from_str(&text).unwrap();
        let heard = vec![("laptop".to_string(), now_s - 600)];
        let followed = others(&read, "phone", &heard, now_s, since, &|_| true);
        assert_eq!(followed, vec![("laptop".to_string(), Follows::Closed)]);
        let press = Press { at: since + 1, on: true, until: 0, from: "phone".into(), via: String::new(), state: State::of(true), open: false, held_off: 0, gone: false };
        let held = now(&DndSettings::default(), &Sources::default(), Some(&press), now_s);
        let name = |id: &str| id.to_string();
        let said_ = said(&held, at(true, ""), &followed, "", &name, &tr);
        assert_eq!(said_.details[1], "On laptop: Sioul is closed.");
        assert_eq!(said_.line, "Do not disturb, here only.");
        assert_eq!(said(&held, at(true, ""), &followed, "", &name, &Translator::new("fr")).details[1], "Sur laptop\u{202f}: Sioul est fermé.");
        // Closed before do-not-disturb began: still closed, never waited for.
        let mut early = silenced(now_s - 10 * 3_600);
        early.closing(false);
        let s = Switch { device: [("laptop".to_string(), early)].into(), ..Switch::default() };
        assert_eq!(others(&s, "phone", &heard, now_s, since, &|_| true)[0].1, Follows::Closed);
        // A crash says nothing: a computer said silenced, unheard for half an hour, is waiting for its news.
        let crashed = Switch { device: [("laptop".to_string(), silenced(now_s - 2_000))].into(), ..Switch::default() };
        let quiet = vec![("laptop".to_string(), now_s - 2_000)];
        assert_eq!(others(&crashed, "phone", &quiet, now_s, since, &|_| true)[0].1, Follows::Behind);
        // Heard ten minutes ago (a computer writes its news every fifteen at most): silenced.
        let lately = vec![("laptop".to_string(), now_s - 600)];
        assert_eq!(others(&crashed, "phone", &lately, now_s, since, &|_| true)[0].1, Follows::Silenced);
        // A phone's modes stay while Sioul is closed there: its table holds, however quiet.
        let phone = Device { kind: "phone".into(), ..silenced(now_s - 2_000) };
        let s = Switch { device: [("phone".to_string(), phone)].into(), ..Switch::default() };
        let quiet_phone = vec![("phone".to_string(), now_s - 2_000)];
        assert_eq!(others(&s, "laptop", &quiet_phone, now_s, since, &|_| true)[0].1, Follows::Silenced);
    }

    /// Nothing hidden (14 December 2026): do-not-disturb taken from a
    /// device's own (its schedule, one of its modes) says so, and how it
    /// ends; the switch's own press keeps its words.
    #[test]
    fn a_system_s_on_says_where_it_comes_from_and_how_it_ends() {
        let system = Press { at: 1_000_000, on: true, until: 0, from: "phone".into(), via: VIA_SYSTEM.into(), state: State::Dnd, open: false, held_off: 0, gone: false };
        let held = now(&DndSettings::default(), &Sources::default(), Some(&system), 2_000);
        assert_eq!(held.holds[0].via, VIA_SYSTEM);
        let name = |_: &str| "your phone".to_string();
        let why = |press: &Press, language: &str| said(&now(&DndSettings::default(), &Sources::default(), Some(press), 2_000), at(true, ""), &[], "", &name, &Translator::new(language)).why;
        assert_eq!(why(&system, "en"), "Turned on by your phone's own do-not-disturb (a schedule, a mode, or turned on there); it ends when that ends, or with As usual on any device.");
        assert_eq!(why(&system, "fr"), "Activé par le Ne pas déranger propre à your phone (un horaire, un mode, ou activé là-bas)\u{202f}; il s\u{2019}arrête quand celui-ci s\u{2019}arrête, ou avec Comme d\u{2019}habitude sur n\u{2019}importe quel appareil.");
        let switched = Press { via: String::new(), ..system };
        assert_eq!(why(&switched, "en"), "Turned on from your phone.");
    }

    #[test]
    fn a_device_turned_off_by_hand_says_so() {
        let tr = Translator::new("en");
        let press = Press { at: 1_000_000, on: true, until: 0, from: "desk".into(), via: String::new(), state: State::of(true), open: false, held_off: 0, gone: false };
        let held = now(&DndSettings::default(), &Sources::default(), Some(&press), 2_000);
        let name = |id: &str| id.to_string();
        let here = Here { silenced: false, line: "You turned do-not-disturb off on this phone.", turned_off: true };
        let s = said(&held, here, &[("desk".to_string(), Follows::Silenced)], "", &name, &tr);
        assert_eq!(s.line, "Do not disturb on your other devices; you turned it off here.");
        assert_eq!(s.details[0], "Here: You turned do-not-disturb off on this phone.");
        assert!(!s.here && !s.everywhere);
        let s = said(&held, here, &[], "15:00", &name, &Translator::new("fr"));
        assert_eq!(s.line, "Ne pas déranger jusqu\u{2019}à 15:00 sur vos autres appareils\u{202f}; vous l\u{2019}avez désactivé ici.");
    }
}
