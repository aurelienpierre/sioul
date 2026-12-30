// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul forged`: forged mail (docs/porch.md, "Forged mail";
//! `sioul_core::forged`). `scan` says, account by account, what the Porch
//! finds forged in the inbox, the archive and your own folders (never in
//! Junk) that would move, and how many more stay marked where they are; with
//! `--move` it moves the first into the account's folder for forged mail,
//! through the move journal, as Junk's moves go; without `--move` nothing
//! changes.
//! `folder` says that folder, chooses one the server has (`--use`), or makes
//! one under the name you type (`--create`): Sioul never makes it by itself.
//! `undo` moves back what the latest scan moved; `genuine` moves one message
//! back to the inbox and lets its sender's domain pass for the identity it
//! named, on every device.

use crate::Session;
use crate::files::Probe as _;
use clap::Subcommand;
use sioul_core::config::Account;
use sioul_core::forged::{self, Moved, Moves, Planned};
use sioul_core::porch::{self, KnownSenders};
use sioul_sync::mailbox::{self, Action};
use sioul_sync::secret;
use std::path::{Path, PathBuf};

/// How many lines of each account a scan shows.
const SHOWN: usize = 20;

#[derive(Subcommand)]
pub(crate) enum ForgedCommand {
    /// What the Porch finds forged in each account's inbox, archive and own folders (never
    /// Junk) that would move, with its first lines, and how many more stay marked; with --move,
    /// moved into the account's folder for forged mail (`sioul forged folder`), apart from Junk.
    /// Nothing moves without --move.
    Scan {
        // One account only, by its id.
        account: Option<String>,
        #[arg(long = "move")]
        moving: bool,
    },
    /// The folder an account's forged mail goes into: said with the folders it could be,
    /// chosen among the server's own (--use), or made under the name you type (--create).
    Folder {
        account: String,
        #[arg(long = "use", conflicts_with = "create")]
        chosen: Option<String>,
        #[arg(long)]
        create: Option<String>,
    },
    /// Moves back where they were the messages the latest scan moved (--all: every move kept).
    Undo {
        #[arg(long)]
        all: bool,
    },
    /// A message is genuine: back into its account's inbox, and its sender's domain lets its
    /// mail pass for the identity it named, on every device.
    Genuine { file: PathBuf },
}

pub(crate) fn run(s: &Session, command: ForgedCommand) -> Result<(), String> {
    match command {
        ForgedCommand::Scan { account, moving } => scan(s, account.as_deref(), moving),
        ForgedCommand::Folder { account, chosen, create } => folder(s, &account, chosen.as_deref(), create.as_deref()),
        ForgedCommand::Undo { all } => undo(s, all),
        ForgedCommand::Genuine { file } => genuine(s, &file),
    }
}

fn mail_account<'a>(s: &'a Session, id: &str) -> Result<&'a Account, String> {
    s.config.account(id).filter(|a| a.syncs()).ok_or_else(|| s.say("account-unknown", &[("id", id.to_string())]))
}

/// The messages of a folder kept here, oldest name first.
fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = ["new", "cur"]
        .iter()
        .flat_map(|sub| crate::files::read_dir(folder.join(sub)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()))
        .filter(|p| p.present_file())
        .collect();
    files.sort();
    files
}

/// What the Porch finds forged in the folders forged mail moves out of, of
/// `account`, and would move (`forged::plan`): never what was moved before,
/// whose copies found there again say nothing of it (review of the second
/// build, SF1); and how many more there are forged but stay marked.
fn planned(s: &Session, account: &Account) -> (Vec<Planned>, usize) {
    let folders = mailbox::folders(&account.id);
    let root = account.maildir_path();
    let files: Vec<PathBuf> = folders.iter().filter(|f| forged::scanned(f.role)).flat_map(|f| files_in(&root.join(&f.local))).collect();
    let sources = s.config.mail_sources();
    let store = crate::load_store(&s.config);
    let known = KnownSenders::load(&s.config.known_senders_path());
    let senders = porch::Senders::load(&s.config);
    let now = sioul_core::zone::now().timestamp().as_second();
    let judged = porch::judge(&files, &sources, store.as_ref(), &known, &senders, now);
    let remembered = forged::Remembered::of(porch::sent_ids(&sources), &sioul_core::spam::labels::read_forged_moves_in(&sioul_core::spam::labels::state()), &account.id);
    let planned = forged::plan(&account.id, &root, &folders, &judged, &remembered, &sioul_core::words::Words::of(&s.config).brands);
    // The rest of the Forged lane there stays where it is, marked (review of the second build, N11).
    let marked = judged.iter().filter(|t| t.lane == porch::Lane::Forged).count().saturating_sub(planned.len());
    (planned, marked)
}

/// One planned move in a line: its date, sender, subject, why, and its folder.
fn line(s: &Session, planned: &Planned) -> String {
    let card = sioul_core::maildir::read_one(&planned.file);
    let (date, sender, subject) = card.as_ref().map_or_else(|| (String::new(), String::new(), String::new()), |c| (crate::date(s, c.date), crate::one_line(c.sender()), crate::one_line(&c.subject)));
    let why = match &planned.claims {
        Some(claimed) => s.say("forged-says-it-is", &[("brand", crate::one_line(claimed)), ("domain", crate::one_line(&planned.domain))]),
        None => s.say("forged-disowned", &[("domain", crate::one_line(&planned.domain))]),
    };
    format!("{date} · {sender} · {subject} · {why} · {}", crate::one_line(&planned.from))
}

fn scan(s: &Session, only: Option<&str>, moving: bool) -> Result<(), String> {
    let accounts: Vec<&Account> = match only {
        Some(id) => vec![mail_account(s, id)?],
        None => s.config.accounts.iter().filter(|a| a.syncs()).collect(),
    };
    let moves = Moves { path: Moves::default_path() };
    let now = sioul_core::zone::now().timestamp().as_second();
    let mut problems = Vec::new();
    for account in accounts {
        let (found, marked) = planned(s, account);
        let chosen = account.forged_folder.as_deref().filter(|f| !f.trim().is_empty());
        let name = account.address.clone().unwrap_or_else(|| account.id.clone());
        println!("{}", s.say("forged-scan-account", &[("account", name), ("n", found.len().to_string())]));
        for planned in found.iter().take(SHOWN) {
            println!("  {}", line(s, planned));
        }
        if found.len() > SHOWN {
            println!("  {}", s.say("forged-scan-more", &[("n", (found.len() - SHOWN).to_string())]));
        }
        if marked > 0 {
            println!("  {}", s.say("forged-scan-marked", &[("n", marked.to_string())]));
        }
        if found.is_empty() {
            continue;
        }
        let Some(chosen) = chosen else {
            println!("  {}", s.say("forged-scan-no-folder", &[("id", account.id.clone())]));
            continue;
        };
        if !moving {
            println!("  {}", s.say("forged-scan-would-move", &[("folder", crate::one_line(chosen))]));
            continue;
        }
        if let Some(why) = forged::refused(&mailbox::folders(&account.id), chosen) {
            problems.push(s.say(why, &[("folder", crate::one_line(chosen))]));
            continue;
        }
        let password = secret::password(account).map_err(|e| e.sentence(&s.tr, &account.id))?;
        let files: Vec<PathBuf> = found.iter().map(|p| p.file.clone()).collect();
        // Each message's Message-ID, read before it moves, for its line in the list of moves.
        let ids: Vec<Option<String>> = files.iter().map(|f| sioul_core::spam::labels::message_id_of(f)).collect();
        let acted = mailbox::act_many_told(account, &password, &files, &[], &Action::Move(chosen.to_string()));
        // Kept whether the server said where they went or not (no UIDPLUS): found again by their ids;
        // what moved before a refusal is kept too, for `undo`.
        let noted: Vec<Moved> = forged::moved(&found, &ids, &acted.done, &acted.moved, now, true);
        if !noted.is_empty() {
            moves.note(&noted).map_err(|e| format!("{}: {e}", moves.path.display()))?;
            let lines: Vec<(String, Option<String>)> = noted.iter().map(|m| (m.from.clone(), m.message_id.clone())).collect();
            mailbox::note_forged_moves(account, &lines, chosen).map_err(|e| e.sentence(&s.tr, &account.id))?;
            println!("  {}", s.say("forged-scan-moved", &[("n", noted.len().to_string()), ("folder", crate::one_line(chosen))]));
        }
        problems.extend(acted.problem.map(|e| e.sentence(&s.tr, &account.id)));
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn folder(s: &Session, id: &str, chosen: Option<&str>, create: Option<&str>) -> Result<(), String> {
    let account = mail_account(s, id)?;
    let listed = mailbox::folders(&account.id);
    let name = match (chosen, create) {
        (Some(typed), _) | (None, Some(typed)) => {
            // As the window chooses it (`forged::choose`): nothing made only to be refused.
            match forged::choose(&listed, typed, create.is_some()) {
                Ok(forged::Choice::Use(name)) => name,
                Ok(forged::Choice::Make(on_server)) => {
                    let password = secret::password(account).map_err(|e| e.sentence(&s.tr, &account.id))?;
                    mailbox::create_folder(account, &password, &on_server, "").map_err(|e| e.sentence(&s.tr, &account.id))?;
                    on_server
                }
                Err(why) => return Err(s.say(why, &[("folder", crate::one_line(typed))])),
            }
        }
        (None, None) => {
            match account.forged_folder.as_deref().filter(|f| !f.trim().is_empty()) {
                Some(chosen) => println!("{}", s.say("forged-folder-chosen", &[("folder", crate::one_line(chosen))])),
                None => println!("{}", s.say("forged-folder-none", &[("name", forged::suggested(&s.tr)), ("id", account.id.clone())])),
            }
            for f in listed.iter().filter(|f| forged::refused(&listed, &f.name).is_none()) {
                println!("  {}", crate::one_line(&f.display));
            }
            return Ok(());
        }
    };
    sioul_core::config::set_value(&s.config_path, &format!("account.{}.forged_folder", account.id), &sioul_core::config::SettingValue::Text(name.clone()))?;
    // The folders kept here take the role at once, without waiting for the next sync.
    let mut chosen_account = account.clone();
    chosen_account.forged_folder = Some(name.clone());
    mailbox::mark_forged(&chosen_account).map_err(|e| e.sentence(&s.tr, &account.id))?;
    println!("{}", s.say("forged-folder-chosen", &[("folder", crate::one_line(&name))]));
    Ok(())
}

fn undo(s: &Session, all: bool) -> Result<(), String> {
    let moves = Moves { path: Moves::default_path() };
    // The latest scan's moves, whatever fetches moved since; --all, every move kept.
    let undone: Vec<Moved> = if all { moves.all() } else { moves.latest_scan() };
    if undone.is_empty() {
        println!("{}", s.tr.text("forged-undo-none", None));
        return Ok(());
    }
    let mut problems = Vec::new();
    let mut back = Vec::new();
    let mut groups: std::collections::BTreeMap<(&str, &str), Vec<&Moved>> = std::collections::BTreeMap::new();
    for one in &undone {
        groups.entry((one.account.as_str(), one.from.as_str())).or_default().push(one);
    }
    for ((id, from), list) in groups {
        let Ok(account) = mail_account(s, id) else {
            problems.push(s.say("account-unknown", &[("id", id.to_string())]));
            continue;
        };
        // Where each message is now: its file, renamed by a sync too, else by its Message-ID in the folder for forged mail.
        let folders = mailbox::folders(&account.id);
        let root = account.maildir_path();
        let located: Vec<(PathBuf, PathBuf)> = list.iter().filter_map(|m| Some((m.file.clone(), forged::locate(&root, &folders, m)?))).collect();
        if located.len() < list.len() {
            problems.push(s.tr.text("forged-undo-not-here", None));
        }
        if located.is_empty() {
            continue;
        }
        let files: Vec<PathBuf> = located.iter().map(|(_, now)| now.clone()).collect();
        let password = secret::password(account).map_err(|e| e.sentence(&s.tr, &account.id))?;
        // Back where each was, and nothing said of them: they stay marked there, and never move again (`forged::Remembered`).
        let acted = mailbox::act_many_told(account, &password, &files, &[], &Action::Move(from.to_string()));
        back.extend(located.iter().filter(|(_, now)| acted.done.contains(now)).map(|(kept, _)| kept.clone()));
        problems.extend(acted.problem.map(|e| e.sentence(&s.tr, &account.id)));
    }
    moves.forget(&back).map_err(|e| format!("{}: {e}", moves.path.display()))?;
    println!("{}", s.say("forged-undo-done", &[("n", back.len().to_string())]));
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn genuine(s: &Session, file: &Path) -> Result<(), String> {
    let account = s.config.account_of(file).ok_or_else(|| s.say("mail-not-in-accounts", &[("file", file.display().to_string())]))?;
    let card = sioul_core::maildir::read_one(file).ok_or_else(|| s.say("mail-not-in-accounts", &[("file", file.display().to_string())]))?;
    let sources = s.config.mail_sources();
    let senders = porch::Senders::load(&s.config);
    let now = sioul_core::zone::now().timestamp().as_second();
    let judged = porch::judge(&[file.to_path_buf()], &sources, None, &KnownSenders::default(), &senders, now);
    let trust = judged.first().map_or(sioul_core::trust::Trust::Unverified, |t| t.trust);
    let claimed = judged.iter().flat_map(|t| &t.reasons).find_map(|r| match r {
        porch::Reason::Impersonation { brand, domain } => Some((brand.clone(), domain.clone())),
        _ => None,
    });
    // The identity it named lets its domain pass from now on, in your words: only a proven
    // sender's own domain (`forged::vouches`); else the word holds for this message alone.
    let shared = sioul_core::words::Words::of(&s.config).brands.shared.clone();
    let mut vouched = None;
    if let Some((brand, domain)) = claimed.as_ref().filter(|(brand, domain)| forged::vouches(brand, domain, trust, &shared))
        && forged::vouch_for(&s.config_path, &s.config, brand, domain).map_err(|e| if e.starts_with("forged-") { s.tr.text(&e, None) } else { e })?
    {
        // Said for every device to settle its words by (third review, 2).
        mailbox::note_vouch(&sioul_core::spam::labels::Vouch::now(Some(brand.as_str()), domain, true)).map_err(|e| e.sentence(&s.tr, &account.id))?;
        vouched = Some((brand.clone(), domain.clone()));
    }
    // Your word, on every device (the label log), and back into the inbox from the folder for forged mail;
    // anywhere else nothing moves, and no server nor keyring is asked (`mailbox::label`).
    let in_folder = mailbox::folder_of(account, file).is_some_and(|f| f.role == sioul_core::folders::Role::Forged);
    if in_folder {
        let password = secret::password(account).map_err(|e| e.sentence(&s.tr, &account.id))?;
        mailbox::act(account, &password, file, &Action::Genuine).map_err(|e| e.sentence(&s.tr, &account.id))?;
    } else {
        mailbox::label(account, file, sioul_core::spam::labels::Source::Genuine).map_err(|e| e.sentence(&s.tr, &account.id))?;
    }
    let moves = Moves { path: Moves::default_path() };
    moves.forget(&[file.to_path_buf()]).map_err(|e| format!("{}: {e}", moves.path.display()))?;
    // Back in the inbox only from the folder for forged mail; the identity named only when its domain was let in (review of the second build, N2).
    let said = match (in_folder, vouched) {
        (true, Some((brand, domain))) => s.say("forged-genuine-done", &[("brand", crate::one_line(&brand)), ("domain", crate::one_line(&domain))]),
        (false, Some((brand, domain))) => s.say("forged-genuine-vouched", &[("brand", crate::one_line(&brand)), ("domain", crate::one_line(&domain))]),
        (true, None) => s.say("forged-genuine-back", &[("subject", crate::one_line(&card.subject))]),
        (false, None) => s.say("forged-genuine-said-subject", &[("subject", crate::one_line(&card.subject))]),
    };
    println!("{said}");
    Ok(())
}
