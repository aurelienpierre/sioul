// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sending: SMTP submission (RFC 6409), over TLS from the first byte (465,
//! RFC 8314) or upgraded by STARTTLS (587), with the account's login and
//! password, or an access token (`AUTH XOAUTH2`) for an account signed in
//! with Google or Microsoft; then a copy into Sent with `APPEND`, except at
//! Gmail and at Microsoft, which file their own.
//!
//! Building a message and sending it are two steps. A message signed with a
//! key kept here is built when it leaves, at the end of its ten seconds
//! ([`send_draft`]). One signed with your security key is built at Send, in
//! the writing window, with its PIN and maybe a touch ([`build_draft`] with the
//! key), and sent as built once its ten seconds are gone ([`send_built`]).

use crate::SyncError;
use crate::fetch::block_on;
use crate::imap::{self, COMMAND, Server};
use crate::mailbox;
use crate::sasl::{self, OAuth};
use mail_send::SmtpClientBuilder;
use mail_send::smtp::AssertReply;
use mail_send::smtp::message::Parameters;
use sioul_core::compose::{self, Draft, DraftKind, Outgoing};
use sioul_core::config::{self, Account, Security};
use sioul_core::connections::{Line, Log};
use sioul_core::folders::Role;
use sioul_core::i18n::Translator;
use sioul_core::pgp::{self, Place};
use sioul_core::securitykey::{self, CardAccess, CardError, CardSigner, Purpose};
use sioul_core::smime::own::{self as smime_own, Mine};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SMTP: Duration = Duration::from_secs(60);

/// How long the server's word on a message given whole is waited for: RFC
/// 5321 §4.5.3.2.6 asks for ten minutes, a server that looks into each
/// message before it answers taking more than one.
const TAKEN: Duration = Duration::from_secs(10 * 60);

/// The name Sioul gives the sending server for itself: not this computer's
/// name, which providers copy into the message's Received header for
/// everyone to read, but an address literal, as RFC 5321 §4.1.4 allows a
/// client without a name to give.
const HELO: &str = "[127.0.0.1]";

/// Sends a draft from its account: the sending server is found first when the
/// account has none (`with_smtp`), and kept in the configuration at
/// `config_path` once it took the message. A `NotFiled` error means it was
/// sent all the same. A draft your security key signs is not sent from
/// here: it is built at Send, in the writing window. A sending server moved
/// on the way (`send_kept`) is told in `moved`, for the status line.
pub fn send_draft(config_path: &Path, account: &Account, password: &str, draft: &Draft, tr: &Translator, moved: &mut Option<Moved>) -> Result<(), SyncError> {
    send_draft_as(config_path, account, password, draft, tr, moved, &mut None)
}

/// `send_draft`, saying in `sent` the Message-ID the message went out with
/// (bare), once it is built: what the window ties to the tasks its draft was
/// for, so that "Send marks the task done" finds them.
pub fn send_draft_as(config_path: &Path, account: &Account, password: &str, draft: &Draft, tr: &Translator, moved: &mut Option<Moved>, sent: &mut Option<String>) -> Result<(), SyncError> {
    let (account, found) = with_smtp(account)?;
    // The other addresses this account sends an invitation from (its aliases a calendar server lists).
    let sends_as: Vec<String> = sioul_core::config::Config::load(config_path).map(|config| sioul_core::agenda::sending_addresses(&config).into_iter().filter(|s| s.account == account.id).map(|s| s.address).collect()).unwrap_or_default();
    let outgoing = build_draft_with(&pgp::Keys::load(), &account, draft, tr, None, &sends_as).map_err(|e| e.into_sync(tr))?;
    *sent = sioul_core::compose::message_id_of(&outgoing.raw);
    send_and_keep(config_path, &account, found, password, &outgoing, moved)
}

/// Sends a message built already (signed at Send with your security key, an
/// answer to an invitation, a request to leave a list), as `send_draft` does.
pub fn send_built(config_path: &Path, account: &Account, password: &str, outgoing: &Outgoing, moved: &mut Option<Moved>) -> Result<(), SyncError> {
    let (account, found) = with_smtp(account)?;
    send_and_keep(config_path, &account, found, password, outgoing, moved)
}

/// A sending server moved by `send_kept`: the alias kept before, and the
/// account's receiving server, which took its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub from: String,
    pub to: String,
}

impl Moved {
    /// What the status line says of it, once: both servers named.
    pub fn sentence(&self, tr: &Translator, account: &str) -> String {
        let mut args = sioul_core::i18n::args();
        args.set("account", account.to_string());
        args.set("from", self.from.clone());
        args.set("to", self.to.clone());
        tr.text("send-server-moved", Some(&args))
    }
}

/// `send_kept`; a sending server found for this message (`found`) is kept
/// in the configuration once it took the message, never before: one that
/// refused it is looked for again at the next message.
fn send_and_keep(config_path: &Path, account: &Account, found: bool, password: &str, outgoing: &Outgoing, moved: &mut Option<Moved>) -> Result<(), SyncError> {
    let sent = send_kept(config_path, account, password, outgoing, moved);
    let took_it = matches!(sent, Ok(()) | Err(SyncError::NotFiled(_) | SyncError::PartlySent { .. }));
    if found && took_it && moved.is_none() {
        // Sent: a configuration that cannot be written now only means it is looked for again.
        let _ = config::set_smtp(config_path, &account.id, account.smtp_host.as_deref().unwrap_or_default(), account.smtp_port_or_default(), account.smtp_security);
    }
    sent
}

/// `send`, through the sending server the account keeps. One refused for a
/// certificate for another name, when it is `smtp.<the address's domain>`
/// (an alias of a host's server, kept before a guess had to show its own
/// certificate), is replaced by the account's receiving server, once its
/// sign-in passes there (`moved_to_receiving`); the message then goes
/// through it, and the move is told in `moved`. Otherwise the refusal is
/// said, and nothing changes.
fn send_kept(config_path: &Path, account: &Account, password: &str, outgoing: &Outgoing, moved: &mut Option<Moved>) -> Result<(), SyncError> {
    match send(account, password, outgoing) {
        Err(refused @ SyncError::TlsName { .. }) => match moved_to_receiving(config_path, account, &refused, |candidate| test(candidate, password))? {
            Some(receiving) => {
                *moved = Some(Moved { from: account.smtp_host.clone().unwrap_or_default(), to: receiving.smtp_host.clone().unwrap_or_default() });
                send(&receiving, password, outgoing)
            }
            None => Err(refused),
        },
        other => other,
    }
}

/// The narrow rule for a sending server kept as an alias (review of 17
/// November 2026, finding 1): only when the account signs in with a
/// password, keeps `smtp.<the address's domain>` as its sending server, and
/// that very name was `refused` for a certificate naming another. The
/// account's own receiving server, which its password goes to already, is
/// then tried for sending, on 465 (TLS from the first byte), then 587
/// (STARTTLS), by a sign-in (`sign_in`: `test`, nothing sent); the first
/// that passes is written in the configuration, never one before it
/// passed. Google's, Microsoft's, Yahoo's and AOL's servers are never tried so; no MX, no
/// record and no list is asked. None: nothing changed.
fn moved_to_receiving(config_path: &Path, account: &Account, refused: &SyncError, sign_in: impl Fn(&Account) -> Result<(), SyncError>) -> Result<Option<Account>, SyncError> {
    let name = |host: &str| host.trim().trim_end_matches('.').to_ascii_lowercase();
    let (Some(kept), Some(receiving), Some(address)) = (account.smtp_host.as_deref().map(name), account.host.as_deref().map(name), account.address.as_deref()) else { return Ok(None) };
    let typed = address.trim().rsplit_once('@').map(|(_, domain)| format!("smtp.{}", name(domain)));
    let alias = crate::discover::domain_of(address).map(|domain| format!("smtp.{domain}"));
    let refused_there = matches!(refused, SyncError::TlsName { asked, .. } if name(asked) == kept);
    let theirs = receiving == crate::discover::GOOGLE_IMAP || receiving == crate::discover::GOOGLE_SMTP || crate::microsoft::is_imap_host(&receiving) || crate::microsoft::is_smtp_host(&receiving) || crate::discover::is_yahoo_host(&receiving) || crate::discover::is_aol_host(&receiving);
    if OAuth::of(account).is_some() || !refused_there || theirs || receiving == kept || (alias.as_deref() != Some(kept.as_str()) && typed.as_deref() != Some(kept.as_str())) {
        return Ok(None);
    }
    for (port, security) in [(465, Security::Tls), (587, Security::Starttls)] {
        let mut candidate = account.clone();
        candidate.smtp_host = Some(receiving.clone());
        candidate.smtp_port = Some(port);
        candidate.smtp_security = security;
        if sign_in(&candidate).is_ok() {
            config::set_smtp(config_path, &account.id, &receiving, port, security).map_err(SyncError::Disk)?;
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

/// Why a draft could not be built.
#[derive(Debug)]
pub enum BuildError {
    /// Your security key of this identifier signs it, and it was not given:
    /// the draft is built at Send, in the writing window, with its PIN.
    CardNeeded(String),
    /// The message it answers or forwards came encrypted, and only your
    /// security key of this identifier opens it now: built at Send, in the
    /// writing window, which asks for the key.
    OpenNeeded(String),
    /// Your security key could not sign.
    Card(CardError),
    /// Anything else, as the sending says it.
    Other(SyncError),
}

impl BuildError {
    /// The problem as sending says it, in a sentence where needed.
    pub fn into_sync(self, tr: &Translator) -> SyncError {
        match self {
            BuildError::CardNeeded(_) => SyncError::Message(tr.text("seckey-sign-in-window", None)),
            BuildError::OpenNeeded(_) => SyncError::Message(tr.text("seckey-open-in-window", None)),
            BuildError::Card(e) => SyncError::Message(e.sentence(tr, Purpose::Sign)),
            BuildError::Other(e) => e,
        }
    }
}

/// The message a draft makes, protected as it asks: signed with your key
/// (here, its passphrase from the keyring; on your security key, through
/// `card`), encrypted to every recipient's key and to yours, your key handed
/// to whom you write by an Autocrypt header. With certificates instead (S/MIME) when they
/// alone can do all it asks (`smime::own::Mine::takes`). Nothing goes on the network.
pub fn build_draft(account: &Account, draft: &Draft, tr: &Translator, card: Option<&CardAccess>) -> Result<Outgoing, BuildError> {
    build_draft_with(&pgp::Keys::load(), account, draft, tr, card, &[])
}

/// `build_draft` with the other addresses the account sends invitations
/// from (`sends_as`, `agenda::sending_addresses`): an invitation whose
/// organizer is one of them goes From that address, as its ORGANIZER
/// (RFC 6047 §3; the event form's From, 10 December 2026). Every other
/// message goes from the account's own address.
fn build_draft_with(keys: &pgp::Keys, account: &Account, draft: &Draft, tr: &Translator, card: Option<&CardAccess>, sends_as: &[String]) -> Result<Outgoing, BuildError> {
    build_draft_either(keys, &Mine::load(), &crate::secret::smime_passphrase, account, draft, tr, card, sends_as)
}

/// `build_draft_with`, your certificates `mine` given, their keys opened by what `unlock_smime` gives.
#[allow(clippy::too_many_arguments)]
fn build_draft_either(keys: &pgp::Keys, mine: &Mine, unlock_smime: &smime_own::Passphrase, account: &Account, draft: &Draft, tr: &Translator, card: Option<&CardAccess>, sends_as: &[String]) -> Result<Outgoing, BuildError> {
    // The account's name, else the one you go by on your page (docs/persons.md, "Defaults").
    let name = sioul_core::persons::from_name(account.name.as_deref(), &sioul_core::persons::here());
    let address = account.address.clone().unwrap_or_default();
    let from_address = draft
        .calendar
        .as_deref()
        .and_then(sioul_core::organizer::organizer_of)
        .map(|o| o.address.trim().to_lowercase())
        .filter(|o| sends_as.iter().any(|a| a.eq_ignore_ascii_case(o)))
        .unwrap_or_else(|| address.clone());
    let date = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    // Your key, when you have one for this address: it signs; your own
    // certificate (your security key's on every device, as your computer read
    // it) reads what is encrypted to you, and Autocrypt hands it to whom you write.
    let own = keys.own_for(&address);
    let yours = keys.self_cert_for(&address);
    let with_smime = mine.takes(draft, &address, keys, crate::securitykey::usable_here(), date);
    let autocrypt = yours.and_then(|cert| pgp::autocrypt_header(cert, &address));
    let say = |id: &str, pairs: &[(&str, String)]| {
        let mut args = sioul_core::i18n::args();
        for (name, value) in pairs {
            args.set(*name, value.clone());
        }
        BuildError::Other(SyncError::Message(tr.text(id, Some(&args))))
    };
    // The message answered or forwarded, as it reads. Its copy beside the
    // draft stays as it came, encrypted when it came so: opened here, in
    // memory only, with the session key kept since you opened it, a key
    // here, or your security key (`card`), the same access that signs: one
    // PIN. An encrypted one never goes into a message that is not encrypted:
    // a reply goes without its quote (the window says so), a forward not at
    // all. One that no key of yours opens (encrypted to a key you no longer
    // have, or to others alone) leaves an encrypted reply without its quote,
    // as the window said, and a forward not at all.
    let original = match draft.original_here() {
        None => None,
        Some(path) => {
            // Read whole, never the zeros written over a copy replaced meanwhile (`filelock::read_whole`).
            let raw = sioul_core::filelock::read_whole(&path).map_err(|e| BuildError::Other(SyncError::Disk(format!("{}: {e}", path.display()))))?;
            if !pgp::is_encrypted(&raw) {
                Some(raw)
            } else if !draft.encrypt {
                if draft.kind == DraftKind::Forward {
                    return Err(say("pgp-forward-needs-encryption", &[]));
                }
                None
            } else if let Some((opened, _)) = sioul_core::smime::open_with(&raw, &mine.certificates, &mine.own, unlock_smime) {
                // With your certificate; one that is not here: as a key that is not.
                if opened.is_none() && draft.kind == DraftKind::Forward {
                    return Err(say("pgp-forward-locked", &[]));
                }
                opened
            } else {
                let passphrase = |fingerprint: &pgp::Fingerprint| crate::secret::pgp_passphrase(&fingerprint.to_hex());
                let unlock = pgp::Unlock::new(&passphrase, pgp::SessionKeys::global());
                let unlock = match card {
                    Some(card) => unlock.with_card(card),
                    None => unlock,
                };
                match pgp::open(&raw, keys, &unlock) {
                    Some((Some(opened), _)) => Some(opened),
                    _ => {
                        match (card.and_then(CardAccess::failure), unlock.wanted(), card) {
                            (Some(failure), _, _) => return Err(BuildError::Card(failure)),
                            // A phone, until it can use the key: the reply goes without its quote, as its window said.
                            (None, Some(_), None) if !crate::securitykey::usable_here() && draft.kind != DraftKind::Forward => None,
                            (None, Some(ident), None) => return Err(BuildError::OpenNeeded(ident)),
                            _ if draft.kind == DraftKind::Forward => return Err(say("pgp-forward-locked", &[])),
                            // Your security key was asked and opened nothing.
                            (None, Some(_), Some(_)) => return Err(say("pgp-quote-locked", &[])),
                            (None, None, _) => None,
                        }
                    }
                }
            }
        }
    };
    // The signer: your key here, opened with its passphrase; or your security key.
    let mut here = None;
    let mut on_card = None;
    if draft.sign && !with_smime {
        match &own {
            Some(pgp::Own { cert, place: Place::Here }) => {
                let passphrase = crate::secret::pgp_passphrase(&cert.fingerprint().to_hex()).unwrap_or_default();
                here = Some(pgp::here_signer(cert, &passphrase).map_err(|e| if e == pgp::TOO_MUCH_WORK { say("pgp-key-too-much-work-here", &[]) } else { BuildError::Other(SyncError::Message(e)) })?);
            }
            Some(pgp::Own { cert, place: Place::Card { ident } }) => {
                let access = card.ok_or_else(|| BuildError::CardNeeded(ident.clone()))?;
                let fingerprint = keys.card_for(&address).map(|(known, _)| known.sign.clone()).unwrap_or_default();
                let public = pgp::key_of(cert, &fingerprint).ok_or(BuildError::Card(CardError::OtherKeys))?;
                on_card = Some(CardSigner::new(access, ident, public));
            }
            // Your security key's certificate expired: said, with how to renew it.
            None => {
                return Err(match keys.card_for(&address) {
                    Some((known, cert)) => {
                        let now = date;
                        let expires = securitykey::expiry_of(cert, &[&known.sign, &known.decrypt]);
                        let line = securitykey::expiry_line(tr, expires, &cert.fingerprint().to_hex(), now).map(|(line, _)| line);
                        BuildError::Other(SyncError::Message(line.unwrap_or_else(|| tr.text("seckey-cannot-sign", None))))
                    }
                    None => say("pgp-no-own-key", &[("address", address.clone())]),
                });
            }
        }
    }
    let signer: Option<&mut pgp::Signing<'_>> = match (&mut here, &mut on_card) {
        (Some(pair), _) => Some(pair),
        (_, Some(signer)) => Some(signer),
        _ => None,
    };
    let mut protection = if with_smime {
        let smime = Some(sealing(mine, unlock_smime, &address, draft, date).map_err(|(id, address)| say(id, &[("address", address)]))?);
        Some(compose::Protection { smime, ..compose::Protection::default() })
    } else if draft.sign || draft.encrypt {
        let mut encrypt_to = Vec::new();
        let mut bcc = Vec::new();
        if draft.encrypt {
            let key_of = |recipient: &String| keys.for_address(recipient).ok_or_else(|| say("pgp-missing-key", &[("address", recipient.clone())]));
            let to_and_cc: Vec<String> = draft.to.iter().chain(&draft.cc).filter_map(|r| compose::address_of(r)).collect();
            for recipient in &to_and_cc {
                encrypt_to.push(key_of(recipient)?);
            }
            // Each Bcc recipient gets a copy of their own, encrypted to them
            // and to you: a key among To's and Cc's would be read by every
            // recipient, and looked up on a key server.
            let mut named: Vec<String> = to_and_cc.iter().map(|a| a.to_lowercase()).collect();
            for recipient in draft.bcc.iter().filter_map(|r| compose::address_of(r)) {
                // Also in To or Cc, or twice in Bcc: one message is enough.
                if named.contains(&recipient.to_lowercase()) {
                    continue;
                }
                named.push(recipient.to_lowercase());
                let mut group = vec![key_of(&recipient)?];
                if let Some(cert) = yours
                    && group[0].fingerprint() != cert.fingerprint()
                {
                    group.push(cert);
                }
                bcc.push((recipient, group));
            }
            // Yours too, to read it again in Sent (an expired certificate of yours: the window said so first).
            if let Some(cert) = yours
                && !encrypt_to.iter().any(|c| c.fingerprint() == cert.fingerprint())
            {
                encrypt_to.push(cert);
            }
        }
        Some(compose::Protection { sign: signer, encrypt_to, bcc, smime: None })
    } else {
        None
    };
    compose::build_with(draft, (&name, &from_address), tr, date, protection.as_mut(), autocrypt.as_deref(), original.as_deref(), Some(&sioul_core::mailsign::Block::of(account))).map_err(|e| match card.and_then(|c| c.failure()) {
        Some(failure) => BuildError::Card(failure),
        None => BuildError::Other(SyncError::Message(e)),
    })
}

/// What S/MIME does of `draft`, from `address`: your certificate that signs, those of the
/// recipients and yours, each Bcc recipient apart. The words of what stops it, and the address.
fn sealing<'a>(mine: &'a Mine, unlock: &smime_own::Passphrase, address: &str, draft: &Draft, now: i64) -> Result<smime_own::Sealing<'a>, (&'static str, String)> {
    let mut sealing = smime_own::Sealing { sign: None, encrypt_to: Vec::new(), bcc: Vec::new(), gcm: true };
    if draft.sign {
        let yours = mine.signs_for(address, now).ok_or(("smime-no-certificate", address.to_string()))?;
        let key = unlock(&yours.certificate.fingerprint).and_then(|p| yours.key(&p)).ok_or(("smime-key-locked", address.to_string()))?;
        sealing.sign = Some((yours, key));
    }
    if draft.encrypt {
        let me = mine.reads_for(address, now);
        let addresses = |list: &[String]| -> Vec<String> { list.iter().filter_map(|r| compose::address_of(r)).collect() };
        let mut named: Vec<String> = Vec::new();
        for (recipient, apart) in addresses(&draft.to).into_iter().chain(addresses(&draft.cc)).map(|r| (r, false)).chain(addresses(&draft.bcc).into_iter().map(|r| (r, true))) {
            if named.contains(&recipient.to_lowercase()) {
                continue;
            }
            named.push(recipient.to_lowercase());
            let (certificate, gcm) = mine.for_address(&recipient, now).ok_or(("smime-no-certificate", recipient.clone()))?;
            sealing.gcm &= gcm;
            if apart {
                let mut group = vec![certificate];
                group.extend(me.filter(|me| me.fingerprint != certificate.fingerprint));
                sealing.bcc.push((recipient, group));
            } else if !sealing.encrypt_to.iter().any(|c| c.fingerprint == certificate.fingerprint) {
                sealing.encrypt_to.push(certificate);
            }
        }
        // Yours too, to read it again in Sent.
        if let Some(me) = me
            && !sealing.encrypt_to.iter().any(|c| c.fingerprint == me.fingerprint)
        {
            sealing.encrypt_to.push(me);
        }
    }
    Ok(sealing)
}

/// The account with its sending server: its own, or, when it names none,
/// one found now (`discover_smtp`), and whether it was found, so that it is
/// kept once it took the message (`send_and_keep`).
fn with_smtp(account: &Account) -> Result<(Account, bool), SyncError> {
    if account.smtp_host.is_some() {
        return Ok((account.clone(), false));
    }
    let smtp = crate::discover_smtp(account.address.as_deref().unwrap_or(""), account.host.as_deref()).map_err(|e| match e {
        SyncError::NotFound(domain) => SyncError::Said(crate::said::NO_SENDING_SERVER, domain),
        other => other,
    })?;
    // Found here from the account's address: its password goes there only when that is the address it was given for (`bound`).
    if OAuth::of(account).is_none() {
        crate::bound::found_sending(account, &smtp.host)?;
    }
    let mut account = account.clone();
    account.smtp_host = Some(smtp.host);
    account.smtp_port = Some(smtp.port);
    account.smtp_security = smtp.security;
    Ok((account, true))
}

/// The sending server's client, logged in with `credentials` when given
/// (an account signed in with OAuth logs in after, `sasl::smtp_xoauth2`).
fn smtp_builder<'a>(account: &Account, host: &'a str, credentials: Option<(&'a str, &'a str)>) -> Result<SmtpClientBuilder<&'a str>, SyncError> {
    let builder = SmtpClientBuilder::new(host, account.smtp_port_or_default())
        .map_err(SyncError::Network)?
        .implicit_tls(account.smtp_security == Security::Tls)
        .helo_host(HELO)
        .timeout(SMTP);
    let builder = match credentials {
        Some(credentials) => builder.credentials(credentials),
        None => builder,
    };
    // The same certificate check as for IMAP and as discovery's
    // (`imap::tls_config`: the system's own verifier on Windows and macOS,
    // the system's certificates with webpki elsewhere): a sending server
    // that passed discovery's check passes here too, and the reverse.
    // mail-send's own connector would ask the platform verifier on Android
    // too, which there needs Java code Sioul does not ship.
    let builder = {
        let mut builder = builder;
        builder.tls_connector = tokio_rustls::TlsConnector::from(crate::imap::tls_config());
        builder
    };
    #[cfg(feature = "insecure-test-tls")]
    let builder = if std::env::var_os("SIOUL_TEST_INSECURE_TLS").is_some() { builder.allow_invalid_certs() } else { builder };
    Ok(builder)
}

/// Sends the message, then files a copy in Sent. An account signed in with
/// OAuth logs in with an access token (`password` unused): the one kept,
/// then, refused, a fresh one, once; a refusal no token changes (Microsoft's
/// Authenticated SMTP switched off) is said at once. A password refused is
/// told apart as the receiving side tells it (`password_error`).
pub fn send(account: &Account, password: &str, outgoing: &Outgoing) -> Result<(), SyncError> {
    let host = account.smtp_host.clone().ok_or(SyncError::NoServer)?;
    let login = account.login().ok_or(SyncError::NoServer)?.to_string();
    let oauth = OAuth::of(account);
    let (line, started) = (sending(account, &host, &login), std::time::Instant::now());
    let sent = block_on(async {
        // The largest message the server takes, as the connection signed in last said it.
        let size: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);
        let mut client = match oauth {
            None => {
                let (client, said) = signed_in(account, &host, &login, password).await?;
                size.set(said);
                client
            }
            Some(oauth) => {
                // Microsoft's token to Microsoft's sending server alone, before any is asked.
                oauth.may_reach(&host, true)?;
                let connect = || async {
                    let (client, said) = connected(smtp_builder(account, &host, None)?, None).await.map_err(|e| connect_error(e, &host))?;
                    size.set(said);
                    Ok::<_, SyncError>(client)
                };
                smtp_sign_in_with_tokens(&login, connect, |fresh| oauth.token_async(&login, fresh), oauth).await?
            }
        };
        let sent = send_within(&mut client, outgoing, size.get()).await;
        let _ = client.quit().await;
        sent
    });
    let copies = outgoing.apart.iter().map(|copy| copy.raw.len()).sum::<usize>() + if outgoing.recipients.is_empty() { 0 } else { outgoing.raw.len() };
    written(Line { up: copies as u64, ..line.since(started) }, &sent, password);
    // Sent to some (a Bcc copy refused): filed all the same, then said, with
    // whether Sent has its copy (the caller keeps a draft to those missed).
    let mut partly = match sent {
        Ok(()) => None,
        Err(e @ SyncError::PartlySent { .. }) => Some(e),
        Err(e) => return Err(e),
    };
    if !files_its_own_sent(account)
        && let Err(e) = file_in_sent(account, password, &outgoing.raw)
    {
        match partly.as_mut() {
            Some(SyncError::PartlySent { filed, .. }) => *filed = false,
            // Sent, but its copy may not be filed: that is said, the message is not sent twice.
            _ => return Err(SyncError::NotFiled(e.detail().to_string())),
        }
    }
    partly.map_or(Ok(()), Err)
}

/// The connection log's line of a connection to the sending server `host`.
fn sending(account: &Account, host: &str, login: &str) -> Line {
    Line::new("sending").of(login).asked("SMTP").at_host(&crate::hostclock::of_server(host, account.smtp_port_or_default()))
}

/// That line written, with what came of it.
fn written(line: Line, outcome: &Result<(), SyncError>, password: &str) {
    Log::here().write(match outcome {
        Ok(()) => line,
        // Sent to some: nobody's address in the log.
        Err(SyncError::PartlySent { .. }) => line.failed("server", "", &[]),
        Err(e) => {
            let (err, detail) = crate::passage::why(e);
            Line { up: 0, ..line }.failed(err, &detail, &[password.to_string()])
        }
    });
}

/// Signs in to the sending server with the password, minding the host's
/// clock (`hostclock`), as the receiving side does (`imap::open`): nothing is
/// sent with a password that server refused, nor while it asked to wait; a
/// refusal is kept, a temporary one (a 4xx answer to AUTH) is a wait, and a
/// sign-in that goes through ends both. The outbox tries a message its
/// server refused again every two minutes by itself (`outbox::RETRY` in the
/// window): until the review of the branch `ratelimits` each try sent the
/// refused password again, which servers count against every device behind
/// the address.
async fn signed_in(account: &Account, host: &str, login: &str, password: &str) -> Result<(mail_send::SmtpClient<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>, Option<usize>), SyncError> {
    // The password only to a sending server it was given for (`bound`), before anything is sent.
    crate::bound::check_sending(account, host)?;
    let clock = crate::hostclock::of_server(host, account.smtp_port_or_default());
    crate::hostclock::may_ask(&clock, Some(login))?;
    match connected(smtp_builder(account, host, None)?, Some((login, password))).await {
        Ok(signed) => {
            crate::hostclock::answered(&clock, Some(login));
            Ok(signed)
        }
        Err(mail_send::Error::AuthenticationFailed(r)) if r.code / 100 == 4 => Err(crate::hostclock::asked_to_wait(&clock, None)),
        Err(e) => {
            let e = password_error(e, host);
            if e.wants_password() {
                crate::hostclock::refused(&clock, login, e.detail());
            }
            Err(e)
        }
    }
}

/// The connection to the sending server, signed in with `credentials` when
/// given (a password; an account signed in with OAuth signs in after,
/// `sasl::smtp_xoauth2`), and the largest message the server says it takes
/// (`SIZE`, RFC 1870; none when it names none): `connect` reads the server's
/// EHLO answer and keeps none of it, so it is asked here, then the sign-in
/// is made with it as `connect` makes it.
async fn connected(builder: SmtpClientBuilder<&str>, credentials: Option<(&str, &str)>) -> Result<(mail_send::SmtpClient<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>, Option<usize>), mail_send::Error> {
    let mut client = builder.say_ehlo(false).connect().await?;
    let size = ehlo_and_sign_in(&mut client, credentials).await?;
    Ok((client, size))
}

/// EHLO on a connection greeted (and secured), then the sign-in with
/// `credentials` when given: the largest message the server takes, when it
/// names one.
async fn ehlo_and_sign_in<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(client: &mut mail_send::SmtpClient<T>, credentials: Option<(&str, &str)>) -> Result<Option<usize>, mail_send::Error> {
    let capabilities = client.capabilities(HELO, false).await?;
    if let Some((login, password)) = credentials {
        client.authenticate(&mail_send::Credentials::new(login, password), &capabilities).await?;
    }
    Ok((capabilities.size > 0).then_some(capabilities.size))
}

/// The message larger than the server takes (`size`, its `SIZE`), it or
/// one of its copies: refused before anything is sent, said with the
/// server's limit in megabytes; the draft stays.
fn too_large(outgoing: &Outgoing, size: Option<usize>) -> Option<SyncError> {
    let limit = size?;
    let largest = outgoing.apart.iter().map(|copy| copy.raw.len()).chain([outgoing.raw.len()]).max().unwrap_or(0);
    (largest > limit).then(|| {
        let megabytes = limit as f64 / 1_048_576.0;
        let said = if megabytes >= 1.0 { format!("{}", megabytes.floor() as u64) } else { format!("{megabytes:.1}") };
        SyncError::Said(crate::said::TOO_LARGE, said)
    })
}

/// The message sent on a connection signed in, unless it is larger than
/// its server takes (`too_large`): then nothing is sent.
async fn send_within<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(client: &mut mail_send::SmtpClient<T>, outgoing: &Outgoing, size: Option<usize>) -> Result<(), SyncError> {
    if let Some(refused) = too_large(outgoing, size) {
        return Err(refused);
    }
    send_each(client, outgoing).await
}

/// The message to its recipients, then each copy of its own (an encrypted
/// message's Bcc recipients), one after the other on one connection. Once
/// one has gone, a copy refused is said with whom it missed
/// (`SyncError::PartlySent`): the message is not sent twice.
async fn send_each<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(client: &mut mail_send::SmtpClient<T>, outgoing: &Outgoing) -> Result<(), SyncError> {
    let mut went = false;
    if !outgoing.recipients.is_empty() {
        let to: Vec<&str> = outgoing.recipients.iter().map(String::as_str).collect();
        deliver(client, &outgoing.from, &to, &outgoing.raw, TAKEN).await?;
        went = true;
    }
    let (mut missed, mut unsure): (Vec<(String, SyncError)>, String) = (Vec::new(), String::new());
    for copy in &outgoing.apart {
        // After an answer that never came, this connection's next one may be that one, late: nothing more goes on it.
        if !unsure.is_empty() {
            missed.push((copy.recipient.clone(), SyncError::Refused(String::new())));
            continue;
        }
        match deliver(client, &outgoing.from, &[&copy.recipient], &copy.raw, TAKEN).await {
            Ok(()) => went = true,
            Err(e) if e.may_have_left() => {
                unsure.clone_from(&copy.recipient);
                missed.push((copy.recipient.clone(), e));
            }
            Err(e) => {
                // The transaction left half-done is dropped before the next copy.
                let _ = client.rset().await;
                missed.push((copy.recipient.clone(), e));
            }
        }
    }
    match (went, missed.is_empty()) {
        (_, true) => Ok(()),
        // Perhaps one did: said so, never « not sent ».
        (false, false) if !unsure.is_empty() => Err(SyncError::Said(crate::said::UNSURE, String::new())),
        // Nothing went: the first refusal, as a message alone would say it.
        (false, false) => Err(missed.swap_remove(0).1),
        (true, false) => Err(SyncError::PartlySent {
            detail: missed.iter().map(|(to, e)| if e.detail().is_empty() { to.clone() } else { format!("{to}: {}", e.detail()) }).collect::<Vec<_>>().join("; "),
            missed: missed.into_iter().map(|(to, _)| to).collect(),
            filed: true,
            unsure,
        }),
    }
}

/// One message to its recipients, on a connection signed in. Given whole
/// (its final dot written), then no word of the server within `taken`, or
/// the connection lost: nobody knows whether it left (`said::UNSURE`).
async fn deliver<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin>(client: &mut mail_send::SmtpClient<T>, from: &str, to: &[&str], raw: &[u8], taken: Duration) -> Result<(), SyncError> {
    let none = Parameters::default();
    client.mail_from(from, &none).await.map_err(smtp_error)?;
    for to in to {
        client.rcpt_to(to, &none).await.map_err(smtp_error)?;
    }
    client.cmd(b"DATA\r\n").await.and_then(|reply| reply.assert_code(354)).map_err(smtp_error)?;
    let slow = client.timeout;
    tokio::time::timeout(slow, client.write_message(raw)).await.map_err(|_| smtp_error(mail_send::Error::Timeout))?.map_err(|e| smtp_error(e.into()))?;
    match tokio::time::timeout(taken, client.read()).await {
        Ok(Ok(reply)) => reply.assert_positive_completion().map_err(smtp_error),
        Ok(Err(_)) | Err(_) => Err(SyncError::Said(crate::said::UNSURE, String::new())),
    }
}

/// AUTH XOAUTH2 on connections `connect` makes, with the tokens `token`
/// gives: the one kept first; refused, a fresh one, once; refused again, the
/// access must be given again. A refusal no token changes (Microsoft's
/// Authenticated SMTP switched off) is said at once (`OAuth::smtp_refused`).
async fn smtp_sign_in_with_tokens<T, C, CF, K, KF>(login: &str, connect: C, token: K, oauth: OAuth) -> Result<mail_send::SmtpClient<T>, SyncError>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    C: Fn() -> CF,
    CF: Future<Output = Result<mail_send::SmtpClient<T>, SyncError>>,
    K: Fn(bool) -> KF,
    KF: Future<Output = Result<String, SyncError>>,
{
    let mut refusal = String::new();
    for fresh in [false, true] {
        let token = token(fresh).await?;
        let mut client = connect().await?;
        match sasl::smtp_xoauth2(&mut client, login, &token).await.map_err(smtp_error)? {
            Ok(()) => return Ok(client),
            Err(said) => {
                let _ = client.quit().await;
                if let Some(lasting) = oauth.smtp_refused(&said) {
                    return Err(lasting);
                }
                refusal = said;
            }
        }
    }
    Err(oauth.refused(&refusal))
}

/// Gmail and Microsoft (Outlook.com and Microsoft 365 alike) file a copy of
/// each message sent through their SMTP server in Sent themselves: an APPEND
/// would make it twice.
fn files_its_own_sent(account: &Account) -> bool {
    account.host.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(crate::discover::GOOGLE_IMAP) || crate::microsoft::is_imap_host(h))
}

/// A copy in Sent, read.
fn file_in_sent(account: &Account, password: &str, raw: &[u8]) -> Result<(), SyncError> {
    let server = Server::of(account)?;
    block_on(async {
        let mut session = imap::open(&server, password).await?;
        let sent = mailbox::role_folder(&mut session, account, Role::Sent, "Sent").await?;
        let result = imap::within(COMMAND, session.append(&sent, Some("(\\Seen)"), None, raw)).await?.map_err(imap::server);
        let _ = session.logout().await;
        result
    })
}

/// What went wrong while signing in with a password at the sending server
/// `host`. A password refused is told apart as the receiving side tells it
/// (`crate::password_refused`): Google's and Yahoo's sending servers take
/// app passwords only, and the sentence names where each makes one.
fn password_error(e: mail_send::Error, host: &str) -> SyncError {
    match e {
        mail_send::Error::AuthenticationFailed(r) => crate::password_refused(host, r.message()),
        other => connect_error(other, host),
    }
}

/// What went wrong while reaching the sending server `host`: a certificate
/// for another name has its own sentence, as on the receiving side
/// (`crate::certificate_refused`): `host` is most often an alias.
fn connect_error(e: mail_send::Error, host: &str) -> SyncError {
    match e {
        mail_send::Error::Tls(refused) => crate::certificate_refused(&refused, host),
        other => smtp_error(other),
    }
}

/// Signs in to the account's sending server with its password, and leaves:
/// for a sending server typed by hand, before the account is kept. Nothing
/// is sent.
pub fn test(account: &Account, password: &str) -> Result<(), SyncError> {
    let host = account.smtp_host.clone().ok_or(SyncError::NoServer)?;
    let login = account.login().ok_or(SyncError::NoServer)?.to_string();
    // No binding asked here (`bound`): the password was just typed in a form that names this
    // server (adding an account), or is the receiving server's, bound already (`moved_to_receiving`).
    let (line, started) = (sending(account, &host, &login), std::time::Instant::now());
    let tried = block_on(async {
        let client = smtp_builder(account, &host, Some((login.as_str(), password)))?.connect().await.map_err(|e| password_error(e, &host))?;
        // The person's own try went through: what that server refused before is over (`hostclock`).
        crate::hostclock::answered(&crate::hostclock::of_server(&host, account.smtp_port_or_default()), Some(&login));
        let _ = client.quit().await;
        Ok(())
    });
    written(line.since(started), &tried, password);
    tried
}

fn smtp_error(e: mail_send::Error) -> SyncError {
    match e {
        mail_send::Error::AuthenticationFailed(r) => SyncError::Login(r.message().to_string()),
        mail_send::Error::MissingCredentials | mail_send::Error::UnsupportedAuthMechanism => SyncError::Login(e.to_string()),
        mail_send::Error::Tls(t) => SyncError::Tls(t.to_string()),
        mail_send::Error::InvalidTLSName => SyncError::Tls(e.to_string()),
        mail_send::Error::Io(_) | mail_send::Error::Timeout => SyncError::Network(e.to_string()),
        mail_send::Error::UnexpectedReply(r) => SyncError::Refused(r.message().to_string()),
        other => SyncError::Refused(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::pgp::{Keys, SessionKeys, Unlock};
    use sioul_core::securitykey::{KnownCard, SoftCard, SoftReaders};

    /// A sending server the account's settings name since its password was
    /// given (an AI agent's setting, a hand edit, the sharing) is given
    /// nothing: refused before any connection, named, and the account's card
    /// asks the password again; given again, it is bound and the next try
    /// goes. A sending server typed while adding an account is tested as
    /// typed, whatever a binding left under the same keyring name says.
    #[test]
    fn a_changed_sending_server_is_given_no_password() {
        crate::dav::stand_in::home();
        sioul_core::config::stand_ins_only();
        let mut account = Account::imap("bound-send", "bound-send@example.org", "imap.bound-send.example", 993, Security::Tls, None);
        account.smtp_host = Some("smtp.bound-send.example".into());
        crate::bound::bind(&account).unwrap();
        account.smtp_host = Some("smtp.elsewhere.invalid".into());
        // Checked first: a name that resolves nowhere would say the network otherwise.
        let outgoing = Outgoing { raw: b"Subject: x\r\n\r\nx\r\n".to_vec(), from: "bound-send@example.org".into(), recipients: vec!["alex@example.org".into()], apart: Vec::new() };
        let refused = send(&account, "not a real password", &outgoing).unwrap_err();
        assert_eq!(refused, SyncError::Said(crate::said::SERVER_UNCONFIRMED, "smtp.elsewhere.invalid".into()));
        assert!(refused.wants_password(), "its card asks the password again");
        assert_eq!(crate::bound::check(&account), Err(refused.clone()), "every reader of the password stops there too");
        // The person gives it again in the window (`secret::save` binds it): it goes there now.
        crate::bound::bind(&account).unwrap();
        assert_eq!(crate::bound::check(&account), Ok(()));
        assert_eq!(crate::bound::check_sending(&account, "smtp.elsewhere.invalid"), Ok(()));
        // Adding an account: the typed sending server is signed in to as typed (here, nowhere to reach: the network says so).
        let mut typed = account.clone();
        typed.smtp_host = Some("smtp.typed.invalid".into());
        assert!(!matches!(test(&typed, "typed"), Err(SyncError::Said(..))), "no binding asked of what the person just typed");
        let _ = crate::bound::forget_in(&crate::bound::path(), "bound-send@example.org on imap.bound-send.example");
    }

    /// Part 8, 9: an SMTP server standing in for Microsoft's, without TLS:
    /// `535 5.7.3` asks a fresh token, once; `535 5.7.139` (Authenticated
    /// SMTP switched off) is said at once, no second token asked.
    #[test]
    fn microsoft_smtp_refusals() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            for (first, second, connections) in [("535 5.7.3 Authentication unsuccessful", Some("235 2.7.0 Authentication successful"), 2), ("535 5.7.139 Authentication unsuccessful, SmtpClientAuthentication is disabled for the Tenant. Visit https://aka.ms/smtp_auth_disabled for more information.", None, 1)] {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let server = tokio::spawn(async move {
                    let mut heard = Vec::new();
                    for answer in [Some(first), second].into_iter().flatten().take(connections) {
                        let (stream, _) = listener.accept().await.unwrap();
                        let (read, mut write) = stream.into_split();
                        let mut lines = BufReader::new(read).lines();
                        write.write_all(b"220 stand-in Microsoft ESMTP\r\n").await.unwrap();
                        let _ehlo = lines.next_line().await.unwrap().unwrap();
                        write.write_all(b"250-stand-in\r\n250-AUTH LOGIN XOAUTH2\r\n250 8BITMIME\r\n").await.unwrap();
                        heard.push(lines.next_line().await.unwrap().unwrap());
                        write.write_all(format!("{answer}\r\n").as_bytes()).await.unwrap();
                        // QUIT after a refusal, or nothing more.
                        if let Ok(Some(_)) = lines.next_line().await {
                            let _ = write.write_all(b"221 bye\r\n").await;
                        }
                    }
                    heard
                });
                let connect = || async move { mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host("[127.0.0.1]").connect_plain().await.map_err(smtp_error) };
                let asked = std::sync::Mutex::new(Vec::new());
                let token = |fresh: bool| {
                    asked.lock().unwrap().push(fresh);
                    async move { Ok::<_, SyncError>(if fresh { "fresh".to_string() } else { "kept".to_string() }) }
                };
                // The client dropped once signed in: the stand-in then hears its connection end.
                let outcome = smtp_sign_in_with_tokens("you@example.org", connect, token, OAuth::Microsoft { personal: false }).await.map(drop);
                let heard = server.await.unwrap();
                match second {
                    Some(_) => {
                        assert!(outcome.is_ok(), "{:?}", outcome.err());
                        assert_eq!(*asked.lock().unwrap(), vec![false, true], "the kept token, then a fresh one, once");
                        assert_eq!(heard, vec![format!("AUTH XOAUTH2 {}", sasl::xoauth2_base64("you@example.org", "kept")), format!("AUTH XOAUTH2 {}", sasl::xoauth2_base64("you@example.org", "fresh"))]);
                    }
                    None => {
                        assert_eq!(outcome.err(), Some(SyncError::Said(crate::microsoft::SMTP_OFF, first.to_string())));
                        assert_eq!(*asked.lock().unwrap(), vec![false], "no second token: none would change it");
                    }
                }
            }
        });
    }

    /// A sending server that refuses a password, standing in on this computer
    /// for Yahoo's, Google's and any other (no TLS; nothing leaves the
    /// computer): it offers the sign-ins Yahoo's offers and refuses each one
    /// tried. Yahoo's and Google's names give the app password's sentence of
    /// each, whatever the server's words; another server's refusal stays the
    /// server's own, unless it asks for an app password itself. A password
    /// refused (535) is tried once, never again another way.
    #[test]
    fn a_password_refused_at_the_sending_server_tells_app_passwords_apart() {
        use crate::AppPasswords;
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let refused = "535 5.7.0 Authentication failed";
        let asks = "534 5.7.9 Application-specific password required";
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            for (named, answer, tries, expected) in [
                ("smtp.mail.yahoo.com", refused, 1, SyncError::AppPassword(AppPasswords::Yahoo, "Authentication failed".into())),
                // A refusal that says too many attempts, at Yahoo's too: said in the server's words,
                // never as an app password to make again (the review of 9 December 2026).
                ("smtp.mail.yahoo.com", "535 5.7.0 (#AUTH005) Too many bad auth attempts.", 1, SyncError::Login("(#AUTH005) Too many bad auth attempts.".into())),
                ("SMTP.Mail.Yahoo.com", refused, 1, SyncError::AppPassword(AppPasswords::Yahoo, "Authentication failed".into())),
                ("smtp.gmail.com", refused, 1, SyncError::AppPassword(AppPasswords::Google, "Authentication failed".into())),
                ("smtp.example.org", refused, 1, SyncError::Login("Authentication failed".into())),
                ("smtp.mail.yahoo.com.evil.example", refused, 1, SyncError::Login("Authentication failed".into())),
                ("smtp.example.org", asks, 2, SyncError::AppPassword(AppPasswords::Elsewhere, "Application-specific password required".into())),
            ] {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let server = tokio::spawn(async move {
                    let (stream, _) = listener.accept().await.unwrap();
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 stand-in ESMTP\r\n").await.unwrap();
                    let _ehlo = lines.next_line().await.unwrap().unwrap();
                    write.write_all(b"250-stand-in\r\n250-AUTH PLAIN LOGIN XOAUTH2 OAUTHBEARER\r\n250 8BITMIME\r\n").await.unwrap();
                    // Each sign-in tried, refused, until the client leaves.
                    let mut heard = Vec::new();
                    while let Ok(Some(line)) = lines.next_line().await {
                        heard.push(line);
                        if write.write_all(format!("{answer}\r\n").as_bytes()).await.is_err() {
                            break;
                        }
                    }
                    heard
                });
                let outcome = mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host("[127.0.0.1]").credentials(("jane@example.org", "not-an-app-password")).connect_plain().await.map(drop).map_err(|e| password_error(e, named));
                let heard = server.await.unwrap();
                assert!(heard.len() == tries && heard[0].starts_with("AUTH PLAIN "), "{named}: {heard:?}");
                assert_eq!(outcome.err(), Some(expected), "{named}: {answer}");
            }
        });
        // What is no refused password stays what it was, at Yahoo's too.
        assert!(matches!(password_error(mail_send::Error::Timeout, "smtp.mail.yahoo.com"), SyncError::Network(_)));
        assert!(matches!(password_error(mail_send::Error::UnsupportedAuthMechanism, "smtp.mail.yahoo.com"), SyncError::Login(_)));
    }

    /// A sending server kept as `smtp.<domain>` and refused for a
    /// certificate naming another host: the account's receiving server is
    /// tried, on 465 then 587, by a sign-in; the configuration is written
    /// only once one passed, with it. Nothing else is tried, and nothing
    /// changes for another kept server, another refusal, an account signed
    /// in on its provider's page, or a receiving server at Google or
    /// Microsoft.
    #[test]
    fn a_sending_server_kept_as_an_alias_moves_to_the_receiving_server_once_it_signs_in() {
        let dir = std::env::temp_dir().join(format!("sioul-send-moved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let written = "[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"ssl0.host.example\"\nsmtp_host = \"smtp.example.org\"\nsmtp_port = 465\nsmtp_security = \"tls\"\n";
        let refused = SyncError::TlsName { asked: "smtp.example.org".into(), presented: "ssl0.host.example".into() };
        let mut account = Account::imap("home", "jane@example.org", "ssl0.host.example", 993, Security::Tls, None);
        account.smtp_host = Some("smtp.example.org".into());
        account.smtp_port = Some(465);
        let tried = std::cell::RefCell::new(Vec::new());
        let only = |passes: Option<u16>| {
            let tried = &tried;
            move |candidate: &Account| {
                let port = candidate.smtp_port_or_default();
                tried.borrow_mut().push((candidate.smtp_host.clone().unwrap_or_default(), port, candidate.smtp_security));
                if Some(port) == passes { Ok(()) } else { Err(SyncError::Login("Authentication failed".into())) }
            }
        };
        // 465 refuses the sign-in, 587 takes it: 587 is kept, once it passed.
        std::fs::write(&path, written).unwrap();
        let moved = moved_to_receiving(&path, &account, &refused, only(Some(587))).unwrap().unwrap();
        assert_eq!((moved.smtp_host.as_deref(), moved.smtp_port, moved.smtp_security), (Some("ssl0.host.example"), Some(587), Security::Starttls));
        assert_eq!(tried.take(), [("ssl0.host.example".to_string(), 465, Security::Tls), ("ssl0.host.example".to_string(), 587, Security::Starttls)]);
        let kept: sioul_core::config::Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let kept = kept.account("home").unwrap();
        assert_eq!((kept.smtp_host.as_deref(), kept.smtp_port, kept.smtp_security), (Some("ssl0.host.example"), Some(587), Security::Starttls));
        // Neither passes: nothing written, nothing moved.
        std::fs::write(&path, written).unwrap();
        assert!(moved_to_receiving(&path, &account, &refused, only(None)).unwrap().is_none());
        assert_eq!(tried.take().len(), 2);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "the configuration untouched");
        // Nothing tried at all: another kept server, another refusal, a refusal of another name.
        let never = |_: &Account| -> Result<(), SyncError> { panic!("nothing is tried") };
        let mut typed = account.clone();
        typed.smtp_host = Some("out.host.example".into());
        let refused_typed = SyncError::TlsName { asked: "out.host.example".into(), presented: "other.host.example".into() };
        assert!(moved_to_receiving(&path, &typed, &refused_typed, never).unwrap().is_none(), "a sending server typed or found elsewhere");
        assert!(moved_to_receiving(&path, &account, &SyncError::Tls("UnknownIssuer".into()), never).unwrap().is_none(), "another certificate problem");
        assert!(moved_to_receiving(&path, &account, &SyncError::TlsName { asked: "mail.example.org".into(), presented: String::new() }, never).unwrap().is_none(), "a refusal of another name");
        // Never toward Google's or Microsoft's servers, never for an account signed in at its provider.
        for host in ["imap.gmail.com", "outlook.office365.com"] {
            let mut theirs = account.clone();
            theirs.host = Some(host.into());
            assert!(moved_to_receiving(&path, &theirs, &refused, never).unwrap().is_none(), "{host}");
        }
        let mut signed_in = account.clone();
        signed_in.auth = Some("microsoft".into());
        assert!(moved_to_receiving(&path, &signed_in, &refused, never).unwrap().is_none());
        // Its case and a final dot change nothing.
        let mut cased = account.clone();
        cased.smtp_host = Some("SMTP.Example.org.".into());
        std::fs::write(&path, written).unwrap();
        assert!(moved_to_receiving(&path, &cased, &SyncError::TlsName { asked: "smtp.example.org".into(), presented: String::new() }, only(Some(465))).unwrap().is_some());
        // What the status line says, once, naming both servers.
        let said = Moved { from: "smtp.example.org".into(), to: "ssl0.host.example".into() }.sentence(&Translator::new("en"), "home");
        assert!(said.starts_with("home") && said.contains("smtp.example.org") && said.contains("ssl0.host.example") && !said.contains("send-server"), "{said}");
        let said = Moved { from: "smtp.example.org".into(), to: "ssl0.host.example".into() }.sentence(&Translator::new("fr"), "maison");
        assert!(said.starts_with("maison") && said.contains("smtp.example.org") && said.contains("ssl0.host.example"), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sending server that refused the password: the outbox's next try,
    /// two minutes on, sends nothing (`hostclock`), never reaching the server
    /// to be refused again; forgiven (a new password saved), it goes.
    #[test]
    fn a_refused_sending_password_is_not_sent_again_by_itself() {
        crate::dav::stand_in::home();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut account = Account::imap("refused-smtp", "jane@example.org", "127.0.0.1", 993, Security::Tls, None);
        account.smtp_host = Some("127.0.0.1".into());
        account.smtp_port = Some(port);
        // Given for this server (`bound`): what stops it here is the refusal kept, not the binding.
        crate::bound::bind(&account).unwrap();
        let clock = crate::hostclock::of_server("127.0.0.1", port);
        crate::hostclock::refused(&clock, account.login().unwrap(), "535 5.7.8 Authentication failed");
        let outgoing = Outgoing { raw: b"Subject: x\r\n\r\nx\r\n".to_vec(), from: "jane@example.org".into(), recipients: vec!["alex@example.org".into()], apart: Vec::new() };
        let refused = send(&account, "old", &outgoing).unwrap_err();
        assert!(refused.wants_password(), "{refused:?}");
        assert!(listener.accept().is_err(), "nothing reached the server");
        // Forgiven for this host alone: `forgive_logins` would lift the refusals other tests hold meanwhile.
        crate::hostclock::forgive_host(&clock);
        assert!(crate::hostclock::may_ask(&clock, account.login()).is_ok());
    }

    /// An invitation whose organizer is an alias the account sends from (the
    /// event form's From, 10 December 2026) goes From that alias, as its
    /// ORGANIZER; one naming an address the account does not send from, and
    /// every other message, From the account's own address.
    #[test]
    fn an_invitation_goes_from_the_alias_it_names_its_organizer() {
        let mut account = Account::imap("home", "me@example.org", "mail.example.org", 993, Security::Tls, None);
        account.name = Some("Ana".into());
        let tr = Translator::new("en");
        let keys = pgp::Keys::default();
        let invitation = |organizer: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:from-1\r\nDTSTAMP:20261210T120000Z\r\nDTSTART:20270115T090000Z\r\nDTEND:20270115T093000Z\r\nSUMMARY:Review\r\nORGANIZER;CN=Ana:mailto:{organizer}\r\nATTENDEE;RSVP=TRUE:mailto:jane@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let from_line = |draft: &Draft, sends_as: &[String]| {
            let built = build_draft_with(&keys, &account, draft, &tr, None, sends_as).unwrap();
            String::from_utf8_lossy(&built.raw).lines().find(|l| l.starts_with("From:")).unwrap_or_default().to_string()
        };
        let aliases = vec!["hello@example.org".to_string()];
        let mut draft = Draft { account: "home".into(), to: vec!["jane@example.net".into()], subject: "Invitation: Review".into(), body: "Review".into(), calendar: Some(invitation("hello@example.org")), ..Draft::default() };
        assert!(from_line(&draft, &aliases).contains("<hello@example.org>"), "the alias it names");
        assert!(from_line(&draft, &[]).contains("<me@example.org>"), "an alias the account is not known to send from: its own address");
        draft.calendar = Some(invitation("someone@example.net"));
        assert!(from_line(&draft, &aliases).contains("<me@example.org>"), "never an address of someone else");
        draft.calendar = None;
        assert!(from_line(&draft, &aliases).contains("<me@example.org>"), "a plain message: the account's address");
    }

    /// Part 8, 10: Microsoft's servers file their own copy in Sent, as Gmail's do: no APPEND.
    #[test]
    fn microsoft_files_its_own_sent_copy() {
        let mut account = Account::imap("work", "you@contoso.example", "outlook.office365.com", 993, Security::Tls, None);
        account.auth = Some("microsoft".into());
        assert!(files_its_own_sent(&account));
        assert!(files_its_own_sent(&Account::imap("g", "you@gmail.com", "imap.gmail.com", 993, Security::Tls, None)));
        assert!(!files_its_own_sent(&Account::imap("o", "you@example.org", "mail.example.org", 993, Security::Tls, None)));
    }

    #[test]
    fn a_draft_your_security_key_signs_is_built_with_the_key() {
        let (card, public) = SoftCard::generate("0006:12345678", &["Card Holder <me@example.org>"], "123456").unwrap();
        let known = KnownCard {
            ident: "0006:12345678".into(),
            sign: card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: pgp::certificates_in(&public)[0].fingerprint().to_hex(),
            addresses: vec!["me@example.org".into()],
            ..KnownCard::default()
        };
        let keys = Keys { own: pgp::certificates_in(&public), cards: vec![known], ..Keys::default() };
        let account: Account = toml::from_str("id = \"me\"\naddress = \"me@example.org\"\nname = \"Card Holder\"\n").unwrap();
        let mut draft = Draft::new("me");
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.subject = "Signed at Send".into();
        draft.body = "Hello.".into();
        draft.sign = true;
        let tr = Translator::new("en");
        // Not from the ten seconds' end: at Send, with the key.
        assert!(matches!(build_draft_with(&keys, &account, &draft, &tr, None, &[]), Err(BuildError::CardNeeded(ident)) if ident == "0006:12345678"));
        let readers = SoftReaders::with(vec![card]);
        let wrong = sioul_core::securitykey::Password::from("000000");
        let access = CardAccess::new(&readers, &wrong, &|| {});
        assert!(matches!(build_draft_with(&keys, &account, &draft, &tr, Some(&access), &[]), Err(BuildError::Card(CardError::WrongPin { left: 2 }))));
        let pin = sioul_core::securitykey::Password::from("123456");
        let access = CardAccess::new(&readers, &pin, &|| {});
        let outgoing = build_draft_with(&keys, &account, &draft, &tr, Some(&access), &[]).unwrap();
        let text = String::from_utf8_lossy(&outgoing.raw).to_string();
        assert!(text.contains("multipart/signed") && text.contains("Autocrypt: addr=me@example.org"), "{text}");
        // The signature checks out with the key's certificate, as a reader's would.
        let reader = Keys { others: pgp::certificates_in(&public), ..Keys::default() };
        let sessions = SessionKeys::new();
        let (_, view) = pgp::open(&outgoing.raw, &reader, &Unlock::new(&|_| None, &sessions)).unwrap();
        assert!(view.signatures.len() == 1 && view.signatures[0].good, "{view:?}");
        assert_eq!(readers.card("0006:12345678", |c| c.operations), Some(1));
        // The CLI and the end of the ten seconds say where to send it from.
        assert!(BuildError::CardNeeded("x".into()).into_sync(&tr).detail().contains("window"));
    }

    /// With certificates when they alone can do what is asked: signed and encrypted, read by
    /// both, and a locked key said, nothing made.
    #[test]
    fn a_draft_goes_out_with_your_certificate() {
        // Writes Sioul's files where it reads them: never the person's own.
        crate::dav::stand_in::home();
        sioul_core::config::stand_ins_only();
        let import = |bytes: &[u8]| smime_own::import(bytes, "porte bleue é 9", &mut |_| Ok("lock".to_string())).unwrap();
        let noa = import(include_bytes!("../../sioul-core/tests/fixtures/smime/own/rsa.p12"));
        let paul = import(include_bytes!("../../sioul-core/tests/fixtures/smime/own/paul.p12"));
        let mine = Mine::load();
        let account: Account = toml::from_str("id = \"me\"\naddress = \"noa@example.net\"\nname = \"Noa Petit\"\n").unwrap();
        let mut draft = Draft::new("me");
        draft.to = vec!["Paul <paul@example.org>".into()];
        draft.bcc = vec!["noa@example.net".into()];
        draft.subject = "With a certificate".into();
        draft.body = "Hello Paul.".into();
        (draft.sign, draft.encrypt) = (true, true);
        let tr = Translator::new("en");
        let unlock = |_: &str| Some("lock".to_string());
        let outgoing = build_draft_either(&Keys::default(), &mine, &unlock, &account, &draft, &tr, None, &[]).unwrap();
        let (opened, seen) = sioul_core::smime::open_with(&outgoing.raw, &mine.certificates, &mine.own, &unlock).unwrap();
        assert!(String::from_utf8_lossy(&opened.unwrap()).contains("Hello Paul.") && seen.encrypted && seen.signatures.len() == 1);
        assert_eq!((outgoing.recipients.as_slice(), outgoing.apart.len()), (&["paul@example.org".to_string()][..], 1));
        let locked = build_draft_either(&Keys::default(), &mine, &|_| None, &account, &draft, &tr, None, &[]);
        assert!(matches!(locked, Err(BuildError::Other(SyncError::Message(said))) if said.contains("keyring")));
        for one in noa.iter().chain(&paul) {
            smime_own::remove(&one.fingerprint).unwrap();
        }
    }

    /// Batch A (18 October 2026): a phone that knows your security key only
    /// by what your computer shared (its certificate, public parts) encrypts
    /// to the recipients and to you, every recipient once, none dropped nor
    /// added, and hands your key by Autocrypt; your security key opens the
    /// sent copy. A recipient whose key is unknown stops it, said.
    #[test]
    fn the_phone_encrypts_to_its_recipients_and_to_you() {
        let (card, public) = SoftCard::generate("0006:12345678", &["Card Holder <me@example.org>"], "123456").unwrap();
        let mine = pgp::certificates_in(&public);
        let known = KnownCard {
            ident: "0006:12345678".into(),
            sign: card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: mine[0].fingerprint().to_hex(),
            addresses: vec!["me@example.org".into()],
            ..KnownCard::default()
        };
        // Jane's key, on a stand-in card of hers.
        let (jane_card, jane_public) = SoftCard::generate("0006:00000002", &["Jane <jane@example.org>"], "654321").unwrap();
        let jane_cert = pgp::certificates_in(&jane_public);
        let jane_known = KnownCard {
            ident: "0006:00000002".into(),
            sign: jane_card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: jane_card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: jane_cert[0].fingerprint().to_hex(),
            addresses: vec!["jane@example.org".into()],
            ..KnownCard::default()
        };
        let keys = Keys { own: mine.clone(), others: jane_cert.clone(), cards: vec![known], ..Keys::default() };
        let account: Account = toml::from_str("id = \"me\"\naddress = \"me@example.org\"\nname = \"Card Holder\"\n").unwrap();
        let mut draft = Draft::new("me");
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.subject = "Encrypted from the phone".into();
        draft.body = "Hello Jane.".into();
        draft.encrypt = true;
        let tr = Translator::new("en");
        let outgoing = build_draft_with(&keys, &account, &draft, &tr, None, &[]).unwrap();
        let text = String::from_utf8_lossy(&outgoing.raw).to_string();
        assert!(text.contains("multipart/encrypted") && text.contains("Autocrypt: addr=me@example.org"), "{text}");
        // Encrypted to Jane's key and to yours, no other (`sioul_core::pgp`'s own
        // tests open such a copy with the key itself).
        let recipients = pgp::recipients_of(&outgoing.raw);
        let decrypts = [jane_known.decrypt.clone(), keys.cards[0].decrypt.clone()];
        assert_eq!(recipients.len(), 2, "{recipients:?}");
        for recipient in &recipients {
            assert!(decrypts.iter().any(|d| !recipient.is_empty() && d.to_ascii_uppercase().ends_with(&recipient.to_ascii_uppercase())), "{recipient} among {decrypts:?}");
        }
        assert!(decrypts.iter().all(|d| recipients.iter().any(|r| d.to_ascii_uppercase().ends_with(&r.to_ascii_uppercase()))), "Jane and you");
        let _ = (jane_card, card);
        // The phone opens it: nothing of the key there, said (`PgpView::security_key`).
        let sessions = SessionKeys::new();
        let (opened, view) = pgp::open(&outgoing.raw, &keys, &Unlock::new(&|_| None, &sessions)).unwrap();
        assert!(opened.is_none() && view.security_key.as_deref() == Some("0006:12345678"), "{view:?}");
        // A recipient without a key: stopped and said, never sent to fewer.
        draft.to.push("Bob <bob@example.org>".into());
        assert!(build_draft_with(&keys, &account, &draft, &tr, None, &[]).is_err());
    }

    /// TODO §4 (10 November 2026): an encrypted message with recipients in
    /// Bcc names no Bcc recipient's key to anyone. To and Cc get one
    /// message, encrypted to their keys and yours; each Bcc recipient a copy
    /// of their own, encrypted to their key and yours, with the same
    /// Message-ID and no Bcc header. Your security key signs once for all
    /// of them, and each copy opens and checks out for its reader.
    #[test]
    fn each_bcc_recipient_of_an_encrypted_message_gets_a_copy_of_their_own() {
        use sequoia_openpgp::cert::prelude::*;
        let (card, public) = SoftCard::generate("0006:12345678", &["Card Holder <me@example.org>"], "123456").unwrap();
        let mine = pgp::certificates_in(&public);
        let known = KnownCard {
            ident: "0006:12345678".into(),
            sign: card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: mine[0].fingerprint().to_hex(),
            addresses: vec!["me@example.org".into()],
            ..KnownCard::default()
        };
        let make = |address: &str| CertBuilder::general_purpose(Some(format!("<{address}>"))).set_cipher_suite(CipherSuite::Cv25519).generate().unwrap().0;
        let (jane, carol, bob, dan) = (make("jane@example.org"), make("carol@example.org"), make("bob@example.net"), make("dan@example.com"));
        let public_of = |c: &sequoia_openpgp::Cert| c.clone().strip_secret_key_material();
        let keys = Keys { own: mine.clone(), others: [&jane, &carol, &bob, &dan].into_iter().map(public_of).collect(), cards: vec![known.clone()], ..Keys::default() };
        let account: Account = toml::from_str("id = \"me\"\naddress = \"me@example.org\"\nname = \"Card Holder\"\n").unwrap();
        let mut draft = Draft::new("me");
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.cc = vec!["carol@example.org".into()];
        // Bob twice, once in another case: one copy. Carol is also in Cc: none.
        draft.bcc = vec!["Bob <bob@example.net>".into(), "dan@example.com".into(), "BOB@example.net".into(), "carol@example.org".into()];
        draft.subject = "The minutes".into();
        draft.body = "Here they are.".into();
        draft.sign = true;
        draft.encrypt = true;
        let tr = Translator::new("en");
        let readers = SoftReaders::with(vec![card]);
        let pin = sioul_core::securitykey::Password::from("123456");
        let access = CardAccess::new(&readers, &pin, &|| {});
        let outgoing = build_draft_with(&keys, &account, &draft, &tr, Some(&access), &[]).unwrap();
        assert_eq!(readers.card("0006:12345678", |c| c.operations), Some(1), "signed once for every copy");
        assert_eq!(outgoing.recipients, vec!["jane@example.org".to_string(), "carol@example.org".to_string()], "Bcc gets no copy of the message for To and Cc");
        assert_eq!(outgoing.apart.iter().map(|a| a.recipient.as_str()).collect::<Vec<_>>(), vec!["bob@example.net", "dan@example.com"]);
        let subkeys = |c: &sequoia_openpgp::Cert| c.keys().subkeys().map(|k| k.key().fingerprint().to_hex()).collect::<Vec<_>>();
        let names = |raw: &[u8], cert: &sequoia_openpgp::Cert| pgp::recipients_of(raw).iter().any(|r| !r.is_empty() && subkeys(cert).iter().any(|k| k.to_ascii_uppercase().ends_with(&r.to_ascii_uppercase())));
        let me_decrypt = known.decrypt.to_ascii_uppercase();
        let names_me = |raw: &[u8]| pgp::recipients_of(raw).iter().any(|r| !r.is_empty() && me_decrypt.ends_with(&r.to_ascii_uppercase()));
        // The message for To and Cc names Jane's, Carol's and your keys, never Bob's nor Dan's.
        assert_eq!(pgp::recipients_of(&outgoing.raw).len(), 3);
        assert!(names(&outgoing.raw, &jane) && names(&outgoing.raw, &carol) && names_me(&outgoing.raw));
        assert!(!names(&outgoing.raw, &bob) && !names(&outgoing.raw, &dan));
        let message_id = |raw: &[u8]| String::from_utf8_lossy(raw).lines().find(|l| l.to_ascii_lowercase().starts_with("message-id:")).map(str::to_string);
        assert!(message_id(&outgoing.raw).is_some());
        let none = |_: &sequoia_openpgp::Fingerprint| None;
        let sessions = SessionKeys::new();
        for (copy, reader, other) in [(&outgoing.apart[0], &bob, &dan), (&outgoing.apart[1], &dan, &bob)] {
            // Their key and yours alone.
            assert_eq!(pgp::recipients_of(&copy.raw).len(), 2, "{}", copy.recipient);
            assert!(names(&copy.raw, reader) && names_me(&copy.raw) && !names(&copy.raw, other) && !names(&copy.raw, &jane) && !names(&copy.raw, &carol));
            assert_eq!(message_id(&copy.raw), message_id(&outgoing.raw));
            let text = String::from_utf8_lossy(&copy.raw).to_string();
            assert!(text.contains("<jane@example.org>") && !text.to_ascii_lowercase().contains("\nbcc:") && !text.contains("Here they are"), "{text}");
            // The copy opens for its reader, the signature good.
            let theirs = Keys { own: vec![reader.clone()], others: mine.clone(), ..Keys::default() };
            let (opened, view) = pgp::open(&copy.raw, &theirs, &Unlock::new(&none, &sessions)).unwrap();
            assert!(String::from_utf8_lossy(&opened.unwrap()).contains("Here they are"));
            assert!(view.encrypted && view.signatures.len() == 1 && view.signatures[0].good, "{view:?}");
        }
        // Jane opens hers, with the same good signature; Bob's copy does not open for her.
        let janes = Keys { own: vec![jane.clone()], others: mine.clone(), ..Keys::default() };
        let (opened, view) = pgp::open(&outgoing.raw, &janes, &Unlock::new(&none, &sessions)).unwrap();
        assert!(opened.is_some() && view.signatures[0].good, "{view:?}");
        assert!(pgp::open(&outgoing.apart[0].raw, &janes, &Unlock::new(&none, &sessions)).and_then(|(o, _)| o).is_none());
        // Only in Bcc: nothing goes to To and Cc, the message for Sent is yours alone.
        draft.to.clear();
        draft.cc.clear();
        draft.sign = false;
        let alone = build_draft_with(&keys, &account, &draft, &tr, None, &[]).unwrap();
        assert!(alone.recipients.is_empty() && alone.apart.len() == 3, "{:?}", alone.recipients);
        assert_eq!(pgp::recipients_of(&alone.raw).len(), 1);
        assert!(names_me(&alone.raw));
        // A Bcc recipient without a key stops it, said, as one in To does.
        draft.bcc.push("eve@example.org".into());
        assert!(build_draft_with(&keys, &account, &draft, &tr, None, &[]).is_err());
        // Not encrypted: one message to everyone, no copy apart.
        draft.bcc.pop();
        draft.encrypt = false;
        draft.to = vec!["jane@example.org".into()];
        let plain = build_draft_with(&keys, &account, &draft, &tr, None, &[]).unwrap();
        assert!(plain.apart.is_empty() && plain.recipients.len() == 5, "{:?}", plain.recipients);
    }

    /// An SMTP stand-in that takes the message for To and Cc and refuses
    /// one Bcc copy: the others go, on one connection, and what was missed
    /// is said with its recipient (`PartlySent`), so the draft is not sent
    /// twice. The message for To and Cc refused: that refusal, nothing more.
    #[test]
    fn a_bcc_copy_refused_is_said_and_the_rest_goes() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let outgoing = Outgoing {
            raw: b"Subject: x\r\n\r\nmain\r\n".to_vec(),
            from: "me@example.org".into(),
            recipients: vec!["jane@example.org".into()],
            apart: vec![
                compose::Apart { recipient: "bob@example.net".into(), raw: b"Subject: x\r\n\r\nbob\r\n".to_vec() },
                compose::Apart { recipient: "dan@example.com".into(), raw: b"Subject: x\r\n\r\ndan\r\n".to_vec() },
            ],
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (refuse, main_refused) in [("bob@example.net", false), ("jane@example.org", true)] {
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let server = tokio::spawn(async move {
                    let (stream, _) = listener.accept().await.unwrap();
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 stand-in ESMTP\r\n").await.unwrap();
                    let mut delivered = Vec::new();
                    let mut to = String::new();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let upper = line.to_ascii_uppercase();
                        let answer = if upper.starts_with("EHLO") {
                            "250-stand-in\r\n250 8BITMIME".to_string()
                        } else if upper.starts_with("MAIL FROM") || upper.starts_with("RSET") {
                            "250 OK".into()
                        } else if upper.starts_with("RCPT TO:") {
                            to = line[8..].trim().trim_matches(['<', '>']).to_string();
                            if to == refuse { "550 5.1.1 No such user".into() } else { "250 OK".into() }
                        } else if upper == "DATA" {
                            write.write_all(b"354 go\r\n").await.unwrap();
                            let mut body = String::new();
                            while let Ok(Some(l)) = lines.next_line().await {
                                if l == "." {
                                    break;
                                }
                                body.push_str(&l);
                            }
                            delivered.push((to.clone(), body));
                            "250 queued".into()
                        } else if upper.starts_with("QUIT") {
                            let _ = write.write_all(b"221 bye\r\n").await;
                            break;
                        } else {
                            "500 what".into()
                        };
                        write.write_all(format!("{answer}\r\n").as_bytes()).await.unwrap();
                    }
                    delivered
                });
                let mut client = mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host("[127.0.0.1]").connect_plain().await.unwrap();
                let sent = send_each(&mut client, &outgoing).await;
                let _ = client.quit().await;
                let delivered = server.await.unwrap();
                if main_refused {
                    assert!(matches!(sent, Err(SyncError::Refused(_))), "{sent:?}");
                    assert!(delivered.is_empty(), "{delivered:?}");
                } else {
                    assert!(matches!(&sent, Err(SyncError::PartlySent { detail, missed, filed: true, .. }) if detail.contains("bob@example.net") && !detail.contains("dan@") && *missed == ["bob@example.net"]), "{sent:?}");
                    let went: Vec<(&str, bool)> = delivered.iter().map(|(to, body)| (to.as_str(), body.ends_with("main") || body.ends_with("dan"))).collect();
                    assert_eq!(went, vec![("jane@example.org", true), ("dan@example.com", true)]);
                }
            });
        }
    }

    /// A server that says nothing after a Bcc copy: that copy may have left, said so, and nothing
    /// more goes on that connection; alone, the whole message is said so.
    #[test]
    fn a_bcc_copy_never_answered_is_said_so() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let apart = |to: &str| compose::Apart { recipient: to.into(), raw: b"Subject: x\r\n\r\nx\r\n".to_vec() };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for with_main in [true, false] {
            let outgoing = Outgoing { raw: b"Subject: x\r\n\r\nmain\r\n".to_vec(), from: "me@example.org".into(), recipients: if with_main { vec!["jane@example.org".into()] } else { Vec::new() }, apart: vec![apart("bob@example.net"), apart("dan@example.com")] };
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let server = tokio::spawn(async move {
                    let (stream, _) = listener.accept().await.unwrap();
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 stand-in ESMTP\r\n").await.unwrap();
                    let mut to = String::new();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let upper = line.to_ascii_uppercase();
                        if upper.starts_with("RCPT TO:") {
                            to = line[8..].trim().trim_matches(['<', '>']).to_string();
                        }
                        if upper == "DATA" {
                            write.write_all(b"354 go\r\n").await.unwrap();
                            while let Ok(Some(l)) = lines.next_line().await {
                                if l == "." {
                                    break;
                                }
                            }
                            // Taken whole, and the connection falls.
                            if to == "bob@example.net" {
                                break;
                            }
                        }
                        write.write_all(b"250 OK\r\n").await.unwrap();
                    }
                    to
                });
                let mut client = mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host("[127.0.0.1]").connect_plain().await.unwrap();
                let sent = send_each(&mut client, &outgoing).await.unwrap_err();
                assert_eq!(server.await.unwrap(), "bob@example.net", "nothing more goes there");
                if with_main {
                    assert!(matches!(&sent, SyncError::PartlySent { missed, unsure, .. } if *missed == ["bob@example.net", "dan@example.com"] && unsure == "bob@example.net"), "{sent:?}");
                    let said = sent.sentence(&sioul_core::i18n::Translator::new("en"), "home");
                    assert!(said.contains("bob@example.net may have it already"), "{said}");
                } else {
                    assert!(sent.may_have_left(), "{sent:?}");
                }
            });
        }
    }

    /// A message larger than its sending server takes (`SIZE`, RFC 1870) is
    /// refused before anything is sent, said with the server's limit in
    /// megabytes (the window keeps the draft on any refusal); one within it
    /// goes; a server that names no size never stops one. The size is read
    /// from the EHLO answer the sign-in is made with.
    #[test]
    fn a_message_over_the_server_s_size_is_refused_before_sending() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let small = Outgoing { raw: b"Subject: x\r\n\r\nsmall\r\n".to_vec(), from: "me@example.org".into(), recipients: vec!["jane@example.org".into()], apart: Vec::new() };
        let large = Outgoing { raw: format!("Subject: x\r\n\r\n{}\r\n", "a".repeat(1_100_000)).into_bytes(), ..small.clone() };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (advertised, outgoing, goes) in [("SIZE 1048576", &large, false), ("SIZE 1048576", &small, true), ("SIZE", &large, true)] {
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let ehlo = format!("250-stand-in\r\n250-AUTH PLAIN\r\n250 {advertised}");
                let server = tokio::spawn(async move {
                    let (stream, _) = listener.accept().await.unwrap();
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 stand-in ESMTP\r\n").await.unwrap();
                    let mut heard: Vec<String> = Vec::new();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let upper = line.to_ascii_uppercase();
                        heard.push(upper.split(' ').next().unwrap_or_default().to_string());
                        let answer = if upper.starts_with("EHLO") {
                            ehlo.clone()
                        } else if upper.starts_with("AUTH PLAIN") {
                            "235 2.7.0 Authentication successful".into()
                        } else if upper.starts_with("MAIL FROM") || upper.starts_with("RCPT TO:") || upper.starts_with("RSET") {
                            "250 OK".into()
                        } else if upper == "DATA" {
                            write.write_all(b"354 go\r\n").await.unwrap();
                            while let Ok(Some(l)) = lines.next_line().await {
                                if l == "." {
                                    break;
                                }
                            }
                            "250 queued".into()
                        } else if upper.starts_with("QUIT") {
                            let _ = write.write_all(b"221 bye\r\n").await;
                            break;
                        } else {
                            "500 what".into()
                        };
                        write.write_all(format!("{answer}\r\n").as_bytes()).await.unwrap();
                    }
                    heard
                });
                let mut client = mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host(HELO).say_ehlo(false).connect_plain().await.unwrap();
                let size = ehlo_and_sign_in(&mut client, Some(("me@example.org", "a password"))).await.unwrap();
                assert_eq!(size, (advertised != "SIZE").then_some(1_048_576), "{advertised}");
                let sent = send_within(&mut client, outgoing, size).await;
                let _ = client.quit().await;
                let heard = server.await.unwrap();
                assert!(heard.contains(&"AUTH".to_string()), "signed in: {heard:?}");
                if goes {
                    assert!(sent.is_ok(), "{sent:?}");
                    assert!(heard.contains(&"DATA".to_string()), "{heard:?}");
                } else {
                    assert_eq!(sent, Err(SyncError::Said(crate::said::TOO_LARGE, "1".into())));
                    assert!(!heard.contains(&"MAIL".to_string()), "nothing sent: {heard:?}");
                }
            });
        }
    }

    /// A message given whole to a server that never answers, or that closes
    /// there, may have left: said so, never as « not sent ». A refusal said
    /// after the final dot is a refusal.
    #[test]
    fn a_message_whose_server_never_answers_may_have_left() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        for (last, unsure) in [(None, true), (Some(""), true), (Some("554 5.7.1 refused\r\n"), false), (Some("250 queued\r\n"), false)] {
            tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let server = tokio::spawn(async move {
                    let (stream, _) = listener.accept().await.unwrap();
                    let (read, mut write) = stream.into_split();
                    let mut lines = BufReader::new(read).lines();
                    write.write_all(b"220 stand-in ESMTP\r\n").await.unwrap();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let answer = if line == "." {
                            match last {
                                None => continue,
                                Some("") => return,
                                Some(said) => said,
                            }
                        } else if line == "DATA" {
                            "354 go\r\n"
                        } else if line.starts_with("EHLO") || line.starts_with("MAIL") || line.starts_with("RCPT") {
                            "250 OK\r\n"
                        } else {
                            continue;
                        };
                        write.write_all(answer.as_bytes()).await.unwrap();
                    }
                });
                let mut client = mail_send::SmtpClientBuilder::new("127.0.0.1", port).unwrap().helo_host(HELO).connect_plain().await.unwrap();
                let sent = deliver(&mut client, "me@example.org", &["alex@example.org"], b"Subject: x\r\n\r\nx\r\n", Duration::from_millis(300)).await;
                assert_eq!(sent.as_ref().is_err_and(SyncError::may_have_left), unsure, "{last:?}: {sent:?}");
                assert_eq!(sent.is_ok(), last.is_some_and(|l| l.starts_with("250")), "{sent:?}");
                drop(client);
                server.await.unwrap();
            });
        }
    }

    /// TODO §4 (10 November 2026), CI's virtual card
    /// (.github/workflows/virtual-card.yml; docs/client.md, "Your keys on a
    /// security key"): an OpenPGP card that is none of Sioul's stand-ins,
    /// opcard-rs, through the system's smart card service (pcscd and
    /// vsmartcard's virtual reader), its keys made on it by `oct` with their
    /// certificate. Read as Sioul reads a key, its certificate checked
    /// against it, a message to yourself signed and encrypted at Send with
    /// its PIN, then opened with the key: the transport (`smartcard.rs`) and
    /// the card protocol (`ocard.rs`) against another card's firmware.
    /// Ignored, and nothing done unless CI says so (`CI=true`) and names the
    /// certificate (`SIOUL_VIRTUAL_CARD`): never a real key, whose PIN tries
    /// a wrong PIN would spend.
    #[test]
    #[ignore = "CI's virtual card alone"]
    fn a_virtual_card_through_the_system_s_smart_card_service() {
        let (Some(certificate), Ok("true")) = (std::env::var_os("SIOUL_VIRTUAL_CARD"), std::env::var("CI").as_deref()) else {
            eprintln!("Not CI's virtual card: nothing done.");
            return;
        };
        let readers = crate::securitykey::readers();
        let present = readers.present().unwrap();
        assert!(!present.is_empty() && present.iter().all(|reader| reader.starts_with("Virtual PCD")), "the virtual reader alone: {present:?}");
        let cards = sioul_core::securitykey::cards(readers).unwrap();
        assert_eq!(cards.len(), 1, "{cards:?}");
        let card = &cards[0];
        let cert = pgp::certificates_in(&std::fs::read(certificate).unwrap()).remove(0);
        let checked = sioul_core::securitykey::check(&cert, card).unwrap();
        assert!(checked.signs && checked.decrypts, "{checked:?}");
        let known = KnownCard {
            ident: card.ident.clone(),
            sign: card.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: cert.fingerprint().to_hex(),
            addresses: vec!["card@example.org".into()],
            ..KnownCard::default()
        };
        let keys = Keys { own: vec![cert.clone()], cards: vec![known], ..Keys::default() };
        let account: Account = toml::from_str("id = \"me\"\naddress = \"card@example.org\"\nname = \"Card Holder\"\n").unwrap();
        let mut draft = Draft::new("me");
        draft.to = vec!["Card Holder <card@example.org>".into()];
        draft.subject = "A virtual card".into();
        draft.body = "Signed and sealed on a virtual card.".into();
        draft.sign = true;
        draft.encrypt = true;
        let tr = Translator::new("en");
        let pin = sioul_core::securitykey::Password::from("123456");
        let access = CardAccess::new(readers, &pin, &|| {});
        let outgoing = build_draft_with(&keys, &account, &draft, &tr, Some(&access), &[]).unwrap();
        assert!(String::from_utf8_lossy(&outgoing.raw).contains("multipart/encrypted"));
        let sessions = SessionKeys::new();
        let unlock = Unlock::new(&|_| None, &sessions).with_card(&access);
        let (opened, view) = pgp::open(&outgoing.raw, &keys, &unlock).unwrap();
        assert!(String::from_utf8_lossy(&opened.expect("opened with the card")).contains("on a virtual card"), "{view:?}");
        assert!(view.encrypted && view.signatures.len() == 1 && view.signatures[0].good, "{view:?}");
        // A wrong PIN is said with its tries left, the card read again after.
        let wrong = sioul_core::securitykey::Password::from("654321");
        let refused = CardAccess::new(readers, &wrong, &|| {});
        assert!(matches!(build_draft_with(&keys, &account, &draft, &tr, Some(&refused), &[]), Err(BuildError::Card(CardError::WrongPin { left: 2 }))));
        let after = sioul_core::securitykey::cards(readers).unwrap();
        assert_eq!(after[0].pin_tries, 2);
    }

    const LEASE: &str = "From: Jane <jane@example.org>\r\nTo: Card Holder <me@example.org>\r\nSubject: The lease\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\nMessage-ID: <lease-send@example.org>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nThe secret clause is on page four.\r\n";

    fn answer_to(copy: &Path) -> Draft {
        let mut draft = Draft::new("me");
        draft.kind = DraftKind::Reply;
        draft.original = Some(copy.to_path_buf());
        draft.in_reply_to = Some("lease-send@example.org".into());
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.subject = "Re: The lease".into();
        draft.body = "Fine by me.".into();
        draft.encrypt = true;
        draft
    }

    /// What Jane reads of what was sent: opened with her key, in clear.
    fn as_jane_reads(raw: &[u8], jane: &Keys) -> String {
        let sessions = SessionKeys::new();
        let (opened, _) = pgp::open(raw, jane, &Unlock::new(&|_| None, &sessions)).expect("protected");
        String::from_utf8_lossy(&opened.expect("Jane opens it")).to_string()
    }

    /// Batch B (19 October 2026): the copy of an encrypted message answered
    /// stays encrypted beside the draft; at Send it opens in memory with the
    /// security key that signs, in the same access (one PIN, two uses), and
    /// the quote goes encrypted, to Jane and to you. Opened once, its session
    /// key opens it again without the key. Unencrypted, the answer goes
    /// without its quote; a forward does not go at all.
    #[test]
    fn an_encrypted_message_answered_opens_at_send_with_the_key_that_signs() {
        let (card, public) = SoftCard::generate_rsa("0006:12345678", &["Card Holder <me@example.org>"], "123456").unwrap();
        let mine = pgp::certificates_in(&public);
        let known = KnownCard {
            ident: "0006:12345678".into(),
            sign: card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: mine[0].fingerprint().to_hex(),
            addresses: vec!["me@example.org".into()],
            ..KnownCard::default()
        };
        let jane = pgp::certificates_in(&pgp::stand_in_key("Jane <jane@example.org>").unwrap());
        let keys = Keys { own: mine.clone(), others: jane.clone(), cards: vec![known], ..Keys::default() };
        let jane_keys = Keys { own: jane.clone(), others: mine.clone(), ..Keys::default() };
        let dir = std::env::temp_dir().join(format!("sioul-send-quote-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("q1.eml");
        let sealed = pgp::seal_message(LEASE.as_bytes(), &[&mine[0]]).unwrap();
        std::fs::write(&copy, &sealed).unwrap();
        let account: Account = toml::from_str("id = \"me\"\naddress = \"me@example.org\"\nname = \"Card Holder\"\n").unwrap();
        let mut draft = answer_to(&copy);
        draft.sign = true;
        let tr = Translator::new("en");
        // Not from the ten seconds' end: only your key opens it, in its window.
        assert!(matches!(build_draft_with(&keys, &account, &draft, &tr, None, &[]), Err(BuildError::OpenNeeded(ident)) if ident == "0006:12345678"));
        assert!(BuildError::OpenNeeded("x".into()).into_sync(&tr).detail().contains("window"));
        let readers = SoftReaders::with(vec![card]);
        let pin = sioul_core::securitykey::Password::from("123456");
        let access = CardAccess::new(&readers, &pin, &|| {});
        let outgoing = build_draft_with(&keys, &account, &draft, &tr, Some(&access), &[]).unwrap();
        assert_eq!(readers.card("0006:12345678", |c| c.operations), Some(2), "opened, then signed");
        let text = String::from_utf8_lossy(&outgoing.raw).to_string();
        assert!(text.contains("multipart/encrypted") && !text.contains("secret clause"), "{text}");
        let read = as_jane_reads(&outgoing.raw, &jane_keys);
        assert!(read.contains("Fine by me.") && read.contains("The secret clause is on page four."), "{read}");
        // To you too: your own certificate among its recipients.
        let recipients = pgp::recipients_of(&outgoing.raw);
        assert!(recipients.iter().any(|r| keys.cards[0].decrypt.to_ascii_uppercase().ends_with(&r.to_ascii_uppercase())), "{recipients:?}");
        // The copy stays as it came.
        assert_eq!(std::fs::read(&copy).unwrap(), sealed);
        // Its session key kept in memory: opened again without the key.
        draft.sign = false;
        let again = build_draft_with(&keys, &account, &draft, &tr, None, &[]).unwrap();
        assert!(as_jane_reads(&again.raw, &jane_keys).contains("The secret clause"));
        assert_eq!(readers.card("0006:12345678", |c| c.operations), Some(2), "the key not asked again");
        // Unencrypted: the answer goes, without the quote; a forward does not.
        draft.encrypt = false;
        let plain = build_draft_with(&keys, &account, &draft, &tr, None, &[]).unwrap();
        let plain = String::from_utf8_lossy(&plain.raw).to_string();
        assert!(plain.contains("Fine by me.") && !plain.contains("secret clause") && !plain.contains("multipart/encrypted"), "{plain}");
        draft.kind = DraftKind::Forward;
        assert!(matches!(build_draft_with(&keys, &account, &draft, &tr, None, &[]), Err(BuildError::Other(SyncError::Message(m))) if m == tr.text("pgp-forward-needs-encryption", None)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With your key here, the copy opens at Send without asking anything;
    /// encrypted to someone else's key alone, it opens nowhere: the encrypted
    /// reply goes without its quote, a forward does not go.
    #[test]
    fn a_key_here_opens_the_copy_and_a_stranger_s_does_not() {
        let me = pgp::certificates_in(&pgp::stand_in_key("Me <me@example.org>").unwrap());
        let jane = pgp::certificates_in(&pgp::stand_in_key("Jane <jane@example.org>").unwrap());
        let bob = pgp::certificates_in(&pgp::stand_in_key("Bob <bob@example.org>").unwrap());
        let keys = Keys { own: me.clone(), others: jane.clone(), ..Keys::default() };
        let jane_keys = Keys { own: jane.clone(), others: me.clone(), ..Keys::default() };
        let dir = std::env::temp_dir().join(format!("sioul-send-here-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mine, bobs) = (dir.join("q2.eml"), dir.join("q3.eml"));
        std::fs::write(&mine, pgp::seal_message(LEASE.as_bytes(), &[&me[0]]).unwrap()).unwrap();
        std::fs::write(&bobs, pgp::seal_message(LEASE.as_bytes(), &[&bob[0]]).unwrap()).unwrap();
        let account: Account = toml::from_str("id = \"me\"\naddress = \"me@example.org\"\nname = \"Me\"\n").unwrap();
        let tr = Translator::new("en");
        let outgoing = build_draft_with(&keys, &account, &answer_to(&mine), &tr, None, &[]).unwrap();
        assert!(as_jane_reads(&outgoing.raw, &jane_keys).contains("The secret clause is on page four."));
        assert!(!String::from_utf8_lossy(&outgoing.raw).contains("secret clause"));
        let unquoted = build_draft_with(&keys, &account, &answer_to(&bobs), &tr, None, &[]).unwrap();
        let read = as_jane_reads(&unquoted.raw, &jane_keys);
        assert!(read.contains("Fine by me.") && !read.contains("secret clause"), "{read}");
        let mut forward = answer_to(&bobs);
        forward.kind = DraftKind::Forward;
        assert!(matches!(build_draft_with(&keys, &account, &forward, &tr, None, &[]), Err(BuildError::Other(SyncError::Message(m))) if m == tr.text("pgp-forward-locked", None)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
