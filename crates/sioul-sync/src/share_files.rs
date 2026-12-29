// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What this computer remembers of files sealed apart (`Sealed`), on the disk
//! as a base and its changes (docs/database.md, « Its own memory »).
//!
//! Two files beside `memory.json`: the base, `files-base.jsonl`, written
//! whole (a fold), and its changes, `files-changes.jsonl`, to which each save
//! that changed something adds one line naming the keys set and the keys
//! taken out. A read replays the base, then its changes. The base is written
//! again once its changes pass an eighth of it (`FOLD_FLOOR` at least).
//!
//! The base: two lines, its head, then the JSON of `Sealed`, as the older
//! single file `files.json` holds it. The changes: the head of the base they
//! continue, then one line a save, numbered from 1 without a gap. A head names
//! the lineage (`id`: drawn when a base is made from nothing, from an older
//! `files.json` or from a lost part; kept across folds) and the fold (one more
//! at each). Changes whose head names another base are left from before a fold
//! and passed over. `memory.json` says where the files' part was when it was
//! saved (`FilesAt`): a files' part behind that place, or that does not read
//! whole, is lost, and the stores of files sealed apart join again, as when
//! `files.json` was lost (`Memory::read_all`). Never mended, never guessed.
//!
//! An older Sioul (0.6.0) reads `files.json` alone: it never finds it once the
//! first save of this one took it out, and joins again, its tested path for a
//! lost one. When it wrote one since, that `files.json` wins over the base.
//!
//! Only pure functions and the two files' reading here: the save itself is
//! `Memory::prepare_save` and `SavePrepared::commit`.

use super::*;
use crate::files::Probe as _;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::hash::{Hash, Hasher};

/// The base, beside `memory.json`.
pub(super) const BASE: &str = "files-base.jsonl";
/// Its changes, beside it.
pub(super) const CHANGES: &str = "files-changes.jsonl";
/// What a head says it is.
const SIOUL: &str = "share-files";
/// The format of the base and its changes: another one reads as lost.
pub(super) const FORMAT: u32 = 1;
/// The changes are folded into a new base once they would pass an eighth of
/// it, and not before they pass this (plain bytes).
pub(super) const FOLD_FLOOR: u64 = 64 << 10;
/// Where the base says it was made from an older single file.
pub(super) const FROM_OLDER: &str = "files.json";
/// How many times a reader takes the base and its changes again when the base
/// changed while it read them (another process folding meanwhile).
const READ_TRIES: usize = 3;

/// The base's path, beside `memory.json`.
pub(super) fn base_path(memory: &Path) -> PathBuf {
    memory.with_file_name(BASE)
}

/// The changes' path, beside `memory.json`.
pub(super) fn changes_path(memory: &Path) -> PathBuf {
    memory.with_file_name(CHANGES)
}

/// The stamps of the three files the files' part can be in: `files.json`,
/// the base, the changes (`stamp_at`). A memory kept in a process is taken
/// again only while all three are as it left them.
pub(super) type PartStamps = [Option<FileStamp>; 3];

/// The three stamps now.
pub(super) fn stamps(memory: &Path) -> PartStamps {
    [stamp_at(&sealed_path(memory)), stamp_at(&base_path(memory)), stamp_at(&changes_path(memory))]
}

/// The first line of the base and of its changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Head {
    pub(super) sioul: String,
    pub(super) format: u32,
    /// The lineage: sixteen hex digits, kept across folds.
    pub(super) id: String,
    /// 1 for the first base of a lineage, one more at each fold.
    pub(super) fold: u64,
    /// `files.json` on a base made from an older single file; else empty. On the base's head alone.
    #[serde(default)]
    pub(super) from: String,
    /// How many lines of the fold before it this base took in (0 for a new
    /// lineage). On the base's head alone. A base written by a fold cut
    /// before `memory.json` can come back later, once more lines were added
    /// to the fold before (the sealed store takes a newer content no list
    /// names when it is mended): it is known by them (`taken`).
    #[serde(default)]
    pub(super) over: u64,
}

impl Head {
    pub(super) fn new(id: &str, fold: u64, from: &str) -> Head {
        Head { sioul: SIOUL.to_string(), format: FORMAT, id: id.to_string(), fold, from: from.to_string(), over: 0 }
    }

    /// The head of the base that takes in the base and the lines at `at`: the same lineage, the next fold.
    pub(super) fn folding(at: &FilesAt) -> Head {
        Head { over: at.n, ..Head::new(&at.id, at.fold + 1, "") }
    }

    /// A head read: none when it does not read, or is of another kind or format.
    pub(super) fn read(text: &str) -> Option<Head> {
        serde_json::from_str::<Head>(text).ok().filter(|head| head.sioul == SIOUL && head.format == FORMAT && !head.id.is_empty() && head.fold > 0)
    }

    pub(super) fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The same base: its lineage and its fold.
    fn same_base(&self, other: &Head) -> bool {
        self.id == other.id && self.fold == other.fold
    }
}

/// A new lineage's id: sixteen hex digits drawn at random.
pub(super) fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_string()
}

/// Where the files' part is on the disk, or was when `memory.json` was saved
/// (`Memory::files_at`): the base's lineage and fold, and the number of whole
/// lines of its changes (0 when the changes continue another base).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FilesAt {
    pub(super) id: String,
    pub(super) fold: u64,
    pub(super) n: u64,
}

/// One save's line of changes: its number, then by field of `Sealed` the keys
/// set (each with its whole new value; a set's member as `true`) and the keys
/// taken out. A field this Sioul does not know, or anything else in it, is a
/// fault.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Line {
    pub(super) n: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) set: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) del: BTreeMap<String, Vec<String>>,
}

/// What `memory.json` says of the files' part (`read`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Said {
    /// It was saved with the files' part at this place.
    At(FilesAt),
    /// It was read, it is this computer's, and it says no place: written by
    /// an older Sioul, or by this one's first save cut before it.
    Nothing,
    /// Not there, not read, or another computer's.
    NoMemory,
}

/// The files' part as read (`read`).
#[derive(Debug)]
pub(super) enum Read {
    /// An older single file, `files.json`, is there: read alone, whatever is beside it.
    Older(Sealed),
    /// The base and its changes, replayed, and what they hold by key.
    Taken(Sealed, Was),
    /// There, but it does not read whole, or is behind what `memory.json` says: why, for the log (no name of a file).
    Lost(&'static str),
    /// Nothing there.
    None,
}

/// The files' part as last saved or read here, kept with the memory in the
/// process, never written: its place, its plain sizes, and for each field kept
/// by key a hash of each key's value (`hash_of`, the process's seed: never
/// written, it may change from one process to the next). A save compares the
/// memory with it, key by key, and writes the keys that differ in one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Was {
    pub(super) at: FilesAt,
    /// The base's plain bytes.
    pub(super) base_size: u64,
    /// The plain bytes of the changes that continue it (their head and lines); 0 when none does.
    pub(super) changes_size: u64,
    /// By field kept by key: each key, and its value's hash.
    pub(super) keyed: BTreeMap<&'static str, BTreeMap<Box<str>, u64>>,
    /// A hash of what is not kept by key (`unkeyed_hash`): moved, the next save folds.
    pub(super) unkeyed: u64,
    /// The hash of each part of the memory (`SEALED_PARTS`) for what is on
    /// the disk: a save compares, key by key, only the fields whose part
    /// moved since. None: every field is compared.
    pub(super) parts: Option<SealedParts>,
}

// The fields of `Sealed`, by how a save keeps them.

/// The fields kept by key, in lines: maps (each key's value) and sets (each
/// member). `needed` among them while it is said (`Some`). Every other field
/// goes by a fold (`computer`, `tables`, `needed` said or not) or is never
/// written (`checked`, `tidied`).
pub(super) const KEYED: [&str; 23] = [
    "entries",
    "files",
    "pending",
    "bases",
    "named",
    "mine",
    "stamped",
    "adopted",
    "named_at",
    "theirs",
    "removed",
    "removed_at",
    "takes",
    "damaged",
    "missing",
    "failing",
    "gone",
    "confirmed",
    "confirmed_files",
    "bulk",
    "replaced",
    "changing",
    "needed",
];

/// A field of `Sealed` kept by key.
pub(super) trait Keyed {
    /// Each key, in order, with its value's hash.
    fn hashed<'a>(&'a self, seed: u64) -> Box<dyn Iterator<Item = (&'a str, u64)> + 'a>;
    /// A key's value as a line holds it (a set's member: `true`).
    fn value(&self, key: &str) -> Option<Value>;
    /// A key set to a value read from a line: a fault when the value does not read as the field's own.
    fn set(&mut self, key: &str, value: &Value) -> Result<(), &'static str>;
    /// A key taken out: false when it was not there.
    fn del(&mut self, key: &str) -> bool;
}

/// A value's hash, as the whole hash's parts are made (XXH3, the process's seed).
fn hash_of<V: Hash + ?Sized>(seed: u64, value: &V) -> u64 {
    let mut hasher = xxhash_rust::xxh3::Xxh3::with_seed(seed);
    value.hash(&mut hasher);
    hasher.finish()
}

/// A set's member: its presence is all it says.
const MEMBER: u64 = 1;

impl<V: Serialize + DeserializeOwned + Hash> Keyed for BTreeMap<String, V> {
    fn hashed<'a>(&'a self, seed: u64) -> Box<dyn Iterator<Item = (&'a str, u64)> + 'a> {
        Box::new(self.iter().map(move |(key, value)| (key.as_str(), hash_of(seed, value))))
    }
    fn value(&self, key: &str) -> Option<Value> {
        self.get(key).and_then(|value| serde_json::to_value(value).ok())
    }
    fn set(&mut self, key: &str, value: &Value) -> Result<(), &'static str> {
        let value = V::deserialize(value).map_err(|_| "a value does not read as its field's")?;
        self.insert(key.to_string(), value);
        Ok(())
    }
    fn del(&mut self, key: &str) -> bool {
        self.remove(key).is_some()
    }
}

impl Keyed for BTreeSet<String> {
    fn hashed<'a>(&'a self, _seed: u64) -> Box<dyn Iterator<Item = (&'a str, u64)> + 'a> {
        Box::new(self.iter().map(|key| (key.as_str(), MEMBER)))
    }
    fn value(&self, key: &str) -> Option<Value> {
        self.contains(key).then_some(Value::Bool(true))
    }
    fn set(&mut self, key: &str, value: &Value) -> Result<(), &'static str> {
        if *value != Value::Bool(true) {
            return Err("a set's member is not said true");
        }
        self.insert(key.to_string());
        Ok(())
    }
    fn del(&mut self, key: &str) -> bool {
        self.remove(key)
    }
}

/// Every field of `Sealed` kept by key, by its name (`KEYED`, in that order):
/// each named here, none left out (no `..`), so that a field added to
/// `Sealed` does not compile until it is placed: kept by key, folded, or never
/// written. `needed` while it is said.
pub(super) fn fields(sealed: &Sealed) -> Vec<(&'static str, &dyn Keyed)> {
    let Sealed {
        // Folded: written whole with the base, never in a line.
        computer: _,
        entries,
        files,
        pending,
        bases,
        named,
        mine,
        stamped,
        adopted,
        named_at,
        theirs,
        removed,
        removed_at,
        takes,
        damaged,
        missing,
        failing,
        gone,
        confirmed,
        confirmed_files,
        bulk,
        replaced,
        needed,
        // Never written (`skip_serializing`).
        checked: _,
        tidied: _,
        // Folded.
        tables: _,
        changing,
    } = sealed;
    let mut out: Vec<(&'static str, &dyn Keyed)> = vec![
        ("entries", entries as &dyn Keyed),
        ("files", files as &dyn Keyed),
        ("pending", pending as &dyn Keyed),
        ("bases", bases as &dyn Keyed),
        ("named", named as &dyn Keyed),
        ("mine", mine as &dyn Keyed),
        ("stamped", stamped as &dyn Keyed),
        ("adopted", adopted as &dyn Keyed),
        ("named_at", named_at as &dyn Keyed),
        ("theirs", theirs as &dyn Keyed),
        ("removed", removed as &dyn Keyed),
        ("removed_at", removed_at as &dyn Keyed),
        ("takes", takes as &dyn Keyed),
        ("damaged", damaged as &dyn Keyed),
        ("missing", missing as &dyn Keyed),
        ("failing", failing as &dyn Keyed),
        ("gone", gone as &dyn Keyed),
        ("confirmed", confirmed as &dyn Keyed),
        ("confirmed_files", confirmed_files as &dyn Keyed),
        ("bulk", bulk as &dyn Keyed),
        ("replaced", replaced as &dyn Keyed),
        ("changing", changing as &dyn Keyed),
    ];
    if let Some(needed) = needed {
        out.push(("needed", needed as &dyn Keyed));
    }
    out
}

/// `fields`, to change them (a line applied).
pub(super) fn fields_mut(sealed: &mut Sealed) -> Vec<(&'static str, &mut dyn Keyed)> {
    let Sealed {
        computer: _,
        entries,
        files,
        pending,
        bases,
        named,
        mine,
        stamped,
        adopted,
        named_at,
        theirs,
        removed,
        removed_at,
        takes,
        damaged,
        missing,
        failing,
        gone,
        confirmed,
        confirmed_files,
        bulk,
        replaced,
        needed,
        checked: _,
        tidied: _,
        tables: _,
        changing,
    } = sealed;
    let mut out: Vec<(&'static str, &mut dyn Keyed)> = vec![
        ("entries", entries as &mut dyn Keyed),
        ("files", files as &mut dyn Keyed),
        ("pending", pending as &mut dyn Keyed),
        ("bases", bases as &mut dyn Keyed),
        ("named", named as &mut dyn Keyed),
        ("mine", mine as &mut dyn Keyed),
        ("stamped", stamped as &mut dyn Keyed),
        ("adopted", adopted as &mut dyn Keyed),
        ("named_at", named_at as &mut dyn Keyed),
        ("theirs", theirs as &mut dyn Keyed),
        ("removed", removed as &mut dyn Keyed),
        ("removed_at", removed_at as &mut dyn Keyed),
        ("takes", takes as &mut dyn Keyed),
        ("damaged", damaged as &mut dyn Keyed),
        ("missing", missing as &mut dyn Keyed),
        ("failing", failing as &mut dyn Keyed),
        ("gone", gone as &mut dyn Keyed),
        ("confirmed", confirmed as &mut dyn Keyed),
        ("confirmed_files", confirmed_files as &mut dyn Keyed),
        ("bulk", bulk as &mut dyn Keyed),
        ("replaced", replaced as &mut dyn Keyed),
        ("changing", changing as &mut dyn Keyed),
    ];
    if let Some(needed) = needed {
        out.push(("needed", needed as &mut dyn Keyed));
    }
    out
}

/// What is not kept by key, hashed: this computer's name, the spam filter's
/// tables, and whether `needed` is said. Moved, the next save folds.
pub(super) fn unkeyed_hash(sealed: &Sealed, seed: u64) -> u64 {
    hash_of(seed, &(&sealed.computer, &sealed.tables, sealed.needed.is_some()))
}

/// The files' part by key, as `sealed` holds it, at `at`, its files of these plain sizes.
pub(super) fn was_of(sealed: &Sealed, at: FilesAt, base_size: u64, changes_size: u64) -> Was {
    let seed = digest_seed();
    let keyed = fields(sealed).into_iter().map(|(name, field)| (name, field.hashed(seed).map(|(key, hash)| (Box::<str>::from(key), hash)).collect())).collect();
    Was { at, base_size, changes_size, keyed, unkeyed: unkeyed_hash(sealed, seed), parts: None }
}

/// What differs between the memory and what is on the disk, key by key: a
/// line without its number yet, and the new hashes (none: a key taken out).
#[derive(Debug, Default)]
pub(super) struct Delta {
    pub(super) line: Line,
    hashes: Vec<(&'static str, Box<str>, Option<u64>)>,
    /// A value that could not be put in a line: the save folds rather than leave it out.
    unwritten: bool,
}

impl Delta {
    pub(super) fn is_empty(&self) -> bool {
        self.line.set.is_empty() && self.line.del.is_empty()
    }
}

/// Whether the field `name` moved since `was` was made, by the parts' hashes
/// (`SEALED_PARTS`: a field's own part, and its times' when it has one); every
/// field when they are not known.
fn field_moved(name: &str, was: Option<&SealedParts>, now: Option<&SealedParts>) -> bool {
    let (Some(was), Some(now)) = (was, now) else { return true };
    SEALED_PARTS.iter().enumerate().filter(|(_, part)| **part == name || part.strip_suffix(" (times)") == Some(name)).any(|(i, _)| was[i] != now[i])
}

/// The keys whose value differs from `was`, or that are new (to `set`), and
/// those of `was` that are gone (to `del`), in the fields whose part moved
/// (`parts`: the memory's parts now; none, every field). `entries`, `files`
/// and `pending` are compared in `sealed`, after the split of the memory's
/// own maps (`Memory::prepare_save`), never in the memory's maps.
pub(super) fn changed(sealed: &Sealed, was: &Was, parts: Option<&SealedParts>) -> Delta {
    let seed = digest_seed();
    let empty = BTreeMap::new();
    let mut delta = Delta::default();
    for (name, field) in fields(sealed) {
        if !field_moved(name, was.parts.as_ref(), parts) {
            continue;
        }
        let before = was.keyed.get(name).unwrap_or(&empty);
        let mut old = before.iter().peekable();
        let mut set = BTreeMap::new();
        let mut del = Vec::new();
        for (key, hash) in field.hashed(seed) {
            // Keys of `was` before this one: gone.
            while let Some((gone, _)) = old.next_if(|(k, _)| &***k < key) {
                del.push(gone.to_string());
                delta.hashes.push((name, gone.clone(), None));
            }
            let same = old.next_if(|(k, _)| &***k == key).is_some_and(|(_, h)| *h == hash);
            if !same {
                match field.value(key) {
                    Some(value) => {
                        set.insert(key.to_string(), value);
                        delta.hashes.push((name, Box::from(key), Some(hash)));
                    }
                    None => delta.unwritten = true,
                }
            }
        }
        for (gone, _) in old {
            del.push(gone.to_string());
            delta.hashes.push((name, gone.clone(), None));
        }
        if !set.is_empty() {
            delta.line.set.insert(name.to_string(), set);
        }
        if !del.is_empty() {
            delta.line.del.insert(name.to_string(), del);
        }
    }
    delta
}

/// What a save writes of the files' part (`plan`).
#[derive(Debug)]
pub(super) enum Plan {
    /// Nothing differs.
    Same,
    /// One line, its text (no line end), and what it changes by key.
    Line(String, Delta),
    /// A new base.
    Fold,
}

/// What a save writes, `sealed` split already: a fold when nothing is known
/// of the disk (`was` none: a first save, an older `files.json`, a lost
/// part), when what is not kept by key moved, or when the changes with this
/// line would pass an eighth of the base (`FOLD_FLOOR` at least); else the
/// line of what differs, or nothing.
pub(super) fn plan(sealed: &Sealed, was: Option<&Was>, parts: Option<&SealedParts>) -> Plan {
    let Some(was) = was else { return Plan::Fold };
    if unkeyed_hash(sealed, digest_seed()) != was.unkeyed {
        return Plan::Fold;
    }
    let mut delta = changed(sealed, was, parts);
    if delta.unwritten {
        return Plan::Fold;
    }
    if delta.is_empty() {
        return Plan::Same;
    }
    delta.line.n = was.at.n + 1;
    let Ok(text) = serde_json::to_string(&delta.line) else { return Plan::Fold };
    // The first line after a fold writes the changes anew, with their head.
    let so_far = if was.at.n == 0 { Head::new(&was.at.id, was.at.fold, "").text().len() as u64 + 1 } else { was.changes_size };
    if so_far + text.len() as u64 + 1 > (was.base_size / 8).max(FOLD_FLOOR) {
        return Plan::Fold;
    }
    Plan::Line(text, delta)
}

impl Was {
    /// `self` once the line of `delta` is on the disk, `written` plain bytes
    /// more in the changes (its head too when they were written anew).
    pub(super) fn after(mut self, delta: Delta, written: u64) -> Was {
        for (name, key, hash) in delta.hashes {
            let field = self.keyed.entry(name).or_default();
            match hash {
                Some(hash) => {
                    field.insert(key, hash);
                }
                None => {
                    field.remove(&key);
                }
            }
        }
        if self.at.n == 0 {
            self.changes_size = 0;
        }
        self.at.n += 1;
        self.changes_size += written;
        self
    }
}

/// A line applied to `sealed`, strictly: its number the one expected; every
/// field it names one this Sioul keeps by key, and kept by key in `sealed`
/// (`needed` said); each value read as its field's; each key taken out there,
/// never in both lists. One fault, and the files' part does not read.
pub(super) fn apply(sealed: &mut Sealed, line: &Line, expected: u64) -> Result<(), &'static str> {
    if line.n != expected {
        return Err("a line of changes out of order");
    }
    let mut fields = fields_mut(sealed);
    let names: Vec<&'static str> = fields.iter().map(|(name, _)| *name).collect();
    for (name, keys) in &line.del {
        let at = fields_index(&names, name)?;
        if line.set.get(name).is_some_and(|set| keys.iter().any(|key| set.contains_key(key))) {
            return Err("a key both set and taken out");
        }
        for key in keys {
            if !fields[at].1.del(key) {
                return Err("a key taken out that was not there");
            }
        }
    }
    for (name, values) in &line.set {
        let at = fields_index(&names, name)?;
        for (key, value) in values {
            fields[at].1.set(key, value)?;
        }
    }
    Ok(())
}

/// Where a field named by a line is: a fault when this Sioul does not keep it by key, or `sealed` does not now.
fn fields_index(names: &[&'static str], name: &str) -> Result<usize, &'static str> {
    names.iter().position(|known| *known == name).ok_or(if KEYED.contains(&name) { "a line names a field not kept by key now" } else { "a line names a field this Sioul does not know" })
}

/// Whether the base of `head` and its `n` lines are taken with a
/// `memory.json` that says `said`: in the lineage it says, at its fold with as
/// many lines or more; or one fold ahead, when that base took in every line
/// `memory.json` says of the fold before (`Head::over`): one that took in fewer
/// was left by a cut fold, and lines came beside it since. Two folds ahead or
/// more is never taken: no cut save leaves that. Or, when `memory.json` says no
/// place, a base made from an older `files.json` (a first save cut between that
/// file's removal and `memory.json`). Never with no memory of this computer's.
pub(super) fn taken(head: &Head, n: u64, said: &Said) -> bool {
    match said {
        Said::At(at) if head.id != at.id => false,
        Said::At(at) if head.fold == at.fold => n >= at.n,
        Said::At(at) => at.fold.checked_add(1) == Some(head.fold) && head.over >= at.n,
        Said::Nothing => head.from == FROM_OLDER,
        Said::NoMemory => false,
    }
}

/// The base's text: its head, then `sealed`'s JSON, a line each.
pub(super) fn base_text(head: &Head, sealed: &Sealed) -> Result<String, String> {
    let body = serde_json::to_string(sealed).map_err(|e| e.to_string())?;
    Ok(format!("{}\n{body}\n", head.text()))
}

// Reading.

/// The base and the changes that continue it, as on the disk, not replayed yet.
struct OnDisk {
    head: Head,
    /// The base's second line: `Sealed`'s JSON.
    body: String,
    base_size: u64,
    /// The changes' lines after their head, when their head names this base; else none.
    lines: Vec<String>,
    /// Their plain bytes, head included; 0 when they continue another base.
    changes_size: u64,
}

/// The base and its changes read. Ok(None): no base. Their stamps are taken
/// before and after: a base that changed meanwhile (another process folding,
/// which a reader without the exchanges' lock may meet) is read again, a few
/// times, then said lost; under the lock it never changes. Changes whose head
/// names another base, the base the same before and after, are left from
/// before a fold: passed over.
fn on_disk(memory: &Path) -> Result<Option<OnDisk>, &'static str> {
    let (base, changes) = (base_path(memory), changes_path(memory));
    for _ in 0..READ_TRIES {
        let before = (stamp_at(&base), stamp_at(&changes));
        let text = match crate::files::read(&base) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| "the base is not text")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if before.0.is_none() && stamp_at(&base).is_none() {
                    return Ok(None);
                }
                continue;
            }
            Err(_) => return Err("the base does not read"),
        };
        let read_changes = crate::files::read_lines(&changes);
        if (stamp_at(&base), stamp_at(&changes)) != before {
            continue;
        }
        // Exactly two lines, each ended: anything else is not a base written whole.
        let mut parts = text.split('\n');
        let (Some(head), Some(body), Some(""), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Err("the base is not whole") };
        let head_read = Head::read(head).ok_or("the base's head does not read")?;
        let base_size = text.len() as u64;
        let (lines, changes_size) = match read_changes.map_err(|_| "the changes do not read")? {
            None => (Vec::new(), 0),
            Some(read) if read.damaged => return Err("a line of the changes does not read"),
            Some(read) => {
                let mut lines = read.lines.into_iter();
                let first = lines.next().ok_or("the changes have no head")?;
                let theirs = Head::read(&first).ok_or("the changes' head does not read")?;
                if theirs.same_base(&head_read) {
                    let lines: Vec<String> = lines.collect();
                    let size = first.len() as u64 + 1 + lines.iter().map(|line| line.len() as u64 + 1).sum::<u64>();
                    (lines, size)
                } else {
                    (Vec::new(), 0)
                }
            }
        };
        return Ok(Some(OnDisk { head: head_read, body: body.to_string(), base_size, lines, changes_size }));
    }
    Err("the base changed while it was read")
}

/// The files' part beside `memory.json`, as `memory.json` says it (`said`,
/// read first: a writer writes the files' part before it, so that a reader
/// never sees a `memory.json` newer than the files' part it then reads).
/// `files.json` there: read alone (an older Sioul's, or never moved yet),
/// whether it is there decided by reading it, never by asking first. Else the
/// base, this computer's, and its changes, replayed strictly (`apply`), then
/// taken only at or after the place `memory.json` says (`taken`).
pub(super) fn read(memory: &Path, computer: &str, said: &Said) -> Read {
    match crate::files::read_to_string(sealed_path(memory)) {
        Ok(text) => {
            return match serde_json::from_str::<Sealed>(&text) {
                Ok(sealed) if sealed.computer == computer => Read::Older(sealed),
                Ok(_) => Read::Lost("files.json is another computer's"),
                Err(_) => Read::Lost("files.json does not read"),
            };
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Read::Lost("files.json does not read"),
    }
    let disk = match on_disk(memory) {
        Ok(Some(disk)) => disk,
        Ok(None) => return if matches!(said, Said::At(_)) { Read::Lost("the base is gone") } else { Read::None },
        Err(why) => return Read::Lost(why),
    };
    let Ok(mut sealed) = serde_json::from_str::<Sealed>(&disk.body) else { return Read::Lost("the base's memory does not read") };
    if sealed.computer != computer {
        return Read::Lost("the base is another computer's");
    }
    for (i, text) in disk.lines.iter().enumerate() {
        let Ok(line) = serde_json::from_str::<Line>(text) else { return Read::Lost("a line of the changes does not read") };
        if let Err(why) = apply(&mut sealed, &line, i as u64 + 1) {
            return Read::Lost(why);
        }
    }
    let place = FilesAt { id: disk.head.id.clone(), fold: disk.head.fold, n: disk.lines.len() as u64 };
    if !taken(&disk.head, place.n, said) {
        return Read::Lost(match said {
            Said::NoMemory => "its memory is not there",
            _ => "it is behind its memory",
        });
    }
    let was = was_of(&sealed, place, disk.base_size, disk.changes_size);
    Read::Taken(sealed, was)
}

/// What `memory.json` says of the files' part, read for that alone.
pub(super) fn said_by(memory: &Path, computer: &str) -> Said {
    #[derive(Deserialize)]
    struct Part {
        #[serde(default)]
        computer: String,
        #[serde(default)]
        files_at: Option<FilesAt>,
    }
    match crate::files::read(memory).ok().and_then(|bytes| serde_json::from_slice::<Part>(&bytes).ok()) {
        Some(part) if part.computer == computer => part.files_at.map_or(Said::Nothing, Said::At),
        _ => Said::NoMemory,
    }
}

/// The two fields the small readers ask (`own_sealed`, `needed_sealed`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Small {
    #[serde(default)]
    pub(super) computer: String,
    #[serde(default)]
    pub(super) mine: BTreeMap<String, (i64, u64)>,
    #[serde(default)]
    pub(super) needed: Option<BTreeSet<String>>,
}

/// `mine` and `needed` alone, for a reader that holds no lock: `memory.json`
/// read first, then `files.json` when it is there (as before), else the base
/// (those fields alone, the rest passed over) and its changes (their `set`
/// and `del` for those fields), with the same checks as a whole read: the
/// lines in order, each field a known one, each key taken out there, the
/// place at or after what `memory.json` says. None: lost, or not this
/// computer's; then no sealed file of this device's is sent, and the pull
/// lets go of nothing.
pub(super) fn read_small(memory: &Path, computer: &str) -> Option<Small> {
    let said = said_by(memory, computer);
    match crate::files::read(sealed_path(memory)) {
        Ok(bytes) => return serde_json::from_slice::<Small>(&bytes).ok().filter(|small| small.computer == computer),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }
    let disk = on_disk(memory).ok()??;
    let mut small = serde_json::from_str::<Small>(&disk.body).ok().filter(|small| small.computer == computer)?;
    for (i, text) in disk.lines.iter().enumerate() {
        let line = serde_json::from_str::<Line>(text).ok()?;
        if line.n != i as u64 + 1 {
            return None;
        }
        for name in line.set.keys().chain(line.del.keys()) {
            if !KEYED.contains(&name.as_str()) || (name == "needed" && small.needed.is_none()) {
                return None;
            }
        }
        for (name, keys) in &line.del {
            if line.set.get(name).is_some_and(|set| keys.iter().any(|key| set.contains_key(key))) {
                return None;
            }
            let field: &mut dyn Keyed = match (name.as_str(), small.needed.as_mut()) {
                ("mine", _) => &mut small.mine,
                ("needed", Some(needed)) => needed,
                _ => continue,
            };
            if keys.iter().any(|key| !field.del(key)) {
                return None;
            }
        }
        for (name, values) in &line.set {
            let field: &mut dyn Keyed = match (name.as_str(), small.needed.as_mut()) {
                ("mine", _) => &mut small.mine,
                ("needed", Some(needed)) => needed,
                _ => continue,
            };
            if values.iter().any(|(key, value)| field.set(key, value).is_err()) {
                return None;
            }
        }
    }
    taken(&disk.head, disk.lines.len() as u64, &said).then_some(small)
}

#[cfg(test)]
mod tests {
    //! The files' part alone: saved as a base and lines, read back. Fiction only.

    use super::*;

    /// A small generator of numbers, the same from one run to the next.
    struct Steps(u64);

    impl Steps {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// A value of the field `name`, as a line holds it, made from `r`.
    fn value_of(name: &str, r: u64) -> Value {
        let i = (r % 1_000_000) as i64;
        match name {
            "entries" => serde_json::json!({"c": r % 1000, "w": format!("device-{}", r % 3), "h": format!("{r:016x}"), "b": if r % 2 == 0 { String::new() } else { format!("{:x}", r / 3) }}),
            "files" => serde_json::json!({"size": r % 5000, "modified": r, "entries": [[format!("k{}", r % 7), format!("{r:x}")]], "seen": i % 2}),
            "pending" => serde_json::json!([if r % 2 == 0 { Value::Null } else { Value::String(format!("{r:x}")) }, r % 100, "device-1"]),
            "bases" => serde_json::json!(format!("base-{r:x}")),
            "named" => serde_json::json!([format!("v{}", r % 5), format!("v{}", r % 11)]),
            "mine" => serde_json::json!([i, r % 9000]),
            "theirs" => serde_json::json!([format!("device-{}", r % 3), i]),
            "removed" => serde_json::json!([format!("device-{}", r % 3), (r % 40) as u32]),
            "removed_at" => serde_json::json!([r % 900, i, -i]),
            "takes" => serde_json::json!([format!("{r:x}"), "device-2", (r % 9) as u32, r % 77, i]),
            "damaged" => serde_json::json!([r % 10, r % 20, r % 30]),
            "failing" => serde_json::json!([format!("{r:x}"), i, (r % 5) as u32]),
            "adopted" | "confirmed" | "confirmed_files" | "bulk" | "needed" => Value::Bool(true),
            // `stamped`, `named_at`, `missing`, `gone`, `replaced`, `changing`: a time.
            _ => serde_json::json!(i),
        }
    }

    /// A `Sealed` with every field filled, each named (no `..`): a field added
    /// to `Sealed` must be filled here too.
    fn filled() -> Sealed {
        let mut sealed = Sealed {
            computer: "desk".to_string(),
            entries: BTreeMap::new(),
            files: BTreeMap::new(),
            pending: BTreeMap::new(),
            bases: BTreeMap::new(),
            named: BTreeMap::new(),
            mine: BTreeMap::new(),
            stamped: BTreeMap::new(),
            adopted: BTreeSet::new(),
            named_at: BTreeMap::new(),
            theirs: BTreeMap::new(),
            removed: BTreeMap::new(),
            removed_at: BTreeMap::new(),
            takes: BTreeMap::new(),
            damaged: BTreeMap::new(),
            missing: BTreeMap::new(),
            failing: BTreeMap::new(),
            gone: BTreeMap::new(),
            confirmed: BTreeSet::new(),
            confirmed_files: BTreeSet::new(),
            bulk: BTreeSet::new(),
            replaced: BTreeMap::new(),
            needed: Some(BTreeSet::new()),
            checked: 0,
            tidied: 0,
            tables: vec!["table-1".to_string()],
            changing: BTreeMap::new(),
        };
        let mut steps = Steps(0x5e10_f11e);
        for (name, field) in fields_mut(&mut sealed) {
            for k in 0..3 {
                field.set(&format!("files/notes/{name}-{k}.md"), &value_of(name, steps.next())).unwrap();
            }
        }
        sealed
    }

    fn json(sealed: &Sealed) -> String {
        serde_json::to_string(sealed).unwrap()
    }

    /// A save's line written and read back as the disk holds it.
    fn line_of(sealed: &Sealed, was: &Was) -> Option<(Line, Was)> {
        match plan(sealed, Some(was), None) {
            Plan::Same => None,
            Plan::Line(text, delta) => {
                let written = text.len() as u64 + 1;
                let line: Line = serde_json::from_str(&text).unwrap();
                Some((line, was.clone().after(delta, written)))
            }
            Plan::Fold => panic!("a change of keys never folds below the floor"),
        }
    }

    #[test]
    fn every_field_kept_by_key_is_named_once() {
        let names: Vec<&str> = fields(&filled()).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, KEYED, "the fields kept by key, in KEYED's order");
        let mut not_said = filled();
        not_said.needed = None;
        assert_eq!(fields(&not_said).len(), KEYED.len() - 1, "needed not said: not kept by key");
        // Each name is a field of `Sealed` as its JSON names it.
        let value: Value = serde_json::to_value(filled()).unwrap();
        for name in KEYED {
            assert!(value.get(name).is_some(), "{name}");
            // A save compares only the fields whose part moved, found by the field's name.
            assert!(SEALED_PARTS.contains(&name), "{name}: a part of its own name");
        }
    }

    /// The base and its lines applied give back what was saved, after a
    /// hundred random steps in every field (keys set, changed, taken out),
    /// a line after each.
    #[test]
    fn what_is_read_back_is_what_was_saved() {
        let mut live = filled();
        let base = json(&live);
        let mut was = was_of(&live, FilesAt { id: "0123456789abcdef".into(), fold: 1, n: 0 }, base.len() as u64, 0);
        let mut lines: Vec<Line> = Vec::new();
        let mut steps = Steps(0xdead_beef);
        for step in 0..100 {
            {
                let mut fields = fields_mut(&mut live);
                let at = steps.below(fields.len() as u64) as usize;
                let name = fields[at].0;
                let field = &mut fields[at].1;
                let key = format!("files/notes/{name}-{}.md", steps.below(5));
                match steps.below(3) {
                    0 => {
                        let _ = field.del(&key);
                    }
                    _ => field.set(&key, &value_of(name, steps.next())).unwrap(),
                }
            }
            if let Some((line, after)) = line_of(&live, &was) {
                assert_eq!(line.n, was.at.n + 1, "step {step}");
                lines.push(line);
                was = after;
            }
            // The hashes kept by key are those of the memory now.
            assert_eq!(was.keyed, was_of(&live, FilesAt::default(), 0, 0).keyed, "step {step}");
        }
        assert!(lines.len() > 50, "most steps change something: {}", lines.len());
        let mut replayed: Sealed = serde_json::from_str(&base).unwrap();
        for (i, line) in lines.iter().enumerate() {
            apply(&mut replayed, line, i as u64 + 1).unwrap();
        }
        assert_eq!(json(&replayed), json(&live), "the base and its lines give back the memory");
    }

    #[test]
    fn a_line_names_only_what_moved() {
        let mut live = filled();
        let was = was_of(&live, FilesAt { id: "0123456789abcdef".into(), fold: 1, n: 4 }, 1 << 20, 900);
        assert!(matches!(plan(&live, Some(&was), None), Plan::Same), "nothing moved: nothing written");
        live.mine.insert("files/notes/mine-1.md".into(), (42, 7));
        let (line, after) = line_of(&live, &was).unwrap();
        assert_eq!(line.n, 5);
        assert_eq!(serde_json::to_string(&line.set).unwrap(), r#"{"mine":{"files/notes/mine-1.md":[42,7]}}"#);
        assert!(line.del.is_empty());
        assert_eq!(after.at.n, 5);
        live.adopted.remove("files/notes/adopted-2.md");
        let (line, _) = line_of(&live, &after).unwrap();
        assert!(line.set.is_empty());
        assert_eq!(line.del, BTreeMap::from([("adopted".to_string(), vec!["files/notes/adopted-2.md".to_string()])]));
        // A member set: said true.
        live.bulk.insert("files/notes/held.md".into());
        let (line, _) = line_of(&live, &after).unwrap();
        assert_eq!(line.set.get("bulk").and_then(|set| set.get("files/notes/held.md")), Some(&Value::Bool(true)));
        // Only the fields whose part moved are compared: a part that did not move is not read.
        let mut parts: SealedParts = [0; SEALED_PARTS.len()];
        let mut was_parts = was.clone();
        was_parts.parts = Some(parts);
        assert!(matches!(plan(&live, Some(&was_parts), Some(&parts)), Plan::Same), "no part moved: no key compared");
        parts[SEALED_PARTS.iter().position(|p| *p == "mine (times)").unwrap()] = 1;
        let Plan::Line(text, _) = plan(&live, Some(&was_parts), Some(&parts)) else { panic!("mine's times moved") };
        assert!(text.contains("\"mine\"") && !text.contains("\"bulk\"") && !text.contains("\"adopted\""), "{text}");
    }

    #[test]
    fn a_part_that_is_not_keyed_asks_for_a_fold() {
        let live = filled();
        let at = FilesAt { id: "0123456789abcdef".into(), fold: 2, n: 1 };
        let was = was_of(&live, at, 1 << 20, 400);
        assert!(matches!(plan(&live, None, None), Plan::Fold), "nothing known of the disk");
        let mut tables = filled();
        tables.tables.push("table-2".into());
        assert!(matches!(plan(&tables, Some(&was), None), Plan::Fold), "the tables");
        let mut computer = filled();
        computer.computer = "other".into();
        assert!(matches!(plan(&computer, Some(&was), None), Plan::Fold), "the computer");
        let mut not_said = filled();
        not_said.needed = None;
        assert!(matches!(plan(&not_said, Some(&was), None), Plan::Fold), "needed said, then not");
        let was_not_said = was_of(&not_said, FilesAt::default(), 1 << 20, 0);
        assert!(matches!(plan(&live, Some(&was_not_said), None), Plan::Fold), "needed not said, then said");
        // Changes past an eighth of the base (64 KiB at least): a fold.
        let mut big = filled();
        big.mine.insert("files/notes/large.md".into(), (1, 2));
        let small_base = was_of(&live, FilesAt { id: "0123456789abcdef".into(), fold: 2, n: 3 }, 1 << 20, (1 << 17) - 10);
        assert!(matches!(plan(&big, Some(&small_base), None), Plan::Fold), "past an eighth");
        let floor = was_of(&live, FilesAt { id: "0123456789abcdef".into(), fold: 2, n: 3 }, 1000, FOLD_FLOOR - 200);
        assert!(matches!(plan(&big, Some(&floor), None), Plan::Line(..)), "below the floor: a line");
    }

    #[test]
    fn a_line_out_of_order_a_field_unknown_or_a_key_not_there_is_a_fault() {
        let line = |text: &str| serde_json::from_str::<Line>(text).unwrap();
        let good = line(r#"{"n":3,"set":{"mine":{"files/notes/a.md":[1,2]}},"del":{"bulk":["files/notes/bulk-0.md"]}}"#);
        assert!(apply(&mut filled(), &good, 3).is_ok());
        assert_eq!(apply(&mut filled(), &good, 2), Err("a line of changes out of order"));
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"set":{"elsewhere":{"k":1}}}"#), 1), Err("a line names a field this Sioul does not know"));
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"del":{"tables":["table-1"]}}"#), 1), Err("a line names a field this Sioul does not know"), "a folded field is never in a line");
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"del":{"mine":["files/notes/none.md"]}}"#), 1), Err("a key taken out that was not there"));
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"set":{"mine":{"files/notes/a.md":"soon"}}}"#), 1), Err("a value does not read as its field's"));
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"set":{"bulk":{"files/notes/a.md":false}}}"#), 1), Err("a set's member is not said true"));
        assert_eq!(apply(&mut filled(), &line(r#"{"n":1,"set":{"bulk":{"files/notes/bulk-0.md":true}},"del":{"bulk":["files/notes/bulk-0.md"]}}"#), 1), Err("a key both set and taken out"));
        let mut not_said = filled();
        not_said.needed = None;
        assert_eq!(apply(&mut not_said, &line(r#"{"n":1,"set":{"needed":{"x":true}}}"#), 1), Err("a line names a field not kept by key now"));
        assert!(serde_json::from_str::<Line>(r#"{"n":1,"later":true}"#).is_err(), "anything else in a line: it does not read");
    }

    #[test]
    fn needed_said_empty_is_not_needed_not_said() {
        let mut empty = filled();
        empty.needed = Some(BTreeSet::new());
        let mut not_said = filled();
        not_said.needed = None;
        let head = Head::new("0123456789abcdef", 1, "");
        for (sealed, said) in [(&empty, true), (&not_said, false)] {
            let text = base_text(&head, sealed).unwrap();
            let back: Sealed = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
            assert_eq!(back.needed.is_some(), said, "said {said}: through the base");
            assert_eq!(back.needed, sealed.needed);
        }
        let was = was_of(&empty, FilesAt::default(), 1 << 20, 0);
        assert!(matches!(plan(&not_said, Some(&was), None), Plan::Fold), "said empty, then not said: a fold, never a line");
        // Said empty, then a name: a line; then none again: a line too, and it stays said.
        let mut one = empty.clone_sealed();
        one.needed.as_mut().unwrap().insert("blob-a".into());
        let (line, after) = line_of(&one, &was).unwrap();
        let mut replayed = empty.clone_sealed();
        apply(&mut replayed, &line, 1).unwrap();
        assert_eq!(replayed.needed, Some(BTreeSet::from(["blob-a".to_string()])));
        let (line, _) = line_of(&empty, &after).unwrap();
        apply(&mut replayed, &line, 2).unwrap();
        assert_eq!(replayed.needed, Some(BTreeSet::new()), "said, empty");
    }

    #[test]
    fn the_place_is_taken_only_at_or_after_what_the_memory_says() {
        let head = |id: &str, fold: u64| Head::new(id, fold, "");
        let folded = |id: &str, fold: u64, n: u64| Head::folding(&FilesAt { id: id.into(), fold, n });
        let older = Head::new("bbbb", 1, FROM_OLDER);
        let said = Said::At(FilesAt { id: "aaaa".into(), fold: 3, n: 5 });
        assert!(taken(&head("aaaa", 3), 5, &said), "the same place");
        assert!(taken(&head("aaaa", 3), 6, &said), "a line ahead");
        assert!(!taken(&head("aaaa", 3), 4, &said), "a line behind");
        assert!(!taken(&head("aaaa", 2), 9, &said), "a fold behind, whatever its lines");
        assert!(taken(&folded("aaaa", 3, 5), 0, &said), "a fold ahead, that took in those lines");
        assert!(taken(&folded("aaaa", 3, 6), 2, &said), "a fold ahead, that took in one more, and two lines since");
        assert!(!taken(&folded("aaaa", 3, 4), 0, &said), "a fold ahead, that took in fewer: left by a cut fold");
        assert!(!taken(&folded("aaaa", 3, 4), 9, &said), "whatever its own lines");
        assert!(!taken(&folded("aaaa", 4, 9), 0, &said), "two folds ahead");
        assert!(!taken(&folded("bbbb", 3, 9), 9, &said), "another lineage");
        assert!(!taken(&older, 0, &said), "another lineage, from an older file");
        assert!(taken(&older, 0, &Said::Nothing), "no place said, a base from an older file: a first save cut before memory.json");
        assert!(!taken(&head("bbbb", 1), 0, &Said::Nothing), "no place said, any other base");
        assert!(!taken(&older, 0, &Said::NoMemory), "no memory of this computer's");
        assert!(!taken(&head("aaaa", 3), 5, &Said::NoMemory));
        // Every head reads back as written, one without `over` as none taken in.
        assert_eq!(Head::read(&folded("aaaa", 3, 5).text()), Some(folded("aaaa", 3, 5)));
        assert_eq!(Head::read(r#"{"sioul":"share-files","format":1,"id":"aaaa","fold":4}"#).map(|head| head.over), Some(0));
    }

    impl Sealed {
        /// A copy, through its JSON (`Sealed` is not `Clone`); `needed` kept as said.
        fn clone_sealed(&self) -> Sealed {
            serde_json::from_str(&serde_json::to_string(self).unwrap()).unwrap()
        }
    }
}
