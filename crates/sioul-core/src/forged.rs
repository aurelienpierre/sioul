// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Forged mail (docs/porch.md, "Forged mail"): what the Porch puts in its
//! Forged lane (`porch::Lane::Forged`: its domain disowns it, or it borrows
//! an identity) moves into a folder of its own on each account, apart from
//! Junk, so that the spam training never learns from it: that folder's role
//! (`folders::Role::Forged`) keeps it out of the training's corpus, with no
//! exception anywhere else.
//!
//! Sioul never makes that folder by itself (docs/building.md, "No server
//! resource made by Sioul"): you choose one the server has, or one is made
//! under the name you type, offered as « Usurpations » in French and
//! "Forged" in English (`suggested`). Until you chose, forged mail stays
//! where it arrived and waits in the Porch's Forged lane.
//!
//! "It is genuine" moves a message back to the inbox and adds its sender's
//! domain to the identity it named, in your words (`vouch_for`), so that
//! every device lets it pass from then on.
//!
//! The moves go through the move journal (`mailmoved`, as Junk's do), and
//! this device keeps a list of them (`Moves`), so that a scan's moves can be
//! undone at once (`sioul forged undo`).

use crate::folders::{Folder, Role};
use crate::porch::{Lane, Reason, Triaged};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Whether forged mail moves out of a folder of this role: the inbox, the
/// archive and your own folders. Never Junk: a move out of a provider's spam
/// folder teaches its filter that the message was wanted (Gmail reads a move
/// out of Spam as "not spam"; servers that learn from moves do the same), and
/// what lies there is spam to it already. Never Sent, the drafts or the
/// trash (nothing there reaches you), Gmail's All Mail (the same messages
/// again), nor the forged-mail folder itself.
pub fn scanned(role: Role) -> bool {
    matches!(role, Role::Inbox | Role::Archive | Role::Other)
}

/// Whether `card` answers one of your messages: one of the ids it answers or
/// cites (In-Reply-To, References) is in your Sent folders (`sent`, bare
/// ids). A reply to a ticket you wrote, through a brand's help desk, is
/// mail you asked for; a fake can hardly guess your own message's id.
pub fn replies_to_yours(card: &crate::card::Card, sent: &std::collections::BTreeSet<String>) -> bool {
    let own = card.message_id.as_deref().map(crate::mailindex::bare_id);
    crate::threads::ids_of(card).iter().filter(|id| Some(*id) != own.as_ref()).any(|id| sent.contains(id))
}

/// The folder forged mail of `account` moves into by itself as it arrives,
/// its folders being `listed`: only when the account says so
/// (`Account::forged_move`, off by default), a folder is chosen that may
/// hold it (`refused`), and every device's words reach this one
/// (`words_travel`: sharing off, or on with its part "Spam filter", whose
/// logs carry what you said and what moved; review of the second build,
/// SF3). None otherwise: forged mail is then only marked.
pub fn moves_by_itself<'a>(account: &'a crate::config::Account, listed: &[Folder], words_travel: bool) -> Option<&'a str> {
    let folder = account.forged_folder.as_deref().map(str::trim).filter(|f| !f.is_empty())?;
    (account.forged_move && words_travel && refused(listed, folder).is_none()).then_some(folder)
}

/// One message that moves into its account's forged-mail folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub account: String,
    /// Its file here.
    pub file: PathBuf,
    /// The server name of the folder it is in now.
    pub from: String,
    /// The identity it borrows; none when its own domain disowns it (DMARC).
    pub claims: Option<String>,
    /// The domain it really comes from.
    pub domain: String,
}

/// What Sioul remembers before it moves forged mail (review of dde0aba0, B2, S3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remembered {
    /// The bare ids of your Sent folders' messages (`porch::sent_ids`): a
    /// reply to one never moves.
    pub sent: std::collections::BTreeSet<String>,
    /// The bare ids of the messages moved into a folder for forged mail
    /// before, on any device (`spam::labels::ForgedMove`): never moved again.
    /// Found again where forged mail moves out of, they were moved back, or
    /// they are another copy of one moved (a duplicate, a fake kept in the
    /// archive): either way that says nothing of them, and they stay marked
    /// where they are. Only your own act says a message is genuine (review
    /// of the second build, SF1).
    pub moved: std::collections::BTreeSet<String>,
}

impl Remembered {
    /// `sent`, and the moves of `account` among every device's (`moves`).
    pub fn of(sent: std::collections::BTreeSet<String>, moves: &[crate::spam::labels::ForgedMove], account: &str) -> Remembered {
        let moved = moves.iter().filter(|m| m.account == account).filter_map(|m| m.message_id.clone()).collect();
        Remembered { sent, moved }
    }

    fn moved_before(&self, card: &crate::card::Card) -> bool {
        card.message_id.as_deref().map(crate::mailindex::bare_id).is_some_and(|id| self.moved.contains(&id))
    }
}

/// What moves into the forged-mail folder of `account`, whose Maildir is
/// `root` and whose folders, as last listed, are `folders`: each message of
/// `judged` (as the Porch judges it) in the Forged lane for a borrowed
/// identity, in a folder forged mail moves out of (`scanned`). Never a
/// message whose own domain's check alone failed (DMARC: lists, forwards and
/// senders' own sending services break it, genuine mail most often), never
/// mailing-list mail, never a reply to one of your messages
/// (`Remembered::sent`: `replies_to_yours`), never one moved before, on any
/// device (`Remembered::moved`), never one without a Message-ID (moved back,
/// nothing could tell it was moved before: review of the second build, N5).
/// never a claim of a brand that only marks (`moves_claim`: the brand data
/// is not sure of it, or you said so; `brands`: the person's brands,
/// `words::Words::of`). Those stay where they are, marked, in the Porch's
/// Forged lane: nothing here writes a word of yours.
pub fn plan(account: &str, root: &Path, folders: &[Folder], judged: &[Triaged], remembered: &Remembered, brands: &crate::words::BrandWords) -> Vec<Planned> {
    let has_id = |t: &&Triaged| t.card.message_id.as_deref().is_some_and(|id| !crate::mailindex::bare_id(id).is_empty());
    judged
        .iter()
        .filter(has_id)
        .filter(|t| t.lane == Lane::Forged && !t.card.is_list && !replies_to_yours(&t.card, &remembered.sent) && !remembered.moved_before(&t.card))
        .filter_map(|t| {
            let path = t.card.path.as_deref()?;
            let dir = path.parent()?.parent()?;
            let folder = folders.iter().find(|f| root.join(&f.local) == dir)?;
            if !scanned(folder.role) {
                return None;
            }
            let borrowed = t.reasons.iter().find_map(|r| match r {
                Reason::Impersonation { brand, domain } => Some((brand.clone(), domain.clone())),
                _ => None,
            });
            // A borrowed identity, not the domain's check alone (review of dde0aba0, B3).
            let (claims, domain) = borrowed?;
            if !moves_claim(brands, &claims) {
                return None;
            }
            Some(Planned { account: account.to_string(), file: path.to_path_buf(), from: folder.name.clone(), claims: Some(claims), domain })
        })
        .collect()
}

/// `plan`, what it remembers (`remembered`: your Sent folders' ids, every
/// device's moves) read only when `judged` holds forged mail: a fetch with
/// none reads neither (review of the second build, N3).
pub fn plan_lazily(account: &str, root: &Path, folders: &[Folder], judged: &[Triaged], remembered: impl FnOnce() -> Remembered, brands: &crate::words::BrandWords) -> Vec<Planned> {
    if !judged.iter().any(|t| t.lane == Lane::Forged) {
        return Vec::new();
    }
    plan(account, root, folders, judged, &remembered(), brands)
}

/// Whether a message claiming `claimed` may move into the folder for forged
/// mail: not when the name is one of `brands.marks_only` (a brand the brand
/// data is not sure of, or one you said only marks; docs/words.md, "Brands"),
/// whose claims are marked and stay where they arrived. Your own domains,
/// addresses and mail hosts are in no such list: their claims move.
pub fn moves_claim(brands: &crate::words::BrandWords, claimed: &str) -> bool {
    let claimed = crate::words::folded(claimed);
    !brands.marks_only.iter().any(|m| crate::words::folded(m) == claimed)
}

/// The messages of the folder for forged mail (`in_folder`, read there)
/// this device moved there (`own_moves`: its own `ForgedMove` lines) whose
/// newest word of yours says they are genuine (`said_ham`: said on another
/// device, before or after the move came to be known there): each with the
/// folder it came from, where it goes back (third review, 6). Only the
/// device that moved a message moves it back, so that two never do it at
/// once; `plan` never moves it again.
pub fn back_on_your_word(own_moves: &[crate::spam::labels::ForgedMove], in_folder: &[crate::card::Card], said_ham: impl Fn(&crate::card::Card) -> bool) -> Vec<(PathBuf, String)> {
    in_folder
        .iter()
        .filter_map(|card| {
            let id = crate::mailindex::bare_id(card.message_id.as_deref()?);
            let from = own_moves.iter().rev().find(|m| m.message_id.as_deref() == Some(id.as_str()))?;
            if !said_ham(card) {
                return None;
            }
            Some((card.path.clone()?, from.folder.clone()))
        })
        .collect()
}

/// Why `folder` cannot hold forged mail on an account whose folders are
/// `listed`, as a message id: none when it can. Only a folder the server
/// has, with no other purpose (not the inbox, Junk, the trash, the archive,
/// Sent, the drafts, Gmail's All Mail), may: forged mail never mixes with
/// spam, and nothing is ever put in the trash this way.
pub fn refused(listed: &[Folder], folder: &str) -> Option<&'static str> {
    match listed.iter().find(|f| f.name == folder || f.display == folder) {
        None => Some("forged-folder-missing"),
        Some(f) if matches!(f.role, Role::Other | Role::Forged) => None,
        Some(_) => Some("forged-folder-purpose"),
    }
}

/// Why a folder typed as `typed` may not be made for forged mail, before it
/// is made: a name that would give it another purpose ("Spam", "Corbeille",
/// "Archive": `folders::role_of`), so that no folder is made on the server
/// only to be refused (review of dde0aba0, N1).
pub fn refused_name(typed: &str) -> Option<&'static str> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Some("forged-folder-typed-empty");
    }
    (crate::folders::role_of(typed, None) != Role::Other).then_some("forged-folder-purpose")
}

/// What choosing the folder for forged mail comes to, the window's and the
/// command line's alike: a folder the server has, used; or one to make
/// under its server name (`server_name`), when `create` says to make it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Use(String),
    Make(String),
}

/// The folder for forged mail, among `listed`, typed as `typed`: one there,
/// by its server name or as you read it, unless it has another purpose
/// (`refused`); else, with `create`, one to make under that name, unless
/// the name would give it another purpose (`refused_name`). Otherwise why
/// not, as a message id: nothing is made on the server only to be refused.
pub fn choose(listed: &[Folder], typed: &str, create: bool) -> Result<Choice, &'static str> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err("forged-folder-typed-empty");
    }
    match named(listed, typed) {
        Some(there) => refused(listed, &there.name).map_or_else(|| Ok(Choice::Use(there.name.clone())), Err),
        None if create => refused_name(typed).map_or_else(|| Ok(Choice::Make(server_name(listed, typed))), Err),
        None => Err("forged-folder-missing"),
    }
}

/// The folder of `listed` named `typed`, by its server name or as you read it.
pub fn named<'a>(listed: &'a [Folder], typed: &str) -> Option<&'a Folder> {
    let typed = typed.trim();
    listed.iter().find(|f| f.name == typed).or_else(|| listed.iter().find(|f| f.display == typed))
}

/// The name a folder typed as `typed` takes on the server: under the inbox
/// where the server keeps its folders there ("INBOX.Usurpations", as
/// `listed` shows), else as typed.
pub fn server_name(listed: &[Folder], typed: &str) -> String {
    let typed = typed.trim();
    let under_inbox = listed.iter().any(|f| f.name.to_ascii_uppercase().starts_with("INBOX."));
    if under_inbox && !typed.to_ascii_uppercase().starts_with("INBOX.") { format!("INBOX.{typed}") } else { typed.to_string() }
}

/// The name a new folder for forged mail is offered under, in your
/// language: « Usurpations », "Forged". You may type another.
pub fn suggested(tr: &crate::i18n::Translator) -> String {
    tr.text("forged-folder-name", None)
}

/// Whether "It is genuine" on a message that borrows `claimed` from
/// `domain`, its sender judged `trust`, may let that domain pass for that
/// identity from then on (review of dde0aba0, S2): only for a sender its own
/// domain proved (`Trust::Verified`: anyone may write an address they do
/// not own), never a domain millions share (`shared`: every sender there
/// would pass), never one of your own addresses used as a name (no identity
/// to add to). Otherwise the word holds for that message alone (the label
/// log's `Source::Genuine`).
pub fn vouches(claimed: &str, domain: &str, trust: crate::trust::Trust, shared: &[String]) -> bool {
    let domain = domain.trim().trim_end_matches('.');
    trust == crate::trust::Trust::Verified && !domain.is_empty() && !claimed.contains('@') && !shared.iter().any(|s| s.trim().eq_ignore_ascii_case(domain))
}

/// "It is genuine": `domain` is genuine for the name `claimed` from then on,
/// on every device: a fact of your own words (`[words.brands.genuine]`'s
/// `add`, written as the Words tab writes it), apart from the brands Sioul
/// ships, which each release makes again. It joins the identity of that name
/// wherever one is, your mail host's included (`words::vouched`), and is
/// nothing where none is: a later brand data that drops or renames the name
/// never turns your word into an identity of its own that claims the brand's
/// mail (review 2, SF6). A domain millions share is refused (`vouches`).
/// Returns whether the domain was added: only then does Undo take it out
/// (`unvouch`).
pub fn vouch_for(config_path: &Path, config: &crate::config::Config, claimed: &str, domain: &str) -> Result<bool, String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || claimed.trim().is_empty() {
        return Err("forged-genuine-nothing".into());
    }
    if crate::words::Words::of(config).brands.shared.iter().any(|s| s.trim().eq_ignore_ascii_case(&domain)) {
        return Ok(false);
    }
    let compared = crate::words::compared(config);
    let shipped = crate::settings::names_at(&compared.shipped, "brands.genuine");
    let yours = crate::settings::names_at(&compared.yours, "brands.genuine");
    let wanted = with_domain(yours.clone(), claimed, &domain);
    if wanted == yours {
        return Ok(false);
    }
    crate::words::write_names(config_path, "brands.genuine", &wanted, &shipped).map(|()| true)
}

/// Undo of `vouch_for`: `domain` is no longer genuine for `claimed`; a name
/// left with no domain is taken out of what you said genuine.
pub fn unvouch(config_path: &Path, config: &crate::config::Config, claimed: &str, domain: &str) -> Result<(), String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let compared = crate::words::compared(config);
    let shipped = crate::settings::names_at(&compared.shipped, "brands.genuine");
    let wanted = without_domain(crate::settings::names_at(&compared.yours, "brands.genuine"), claimed, &domain);
    crate::words::write_names(config_path, "brands.genuine", &wanted, &shipped)
}

/// Whether "It is forged" on a message from `domain`, its sender judged
/// `trust`, takes that domain out of the identities your words let it pass
/// for (`unvouch_domain`): only when the domain itself proved the message
/// (`Trust::Verified`), as only then could "It is genuine" have let it in
/// (`vouches`). A forged address says nothing of the domain it shows.
pub fn unvouches(domain: &str, trust: crate::trust::Trust) -> bool {
    trust == crate::trust::Trust::Verified && !domain.trim().trim_end_matches('.').is_empty()
}

/// "It is forged", on a message whose own domain proved it (`unvouches`):
/// `domain` leaves every name you said it genuine for (`[words.brands.genuine]`)
/// and every identity of your words it was added to in the Words tab, so that its mail is caught again on
/// every device (review of the second build, SF2). An identity's own
/// domains, as Sioul ships them, stay; an identity of yours left with no
/// domain is taken out. Returns the identities it left, for Undo
/// (`vouch_for` each again).
pub fn unvouch_domain(config_path: &Path, config: &crate::config::Config, domain: &str) -> Result<Vec<String>, String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() {
        return Ok(Vec::new());
    }
    let compared = crate::words::compared(config);
    // What you said genuine (`[words.brands.genuine]`, review 2, SF6): your own facts, none shipped.
    let genuine_shipped = crate::settings::names_at(&compared.shipped, "brands.genuine");
    let (genuine, mut left) = without_vouched(crate::settings::names_at(&compared.yours, "brands.genuine"), &genuine_shipped, &domain);
    if !left.is_empty() {
        crate::words::write_names(config_path, "brands.genuine", &genuine, &genuine_shipped)?;
    }
    // A domain you added to a brand in the Words tab.
    let shipped = crate::settings::names_at(&compared.shipped, "brands.brands");
    let (wanted, added) = without_vouched(crate::settings::names_at(&compared.yours, "brands.brands"), &shipped, &domain);
    if !added.is_empty() {
        crate::words::write_names(config_path, "brands.brands", &wanted, &shipped)?;
    }
    for name in added {
        if !left.iter().any(|n| crate::words::folded(n) == crate::words::folded(&name)) {
            left.push(name);
        }
    }
    Ok(left)
}

/// `named` without `domain` where it was added to the `shipped` identities'
/// domains; and the names it left. An identity left with none is taken out.
fn without_vouched(named: Vec<(String, Vec<String>)>, shipped: &[(String, Vec<String>)], domain: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let same = |d: &String| d.trim().trim_end_matches('.').eq_ignore_ascii_case(domain);
    let mut left = Vec::new();
    let kept = named
        .into_iter()
        .filter_map(|(name, domains)| {
            let ships = shipped.iter().any(|(n, theirs)| crate::words::folded(n) == crate::words::folded(&name) && theirs.iter().any(same));
            if ships || !domains.iter().any(same) {
                return Some((name, domains));
            }
            left.push(name.clone());
            let kept: Vec<String> = domains.into_iter().filter(|d| !same(d)).collect();
            (!kept.is_empty()).then_some((name, kept))
        })
        .collect();
    (kept, left)
}

/// The identities and domains of your words (`yours`, beyond the identities'
/// own, `shipped`) that "It is genuine" let pass (a `Vouch` line that
/// `passes` for that identity and domain) and that the newest line naming
/// that domain, for that identity or for every one, takes out again: "It is
/// forged" said on one device while "It is genuine" was said on another, or
/// before its words came, ends as the newest says (third review, 2). A
/// domain no line let pass (one you added in the Words tab) is left as it
/// is. Settled again, nothing more comes out.
pub fn crossed(vouches: &[crate::spam::labels::Vouch], yours: &[(String, Vec<String>)], shipped: &[(String, Vec<String>)]) -> Vec<(String, String)> {
    let same_brand = |a: &str, b: &str| crate::words::folded(a) == crate::words::folded(b);
    let same_domain = |a: &str, b: &str| a.trim().trim_end_matches('.').eq_ignore_ascii_case(b.trim().trim_end_matches('.'));
    let mut out = Vec::new();
    for (name, domains) in yours {
        let own: &[String] = shipped.iter().find(|(n, _)| same_brand(n, name)).map_or(&[], |(_, d)| d.as_slice());
        for domain in domains.iter().filter(|d| !own.iter().any(|o| same_domain(o, d))) {
            let about = |v: &&crate::spam::labels::Vouch| same_domain(&v.domain, domain) && v.brand.as_deref().is_none_or(|b| same_brand(b, name));
            let let_in = vouches.iter().filter(about).any(|v| v.passes && v.brand.is_some());
            let newest = vouches.iter().filter(about).max_by_key(|v| v.at);
            if let_in && newest.is_some_and(|v| !v.passes) {
                out.push((name.clone(), domain.trim().trim_end_matches('.').to_ascii_lowercase()));
            }
        }
    }
    out
}

/// Your words settled by every device's `Vouch` lines (`crossed`), after an
/// exchange: what the newest line takes out is taken out of your words:
/// of what you said genuine (`[words.brands.genuine]`, where "It is genuine"
/// writes since review 2, SF6) and of the identities of your words
/// (`[words.brands.brands]`, where an older version wrote it). Returns what
/// was taken out, once each; nothing written when nothing is.
pub fn settle_vouches(config_path: &Path, config: &crate::config::Config, vouches: &[crate::spam::labels::Vouch]) -> Result<Vec<(String, String)>, String> {
    if !vouches.iter().any(|v| !v.passes) {
        return Ok(Vec::new());
    }
    let compared = crate::words::compared(config);
    let mut out: Vec<(String, String)> = Vec::new();
    for list in ["brands.genuine", "brands.brands"] {
        let shipped = crate::settings::names_at(&compared.shipped, list);
        let yours = crate::settings::names_at(&compared.yours, list);
        let taken = crossed(vouches, &yours, &shipped);
        if taken.is_empty() {
            continue;
        }
        let wanted = taken.iter().fold(yours, |named, (brand, domain)| without_domain(named, brand, domain));
        crate::words::write_names(config_path, list, &wanted, &shipped)?;
        for one in taken {
            if !out.contains(&one) {
                out.push(one);
            }
        }
    }
    Ok(out)
}

/// `named` without `domain` among the domains of `claimed`; an identity left with none is taken out.
fn without_domain(named: Vec<(String, Vec<String>)>, claimed: &str, domain: &str) -> Vec<(String, Vec<String>)> {
    named
        .into_iter()
        .filter_map(|(name, domains)| {
            if crate::words::folded(&name) != crate::words::folded(claimed) {
                return Some((name, domains));
            }
            let kept: Vec<String> = domains.into_iter().filter(|d| !d.trim().eq_ignore_ascii_case(domain)).collect();
            (!kept.is_empty()).then_some((name, kept))
        })
        .collect()
}

/// `named` with `domain` among the domains of `claimed`, which is added when absent.
fn with_domain(mut named: Vec<(String, Vec<String>)>, claimed: &str, domain: &str) -> Vec<(String, Vec<String>)> {
    match named.iter_mut().find(|(n, _)| crate::words::folded(n) == crate::words::folded(claimed)) {
        Some((_, domains)) => {
            if !domains.iter().any(|d| d.trim().eq_ignore_ascii_case(domain)) {
                domains.push(domain.to_string());
            }
        }
        None => named.push((claimed.trim().to_string(), vec![domain.to_string()])),
    }
    named
}

/// One message moved into the forged-mail folder by this device, kept so
/// that the move can be undone: when, its account, the folder it came from,
/// its Message-ID, its file (once moved, when the server said where; else
/// where it was: `locate` finds it again by its Message-ID), and whether
/// `sioul forged scan --move` moved it (`scan`) or a fetch did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    pub at: i64,
    pub account: String,
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    pub file: PathBuf,
    #[serde(default)]
    pub scan: bool,
}

/// What a move of `planned` left, as this device keeps it (`Moves`), of the
/// files it was done on (`done`: a server can refuse a part): each
/// message's Message-ID (`ids`, read before it moved) and its file
/// now when the server said where it went (`went`: before and after), else
/// its file before, found again by its Message-ID (`locate`). A server
/// without UIDPLUS says nowhere: its moves are kept all the same (review of
/// dde0aba0, S1).
pub fn moved(planned: &[Planned], ids: &[Option<String>], done: &[PathBuf], went: &[(PathBuf, PathBuf)], at: i64, scan: bool) -> Vec<Moved> {
    planned
        .iter()
        .zip(ids)
        .filter(|(p, _)| done.contains(&p.file))
        .map(|(p, id)| {
            let file = went.iter().find(|(before, _)| *before == p.file).map_or_else(|| p.file.clone(), |(_, after)| after.clone());
            Moved { at, account: p.account.clone(), from: p.from.clone(), message_id: id.clone(), file, scan }
        })
        .collect()
}

/// Where the message of `moved` is kept here now, in the account whose
/// Maildir is `root` and whose folders are `folders`: its file, renamed by
/// a sync too, else the file of the folder for forged mail carrying its
/// Message-ID; none when the copy has not come yet.
pub fn locate(root: &Path, folders: &[Folder], moved: &Moved) -> Option<PathBuf> {
    if let Some(file) = crate::maildir::locate(&moved.file).filter(|f| folders.iter().any(|folder| folder.role == Role::Forged && f.parent().and_then(Path::parent) == Some(root.join(&folder.local).as_path()))) {
        return Some(file);
    }
    let id = moved.message_id.as_deref()?;
    let folder = folders.iter().find(|f| f.role == Role::Forged)?;
    let dir = root.join(&folder.local);
    ["cur", "new"].iter().flat_map(|sub| crate::files::read_dir(dir.join(sub)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path())).find(|path| crate::spam::labels::message_id_of(path).as_deref() == Some(id))
}

/// This device's list of the moves into forged-mail folders, one JSON line
/// each (`$XDG_STATE_HOME/sioul/forged/moved.jsonl`); a line that does not
/// read (a later Sioul's) is left out.
pub struct Moves {
    pub path: PathBuf,
}

impl Moves {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("forged").join("moved.jsonl")
    }

    /// Adds `moved` at the end.
    pub fn note(&self, moved: &[Moved]) -> std::io::Result<()> {
        use std::io::Write;
        if moved.is_empty() {
            return Ok(());
        }
        if let Some(dir) = self.path.parent() {
            crate::files::create_dir_all(dir)?;
        }
        let mut text = String::new();
        for one in moved {
            text.push_str(&serde_json::to_string(one).map_err(std::io::Error::other)?);
            text.push('\n');
        }
        let mut file = crate::files::OpenOptions::new().create(true).append(true).open(&self.path)?;
        file.write_all(text.as_bytes())
    }

    /// Every move kept, oldest first.
    pub fn all(&self) -> Vec<Moved> {
        crate::files::read_to_string(&self.path).map(|text| text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()).unwrap_or_default()
    }

    /// The moves since `since` (Unix seconds), oldest first.
    pub fn since(&self, since: i64) -> Vec<Moved> {
        self.all().into_iter().filter(|m| m.at >= since).collect()
    }

    /// The latest `sioul forged scan --move`'s moves, whatever fetches moved since.
    pub fn latest_scan(&self) -> Vec<Moved> {
        let all = self.all();
        let latest = all.iter().filter(|m| m.scan).map(|m| m.at).max();
        all.into_iter().filter(|m| m.scan && Some(m.at) == latest).collect()
    }

    /// Forgets the moves of `files` (undone, or said genuine); none of them
    /// kept, nothing is written (a device that never moved any has no list).
    pub fn forget(&self, files: &[PathBuf]) -> std::io::Result<()> {
        let all = self.all();
        if !all.iter().any(|m| files.contains(&m.file)) {
            return Ok(());
        }
        let kept: Vec<Moved> = all.into_iter().filter(|m| !files.contains(&m.file)).collect();
        let mut text = String::new();
        for one in &kept {
            text.push_str(&serde_json::to_string(one).map_err(std::io::Error::other)?);
            text.push('\n');
        }
        crate::files::write(&self.path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folders::folder;

    fn listed() -> Vec<Folder> {
        let mut listed = vec![
            folder("INBOX", Some("."), None),
            folder("INBOX.Junk", Some("."), Some(Role::Junk)),
            folder("INBOX.Trash", Some("."), Some(Role::Trash)),
            folder("INBOX.Sent", Some("."), Some(Role::Sent)),
            folder("INBOX.Archive", Some("."), Some(Role::Archive)),
            folder("INBOX.Usurpations", Some("."), None),
            folder("INBOX.Club", Some("."), None),
        ];
        listed = crate::folders::with_forged(listed, Some("INBOX.Usurpations"));
        listed
    }

    /// A message of the account "home", stored in its folder `dir` (`""`: the
    /// inbox), that borrows the identity "Exemple" from web.example.
    fn forged_item(root: &Path, dir: &str, id: &str) -> Triaged {
        let mut card = crate::card::Card::from_bytes(format!("From: Exemple <a@web.example>\r\nMessage-ID: <{id}>\r\nSubject: Votre compte\r\n\r\nx\r\n").as_bytes()).unwrap();
        card.path = Some(root.join(dir).join("cur").join(format!("{id}.eml")));
        Triaged { card, lane: Lane::Forged, trust: crate::trust::Trust::Verified, code: None, reasons: vec![Reason::Impersonation { brand: "Exemple".into(), domain: "web.example".into() }], priority: crate::config::Priority::Average, checks: None, assessment: None }
    }

    /// A move of `account`'s message `id` out of its inbox, in the log every device reads.
    fn forged_move(account: &str, id: &str) -> crate::spam::labels::ForgedMove {
        crate::spam::labels::ForgedMove { at: 1, account: account.into(), folder: "INBOX".into(), message_id: Some(id.into()), forged: "INBOX.Usurpations".into() }
    }

    /// The folder you chose takes the forged-mail role; a folder with a
    /// purpose never does, whatever was chosen.
    #[test]
    fn the_chosen_folder_takes_the_role_and_no_other() {
        let listed = listed();
        let role = |name: &str| listed.iter().find(|f| f.name == name).map(|f| f.role);
        assert_eq!(role("INBOX.Usurpations"), Some(Role::Forged));
        assert_eq!(role("INBOX.Club"), Some(Role::Other));
        let junk = crate::folders::with_forged(listed.clone(), Some("INBOX.Junk"));
        assert_eq!(junk.iter().find(|f| f.name == "INBOX.Junk").map(|f| f.role), Some(Role::Junk), "Junk stays Junk");
        assert!(crate::folders::with_forged(listed.clone(), None).iter().any(|f| f.role == Role::Forged), "unchanged without a choice");
    }

    /// The first time, a folder is chosen or made: one the server has with no
    /// other purpose may hold forged mail; Junk, the trash, the inbox or a
    /// folder the server lacks may not; a name typed goes under the inbox
    /// where the server keeps its folders there.
    #[test]
    fn the_first_time_folder_question() {
        let listed = listed();
        assert_eq!(refused(&listed, "INBOX.Usurpations"), None);
        assert_eq!(refused(&listed, "Club"), None, "as you read it");
        for (name, why) in [("INBOX.Junk", "forged-folder-purpose"), ("INBOX.Trash", "forged-folder-purpose"), ("INBOX", "forged-folder-purpose"), ("Faux", "forged-folder-missing")] {
            assert_eq!(refused(&listed, name), Some(why), "{name}");
        }
        assert_eq!(server_name(&listed, "Usurpations"), "INBOX.Usurpations");
        assert_eq!(server_name(&listed, " INBOX.Usurpations "), "INBOX.Usurpations");
        assert_eq!(server_name(&[folder("INBOX", Some("/"), None), folder("Archive", Some("/"), Some(Role::Archive))], "Usurpations"), "Usurpations");
        assert_eq!(named(&listed, "Usurpations").map(|f| f.name.as_str()), Some("INBOX.Usurpations"));
        // A name typed is refused before anything is made when it would give the folder another purpose.
        assert_eq!(refused_name("Usurpations"), None);
        for name in ["Spam", "Junk", "Trash", "Sent", "  "] {
            assert!(refused_name(name).is_some(), "{name}");
        }
        assert_eq!(suggested(&crate::i18n::Translator::new("fr")), "Usurpations");
        assert_eq!(suggested(&crate::i18n::Translator::new("en")), "Forged");
    }

    /// Choosing the folder, in the window and on the command line alike
    /// (review of the second build, SF7): one the server has, by either
    /// name; one to make under the inbox, only when asked; never one with
    /// another purpose, never an empty name, nothing made to be refused.
    #[test]
    fn the_folder_chosen_or_made() {
        let listed = listed();
        assert_eq!(choose(&listed, " Usurpations ", false), Ok(Choice::Use("INBOX.Usurpations".into())));
        assert_eq!(choose(&listed, "INBOX.Club", true), Ok(Choice::Use("INBOX.Club".into())), "there already: used, not made");
        assert_eq!(choose(&listed, "Faux", false), Err("forged-folder-missing"));
        assert_eq!(choose(&listed, "Faux", true), Ok(Choice::Make("INBOX.Faux".into())));
        assert_eq!(choose(&listed, "Junk", false), Err("forged-folder-purpose"), "the server's Junk");
        assert_eq!(choose(&listed, "Spam", true), Err("forged-folder-purpose"), "a name that would be Junk");
        assert_eq!(choose(&listed, "  ", true), Err("forged-folder-typed-empty"));
    }

    /// Forged mail moves by itself only when the account says so, apart from
    /// choosing its folder: off by default, and never into a folder with
    /// another purpose.
    #[test]
    fn forged_mail_moves_by_itself_only_when_switched_on() {
        let listed = listed();
        let mut account = crate::config::Account::imap("home", "me@example.org", "imap.example.org", 993, crate::config::Security::Tls, None);
        assert_eq!(moves_by_itself(&account, &listed, true), None, "no folder chosen");
        account.forged_folder = Some("INBOX.Usurpations".into());
        assert_eq!(moves_by_itself(&account, &listed, true), None, "a folder chosen, the switch off: only marked");
        account.forged_move = true;
        assert_eq!(moves_by_itself(&account, &listed, true), Some("INBOX.Usurpations"));
        // A device that shares settings but not the spam filter's logs: your words do not reach it (SF3).
        assert_eq!(moves_by_itself(&account, &listed, false), None, "your words do not reach this device: only marked");
        account.forged_folder = Some("INBOX.Junk".into());
        assert_eq!(moves_by_itself(&account, &listed, true), None, "never into Junk");
        let config: crate::config::Config = toml::from_str("[[account]]\nid = \"a\"\naddress = \"me@example.org\"\nforged_folder = \"INBOX.Usurpations\"\n").unwrap();
        assert!(!config.accounts[0].forged_move, "off unless written");
    }

    /// Forged mail moves out of the inbox, the archive and your own folders;
    /// never out of Junk (a provider learns a move out of it as "not spam"),
    /// Sent, the drafts, the trash, All Mail or the forged-mail folder.
    #[test]
    fn what_a_scan_reads() {
        for role in [Role::Inbox, Role::Archive, Role::Other] {
            assert!(scanned(role), "{role:?}");
        }
        for role in [Role::Junk, Role::Sent, Role::Drafts, Role::Trash, Role::All, Role::Forged] {
            assert!(!scanned(role), "{role:?}");
        }
    }

    /// What moves: a borrowed identity in the inbox, the archive or a folder
    /// of yours, with the identity it borrows. What stays, marked: a message
    /// whose domain's check alone failed (DMARC), mailing-list mail, a reply
    /// to one of your messages, what lies in Junk, the trash or the
    /// forged-mail folder, and every other lane (review of dde0aba0, B3, S3, S4).
    #[test]
    fn a_scan_plans_the_forged_lane_only() {
        let root = PathBuf::from("/mail/home");
        let listed = listed();
        let item = |dir: &str, head: &str, lane: Lane, reasons: Vec<Reason>| {
            let mut card = crate::card::Card::from_bytes(format!("{head}\r\nMessage-ID: <{}@scan.example>\r\nSubject: Votre compte\r\n\r\nx\r\n", head.len()).as_bytes()).unwrap();
            card.path = Some(root.join(dir).join("cur").join(format!("{}.eml", head.len())));
            Triaged { card, lane, trust: crate::trust::Trust::Verified, code: None, reasons, priority: crate::config::Priority::Average, checks: None, assessment: None }
        };
        let borrowed = || vec![Reason::Impersonation { brand: "Exemple".into(), domain: "web.example".into() }];
        let judged = vec![
            item("", "From: Exemple <a@web.example>", Lane::Forged, borrowed()),
            item(".Club", "From: Exemple <bb@web.example>", Lane::Forged, borrowed()),
            item("", "From: Banque <bank@bank.example>", Lane::Forged, vec![Reason::Forged]),
            item("", "From: Exemple <news@list.example>\r\nList-Id: <news.list.example>", Lane::Forged, borrowed()),
            item("", "From: Exemple Support <help@desk.example>\r\nIn-Reply-To: <ticket-1@me.example>", Lane::Forged, borrowed()),
            item(".Junk", "From: Exemple <ccc@web.example>", Lane::Forged, borrowed()),
            item(".Trash", "From: Exemple <dddd@web.example>", Lane::Forged, borrowed()),
            item(".Usurpations", "From: Exemple <eeeee@web.example>", Lane::Forged, borrowed()),
            item("", "From: Jane <jane@example.org>", Lane::People, vec![]),
            item(".Club", "From: Spam <win@lottery.example>", Lane::SetAside, vec![]),
        ];
        let remembered = Remembered { sent: ["ticket-1@me.example".to_string()].into(), ..Remembered::default() };
        let planned = plan("home", &root, &listed, &judged, &remembered, &crate::words::Words::builtin().brands);
        let said: Vec<(&str, Option<&str>, &str)> = planned.iter().map(|p| (p.from.as_str(), p.claims.as_deref(), p.domain.as_str())).collect();
        assert_eq!(said, vec![("INBOX", Some("Exemple"), "web.example"), ("INBOX.Club", Some("Exemple"), "web.example")]);
        assert!(planned.iter().all(|p| p.account == "home"));
        // Without the Sent copy, the help desk's reply is a stranger's claim like any other.
        assert_eq!(plan("home", &root, &listed, &judged, &Default::default(), &crate::words::Words::builtin().brands).len(), 3);
    }

    /// A brand that only marks (`brands.marks_only`: the brand data is not
    /// sure of it, or you said so) is set aside in the Forged lane and stays
    /// where it arrived; a brand of high confidence, your own domain and a
    /// name you take out of the list move (the decision of 13 December 2026:
    /// only high-confidence brands move mail).
    #[test]
    fn a_brand_that_only_marks_never_moves() {
        let root = PathBuf::from("/mail/home");
        let listed = listed();
        let item = |n: usize, brand: &str| {
            let mut card = crate::card::Card::from_bytes(format!("From: {brand} <a{n}@web.example>\r\nMessage-ID: <m{n}@web.example>\r\nSubject: Votre compte\r\n\r\nx\r\n").as_bytes()).unwrap();
            card.path = Some(root.join("cur").join(format!("{n}.eml")));
            Triaged { card, lane: Lane::Forged, trust: crate::trust::Trust::Verified, code: None, reasons: vec![Reason::Impersonation { brand: brand.into(), domain: "web.example".into() }], priority: crate::config::Priority::Average, checks: None, assessment: None }
        };
        let judged = vec![item(1, "Exemple"), item(2, "Marque Exemple"), item(3, "janedoe.example")];
        let config: crate::config::Config = toml::from_str(
            "[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { Exemple = [\"exemple.example\"], \"Marque Exemple\" = [\"marque.example\"] }\n[words.brands.marks_only]\nadd = [\"MARQUE EXEMPLE\"]\n",
        )
        .unwrap();
        let words = crate::words::Words::of(&config);
        assert!(!moves_claim(&words.brands, "Marque Exemple") && moves_claim(&words.brands, "Exemple"));
        let moving = |brands: &crate::words::BrandWords| plan("home", &root, &listed, &judged, &Remembered::default(), brands).into_iter().filter_map(|p| p.claims).collect::<Vec<_>>();
        assert_eq!(moving(&words.brands), vec!["Exemple".to_string(), "janedoe.example".to_string()]);
        // Taken out of the list, its fakes move too.
        let mut all = words.brands.clone();
        all.marks_only.clear();
        assert_eq!(moving(&all).len(), 3);
        // The shipped data: a brand below high confidence marks, one of high confidence moves.
        let shipped = crate::brands::shipped();
        let france = crate::words::Words::builtin();
        let unsure = shipped.in_use(&["FR".to_string()]).find(|b| !b.moves()).expect("a French or worldwide brand below high confidence");
        let sure = shipped.in_use(&["FR".to_string()]).find(|b| b.moves() && b.confidence == Some(crate::brands::Confidence::High)).unwrap();
        assert!(!moves_claim(&france.brands, &unsure.claim_names[0]), "{}", unsure.id);
        assert!(moves_claim(&france.brands, &sure.claim_names[0]), "{}", sure.id);
    }

    /// A move is kept whether the server said where the message went or not
    /// (no UIDPLUS: its file before, found again by its Message-ID), and the
    /// message is found again in the folder for forged mail by that id
    /// (review of dde0aba0, S1).
    #[test]
    fn moves_are_kept_without_uidplus_and_found_by_their_id() {
        let dir = std::env::temp_dir().join(format!("sioul-forged-locate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("home");
        let listed = listed();
        let planned = |file: &str| Planned { account: "home".into(), file: root.join("cur").join(file), from: "INBOX".into(), claims: Some("Exemple".into()), domain: "web.example".into() };
        let (a, b) = (planned("1.eml"), planned("2.eml"));
        let after = root.join(".Usurpations").join("cur").join("9.eml");
        let kept = moved(&[a.clone(), b.clone()], &[Some("a@web.example".into()), Some("b@web.example".into())], &[a.file.clone(), b.file.clone()], &[(a.file.clone(), after.clone())], 50, true);
        // The server refused the second: only what moved is kept.
        let part = moved(&[a.clone(), b.clone()], &[Some("a@web.example".into()), Some("b@web.example".into())], &[a.file.clone()], &[(a.file.clone(), after.clone())], 50, true);
        assert_eq!(part.iter().map(|m| m.file.clone()).collect::<Vec<_>>(), [after.clone()]);
        assert_eq!(kept.iter().map(|m| (m.file.clone(), m.scan)).collect::<Vec<_>>(), vec![(after, true), (b.file.clone(), true)], "both kept, the second where it was");
        // The second's copy came into the folder for forged mail under a name of its own: found by its id.
        std::fs::create_dir_all(root.join(".Usurpations").join("cur")).unwrap();
        let there = root.join(".Usurpations").join("cur").join("7.eml");
        std::fs::write(&there, "From: Exemple <b@web.example>\r\nMessage-ID: <b@web.example>\r\nSubject: x\r\n\r\nx\r\n").unwrap();
        assert_eq!(locate(&root, &listed, &kept[1]), Some(there));
        assert_eq!(locate(&root, &listed, &kept[0]), None, "not come yet");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A message moved into the forged-mail folder before, on any device, and
    /// found again in the inbox is never planned again; another account's
    /// moves say nothing of it (review of dde0aba0, B2).
    #[test]
    fn what_you_moved_back_never_moves_again() {
        let root = PathBuf::from("/mail/home");
        let listed = listed();
        let judged = vec![forged_item(&root, "", "back@web.example"), forged_item(&root, "", "new@web.example"), forged_item(&root, ".Usurpations", "there@web.example")];
        let moves = [forged_move("home", "back@web.example"), forged_move("home", "there@web.example"), forged_move("work", "new@web.example")];
        let remembered = Remembered::of(Default::default(), &moves, "home");
        assert_eq!(plan("home", &root, &listed, &judged, &remembered, &crate::words::Words::builtin().brands).iter().map(|p| p.file.clone()).collect::<Vec<_>>(), vec![root.join("cur").join("new@web.example.eml")]);
    }

    /// What a fetch remembers is read only when it fetched forged mail (N3),
    /// and then planned as `plan` plans it.
    #[test]
    fn a_fetch_without_forged_mail_reads_nothing_more() {
        let root = PathBuf::from("/mail/home");
        let listed = listed();
        let mut plain = forged_item(&root, "", "plain@web.example");
        plain.lane = Lane::Screener;
        let read = std::cell::Cell::new(0);
        let remember = || {
            read.set(read.get() + 1);
            Remembered::default()
        };
        assert!(plan_lazily("home", &root, &listed, std::slice::from_ref(&plain), remember, &crate::words::Words::builtin().brands).is_empty());
        assert_eq!(read.get(), 0, "nothing forged: nothing read");
        let judged = vec![plain, forged_item(&root, "", "fake@web.example")];
        let planned = plan_lazily("home", &root, &listed, &judged, remember, &crate::words::Words::builtin().brands);
        assert_eq!((planned.len(), read.get()), (1, 1));
        assert_eq!(planned, plan("home", &root, &listed, &judged, &Remembered::default(), &crate::words::Words::builtin().brands));
    }

    /// A message without a Message-ID never moves by itself: moved back, it
    /// could not be told from a new one, and would move again at each fetch
    /// (review of the second build, N5). It stays marked in its lane.
    #[test]
    fn a_message_without_an_id_stays_marked() {
        let root = PathBuf::from("/mail/home");
        let mut nameless = forged_item(&root, "", "x@web.example");
        nameless.card.message_id = None;
        let mut blank = forged_item(&root, "", "y@web.example");
        blank.card.message_id = Some("<>".into());
        assert!(plan("home", &root, &listed(), &[nameless, blank], &Remembered::default(), &crate::words::Words::builtin().brands).is_empty());
    }

    /// Your word "It is genuine" on a message this device moved into the
    /// folder for forged mail brings it back where it came from; one another
    /// device moved, or with no such word, or "It is forged" said since,
    /// stays (third review, 6).
    #[test]
    fn your_word_brings_back_what_this_device_moved() {
        let root = PathBuf::from("/mail/home");
        let card = |id: &str| forged_item(&root, ".Usurpations", id).card;
        let mine = |id: &str, from: &str| crate::spam::labels::ForgedMove { folder: from.into(), ..forged_move("home", id) };
        let in_folder = vec![card("said@web.example"), card("other-device@web.example"), card("unsaid@web.example"), card("archived@web.example")];
        let own = [mine("said@web.example", "INBOX"), mine("unsaid@web.example", "INBOX"), mine("archived@web.example", "INBOX.Archive")];
        let genuine = ["said@web.example", "other-device@web.example", "archived@web.example"];
        let said = |c: &crate::card::Card| c.message_id.as_deref().is_some_and(|id| genuine.contains(&crate::mailindex::bare_id(id).as_str()));
        let back = back_on_your_word(&own, &in_folder, said);
        assert_eq!(back, vec![(in_folder[0].path.clone().unwrap(), "INBOX".to_string()), (in_folder[3].path.clone().unwrap(), "INBOX.Archive".to_string())]);
    }

    /// A copy found outside the folder of a message moved before is no word
    /// of yours: a second copy of a moved fake come into the inbox (two
    /// aliases, a resend), a fake you keep in the archive, what `sioul forged
    /// undo` put back. It is never moved again (review of the second build,
    /// SF1). `plan` is all a fetch or a scan asks of the moves of before;
    /// nothing here reads or writes the label log, and the command line's
    /// `a_copy_found_again_is_never_your_word` shows no word is written.
    #[test]
    fn a_copy_of_a_moved_message_stays_forged() {
        let root = PathBuf::from("/mail/home");
        let listed = listed();
        let judged = vec![forged_item(&root, ".Usurpations", "x@web.example"), forged_item(&root, "", "x@web.example"), forged_item(&root, ".Archive", "kept@web.example"), forged_item(&root, "", "undone@web.example")];
        let moves = [forged_move("home", "x@web.example"), forged_move("home", "kept@web.example"), forged_move("home", "undone@web.example")];
        let remembered = Remembered::of(Default::default(), &moves, "home");
        assert!(plan("home", &root, &listed, &judged, &remembered, &crate::words::Words::builtin().brands).is_empty(), "never moved again");
    }

    /// "It is genuine": the sender's domain joins the identity's domains, or
    /// the identity is added with it; said twice, written once.
    #[test]
    fn genuine_adds_the_domain_to_the_identity() {
        let named = vec![("Banque Exemple".to_string(), vec!["banque-exemple.example".to_string()])];
        let once = with_domain(named.clone(), "banque exemple", "survey.example");
        assert_eq!(once[0].1, vec!["banque-exemple.example".to_string(), "survey.example".to_string()]);
        assert_eq!(with_domain(once.clone(), "Banque Exemple", "SURVEY.example"), once, "once only");
        let added = with_domain(named.clone(), "example.org", "partner.example");
        assert_eq!(added.last(), Some(&("example.org".to_string(), vec!["partner.example".to_string()])));
        // Undo takes it out again, and an identity left with no domain goes.
        assert_eq!(without_domain(once, "Banque Exemple", "survey.example"), named);
        assert_eq!(without_domain(added, "example.org", "partner.example"), named);
    }

    /// "It is genuine" lets a domain pass for an identity only for a sender
    /// its domain proved, never a domain millions share, never your own
    /// address used as a name (review of dde0aba0, S2).
    #[test]
    fn genuine_vouches_for_proven_domains_of_their_own() {
        use crate::trust::Trust;
        let shared = vec!["gmail.example".to_string()];
        assert!(vouches("Exemple", "survey.example", Trust::Verified, &shared));
        assert!(!vouches("Exemple", "survey.example", Trust::Unverified, &shared), "not proven");
        assert!(!vouches("Exemple", "Gmail.example", Trust::Verified, &shared), "a domain millions share");
        assert!(!vouches("me@janedoe.example", "web.example", Trust::Verified, &shared), "your own address as a name");
    }

    /// Written to a configuration: the next words read it, and the message's
    /// shape passes from that domain while it is still caught from others.
    #[test]
    fn genuine_is_written_in_your_words() {
        let dir = std::env::temp_dir().join(format!("sioul-forged-genuine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\"] }\n").unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        let before = crate::words::Words::of(&config);
        assert!(crate::lookalike::impersonation(&before.brands, Some("Banque Exemple via Institut"), Some("survey.example"), &[]).is_some());
        assert!(vouch_for(&path, &config, "Banque Exemple", "survey.example").unwrap());
        let config = crate::config::Config::load(&path).unwrap();
        let after = crate::words::Words::of(&config);
        assert_eq!(crate::lookalike::impersonation(&after.brands, Some("Banque Exemple via Institut"), Some("survey.example"), &[]), None);
        assert!(crate::lookalike::impersonation(&after.brands, Some("Banque Exemple"), Some("phish.example"), &[]).is_some());
        assert!(!vouch_for(&path, &config, "Banque Exemple", "survey.example").unwrap(), "said twice: nothing more to undo");
        assert!(!vouch_for(&path, &config, "Banque Exemple", "gmail.com").unwrap(), "never a domain millions share");
        // Kept as a fact of its own, apart from the brands (review 2, SF6).
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[words.brands.genuine]") && text.contains("survey.example"), "{text}");
        assert_eq!(after.brands.genuine, vec![("Banque Exemple".to_string(), vec!["survey.example".to_string()])]);
        // Undo: the configuration as it was before (review of dde0aba0, S2).
        unvouch(&path, &config, "Banque Exemple", "survey.example").unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        let undone = crate::words::Words::of(&config);
        assert!(crate::lookalike::impersonation(&undone.brands, Some("Banque Exemple via Institut"), Some("survey.example"), &[]).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "It is forged" after "It is genuine": the sender's domain, which the
    /// first let pass for the identity, leaves every identity your words
    /// added it to, and the message's shape is caught from it again; an
    /// identity's shipped domains stay; Undo puts it back (review of the
    /// second build, SF2). Only a domain that proved the message is taken out.
    #[test]
    fn it_is_forged_takes_back_the_vouch() {
        use crate::trust::Trust;
        assert!(unvouches("survey.example", Trust::Verified));
        assert!(!unvouches("survey.example", Trust::Unverified), "an address anyone may write");
        assert!(!unvouches("survey.example", Trust::Forged));
        assert!(!unvouches(" ", Trust::Verified));
        let dir = std::env::temp_dir().join(format!("sioul-forged-unvouch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\"], \"Atelier\" = [\"survey.example\"] }\n").unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        assert!(vouch_for(&path, &config, "Banque Exemple", "survey.example").unwrap());
        let config = crate::config::Config::load(&path).unwrap();
        assert_eq!(crate::lookalike::impersonation(&crate::words::Words::of(&config).brands, Some("Banque Exemple"), Some("survey.example"), &[]), None, "genuine: it passes");
        let mut left = unvouch_domain(&path, &config, "Survey.example.").unwrap();
        left.sort();
        assert_eq!(left, vec!["Atelier".to_string(), "Banque Exemple".to_string()]);
        let config = crate::config::Config::load(&path).unwrap();
        let words = crate::words::Words::of(&config);
        assert!(crate::lookalike::impersonation(&words.brands, Some("Banque Exemple"), Some("survey.example"), &[]).is_some(), "forged: caught again");
        assert!(words.brands.brands.iter().all(|(_, domains)| !domains.iter().any(|d| d == "survey.example")), "listed under no identity");
        assert!(words.brands.brands.iter().any(|(name, domains)| name == "Banque Exemple" && domains.iter().any(|d| d == "banque-exemple.example")), "its own domain stays");
        assert!(unvouch_domain(&path, &config, "survey.example").unwrap().is_empty(), "said twice: nothing more to undo");
        // Undo: each identity it left lets it pass again.
        for name in ["Banque Exemple", "Atelier"] {
            vouch_for(&path, &crate::config::Config::load(&path).unwrap(), name, "survey.example").unwrap();
        }
        let config = crate::config::Config::load(&path).unwrap();
        assert_eq!(crate::lookalike::impersonation(&crate::words::Words::of(&config).brands, Some("Banque Exemple"), Some("survey.example"), &[]), None);
        // A domain an identity ships with never leaves it.
        let shipped = vec![("Exemple".to_string(), vec!["exemple.example".to_string()])];
        let (kept, left) = without_vouched(vec![("Exemple".to_string(), vec!["exemple.example".to_string()])], &shipped, "exemple.example");
        assert_eq!((kept, left), (shipped.clone(), Vec::<String>::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What you said genuine outlives the brand data it was said over: a name
    /// the data no longer has makes no identity of your word, so the brand's
    /// own mail never claims it; where the name is, the domain joins it
    /// (review 2, SF6).
    #[test]
    fn a_vouch_never_becomes_an_identity_of_its_own() {
        let dir = std::env::temp_dir().join(format!("sioul-forged-vouch-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        // Said genuine over a brand a later release no longer ships ("Marque Disparue"), and over one it ships (Temu).
        std::fs::write(&path, "[words]\nlanguages = [\"fr\"]\ncountries = [\"FR\"]\n[words.brands.genuine]\nadd = { \"Marque Disparue\" = [\"partner.example\"], Temu = [\"partner.example\"] }\n").unwrap();
        let words = crate::words::Words::of(&crate::config::Config::load(&path).unwrap());
        assert!(!words.brands.brands.iter().any(|(n, _)| n == "Marque Disparue"), "no identity made of your word");
        assert_eq!(crate::lookalike::impersonation(&words.brands, Some("Marque Disparue"), Some("marque-disparue.example"), &[]), None, "its own mail claims nothing");
        let temu = words.brands.brands.iter().find(|(n, _)| n == "Temu").map(|(_, d)| d.clone()).unwrap();
        assert!(temu.contains(&"temu.com".to_string()) && temu.contains(&"partner.example".to_string()), "{temu:?}");
        assert_eq!(crate::lookalike::impersonation(&words.brands, Some("Temu"), Some("partner.example"), &[]), None);
        assert!(crate::lookalike::impersonation(&words.brands, Some("Temu"), Some("phish.example"), &[]).is_some());
        // Vouched and undone: the brands as they were.
        let config = crate::config::Config::load(&path).unwrap();
        assert!(vouch_for(&path, &config, "Temu", "colis.example").unwrap());
        let config = crate::config::Config::load(&path).unwrap();
        unvouch(&path, &config, "Temu", "colis.example").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("colis.example") && text.contains("partner.example"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Words crossing between two devices (third review, 2): the phone,
    /// offline, said "It is genuine" (the domain let pass for the identity),
    /// the computer then said "It is forged" of a message from that domain
    /// before the phone's words came. Once both devices' lines and words are
    /// in one place (an exchange), the newest line settles it: taken out,
    /// once; said the other way round, kept; a domain you added in the Words
    /// tab, which no line let pass, kept.
    #[test]
    fn crossing_words_end_as_the_newest_says() {
        use crate::spam::labels::{Vouch, append_to, own_log, read_vouches_in};
        let dir = std::env::temp_dir().join(format!("sioul-forged-crossed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        // The settings as the exchange merged them: the phone's vouch, and a domain added by hand.
        std::fs::write(&path, "[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\", \"survey.example\", \"partner.example\"] }\n").unwrap();
        let state = dir.join("state");
        let line = |at: i64, brand: Option<&str>, domain: &str, passes: bool| Vouch { at, brand: brand.map(str::to_string), domain: domain.into(), passes };
        append_to(&own_log(&state, "phone"), &line(10, Some("Banque Exemple"), "survey.example", true)).unwrap();
        append_to(&own_log(&state, "desk"), &line(20, None, "survey.example", false)).unwrap();
        append_to(&own_log(&state, "desk"), &line(20, None, "partner.example", false)).unwrap();
        let vouches = read_vouches_in(&state);
        let config = crate::config::Config::load(&path).unwrap();
        assert_eq!(settle_vouches(&path, &config, &vouches).unwrap(), vec![("Banque Exemple".to_string(), "survey.example".to_string())]);
        let config = crate::config::Config::load(&path).unwrap();
        let words = crate::words::Words::of(&config);
        assert!(crate::lookalike::impersonation(&words.brands, Some("Banque Exemple"), Some("survey.example"), &[]).is_some(), "caught again on every device");
        assert_eq!(crate::lookalike::impersonation(&words.brands, Some("Banque Exemple"), Some("partner.example"), &[]), None, "added by hand: kept");
        assert!(settle_vouches(&path, &config, &vouches).unwrap().is_empty(), "settled again: nothing more");
        // The other way round: "It is genuine" said last wins.
        let yours = vec![("Banque Exemple".to_string(), vec!["survey.example".to_string()])];
        assert!(crossed(&[line(10, None, "survey.example", false), line(20, Some("Banque Exemple"), "survey.example", true)], &yours, &[]).is_empty());
        // Another identity's line says nothing of this one.
        assert!(crossed(&[line(10, Some("Banque Exemple"), "survey.example", true), line(20, Some("Autre"), "survey.example", false)], &yours, &[]).is_empty());
        // Where "It is genuine" writes since review 2 (SF6), what you said genuine: taken out the same way.
        std::fs::write(&path, "[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { \"Banque Exemple\" = [\"banque-exemple.example\"] }\n[words.brands.genuine]\nadd = { \"Banque Exemple\" = [\"survey.example\"] }\n").unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        assert_eq!(crate::lookalike::impersonation(&crate::words::Words::of(&config).brands, Some("Banque Exemple"), Some("survey.example"), &[]), None, "said genuine: let pass");
        assert_eq!(settle_vouches(&path, &config, &vouches).unwrap(), vec![("Banque Exemple".to_string(), "survey.example".to_string())]);
        let config = crate::config::Config::load(&path).unwrap();
        assert!(crate::lookalike::impersonation(&crate::words::Words::of(&config).brands, Some("Banque Exemple"), Some("survey.example"), &[]).is_some(), "said genuine, then forged: caught again");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("survey.example"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The moves kept for undoing: noted, read since a moment, forgotten once undone.
    #[test]
    fn moves_are_kept_to_be_undone() {
        let dir = std::env::temp_dir().join(format!("sioul-forged-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let moves = Moves { path: dir.join("moved.jsonl") };
        // No list yet ("It is genuine" on a device that never moved any): nothing to forget, nothing written.
        moves.forget(&[PathBuf::from("/a")]).unwrap();
        assert!(!dir.exists());
        let one = |at: i64, file: &str| Moved { at, account: "home".into(), from: "INBOX".into(), message_id: Some(format!("{file}@web.example")), file: PathBuf::from(file), scan: true };
        moves.note(&[one(10, "/a"), one(20, "/b")]).unwrap();
        moves.note(&[one(30, "/c")]).unwrap();
        // A fetch's move after the scan: `undo` still takes the scan's (review of dde0aba0, S1).
        moves.note(&[Moved { scan: false, ..one(40, "/d") }]).unwrap();
        assert_eq!(moves.latest_scan().iter().map(|m| m.at).collect::<Vec<_>>(), vec![30]);
        moves.forget(&[PathBuf::from("/d")]).unwrap();
        assert_eq!(moves.all().len(), 3);
        assert_eq!(moves.since(20).iter().map(|m| m.file.clone()).collect::<Vec<_>>(), vec![PathBuf::from("/b"), PathBuf::from("/c")]);
        moves.forget(&[PathBuf::from("/b")]).unwrap();
        assert_eq!(moves.all().iter().map(|m| m.at).collect::<Vec<_>>(), vec![10, 30]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
