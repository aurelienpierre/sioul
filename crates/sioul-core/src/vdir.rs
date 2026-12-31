// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Address books and calendars on disk, as vdir: one folder per collection,
//! one file per contact (`.vcf`) or per event (`.ics`), the collection's name
//! and colour in the files `displayname` and `color`. pimsync, vdirsyncer,
//! khal and khard read the same folders
//! (<https://vdirsyncer.pimutils.org/en/stable/vdir.html>).
//!
//! What sync needs to remember, where each file sits on the server and its
//! ETag, lives apart in the state folder: the data folders hold only your
//! contacts and events.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::{data_dir, state_dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Contacts,
    Calendars,
}

impl Kind {
    /// `~/.local/share/sioul/contacts`, `…/calendars`.
    pub fn root(self) -> PathBuf {
        data_dir().join(self.folder())
    }

    fn folder(self) -> &'static str {
        match self {
            Kind::Contacts => "contacts",
            Kind::Calendars => "calendars",
        }
    }

    /// The extension of its items.
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Contacts => "vcf",
            Kind::Calendars => "ics",
        }
    }

    /// The media type a server expects for its items.
    pub fn media_type(self) -> &'static str {
        match self {
            Kind::Contacts => "text/vcard; charset=utf-8",
            Kind::Calendars => "text/calendar; charset=utf-8",
        }
    }
}

/// One address book or calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub kind: Kind,
    pub account: String,
    /// Its folder's name, made from the server's address of it.
    pub id: String,
    pub dir: PathBuf,
    pub name: String,
    /// "#4c6b5c", when the server gives one.
    pub color: Option<String>,
    /// The server lets you read it only.
    pub read_only: bool,
    /// For calendars: what it may hold ("VEVENT", "VTODO"); empty when the server does not say.
    pub components: Vec<String>,
}

impl Collection {
    /// Whether it stays on this device alone: the sharing between your devices
    /// never carries it (`ALONE`).
    pub fn alone(&self) -> bool {
        self.account == LOCAL && stays_here(&self.id)
    }

    /// Where it lives, in a word: "Google", its server's domain ("example.org");
    /// "" for one kept in Sioul alone, on no server.
    pub fn place(&self, config: &crate::config::Config) -> String {
        if self.account == LOCAL {
            return String::new();
        }
        // A subscribed calendar: where its address points.
        if self.account == SUBSCRIBED {
            let address = config.agenda.subscriptions.get(&self.id).map(|s| s.url.clone()).unwrap_or_default();
            return crate::sites::domain_of(&crate::sites::host_of(&address));
        }
        let account = config.account(&self.account);
        if matches!(crate::capabilities::provider_of_collection(account, self), crate::capabilities::Provider::Google | crate::capabilities::Provider::GoogleTasks) {
            return "Google".into();
        }
        account_domain(account, &self.account)
    }

    /// `place`, in words where it is on no server: "in Sioul, on no server", "on this device only".
    pub fn place_said(&self, config: &crate::config::Config, tr: &crate::i18n::Translator) -> String {
        let place = self.place(config);
        if place.is_empty() { tr.text(if self.alone() { "collection-here-alone" } else { "collection-here" }, None) } else { place }
    }

    /// Where it is kept, for the icon beside it wherever a calendar, a list or
    /// an address book is listed (28 November 2026): on this device only, or
    /// on a server, with the words a screen reader says and a tip shows
    /// ("On this device only", "On example.org").
    pub fn kept(&self, config: &crate::config::Config, tr: &crate::i18n::Translator) -> Kept {
        if self.alone() { Kept::alone(tr) } else { Kept::of(&self.place(config), tr) }
    }

    /// Its name and where it lives: "Agenda · example.org", "Maison · on this computer only";
    /// a calendar taking events and tasks, "Personnel · example.org · events and tasks";
    /// one someone else shares with you, its owner after its name: "Club · Sam · example.org"
    /// (`shared_by`; "shared with you" when its owner is not named).
    pub fn label(&self, config: &crate::config::Config, tr: &crate::i18n::Translator) -> String {
        let place = self.place_said(config, tr);
        let name = match self.shared_by() {
            Some(owner) if !owner.is_empty() => format!("{} · {owner}", self.name),
            Some(_) => format!("{} · {}", self.name, tr.text("collection-shared-with-you", None)),
            None => self.name.clone(),
        };
        // One that takes events and tasks says so, wherever it is offered (21 October 2026).
        if self.takes_both() { format!("{name} · {place} · {}", tr.text("collection-events-and-tasks", None)) } else { format!("{name} · {place}") }
    }

    /// Its name alone, for a card's pill (`short_names`): Nextcloud writes the
    /// owner after the name of one shared with you ("Club (Sam)"), taken off.
    pub fn bare_name(&self) -> &str {
        let name = self.name.trim();
        if owner_named(&self.id).is_none() {
            return name;
        }
        name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).map(|(bare, _)| bare.trim()).filter(|bare| !bare.is_empty()).unwrap_or(name)
    }

    /// Whose it is when someone else shares it with you (the person's word
    /// of 15 December 2026: a calendar shared with the person sat among their own):
    /// its owner's name as its server shows it (`State::owner_name`), else as
    /// its folder names them (Nextcloud's `…_shared_by_<owner>`), "" when not
    /// named; None when it is yours, or
    /// unknown. Its server's word first (`State::owned`, `DAV:owner` against
    /// your principal), else Nextcloud's name; never a guess on its title.
    pub fn shared_by(&self) -> Option<String> {
        self.shared_by_in(&crate::files::Pass::new())
    }

    /// `shared_by`, in a pass (`files::Pass`).
    pub fn shared_by_in(&self, pass: &crate::files::Pass) -> Option<String> {
        let state = State::load_in(&self.state_path(), pass);
        let shown = Some(state.owner_name.trim().to_string()).filter(|n| !n.is_empty());
        match (state.owned, owner_named(&self.id)) {
            (Some(true), _) | (None, None) => None,
            (_, folder) => Some(shown.or(folder).unwrap_or_default()),
        }
    }

    /// Whether its server gives you its busy times alone (`State::busy_only`).
    pub fn busy_only(&self) -> bool {
        self.kind == Kind::Calendars && State::load(&self.state_path()).busy_only
    }

    /// How many people see what it holds, as far as this device knows (shared
    /// ties A3): 1, yours alone; more when someone else shares it with you
    /// (them and you, at least) or you share it (readers included).
    pub fn audience(&self) -> usize {
        let state = State::load(&self.state_path());
        let theirs = state.owned == Some(false) || (state.owned.is_none() && owner_named(&self.id).is_some());
        1 + state.shared_with.len().max(usize::from(theirs))
    }

    /// Who else sees what it holds, as far as this device knows: the names
    /// its server shares it with, and its owner when someone else shares it
    /// with you (`owner_named`); none when it is yours alone. `audience` over
    /// one with no name known gives an empty list beside a true flag.
    pub fn seen_by(&self) -> (bool, Vec<String>) {
        let state = State::load(&self.state_path());
        let theirs = state.owned == Some(false) || (state.owned.is_none() && owner_named(&self.id).is_some());
        let mut names: Vec<String> = self.shared_by().filter(|n| theirs && !n.is_empty()).into_iter().collect();
        names.extend(state.shared_with.iter().map(|w| w.trim().trim_start_matches("principal:").trim_start_matches("group:").to_string()).filter(|w| !w.is_empty()));
        names.dedup();
        (theirs || !state.shared_with.is_empty(), names)
    }

    /// Whether it takes items of this kind ("VEVENT", "VTODO"): when the server says nothing, it does.
    pub fn holds(&self, component: &str) -> bool {
        self.components.is_empty() || self.components.iter().any(|c| c.eq_ignore_ascii_case(component))
    }

    /// Whether a new item of this kind may go into it ("VEVENT", "VTODO"):
    /// what it declares, its server's `supported-calendar-component-set`, or
    /// for a calendar of this device's own what Sioul wrote when it made it.
    /// It is the one reading the writers' guard makes (`calendar_takes`):
    /// a calendar is offered for a new event only when its save takes it.
    /// What it holds besides (`holds`: a stray event in a task list) still
    /// shows, but takes nothing new, since its server would refuse it (the
    /// invitations run of 10 December 2026: a task list holding two events
    /// was offered in the event form, then refused at Save).
    pub fn takes(&self, component: &str) -> bool {
        if self.kind != Kind::Calendars {
            return self.holds(component);
        }
        let declared = marks_of(&self.state_path()).components;
        if declared.is_empty() { self.holds(component) } else { declares(&declared, component) }
    }

    /// A calendar that takes both events and tasks: it shows in the agenda
    /// and among the task lists, and says so (`label`).
    pub fn takes_both(&self) -> bool {
        self.kind == Kind::Calendars && self.holds("VEVENT") && self.holds("VTODO")
    }
}

/// An account's server's domain ("example.org"), its id when it says none.
fn account_domain(account: Option<&crate::config::Account>, id: &str) -> String {
    let address = account.and_then(|a| a.url.clone().or_else(|| a.host.clone())).unwrap_or_default();
    let host = crate::sites::host_of(&if address.contains("://") { address } else { format!("https://{address}") });
    let domain = crate::sites::domain_of(&host);
    if domain.is_empty() { id.to_string() } else { domain }
}

/// Where a collection made on the account `id` would be kept ("local": this
/// device), for the icon beside a choice that makes one (an extension's "A
/// new calendar on …", 28 November 2026).
pub fn kept_on_account(config: &crate::config::Config, id: &str, tr: &crate::i18n::Translator) -> Kept {
    if id == ALONE {
        return Kept::alone(tr);
    }
    if id == LOCAL {
        return Kept::of("", tr);
    }
    let account = config.account(id);
    let place = if account.is_some_and(|a| a.auth.as_deref() == Some("google")) { "Google".to_string() } else { account_domain(account, id) };
    Kept::of(&place, tr)
}

/// Where a calendar, a list or an address book is kept, as the window marks
/// it (`Collection::kept`): an icon, and these words for screen readers and
/// in its tip (PlaceMark.qml, PlainComboBox.qml's `whereKept`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Kept {
    /// In Sioul alone; otherwise on a server.
    pub here: bool,
    /// "In Sioul, on no server", "On this device only", "On example.org".
    pub words: String,
}

impl Kept {
    /// On this device only, never on your other devices (`ALONE`).
    fn alone(tr: &crate::i18n::Translator) -> Kept {
        Kept { here: true, words: tr.text("collection-kept-alone", None) }
    }

    /// Where something is kept by its place in a word (`Collection::place`:
    /// "" for this device, else its server's domain or "Google").
    pub fn of(place: &str, tr: &crate::i18n::Translator) -> Kept {
        if place.is_empty() {
            return Kept { here: true, words: tr.text("collection-kept-here", None) };
        }
        let mut args = crate::i18n::args();
        args.set("server", place.to_string());
        Kept { here: false, words: tr.text("collection-kept-on", Some(&args)) }
    }
}

impl Collection {
    /// Its contacts or events, by file.
    pub fn items(&self) -> Vec<PathBuf> {
        self.items_in(&crate::files::Pass::new())
    }

    /// `items`, in a pass (`files::Pass`).
    pub fn items_in(&self, pass: &crate::files::Pass) -> Vec<PathBuf> {
        let Ok(entries) = pass.read_dir(&self.dir) else { return Vec::new() };
        let mut items: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == self.kind.extension()))
            .collect();
        items.sort();
        items
    }

    /// `items`, each with what `files::metadata` says of it, from one
    /// listing of the folder: a sealed folder's list is read once for all its
    /// files, never once a file (the agenda asked each calendar file's
    /// metadata in turn). A link listed is followed, as `metadata` follows it.
    pub fn items_with_metadata(&self) -> Vec<(PathBuf, crate::files::Metadata)> {
        self.items_with_metadata_in(&crate::files::Pass::new())
    }

    /// `items_with_metadata`, in a pass (`files::Pass`): each folder's list asked of the disk once in it.
    pub fn items_with_metadata_in(&self, pass: &crate::files::Pass) -> Vec<(PathBuf, crate::files::Metadata)> {
        let Ok(entries) = pass.read_dir(&self.dir) else { return Vec::new() };
        let mut items: Vec<(PathBuf, crate::files::Metadata)> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == self.kind.extension()))
            .filter_map(|e| {
                let path = e.path();
                let meta = match e.file_type() {
                    Ok(kind) if kind.is_symlink() => pass.metadata(&path),
                    _ => e.metadata(),
                };
                Some((path, meta.ok()?))
            })
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items
    }

    /// Where sync keeps what it knows of it.
    pub fn state_path(&self) -> PathBuf {
        state_path(&self.account, self.kind, &self.id)
    }
}

/// The names of `among`, in its order, for a card that offers them: each its
/// name alone (`bare_name`), and only where two are the same what tells them
/// apart, its owner when someone shares it with you, else where it is kept
/// ("Club · Sam", "Club · example.org"); its whole `label` if that is not enough.
pub fn short_names(among: &[Collection], config: &crate::config::Config, tr: &crate::i18n::Translator) -> Vec<String> {
    let same = |names: &[String], name: &str| names.iter().filter(|n| n.to_lowercase() == name.to_lowercase()).count() > 1;
    let bare: Vec<String> = among.iter().map(|c| c.bare_name().to_string()).collect();
    let told: Vec<String> = among
        .iter()
        .zip(&bare)
        .map(|(c, name)| {
            if !same(&bare, name) {
                return name.clone();
            }
            let apart = c.shared_by().filter(|owner| !owner.is_empty()).unwrap_or_else(|| c.place_said(config, tr));
            format!("{name} · {apart}")
        })
        .collect();
    among.iter().zip(&told).map(|(c, name)| if same(&told, name) { c.label(config, tr) } else { name.clone() }).collect()
}

/// The owner Nextcloud names in the id of a collection shared with you
/// (`personal_shared_by_sam` → "Sam"), its first letter in capitals;
/// None when the id says no such thing.
pub fn owner_named(id: &str) -> Option<String> {
    let (_, owner) = id.rsplit_once("_shared_by_")?;
    let owner = owner.trim();
    let mut letters = owner.chars();
    Some(letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default())
}

/// Where sync keeps what it knows of a collection.
pub fn state_path(account: &str, kind: Kind, id: &str) -> PathBuf {
    state_dir().join("dav").join(account).join(kind.folder()).join(format!("{id}.toml"))
}

/// Every collection of a kind, from every account, by account then name.
pub fn collections(kind: Kind) -> Vec<Collection> {
    collections_in(kind, &crate::files::Pass::new())
}

/// `collections`, in a pass (`files::Pass`): each folder's list asked of the
/// disk once, where a look at every collection asked each account's and
/// collection's folder several times, then its state, its name, its colour
/// and every file it holds, at each of the many calls a start makes.
pub fn collections_in(kind: Kind, pass: &crate::files::Pass) -> Vec<Collection> {
    every_collection_in(kind, pass).into_iter().filter(|c| {
        let state = State::load_in(&c.state_path(), pass);
        !state.deleted && !state.removed
    }).collect()
}

/// The mark of an account switched off, in its folder of each kind.
const OFF: &str = ".sioul-off";

/// An account's calendars and address books out of the pages (`off`), or back.
pub fn set_account_off(account: &str, off: bool) {
    for kind in [Kind::Contacts, Kind::Calendars] {
        let dir = kind.root().join(account);
        if off {
            if dir.present_dir() {
                let _ = crate::files::write(dir.join(OFF), "Switched off in Sioul's Accounts: these collections wait here.\n");
            }
        } else {
            let _ = crate::files::remove_file(dir.join(OFF));
        }
    }
}

/// The marks of switched-off accounts made to follow the configuration, on
/// this device: the mark is this device's own, while the configuration
/// travels; an account switched on again elsewhere (or here before, in a
/// window that died) kept its mark here, and its calendars and address
/// books, synced all the same, never showed (the phone of 21 October 2026).
/// `on`: the accounts switched on; `off`: those switched off. Whether any mark changed.
pub fn follow_switches(on: &[String], off: &[String]) -> bool {
    let mut changed = false;
    for kind in [Kind::Contacts, Kind::Calendars] {
        for (accounts, wanted) in [(on, false), (off, true)] {
            for account in accounts.iter().filter(|a| one_folder(a)) {
                let dir = kind.root().join(account);
                let marked = dir.join(OFF).present();
                if marked != wanted && (wanted || marked) && dir.present_dir() {
                    set_account_off(account, wanted);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Items being moved from one collection to another (an event to another
/// calendar: `move_item`), each `from` → `to` written before the move and
/// taken out after it, so that a move cut short (a crash, Android stopping
/// Sioul) is finished at the next look (`finish_moves`): never twice, never lost.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Moves {
    #[serde(default, rename = "move")]
    moves: Vec<Move>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Move {
    from: PathBuf,
    to: PathBuf,
    /// Taken out with `from` once `to` is there (an item made another: its
    /// task's time blocks, `replace_items`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    also: Vec<PathBuf>,
    /// Written before `to`, taken back when `to` never came (a task's time
    /// block, made with the task an appointment becomes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    made: Vec<PathBuf>,
}

fn moves_path() -> PathBuf {
    crate::config::state_dir().join("dav").join("moves.toml")
}

fn moves_load() -> Moves {
    crate::files::read_to_string(moves_path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

fn moves_save(moves: &Moves) -> Result<(), String> {
    let path = moves_path();
    if moves.moves.is_empty() {
        let _ = crate::files::remove_file(&path);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::filelock::replace(&path, toml::to_string(moves).map_err(|e| e.to_string())?.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
thread_local! {
    /// Tests only: the step after which a move stops, as a crash would (1: the
    /// move noted, 2: what goes with it made, 3: written there, 4: taken out
    /// here). Never in a build.
    static CRASH_AFTER: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Whether a move stops here, as a crash would (tests only).
fn crashed(step: u8) -> bool {
    #[cfg(test)]
    if CRASH_AFTER.with(std::cell::Cell::get) == step {
        return true;
    }
    let _ = step;
    false
}

/// An item moved to another collection's folder as `to` (21 October 2026):
/// noted first, then written there, then taken out here, then the note
/// gone; a step cut short is finished by `finish_moves`. Its sync sends the
/// new item and the deletion, whatever their accounts (this device's own
/// calendar to a server's: the event reaches your other devices).
pub fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    // Read under the journal's lock, never before it: a sync writing it in
    // between is moved as it wrote it (the review of 22 October 2026, F8).
    crate::filelock::with_lock(&moves_path(), || {
        let text = crate::files::read_to_string(from).map_err(|e| e.to_string())?;
        // An event's: through the one rule (`agenda::guard`), as it is now, before anything is noted.
        guarded(from, crate::agenda::Change::Move)?;
        guarded(to, crate::agenda::Change::Write(&text))?;
        replace_locked(from, &[], &[], to, &text)
    })
}

/// Items made another (a task made an appointment, an appointment a task,
/// 21 October 2026): `gone` (the first, then what goes with it: a task's
/// time blocks) replaced by `to`, written as `text`, with `made` written
/// just before it (a time block for the task an event becomes). The same
/// steps as a move: noted, `made` then `to` written, `gone` taken out, the
/// note gone. Cut short before `to` is whole, `made` is taken back and
/// `gone` kept; after, `gone` is taken out (`finish_moves`): never both,
/// never neither.
pub fn replace_items(gone: &[PathBuf], made: &[(PathBuf, String)], to: &Path, text: &str) -> Result<(), String> {
    let Some((from, also)) = gone.split_first() else { return Err("nothing to replace".into()) };
    // Each event among them through the one rule (`agenda::guard`) before anything is noted:
    // refused, nothing is done (a meeting with others never taken out, a calendar you only read never written).
    for path in gone.iter().filter(|p| p.as_path() != to) {
        guarded(path, crate::agenda::Change::Delete)?;
    }
    for (path, made) in made {
        guarded(path, crate::agenda::Change::Write(made))?;
    }
    guarded(to, crate::agenda::Change::Write(text))?;
    // One move at a time, in this program and between programs (the window,
    // `sioul`, a sync): another finishing moves meanwhile never takes back
    // what one under way has made, nor clears its note (22 October 2026; the
    // Windows run of `an_item_made_another_cut_at_each_step_ends_once`,
    // whose journal another test finished in between).
    crate::filelock::with_lock(&moves_path(), || replace_locked(from, also, made, to, text))
}

/// `replace_items`, the journal's lock held.
fn replace_locked(from: &Path, also: &[PathBuf], made: &[(PathBuf, String)], to: &Path, text: &str) -> Result<(), String> {
    finish_moves_now();
    let mut moves = moves_load();
    moves.moves.push(Move { from: from.to_path_buf(), to: to.to_path_buf(), also: also.to_vec(), made: made.iter().map(|(p, _)| p.clone()).collect() });
    moves_save(&moves)?;
    if crashed(1) {
        return Ok(());
    }
    for (path, text) in made {
        write_item(path, text)?;
    }
    if crashed(2) {
        return Ok(());
    }
    write_item(to, text)?;
    if crashed(3) {
        return Ok(());
    }
    // The old one taken out, unless the new one took its place: the same
    // collection, the same name (a plan's task become its event, the review
    // of 22 October 2026, F1: both were lost).
    if from != to {
        crate::files::remove_file(from).map_err(|e| e.to_string())?;
        counted(from);
    }
    for path in also.iter().filter(|p| p.as_path() != to) {
        let _ = crate::files::remove_file(path);
        counted(path);
    }
    if crashed(4) {
        return Ok(());
    }
    finish_moves_now();
    Ok(())
}

/// Every move cut short, finished: the item there and still here, taken out
/// here (written whole before the note said so), with what goes with it; not
/// there, the move forgotten, the item kept here and what was made for it
/// taken back; gone from here, the move done. Called before each move and
/// each sync of contacts and calendars.
pub fn finish_moves() {
    // Refused, the journal stays as it is, and the next move or sync, which
    // takes the same lock first, finishes it.
    let finished: Result<(), crate::filelock::LockRefused> = crate::filelock::with_lock(&moves_path(), || {
        finish_moves_now();
        Ok(())
    });
    if let Err(refused) = finished {
        eprintln!("sioul: moves: {refused}");
    }
}

/// `finish_moves`, the journal's lock held.
fn finish_moves_now() {
    let moves = moves_load();
    if moves.moves.is_empty() {
        return;
    }
    for m in &moves.moves {
        if m.to.present() {
            // Never the item made, when it took the old one's place (one collection, one name: F1).
            for path in std::iter::once(&m.from).chain(&m.also).filter(|p| **p != m.to) {
                if path.present() {
                    let _ = crate::files::remove_file(path);
                }
                // Its deletion on its server waits for the new item to be there (F6).
                note_moved(path, &m.to);
            }
        } else {
            for path in &m.made {
                let _ = crate::files::remove_file(path);
            }
        }
    }
    let _ = moves_save(&Moves::default());
}

/// Items moved or made another here, whose old copy's deletion on its
/// server waits until the new one is there (the review of 22 October 2026,
/// F6: a refused PUT after the DELETE lost the event on every other device).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Moved {
    #[serde(default, rename = "moved")]
    moved: Vec<MovedItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct MovedItem {
    old: PathBuf,
    new: PathBuf,
}

fn moved_path() -> PathBuf {
    crate::config::state_dir().join("dav").join("moved.toml")
}

/// The moves noted, read without their lock: replaced whole (`replace`), the
/// file read is one of its versions whole.
fn moved_read<T>(f: impl FnOnce(&Moved) -> T) -> T {
    let moved: Moved = crate::files::read_to_string(moved_path()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    f(&moved)
}

/// The moves noted changed by `f` under their lock, written when it changed
/// them. Refused (`LockRefused`), nothing changes.
fn moved_change<T>(f: impl FnOnce(&mut Moved) -> T) -> Result<T, crate::filelock::LockRefused> {
    let path = moved_path();
    crate::filelock::with_lock(&path, || {
        let mut moved: Moved = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        let before = moved.moved.clone();
        let out = f(&mut moved);
        if moved.moved != before {
            if moved.moved.is_empty() {
                let _ = crate::files::remove_file(&path);
            } else if let Ok(text) = toml::to_string(&moved) {
                if let Some(parent) = path.parent() {
                    let _ = crate::files::create_dir_all(parent);
                }
                let _ = crate::filelock::replace(&path, text.as_bytes());
            }
        }
        Ok(out)
    })
}

/// A move noted, one note for each old copy (review of f85f504, M2): moved
/// again before its server heard, an earlier old copy now waits for the last
/// new one, since the copy it waited for is gone (a to b, then b to c: a's old
/// copy waits for c, never in both calendars, on some server all along).
/// Moved back to an old copy's place, that copy is the item again, and nothing
/// waits for it.
fn note_moved(old: &Path, new: &Path) {
    let noted = moved_change(|m| {
        m.moved.retain(|i| i.old != old);
        for item in m.moved.iter_mut().filter(|i| i.new == old) {
            item.new = new.to_path_buf();
        }
        m.moved.retain(|i| i.old != new);
        if old != new {
            m.moved.push(MovedItem { old: old.to_path_buf(), new: new.to_path_buf() });
        }
    });
    // Called under the moves' journal's lock, taken a moment before in the
    // same folder: a refusal here is rare, and said in the log.
    if let Err(refused) = noted {
        eprintln!("sioul: moves: {refused}");
    }
}

/// The new item an old one's deletion on its server waits for, while the
/// new one is not there yet (`dav`: its PUT first, then the DELETE): None
/// once it is, or when nothing waits.
pub fn deletion_waits_for(old: &Path) -> Option<PathBuf> {
    let new = moved_read(|m| m.moved.iter().find(|i| i.old == old).map(|i| i.new.clone()))?;
    (!new_is_there(old, &new)).then_some(new)
}

/// The new item of a move whose old copy is `old`, while that item is here
/// and the old copy's deletion has not been done on its server, whether it
/// still waits for the new one or not (`deletion_waits_for`). A change to the
/// old copy on its server finds its place here: the move holds, never a copy
/// in both calendars (`dav`, review of round 4, R4-F).
pub fn moved_away(old: &Path) -> Option<PathBuf> {
    moved_read(|m| m.moved.iter().find(|i| i.old == old).map(|i| i.new.clone())).filter(|new| new.present())
}

/// Whether the new item of a move is on its server, or needs not be: gone
/// since, kept on this device alone, or in the old one's own collection.
fn new_is_there(old: &Path, new: &Path) -> bool {
    if !new.present() || new.parent() == old.parent() {
        return true;
    }
    let found = [Kind::Calendars, Kind::Contacts].into_iter().find_map(|kind| {
        let rest = new.strip_prefix(kind.root()).ok()?;
        let mut parts = rest.components().map(|c| c.as_os_str().to_string_lossy().to_string());
        Some((kind, parts.next()?, parts.next()?, parts.next()?))
    });
    let Some((kind, account, id, file)) = found else { return true };
    if account == LOCAL {
        return true;
    }
    State::load(&state_path(&account, kind, &id)).items.iter().any(|i| i.file == file && (!i.etag.is_empty() || !i.hash.is_empty()))
}

/// Every item moved here whose old copy's deletion has not been done on its
/// server yet, as (old, new): what the sync may move on the server itself
/// (WebDAV MOVE, `dav::move_on_server`) rather than send anew and delete.
pub fn moves_waiting() -> Vec<(PathBuf, PathBuf)> {
    moved_read(|m| m.moved.iter().map(|i| (i.old.clone(), i.new.clone())).collect())
}

/// The old copy's deletion done on its server: nothing waits for it any more.
pub fn deletion_done(old: &Path) {
    // Refused, it stays noted: the next sync asks the server again.
    if let Err(refused) = moved_change(|m| m.moved.retain(|i| i.old != old)) {
        eprintln!("sioul: moves: {refused}");
    }
}

/// Whether `new` is an item moved or made here whose old copy may still be
/// on its server: never replaced by what the server holds under its UID.
pub fn moved_here(new: &Path) -> bool {
    moved_read(|m| m.moved.iter().any(|i| i.new == new))
}

/// The folders of the collections of accounts switched off (`set_account_off`):
/// out of the pages, their items still here.
pub fn switched_off_dirs(kind: Kind) -> Vec<PathBuf> {
    let Ok(accounts) = crate::files::read_dir(kind.root()) else { return Vec::new() };
    accounts
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.present_dir() && p.join(OFF).present())
        .flat_map(|account| crate::files::read_dir(account).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.present_dir()))
        .collect()
}

/// Every collection kept here, those deleted and not yet gone from the server included.
pub fn every_collection(kind: Kind) -> Vec<Collection> {
    every_collection_in(kind, &crate::files::Pass::new())
}

/// `every_collection`, in a pass (`files::Pass`).
pub fn every_collection_in(kind: Kind, pass: &crate::files::Pass) -> Vec<Collection> {
    let mut found = Vec::new();
    let Ok(accounts) = pass.read_dir(kind.root()) else { return found };
    // Your word on each agenda's access, read once for them all (`agendas::chosen_read_only`).
    let chosen_config = (kind == Kind::Calendars).then(crate::agendas::read_config);
    // An account switched off keeps its folders, out of the pages (`set_account_off`).
    // A folder listed says it is one (its entry's type), never asked again.
    let is_dir = |e: &crate::files::DirEntry| e.file_type().is_ok_and(|t| if t.is_symlink() { pass.is_dir(e.path()) } else { t.present_dir() });
    for account in accounts.filter_map(Result::ok).filter(|e| is_dir(e) && !pass.exists(e.path().join(OFF))) {
        let account_id = account.file_name().to_string_lossy().to_string();
        let Ok(dirs) = pass.read_dir(account.path()) else { continue };
        for dir in dirs.filter_map(Result::ok).filter(|e| is_dir(e)).map(|e| e.path()) {
            let id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let read = |name: &str| pass.read_to_string(dir.join(name)).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let mut state = State::load_in(&state_path(&account_id, kind, &id), pass);
            if kind == Kind::Calendars && account_id == LOCAL && state.components.is_empty() {
                settle_kinds(&dir, &mut state, &state_path(&account_id, kind, &id));
            }
            // What it holds counts too, at each read: a task that came into a
            // calendar said to take events alone (another device's, an older
            // Sioul's, an import) is never hidden (the review of 22 October 2026, F3).
            if kind == Kind::Calendars && !state.components.is_empty() {
                for held in kinds_held(&dir, pass) {
                    if !state.components.iter().any(|c| c.eq_ignore_ascii_case(held)) {
                        state.components.push(held.to_string());
                    }
                }
            }
            // Read only by its server's rights, or by your word on its agenda (`agendas`):
            // every view and every writer then leaves it as it is.
            let chosen = chosen_config.as_ref().is_some_and(|config| crate::agendas::chosen_read_only_in(config, &account_id, &id));
            found.push(Collection {
                kind,
                account: account_id.clone(),
                name: read("displayname").unwrap_or_else(|| id.clone()),
                color: read("color"),
                read_only: state.read_only || chosen,
                components: state.components.clone(),
                id,
                dir,
            });
        }
    }
    found.sort_by(|a, b| (&a.account, a.name.to_lowercase()).cmp(&(&b.account, b.name.to_lowercase())));
    found
}

/// The kinds a calendar's folder holds ("VEVENT", "VTODO"), read again only
/// when its list of files changed (its time and count), else as last read.
fn kinds_held(dir: &Path, pass: &crate::files::Pass) -> Vec<&'static str> {
    static SEEN: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, usize, Vec<&'static str>)>>> = std::sync::Mutex::new(None);
    let items: Vec<PathBuf> = pass.read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ics")).collect();
    let time = pass.metadata(dir).and_then(|m| m.modified()).ok();
    // Looked up under the lock, the items read outside it (I/O audit #12): another
    // calendar's reader never waits for this folder's reading.
    if let Some((t, n, held)) = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(Default::default).get(dir)
        && *t == time
        && *n == items.len()
    {
        return held.clone();
    }
    let (mut events, mut tasks) = (false, false);
    for item in &items {
        let text = pass.read_to_string(item).unwrap_or_default().to_ascii_uppercase();
        events |= text.contains("BEGIN:VEVENT");
        tasks |= text.contains("BEGIN:VTODO");
    }
    let held: Vec<&'static str> = [(events, "VEVENT"), (tasks, "VTODO")].into_iter().filter(|(h, _)| *h).map(|(_, k)| k).collect();
    SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(Default::default).insert(dir.to_path_buf(), (time, items.len(), held.clone()));
    held
}

/// A calendar of this device's own whose kinds were never written (made
/// before 21 October 2026 without them, when "unsaid" meant both): what it
/// holds says them, written once with it (its state, `dav/local/`): events
/// alone, tasks alone, or both when it holds both or nothing. A server's says
/// its own at each sync (`supported-calendar-component-set`; unsaid, both, as
/// RFC 4791 §5.2.3 has it).
fn settle_kinds(dir: &Path, state: &mut State, path: &Path) {
    let (mut events, mut tasks) = (false, false);
    for item in crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ics")) {
        let text = crate::files::read_to_string(&item).unwrap_or_default().to_ascii_uppercase();
        events |= text.contains("BEGIN:VEVENT");
        tasks |= text.contains("BEGIN:VTODO");
    }
    // Said meanwhile (a collection being made): what was said stays.
    let now = State::load(path);
    if !now.components.is_empty() {
        *state = now;
        return;
    }
    state.components = match (events, tasks) {
        (true, false) => vec!["VEVENT".into()],
        (false, true) => vec!["VTODO".into()],
        _ => vec!["VEVENT".into(), "VTODO".into()],
    };
    let _ = state.save(path);
}

/// A collection renamed here; the next sync tells the server.
pub fn rename_collection(collection: &Collection, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("{}: a name is needed", collection.name));
    }
    if collection.read_only {
        return Err(format!("{}: read only", collection.name));
    }
    crate::filelock::replace(&collection.dir.join("displayname"), name.as_bytes()).map_err(|e| e.to_string())?;
    let path = collection.state_path();
    let mut state = State::load(&path);
    if collection.account != LOCAL && !state.pending {
        state.renamed = true;
        state.save(&path)?;
    }
    collection_said(collection.kind);
    Ok(())
}

/// A collection's colour changed here ("#rrggbb"; "" none); the next sync tells the server.
pub fn recolour_collection(collection: &Collection, colour: &str) -> Result<(), String> {
    if collection.read_only {
        return Err(format!("{}: read only", collection.name));
    }
    let colour = colour.trim();
    if !colour.is_empty() && !(colour.len() == 7 && colour.starts_with('#') && colour[1..].chars().all(|c| c.is_ascii_hexdigit())) {
        return Err(format!("{colour}: a colour as #rrggbb"));
    }
    if colour.is_empty() {
        let _ = crate::files::remove_file(collection.dir.join("color"));
    } else {
        crate::filelock::replace(&collection.dir.join("color"), colour.to_ascii_lowercase().as_bytes()).map_err(|e| e.to_string())?;
    }
    let path = collection.state_path();
    let mut state = State::load(&path);
    if collection.account != LOCAL && !state.pending {
        state.recoloured = true;
        state.save(&path)?;
    }
    collection_said(collection.kind);
    Ok(())
}

/// Where a calendar or a task list removed here is copied first, in the
/// state folder (`removed-agendas/`), never shared: one `.ics` file per
/// calendar (`removed_copy`), the last removal's alone (one generation, the
/// owner's rule of 24 November 2026 on copies kept "before").
pub fn removed_copies() -> PathBuf {
    crate::config::state_dir().join("removed-agendas")
}

/// The copy a calendar's removal sets aside: `<id>@<account>.ics` in
/// `removed_copies`, written over by a later removal of the same one. A
/// folder's id never holds `@` (`folder_id`), so two collections never
/// share a copy, whatever their accounts are called.
pub fn removed_copy(collection: &Collection) -> PathBuf {
    removed_copies().join(copy_name(&collection.account, &collection.id))
}

fn copy_name(account: &str, id: &str) -> String {
    format!("{id}@{account}.ics")
}

/// Where an address book removed here with its cards is copied first: one
/// dated `.vcf` file per removal (`removed-address-books/`), never shared.
pub fn removed_books() -> PathBuf {
    crate::config::state_dir().join("removed-address-books")
}

/// Every card of an address book in one vCard file, each as its file holds
/// it: what a removal keeps.
pub fn collection_as_vcf(collection: &Collection) -> String {
    cards_as_vcf(&collection.items())
}

/// These cards in one vCard file, each as its file holds it, its lines ended
/// with CRLF; a file that is no card (or cannot be read) left out: what a
/// removal keeps, and what Export writes.
pub fn cards_as_vcf(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for path in paths {
        let Ok(text) = crate::files::read_to_string(path) else { continue };
        if !text.to_ascii_uppercase().contains("BEGIN:VCARD") {
            continue;
        }
        let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
        out.push_str(text.trim_end());
        out.push_str("\r\n");
    }
    out
}

/// Every item of a collection in one calendar file: its zones once each,
/// then each event and task as its file holds it. What a removal keeps.
pub fn collection_as_ics(collection: &Collection) -> String {
    as_calendar(&collection.name, collection.items().iter().filter_map(|path| crate::files::read_to_string(path).ok()))
}

/// Calendar texts in one calendar file named `name`: every zone once, then
/// every event, task and journal entry as each text holds it.
fn as_calendar(name: &str, texts: impl Iterator<Item = String>) -> String {
    let (zones, parts) = components_of(texts);
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\n");
    out.push_str(&crate::lines::fold(&[format!("X-WR-CALNAME:{}", crate::lines::escape(name))]));
    for (_, block) in &zones {
        out.push_str(&crate::lines::fold(block));
    }
    for part in &parts {
        out.push_str(part);
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// The zones (each once, by its TZID) and the other components of calendar
/// texts, each component folded as its text holds it.
fn components_of(texts: impl Iterator<Item = String>) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let mut zones: Vec<(String, Vec<String>)> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for text in texts {
        let mut block: Vec<String> = Vec::new();
        let mut depth = 0usize;
        let mut zone: Option<String> = None;
        for line in crate::lines::unfold(&text) {
            let (name, value) = (crate::lines::name(&line), crate::lines::value(&line).trim().to_ascii_uppercase());
            if depth == 0 && name == "BEGIN" && matches!(value.as_str(), "VEVENT" | "VTODO" | "VTIMEZONE" | "VJOURNAL") {
                block.clear();
            }
            if name == "BEGIN" && value != "VCALENDAR" {
                depth += 1;
            }
            if depth > 0 {
                block.push(line.clone());
                if depth == 1 && name == "TZID" && zone.is_none() {
                    zone = Some(crate::lines::value(&line).trim().to_string());
                }
            }
            if name == "END" && value != "VCALENDAR" && depth > 0 {
                depth -= 1;
                if depth == 0 {
                    match zone.take() {
                        Some(tzid) if value == "VTIMEZONE" => {
                            if !zones.iter().any(|(id, _)| *id == tzid) {
                                zones.push((tzid, block.clone()));
                            }
                        }
                        _ => parts.push(crate::lines::fold(&block)),
                    }
                }
            }
        }
    }
    (zones, parts)
}

/// Items added to the copy a removal set aside at `copy` (`removed_copy`),
/// on the disk before anything goes: what the server held that this device
/// did not (`dav`), what another device wrote into a local list removed
/// meanwhile (`keep_late_items`). An item the copy holds already as it is
/// is not added twice; another version of it is added beside (both kept:
/// the copy is the way back, never a choice made for you). How many were
/// added.
pub fn add_to_copy(copy: &Path, name: &str, texts: &[String]) -> Result<usize, String> {
    let before = crate::files::read_to_string(copy).unwrap_or_default();
    let (_, held) = components_of(std::iter::once(before.clone()));
    // Already there as it is: never twice. Another version of an item there: kept beside.
    let kept: Vec<String> = texts.iter().filter(|t| !components_of(std::iter::once(t.to_string())).1.iter().all(|part| held.contains(part))).cloned().collect();
    if kept.is_empty() {
        return Ok(0);
    }
    let name = crate::lines::unfold(&before).iter().find(|l| crate::lines::name(l) == "X-WR-CALNAME").map(|l| crate::lines::unescape(crate::lines::value(l).trim())).unwrap_or_else(|| name.to_string());
    let joined = as_calendar(&name, std::iter::once(before).chain(kept.iter().cloned()));
    write_copy(copy, &joined)?;
    Ok(kept.len())
}

/// A copy written, on the disk before the items it keeps leave theirs
/// (`filelock::replace_wiping`: written beside, flushed, renamed, the folder
/// flushed): a power cut never leaves an empty copy and no items.
fn write_copy(copy: &Path, text: &str) -> Result<(), String> {
    if let Some(folder) = copy.parent() {
        crate::files::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    crate::filelock::replace_wiping(copy, text.as_bytes()).map_err(|e| format!("{}: {e}", copy.display()))
}

/// Items that reached a list of this device's own after it was removed: a
/// device that was away wrote or changed them, and the sharing carried them
/// into its folder, which no page shows (`collections`). Each is added to
/// that list's copy on this device (`removed_copy`, listed in Agenda ⚙ ▸
/// Copies of removed agendas), then its folder is taken out; every device
/// does the same when the items reach it, so none is lost anywhere. Run at
/// the end of each exchange of the sharing, `calendars` being
/// `data/calendars/local/`, `states` `state/dav/local/`, `copies`
/// `state/removed-agendas/`. How many items were kept.
pub fn keep_late_items(calendars: &Path, states: &Path, copies: &Path) -> usize {
    let Ok(entries) = crate::files::read_dir(states.join(Kind::Calendars.folder())) else { return 0 };
    let mut kept = 0;
    for path in entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")) {
        let Some(id) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
        let dir = calendars.join(&id);
        if !one_folder(&id) || !dir.present_dir() || !State::load(&path).removed {
            continue;
        }
        let items: Vec<PathBuf> = crate::files::read_dir(&dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == Kind::Calendars.extension())).collect();
        let texts: Vec<String> = items.iter().filter_map(|p| crate::files::read_to_string(p).ok()).collect();
        if texts.len() != items.len() {
            // One not readable now: nothing taken out, tried again at the next exchange.
            continue;
        }
        let name = crate::files::read_to_string(dir.join("displayname")).ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
        if !texts.is_empty() {
            match add_to_copy(&copies.join(copy_name(LOCAL, &id)), &name, &texts) {
                Ok(added) => kept += added,
                Err(e) => {
                    eprintln!("sioul: a removed list's late items: {e}");
                    continue;
                }
            }
        }
        let _ = crate::files::remove_dir_all(&dir);
    }
    kept
}

/// A collection removed with everything it holds: a copy first (a
/// calendar's: `removed_copy`; an address book's: dated, `removed_books`),
/// whose path is returned, then hidden here, and deleted on its server by
/// the next sync, whatever it holds there; one never sent, at once. One of
/// this device's own calendars or lists (`LOCAL`) goes at once too, but
/// leaves its state behind, marked removed: the sharing carries it to your
/// other devices, where it hides the list and keeps its name taken, so that
/// a device that was away, changing one of its items late, never brings it
/// back (`collections` leaves it out; `create_as` gives a new one another
/// name). Never one you only read, nor one its server does not say is
/// yours (`State::owned`): someone else's is left (`stop_showing`), never
/// removed.
pub fn remove_collection(collection: &Collection) -> Result<PathBuf, String> {
    if collection.read_only {
        return Err(format!("{}: read only", collection.name));
    }
    let known = State::load(&collection.state_path());
    if collection.account != LOCAL && !known.pending && known.owned != Some(true) {
        return Err(format!("{}: its server does not say it is yours", collection.name));
    }
    let copy = set_aside(collection)?;
    let path = collection.state_path();
    let mut state = State::load(&path);
    if collection.account == LOCAL && collection.kind == Kind::Calendars {
        state.removed = true;
        state.items.clear();
        state.save(&path)?;
        let _ = crate::files::remove_dir_all(&collection.dir);
        collection_said(collection.kind);
        return Ok(copy);
    }
    if collection.account == LOCAL || state.pending {
        let _ = crate::files::remove_dir_all(&collection.dir);
        let _ = crate::files::remove_file(&path);
        collection_said(collection.kind);
        return Ok(copy);
    }
    state.removed = true;
    state.kept.clear();
    state.save(&path)?;
    collection_said(collection.kind);
    Ok(copy)
}

/// A copy of everything a collection holds, set aside before it goes: a
/// calendar's events and tasks in one calendar file (`removed_copy`), an
/// address book's cards in one dated vCard file (`removed_books`).
fn set_aside(collection: &Collection) -> Result<PathBuf, String> {
    let (copy, copied) = match collection.kind {
        Kind::Calendars => (removed_copy(collection), collection_as_ics(collection)),
        Kind::Contacts => {
            let stamp = crate::zone::now().strftime("%Y-%m-%d-%H%M%S").to_string();
            (removed_books().join(format!("{}-{}-{stamp}.vcf", collection.account, collection.id)), collection_as_vcf(collection))
        }
    };
    write_copy(&copy, &copied)?;
    Ok(copy)
}

/// A calendar or a list of an account no longer set up (`config`): no
/// server Sioul knows to tell, so it goes from this device alone, at once,
/// a copy set aside first (`removed_copy`; a test's leftover in a real
/// profile, 25 October 2026). Never one of an account still set up, nor of
/// this device's own, nor a calendar read by its address.
pub fn forget_collection(collection: &Collection, config: &crate::config::Config) -> Result<PathBuf, String> {
    if is_orphan(collection, config) {
        let copy = set_aside(collection)?;
        let _ = crate::files::remove_dir_all(&collection.dir);
        let _ = crate::files::remove_file(collection.state_path());
        collection_said(collection.kind);
        Ok(copy)
    } else {
        Err(format!("{}: its account is set up", collection.name))
    }
}

/// Whether a collection's account is no longer set up here (`forget_collection`).
pub fn is_orphan(collection: &Collection, config: &crate::config::Config) -> bool {
    collection.account != LOCAL && collection.account != SUBSCRIBED && !config.every_account().any(|a| a.id == collection.account)
}

/// A calendar shared with you no longer shown: hidden here, and the next
/// sync leaves the share where the server lets a sharee leave it (Nextcloud,
/// Google); its owner's calendar is never deleted.
pub fn stop_showing(collection: &Collection) -> Result<(), String> {
    let path = collection.state_path();
    let mut state = State::load(&path);
    // Only what its server says is someone else's: yours, or whose it is not
    // known, is hidden on this device instead (the window's "Keep hidden").
    if collection.account == LOCAL || state.url.is_empty() || state.owned != Some(false) {
        return Err(format!("{}: its server does not say it is someone else's", collection.name));
    }
    state.removed = true;
    state.leave = true;
    state.save(&path)?;
    collection_said(collection.kind);
    Ok(())
}

/// The items a collection holds here: events, tasks or contacts.
pub fn holds_items(collection: &Collection) -> bool {
    crate::files::read_dir(&collection.dir).into_iter().flatten().filter_map(Result::ok).any(|e| {
        let name = e.file_name().to_string_lossy().to_lowercase();
        name.ends_with(".ics") || name.ends_with(".vcf")
    })
}

/// The calendar or address book whose sync state is kept at `path`, when one is.
pub fn collection_of_state(path: &Path) -> Option<Collection> {
    [Kind::Calendars, Kind::Contacts].into_iter().flat_map(every_collection).find(|c| c.state_path() == path)
}

/// An empty collection deleted: at once when it was never sent, else hidden
/// until the next sync deletes it on the server. One holding anything stays.
pub fn delete_collection(collection: &Collection) -> Result<(), String> {
    if holds_items(collection) {
        return Err(format!("{}: not empty", collection.name));
    }
    if collection.read_only {
        return Err(format!("{}: read only", collection.name));
    }
    let path = collection.state_path();
    let mut state = State::load(&path);
    if collection.account == LOCAL || state.pending {
        let _ = crate::files::remove_dir_all(&collection.dir);
        let _ = crate::files::remove_file(&path);
        return Ok(());
    }
    state.deleted = true;
    state.kept.clear();
    state.save(&path)?;
    collection_said(collection.kind);
    Ok(())
}

/// A collection whose folder went with its removal (one kept on this device
/// alone, or made here and never sent: the Undo of a merge) made again,
/// empty, with its name: on its server at the next sync for an account's.
pub fn restore_collection(kind: Kind, account: &str, id: &str, name: &str) -> Result<(), String> {
    if account != LOCAL {
        State { pending: true, owned: Some(true), ..State::default() }.save(&state_path(account, kind, id))?;
    }
    prepare(kind, account, id, name, None).map_err(|e| e.to_string())?;
    collection_said(kind);
    Ok(())
}

/// A collection removed with its items here, not deleted on its server yet,
/// shown again (the Undo of "Delete them with it"). Gone already, an error.
pub fn unremove_collection(kind: Kind, account: &str, id: &str) -> Result<(), String> {
    let path = state_path(account, kind, id);
    if !kind.root().join(account).join(id).present_dir() {
        return Err(format!("{account}/{id}: gone"));
    }
    let mut state = State::load(&path);
    if state.removed && !state.leave {
        state.removed = false;
        state.save(&path)?;
        collection_said(kind);
    }
    Ok(())
}

/// A collection deleted on this device but not on its server yet shown
/// again (the Undo of a merge): its deletion forgotten. Gone already, an error.
pub fn undelete_collection(kind: Kind, account: &str, id: &str) -> Result<(), String> {
    let path = state_path(account, kind, id);
    if !kind.root().join(account).join(id).present_dir() {
        return Err(format!("{account}/{id}: gone"));
    }
    let mut state = State::load(&path);
    if state.deleted {
        state.deleted = false;
        state.save(&path)?;
        collection_said(kind);
    }
    Ok(())
}

/// Whether a name (an account's, a collection's) is one folder of its own:
/// not ".", "..", nor a path ("../x", "C:"), which would put files elsewhere.
fn one_folder(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\\', '\0']) && !(cfg!(windows) && name.contains(':'))
}

/// A collection's folder, made if needed, with its name and colour written for other tools.
pub fn prepare(kind: Kind, account: &str, id: &str, name: &str, color: Option<&str>) -> std::io::Result<PathBuf> {
    if !one_folder(account) || !one_folder(id) {
        return Err(std::io::Error::other(format!("{account}/{id}: not a folder's name")));
    }
    let dir = kind.root().join(account).join(id);
    crate::files::create_dir_all(&dir)?;
    // Written beside, then renamed: the sharing (local lists) never reads them
    // empty. Only when they differ: each sync prepares every collection, and a
    // name written again would change its folder's time, which says a calendar
    // changed (`calendars_stamp`: the plan as last made would read as older
    // after every sync; review of 85da7f0, later 5).
    let same = |file: &str, value: &str| crate::files::read(dir.join(file)).is_ok_and(|bytes| bytes == value.as_bytes());
    if !same("displayname", name) {
        crate::filelock::replace(&dir.join("displayname"), name.as_bytes())?;
    }
    match color {
        Some(color) if !same("color", color) => crate::filelock::replace(&dir.join("color"), color.as_bytes())?,
        Some(_) => {}
        None if dir.join("color").present() => {
            let _ = crate::files::remove_file(dir.join("color"));
        }
        None => {}
    }
    Ok(dir)
}

/// The account of collections kept on this computer only.
pub const LOCAL: &str = "local";

/// Where a new collection is asked for that never leaves this device (31
/// December 2026; accepted 24 November: a practice's appointments on no host
/// at all): one of `LOCAL`'s, its folder's name beginning with `STAYS_HERE`.
/// Never an account's id (`one_folder`), nor written anywhere.
pub const ALONE: &str = "local:alone";

/// How the folder, and the state, of a collection that never leaves this
/// device begin: the sharing between your devices neither sends nor writes
/// one (sioul-sync `share`). No name typed gives it (`config::slug` keeps
/// letters, digits and "-").
pub const STAYS_HERE: &str = "__here__";

/// Whether a folder of `LOCAL`'s, or a state's file, by its name, never leaves this device.
pub fn stays_here(name: &str) -> bool {
    name.starts_with(STAYS_HERE)
}

/// The account of the calendars subscribed by their web address
/// (`subscribed`): each device fetches its own copy, which the sharing never
/// carries (it carries `local` alone), read only for every door but
/// `replace_subscribed`.
pub const SUBSCRIBED: &str = "subscribed";

/// The mark a subscribed calendar's next copy carries once written whole (`replace_subscribed`).
const WHOLE: &str = ".sioul-whole";

/// Where a subscribed calendar's next copy is written, and its last one set
/// aside while the next takes its place: beside the calendars, in the data
/// folder (one disk, so that a rename moves a folder whole), never read as a calendar.
fn subscribed_aside(which: &str, id: &str) -> PathBuf {
    crate::config::data_dir().join("subscribed").join(which).join(id)
}

/// The guard of `replace_subscribed`: a subscribed calendar's id, one
/// folder of its own, and nothing else. Every other calendar is written
/// event by event through the one rule (`write_item`), and a subscribed
/// one by this door alone: its sync state keeps it read only for the others.
fn subscribed_only(id: &str) -> Result<(), String> {
    if one_folder(id) && !id.starts_with('.') { Ok(()) } else { Err(format!("{id}: not a subscribed calendar")) }
}

/// The one door of a subscribed calendar (18 November 2026): its whole copy
/// replaced at once by `items` (a file name and its text each), never half.
/// The next copy is written whole beside it and marked so, then the last one
/// set aside, the next one put in its place, and the last one taken out; a
/// step cut short (a crash, Android stopping Sioul) is settled by
/// `finish_subscribed`: a next copy written whole goes in, one not whole is
/// dropped, and the last copy comes back if nothing took its place. `name`
/// and `colour` are written with it, for the other tools of a vdir.
pub fn replace_subscribed(id: &str, name: &str, colour: Option<&str>, items: &[(String, String)]) -> Result<(), String> {
    subscribed_only(id)?;
    if let Some(bad) = items.iter().find(|(file, _)| !one_folder(file) || !file.ends_with(".ics")) {
        return Err(format!("{}: not a calendar's file", bad.0));
    }
    crate::filelock::with_lock(&subscribed_aside("lock", id), || replace_whole(id, name, colour, items))
}

/// `replace_subscribed`, its lock held.
fn replace_whole(id: &str, name: &str, colour: Option<&str>, items: &[(String, String)]) -> Result<(), String> {
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    finish_subscribed_now(id);
    let live = Kind::Calendars.root().join(SUBSCRIBED).join(id);
    let (next, old) = (subscribed_aside("next", id), subscribed_aside("old", id));
    if next.present() {
        crate::files::remove_dir_all(&next).map_err(|e| fail(&next, e))?;
    }
    crate::files::create_dir_all(&next).map_err(|e| fail(&next, e))?;
    crate::files::create_dir_all(live.parent().unwrap_or(&live)).map_err(|e| fail(&live, e))?;
    // Each file on the disk before the mark that says the copy is whole, and
    // the mark before the renames: a power cut never leaves a copy of empty
    // files in place, with no old one to come back to (F12).
    for (file, text) in items {
        written_through(&next.join(file), text.as_bytes()).map_err(|e| fail(&next.join(file), e))?;
    }
    written_through(&next.join("displayname"), name.trim().as_bytes()).map_err(|e| fail(&next, e))?;
    if let Some(colour) = colour.filter(|c| c.len() == 7 && c.starts_with('#')) {
        written_through(&next.join("color"), colour.as_bytes()).map_err(|e| fail(&next, e))?;
    }
    folder_through(&next);
    written_through(&next.join(WHOLE), b"This copy was written whole.\n").map_err(|e| fail(&next, e))?;
    folder_through(&next);
    if crashed(5) {
        return Ok(());
    }
    if live.present() {
        crate::files::create_dir_all(old.parent().unwrap_or(&old)).map_err(|e| fail(&old, e))?;
        crate::files::rename(&live, &old).map_err(|e| fail(&live, e))?;
        folder_through(old.parent().unwrap_or(&old));
    }
    if crashed(6) {
        return Ok(());
    }
    crate::files::rename(&next, &live).map_err(|e| fail(&next, e))?;
    // The renames on the disk before the last copy is taken out.
    folder_through(live.parent().unwrap_or(&live));
    folder_through(next.parent().unwrap_or(&next));
    if crashed(7) {
        return Ok(());
    }
    finish_subscribed_now(id);
    counted(&live.join("whole.ics"));
    collection_said(Kind::Calendars);
    Ok(())
}

/// A file written and flushed to the disk (`File::sync_all`).
fn written_through(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = crate::files::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// A folder's entries flushed to the disk, where the system lets a folder be
/// opened so (not Windows, whose renames go through its journal).
fn folder_through(dir: &Path) {
    if let Ok(folder) = crate::files::File::open(dir) {
        let _ = folder.sync_all();
    }
}

/// A subscribed calendar's replacement cut short, settled (`replace_subscribed`):
/// called before each replacement and each read of what it holds.
pub fn finish_subscribed(id: &str) {
    if subscribed_only(id).is_ok() {
        // Refused, the copies stay as they are, and the next replacement or
        // read, which takes the same lock first, settles them.
        let settled: Result<(), crate::filelock::LockRefused> = crate::filelock::with_lock(&subscribed_aside("lock", id), || {
            finish_subscribed_now(id);
            Ok(())
        });
        if let Err(refused) = settled {
            eprintln!("sioul: subscribed calendar: {refused}");
        }
    }
}

/// `finish_subscribed`, its lock held: a next copy written whole put in
/// place (the last one set aside first), one not whole dropped; the last
/// copy taken out once another is in place, else put back.
fn finish_subscribed_now(id: &str) {
    let live = Kind::Calendars.root().join(SUBSCRIBED).join(id);
    let (next, old) = (subscribed_aside("next", id), subscribed_aside("old", id));
    if next.join(WHOLE).present() {
        if live.present() && !old.present() {
            let _ = crate::files::create_dir_all(old.parent().unwrap_or(&old));
            let _ = crate::files::rename(&live, &old);
        }
        if !live.present() {
            let _ = crate::files::rename(&next, &live);
        }
    }
    if next.present() && !next.join(WHOLE).present() {
        let _ = crate::files::remove_dir_all(&next);
    }
    if old.present() {
        if live.present() {
            let _ = crate::files::remove_dir_all(&old);
        } else {
            let _ = crate::files::rename(&old, &live);
        }
    }
    if live.join(WHOLE).present() {
        let _ = crate::files::remove_file(live.join(WHOLE));
    }
}

/// A subscribed calendar's folder made ready here, under its door's lock:
/// its sync state read only, for events (no other door writes it, no sync
/// sends it), its name and colour as said. Whether anything was made or changed.
pub fn prepare_subscribed(id: &str, name: &str, colour: Option<&str>) -> Result<bool, String> {
    subscribed_only(id)?;
    crate::filelock::with_lock(&subscribed_aside("lock", id), || {
        finish_subscribed_now(id);
        let path = state_path(SUBSCRIBED, Kind::Calendars, id);
        let state = State::load(&path);
        let mut changed = false;
        if !state.read_only || state.components != ["VEVENT"] {
            State { read_only: true, components: vec!["VEVENT".into()], owned: Some(false), ..state }.save(&path)?;
            changed = true;
        }
        let dir = Kind::Calendars.root().join(SUBSCRIBED).join(id);
        let same = |file: &str, value: Option<&str>| crate::files::read_to_string(dir.join(file)).ok().as_deref() == value;
        let colour = colour.filter(|c| c.len() == 7 && c.starts_with('#'));
        changed |= !dir.present_dir() || !same("displayname", Some(name.trim())) || (colour.is_some() && !same("color", colour));
        prepare(Kind::Calendars, SUBSCRIBED, id, name.trim(), colour).map_err(|e| e.to_string())?;
        if changed {
            collection_said(Kind::Calendars);
        }
        Ok(changed)
    })
}

/// A subscribed calendar taken out of this device (`subscribed::stop`, or
/// stopped on another device): its copy and its sync state. No event of it
/// lives anywhere else.
pub fn remove_subscribed(id: &str) -> Result<(), String> {
    subscribed_only(id)?;
    crate::filelock::with_lock(&subscribed_aside("lock", id), || {
        finish_subscribed_now(id);
        let live = Kind::Calendars.root().join(SUBSCRIBED).join(id);
        if live.present() {
            crate::files::remove_dir_all(&live).map_err(|e| format!("{}: {e}", live.display()))?;
        }
        let _ = crate::files::remove_file(state_path(SUBSCRIBED, Kind::Calendars, id));
        collection_said(Kind::Calendars);
        Ok(())
    })
}

/// A new collection made here: its folder, its name and colour, and a state
/// that asks the next sync to create it on the server (MKCALENDAR or an
/// extended MKCOL). `components` says what a calendar holds ("VTODO" for a
/// task list). Returns it; an id already taken gets a number.
///
/// On `ALONE`, one of `LOCAL`'s that never leaves this device.
pub fn create(kind: Kind, account: &str, name: &str, color: Option<&str>, components: &[&str]) -> Result<Collection, String> {
    if account == ALONE {
        return create_as(kind, LOCAL, &format!("{STAYS_HERE}{}", crate::config::slug(name)), name, color, components);
    }
    create_as(kind, account, &crate::config::slug(name), name, color, components)
}

/// For a test: `create`, after taking away what an earlier run of the same
/// test left under this name in the stand-in folders (its folder and its
/// `-N` copies, with their states), so that a second run on the same
/// folders finds what the first found: an earlier run's book, its cards
/// carrying the same marks, would else be read beside the new one. Names
/// are each test's own: never one another test running beside it makes.
#[cfg(test)]
pub(crate) fn create_fresh(kind: Kind, account: &str, name: &str, color: Option<&str>, components: &[&str]) -> Result<Collection, String> {
    crate::config::stand_ins_only();
    let base = folder_id(&crate::config::slug(name));
    for id in std::iter::once(base.clone()).chain((2..100).map(|n| format!("{base}-{n}"))) {
        let _ = crate::files::remove_dir_all(kind.root().join(account).join(&id));
        let _ = crate::files::remove_file(state_path(account, kind, &id));
    }
    create(kind, account, name, color, components)
}

/// `create` in the folder `id`, a number added when it is taken here.
pub fn create_as(kind: Kind, account: &str, id: &str, name: &str, color: Option<&str>, components: &[&str]) -> Result<Collection, String> {
    // The account comes from the window or an agent (the MCP): never a path.
    if !one_folder(account) {
        return Err(format!("{account}: not an account"));
    }
    let base = if id.trim().is_empty() { "list".to_string() } else { folder_id(id) };
    let taken = |id: &str| kind.root().join(account).join(id).present() || state_path(account, kind, id).present();
    let id = std::iter::once(base.clone()).chain((2..100).map(|n| format!("{base}-{n}"))).find(|id| !taken(id)).ok_or_else(|| format!("{name}: no free name"))?;
    // "local": kept here only, no server to create it on. Its state first,
    // what it takes with it: a folder never shows without them, which a
    // look meanwhile would settle as both (`settle_kinds`; 22 October 2026).
    let state = State { pending: account != LOCAL, components: components.iter().map(|c| c.to_string()).collect(), ..State::default() };
    state.save(&state_path(account, kind, &id))?;
    // A folder that could not be made takes its state with it, and its folder if left empty:
    // nothing left for the next sync to make on the server, its id free again (review 100 R100-4).
    let dir = match prepare(kind, account, &id, name, color) {
        Ok(dir) => dir,
        Err(e) => {
            let _ = crate::files::remove_file(state_path(account, kind, &id));
            let _ = crate::files::remove_dir(kind.root().join(account).join(&id));
            return Err(e.to_string());
        }
    };
    collection_said(kind);
    Ok(Collection { kind, account: account.to_string(), id, dir, name: name.to_string(), color: color.map(str::to_string), read_only: false, components: state.components })
}

/// "personal", "contacts", "Calendrier%20perso" → a folder name that holds on
/// every system: letters, digits, `-` and `_`, the rest as `_`.
pub fn folder_id(href: &str) -> String {
    let last = href.trim_end_matches('/').rsplit('/').next().unwrap_or("collection");
    let id: String = last.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if id.is_empty() { "collection".into() } else { id }
}

/// What sync knows of a collection: where it is, how far it got, and each item.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// The collection's address on the server.
    #[serde(default)]
    pub url: String,
    /// RFC 6578: what the server gave at the last sync, to ask what changed since.
    #[serde(default)]
    pub sync_token: Option<String>,
    /// The collection's own tag (getctag): unchanged, nothing changed.
    #[serde(default)]
    pub ctag: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    /// For calendars: what the server lets it hold ("VEVENT", "VTODO"); empty when it does not say.
    #[serde(default)]
    pub components: Vec<String>,
    /// For calendars: its server says it takes none of your time as a whole
    /// (RFC 6638 §9.1, `schedule-calendar-transp` transparent): its events
    /// hold no time and make no conflict (`agendas`, `overlaps::takes_time`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transparent: bool,
    /// For calendars: its server keeps that mark (it answered
    /// `schedule-calendar-transp`, opaque or transparent), so that the
    /// agenda's "Counts as busy time" is read and written there
    /// (`agendas::busy_time`). Absent in a state written before 26 November
    /// 2026 or by an older Sioul: not known until the next listing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transp_known: bool,
    /// Made here: the next sync creates it on the server, then sends its items.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending: bool,
    /// Renamed here: the next sync gives the server its new name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub renamed: bool,
    /// Deleted here, empty: hidden, and the next sync deletes it on the
    /// server, unless something was put in it there meanwhile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Its colour changed here: the next sync gives it to the server
    /// (`calendar-color`; Google's calendar list).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recoloured: bool,
    /// Removed here with what it holds, after a dated copy (`remove_collection`):
    /// hidden, and the next sync deletes it on the server (DELETE; Google's
    /// calendars.delete), whatever it holds there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
    /// Shared with you, and no longer shown (`stop_showing`): the next sync
    /// leaves the share (a sharee's DELETE on Nextcloud; Google's
    /// calendarList.delete), the calendar staying its owner's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leave: bool,
    /// Whose it is, as its server says (never its role in Sioul: a child's
    /// agenda may be yours): yours (true), someone else's (false), or unknown
    /// (none) when the server does not say. Read at each listing: CalDAV's
    /// `DAV:owner` (RFC 3744 §5.1) or Nextcloud's `oc:owner-principal`
    /// compared with your `current-user-principal` (RFC 5397); Google's
    /// calendar list's `accessRole` "owner"; made here, yours. Removing
    /// needs it yours, leaving someone else's (`remove_collection`,
    /// `stop_showing`), and the sync asks it again before a DELETE.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<bool>,
    /// An address book made here whose server did not make it (an extended
    /// MKCOL refused, or 405 with no address book there after it, review F6):
    /// kept on this device, never asked again, said on its line; nothing is
    /// moved into it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refused: bool,
    /// Why a book removed or merged here is shown again rather than deleted
    /// on its server (review F1, F5): "held", its server holds contacts this
    /// device never had (added there since); "" none. Said on its line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kept: String,
    /// Who else may write it, as its server last listed it (Nextcloud's
    /// `oc:invite`, those it is shared with to write; a calendar's or a task
    /// list's too since 30 December 2026): their names, `"group:<name>"` for
    /// a group. An address book's groups decide who may reach the person only
    /// once the person says so for these writers (`addressbooks::groups_count`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writers: Vec<String>,
    /// Whether its server said with whom it is shared (Nextcloud's
    /// `oc:invite`); when it says neither that nor that the book is someone
    /// else's, its line says so (it is taken as the person's alone).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub writers_known: bool,
    /// Everyone its server says it is shared with, readers included
    /// (Nextcloud's `oc:invite`, a calendar's or a task list's too since
    /// shared ties A3): what decides in which end a tie is written
    /// (`Collection::audience`). This device's own state; an older Sioul
    /// drops it and reads it again at the next sync.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_with: Vec<String>,
    /// For calendars: anyone with its link reads it, as its server last
    /// listed it (Nextcloud's `cs:publish-url`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub published: bool,
    /// Its owner's name as its server shows it (Nextcloud's
    /// `nc:owner-displayname`, read at each listing), for a calendar someone
    /// else shares with you (`Collection::shared_by`); "" when it gives none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner_name: String,
    /// For calendars: its server gives you its busy times alone (CalDAV's
    /// `read-free-busy` without `read`; Google's `freeBusyReader`):
    /// `agendas::Access::Availability`, whatever its events hold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub busy_only: bool,
    /// The form its tasks and events were rewritten in, once
    /// (`interop::FORMAT`, `interop::migrate_folder`); 0 before.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub interop: u32,
    /// When the last pull that went through whole began (Unix seconds): what
    /// follows an appointment set for an instant this device never saw waits
    /// for one begun after (`moves`). This device's own, as the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulled: Option<i64>,
    #[serde(default, rename = "item")]
    pub items: Vec<ItemState>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One item, as last agreed with the server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemState {
    /// Its address on the server, as the server writes it.
    pub href: String,
    /// Its file name in the collection's folder.
    pub file: String,
    pub etag: String,
    /// A hash of the file as last synced: a different one means it was changed here.
    pub hash: String,
    /// The file's size and modification time (nanoseconds since 1970) when
    /// last found as synced: both the same, it is unchanged, and not read.
    /// A time of 0 is unknown: the file is read and its hash compared.
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: i64,
    /// What was sent, when its server took it without saying its ETag (it
    /// changed what it stored: a meeting's scheduling, RFC 6638): a hash of
    /// the text sent without its scheduling parameters, so that the pull
    /// tells the server's copy of that write from a change made there
    /// meanwhile (third review of the organizer's door, R3). Empty otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sent: String,
    /// Its server's copy (`etag`, `hash`) was set aside among the earlier
    /// versions while the item was moved to another calendar here (`dav::store`,
    /// R4-F): this device never held it. Its file back at this place (the move
    /// taken back) is a change made on both sides, never one sent over the
    /// server's (review of f85f504, L3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moved_over: bool,
    /// This account's sync made it on its server (its first PUT, or a
    /// Google list's POST, went from this device): the person's own, never
    /// another account's (review 29 R29-3). False for what was pulled, and
    /// for every item synced before this mark existed: not known. Kept
    /// through later syncs of the item; an older Sioul drops it, and the
    /// item counts as not known from then on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
}

/// Whether this account's sync record says the item at `path` was made by
/// the person's own devices: true when its collection's state marks it made
/// here (`ItemState::made`), or holds no line for it yet (written here, not
/// sent); false when it was pulled, or synced before the mark existed, or
/// the collection is not synced at all.
pub fn made_here(state: &State, path: &Path) -> bool {
    let Some(file) = path.file_name().and_then(|f| f.to_str()) else { return false };
    if state.url.trim().is_empty() {
        return false;
    }
    state.items.iter().find(|i| i.file == file).is_none_or(|i| i.made)
}

impl State {
    /// Whether the list or calendar this state is for (its id, as
    /// `Collection::id`) is seen by the person alone: theirs, shared with
    /// nobody (`Collection::audience` 1).
    pub fn alone(&self, id: &str) -> bool {
        let theirs = self.owned == Some(false) || (self.owned.is_none() && owner_named(id).is_some());
        !theirs && self.shared_with.is_empty()
    }

    /// Every item marked made by the person's own devices (`ItemState::made`)
    /// while the list is theirs alone (`alone`): nobody else writes in it, so
    /// what it holds is theirs, from any of their devices, those synced
    /// before the mark existed included (review 30 R30-5). Once shared, the
    /// marks stay as they are and new pulls are not marked.
    pub fn mark_alone(&mut self, id: &str) {
        if self.alone(id) {
            for item in &mut self.items {
                item.made = true;
            }
        }
    }

    pub fn load(path: &Path) -> State {
        State::load_in(path, &crate::files::Pass::new())
    }

    /// `load`, in a pass (`files::Pass`).
    pub fn load_in(path: &Path, pass: &crate::files::Pass) -> State {
        pass.read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// Written next to its place, then moved: an interruption never leaves half a state.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        // A name of its own beside it: two writers at once never share one (22 October 2026).
        crate::filelock::replace(path, text.as_bytes()).map_err(fail)
    }
}

/// The hash (`content_hash`) of a calendar item's file as its server last
/// agreed on it (`ItemState::hash`), from its calendar's sync state; none for
/// a file its sync never had (made here and not sent yet, or in a calendar
/// no server holds). The file's own hash being another, its change here has
/// not reached its server (second review of the organizer's door, N7).
pub fn agreed_hash(path: &Path) -> Option<String> {
    let (dir, file) = (path.parent()?, path.file_name()?.to_str()?);
    let collection = collections(Kind::Calendars).into_iter().find(|c| c.dir == dir)?;
    State::load(&collection.state_path()).items.into_iter().find(|i| i.file == file).map(|i| i.hash).filter(|h| !h.is_empty())
}

/// Whether a calendar item's file is its server's own copy: the sync's last
/// word on it is this file (`agreed_hash`), with the ETag its server gave,
/// and no send of it waits for its copy to be fetched again
/// (`ItemState::sent`: a server that schedules answers a PUT without an
/// ETag, having changed what it stored). Only such a copy holds the server's
/// word on a meeting's guests (`SCHEDULE-STATUS`).
pub fn server_copy(path: &Path) -> bool {
    let (Some(dir), Some(file)) = (path.parent(), path.file_name().and_then(|f| f.to_str())) else { return false };
    let Some(collection) = collections(Kind::Calendars).into_iter().find(|c| c.dir == dir) else { return false };
    let Ok(text) = crate::files::read(path) else { return false };
    State::load(&collection.state_path()).items.into_iter().find(|i| i.file == file).is_some_and(|i| !i.etag.is_empty() && i.sent.is_empty() && i.hash == content_hash(&text))
}

/// A short hash of a file's content, to tell whether it changed since sync.
pub fn content_hash(bytes: &[u8]) -> String {
    // FNV-1a, 64 bits: stable across versions of Rust, unlike `DefaultHasher`.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Writes an item next to its place, then moves it in. An event's file goes
/// through the one rule of every event's writer first (`agenda::guard`, on
/// the file as it is now): never into a calendar you only read, never a
/// meeting with others changed but for Sioul's own lines; anything else (a
/// task, a contact) as it comes.
pub fn write_item(path: &Path, text: &str) -> Result<(), String> {
    guarded(path, crate::agenda::Change::Write(text))?;
    keep_base(path);
    store_item(path, text)
}

/// Where the versions of items last synced are kept, by their hash (`keep_base`).
fn bases_dir() -> PathBuf {
    crate::config::state_dir().join("dav").join("bases")
}

/// Days a base stays: past them, a change here not yet synced merges as before.
const BASE_DAYS: u64 = 60;

/// An item of an account's calendar about to be written here: the file as
/// it is kept by its hash (`content_hash`), on this device only, when it is
/// the version its server last agreed on (its hash is its sync state's,
/// `ItemState::hash`): the first write since a sync, one base per item
/// changed (review 26 R26-5: before, every write kept a copy and listed the
/// folder). A later sync that finds the item changed on both sides merges
/// from it (`synced_base`, `checklist::merge_calendar_from`; 16 December
/// 2026: without a base, a box unticked here came back ticked). Since 23
/// December 2026 every item keeps it, not only one holding a checklist: two
/// people's changes to different lines merge by lines (`linemerge`). Old
/// bases go once per sync (`sweep_bases`). Nothing kept never stops the write.
fn keep_base(path: &Path) {
    let Ok(rest) = path.strip_prefix(Kind::Calendars.root()) else { return };
    let parts: Vec<&std::ffi::OsStr> = rest.components().map(|c| c.as_os_str()).collect();
    let [account, id, file] = parts.as_slice() else { return };
    if *account == LOCAL {
        return;
    }
    let (Some(account), Some(id), Some(file)) = (account.to_str(), id.to_str(), file.to_str()) else { return };
    let Ok(bytes) = crate::files::read(path) else { return };
    let hash = content_hash(&bytes);
    let target = bases_dir().join(&hash);
    if target.present_file() {
        return;
    }
    // Its own entry alone, found in the state's text: never the whole collection parsed at each write (review 27 R27-10).
    let agreed = crate::files::read_to_string(state_path(account, Kind::Calendars, id)).is_ok_and(|text| agreed_in(&text, file, &hash));
    if agreed {
        keep_text_base(&bytes);
    }
}

/// Whether a collection's state (`text`, as `State::save` writes it) holds
/// an item `file` synced as `hash`: its `[[item]]` entry alone looked at
/// (`State::items` is written under that name), by its lines `file = …` and
/// `hash = …`, nothing parsed. Until 23 December 2026 it looked for
/// `[[items]]`, which no state holds: no base was ever kept (CI 51373292242).
fn agreed_in(text: &str, file: &str, hash: &str) -> bool {
    let quoted = |value: &str| toml::Value::String(value.to_string()).to_string();
    let (file_line, hash_line) = (format!("file = {}", quoted(file)), format!("hash = {}", quoted(hash)));
    text.split("[[item]]").skip(1).any(|entry| {
        let entry = entry.split("\n[").next().unwrap_or(entry);
        let mut lines = entry.lines().map(str::trim);
        let (mut has_file, mut has_hash) = (false, false);
        for line in &mut lines {
            has_file |= line == file_line;
            has_hash |= line == hash_line;
        }
        has_file && has_hash
    })
}

/// `bytes` kept as a base under their hash (`synced_base` finds it): what
/// `keep_base` keeps of a file, and what a sync keeps of a merge it wrote,
/// whose server's version is then the base of the next merge (review 26 R26-6).
pub fn keep_text_base(bytes: &[u8]) {
    let dir = bases_dir();
    let target = dir.join(content_hash(bytes));
    if target.present_file() || crate::files::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = crate::files::write(&target, bytes);
}

/// The bases older than 60 days taken out: once per sync of an account, on
/// the sync's own thread (`sioul_sync::dav::sync`), never at a write.
pub fn sweep_bases() {
    let old = std::time::Duration::from_secs(BASE_DAYS * 86_400);
    for entry in crate::files::read_dir(bases_dir()).into_iter().flatten().filter_map(Result::ok) {
        if entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age > old) {
            let _ = crate::files::remove_file(entry.path());
        }
    }
}

/// The version of an item whose hash is `hash` (`ItemState::hash`, as last
/// synced), when it was kept before a change here (`keep_base`).
pub fn synced_base(hash: &str) -> Option<String> {
    if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let bytes = crate::files::read(bases_dir().join(hash)).ok()?;
    (content_hash(&bytes) == hash).then(|| String::from_utf8(bytes).ok()).flatten()
}

/// An item taken out of its collection; an event's through the one rule
/// first (`agenda::guard`): never one of a calendar you only read, never a
/// meeting with others (its server would cancel or decline it for them).
pub fn remove_item(path: &Path) -> Result<(), String> {
    guarded(path, crate::agenda::Change::Delete)?;
    crate::files::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    counted(path);
    Ok(())
}

/// The organizer's door (decision 7 of the event card, 5 November 2026): an
/// event you organize written as `text`, its guests added or taken out, its
/// times, place or title changed, through its own rule first
/// (`agenda::guard_organized`): only in a program that opened it (Sioul's
/// window), never into a calendar you only read, never a meeting someone
/// else organizes, before or after. Its callers are your own acts in the
/// window alone (`agenda` tests, `the_organizers_door_is_the_persons_alone`);
/// every other writer goes through `write_item`, which refuses any meeting with others.
pub fn write_organized(path: &Path, text: &str) -> Result<(), String> {
    organized(path, Some(text))?;
    keep_base(path);
    store_item(path, text)
}

/// An event you organize taken out, through the organizer's door
/// (`write_organized`): its server tells its guests it is cancelled, or a
/// cancellation is drafted for them.
pub fn remove_organized(path: &Path) -> Result<(), String> {
    organized(path, None)?;
    crate::files::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    counted(path);
    Ok(())
}

/// `agenda::guard_organized` for a file of a calendar, its refusal said.
fn organized(path: &Path, text: Option<&str>) -> Result<(), String> {
    let change = text.map_or(crate::agenda::Change::Delete, crate::agenda::Change::Write);
    crate::agenda::guard_organized(path, text).map_err(|refusal| crate::agenda::said(refusal, &change))
}

/// A write of a task's or an event's file counted (`timeline::written`):
/// the agenda's layouts made before it are older. Every item's write and
/// removal comes here, and says its kind to the window (`changes`), with the
/// item named (`item_ids`), so that its open cards read it again.
fn counted(path: &Path) {
    counted_as(path, None);
}

/// `counted`, the item's text at hand (written): its UID named beside its path.
fn counted_as(path: &Path, text: Option<&str>) {
    // The type's signal for the rules (`wiring::signals`): a local write and the sync's the same.
    crate::wiring::signals::raise_for(path);
    if path.starts_with(Kind::Calendars.root()) {
        crate::timeline::note_written();
        crate::changes::said_of(crate::changes::Kind::Calendars, &item_ids(path, text));
    } else if path.starts_with(Kind::Contacts.root()) {
        crate::changes::said_of(crate::changes::Kind::Contacts, &item_ids(path, text));
    }
}

/// An item's names for its cards (`changes::said_of`): its file's path, as
/// the agenda keys an event, and its UID, as a task's card knows it, when
/// its text says one.
pub fn item_ids(path: &Path, text: Option<&str>) -> Vec<String> {
    let mut ids = vec![path.display().to_string()];
    if let Some(uid) = text.map(crate::meeting_lines::uid_of).filter(|uid| !uid.is_empty()) {
        ids.push(uid);
    }
    ids
}

/// A collection made, renamed, recoloured, removed or left, said to the
/// window: a calendar's as the agendas, an address book's as the contacts.
fn collection_said(kind: Kind) {
    crate::changes::said(match kind {
        Kind::Calendars => crate::changes::Kind::Agendas,
        Kind::Contacts => crate::changes::Kind::Contacts,
    });
}

/// `agenda::guard` for a file of a collection, its refusal said; a card of an
/// address book you only read is refused first, whatever the change (wave D:
/// before it, only the card's buttons refused, and a write stayed on this
/// device, never sent).
fn guarded(path: &Path, change: crate::agenda::Change) -> Result<(), String> {
    card_guard(path)?;
    crate::agenda::guard(path, change).map_err(|refusal| crate::agenda::said(refusal, &change))
}

/// A card's file in an address book its server lets you read only: refused,
/// in one calm sentence. Any other file passes.
fn card_guard(path: &Path) -> Result<(), String> {
    if address_book_read_only(path) == Some(true) { Err(crate::agenda::translator().text("contact-read-only", None)) } else { Ok(()) }
}

/// Whether the address book whose folder holds `path` can only be read, as
/// its last sync said (`State::read_only`); None when `path` is no file of an
/// address book's folder.
pub fn address_book_read_only(path: &Path) -> Option<bool> {
    let rest = path.strip_prefix(Kind::Contacts.root()).ok()?;
    let parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let [account, id, _file] = parts.as_slice() else { return None };
    Some(marks_of(&state_path(account, Kind::Contacts, id)).read_only)
}

/// Whether the calendar whose folder holds `path` can only be read; None
/// when `path` is no file of a calendar's folder.
pub fn calendar_read_only(path: &Path) -> Option<bool> {
    calendar_marks(path).map(|(read_only, _)| read_only)
}

/// What the calendar whose folder holds `path` may hold ("VEVENT", "VTODO";
/// empty when its server does not say, or a calendar of this device's own
/// made without saying); None when `path` is no file of a calendar's folder.
pub fn calendar_components(path: &Path) -> Option<Vec<String>> {
    calendar_marks(path).map(|(_, components)| components)
}

/// Whether the calendar whose folder holds `path` takes a new item of this
/// kind ("VEVENT", "VTODO"), by what it declares alone (`Collection::takes`
/// reads the same); None when `path` is no file of a calendar's folder.
pub fn calendar_takes(path: &Path, component: &str) -> Option<bool> {
    calendar_marks(path).map(|(_, declared)| declared.is_empty() || declares(&declared, component))
}

/// Whether a calendar's declared kinds name this one.
fn declares(declared: &[String], component: &str) -> bool {
    declared.iter().any(|c| c.eq_ignore_ascii_case(component))
}

/// Whether the server of the calendar whose folder holds `path` keeps it
/// read only (a subscription by address included), your own word on its
/// agenda aside: what an extension's door asks (`agenda::as_extension_door`).
/// None when `path` is no file of a calendar's folder.
pub fn calendar_server_read_only(path: &Path) -> Option<bool> {
    let (account, id) = calendar_of(path)?;
    Some(account == SUBSCRIBED || marks_of(&state_path(&account, Kind::Calendars, &id)).read_only)
}

/// The account and the id of the calendar whose folder holds `path`.
pub(crate) fn calendar_of(path: &Path) -> Option<(String, String)> {
    let rest = path.strip_prefix(Kind::Calendars.root()).ok()?;
    let parts: Vec<String> = rest.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let [account, id, _file] = parts.as_slice() else { return None };
    Some((account.clone(), id.clone()))
}

fn calendar_marks(path: &Path) -> Option<(bool, Vec<String>)> {
    let (account, id) = calendar_of(path)?;
    let (account, id) = (account.as_str(), id.as_str());
    let marks = marks_of(&state_path(account, Kind::Calendars, id));
    // A calendar subscribed by its address is read only by its account, never
    // by a state file that can go missing (F18). Your word on its agenda
    // counts as its server's: read only, or its availability only (`agendas`).
    Some((account == SUBSCRIBED || marks.read_only || crate::agendas::chosen_read_only(account, id), marks.components))
}

/// Whether a calendar's server lets you read it only, as its last sync said
/// (`State::read_only`), whatever you said of its agenda.
pub fn server_read_only(account: &str, id: &str) -> bool {
    marks_of(&state_path(account, Kind::Calendars, id)).read_only
}

/// Whether a calendar's server says it takes none of your time as a whole
/// (`State::transparent`).
pub fn calendar_transparent(account: &str, id: &str) -> bool {
    calendar_transparent_in(account, id, &crate::files::Pass::new())
}

/// `calendar_transparent`, in a pass (`files::Pass`).
pub fn calendar_transparent_in(account: &str, id: &str, pass: &crate::files::Pass) -> bool {
    marks_of_in(&state_path(account, Kind::Calendars, id), pass).transparent
}

/// What a calendar's server says of it as a whole, as its last sync read it,
/// for its agenda's "Counts as busy time" (`agendas::busy_time`): its mark
/// (`schedule-calendar-transp`), transparent or not, when its server keeps
/// one; and whether it is yours (`State::owned`), when its server says.
pub fn calendar_server(account: &str, id: &str) -> crate::agendas::Server {
    calendar_server_in(account, id, &crate::files::Pass::new())
}

/// `calendar_server`, in a pass (`files::Pass`).
pub fn calendar_server_in(account: &str, id: &str, pass: &crate::files::Pass) -> crate::agendas::Server {
    if account == SUBSCRIBED || account == LOCAL {
        return crate::agendas::Server::default();
    }
    let marks = marks_of_in(&state_path(account, Kind::Calendars, id), pass);
    crate::agendas::Server { mark: marks.transp_known.then_some(marks.transparent), owned: marks.owned }
}

/// A calendar's mark as its server now keeps it, once Sioul wrote it there
/// (`schedule-calendar-transp`, the agenda's switch): its sync state says it
/// at once, before the next listing reads it back.
pub fn note_calendar_mark(account: &str, id: &str, transparent: bool) -> Result<(), String> {
    let path = state_path(account, Kind::Calendars, id);
    if !path.present() {
        return Err(format!("{account}/{id}: no sync state"));
    }
    let mut state = State::load(&path);
    state.transparent = transparent;
    state.transp_known = true;
    state.save(&path)
}

/// What a calendar's sync state says of it as a whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Marks {
    read_only: bool,
    components: Vec<String>,
    transparent: bool,
    transp_known: bool,
    owned: Option<bool>,
}

/// A calendar's read-only mark and what it may hold, from its sync state
/// (`State::read_only`, `components`), parsed again only when that file
/// changed (its time or its size), never at each write: the state holds a
/// row per item its server has (review of 36002ea, can-wait 13).
fn marks_of(state: &Path) -> Marks {
    marks_of_in(state, &crate::files::Pass::new())
}

/// `marks_of`, in a pass (`files::Pass`).
fn marks_of_in(state: &Path, pass: &crate::files::Pass) -> Marks {
    type Seen = std::collections::BTreeMap<PathBuf, (Option<std::time::SystemTime>, u64, Marks)>;
    static SEEN: std::sync::Mutex<Seen> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let meta = pass.metadata(state).ok();
    let (when, size) = (meta.as_ref().and_then(|m| m.modified().ok()), meta.as_ref().map_or(0, crate::files::Metadata::len));
    // Looked up under the lock, the state read outside it (I/O audit #12).
    if let Some((at, length, marks)) = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(state)
        && (*at, *length) == (when, size)
    {
        return marks.clone();
    }
    // A state that does not read now is never kept for its stamp (the check
    // of ef8c0ca, low 21): the marks last read meanwhile, read again next time.
    let read = pass.read_to_string(state).ok().and_then(|text| toml::from_str::<State>(&text).ok());
    let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match read {
        Some(read) => {
            let marks = Marks { read_only: read.read_only, components: read.components, transparent: read.transparent, transp_known: read.transp_known, owned: read.owned };
            seen.insert(state.to_path_buf(), (when, size, marks.clone()));
            marks
        }
        // No state at all: a calendar of this device's own, which no server makes read-only.
        None if meta.is_none() => {
            seen.insert(state.to_path_buf(), (when, size, Marks::default()));
            Marks::default()
        }
        None => seen.get(state).map_or_else(Marks::default, |(_, _, marks)| marks.clone()),
    }
}

/// An item written as it came, without `agenda::guard`: what a server sent
/// (the sync's copy of it), an invitation's event as your answer keeps it
/// (`pim::answer`, the one path that writes a meeting with others), and
/// `write_item` once the rule let it through. Next to its place, then moved in.
pub fn store_item(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    let temporary = path.with_extension("tmp");
    crate::files::write(&temporary, text).map_err(fail)?;
    crate::files::rename(&temporary, path).map_err(fail)?;
    counted_as(path, Some(text));
    Ok(())
}

/// What the calendars' folders say of their last change, as one number:
/// each account's and each collection's folder's time. A file made, replaced
/// or taken out there changes it, whichever program did it (this window,
/// `sioul`, `sioul mcp`, the sync, another application), since Sioul writes
/// each item next to its place and moves it in (`store_item`). A layout made
/// before such a change is older than it (`timeline::Stamp`).
///
/// In one pass (`files::Pass`), each folder's time taken from its listing:
/// asked by every view that checks the plan is current, many times a minute,
/// it listed each folder and asked each entry's kind and each folder's time
/// apart (perf, 16 December 2026: some 25 000 `stat`s in the first minute).
pub fn calendars_stamp() -> u64 {
    use std::hash::{Hash, Hasher};
    let pass = crate::files::Pass::new();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    // Each folder below `dir`, with its time, from `dir`'s listing (a link alone followed).
    let sorted = |dir: &Path| {
        let mut entries: Vec<(PathBuf, Option<std::time::SystemTime>)> = pass
            .read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let meta = match e.file_type() {
                    Ok(kind) if kind.is_symlink() => pass.metadata(&path),
                    _ => e.metadata(),
                };
                meta.ok().filter(|m| m.present_dir()).map(|m| (path, m.modified().ok()))
            })
            .collect();
        entries.sort();
        entries
    };
    let root = Kind::Calendars.root();
    pass.metadata(&root).and_then(|m| m.modified()).ok().hash(&mut hasher);
    for (account, time) in sorted(&root) {
        account.hash(&mut hasher);
        time.hash(&mut hasher);
        for (collection, time) in sorted(&account) {
            collection.hash(&mut hasher);
            time.hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// A new item's name: unique, and safe as a file name and in a URL.
pub fn new_name() -> String {
    use std::hash::{Hash, Hasher};
    // Two names asked in the same instant (an import; a clock that ticks by the
    // microsecond, as on macOS) still differ: a file would be written over.
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    now.hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed).hash(&mut hasher);
    format!("sioul-{:x}-{:016x}", now.as_secs(), hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 27 R27-10: an item's own entry of the state, found in its text,
    /// file and hash in the same entry; another item's hash is not its.
    #[test]
    fn an_item_s_sync_entry_is_found_alone() {
        let mut state = State::default();
        state.items = vec![
            ItemState { href: "/a.ics".into(), file: "a.ics".into(), etag: "1".into(), hash: "h-a".into(), ..ItemState::default() },
            ItemState { href: "/b c.ics".into(), file: "b c.ics".into(), etag: "2".into(), hash: "h-b".into(), ..ItemState::default() },
        ];
        let dir = std::env::temp_dir().join(format!("sioul-agreed-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        state.save(&dir.join("state.toml")).unwrap();
        let text = std::fs::read_to_string(dir.join("state.toml")).unwrap();
        assert!(agreed_in(&text, "a.ics", "h-a") && agreed_in(&text, "b c.ics", "h-b"), "{text}");
        assert!(!agreed_in(&text, "a.ics", "h-b") && !agreed_in(&text, "c.ics", "h-a"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 26 R26-5: a base is kept at the first write since a sync, the
    /// version the server last agreed on, and no other: two edits in a row
    /// keep one base; a file its sync never had keeps none; a merge's server
    /// version is kept by its own door (`keep_text_base`).
    #[test]
    fn two_edits_since_a_sync_keep_one_base() {
        crate::config::stand_ins_only();
        let id = format!("bases-{}", std::process::id());
        let dir = prepare(Kind::Calendars, "basesacct", &id, "Bases", None).unwrap();
        let item = |title: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:zz-base\r\nSUMMARY:{title} {id}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let (synced, first, second) = (item("Synced"), item("First"), item("Second"));
        let path = dir.join("zz-base.ics");
        std::fs::write(&path, &synced).unwrap();
        let state_at = state_path("basesacct", Kind::Calendars, &id);
        let mut state = State::load(&state_at);
        state.items.push(ItemState { href: "/zz-base.ics".into(), file: "zz-base.ics".into(), etag: "e1".into(), hash: content_hash(synced.as_bytes()), ..ItemState::default() });
        state.save(&state_at).unwrap();
        write_item(&path, &first).unwrap();
        write_item(&path, &second).unwrap();
        assert_eq!(synced_base(&content_hash(synced.as_bytes())).as_deref(), Some(synced.as_str()), "the version the server agreed on");
        assert_eq!(synced_base(&content_hash(first.as_bytes())), None, "the first edit is no base");
        // A file its sync never had: nothing kept.
        let other = dir.join("zz-new.ics");
        let new = item("New");
        std::fs::write(&other, &new).unwrap();
        write_item(&other, &item("Newer")).unwrap();
        assert_eq!(synced_base(&content_hash(new.as_bytes())), None);
        keep_text_base(second.as_bytes());
        assert_eq!(synced_base(&content_hash(second.as_bytes())).as_deref(), Some(second.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(&state_at);
    }

    /// The calendars' stamp moves with an item made or taken out in any
    /// collection, by any program, and stays while nothing changed; made in
    /// one pass from the folders' listings (perf, 16 December 2026).
    #[test]
    fn the_calendars_stamp_moves_with_an_item_and_only_then() {
        crate::config::stand_ins_only();
        let dir = prepare(Kind::Calendars, "stamped", "cal", "Stamped", None).unwrap();
        // The stamp covers every calendar, which tests running beside this one write too:
        // nothing changed means two readings in a row agree, within a few tries.
        let before = (0..50)
            .find_map(|_| {
                let first = calendars_stamp();
                (calendars_stamp() == first).then_some(first).or_else(|| {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    None
                })
            })
            .expect("nothing changed: the same");
        std::thread::sleep(std::time::Duration::from_millis(50));
        let item = dir.join("stamped-1.ics");
        std::fs::write(item.with_extension("tmp"), "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
        std::fs::rename(item.with_extension("tmp"), &item).unwrap();
        let made = calendars_stamp();
        assert_ne!(made, before, "an item made by another program: moved");
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::remove_file(&item).unwrap();
        assert_ne!(calendars_stamp(), made, "taken out: moved");
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join("stamped"));
    }

    /// Review 100 R100-4: a collection whose folder could not be made leaves no state behind
    /// (the next sync would make an empty one on the server) and keeps no id: made again once
    /// its place is free, it takes the same id, never a `-2`.
    #[test]
    fn a_collection_that_could_not_be_made_leaves_nothing_behind() {
        crate::config::stand_ins_only();
        let account = format!("unmade-{}", std::process::id());
        let root = Kind::Contacts.root();
        std::fs::create_dir_all(&root).unwrap();
        // The account's place taken by a file: its folder cannot be made.
        std::fs::write(root.join(&account), b"not a folder").unwrap();
        let refused = create_as(Kind::Contacts, &account, "people", "People", None, &[]);
        assert!(refused.is_err(), "{:?}", refused.map(|c| c.id));
        assert!(!state_path(&account, Kind::Contacts, "people").present(), "no state left for the next sync");
        std::fs::remove_file(root.join(&account)).unwrap();
        let made = create_as(Kind::Contacts, &account, "people", "People", None, &[]).unwrap();
        assert_eq!(made.id, "people", "its id free again");
        let _ = std::fs::remove_dir_all(root.join(&account));
        let _ = std::fs::remove_file(state_path(&account, Kind::Contacts, "people"));
    }

    /// A collection prepared again as it is (each sync prepares every one)
    /// writes nothing: its folder's time, which says a calendar changed
    /// (`calendars_stamp`), stays; a new name or colour is written (review of
    /// 85da7f0, later 5).
    #[test]
    fn a_collection_prepared_as_it_is_writes_nothing() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let dir = prepare(Kind::Calendars, "prepared-again", "cal", "Name", Some("#123456")).unwrap();
        let time = || std::fs::metadata(&dir).and_then(|m| m.modified()).unwrap();
        let before = time();
        std::thread::sleep(std::time::Duration::from_millis(50));
        prepare(Kind::Calendars, "prepared-again", "cal", "Name", Some("#123456")).unwrap();
        assert_eq!(time(), before, "the same name and colour: nothing written");
        prepare(Kind::Calendars, "prepared-again", "cal", "Other name", Some("#123456")).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("displayname")).unwrap(), "Other name");
        assert_ne!(time(), before, "a new name: written, its folder's time with it");
        prepare(Kind::Calendars, "prepared-again", "cal", "Other name", None).unwrap();
        assert!(!dir.join("color").exists(), "no colour: none kept");
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join("prepared-again"));
    }

    /// An event moved to another calendar (21 October 2026), cut short after
    /// each step as a crash would cut it: the next look finishes it, never
    /// twice, never lost.
    #[test]
    fn a_move_cut_at_each_step_ends_once() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:moved-1\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        for step in 0..=4u8 {
            let account = format!("moves-{step}");
            let from = prepare(Kind::Calendars, LOCAL, &format!("from-{step}"), "From", None).unwrap();
            let to = prepare(Kind::Calendars, &account, "to", "To", None).unwrap();
            let (source, target) = (from.join("e.ics"), to.join("e.ics"));
            std::fs::write(&source, text).unwrap();
            CRASH_AFTER.with(|c| c.set(step));
            move_item(&source, &target).unwrap();
            CRASH_AFTER.with(|c| c.set(0));
            finish_moves();
            let (here, there) = (source.exists(), target.exists());
            match step {
                // Noted only: kept here, nothing there.
                1 | 2 => assert!(here && !there, "step {step}"),
                // Written there, then the crash: taken out here at the next look.
                _ => assert!(!here && there && std::fs::read_to_string(&target).unwrap() == text, "step {step}"),
            }
            assert!(here != there, "step {step}: never twice, never lost");
            assert!(!noted(&source), "step {step}: nothing left to finish");
            let _ = std::fs::remove_dir_all(&from);
            let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(&account));
        }
    }

    /// A list of this device's own removed (9 December 2026): its copy set
    /// aside first, its folder gone, its state kept, marked removed; an item
    /// written late into its folder (a device that was away, its change
    /// carried by the sharing) never brings it back; a new list of the same
    /// name takes another folder.
    /// Two collections never share one copy's name: an account's id and a
    /// calendar's may both hold a dash (the review of agenda-crud, S4).
    #[test]
    fn two_removals_never_share_a_copy() {
        let of = |account: &str, id: &str| Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: PathBuf::new(), name: String::new(), color: None, read_only: false, components: Vec::new() };
        assert_ne!(removed_copy(&of("perso-cloud", "work")), removed_copy(&of("perso", "cloud-work")));
    }

    /// Items added to a copy already set aside: the new ones appended, the
    /// ones it holds never twice, its name and its zones kept (B1, B2).
    #[test]
    fn a_copy_takes_late_items_once() {
        crate::config::stand_ins_only();
        let copy = removed_copies().join("late-items@test.ics");
        let item = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nSUMMARY:Task {uid}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let _ = std::fs::remove_file(&copy);
        assert_eq!(add_to_copy(&copy, "Late", &[item("late-a")]).unwrap(), 1);
        assert_eq!(add_to_copy(&copy, "Other name", &[item("late-a"), item("late-b")]).unwrap(), 1);
        let text = std::fs::read_to_string(&copy).unwrap();
        assert_eq!(text.matches("UID:late-a").count(), 1, "{text}");
        assert!(text.contains("UID:late-b") && text.contains("X-WR-CALNAME:Late"), "{text}");
        let _ = std::fs::remove_file(&copy);
    }

    /// Asked for on this device only: one of this device's own, that the
    /// sharing never carries, said so wherever it is listed; no name typed
    /// makes one by itself.
    #[test]
    fn a_calendar_on_this_device_only_says_so_and_a_typed_name_never_makes_one() {
        let (config, tr) = (crate::config::Config::default(), crate::i18n::Translator::new("en"));
        let folder = |id: &str| Kind::Calendars.root().join(LOCAL).join(id);
        for id in ["__here__alone-practice", "here-alone-practice"] {
            let _ = std::fs::remove_dir_all(folder(id));
            let _ = std::fs::remove_file(state_path(LOCAL, Kind::Calendars, id));
        }
        let made = create(Kind::Calendars, ALONE, "Alone: practice", None, &["VEVENT"]).unwrap();
        assert_eq!((made.account.as_str(), made.id.as_str(), made.alone()), (LOCAL, "__here__alone-practice", true));
        let read = collections(Kind::Calendars).into_iter().find(|c| c.id == made.id).unwrap();
        assert_eq!((read.kept(&config, &tr).words.as_str(), read.kept(&config, &tr).here), ("On this device only", true));
        assert!(read.label(&config, &tr).contains("on this device only"), "{}", read.label(&config, &tr));
        let typed = create(Kind::Calendars, LOCAL, "__here__ alone practice", None, &["VEVENT"]).unwrap();
        assert!(!typed.alone(), "{}", typed.id);
        assert_eq!(typed.kept(&config, &tr).words, "In Sioul, on no server");
        for c in [made, typed] {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
    }

    #[test]
    fn a_local_list_removed_stays_removed() {
        crate::config::stand_ins_only();
        let list = create_fresh(Kind::Calendars, LOCAL, "Tombstone list", None, &["VTODO"]).unwrap();
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:tomb-1\r\nSUMMARY:Water the plants\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(list.dir.join("tomb-1.ics"), task).unwrap();
        let copy = remove_collection(&list).unwrap();
        assert_eq!(copy, removed_copy(&list));
        assert!(std::fs::read_to_string(&copy).unwrap().contains("UID:tomb-1"), "its tasks in the copy");
        assert!(!list.dir.exists(), "its folder gone");
        let state = State::load(&list.state_path());
        assert!(state.removed && state.items.is_empty(), "its state kept, marked removed");
        assert_eq!(state.components, vec!["VTODO".to_string()]);
        assert!(!collections(Kind::Calendars).iter().any(|c| c.account == LOCAL && c.id == list.id));

        // A late change, carried in from a device that was away.
        prepare(Kind::Calendars, LOCAL, &list.id, "Tombstone list", None).unwrap();
        std::fs::write(list.dir.join("tomb-1.ics"), task).unwrap();
        assert!(!collections(Kind::Calendars).iter().any(|c| c.account == LOCAL && c.id == list.id), "never back");

        let again = create_as(Kind::Calendars, LOCAL, &list.id, "Tombstone list", None, &["VTODO"]).unwrap();
        assert_eq!(again.id, format!("{}-2", list.id), "its name stays taken");
        for id in [list.id.clone(), again.id.clone()] {
            let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(LOCAL).join(&id));
            let _ = std::fs::remove_file(state_path(LOCAL, Kind::Calendars, &id));
        }
        let _ = std::fs::remove_file(&copy);
    }

    /// Whether the journal still notes a move from `path` (another test's own may be under way).
    fn noted(path: &Path) -> bool {
        crate::filelock::with_lock(&moves_path(), || Ok::<_, crate::filelock::LockRefused>(moves_load().moves.iter().any(|m| m.from == path))).unwrap()
    }

    /// A subscribed calendar replaced whole (18 November 2026), cut short
    /// after each step as a crash would cut it: the next look leaves the
    /// last copy whole or the next one whole, never a mix, never neither; a
    /// next copy not written whole is dropped. Its door refuses any other
    /// calendar, and a file that is not a calendar's.
    #[test]
    fn a_subscribed_calendar_is_replaced_whole_or_not_at_all() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let event = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART;VALUE=DATE:20300101\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let old: Vec<(String, String)> = (0..3).map(|n| (format!("old-{n}.ics"), event(&format!("old-{n}")))).collect();
        let new: Vec<(String, String)> = (0..4).map(|n| (format!("new-{n}.ics"), event(&format!("new-{n}")))).collect();
        let names = |id: &str| -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(Kind::Calendars.root().join(SUBSCRIBED).join(id)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".ics")).collect();
            names.sort();
            names
        };
        let (olds, news): (Vec<String>, Vec<String>) = (old.iter().map(|(n, _)| n.clone()).collect(), new.iter().map(|(n, _)| n.clone()).collect());
        for step in [0u8, 5, 6, 7] {
            let id = format!("whole-{step}");
            replace_subscribed(&id, "Timetable", None, &old).unwrap();
            assert_eq!(names(&id), olds);
            CRASH_AFTER.with(|c| c.set(step));
            replace_subscribed(&id, "Timetable", Some("#4c6b5c"), &new).unwrap();
            CRASH_AFTER.with(|c| c.set(0));
            let seen = names(&id);
            // Between its two renames the copy is set aside (step 6): never a mix, all the same.
            assert!(seen == olds || seen == news || (step == 6 && seen.is_empty()), "step {step}: never a mix: {seen:?}");
            finish_subscribed(&id);
            assert_eq!(names(&id), news, "step {step}: the next copy, written whole, in place");
            assert!(!Kind::Calendars.root().join(SUBSCRIBED).join(&id).join(WHOLE).exists());
            assert!(!subscribed_aside("old", &id).exists() && !subscribed_aside("next", &id).exists());
        }
        // A next copy not written whole (cut while it was written): dropped, the last copy kept.
        let id = "whole-cut";
        replace_subscribed(id, "Timetable", None, &old).unwrap();
        std::fs::create_dir_all(subscribed_aside("next", id)).unwrap();
        std::fs::write(subscribed_aside("next", id).join("new-0.ics"), event("new-0")).unwrap();
        finish_subscribed(id);
        assert_eq!(names(id), olds);
        assert!(!subscribed_aside("next", id).exists());
        // Its guard: nothing but a subscribed calendar's id, nothing but calendar files.
        assert!(replace_subscribed("../local", "x", None, &old).is_err());
        assert!(replace_subscribed("x", "x", None, &[("../escape.ics".into(), event("e"))]).is_err());
        assert!(replace_subscribed("x", "x", None, &[("notes.txt".into(), event("e"))]).is_err());
        // Read only for every other door.
        prepare_subscribed(id, "Timetable", None).unwrap();
        let file = Kind::Calendars.root().join(SUBSCRIBED).join(id).join("old-0.ics");
        assert_eq!(calendar_read_only(&file), Some(true));
        assert!(write_item(&file, &event("mine")).is_err() && remove_item(&file).is_err());
        remove_subscribed(id).unwrap();
        assert!(!Kind::Calendars.root().join(SUBSCRIBED).join(id).exists());
    }

    /// A task made an appointment and back (21 October 2026), cut short
    /// after each step: the task and its block, or the event and what was
    /// made with it, one side whole, never both, never neither.
    #[test]
    fn an_item_made_another_cut_at_each_step_ends_once() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        for step in 0..=4u8 {
            let list = prepare(Kind::Calendars, LOCAL, &format!("kinds-list-{step}"), "List", None).unwrap();
            let calendar = prepare(Kind::Calendars, LOCAL, &format!("kinds-calendar-{step}"), "Calendar", None).unwrap();
            let (task, block, made, event) = (list.join("t.ics"), calendar.join("b.ics"), calendar.join("m.ics"), calendar.join("e.ics"));
            std::fs::write(&task, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
            std::fs::write(&block, "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:b\r\nX-SIOUL-TASK:t\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
            let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:e\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
            CRASH_AFTER.with(|c| c.set(step));
            replace_items(&[task.clone(), block.clone()], &[(made.clone(), "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n".into())], &event, text).unwrap();
            CRASH_AFTER.with(|c| c.set(0));
            finish_moves();
            let before = task.exists() && block.exists() && !made.exists() && !event.exists();
            let after = !task.exists() && !block.exists() && made.exists() && std::fs::read_to_string(&event).ok().as_deref() == Some(text);
            match step {
                1 | 2 => assert!(before, "step {step}: the task kept, what was made taken back"),
                _ => assert!(after, "step {step}: the event and its block, the task gone"),
            }
            assert!(!noted(&task), "step {step}: nothing left to finish");
            let _ = std::fs::remove_dir_all(&list);
            let _ = std::fs::remove_dir_all(&calendar);
        }
        assert!(replace_items(&[], &[], Path::new("nowhere.ics"), "").is_err());
    }

    /// A card says a list by its name alone: no owner, neither Nextcloud's
    /// "(Sam)" nor Sioul's; what tells two apart only where their names are the same.
    #[test]
    fn a_card_says_a_list_by_its_name_alone() {
        crate::config::stand_ins_only();
        let tr = crate::i18n::Translator::new("en");
        let config = crate::config::Config::default();
        let list = |account: &str, id: &str, name: &str| Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: PathBuf::new(), name: name.into(), color: None, read_only: false, components: Vec::new() };
        let shared = list("short-a.example.org", "club_shared_by_sam_louyot", "Club (Sam)");
        assert_eq!(short_names(&[shared.clone(), list(LOCAL, "work", "Work (old)")], &config, &tr), ["Club", "Work (old)"], "your own words in brackets stay");
        let twice = short_names(&[shared.clone(), list(LOCAL, "club", "club"), list(LOCAL, "home", "Home")], &config, &tr);
        assert_eq!(twice, ["Club · Sam_louyot".to_string(), format!("club · {}", tr.text("collection-here", None)), "Home".to_string()]);
        let mut other = shared.clone();
        other.account = "short-b.example.org".into();
        let labels = short_names(&[shared.clone(), other.clone()], &config, &tr);
        assert_eq!(labels, [shared.label(&config, &tr), other.label(&config, &tr)], "one owner on two servers: the whole label");
        assert_ne!(labels[0], labels[1]);
    }

    /// What a calendar takes, events, tasks or both (21 October 2026): a
    /// server's says it (`supported-calendar-component-set`; unsaid, both);
    /// one of this device's own made before without it is settled once from
    /// what it holds, and kept with it. One that takes both says so.
    #[test]
    fn a_calendar_says_what_it_takes() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let tr = crate::i18n::Translator::new("en");
        let config = crate::config::Config::default();
        // Each folder made whole beside, then put in place: a look from another
        // test meanwhile never sees it before its item (CI's Windows job of 22
        // October 2026 settled one while it was still empty).
        let made = |id: &str, item: Option<&str>| {
            let staged = Kind::Calendars.root().parent().unwrap().join(format!("staged-{id}"));
            let _ = std::fs::remove_dir_all(&staged);
            std::fs::create_dir_all(&staged).unwrap();
            std::fs::write(staged.join("displayname"), id).unwrap();
            if let Some(item) = item {
                std::fs::write(staged.join("x.ics"), format!("BEGIN:VCALENDAR\r\nBEGIN:{item}\r\nUID:x\r\nEND:{item}\r\nEND:VCALENDAR\r\n")).unwrap();
            }
            let dir = Kind::Calendars.root().join(LOCAL).join(id);
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_file(state_path(LOCAL, Kind::Calendars, id));
            std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
            std::fs::rename(&staged, &dir).unwrap();
            dir
        };
        let dirs = [made("kinds-old-events", Some("VEVENT")), made("kinds-old-tasks", Some("VTODO")), made("kinds-old-empty", None)];
        let find = |account: &str, id: &str| collections(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id).unwrap();
        assert_eq!(find(LOCAL, "kinds-old-events").components, ["VEVENT"]);
        assert_eq!(find(LOCAL, "kinds-old-tasks").components, ["VTODO"]);
        let empty = find(LOCAL, "kinds-old-empty");
        assert_eq!(empty.components, ["VEVENT", "VTODO"]);
        assert_eq!(State::load(&state_path(LOCAL, Kind::Calendars, "kinds-old-tasks")).components, ["VTODO"], "kept with it");
        assert!(empty.takes_both() && empty.label(&config, &tr).ends_with("events and tasks"));
        assert!(!find(LOCAL, "kinds-old-tasks").label(&config, &tr).contains("events and tasks"));
        // A server's says its own: unsaid, both, and nothing is written for it here
        // (its state from an earlier run on these folders taken away first).
        let _ = std::fs::remove_file(state_path("kinds-server", Kind::Calendars, "personnel"));
        prepare(Kind::Calendars, "kinds-server", "personnel", "Personnel", None).unwrap();
        let unsaid = find("kinds-server", "personnel");
        assert!(unsaid.components.is_empty() && unsaid.holds("VEVENT") && unsaid.holds("VTODO") && unsaid.takes_both());
        let path = state_path("kinds-server", Kind::Calendars, "personnel");
        State { components: vec!["VEVENT".into()], ..State::default() }.save(&path).unwrap();
        let events = find("kinds-server", "personnel");
        assert!(events.holds("VEVENT") && !events.holds("VTODO") && !events.takes_both());
        for dir in dirs {
            let _ = std::fs::remove_dir_all(dir);
        }
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join("kinds-server"));
        let _ = std::fs::remove_dir_all(state_dir().join("dav").join("kinds-server"));
    }

    /// A task become an event in a calendar taking both, under the same
    /// name (a plan's key, 22 October 2026, F1): the event stays, whether the
    /// move ends or is cut short at any step.
    #[test]
    fn an_item_made_another_in_its_own_place_stays() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        for step in 0..=4u8 {
            let id = format!("same-place-{step}");
            // Its kinds said first, both, as `create` says them: else another test's
            // look meanwhile settles them from what it holds, a task alone (`settle_kinds`).
            State { components: vec!["VEVENT".into(), "VTODO".into()], ..State::default() }.save(&state_path(LOCAL, Kind::Calendars, &id)).unwrap();
            let dir = prepare(Kind::Calendars, LOCAL, &id, "Both", None).unwrap();
            let path = dir.join("plan-x.ics");
            std::fs::write(&path, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:plan-x\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
            let event = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:plan-x\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
            CRASH_AFTER.with(|c| c.set(step));
            replace_items(std::slice::from_ref(&path), &[], &path, event).unwrap();
            CRASH_AFTER.with(|c| c.set(0));
            finish_moves();
            let now = std::fs::read_to_string(&path).unwrap_or_default();
            match step {
                1 | 2 => assert!(now.contains("VTODO"), "step {step}: cut before the event: the task kept"),
                _ => assert_eq!(now, event, "step {step}: the event kept"),
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// Moves made side by side while another finishes moves in a loop (a
    /// sync, the window): each ends once, its block kept (22 October 2026: on
    /// Windows, another test's finishing took a block back between its
    /// writing and its event's).
    #[test]
    fn moves_side_by_side_each_end_once() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let finishing = {
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    finish_moves();
                }
            })
        };
        let workers: Vec<_> = (0..4)
            .map(|n| {
                std::thread::spawn(move || {
                    let dir = prepare(Kind::Calendars, LOCAL, &format!("side-by-side-{n}"), "Side", None).unwrap();
                    for i in 0..25 {
                        let (task, block, event) = (dir.join(format!("t{i}.ics")), dir.join(format!("b{i}.ics")), dir.join(format!("e{i}.ics")));
                        std::fs::write(&task, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
                        replace_items(std::slice::from_ref(&task), &[(block.clone(), "block".into())], &event, "event").unwrap();
                        assert!(!task.exists() && block.exists() && event.exists(), "worker {n}, move {i}");
                    }
                    let _ = std::fs::remove_dir_all(&dir);
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        finishing.join().unwrap();
    }

    /// A task that came into a calendar said to take events alone (another
    /// device's files arriving, an older Sioul, an import) is never hidden:
    /// what a folder holds counts at each read (the review of 22 October
    /// 2026, F3). Saved kinds are not changed by it.
    #[test]
    fn what_a_calendar_holds_always_shows() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        for (account, id) in [(LOCAL, "held-events-local"), ("held-server", "held-events")] {
            let dir = prepare(Kind::Calendars, account, id, "Events", None).unwrap();
            State { components: vec!["VEVENT".into()], ..State::default() }.save(&state_path(account, Kind::Calendars, id)).unwrap();
            std::fs::write(dir.join("e.ics"), "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:e\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
            let find = || collections(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id).unwrap();
            assert!(!find().holds("VTODO"));
            std::fs::write(dir.join("t.ics"), "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
            assert!(find().holds("VTODO") && find().holds("VEVENT"), "{account}: the task that came shows");
            assert!(crate::tasks::lists().iter().any(|c| c.account == account && c.id == id), "{account}: among the task lists");
            assert_eq!(State::load(&state_path(account, Kind::Calendars, id)).components, ["VEVENT"], "what the server said stays said");
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_file(state_path(account, Kind::Calendars, id));
        }
    }

    /// A calendar made while another thread looks at the calendars (a sync,
    /// the window) keeps what it takes: its folder showed before its state,
    /// and the look settled it as both (22 October 2026, found by the
    /// choosers' test run beside others).
    #[test]
    fn a_calendar_made_while_others_look_keeps_what_it_takes() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let looking = {
            let stop = std::sync::Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = collections(Kind::Calendars);
                }
            })
        };
        let made: Vec<Collection> = (0..40).map(|n| create(Kind::Calendars, LOCAL, &format!("Raced events {n}"), None, &["VEVENT"]).unwrap()).collect();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        looking.join().unwrap();
        for c in &made {
            assert_eq!(State::load(&c.state_path()).components, ["VEVENT"], "{}", c.id);
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
    }

    /// The phone of 21 October 2026: an account switched off once, then on
    /// again on another device, kept its mark here, and its calendars,
    /// synced all the same, never showed. The marks follow the configuration.
    #[test]
    fn an_account_on_again_elsewhere_shows_its_calendars_here() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let account = "marked-elsewhere";
        prepare(Kind::Calendars, account, "work", "Work", None).unwrap();
        prepare(Kind::Calendars, account, "family", "Family", None).unwrap();
        let shown = || collections(Kind::Calendars).into_iter().filter(|c| c.account == account).count();
        assert_eq!(shown(), 2);
        set_account_off(account, true);
        assert_eq!(shown(), 0, "off here");
        // Switched on again on another device: the configuration says on, the mark stays.
        assert!(follow_switches(&[account.to_string()], &[]), "the mark follows");
        assert_eq!(shown(), 2, "every calendar shown again");
        assert!(!follow_switches(&[account.to_string()], &[]), "nothing more to change");
        // Switched off elsewhere: its folders leave the pages here too.
        assert!(follow_switches(&[], &[account.to_string()]));
        assert_eq!(shown(), 0);
        set_account_off(account, false);
    }

    #[test]
    fn folder_names_hold_everywhere() {
        assert_eq!(folder_id("/remote.php/dav/calendars/jane/personal/"), "personal");
        assert_eq!(folder_id("/dav/Calendrier%20perso/"), "Calendrier_20perso");
        assert_eq!(folder_id("/"), "collection");
        assert_eq!(content_hash(b"BEGIN:VCARD"), content_hash(b"BEGIN:VCARD"));
        assert_ne!(content_hash(b"a"), content_hash(b"b"));
        // An account or a collection is one folder, never a path out of the data folders.
        assert!(one_folder("local") && one_folder("murmur-2") && !one_folder("..") && !one_folder("../x") && !one_folder("a\\b") && !one_folder(""));
        assert!(create(Kind::Calendars, "../elsewhere", "List", None, &["VTODO"]).is_err());
        let names: std::collections::BTreeSet<String> = (0..1000).map(|_| new_name()).collect();
        assert_eq!(names.len(), 1000, "never the same name twice");
    }
    /// A list read while it is the person's alone marks every item theirs, pulled ones and
    /// those synced before the mark existed (review 30 R30-5); a list shared, or someone
    /// else's, marks nothing.
    #[test]
    fn a_list_read_alone_marks_its_items_made() {
        let items = vec![ItemState { file: "a.ics".into(), ..ItemState::default() }, ItemState { file: "b.ics".into(), made: true, ..ItemState::default() }];
        let mut alone = State { url: "https://dav.example.org/tasks/".into(), items: items.clone(), ..State::default() };
        alone.mark_alone("tasks");
        assert!(alone.items.iter().all(|i| i.made));
        assert!(made_here(&alone, Path::new("/x/tasks/a.ics")));
        let mut shared = State { url: "https://dav.example.org/tasks/".into(), items: items.clone(), shared_with: vec!["Lou".into()], ..State::default() };
        shared.mark_alone("tasks");
        assert!(!shared.items[0].made && shared.items[1].made, "shared: as it was");
        let mut theirs = State { url: "https://dav.example.org/tasks/".into(), items, owned: Some(false), ..State::default() };
        theirs.mark_alone("tasks");
        assert!(!theirs.items[0].made, "someone else's list: nothing marked");
    }


    /// I/O audit #12: what a calendar's folder holds and its state's marks are looked up in
    /// their caches under the lock and read outside it: no statement that holds a lock
    /// reads a file.
    #[test]
    fn the_calendars_caches_hold_their_lock_for_copies_only() {
        let source = include_str!("vdir.rs");
        for name in ["fn kinds_held(dir: &Path", "fn marks_of_in(state: &Path"] {
            let body = source.split(name).nth(1).unwrap().split("\n}\n").next().unwrap();
            let held: Vec<&str> = body.match_indices("SEEN.lock()").map(|(at, _)| body[at..].split(';').next().unwrap()).collect();
            assert_eq!(held.len(), 2, "{name}: a look, a reading kept");
            for statement in &held {
                assert!(!statement.contains("read_to_string(") && !statement.contains("read_dir("), "{name}: a read under the lock: {statement}");
            }
        }
        // `marks_of_in`'s second lock is taken once the state is read.
        let marks = source.split("fn marks_of_in(state: &Path").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(marks.find("let read = pass.read_to_string(state)").unwrap() < marks.find("let mut seen = SEEN.lock()").unwrap());
    }
}
