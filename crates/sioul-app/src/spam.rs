// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's own spam filter in the window (docs/spam-filter.md): what the mail
//! settings say of it, under "Your own spam filter" (`SpamFilter.qml`), its
//! training on demand, "Train now", and this device's own switches: "Train
//! here" and the networks its download may use.
//!
//! Every device trains its own filter and topics (docs/spam-filter.md,
//! "Every device trains its own"): by hand, and by itself once a week while
//! it charges and is idle (`sioul_learn::auto`). Training brings the corpus
//! up to date from every address, then learns (crates/sioul-learn,
//! `train::run`), on a thread of its own at a lower priority, so that the
//! device stays usable while fastText takes its cores. Its progress is said
//! as it goes (`spam_changed`), at most a few times a second; "Stop" stops it
//! at its next step, what was downloaded kept.
//!
//! By itself, on a computer, a job apart (`sioul spam train --by-itself`); on
//! a phone, a thread of the background service's process (`background_step`,
//! from `steps::step`), awake under a wake lock of its own while it runs,
//! its power read from Android (`phone_power`). The guard stops a training
//! past 30 minutes or with the battery above 40 °C and turns this device's
//! training off; the Porch says it once (`card`), and the first training on
//! a device with no table too.
//!
//! Numbers only, never a message: the window shows what `sioul spam status`
//! prints, in your language.
//!
//! After each fetch, on every device (the window's watchers, a phone's
//! background step), what the filter judges as you chose "Move to spam" for
//! goes into the account's Junk folder on the server, and what it judges as
//! you chose "Flag only" for is written in this device's log of its flags,
//! which the training reads (`after_fetch`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, say, tr};
use serde::Serialize;
use sioul_core::config::Account;
use sioul_core::porch::{self, Lane, Reason};
use sioul_core::spam::table::{self, Table};
use sioul_core::spam::{Action, Class};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Mail just fetched into an account's inbox (`new`; nothing on its first
/// fetch, which brings two weeks of it, nor what was there before), judged as
/// the Porch judges it, protections first: what your own filter judges, of a
/// class you chose "Move to spam" for, goes into the account's Junk folder on
/// the server, as the Junk button does but without a keyword nor a label,
/// unless it is proven mail from someone you deal with (`spam::vouched`),
/// only flagged then, or you read it already (on any device: the review of
/// phone-sorts, S3; the filters leave read mail too); of a class you chose
/// "Flag only" for, it stays where it is. Each move and each flag goes into
/// this device's logs of what the filter did: the Porch lists them among
/// its catches ("Not spam" brings one back), and the training learns from
/// them until you say otherwise. A move that fails (the connection lost on
/// mobile data) is tried again at the next fetches, three times within two
/// days (`Retry`, the review's S1 a), on this device whether it still sorts
/// or not: no other device sorts that message again. It reaches the server:
/// never on the window's thread, nor inside a watcher's own. How many moved.
pub(crate) fn after_fetch(account: &Account, new: &[PathBuf], first: bool) -> usize {
    if first {
        return 0;
    }
    let path = Retry::path();
    let now = jiff::Timestamp::now().as_second();
    let again = Retry::due(&Retry::load(&path), &account.id, now, |f| crate::files::metadata(f).is_ok());
    if new.is_empty() && again.is_empty() {
        return 0;
    }
    let config = crate::backend::load_config();
    let filter = sioul_core::spam::Filter::of(&config);
    // Nothing judged without a table, nor when nothing is done with any class.
    if filter.actions.idle() || !filter.table.present() {
        return 0;
    }
    let files: Vec<PathBuf> = again.iter().filter(|f| !new.contains(f)).cloned().chain(new.iter().cloned()).collect();
    let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    let store = config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(&config));
    let known = porch::KnownSenders::load(&config.known_senders_path());
    let senders = porch::Senders::load(&config);
    let judged = porch::judge(&files, &config.mail_sources(), store.as_ref(), &known, &senders, now);
    // Never moved by a filter: proven mail from someone you deal with (`spam::vouched`,
    // part 2 of 4 November 2026). Your filter flags it where it is, at most.
    let proven = |file: &PathBuf| judged.iter().any(|t| t.card.path.as_ref() == Some(file) && sioul_core::spam::vouched::vouched_now(&t.card, t.trust));
    let (kept, to_move): (Vec<_>, Vec<_>) = chosen(&judged, &filter, Action::Move).into_iter().partition(|(file, _)| proven(file));
    // Flagged where it is: written here only, nothing changes on the server; what came now only, never twice.
    for (file, class) in chosen(&judged, &filter, Action::Flag).into_iter().chain(kept).filter(|(file, _)| new.contains(file)) {
        if let Err(e) = sioul_sync::mailbox::flagged(account, &file, class) {
            eprintln!("sioul: spam: an account: {e:?}");
        }
    }
    // Never mail you read already: you saw it where it is (S3).
    let to_move: Vec<(PathBuf, sioul_core::spam::Class)> = to_move.into_iter().filter(|(file, _)| movable(file)).collect();
    let mut failed: Vec<PathBuf> = Vec::new();
    let moved = match sioul_sync::secret::password(account) {
        // The round's moves through one connection (L2 of the second review of phone-sorts), each one's result its own.
        Ok(password) => {
            let acts: Vec<(PathBuf, sioul_sync::mailbox::Action)> = to_move.iter().map(|(file, class)| (file.clone(), sioul_sync::mailbox::Action::Filtered(*class))).collect();
            let done = if acts.is_empty() { Vec::new() } else { sioul_sync::mailbox::act_each(account, &password, &acts) };
            acts.iter()
                .zip(done)
                .filter(|((file, _), result)| match result {
                    Ok(_) => true,
                    Err(e) => {
                        eprintln!("sioul: spam: an account: {e:?}");
                        failed.push(file.clone());
                        false
                    }
                })
                .count()
        }
        Err(_) => {
            failed.extend(to_move.iter().map(|(file, _)| file.clone()));
            0
        }
    };
    if !(again.is_empty() && failed.is_empty())
        && let Err(e) = Retry::note(&path, &account.id, &again, &failed, now)
    {
        eprintln!("sioul: spam: an account: {e}");
    }
    moved
}

/// Whether your spam filter may move a message into the Junk folder: not
/// once it is read, here or in any mail program (its file's flags), as your
/// filters leave read mail (S3 of the review of phone-sorts). Pure.
fn movable(file: &std::path::Path) -> bool {
    !sioul_core::maildir::flags_of(file).contains('S')
}

/// A move of your spam filter that failed, tried again (S1 a): the
/// message's file, its account, how many tries, since when. This device's
/// own, `$XDG_STATE_HOME/sioul/spam/retry.toml`, under its lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
struct Retry {
    account: String,
    file: PathBuf,
    tries: u32,
    since: i64,
}

/// The file of `Retry`.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
struct Retries {
    #[serde(default)]
    retry: Vec<Retry>,
}

impl Retry {
    /// Three tries in all, within two days.
    const TRIES: u32 = 3;
    const FOR: i64 = 2 * 86_400;

    fn path() -> PathBuf {
        sioul_core::config::state_dir().join("spam").join("retry.toml")
    }

    fn load(path: &std::path::Path) -> Vec<Retry> {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str::<Retries>(&t).ok()).map(|r| r.retry).unwrap_or_default()
    }

    /// The files of `account` to try again now: still kept here (`present`), within two days. Pure.
    fn due(list: &[Retry], account: &str, now: i64, present: impl Fn(&PathBuf) -> bool) -> Vec<PathBuf> {
        list.iter().filter(|r| r.account == account && now - r.since < Retry::FOR && present(&r.file)).map(|r| r.file.clone()).collect()
    }

    /// The list once `tried` (this account's retries) and the moves that
    /// `failed` now are counted: a retry that failed again counted once
    /// more, a new failure noted, what went or is no longer chosen dropped,
    /// what is past its three tries or its two days dropped. Pure.
    fn counted(list: Vec<Retry>, account: &str, tried: &[PathBuf], failed: &[PathBuf], now: i64) -> Vec<Retry> {
        let mut out: Vec<Retry> = Vec::new();
        for r in list {
            let mine = r.account == account;
            if mine && tried.contains(&r.file) {
                if failed.contains(&r.file) {
                    out.push(Retry { tries: r.tries + 1, ..r });
                }
            } else if !(mine && failed.contains(&r.file)) {
                out.push(r);
            }
        }
        for file in failed {
            if !out.iter().any(|r| r.account == account && r.file == *file) {
                out.push(Retry { account: account.to_string(), file: file.clone(), tries: 1, since: now });
            }
        }
        out.retain(|r| r.tries < Retry::TRIES && now - r.since < Retry::FOR);
        out
    }

    /// `counted`, written under the file's lock.
    fn note(path: &std::path::Path, account: &str, tried: &[PathBuf], failed: &[PathBuf], now: i64) -> Result<(), String> {
        Retry::rewrite(path, |list| Retry::counted(list, account, tried, failed, now))
    }

    /// Where forged mail held for want of the other devices' words waits
    /// (`forged_held_after_fetch`, M1 of the second review of phone-sorts):
    /// a list of the same shape, apart.
    fn held_path() -> PathBuf {
        sioul_core::config::state_dir().join("spam").join("forged-held.toml")
    }

    /// The list once forged mail of `account` that would move is `held`
    /// because the other devices' words could not be read: a new one noted
    /// from now, one held already kept as it was (its two days counting from
    /// when it was first held); not a try, the message having done nothing
    /// wrong. Pure.
    fn held(list: Vec<Retry>, account: &str, held: &[PathBuf], now: i64) -> Vec<Retry> {
        let mut out = list;
        for file in held {
            if !out.iter().any(|r| r.account == account && r.file == *file) {
                out.push(Retry { account: account.to_string(), file: file.clone(), tries: 0, since: now });
            }
        }
        out.retain(|r| now - r.since < Retry::FOR);
        out
    }

    /// The list read, changed by `change` and written, under the file's lock.
    fn rewrite(path: &std::path::Path, change: impl FnOnce(Vec<Retry>) -> Vec<Retry>) -> Result<(), String> {
        sioul_core::filelock::with_lock(path, || {
            let list = change(Retry::load(path));
            let text = toml::to_string(&Retries { retry: list }).map_err(|e| e.to_string())?;
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            crate::files::write(path, text).map_err(|e| e.to_string())
        })
    }
}

/// Forged mail after a round of the sorting (`sorting::after_fetch`): what
/// it sorts now (`new`) and what was held here before, offered to
/// `forged_after_fetch` together (M1 of the second review of phone-sorts).
/// What would move but stays because the other devices' words could not be
/// read (a failed or slow exchange on mobile data), or whose move failed, is
/// held on this device and offered again at its next rounds within two days,
/// three moves tried at most, whether it still sorts the account or not, as
/// `Retry` does for your spam filter's moves: the round's mark passes over
/// it, and no other device would look at it again. Nothing held, nothing
/// new: nothing asked, the other devices' words not even read. Held for want
/// of the words, the window says so in its status line
/// (`ForgedFetched::moved_or_said`, third review, 9).
pub(crate) fn forged_held_after_fetch(account: &Account, new: &[PathBuf], read_words: impl FnOnce() -> bool) -> ForgedFetched {
    forged_held_with(account, new, read_words, |files, ask| forged_after_fetch(account, files, false, ask))
}

/// `forged_held_after_fetch`, the mail offered to `offer` (`forged_after_fetch`
/// on what it is given, asking the words through what it is given).
fn forged_held_with(account: &Account, new: &[PathBuf], read_words: impl FnOnce() -> bool, offer: impl FnOnce(&[PathBuf], &mut dyn FnMut() -> bool) -> ForgedFetched) -> ForgedFetched {
    let path = Retry::held_path();
    let now = jiff::Timestamp::now().as_second();
    let before = Retry::due(&Retry::load(&path), &account.id, now, |f| crate::files::metadata(f).is_ok());
    let files: Vec<PathBuf> = before.iter().filter(|f| !new.contains(f)).cloned().chain(new.iter().cloned()).collect();
    if files.is_empty() {
        return ForgedFetched::default();
    }
    // Whether the words were asked (something would move), and read.
    let asked: std::cell::Cell<Option<bool>> = std::cell::Cell::new(None);
    let mut read_words = Some(read_words);
    let mut ask = || {
        let read = read_words.take().is_some_and(|read_words| read_words());
        asked.set(Some(read));
        read
    };
    let fetched = offer(&files, &mut ask);
    // What would still move now: held for want of the words, or its move failed (planned still, not noted as moved).
    let still = || forged_planned(account, &sioul_sync::mailbox::folders(&account.id), &files).into_iter().map(|p| p.file).collect::<Vec<PathBuf>>();
    let noted = match asked.get() {
        Some(false) => {
            let held = still();
            Retry::rewrite(&path, |list| Retry::held(list, &account.id, &held, now))
        }
        Some(true) => {
            let failed = still();
            Retry::rewrite(&path, |list| Retry::counted(list, &account.id, &before, &failed, now))
        }
        // Nothing would move (moved since, said genuine, the switch off): what was held goes.
        None if !before.is_empty() => Retry::rewrite(&path, |list| Retry::counted(list, &account.id, &before, &[], now)),
        None => Ok(()),
    };
    if let Err(e) = noted {
        eprintln!("sioul: forged mail: an account: {e}");
    }
    fetched
}

/// Forged mail just fetched into the inbox of `account` (`new`), moved into
/// the account's folder for it when the account says so
/// (`forged::moves_by_itself`: `Account::forged_move`, off by default;
/// docs/porch.md, "Forged mail"), as your filter's moves go, through the move
/// journal; never at an account's first sync, nor on a device your words do
/// not reach (`words_travel`). What it moves is planned by `forged::plan` (a
/// borrowed identity only, never a list's mail, a reply to yours, nor what
/// moved before), noted in this device's list of moves (`forged::Moves`) and
/// in the log every device reads (`mailbox::note_forged_moves`). What was
/// moved before, here or elsewhere, never moves again, and its copies found
/// outside the folder say nothing of it: only your own act says genuine
/// (review of the second build, SF1). Before anything moves, every device's
/// latest words are read (`read_words`: the window asks an exchange and
/// waits for it, the background step's was waited for), and the mail judged
/// again on them: what you said genuine elsewhere never moves; unread,
/// nothing moves (SF3). Returns what moved, for the window's line with Undo
/// (`backend::sort_on_server`).
pub(crate) fn forged_after_fetch(account: &Account, new: &[PathBuf], first: bool, read_words: impl FnOnce() -> bool) -> ForgedFetched {
    if first || new.is_empty() {
        return ForgedFetched::default();
    }
    forged_after_fetch_with(account, new, words_travel(&crate::backend::load_config()), read_words)
}

/// What a fetch did with forged mail (`forged_after_fetch`): what moved, for
/// the window's line with Undo; and whether forged mail stayed where it
/// arrived because the other devices' words could not be read, which the
/// window says (third review, 9): such a message is held on the device that
/// sorts and offered again at its next rounds (`forged_held_after_fetch`),
/// and moves at once on your word.
#[derive(Debug, Default)]
pub(crate) struct ForgedFetched {
    pub(crate) moved: Vec<sioul_core::forged::Moved>,
    pub(crate) unread: bool,
}

impl ForgedFetched {
    /// What moved; forged mail left where it arrived because the other
    /// devices' words could not be read, said in the status line (third
    /// review, 9).
    pub(crate) fn moved_or_said(self, qt: &QtThread) -> Vec<sioul_core::forged::Moved> {
        if self.unread {
            crate::backend::set_status(qt, tr().text("forged-words-unread", None));
        }
        self.moved
    }
}

/// `forged_after_fetch` after a fetch that was not the account's first,
/// whether every device's words reach this one being `travel`.
fn forged_after_fetch_with(account: &Account, new: &[PathBuf], travel: bool, read_words: impl FnOnce() -> bool) -> ForgedFetched {
    use sioul_core::forged;
    let (account, folder, planned) = match forged_plan_after_words(account, new, travel, read_words) {
        AfterWords::Nothing => return ForgedFetched::default(),
        AfterWords::Unread => {
            eprintln!("sioul: forged mail: an account: the other devices' words could not be read now; nothing moves");
            return ForgedFetched { moved: Vec::new(), unread: true };
        }
        AfterWords::Moves { account, folder, planned } => (account, folder, planned),
    };
    let Ok(password) = sioul_sync::secret::password(&account) else { return ForgedFetched::default() };
    let files: Vec<PathBuf> = planned.iter().map(|p| p.file.clone()).collect();
    let ids: Vec<Option<String>> = files.iter().map(|f| sioul_core::spam::labels::message_id_of(f)).collect();
    let acted = sioul_sync::mailbox::act_many_told(&account, &password, &files, &[], &sioul_sync::mailbox::Action::Move(folder.clone()));
    if let Some(e) = &acted.problem {
        eprintln!("sioul: forged mail: an account: {e:?}");
    }
    // What moved before a refusal is kept too: it can be undone, and never moves again.
    let moved = forged::moved(&planned, &ids, &acted.done, &acted.moved, jiff::Timestamp::now().as_second(), false);
    if !moved.is_empty() {
        let moves = forged::Moves { path: forged::Moves::default_path() };
        if let Err(e) = moves.note(&moved) {
            eprintln!("sioul: forged mail: {}: {e}", sioul_core::logline::file(&moves.path));
        }
        let lines: Vec<(String, Option<String>)> = moved.iter().map(|m| (m.from.clone(), m.message_id.clone())).collect();
        if let Err(e) = sioul_sync::mailbox::note_forged_moves(&account, &lines, &folder) {
            eprintln!("sioul: forged mail: an account: {e:?}");
        }
    }
    ForgedFetched { moved, unread: false }
}

/// What forged mail of a fetch comes to once the other devices' words are read.
#[derive(Debug)]
enum AfterWords {
    /// Nothing moves: the switch off, no folder, the words not travelling, nothing planned.
    Nothing,
    /// Something would move, but the other devices' words could not be read: nothing moves.
    Unread,
    /// What moves, into which folder, of the account as it is now.
    Moves { account: Account, folder: String, planned: Vec<sioul_core::forged::Planned> },
}

/// What of `new` moves into the folder for forged mail of `account`: first
/// as things stand (nothing planned, nothing asked); then, once every
/// device's latest words are read (`read_words`), judged again on them
/// (`labels::look_again`: a word just come counts at once), the account read
/// again as the exchange left it, its switch and its folder checked again
/// (third review, 5): what you said genuine elsewhere, or a switch turned off
/// there, moves nothing (review of the second build, SF3; third review, 7).
fn forged_plan_after_words(account: &Account, new: &[PathBuf], travel: bool, read_words: impl FnOnce() -> bool) -> AfterWords {
    use sioul_core::forged;
    let folders = sioul_sync::mailbox::folders(&account.id);
    // Only marked until the account's switch says to move it (`Account::forged_move`, off by default).
    if forged::moves_by_itself(account, &folders, travel).is_none() || forged_planned(account, &folders, new).is_empty() {
        return AfterWords::Nothing;
    }
    if !read_words() {
        return AfterWords::Unread;
    }
    sioul_core::spam::labels::look_again();
    let config = crate::backend::load_config();
    let Some(account) = config.account(&account.id).filter(|a| a.syncs()).cloned() else { return AfterWords::Nothing };
    let folders = sioul_sync::mailbox::folders(&account.id);
    let Some(folder) = forged::moves_by_itself(&account, &folders, travel).map(str::to_string) else { return AfterWords::Nothing };
    let planned = forged_planned(&account, &folders, new);
    if planned.is_empty() { AfterWords::Nothing } else { AfterWords::Moves { account, folder, planned } }
}

/// Your words settled by every device's lines of what "It is genuine" and
/// "It is forged" did (`forged::settle_vouches`; third review, 2), after an
/// exchange that brought label logs or settings: a domain one device let
/// pass and another said forged since, before either heard of the other,
/// leaves your words on every device. Quiet: said on standard error.
pub(crate) fn settle_vouches() {
    let config = crate::backend::load_config();
    let vouches = sioul_core::spam::labels::read_vouches_in(&sioul_core::spam::labels::state());
    match sioul_core::forged::settle_vouches(&crate::backend::config_path(), &config, &vouches) {
        Ok(out) if !out.is_empty() => eprintln!("sioul: forged mail: {} domain(s) no longer pass for an identity, as said last on another device", out.len()),
        Ok(_) => {}
        Err(e) => eprintln!("sioul: forged mail: {e}"),
    }
}

/// Forged mail this device moved into the folder for forged mail of
/// `account` that you said since is genuine, on another device: moved back
/// where it came from (`forged::back_on_your_word`; third review, 6), your
/// word kept as it is, no other written. After each fetch, the window's and
/// the phone's, whatever the account's switch says: the move was this
/// device's, and so is its undoing; `plan` never moves it again. Returns how
/// many went back.
pub(crate) fn forged_bring_back(account: &Account) -> usize {
    let folders = sioul_sync::mailbox::folders(&account.id);
    let Some(forged) = folders.iter().find(|f| f.role == sioul_core::folders::Role::Forged && !f.local.is_empty()) else { return 0 };
    let own = sioul_sync::mailbox::own_forged_moves(account);
    if own.is_empty() {
        return 0;
    }
    let dir = account.maildir_path().join(&forged.local);
    let cards: Vec<sioul_core::card::Card> = ["new", "cur"]
        .iter()
        .flat_map(|sub| crate::files::read_dir(dir.join(sub)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()))
        .filter_map(|path| sioul_core::maildir::read_one(&path))
        .map(|mut card| {
            card.account = Some(account.id.clone());
            card
        })
        .collect();
    let back = sioul_core::forged::back_on_your_word(&own, &cards, sioul_core::spam::labels::said_ham);
    if back.is_empty() {
        return 0;
    }
    let Ok(password) = sioul_sync::secret::password(account) else { return 0 };
    let mut by_folder: std::collections::BTreeMap<String, Vec<PathBuf>> = std::collections::BTreeMap::new();
    for (file, from) in back {
        by_folder.entry(from).or_default().push(file);
    }
    let mut went = 0;
    for (from, files) in by_folder {
        let acted = sioul_sync::mailbox::act_many_told(account, &password, &files, &[], &sioul_sync::mailbox::Action::Move(from));
        went += acted.done.len();
        if let Some(e) = acted.problem {
            eprintln!("sioul: forged mail: an account: {e:?}");
        }
    }
    went
}

/// What of `new`, among the inbox of `account` whose folders are `folders`,
/// moves into its folder for forged mail as the Porch judges it now
/// (`forged::plan`); your Sent folders and every device's moves read only
/// when some of it is forged (`forged::plan_lazily`).
fn forged_planned(account: &Account, folders: &[sioul_core::folders::Folder], new: &[PathBuf]) -> Vec<sioul_core::forged::Planned> {
    use sioul_core::forged;
    let config = crate::backend::load_config();
    let sources = config.mail_sources();
    let known = porch::KnownSenders::load(&config.known_senders_path());
    let senders = porch::Senders::load(&config);
    let judged = porch::judge(new, &sources, None, &known, &senders, jiff::Timestamp::now().as_second());
    forged::plan_lazily(&account.id, &account.maildir_path(), folders, &judged, || {
        forged::Remembered::of(porch::sent_ids(&sources), &sioul_core::spam::labels::read_forged_moves_in(&sioul_core::spam::labels::state()), &account.id)
    }, &sioul_core::words::Words::of(&config).brands)
}

/// Whether every device's words reach this one, so that forged mail may
/// move here by itself (`forged::moves_by_itself`): sharing off (this
/// device alone), or on, its key read, with the part "Spam filter", whose
/// logs carry what you said and what moved (review of the second build,
/// SF3), shared by every other device too, one whose Sioul does not say
/// counting as sharing it (`devices::all_share`, third review, 4). A device
/// that shares the settings, the switch among them, but not that part, or
/// whose phone keeps its words, only marks forged mail.
pub(crate) fn words_travel(config: &sioul_core::config::Config) -> bool {
    if !crate::share::configured() {
        return true;
    }
    let others = || crate::devices::entries().is_some_and(|(own, entries)| sioul_sync::devices::all_share(&entries, &own, "spam"));
    crate::share::on() && crate::share::here().shares("spam", config) && others()
}

/// Undo of what a fetch moved into the folder for forged mail (`moved`, of
/// `account`): each found again (`forged::locate`) goes back into the
/// inbox, your word that it is genuine (`mailbox::Action::Genuine`), so that
/// no device moves it again; its line taken out of this device's list.
/// What went wrong, else "".
pub(crate) fn forged_back(account: &Account, moved: &[sioul_core::forged::Moved]) -> String {
    let folders = sioul_sync::mailbox::folders(&account.id);
    let root = account.maildir_path();
    let located: Vec<(PathBuf, PathBuf)> = moved.iter().filter_map(|m| Some((m.file.clone(), sioul_core::forged::locate(&root, &folders, m)?))).collect();
    let files: Vec<PathBuf> = located.iter().map(|(_, now)| now.clone()).collect();
    if files.len() < moved.len() {
        return tr().text("forged-undo-not-here", None);
    }
    let acted = match sioul_sync::secret::password(account) {
        Ok(password) => sioul_sync::mailbox::act_many_told(account, &password, &files, &[], &sioul_sync::mailbox::Action::Genuine),
        Err(e) => return e.sentence(tr(), &account.id),
    };
    // What the server refused keeps its line: it can still be moved back.
    let moves = sioul_core::forged::Moves { path: sioul_core::forged::Moves::default_path() };
    let _ = moves.forget(&located.iter().filter(|(_, now)| acted.done.contains(now)).map(|(kept, _)| kept.clone()).collect::<Vec<_>>());
    acted.problem.map_or_else(String::new, |e| e.sentence(tr(), &account.id))
}

/// Among messages judged, those whose class you chose `action` for (move
/// them into a Junk folder, or flag them where they are): among the filter's
/// catches by its verdict, and not moved yet.
fn chosen(judged: &[porch::Triaged], filter: &sioul_core::spam::Filter, action: Action) -> Vec<(PathBuf, Class)> {
    judged
        .iter()
        .filter(|t| t.lane == Lane::Review && !t.reasons.contains(&Reason::MovedToJunk))
        .filter_map(|t| {
            let (class, _) = t.reasons.iter().find_map(Reason::learned)?;
            (filter.actions.of(class) == action).then_some((t.card.path.clone()?, class))
        })
        .collect()
}

/// What the settings show of the filter, every line said already (`SpamFilter.qml`).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Status {
    /// This device trains: every device does, phones included.
    trains: bool,
    /// Under Train now: what it downloads, from which addresses (Microsoft's
    /// among them: pressing it is the consent its terms ask, docs/microsoft.md),
    /// and the work or school Microsoft addresses it never learns from.
    train_about: String,
    /// The addresses that sentence names: what pressing Train now consents
    /// to, given back by the press (`train`, `sioul_learn::consent`).
    train_named: Vec<String>,
    /// The table in use: where it comes from, when, from what; else that there is none.
    table: String,
    /// What that table measured on the newest of your mail, at the spam threshold then; "" without numbers.
    measured: String,
    /// The newest table, which this Sioul cannot use, and why; "" when none was refused.
    refused: String,
    /// A training running.
    running: bool,
    /// Asked to stop: it stops at its next step.
    stopping: bool,
    /// What it does now, said; "" when none runs.
    progress: String,
    /// How far in that step, from 0 to 1; below 0 when it cannot be told (fastText says nothing until done).
    fraction: f64,
    /// How the last run here ended when it made no table: stopped, too few messages, the disk.
    ended: String,
    /// "Train here" (`[spam] train_here`, this device's own, on unless said).
    by_itself: bool,
    /// The switch can be changed here: always, each device its own.
    by_itself_here: bool,
    /// Under the switch: what its last run here did, or that the guard stopped one too long; "" for nothing yet.
    by_itself_line: String,
    /// The download kept to Wi-Fi or unmetered networks (`[spam] train_network`), this device's own.
    unmetered: bool,
    /// The last training here (`trained.toml`): what it did, then its numbers.
    last: Vec<String>,
    /// The corpus: what it holds, the last download, the room left, addresses it could not read.
    corpus: Vec<String>,
    /// Outside training material: what each source holds (`sioul spam import`).
    outside: Vec<String>,
}

/// The filter's state for the settings, as JSON.
pub(crate) fn status() -> String {
    serde_json::to_string(&status_now()).unwrap_or_default()
}

fn status_now() -> Status {
    let mut status = Status { trains: true, fraction: -1.0, ..Status::default() };
    (status.train_about, status.train_named) = train_about(&crate::backend::load_config());
    let (table, measured, refused) = table_lines(&sioul_core::spam::table_path(), status.trains);
    (status.table, status.measured, status.refused) = (table, measured, refused);
    training::fill(&mut status);
    status
}

/// What Train now downloads from, named: every address whose mail Sioul
/// fetches but a work or school Microsoft one (`sioul_learn::consent::named`),
/// with, when a Microsoft address syncs, what the press means for it, and
/// the work or school ones it never learns from. The sentence, and the
/// addresses it names.
fn train_about(config: &sioul_core::config::Config) -> (String, Vec<String>) {
    use sioul_learn::consent;
    let named = consent::named(config);
    let shown = if named.is_empty() { tr().text("spam-app-no-address", None) } else { named.join(", ") };
    let mut about = say("spam-app-train-about", &[("addresses", shown)]);
    if config.accounts.iter().any(|a| a.syncs() && a.is_microsoft()) {
        about = format!("{about} {}", tr().text("spam-app-train-microsoft", None));
    }
    let work = consent::work(config);
    if !work.is_empty() {
        about = format!("{about} {}", say("spam-app-train-work", &[("addresses", work.join(", "))]));
    }
    (about, named)
}

/// "Train now": your consent kept for the addresses its sentence named
/// (`named`), then the corpus brought up to date and a training, on a
/// thread of its own; `spam_changed` says how it goes. Why it did not start, else "".
pub(crate) fn train(qt: QtThread, shared: Arc<Shared>, named: Vec<String>) -> String {
    training::start(qt, shared, named)
}

/// The training running stops at its next step.
pub(crate) fn stop(qt: QtThread) {
    training::stop(qt);
}

/// The window's minute, on a computer: training by itself when everything
/// allows it (`sioul_learn::auto`), as a job apart (`sioul spam train
/// --by-itself`); the settings said again while one runs or just ended.
/// Never a notification. Off the window's thread: it may ask the system. On
/// a phone the background service does it (`background_step`): the window's
/// process ends with the window.
pub(crate) fn by_itself(hours: &crate::hours::Hours, qt: QtThread) {
    #[cfg(not(target_os = "android"))]
    training::by_itself(hours, qt);
    #[cfg(target_os = "android")]
    drop((hours, qt));
}

/// A phone's background step (`steps::step`): training by itself, in this
/// process (the service's), when everything allows it; nothing waits for it.
#[cfg(target_os = "android")]
pub(crate) fn background_step(hours: &crate::hours::Hours) {
    training::on_phone(hours);
}

/// What the phone says of itself for the training by itself (Android's
/// battery, power saver, screen and network: `StepService`'s "learn-power"):
/// plugged in, saving power, its screen off (idle), the network metered (as
/// Android's network capabilities say: unsaid, unknown), the battery's
/// temperature in tenths of a degree. Nothing said, nothing known.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn phone_power() -> sioul_sync::power::Power {
    power_of(&crate::steps::java("learn-power", "{}"))
}

/// `phone_power`, from Java's answer.
fn power_of(said: &serde_json::Value) -> sioul_sync::power::Power {
    let flag = |key: &str| said.get(key).and_then(serde_json::Value::as_bool);
    sioul_sync::power::Power {
        on_mains: flag("plugged"),
        power_saver: flag("saver"),
        idle: flag("interactive").map(|on| !on),
        metered: flag("metered"),
        battery_tenths: said.get("temperature").and_then(serde_json::Value::as_i64).and_then(|t| i32::try_from(t).ok()),
    }
}

/// The Porch's word on this device's training (`sioul_learn::auto::Notice`),
/// said once until put away: the first training running, then how long it
/// took; or the guard that stopped a training too long, with "Try again"
/// while its mark stands. Heat is never said. {text, guarded}, as JSON; ""
/// when there is nothing to say.
pub(crate) fn card() -> String {
    use sioul_learn::auto::{Guard, Halt, Notice, NoticeKind};
    let dirs = sioul_learn::Dirs::standard();
    let running = sioul_learn::auto::a_job_runs(&dirs) || training::running();
    let Some(notice) = Notice::shown(&dirs, running) else { return String::new() };
    let text = match notice.kind {
        NoticeKind::FirstRunning => tr().text("spam-app-first-running", None),
        NoticeKind::FirstDone => say("spam-app-first-done", &[("minutes", minutes_of(notice.seconds))]),
        NoticeKind::Guarded(Halt::Long) => say("spam-app-guard-long", &[("when", when(notice.at))]),
        NoticeKind::Guarded(_) => return String::new(),
    };
    let guarded = matches!(notice.kind, NoticeKind::Guarded(_)) && Guard::load(&dirs).is_some();
    serde_json::json!({ "text": text, "guarded": guarded }).to_string()
}

/// The Porch's card put away; with `again` ("Try again"), the guard's mark
/// gone first: you asked, the next chance trains (`auto::Guard::clear`).
/// What went wrong, else "".
pub(crate) fn card_away(hours: &crate::hours::Hours, again: bool) -> String {
    let dirs = sioul_learn::Dirs::standard();
    if again {
        sioul_learn::auto::Guard::clear(&dirs);
        crate::devices::learns_now(hours);
    }
    sioul_learn::auto::Notice::put_away(&dirs).err().unwrap_or_default()
}

/// What this device's entry says of the tables (`sioul_sync::share::LEARNS_HERE`
/// while it learns: its switch on, a table it made itself in use, the guard's
/// mark not standing; else `KEEPS_TABLES`, and the tables travel to it).
pub(crate) fn learns_level() -> u32 {
    let config = crate::backend::load_config();
    let learns = sioul_learn::auto::learns(&sioul_learn::Dirs::standard(), &sioul_core::topics::judging::table_path(), &config.spam, &sioul_sync::lease::host_name());
    if learns { sioul_sync::share::LEARNS_HERE } else { sioul_sync::share::KEEPS_TABLES }
}

/// "Train here" changed (`backend::change_setting`): turned off, a training
/// by itself under way here stops (a computer's job, a phone's background
/// step: `auto::ask_stop`); turned on, the guard's mark goes (you asked).
/// What the entry tells the others is said again either way.
pub(crate) fn train_here_turned(hours: &crate::hours::Hours, on: bool) {
    let dirs = sioul_learn::Dirs::standard();
    if on {
        sioul_learn::auto::Guard::clear(&dirs);
    } else {
        sioul_learn::auto::ask_stop(&dirs);
    }
    crate::devices::learns_now(hours);
}

/// A duration in whole minutes, one at least: "5".
fn minutes_of(seconds: u64) -> String {
    seconds.div_ceil(60).max(1).to_string()
}

/// The table's lines, kept while its file and the one before stay as they
/// are: the settings ask often while a training runs, and it is two megabytes.
fn table_lines(path: &Path, trains: bool) -> (String, String, String) {
    type Said = Option<(Vec<Option<(u64, std::time::SystemTime)>>, (String, String, String))>;
    static SAID: Mutex<Said> = Mutex::new(None);
    let seal = |path: &Path| crate::files::metadata(path).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    let sealed = vec![seal(path), seal(&table::previous(path))];
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((known, lines)) = said.as_ref()
        && *known == sealed
    {
        return lines.clone();
    }
    let lines = read_table_lines(path, trains);
    *said = Some((sealed, lines.clone()));
    lines
}

fn read_table_lines(path: &Path, trains: bool) -> (String, String, String) {
    // The table in use is the Porch's (`Table::cached`): this one, else the
    // one before it when this one is refused.
    let (used, refused) = match Table::read(path) {
        Ok(table) => (Some(table), None),
        Err(why) if path.present() => (Table::read(&table::previous(path)).ok(), Some(why)),
        Err(_) => (None, None),
    };
    let refused = refused.map_or(String::new(), |why| {
        // Another version's tokenizer or header features, or another format: the same version on every device mends it.
        let other_version = ["tokenizer", "header features", "format"].iter().any(|w| why.contains(w));
        let why = tr().text(if other_version { "spam-app-refused-version" } else { "spam-app-refused-damaged" }, None);
        say(if used.is_some() { "spam-app-refused" } else { "spam-app-refused-none" }, &[("why", why)])
    });
    let Some(table) = used else {
        let none = if !refused.is_empty() { String::new() } else { tr().text(if trains { "spam-app-none" } else { "spam-app-none-phone" }, None) };
        return (none, String::new(), refused);
    };
    let meta = &table.meta;
    let here = sioul_sync::lease::host_name();
    let (id, device) = match meta.device.as_str() {
        "" => ("spam-app-table-somewhere", String::new()),
        device if device == here => ("spam-app-table-here", String::new()),
        device => ("spam-app-table", device.to_string()),
    };
    let line = say(id, &[("device", device), ("when", when(meta.trained_at)), ("ham", grouped(meta.ham)), ("spam", grouped(meta.spam))]);
    let metric = |name: &str| meta.metrics.get(name).copied().filter(|v| v.is_finite());
    let measured = match (metric("threshold_spam"), metric("ham_called_spam"), metric("spam_caught")) {
        (Some(threshold), Some(ham), Some(spam)) => say("spam-app-table-numbers", &[("threshold", percent(threshold, 0)), ("ham", percent(ham, 1)), ("spam", percent(spam, 1))]),
        _ => String::new(),
    };
    (line, measured, refused)
}

/// "on Tuesday 6 October at 10:00", in your language.
fn when(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).ok().filter(|_| seconds > 0).map(|t| tr().when(&t.to_zoned(sioul_core::zone::current()))).unwrap_or_default()
}

/// A count with this language's thousands separator: "41,200", "41 200".
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let separator = tr().text("thousands-separator", None);
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&separator);
        }
        out.push(c);
    }
    out
}

/// A share as a percentage, with `places` decimals: "0.4%", "0,4 %".
fn percent(fraction: f64, places: usize) -> String {
    let n = format!("{:.places$}", fraction * 100.0).replace('.', &tr().text("decimal-separator", None));
    say("spam-percent", &[("n", n)])
}

/// The training, on every device.
mod training {
    use super::{Status, grouped, percent, say, tr, when};
    use crate::backend::{QtThread, Shared, load_config};
    use cxx_qt_lib::QString;
    use sioul_learn::consent::Consent;
    use sioul_learn::{Cancel, Dirs, LearnError, Progress, Stage, auto, corpus, train};
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    /// Progress said at most this often (and at each new step).
    const PACE: Duration = Duration::from_millis(300);

    /// The training running, or how the last one ended.
    struct Run {
        /// Some while one runs: what stops it.
        cancel: Option<Cancel>,
        stopping: bool,
        stage: Option<Stage>,
        progress: String,
        fraction: f64,
        ended: String,
        said: Option<Instant>,
    }

    static RUN: Mutex<Run> = Mutex::new(Run { cancel: None, stopping: false, stage: None, progress: String::new(), fraction: -1.0, ended: String::new(), said: None });

    /// The corpus download over every folder: each folder's count as it
    /// comes, and for the addresses not reached yet what the last download
    /// left on their server (`corpus::status`): "N of about M".
    struct Fetch {
        folders: BTreeMap<String, (u64, u64)>,
        left: BTreeMap<String, u64>,
        /// The whole download's size, when the corpus says it before starting.
        overall: Option<u64>,
    }

    impl Fetch {
        fn new(dirs: &Dirs) -> Fetch {
            let left = corpus::status(dirs).accounts.iter().map(|a| (a.id.clone(), a.folders.iter().map(|f| u64::from(f.on_server).saturating_sub(f.recorded)).sum())).collect();
            Fetch { folders: BTreeMap::new(), left, overall: None }
        }

        /// Fetched so far, and about how many in all.
        fn note(&mut self, p: &Progress) -> (u64, u64) {
            if p.detail.is_empty() {
                self.overall = (p.total > 0).then_some(p.total).or(self.overall);
            } else {
                self.folders.insert(p.detail.clone(), (p.done, p.total));
            }
            let done: u64 = self.folders.values().map(|(done, _)| done).sum();
            let seen: u64 = self.folders.values().map(|(_, total)| total).sum();
            let begun = |account: &str| self.folders.keys().any(|place| place.split(" · ").next() == Some(account));
            let rest: u64 = self.left.iter().filter(|(account, _)| !begun(account)).map(|(_, n)| n).sum();
            (done, self.overall.unwrap_or(seen + rest).max(done))
        }
    }

    /// The training's part of the settings: running or not, and what is kept on disk.
    pub(super) fn fill(status: &mut Status) {
        {
            let run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
            status.running = run.cancel.is_some();
            status.stopping = run.stopping;
            if status.running {
                status.progress = run.progress.clone();
                status.fraction = run.fraction;
            }
            status.ended = run.ended.clone();
        }
        let dirs = Dirs::standard();
        // A training by itself under way apart (a computer's job, a phone's
        // background run): running too, with Stop, which reaches it by its
        // stop file (`stop`, `auto::ask_stop`).
        if !status.running
            && let Some(run) = auto::Run::load(&dirs).filter(|r| r.ended.is_none() && (auto::a_job_runs(&dirs) || PHONE.load(Ordering::SeqCst)))
        {
            status.running = true;
            status.stopping = auto::stop_asked(&dirs, &run.job);
            status.progress = say("spam-app-by-itself-running", &[("when", when(run.started))]);
        }
        let config = load_config();
        (status.by_itself, status.unmetered) = (config.spam.trains_here(), config.spam.unmetered_only());
        (status.by_itself_here, status.by_itself_line) = (true, by_itself_line(&dirs, &config.spam));
        if let Some(summary) = train::last(&dirs) {
            status.last = last_lines(&summary);
        }
        status.corpus = corpus_lines(&dirs);
        status.outside = sioul_learn::external::sources(&dirs)
            .iter()
            .map(|source| say("spam-app-outside", &[("source", source.name.clone()), ("ham", grouped(source.counts.ham)), ("spam", grouped(source.counts.spam)), ("first", day(source.counts.first)), ("last", day(source.counts.last))]))
            .collect();
    }

    /// A day, in your language: "20 June 2023".
    fn day(seconds: i64) -> String {
        jiff::Timestamp::from_second(seconds).ok().map(|t| tr().day(t.to_zoned(sioul_core::zone::current()).date())).unwrap_or_default()
    }

    pub(super) fn start(qt: QtThread, shared: Arc<Shared>, named: Vec<String>) -> String {
        // A training apart (by itself, or from the command line) ends on its own: never two at once.
        if auto::a_job_runs(&Dirs::standard()) || PHONE.load(Ordering::SeqCst) {
            return tr().text("spam-app-busy-job", None);
        }
        let cancel = Cancel::new();
        {
            let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
            if run.cancel.is_some() {
                return tr().text("spam-app-busy", None);
            }
            // You asked: the guard's mark, if any, goes (`auto::Guard`).
            auto::Guard::clear(&Dirs::standard());
            *run = Run { cancel: Some(cancel.clone()), stopping: false, stage: None, progress: tr().text("spam-app-starting", None), fraction: -1.0, ended: String::new(), said: None };
        }
        let started = sioul_core::thread_names::try_spawn_named("spam-training", move || {
            lower_priority(10);
            let config = load_config();
            let dirs = Dirs::standard();
            // Held while it trains: the minute of `sioul watch` sees a training runs (`auto::a_job_runs`).
            let _held = window_lock(&dirs);
            let mut fetch = Fetch::new(&dirs);
            // The press: your consent for the addresses named under it, kept before anything is read.
            let here = |a: &sioul_core::config::Account| load_config().every_account().any(|b| b.id == a.id && b.syncs());
            // The download on a network this device allows (a metered one, kept to unmetered ones: the corpus as it is).
            let metered = if cfg!(target_os = "android") { super::phone_power().metered } else { sioul_sync::power::kept_power().and_then(|p| p.metered) };
            let fetching = config.spam.downloads_on(metered);
            let result = Consent::given(&dirs, named).and_then(|_| train::run_with(&config, &dirs, &here, &train::Options::of(&config), fetching, &mut |p: &Progress| moved(&qt, &mut fetch, p), &cancel));
            let ended = match result {
                Ok(_) => String::new(),
                Err(e) => failure(&e),
            };
            {
                let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
                (run.cancel, run.stopping, run.stage, run.ended) = (None, false, None, ended);
                run.progress.clear();
            }
            let status = super::status();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().spam_changed(QString::from(&status)));
            // A new table: the Porch reads it at once, and the entry says this device learns.
            crate::devices::learns_now(&shared.hours);
            crate::backend::show(&qt, &shared);
        });
        match started {
            Ok(_) => String::new(),
            Err(e) => {
                RUN.lock().unwrap_or_else(PoisonError::into_inner).cancel = None;
                say("spam-app-error", &[("detail", e.to_string())])
            }
        }
    }

    pub(super) fn stop(qt: QtThread) {
        {
            let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
            match run.cancel.as_ref() {
                Some(cancel) => {
                    cancel.cancel();
                    run.stopping = true;
                }
                // None in this process: the training by itself under way, a
                // phone's background step's or a computer's job, asked to stop.
                None => {
                    drop(run);
                    if !auto::ask_stop(&Dirs::standard()) {
                        return;
                    }
                }
            }
        }
        let status = super::status();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().spam_changed(QString::from(&status)));
    }

    /// The window's minute (`super::by_itself`): what is known read, the
    /// system asked only when nothing else holds a training back; the run
    /// started apart when everything allows it.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub(super) fn by_itself(hours: &crate::hours::Hours, qt: QtThread) {
        // One look at a time: a minute's may still be asking the system when the next comes.
        static LOOKING: AtomicBool = AtomicBool::new(false);
        if LOOKING.swap(true, Ordering::SeqCst) {
            return;
        }
        let config = load_config();
        let (dirs, now) = (Dirs::standard(), jiff::Timestamp::now().as_second());
        let window_trains = RUN.lock().unwrap_or_else(PoisonError::into_inner).cancel.is_some();
        let focus = sioul_core::timelog::running().is_some();
        let facts = auto::facts(&dirs, &config.spam, window_trains, focus, now, crate::devices::power_now);
        let started = match auto::decide(&facts, now) {
            auto::Decision::Train { fetch } => start_apart(fetch),
            auto::Decision::Wait(_) => false,
        };
        // What the entry tells the others, said again when it changed (a job's table, its guard).
        crate::devices::learns_now(hours);
        // While one runs, or just after it ended: the settings say it.
        let lately = facts.last_run.as_ref().is_some_and(|run| run.ended.is_none_or(|end| now - end < 120));
        if started || lately {
            let status = super::status();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().spam_changed(QString::from(&status)));
        }
        LOOKING.store(false, Ordering::SeqCst);
    }

    /// `sioul spam train --by-itself` (`sioul`, beside this program or on
    /// the PATH): it starts the run as a job apart and leaves at once.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    fn start_apart(fetch: bool) -> bool {
        let Some(sioul) = crate::remind::command() else { return false };
        let mut command = std::process::Command::new(sioul);
        command.arg("--config").arg(crate::backend::config_path()).arg("--language").arg(tr().language());
        command.args(["spam", "train", "--by-itself", "--threads", &auto::threads().to_string()]);
        if !fetch {
            command.arg("--no-fetch");
        }
        command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        command.status().is_ok_and(|status| status.success())
    }

    /// Under the switch: the guard's word while its mark stands, else what
    /// the last run by itself here did; "" before any.
    fn by_itself_line(dirs: &Dirs, spam: &sioul_core::config::SpamSettings) -> String {
        if spam.trains_here()
            && let Some(guard) = auto::Guard::load(dirs)
        {
            return say("spam-app-guard-long", &[("when", when(guard.at))]);
        }
        let Some(run) = auto::Run::load(dirs) else { return String::new() };
        let end = run.ended.unwrap_or(run.started);
        // Just started, its process may not hold its lock yet: running too.
        let just = jiff::Timestamp::now().as_second() - run.started < 60;
        let (id, at) = match run.outcome {
            None if just || auto::a_job_runs(dirs) || PHONE.load(Ordering::SeqCst) => ("spam-app-by-itself-running", run.started),
            Some(auto::Outcome::Replaced) => ("spam-app-by-itself-replaced", end),
            Some(auto::Outcome::Kept) => ("spam-app-by-itself-kept", end),
            Some(auto::Outcome::Waited) => ("spam-app-by-itself-waited", end),
            Some(auto::Outcome::Stopped) => ("spam-app-by-itself-stopped", end),
            Some(auto::Outcome::Failed) | None => ("spam-app-by-itself-failed", end),
        };
        say(id, &[("when", when(at))])
    }

    /// A training runs in this process: the window's, or the phone's by itself.
    pub(super) fn running() -> bool {
        RUN.lock().unwrap_or_else(PoisonError::into_inner).cancel.is_some() || PHONE.load(Ordering::SeqCst)
    }

    /// The phone's training by itself runs in this process (the background service's).
    static PHONE: AtomicBool = AtomicBool::new(false);

    /// On a phone, from the background service's step: the training by itself
    /// when everything allows it (`auto::decide`, the phone's power read from
    /// Android), on a thread of this process: the phone kept awake meanwhile
    /// (`StepService`'s "learn-awake"), the corpus brought up to date and the
    /// filter trained on half the cores, then the topics (one thread); the
    /// guard watched; its end kept (`auto::Run`). Never two at once, here or
    /// in the window's process (`jobs/phone.lock`).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn on_phone(hours: &crate::hours::Hours) {
        if PHONE.swap(true, Ordering::SeqCst) {
            return;
        }
        let config = load_config();
        let (dirs, now) = (Dirs::standard(), jiff::Timestamp::now().as_second());
        // What the entry tells the others, said again when it changed (a table that came, the switch).
        crate::devices::learns_now(hours);
        let focus = sioul_core::timelog::running().is_some();
        let facts = auto::facts(&dirs, &config.spam, false, focus, now, super::phone_power);
        if !matches!(auto::decide(&facts, now), auto::Decision::Train { .. }) {
            PHONE.store(false, Ordering::SeqCst);
            return;
        }
        let hours_kept = hours.clone();
        let started = sioul_core::thread_names::try_spawn_named("spam-by-itself", move || {
            lower_priority(19);
            let _held = lock(&dirs, "phone.lock");
            crate::steps::java("learn-awake", "{\"on\":true}");
            let job = format!("phone-{now}");
            let _ = auto::Run { started: now, job: job.clone(), fetched: true, ended: None, outcome: None }.save(&dirs);
            let outcome = run_here(&config, &dirs, &job, now, super::phone_power);
            let _ = auto::Run::finish(&dirs, &job, outcome, jiff::Timestamp::now().as_second());
            auto::stop_forgotten(&dirs, &job);
            crate::steps::java("learn-awake", "{\"on\":false}");
            PHONE.store(false, Ordering::SeqCst);
            // What the entry tells the others: learning now, or no longer (the guard).
            crate::devices::learns_now(&hours_kept);
        });
        if started.is_err() {
            PHONE.store(false, Ordering::SeqCst);
        }
    }

    /// One training by itself in this process (a phone's), as the job `job`:
    /// the first one said (`auto::begin`), the power and the guard watched
    /// every half minute (`auto::watch_supply`: unplugged, saving power, its
    /// training past 30 minutes, its battery above 40 °C), its stop file
    /// every few tenths of a second (`auto::stop_asked`: Stop in the window,
    /// "Train here" turned off), the spam filter on half the cores, then the
    /// topics (`topics::model::train_here`, one thread, deterministic); its
    /// training waiting, once downloaded, while the guard's mark stands and
    /// the mail did not change a lot (`auto::waits_for_mail`); the guard's
    /// word kept (`auto::guard`); how it ended.
    pub(super) fn run_here(config: &sioul_core::config::Config, dirs: &Dirs, job: &str, now: i64, power: fn() -> sioul_sync::power::Power) -> auto::Outcome {
        let started = Instant::now();
        let first = auto::trainer(dirs, &sioul_sync::lease::host_name()) == auto::Trainer::Nobody;
        auto::begin(dirs, first, now);
        let cancel = Cancel::new();
        let done = Arc::new(AtomicBool::new(false));
        let learning: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
        let halted: Arc<Mutex<Option<auto::Halt>>> = Arc::new(Mutex::new(None));
        let waited = Arc::new(AtomicBool::new(false));
        auto::stop_forgotten(dirs, job);
        let watcher = {
            let (cancel, done, learning, halted) = (cancel.clone(), Arc::clone(&done), Arc::clone(&learning), Arc::clone(&halted));
            let (asked, stop_dirs, job) = (cancel.clone(), dirs.clone(), job.to_string());
            sioul_core::thread_names::try_spawn_named("spam-supply", move || {
                auto::watch_supply(
                    move || {
                        let p = power();
                        sioul_sync::power::Power { on_mains: p.on_mains, power_saver: p.power_saver, battery_tenths: p.battery_tenths, ..sioul_sync::power::Power::default() }
                    },
                    |halt| {
                        *halted.lock().unwrap_or_else(PoisonError::into_inner) = Some(halt);
                        cancel.cancel();
                    },
                    || {
                        // Asked to stop (`auto::ask_stop`): looked at whenever the watch looks at its end.
                        if !asked.cancelled() && auto::stop_asked(&stop_dirs, &job) {
                            asked.cancel();
                        }
                        done.load(Ordering::Relaxed)
                    },
                    || learning.lock().unwrap_or_else(PoisonError::into_inner).map(|at| at.elapsed()),
                    auto::SUPPLY_EVERY,
                );
            })
        };
        let mut progress = |p: &Progress| {
            if !matches!(p.stage, Stage::Corpus | Stage::Verify) {
                let mut learning = learning.lock().unwrap_or_else(PoisonError::into_inner);
                // The download done, the training begins: unless the guard's mark stands and the mail did not change a lot.
                if learning.is_none() && auto::waits_for_mail(dirs) {
                    waited.store(true, Ordering::Relaxed);
                    cancel.cancel();
                }
                learning.get_or_insert_with(Instant::now);
            }
        };
        let here = |a: &sioul_core::config::Account| load_config().every_account().any(|b| b.id == a.id && b.syncs());
        let options = train::Options { threads: auto::threads(), ..train::Options::of(config) };
        let result = train::run_with(config, dirs, &here, &options, true, &mut progress, &cancel);
        let replaced = result.as_ref().is_ok_and(|(_, summary)| summary.replaced);
        // The topics in the same run: what goes wrong there leaves the spam filter's training as it is.
        if result.is_ok() && !cancel.cancelled() {
            let _ = sioul_learn::topics::model::train_here(dirs, config, true, 500, &mut progress, &cancel);
        }
        done.store(true, Ordering::Relaxed);
        if let Ok(watcher) = watcher {
            let _ = watcher.join();
        }
        let at = jiff::Timestamp::now().as_second();
        let halt = *halted.lock().unwrap_or_else(PoisonError::into_inner);
        // The guard: this device no longer counts as learning, said once; heat says nothing.
        if let Some(halt) = halt {
            let _ = auto::guard(dirs, halt, at);
        }
        auto::end(dirs, replaced, started.elapsed().as_secs(), at);
        if waited.load(Ordering::Relaxed) {
            return auto::Outcome::Waited;
        }
        match (&result, replaced) {
            (Ok(_), true) => auto::Outcome::Replaced,
            (Ok(_), false) => auto::Outcome::Kept,
            (Err(_), _) if halt.is_some() || cancel.cancelled() => auto::Outcome::Stopped,
            (Err(_), _) => auto::Outcome::Failed,
        }
    }

    /// A lock of this process's in the jobs' folder (`jobs/<name>`), held
    /// while it trains: the others see a training runs (`auto::a_job_runs`).
    fn lock(dirs: &Dirs, name: &str) -> Option<crate::files::File> {
        let jobs = dirs.state.join("jobs");
        let mut folder = crate::files::DirBuilder::new();
        folder.recursive(true);
        #[cfg(unix)]
        folder.mode(0o700);
        folder.create(&jobs).ok()?;
        let file = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(jobs.join(name)).ok()?;
        file.lock().ok()?;
        Some(file)
    }

    /// The window's own lock while it trains, beside the jobs' (`jobs/window.lock`).
    fn window_lock(dirs: &Dirs) -> Option<crate::files::File> {
        lock(dirs, "window.lock")
    }

    /// A step moved on: said, at most a few times a second, and at each new step.
    fn moved(qt: &QtThread, fetch: &mut Fetch, p: &Progress) {
        let (line, fraction) = match p.stage {
            Stage::Corpus => {
                let (done, total) = fetch.note(p);
                let place = p.detail.clone();
                let line = if total == 0 {
                    say("spam-app-fetching-start", &[("place", place)])
                } else {
                    say("spam-app-fetching", &[("done", grouped(done)), ("total", grouped(total)), ("place", place)])
                };
                (line, if total > 0 { done as f64 / total as f64 } else { -1.0 })
            }
            stage => {
                let name = tr().text(&format!("spam-stage-{}", stage.as_str()), None);
                if p.total > 0 { (say("spam-app-step", &[("stage", name), ("done", grouped(p.done)), ("total", grouped(p.total))]), p.done as f64 / p.total as f64) } else { (name, -1.0) }
            }
        };
        {
            let mut run = RUN.lock().unwrap_or_else(PoisonError::into_inner);
            let new_step = run.stage != Some(p.stage);
            (run.stage, run.progress, run.fraction) = (Some(p.stage), line, fraction);
            if !new_step && run.said.is_some_and(|at| at.elapsed() < PACE) {
                return;
            }
            run.said = Some(Instant::now());
        }
        let status = super::status();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().spam_changed(QString::from(&status)));
    }

    /// Why a run made no table, in a sentence.
    fn failure(e: &LearnError) -> String {
        match e {
            LearnError::Cancelled => tr().text("spam-app-stopped", None),
            LearnError::TooFew { ham, spam } => say("spam-app-too-few", &[("ham", grouped(*ham)), ("spam", grouped(*spam)), ("least", train::Options::default().least_of_each.to_string())]),
            LearnError::Disk(_) => tr().text("spam-app-disk", None),
            LearnError::Fold(_) => tr().text("spam-app-fold", None),
            other => say("spam-app-error", &[("detail", other.to_string())]),
        }
    }

    /// The last training (`trained.toml`): what it did with the table and
    /// why (the two tables compared on the newest messages the one in place
    /// never saw), what the table in use learned from (again from every
    /// message, when it replaced the other), and what the same model learned
    /// from the oldest 80 % measured on the newest 20 %, at the two thresholds.
    fn last_lines(summary: &train::Summary) -> Vec<String> {
        let at = when(summary.trained_at);
        let compared = summary.compared.unwrap_or_default();
        let counted = |id: &str| say(id, &[("when", at.clone()), ("n", grouped(compared.ham + compared.spam)), ("new", compared.new_ham_lost.to_string()), ("old", compared.current_ham_lost.to_string())]);
        let mut lines = vec![match summary.reason.as_str() {
            "no-table" => say("spam-app-last-new", &[("when", at.clone())]),
            "unreadable" => say("spam-app-last-unreadable", &[("when", at.clone())]),
            "nothing-new" => say("spam-app-last-nothing-new", &[("when", at.clone())]),
            "worse" => counted("spam-app-last-kept"),
            _ => counted("spam-app-last-replaced"),
        }];
        if let Some(refit) = &summary.refit {
            lines.push(say("spam-app-refit", &[("n", grouped(refit.ham + refit.spam))]));
        }
        let split = &summary.split;
        let since = jiff::Timestamp::from_second(split.test_from).ok().filter(|_| split.test_from > 0).map(|t| tr().day(t.to_zoned(sioul_core::zone::current()).date())).unwrap_or_default();
        lines.push(say(
            "spam-app-learned",
            &[("ham", grouped(split.train_ham)), ("spam", grouped(split.train_spam)), ("since", since), ("testham", grouped(split.test_ham)), ("testspam", grouped(split.test_spam))],
        ));
        for (at, id) in [(&summary.test.at_spam, "spam-app-at-spam"), (&summary.test.at_unsure, "spam-app-at-unsure")] {
            lines.push(say(
                id,
                &[
                    ("threshold", percent(at.threshold, 0)),
                    ("ham", percent(at.ham_called_spam.fraction(), 1)),
                    ("hamlow", percent(at.ham_called_spam.low, 1)),
                    ("hamhigh", percent(at.ham_called_spam.high, 1)),
                    ("spam", percent(at.spam_caught.fraction(), 1)),
                    ("spamlow", percent(at.spam_caught.low, 1)),
                    ("spamhigh", percent(at.spam_caught.high, 1)),
                ],
            ));
        }
        lines.push(tr().text("spam-intervals", None));
        // Outside material: what it gave, and its baseline on its held-out newest fifth.
        for (source, outside) in &summary.outside {
            lines.push(say(
                "spam-app-outside-learned",
                &[("source", source.clone()), ("trainham", grouped(outside.train_ham)), ("trainspam", grouped(outside.train_spam)), ("heldham", grouped(outside.held_ham)), ("heldspam", grouped(outside.held_spam))],
            ));
            if let Some(baseline) = &outside.baseline {
                let at = &baseline.at_spam;
                lines.push(say(
                    "spam-app-outside-baseline",
                    &[("threshold", percent(at.threshold, 0)), ("ham", percent(at.ham_called_spam.fraction(), 1)), ("spam", percent(at.spam_caught.fraction(), 1)), ("auc", baseline.auc.map_or_else(String::new, |a| format!("{a:.3}").replace('.', &tr().text("decimal-separator", None))))],
                ));
            }
        }
        // Measured at other thresholds than yours now: said, the numbers would differ.
        let (spam, unsure) = load_config().spam.thresholds();
        let moved = |then: f64, now: f32| (then - f64::from(now)).abs() > 0.005;
        if moved(summary.threshold_spam, spam) || moved(summary.threshold_unsure, unsure) {
            lines.push(say("spam-app-thresholds-then", &[("spam", percent(summary.threshold_spam, 0)), ("unsure", percent(summary.threshold_unsure, 0))]));
        }
        lines
    }

    /// What the corpus holds, its last download, the room left, and the addresses it could not read.
    fn corpus_lines(dirs: &Dirs) -> Vec<String> {
        let status = corpus::status(dirs);
        let mut lines = Vec::new();
        let records: u64 = status.accounts.iter().flat_map(|a| a.folders.iter()).map(|f| f.records).sum();
        let bytes: u64 = status.accounts.iter().map(|a| a.bytes).sum();
        if records == 0 {
            lines.push(tr().text("spam-app-corpus-none", None));
        } else {
            let last = status.last_run.map(when).unwrap_or_default();
            lines.push(say("spam-app-corpus", &[("records", grouped(records)), ("accounts", status.accounts.len().to_string()), ("size", grouped(bytes >> 20)), ("when", last)]));
        }
        if let Some(held) = status.held {
            lines.push(say("spam-held", &[("free", grouped(held.free >> 20))]));
        }
        if let Some(free) = corpus::free_space(&dirs.data).or_else(|| corpus::free_space(&sioul_core::config::data_dir())) {
            lines.push(say("spam-app-room", &[("free", format!("{:.1}", free as f64 / f64::from(1u32 << 30)).replace('.', &tr().text("decimal-separator", None)))]));
        }
        for (account, detail) in &status.errors {
            lines.push(say("spam-account-failed", &[("account", account.clone()), ("detail", detail.lines().next().unwrap_or_default().to_string())]));
        }
        lines
    }

    /// The training's thread, and fastText's threads it starts, below the
    /// window's (`nice`: 10 for Train now, 19 by itself on a phone): the
    /// device stays usable while its cores learn. Linux and Android give each
    /// thread its own priority, which the threads it starts take.
    fn lower_priority(nice: i32) {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        // SAFETY: setpriority only reads its arguments; 0 is this thread on Linux and Android.
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, 0, nice);
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        let _ = nice;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn place(detail: &str, done: u64, total: u64) -> Progress {
            Progress { stage: Stage::Corpus, done, total, detail: detail.into() }
        }

        /// "N of about M": each folder's count as it comes, the addresses not
        /// reached yet as the last download left them; the corpus's own
        /// estimate when it gives one; never fewer than what came.
        #[test]
        fn messages_fetched_of_about_all() {
            let mut fetch = Fetch { folders: BTreeMap::new(), left: BTreeMap::from([("home".to_string(), 100), ("work".to_string(), 50)]), overall: None };
            assert_eq!(fetch.note(&place("home · INBOX", 0, 30)), (0, 30 + 50));
            assert_eq!(fetch.note(&place("home · INBOX", 10, 30)), (10, 80));
            assert_eq!(fetch.note(&place("home · Archive", 5, 20)), (15, 100));
            assert_eq!(fetch.note(&place("work · INBOX", 1, 7)), (16, 57));
            // The corpus said how many in all, before its first folder.
            let mut fetch = Fetch { folders: BTreeMap::new(), left: BTreeMap::new(), overall: None };
            assert_eq!(fetch.note(&place("", 0, 400)), (0, 400));
            assert_eq!(fetch.note(&place("home · INBOX", 120, 300)), (120, 400));
            assert_eq!(fetch.note(&place("home · Junk", 300, 300)), (420, 420), "never fewer than what came");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::card::Card;
    use sioul_core::porch::Triaged;
    use sioul_core::spam::{Actions, Filter};

    /// Your spam filter never moves mail you read already, here or in any
    /// mail program (the review of phone-sorts, S3): a message read on a
    /// computer before the phone's round stays where you saw it.
    #[test]
    fn mail_you_read_is_never_moved_into_junk() {
        assert!(movable(std::path::Path::new("/inbox/new/1800000000.U7-12.sioul")));
        assert!(movable(std::path::Path::new("/inbox/cur/1800000000.U7-12.sioul:2,F")));
        assert!(!movable(std::path::Path::new("/inbox/cur/1800000000.U7-12.sioul:2,S")));
        assert!(!movable(std::path::Path::new("/inbox/cur/1800000000.U7-12.sioul:2,FS")));
    }

    /// A move into Junk that failed is tried again at the next fetches, three
    /// tries in all within two days, then given up; one that went, or that
    /// the filter no longer chooses, leaves the list; each account its own
    /// (the review of phone-sorts, S1 a).
    #[test]
    fn a_failed_move_into_junk_is_tried_again() {
        let now = 1_800_000_000;
        let (a, b) = (PathBuf::from("/inbox/new/a"), PathBuf::from("/inbox/new/b"));
        let list = Retry::counted(Vec::new(), "home", &[], std::slice::from_ref(&a), now);
        assert_eq!(list, vec![Retry { account: "home".into(), file: a.clone(), tries: 1, since: now }]);
        assert_eq!(Retry::due(&list, "home", now + 300, |_| true), vec![a.clone()]);
        assert!(Retry::due(&list, "work", now + 300, |_| true).is_empty(), "each account its own");
        assert!(Retry::due(&list, "home", now + 300, |_| false).is_empty(), "its file gone: nothing to move");
        assert!(Retry::due(&list, "home", now + Retry::FOR, |_| true).is_empty(), "two days on: given up");
        // Failed again: counted; a third time: given up.
        let list = Retry::counted(list, "home", std::slice::from_ref(&a), std::slice::from_ref(&a), now + 300);
        assert_eq!(list[0].tries, 2);
        assert!(Retry::counted(list.clone(), "home", std::slice::from_ref(&a), std::slice::from_ref(&a), now + 600).is_empty(), "three tries in all");
        // Went this time, another failing: the first dropped, the other noted.
        let list = Retry::counted(list, "home", std::slice::from_ref(&a), std::slice::from_ref(&b), now + 600);
        assert_eq!(list.iter().map(|r| r.file.clone()).collect::<Vec<_>>(), vec![b.clone()]);
        // Another account's retries untouched.
        let other = vec![Retry { account: "work".into(), file: a.clone(), tries: 1, since: now }];
        assert_eq!(Retry::counted(other.clone(), "home", &[], &[], now + 60), other);
    }

    /// A round's spam moves go through one connection (L2 of the second
    /// review of phone-sorts), never one `mailbox::act` each: read from the
    /// source, `act_each`'s own test in sioul-sync saying it connects once.
    #[test]
    fn a_round_s_spam_moves_go_through_one_connection() {
        let code: String = include_str!("spam.rs").lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let body = code.split("pub(crate) fn after_fetch(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.contains("mailbox::act_each(") && !body.contains("mailbox::act("), "{body}");
    }

    /// Forged mail held for want of the other devices' words (M1 of the
    /// second review of phone-sorts): noted from when it was first held,
    /// kept as it was while the words stay unread (no try counted), each
    /// account its own, given up two days on.
    #[test]
    fn forged_mail_held_is_kept_two_days_without_counting_tries() {
        let now = 1_800_000_000;
        let (a, b) = (PathBuf::from("/inbox/new/a"), PathBuf::from("/inbox/new/b"));
        let list = Retry::held(Vec::new(), "home", std::slice::from_ref(&a), now);
        assert_eq!(list, vec![Retry { account: "home".into(), file: a.clone(), tries: 0, since: now }]);
        let list = Retry::held(list, "home", &[a.clone(), b.clone()], now + 900);
        assert_eq!(list.iter().map(|r| (r.file.clone(), r.tries, r.since)).collect::<Vec<_>>(), vec![(a.clone(), 0, now), (b.clone(), 0, now + 900)], "held again: as it was");
        assert_eq!(Retry::due(&list, "home", now + 1800, |_| true), vec![a.clone(), b.clone()]);
        assert!(Retry::due(&list, "work", now + 1800, |_| true).is_empty(), "each account its own");
        assert_eq!(Retry::held(list, "home", &[], now + Retry::FOR).iter().map(|r| r.file.clone()).collect::<Vec<_>>(), vec![b], "two days on: given up");
    }

    /// Forged mail a round could not move for want of the other devices'
    /// words (M1 of the second review of phone-sorts: the mark passed over it
    /// and no round looked at it again) is held on this device, offered again
    /// at the next round with nothing new, the words asked again; once they
    /// are read its move is tried (no keyring in tests: it stops before the
    /// server, a try), three tries in all. Nothing held, nothing new: the
    /// words are not asked.
    #[test]
    fn forged_mail_held_for_want_of_words_is_offered_again() {
        sioul_core::config::stand_ins_only();
        let id = format!("forged-held-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let config_file = std::env::temp_dir().join(format!("sioul-{id}.toml"));
        std::fs::write(
            &config_file,
            format!(
                "[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"me@home.example\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\nforged_folder = \"INBOX.Usurpations\"\nforged_move = true\n\n[words]\nlanguages = [\"fr\"]\ncountries = []\n\n[words.brands.brands]\nadd = {{ Exemple = [\"exemple.example\"] }}\n",
                root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config_file.clone()));
        std::fs::create_dir_all(sioul_core::folders::saved_path(&id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&id), "[[folder]]\nname = \"INBOX\"\ndisplay = \"INBOX\"\nrole = \"inbox\"\nlocal = \"\"\n\n[[folder]]\nname = \"INBOX.Usurpations\"\ndisplay = \"Usurpations\"\nrole = \"forged\"\nlocal = \".Usurpations\"\n").unwrap();
        let new = root.join("new");
        std::fs::create_dir_all(&new).unwrap();
        let fake = new.join("1791360000.U1-1.sioul");
        std::fs::write(&fake, "From: service client <client@web.example>\r\nMessage-ID: <held@web.example>\r\nSubject: [SAS-EXEMPLE] Votre domaine expire\r\n\r\nRenouvelez votre abonnement.\r\n").unwrap();
        let account = crate::backend::load_config().account(&id).cloned().unwrap();
        assert!(account.forged_move);
        let asked = std::cell::Cell::new(0);
        let words = |read: bool| {
            let asked = &asked;
            move || {
                asked.set(asked.get() + 1);
                read
            }
        };
        // As the sorting offers it, the words travelling here.
        fn offered(account: &Account) -> impl FnOnce(&[PathBuf], &mut dyn FnMut() -> bool) -> ForgedFetched + '_ {
            move |files, ask| forged_after_fetch_with(account, files, true, ask)
        }
        let list = || Retry::load(&Retry::held_path()).into_iter().filter(|r| r.account == id).map(|r| (r.file, r.tries)).collect::<Vec<_>>();
        // The round's exchange failed: nothing moves, the message held.
        let held = forged_held_with(&account, std::slice::from_ref(&fake), words(false), offered(&account));
        assert!(held.moved.is_empty() && held.unread, "said in the status line (third review, 9)");
        assert_eq!((asked.get(), list()), (1, vec![(fake.clone(), 0)]), "held for want of the words");
        // The next round brings nothing new: offered again, the words asked again, still held, no try counted.
        assert!(forged_held_with(&account, &[], words(false), offered(&account)).moved.is_empty());
        assert_eq!((asked.get(), list()), (2, vec![(fake.clone(), 0)]));
        // Read now: its move tried, three times in all.
        assert!(forged_held_with(&account, &[], words(true), offered(&account)).moved.is_empty());
        assert_eq!((asked.get(), list()), (3, vec![(fake.clone(), 1)]), "no keyring: a try");
        forged_held_with(&account, &[], words(true), offered(&account));
        forged_held_with(&account, &[], words(true), offered(&account));
        assert_eq!((asked.get(), list()), (5, vec![]), "three tries in all");
        // Nothing held, nothing new: nothing asked.
        assert!(forged_held_with(&account, &[], words(true), offered(&account)).moved.is_empty());
        assert_eq!(asked.get(), 5);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_file(&config_file);
        let _ = std::fs::remove_file(sioul_core::folders::saved_path(&id));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The phone's word on itself for the training by itself (`Learn.java`'s
    /// "learn-power"): on its charger, saving power, its screen off as idle,
    /// a metered network, the battery's warmth; what it does not say,
    /// unknown (a network none: not known metered).
    #[test]
    fn the_phone_s_power_as_android_says_it() {
        let said = serde_json::json!({ "plugged": true, "saver": false, "interactive": false, "metered": true, "temperature": 312 });
        let power = power_of(&said);
        assert_eq!((power.on_mains, power.power_saver, power.idle, power.metered, power.battery_tenths), (Some(true), Some(false), Some(true), Some(true), Some(312)));
        let quiet = power_of(&serde_json::json!({ "plugged": false, "interactive": true }));
        assert_eq!((quiet.on_mains, quiet.idle, quiet.metered, quiet.battery_tenths, quiet.power_saver), (Some(false), Some(false), None, None, None));
        assert_eq!(power_of(&serde_json::Value::Null), sioul_sync::power::Power::default(), "a computer: nothing said");
        assert_eq!((minutes_of(270), minutes_of(20), minutes_of(0)), ("5".to_string(), "1".to_string(), "1".to_string()));
    }

    /// Forged mail after a fetch (review of the second build, SF7; third
    /// review, 5, 7): nothing is judged nor read with the account's switch
    /// off, at its first sync, or where the words do not travel; switched
    /// on, what borrows an identity is planned, and moves only once every
    /// device's words were read, judged again on them: a word "It is
    /// genuine" the exchange brought, or the switch turned off on another
    /// device, moves nothing; unread, nothing moves, and the window is told.
    /// What moved before, or what you said genuine on another device, is
    /// never planned, the words not even asked. No keyring in tests: the
    /// move itself stops there, noting nothing and writing no word. Undo of
    /// a move not come here yet says so.
    #[test]
    fn forged_mail_after_a_fetch_moves_only_as_the_account_says() {
        sioul_core::config::stand_ins_only();
        let id = format!("forged-fetch-{}", std::process::id());
        let root = sioul_core::config::data_dir().join(&id);
        let _ = std::fs::remove_dir_all(&root);
        let config_file = std::env::temp_dir().join(format!("sioul-{id}.toml"));
        let config_text = |on: bool| {
            format!(
                "[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"me@home.example\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\nforged_folder = \"INBOX.Usurpations\"\nforged_move = {on}\n\n[words]\nlanguages = [\"fr\"]\ncountries = []\n\n[words.brands.brands]\nadd = {{ Exemple = [\"exemple.example\"] }}\n",
                root.display().to_string().replace('\\', "\\\\")
            )
        };
        std::fs::write(&config_file, config_text(true)).unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config_file.clone()));
        std::fs::create_dir_all(sioul_core::folders::saved_path(&id).parent().unwrap()).unwrap();
        std::fs::write(sioul_core::folders::saved_path(&id), "[[folder]]\nname = \"INBOX\"\ndisplay = \"INBOX\"\nrole = \"inbox\"\nlocal = \"\"\n\n[[folder]]\nname = \"INBOX.Usurpations\"\ndisplay = \"Usurpations\"\nrole = \"forged\"\nlocal = \".Usurpations\"\n").unwrap();
        let store = |uid: u32, id: &str| -> PathBuf {
            let new = root.join("new");
            std::fs::create_dir_all(&new).unwrap();
            let file = new.join(format!("1791360000.U1-{uid}.sioul"));
            std::fs::write(&file, format!("From: service client <client@web.example>\r\nMessage-ID: <{id}>\r\nSubject: [SAS-EXEMPLE] Votre domaine expire\r\n\r\nRenouvelez votre abonnement.\r\n")).unwrap();
            file
        };
        let (fake, moved_before, said_genuine, said_later) = (store(1, "fake@web.example"), store(2, "moved-before@web.example"), store(3, "said-genuine@web.example"), store(4, "said-later@web.example"));
        let account = crate::backend::load_config().account(&id).cloned().unwrap();
        assert!(account.forged_move);
        let asked = std::cell::Cell::new(0);
        let words = |read: bool| {
            let asked = &asked;
            move || {
                asked.set(asked.get() + 1);
                read
            }
        };
        let off = sioul_core::config::Account { forged_move: false, ..account.clone() };
        assert!(forged_after_fetch_with(&off, std::slice::from_ref(&fake), true, words(true)).moved.is_empty(), "switched off");
        assert!(forged_after_fetch(&account, std::slice::from_ref(&fake), true, words(true)).moved.is_empty(), "the first sync");
        assert!(forged_after_fetch_with(&account, std::slice::from_ref(&fake), false, words(true)).moved.is_empty(), "the words do not travel here");
        assert_eq!(asked.get(), 0, "nothing asked of the other devices");
        // The plan once the words are read: the fake, into the account's folder.
        let planned = |after: AfterWords| match after {
            AfterWords::Moves { folder, planned, .. } => (folder, planned.iter().map(|p| p.file.clone()).collect::<Vec<_>>()),
            other => panic!("{other:?}"),
        };
        assert_eq!(planned(forged_plan_after_words(&account, std::slice::from_ref(&fake), true, words(true))), ("INBOX.Usurpations".to_string(), vec![fake.clone()]));
        let unread = forged_after_fetch_with(&account, std::slice::from_ref(&fake), true, words(false));
        assert!(unread.moved.is_empty() && unread.unread, "the words unread: nothing moves, and the window says so");
        let tried = forged_after_fetch_with(&account, std::slice::from_ref(&fake), true, words(true));
        assert!(tried.moved.is_empty() && !tried.unread, "no keyring: it stops before the server");
        assert_eq!(asked.get(), 3);
        let state = sioul_core::spam::labels::state();
        assert!(!sioul_core::spam::labels::read_forged_moves_in(&state).iter().any(|m| m.account == id), "nothing noted");
        // What the exchange brings counts at once (third review, 7): "It is genuine" said on another device...
        let device = format!("forged-fetch-{}", std::process::id());
        let labels_log = sioul_core::spam::labels::own_log(&state, &device);
        let genuine = |uid: u32, id: &str| sioul_core::spam::labels::Entry { at: 2, account: account.id.clone(), folder: "INBOX".into(), uidvalidity: 1, uid, message_id: Some(id.into()), label: sioul_core::spam::labels::Label::Ham, source: sioul_core::spam::labels::Source::Genuine };
        let bring = || {
            sioul_core::spam::labels::append_to(&labels_log, &genuine(4, "said-later@web.example")).unwrap();
            true
        };
        assert!(matches!(forged_plan_after_words(&account, std::slice::from_ref(&said_later), true, bring), AfterWords::Nothing), "said genuine meanwhile: nothing moves");
        // ...and the switch turned off on another device (third review, 5).
        let turned_off = || {
            std::fs::write(&config_file, config_text(false)).unwrap();
            true
        };
        assert!(matches!(forged_plan_after_words(&account, std::slice::from_ref(&fake), true, turned_off), AfterWords::Nothing), "switched off meanwhile: nothing moves");
        std::fs::write(&config_file, config_text(true)).unwrap();
        // Moved before on another device, or said genuine there: never planned, the words not asked.
        let moves_log = sioul_core::spam::labels::own_moved_log(&state, &device);
        sioul_core::spam::labels::append_to(&moves_log, &sioul_core::spam::labels::ForgedMove { at: 1, account: id.clone(), folder: "INBOX".into(), message_id: Some("moved-before@web.example".into()), forged: "INBOX.Usurpations".into() }).unwrap();
        sioul_core::spam::labels::append_to(&labels_log, &genuine(3, "said-genuine@web.example")).unwrap();
        sioul_core::spam::labels::look_again();
        let asked_before = asked.get();
        assert!(forged_after_fetch_with(&account, &[moved_before.clone(), said_genuine.clone()], true, words(true)).moved.is_empty());
        assert_eq!(asked.get(), asked_before, "nothing to move: nothing asked");
        let written = sioul_core::spam::labels::read_all_in(&state);
        assert!(!written.iter().any(|e| e.message_id.as_deref() == Some("moved-before@web.example")), "a copy moved before: no word written of it");
        assert!(!written.iter().any(|e| e.account == id && e.source != sioul_core::spam::labels::Source::Genuine), "no word written");
        // Undo of a move whose copy has not come here yet: said, nothing forgotten.
        let gone = sioul_core::forged::Moved { at: 1, account: id.clone(), from: "INBOX".into(), message_id: Some("gone@web.example".into()), file: root.join(".Usurpations").join("cur").join("9.eml"), scan: false };
        assert_eq!(forged_back(&account, &[gone]), tr().text("forged-undo-not-here", None));
        let _ = std::fs::remove_file(&moves_log);
        let _ = std::fs::remove_file(&labels_log);
        sioul_core::spam::labels::look_again();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_file(&config_file);
        let _ = std::fs::remove_file(sioul_core::folders::saved_path(&id));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// After a fetch, what goes into the Junk folder and what is flagged
    /// where it is: among the filter's catches, by a verdict whose class you
    /// chose "Move to spam" or "Flag only" for, not moved yet.
    #[test]
    fn what_the_filter_moves_or_flags_after_a_fetch() {
        let triaged = |n: u32, lane: Lane, reasons: Vec<Reason>| {
            let mut card = Card::from_bytes(b"From: Prize <win@lottery.test>\r\nSubject: You won\r\n\r\nClaim it.\r\n").unwrap();
            card.path = Some(PathBuf::from(format!("/mail/home/new/1759400000.U1-{n}.sioul")));
            Triaged { card, lane, trust: sioul_core::trust::Trust::Unverified, code: None, reasons, priority: Default::default(), checks: None, assessment: None }
        };
        let filter = |spam: Action, unsure: Action| Filter { actions: Actions { spam, unsure, ham: Action::Nothing }, threshold_spam: 0.95, threshold_unsure: 0.5, table: PathBuf::new() };
        let judged = vec![
            triaged(1, Lane::Review, vec![Reason::LearnedSpam { p: 0.99 }]),
            triaged(2, Lane::Review, vec![Reason::Unsure { p: 0.6 }]),
            triaged(3, Lane::Review, vec![Reason::LearnedSpam { p: 0.99 }, Reason::MovedToJunk]),
            triaged(4, Lane::Screener, vec![Reason::FirstMessage]),
        ];
        let file = |n: u32| PathBuf::from(format!("/mail/home/new/1759400000.U1-{n}.sioul"));
        assert_eq!(chosen(&judged, &filter(Action::Move, Action::Flag), Action::Move), vec![(file(1), Class::Spam)]);
        assert_eq!(chosen(&judged, &filter(Action::Move, Action::Flag), Action::Flag), vec![(file(2), Class::Unsure)], "the doubt flagged");
        assert_eq!(chosen(&judged, &filter(Action::Move, Action::Move), Action::Move).len(), 2, "the doubt too, never twice");
        assert!(chosen(&judged, &filter(Action::Flag, Action::Flag), Action::Move).is_empty(), "flagged only: nothing moves");
        assert_eq!(chosen(&judged, &filter(Action::Flag, Action::Flag), Action::Flag), vec![(file(1), Class::Spam), (file(2), Class::Unsure)], "each flag once: what was moved is not flagged");
    }
}
