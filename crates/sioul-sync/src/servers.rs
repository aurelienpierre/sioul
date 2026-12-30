// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The servers of an account that exists, corrected (docs/client.md, "An
//! account's servers"): a name mistyped, a provider that renamed its
//! servers, another port. The window's « Servers… » and `sioul account
//! servers` do it here, in the same order.
//!
//! The password is typed again with them: it goes to the servers named
//! there and nowhere else (`bound`), and both are signed in to before
//! anything is kept, as for an account added.
//!
//! **The same mailbox, or nothing.** The sync takes a server's list of a
//! folder for the truth: against another mailbox, mail kept here that it
//! does not hold would leave this device as if deleted there. So the inbox
//! under the new servers must be the one this device knows (`same_inbox`),
//! else nothing changes and the person is told to add it as an account of
//! its own. An account never fetched here has nothing to lose.

use crate::fetch::block_on;
use crate::imap::{self, COMMAND, Server};
use crate::{SyncError, secret};
use futures_util::StreamExt;
use sioul_core::config::{self, Account, AccountKind, Security};
use sioul_core::i18n::Translator;
use sioul_core::mailfind;
use std::collections::BTreeMap;
use std::path::Path;

/// The servers an account is corrected to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Servers {
    pub host: String,
    /// None: the usual port for its encryption.
    pub port: Option<u16>,
    pub security: Security,
    /// The name it logs in with; "" for its address.
    pub login: String,
    /// The sending server; None: found again at the first message sent.
    pub sending: Option<(String, Option<u16>, Security)>,
}

impl Servers {
    /// `account` with these servers, the rest of it as it is.
    fn on(&self, account: &Account) -> Account {
        let login = self.login.trim();
        let mut changed = account.clone();
        changed.host = Some(self.host.trim().to_string());
        (changed.port, changed.security) = (self.port, self.security);
        changed.username = (!login.is_empty() && account.address.as_deref() != Some(login)).then(|| login.to_string());
        (changed.smtp_host, changed.smtp_port, changed.smtp_security) = match &self.sending {
            Some((host, port, security)) => (Some(host.trim().to_string()), *port, *security),
            None => (None, None, Security::default()),
        };
        changed
    }
}

/// How many of the newest messages kept here are looked for under the new servers.
const LOOKED_FOR: usize = 20;

/// The newest messages of the account's inbox kept here under the numbering its sync left, by
/// their UID, each with its address (`mid:…`); those without a Message-ID left out, since a
/// digest's name is the account's own.
fn newest_here(account: &Account, validity: u32) -> BTreeMap<u32, String> {
    let mut files = crate::renumbered::numbered(&account.maildir_path());
    files.retain(|(_, origin)| origin.validity == validity);
    files.sort_by_key(|(_, origin)| std::cmp::Reverse(origin.uid));
    files
        .into_iter()
        .filter_map(|(path, origin)| Some((origin.uid, mailfind::address_of_file(&account.id, &path)?)))
        .filter(|(_, address)| !address.starts_with(mailfind::DIGEST_SCHEME))
        .take(LOOKED_FOR)
        .collect()
}

/// Whether the inbox examined (`validity`, and the addresses `there` of the UIDs asked) is the one
/// this device knows: the same numbering, and one at least of the messages kept here under the
/// same number there. Its numbering alone does not say so: many servers number from 1. Nothing
/// kept to compare: the same numbering is enough.
fn known(recorded: Option<(u32, u32)>, here: &BTreeMap<u32, String>, validity: Option<u32>, there: &BTreeMap<u32, String>) -> bool {
    match recorded {
        None => true,
        Some((_, 0)) if here.is_empty() => true,
        Some((ours, _)) => validity == Some(ours) && (here.is_empty() || here.iter().any(|(uid, address)| there.get(uid) == Some(address))),
    }
}

/// The inbox under `changed`'s servers, signed in to with `password`, read-only: whether it is the
/// one this device knows for the account (`known`).
fn same_inbox(changed: &Account, password: &str) -> Result<bool, SyncError> {
    let recorded = crate::fetch::inbox_stopped(changed);
    let here = recorded.map(|(validity, _)| newest_here(changed, validity)).unwrap_or_default();
    let server = Server::of(changed)?;
    block_on(async {
        let mut session = imap::open_by_person(&server, password).await?;
        let inbox = imap::within(COMMAND, session.examine("INBOX")).await?.map_err(imap::server)?;
        let mut there = BTreeMap::new();
        if !here.is_empty() {
            let set = here.keys().map(u32::to_string).collect::<Vec<_>>().join(",");
            let mut fetches = imap::within(COMMAND, session.uid_fetch(&set, "(UID BODY.PEEK[HEADER.FIELDS (MESSAGE-ID)])")).await?.map_err(imap::server)?;
            while let Some(fetch) = imap::within(COMMAND, fetches.next()).await? {
                let fetch = fetch.map_err(imap::server)?;
                if let (Some(uid), Some(header)) = (fetch.uid, fetch.header()) {
                    there.insert(uid, mailfind::address_of(&changed.id, header));
                }
            }
        }
        let _ = session.logout().await;
        Ok(known(recorded, &here, inbox.uid_validity, &there))
    })
}

/// The account `id` of the configuration at `path`, its servers corrected to `servers`: both
/// signed in to with `password`, the inbox found to be the one known here, the password kept for
/// them, then the settings written, last. Any refusal before, said in words: nothing has changed.
/// The account as it is now.
pub fn correct(path: &Path, id: &str, servers: &Servers, password: &str, tr: &Translator) -> Result<Account, String> {
    let said = |key: &str, name: &str, value: String| {
        let mut args = sioul_core::i18n::args();
        args.set(name.to_string(), value);
        tr.text(key, Some(&args))
    };
    let words = |e: SyncError| e.sentence(tr, id);
    let config = config::Config::load(path).map_err(|e| e.to_string())?;
    let account = config.every_account().find(|a| a.id == id).ok_or_else(|| said("account-unknown", "id", id.to_string()))?;
    let microsofts = |host: &str| crate::microsoft::is_imap_host(host.trim());
    // Signed in with Google or Microsoft: their servers are theirs, and no password goes there.
    if account.kind != AccountKind::Imap || account.auth.is_some() || account.host.as_deref().is_some_and(microsofts) || microsofts(&servers.host) {
        return Err(said("account-servers-not-password", "account", id.to_string()));
    }
    if servers.host.trim().is_empty() {
        return Err(words(SyncError::NoServer));
    }
    let changed = servers.on(account);
    let password = crate::tidy_password(changed.host.as_deref().unwrap_or(""), password);
    if !same_inbox(&changed, &password).map_err(words)? {
        return Err(tr.text("account-servers-other-mailbox", None));
    }
    if changed.smtp_host.is_some() {
        crate::send::test(&changed, &password).map_err(|e| said("account-servers-sending-refused", "problem", words(e)))?;
    }
    secret::save(&changed, &password).map_err(words)?;
    config::set_servers(path, &changed)?;
    // The password kept for the server left behind, unless another account signs in there with it.
    let left = secret::user_of(account).ok();
    let still_used = secret::user_of(&changed).ok() == left || config.every_account().any(|a| a.id != id && secret::user_of(a).ok() == left);
    if !still_used && let Err(e) = secret::forget(account) {
        eprintln!("sioul: {id}: the password of its former server stays in the keyring: {}", words(e));
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        let mut account = Account::imap("home", "me@example.org", "imap.old.example", 993, Security::Tls, Some("customer-7"));
        account.smtp_host = Some("smtp.old.example".into());
        account.smtp_port = Some(465);
        account
    }

    #[test]
    fn only_the_servers_and_the_login_change() {
        let servers = Servers { host: " imap.new.example ".into(), port: Some(143), security: Security::Starttls, login: "me@example.org".into(), sending: None };
        let changed = servers.on(&account());
        assert_eq!((changed.host.as_deref(), changed.port, changed.security), (Some("imap.new.example"), Some(143), Security::Starttls));
        assert_eq!(changed.username, None, "its address: no user name of its own");
        assert_eq!((changed.smtp_host, changed.smtp_port), (None, None), "found again at the first message sent");
        assert_eq!((changed.id.as_str(), changed.address.as_deref()), ("home", Some("me@example.org")));
        let sending = Servers { login: "customer-8".into(), sending: Some(("smtp.new.example".into(), None, Security::Starttls)), ..servers };
        let changed = sending.on(&account());
        assert_eq!((changed.username.as_deref(), changed.smtp_host.as_deref(), changed.smtp_port_or_default()), (Some("customer-8"), Some("smtp.new.example"), 587));
    }

    /// The sync would take what another mailbox does not hold for deleted: only the inbox this
    /// device knows passes.
    #[test]
    fn another_mailbox_is_never_taken_for_this_one() {
        let of = |list: &[(u32, &str)]| list.iter().map(|(uid, id)| (*uid, format!("mid:{id}"))).collect::<BTreeMap<u32, String>>();
        let here = of(&[(41, "a@example.org"), (42, "b@example.org")]);
        assert!(known(None, &of(&[]), Some(9), &of(&[])), "never fetched here: nothing to lose");
        assert!(known(Some((1, 42)), &here, Some(1), &of(&[(41, "a@example.org")])), "one deleted since");
        assert!(!known(Some((1, 42)), &here, Some(1), &of(&[(41, "x@example.net"), (42, "y@example.net")])), "the same numbering, another mailbox's mail");
        assert!(!known(Some((1, 42)), &here, Some(1), &of(&[])), "an empty mailbox");
        assert!(!known(Some((7, 42)), &here, Some(8), &here), "another numbering");
        assert!(!known(Some((7, 42)), &here, None, &here), "its numbering unsaid");
        assert!(known(Some((7, 42)), &of(&[]), Some(7), &of(&[])) && !known(Some((7, 42)), &of(&[]), Some(8), &of(&[])), "nothing kept to compare: its numbering");
    }

    /// Refused before any server is asked: nothing written.
    #[test]
    fn an_account_signed_in_elsewhere_keeps_its_servers() {
        let dir = std::env::temp_dir().join(format!("sioul-servers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[[account]]\nid = \"g\"\nkind = \"imap\"\naddress = \"me@gmail.com\"\nhost = \"imap.gmail.com\"\nauth = \"google\"\n").unwrap();
        let before = std::fs::read(&path).unwrap();
        let tr = Translator::new("en");
        let to = Servers { host: "imap.new.example".into(), ..Servers::default() };
        let said = correct(&path, "g", &to, "stand-in", &tr).unwrap_err();
        assert!(said.contains('g') && !said.contains("account-servers"), "{said}");
        assert!(correct(&path, "nobody", &to, "stand-in", &tr).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
