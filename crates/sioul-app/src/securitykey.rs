// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your security key behind the window (docs/client.md, "Your keys on a
//! security key"): the band of the writing window and of the Reader (plug the
//! key in, its PIN, a touch, what went wrong, in words), signing at Send
//! before the ten seconds of "Undo", opening a message on "Open with your
//! security key", the PIN held in memory for fifteen quiet minutes, the key's
//! setup in Accounts ▸ Encryption, and "Let GnuPG release it"; GnuPG's own
//! steps as buttons there ("Import from GnuPG", "Renew for two years") and
//! "Send it to keys.openpgp.org", each run on its press only, its command
//! kept under "By hand" to copy.
//!
//! Nothing here touches the key unless you asked: a message shown is never
//! opened with it, and no lookup runs by itself. A demo profile never reaches
//! the system's smart card service: it has a key of its own, made of
//! software, whose PIN is 123456.

use crate::backend::{QtThread, Shared, json, load_config, offline, say, tell, tr};
use cxx_qt_lib::QString;
use sioul_core::compose::{Draft, DraftKind};
use sioul_core::i18n::Translator;
use sioul_core::pgp::{self, Keys, Place};
use sioul_core::securitykey::{self, CardAccess, CardError, CardInfo, KnownCard, NoReaders, Password, PinMemory, Purpose, Readers, Remedy, SoftCard, SoftReaders, Touch};
use sioul_sync::securitykey::{Gnupg, GnupgProblem, GnupgStep, Looked, Released};
use sioul_sync::send::BuildError;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The PIN, held in memory for fifteen quiet minutes after its last use.
static PIN: Mutex<PinMemory> = Mutex::new(PinMemory::new());
/// Whether the watch over the held PIN runs.
static WATCHING: AtomicBool = AtomicBool::new(false);
/// The bands waiting for the key to be plugged in, by their context, until "Not now".
static WAITING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// The bands told that their key has one PIN try left: the PIN typed next there is sent (review of 23 October 2026, F1).
static LAST_TRY: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// What the setup read from the key, for "Look for it" and "Import a file…".
static SETUP: Mutex<Option<CardInfo>> = Mutex::new(None);
/// The window, told when the PIN is held or forgotten: Accounts offers "Forget the PIN now" then.
static WINDOW: Mutex<Option<QtThread>> = Mutex::new(None);

/// How often Sioul looks whether a key it waits for came, or whether the key whose PIN it holds went.
const LOOK_EVERY: Duration = Duration::from_millis(1500);
/// How long a band waits for its key before it stops looking.
const WAIT_AT_MOST: Duration = Duration::from_secs(5 * 60);
/// How long a PIN typed waits for its key: then forgotten, asked again (review of 23 October 2026, F2).
const PIN_WAITS_AT_MOST: Duration = Duration::from_secs(60);
/// The band of the setup, in Accounts ▸ Encryption.
const SETUP_BAND: &str = "setup";

/// The demo's security key: software behind the same traits, its PIN 123456,
/// a touch asked to sign; its certificate names the profile's first address.
struct Demo {
    readers: SoftReaders,
    certificate: Vec<u8>,
}

fn demo() -> Option<&'static Demo> {
    static DEMO: OnceLock<Option<Demo>> = OnceLock::new();
    DEMO.get_or_init(|| {
        let config = load_config();
        let accounts: Vec<_> = config.accounts.iter().filter(|a| a.address.is_some()).collect();
        // One user ID per address, named when an account names it.
        let mut userids: Vec<String> = Vec::new();
        for account in &accounts {
            let address = account.address.clone().unwrap_or_default();
            if userids.iter().any(|u| u.ends_with(&format!("<{address}>"))) {
                continue;
            }
            let name = accounts.iter().filter(|a| a.address.as_deref() == Some(address.as_str())).find_map(|a| a.name.clone()).unwrap_or_default();
            userids.push(format!("{name} <{address}>").trim().to_string());
        }
        let userids: Vec<&str> = userids.iter().map(String::as_str).collect();
        let (mut card, certificate) = SoftCard::generate("0006:01234567", &userids, "123456").ok()?;
        card.info.holder = accounts.first().and_then(|a| a.name.clone()).unwrap_or_default();
        if let Some(slot) = card.info.sign.as_mut() {
            slot.touch = Touch::On;
        }
        card.touch_delay = Duration::from_secs(4);
        Some(Demo { readers: SoftReaders::with(vec![card]), certificate })
    })
    .as_ref()
}

/// Where security keys are: the system's smart card service; in a demo, the demo's own key, never a real one.
fn readers() -> &'static dyn Readers {
    static NONE: NoReaders = NoReaders;
    if offline() {
        return demo().map_or(&NONE as &dyn Readers, |d| &d.readers as &dyn Readers);
    }
    sioul_sync::securitykey::readers()
}

/// What the band of a writing window, of the Reader or of the setup shows, as JSON.
#[derive(serde::Serialize, Default)]
struct Band {
    /// "working", "plug", "pin", "touch", "problem", "found", "missing", "done".
    state: &'static str,
    /// What it says.
    line: String,
    /// Under the PIN's field: "2 tries left.", when fewer than the most seen.
    tries: String,
    /// Said in warm colours: a wrong PIN, a problem; never red.
    warm: bool,
    /// The problem's button: "retry" (ask the key again), "release" (Let
    /// GnuPG release it), "lookup" (look for the certificate again), or none.
    action: &'static str,
    /// The key's fingerprint, for `gpg --export` in the setup's hint.
    fingerprint: String,
    /// The key it is about ("0006:12345678"): "Send it to keys.openpgp.org" after a renewal.
    ident: String,
    /// The commands that do by hand what the buttons do, to copy ("By hand").
    commands: Vec<String>,
}

fn tell_band(qt: &QtThread, context: &str, band: Band) {
    // A phone reads keys (NFC's reader mode, ahead of other apps) only while a band asks for one.
    if taps() {
        readers().want(matches!(band.state, "pin" | "plug" | "working" | "touch"));
    }
    let (context, state) = (context.to_string(), json(&band));
    let _ = qt.queue(move |mut sioul| sioul.as_mut().security_key_changed(QString::from(&context), QString::from(&state)));
}

fn working(qt: &QtThread, context: &str, id: &'static str) {
    tell_band(qt, context, Band { state: "working", line: tr().text(working_words(&way(), id), None), ..Band::default() });
}

/// Held to a phone, the key is used while it stays there: "keep holding it".
/// Plugged in, the computer's words.
fn working_words(way: &Way, id: &'static str) -> &'static str {
    if way.held() && matches!(id, "seckey-signing" | "seckey-opening") { "seckey-holding" } else { id }
}

/// How the key is reached here, for the words: on a computer, plugged in; on
/// a phone, in one visit (PIN first), held against it or plugged into its
/// USB-C port, NFC perhaps missing or off.
#[derive(Debug, Clone, Default, PartialEq)]
struct Way {
    /// One visit, PIN first: a phone.
    taps: bool,
    /// The key in reach, or the last one used, came by cable.
    cable: bool,
    /// The way missing, while a key can still be plugged in.
    note: Option<CardError>,
}

impl Way {
    fn of(readers: &dyn Readers) -> Way {
        Way { taps: readers.taps(), cable: readers.by_cable(), note: readers.reach_note() }
    }

    /// Held against a phone: the tap is the touch, the key moves away.
    fn held(&self) -> bool {
        self.taps && !self.cable
    }
}

fn way() -> Way {
    Way::of(readers())
}

/// The words that say how to read your security key on this device: on a
/// phone, held against it (`<id>-phone`); on a computer, plugged in.
pub(crate) fn read_here_words(computer: &'static str) -> &'static str {
    read_here_in(cfg!(target_os = "android"), computer)
}

fn read_here_in(phone: bool, computer: &'static str) -> &'static str {
    if !phone {
        return computer;
    }
    match computer {
        "seckey-sign-read-here" => "seckey-sign-read-here-phone",
        "seckey-source-shared-computer" => "seckey-source-shared-phone",
        "pgp-read-card-here" => "pgp-read-card-here-phone",
        other => other,
    }
}

/// Whether the key is used in one tap: a phone, over NFC (its PIN asked
/// first, never held; the key held while it works; docs/android.md).
fn taps() -> bool {
    readers().taps()
}

/// A failure in words, a phone's own where they differ: a key moved away, or
/// unplugged, before it finished; a touch the key would not take over NFC; a
/// key locked (unlocked on a computer).
fn sentence(error: &CardError, purpose: Purpose) -> String {
    sentence_in(&way(), error, purpose, tr())
}

fn sentence_in(way: &Way, error: &CardError, purpose: Purpose, words: &Translator) -> String {
    let sign = purpose == Purpose::Sign;
    if way.taps {
        match error {
            CardError::Removed if way.cable => return words.text(if sign { "seckey-unplugged-sign" } else { "seckey-unplugged" }, None),
            CardError::Removed => return words.text(if sign { "seckey-moved-away-sign" } else { "seckey-moved-away" }, None),
            CardError::TouchMissed if !way.cable => return words.text("seckey-nfc-touch", None),
            CardError::Blocked | CardError::WrongPin { left: 0 } => return words.text("seckey-blocked-phone", None),
            CardError::LastTry => return words.text("seckey-last-try-phone", None),
            _ => {}
        }
    }
    error.sentence(words, purpose)
}

/// What the band says while it waits for the key: plug it in; on a phone,
/// hold it or plug it in (plug it in only, without NFC or with NFC off).
fn waiting_line(purpose: Purpose) -> String {
    waiting_in(&way(), purpose, tr())
}

fn waiting_in(way: &Way, purpose: Purpose, words: &Translator) -> String {
    if !way.taps {
        return CardError::Absent.sentence(words, purpose);
    }
    words.text(
        match way.note {
            Some(CardError::NoNfc) => "seckey-plug-phone",
            Some(CardError::NfcOff) => "seckey-plug-nfc-off",
            _ => "seckey-hold",
        },
        None,
    )
}

/// The waiting band's button: "Open NFC settings" while NFC is off.
fn waiting_action(way: &Way) -> &'static str {
    if way.taps && way.note == Some(CardError::NfcOff) { "nfc-settings" } else { "" }
}

/// What came from the PIN's field looks like a one-time password the key
/// typed when touched (Yubico OTP: 32 to 64 letters of its modhex alphabet,
/// 44 most often, then Enter), not a PIN: never given to the key, which would
/// count it as a wrong PIN.
fn typed_by_the_key(typed: &str) -> bool {
    // In capitals too: Caps Lock, or a key set to type with Shift (review of 23 October 2026, F7).
    (32..=64).contains(&typed.len()) && typed.bytes().all(|b| b"cbdefghijklnrtuv".contains(&b.to_ascii_lowercase()))
}

/// The PIN as typed, taken into Sequoia's protected memory, and the plain
/// copy wiped (review of 23 October 2026, F3); empty, none. The copies QML and
/// Qt made before (the field's text, the QString) are theirs: QML's string is
/// emptied at once, the QString freed by Qt, neither can be overwritten.
fn take_pin(mut typed: String) -> Option<Password> {
    let pin = (!typed.is_empty()).then(|| Password::from(typed.as_str()));
    // SAFETY: zeros keep the string valid UTF-8.
    let bytes = unsafe { typed.as_mut_vec() };
    for byte in bytes.iter_mut() {
        // SAFETY: a byte of the string's own buffer, written through a volatile
        // pointer so that the write is not dropped as dead.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    typed.clear();
    pin
}

/// Whether a PIN typed has waited for its key as long as it may.
fn pin_waited_too_long(typed: bool, waited: Duration) -> bool {
    typed && waited > PIN_WAITS_AT_MOST
}

/// The band asks for the PIN again, saying the key typed a code.
fn not_a_pin(qt: &QtThread, context: &str) {
    tell_band(qt, context, Band { state: "pin", line: tr().text("seckey-pin-otp", None), warm: true, ..Band::default() });
}

fn problem_line(qt: &QtThread, context: &str, line: String, action: &'static str) {
    tell_band(qt, context, Band { state: "problem", line, warm: true, action, ..Band::default() });
}

/// The security key asked at Send, as JSON {ident, label, signs}: the one
/// that signs the draft (signs: true), else the one that opens the encrypted
/// message it answers, for its quote (signs: false); or {expired: …} when the
/// signing key's certificate expired; or {cannot: …}, nothing sent, when
/// Send would only be refused later (review of 19 October 2026, F15): the
/// key cannot sign here (a phone; on a computer, a key read on another
/// computer, F18), or an encrypted message forwarded unencrypted, or where
/// nothing opens it. "" when no security key is asked (on a phone, a reply
/// then goes without its quote, as its window says).
pub(crate) fn for_draft(id: &str) -> String {
    let Some(draft) = Draft::by_id(id) else { return String::new() };
    let Some(address) = load_config().account(&draft.account).and_then(|a| a.address.clone()) else { return String::new() };
    let keys = Keys::load();
    let here = sioul_sync::securitykey::usable_here();
    let cannot = |id: &str| json(&serde_json::json!({ "cannot": tr().text(id, None) }));
    // A forward carries the message itself: only encrypted, only from where it opens.
    if draft.kind == DraftKind::Forward
        && let Some(id) = forward_refused(draft.encrypt, &crate::crypto::answered(crate::crypto::copy_of(&draft).as_deref()))
    {
        return cannot(id);
    }
    // The message answered, encrypted, opened at Send in the same band that signs.
    let opens = quote_card(&draft, &keys);
    let label = |ident: &str| keys.all_cards().find(|c| c.ident == ident).map(|c| c.label(tr())).unwrap_or_default();
    let signs = draft.sign && !crate::crypto::goes_with_smime(&draft, &address, &keys);
    match signs.then(|| keys.own_for(&address)) {
        // A phone, until it can use the key: said, nothing sent.
        Some(Some(pgp::Own { place: Place::Card { .. }, .. })) if !here => cannot("seckey-sign-not-here"),
        Some(Some(pgp::Own { place: Place::Card { ident }, .. })) => json(&serde_json::json!({ "ident": ident, "label": label(&ident), "signs": true })),
        // Your security key serves the address, read on another device: it signs only where it was read.
        Some(None) if keys.card_for(&address).is_none() && keys.serving_card(&address).is_some() => cannot(if here { read_here_words("seckey-sign-read-here") } else { "seckey-sign-not-here" }),
        // No key signs for this address now: its certificate expired, said.
        signing => match matches!(signing, Some(None)).then(|| expired_line(&keys, &address)).flatten() {
            Some(line) => json(&serde_json::json!({ "expired": line })),
            None => opens.filter(|_| here).map(|ident| json(&serde_json::json!({ "ident": ident, "label": label(&ident), "signs": false }))).unwrap_or_default(),
        },
    }
}

/// Why Send refuses a forward at once (review of 19 October 2026, F15: it
/// was refused only at the end of the ten seconds): its copy is encrypted
/// and the forward is not, or nothing here opens it (encrypted to a key
/// this device cannot use, or to none of yours: the words the window shows
/// under the text, F16). None: it may go.
fn forward_refused(encrypt: bool, answered: &crate::crypto::Answered) -> Option<&'static str> {
    use crate::crypto::Answered;
    match answered {
        Answered::Clear => None,
        _ if !encrypt => Some("pgp-forward-needs-encryption"),
        Answered::Elsewhere => Some("seckey-forward-not-here"),
        Answered::NoKey => Some("compose-forward-sealed-no-key"),
        Answered::Opens(_) | Answered::AtSend => None,
    }
}

/// The security key that must open the message a draft answers or
/// forwards, at Send: its copy is encrypted, the answer is encrypted (else
/// it is not quoted), and neither a session key kept since you opened it nor
/// a key here opens it now. Opened in memory only, to know.
pub(crate) fn quote_card(draft: &Draft, keys: &Keys) -> Option<String> {
    if !draft.encrypt {
        return None;
    }
    let raw = crate::crypto::copy_of(draft)?;
    if !pgp::is_encrypted(&raw) {
        return None;
    }
    let passphrase = |fingerprint: &pgp::Fingerprint| sioul_sync::secret::pgp_passphrase(&fingerprint.to_hex());
    let unlock = pgp::Unlock::new(&passphrase, pgp::SessionKeys::global());
    match pgp::open(&raw, keys, &unlock) {
        Some((Some(_), _)) => None,
        _ => unlock.wanted(),
    }
}

/// What the writing window says when the security key that signs for
/// `address` has an expired certificate: the date, and how to renew it.
pub(crate) fn expired_line(keys: &Keys, address: &str) -> Option<String> {
    let (known, cert) = keys.card_for(address)?;
    let expires = securitykey::expiry_of(cert, &[&known.sign, &known.decrypt]);
    securitykey::expiry_line(tr(), expires, &cert.fingerprint().to_hex(), now_unix()).filter(|(_, warm)| *warm).map(|(line, _)| line)
}

fn now_unix() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// The PIN to use: the one typed, else the one held (not for a key that asks
/// it for each signature, decision 5); with what the key says, read without
/// its PIN. None as the PIN: the band asks for it.
fn pin_for(ident: &str, typed: Option<&Password>, purpose: Purpose) -> Result<(CardInfo, Option<Password>), CardError> {
    pin_from(readers(), || Keys::load().all_cards().find(|c| c.ident.eq_ignore_ascii_case(ident)).cloned(), ident, typed, purpose)
}

/// `pin_for` with its readers, and what Sioul knows of the key (`known`).
fn pin_from(readers: &dyn Readers, known: impl FnOnce() -> Option<KnownCard>, ident: &str, typed: Option<&Password>, purpose: Purpose) -> Result<(CardInfo, Option<Password>), CardError> {
    // A phone: the PIN first, from what Sioul knows of the key, before the tap
    // that does everything (never a read on its own); never held there.
    if readers.taps() {
        let known = known().ok_or(CardError::Absent)?;
        return Ok((as_info(&known), typed.cloned()));
    }
    let info = securitykey::cards(readers)?.into_iter().find(|c| c.ident.eq_ignore_ascii_case(ident)).ok_or(CardError::Absent)?;
    if info.pin_tries == 0 {
        return Err(CardError::Blocked);
    }
    if let Some(typed) = typed {
        return Ok((info, Some(typed.clone())));
    }
    if purpose == Purpose::Sign && info.pin_each_signature {
        return Ok((info, None));
    }
    let held = PIN.lock().ok().and_then(|mut memory| memory.get(ident, Instant::now()));
    Ok((info, held))
}

/// The band asks for the PIN, with the tries left when fewer than the most seen.
fn ask_pin(qt: &QtThread, context: &str, info: &CardInfo, purpose: Purpose) {
    let known = securitykey::known_cards().into_iter().find(|c| c.ident.eq_ignore_ascii_case(&info.ident)).unwrap_or_default();
    let tries = known.tries_line(info.pin_tries, tr()).unwrap_or_default();
    let line = if purpose == Purpose::Sign && info.pin_each_signature { "seckey-pin-each" } else { "seckey-pin" };
    tell_band(qt, context, Band { state: "pin", line: tr().text(line, None), warm: !tries.is_empty(), tries, ..Band::default() });
}

/// Tells the window the keys' state changed: the PIN held, or forgotten.
fn keys_changed() {
    if let Some(qt) = WINDOW.lock().ok().and_then(|w| w.clone()) {
        let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
    }
}

/// The PIN worked: held for its quiet time, watched; what the key said, kept.
fn remember(ident: &str, pin: Password, reader: Option<String>, info: &CardInfo) {
    if keeps_pin(readers())
        && let Ok(mut memory) = PIN.lock()
    {
        memory.keep(ident, pin, &reader.unwrap_or_else(|| info.reader.clone()), Instant::now());
    }
    keys_changed();
    let mut known = securitykey::known_cards().into_iter().find(|c| c.ident.eq_ignore_ascii_case(ident));
    if let Some(known) = known.as_mut() {
        let before = known.clone();
        known.update(info);
        if *known != before {
            let updated = known.clone();
            let _ = securitykey::change_known(|cards| {
                if let Some(card) = cards.iter_mut().find(|c| c.ident == updated.ident) {
                    *card = updated;
                }
            });
        }
    }
    watch_pin();
}

/// Whether a PIN that worked is held for its quiet time: on a computer; on a
/// phone never, typed for each use.
fn keeps_pin(readers: &dyn Readers) -> bool {
    !readers.taps()
}

/// While a PIN is held: forgotten when its quiet time ends, or when its key
/// is pulled out (its reader gone).
fn watch_pin() {
    if WATCHING.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::spawn_named("pin-watch", || {
        loop {
            std::thread::sleep(LOOK_EVERY);
            // While Sioul's own GnuPG works with a key, no look: the next turn.
            if !sioul_sync::securitykey::may_look() {
                continue;
            }
            let present = readers().present();
            let Ok(mut memory) = PIN.lock() else { break };
            memory.expire(Instant::now());
            if let Ok(present) = present {
                memory.went_away(&present);
            }
            if memory.holder().is_none() {
                break;
            }
        }
        WATCHING.store(false, Ordering::Relaxed);
        keys_changed();
    });
}

/// "Forget the PIN now".
pub(crate) fn forget_pin() -> String {
    if let Ok(mut memory) = PIN.lock() {
        memory.forget();
    }
    tr().text("seckey-pin-forgotten", None)
}

/// Sioul closes: the PIN and the session keys go with it.
pub(crate) fn closing() {
    if let Ok(mut memory) = PIN.lock() {
        memory.forget();
    }
    pgp::SessionKeys::global().forget();
}

/// A PIN the key took before something else failed (a touch missed, the key
/// pulled out): held, so that "Try again" does not ask it again.
fn keep_taken(ident: &str, pin: &Password, access: &CardAccess, info: &CardInfo) {
    if access.pin_accepted() {
        remember(ident, pin.clone(), access.reader(), info);
    }
}

/// What a failure does to the band, and to a PIN held that the key refused.
/// A key not plugged in is waited for instead ([`wait_for`]).
/// A key with one PIN try left takes the PIN only once the band said so and
/// it was typed again; a PIN held, which the key took before, goes.
fn confirm_last_try(access: &CardAccess, context: &str, typed: bool) {
    let told = LAST_TRY.lock().is_ok_and(|mut told| told.remove(context));
    if told || !typed {
        access.allow_last_try();
    }
}

fn failed(qt: &QtThread, context: &str, error: CardError, purpose: Purpose, typed: bool) {
    if error == CardError::LastTry
        && let Ok(mut told) = LAST_TRY.lock()
    {
        told.insert(context.to_string());
    }
    if matches!(error, CardError::WrongPin { .. } | CardError::Blocked) && !typed {
        // The PIN held is refused: never given again.
        if let Ok(mut memory) = PIN.lock() {
            memory.forget();
        }
    }
    let line = sentence(&error, purpose);
    match error.remedy() {
        Remedy::Pin => tell_band(qt, context, Band { state: "pin", line, warm: true, ..Band::default() }),
        Remedy::Again => problem_line(qt, context, line, "retry"),
        Remedy::Release => problem_line(qt, context, line, "release"),
        Remedy::NfcSettings => problem_line(qt, context, line, "nfc-settings"),
        Remedy::None => problem_line(qt, context, line, ""),
    }
}

/// Remembers the window, to tell it when the PIN is held or forgotten.
fn know_window(qt: &QtThread) {
    if let Ok(mut window) = WINDOW.lock() {
        *window = Some(qt.clone());
    }
}

/// Signs a draft with your security key at Send, then schedules it with its
/// ten seconds of "Undo"; `typed` is the PIN typed in the band, else "".
pub(crate) fn sign_and_send(qt: &QtThread, shared: &Arc<Shared>, id: &str, typed: String) {
    know_window(qt);
    if typed_by_the_key(&typed) {
        take_pin(typed);
        return not_a_pin(qt, id);
    }
    let typed = take_pin(typed);
    let (qt, shared, id) = (qt.clone(), Arc::clone(shared), id.to_string());
    crate::spawn_named("securitykey", move || sign_now(&qt, &shared, &id, typed));
}

fn sign_now(qt: &QtThread, shared: &Arc<Shared>, id: &str, typed: Option<Password>) {
    working(qt, id, "seckey-reading");
    let Some(draft) = Draft::by_id(id) else { return problem_line(qt, id, tr().text("mail-draft-gone", None), "") };
    let config = load_config();
    let Some(account) = config.account(&draft.account).filter(|a| a.syncs()).cloned() else {
        return problem_line(qt, id, say("account-unknown", &[("id", draft.account.clone())]), "");
    };
    let keys = Keys::load();
    // Signed with your security key, or its quote opened with it (the copy of
    // the message answered is encrypted, and no session key opens it now): one band, one
    // PIN, both done with the same access.
    let address = account.address.as_deref().unwrap_or_default();
    let by_key = draft.sign && !crate::crypto::goes_with_smime(&draft, address, &keys);
    let signs = match by_key.then(|| keys.own_for(address)).flatten() {
        Some(pgp::Own { place: Place::Card { ident }, .. }) => Some(ident),
        _ => None,
    };
    let opens = quote_card(&draft, &keys);
    let ident = match (signs.as_deref(), opens.as_deref()) {
        // Two keys (the message answered was encrypted to another one): that
        // one opens it first, its session key then kept in memory; then the
        // one that signs, each with its own PIN, never the other's.
        (Some(sign), Some(open)) if !same_key(&keys, sign, open) => return open_quote_now(qt, shared, &draft, open, typed),
        (Some(ident), _) | (None, Some(ident)) => ident.to_string(),
        // Not (or no longer) signed with a security key: sent as any message is.
        (None, None) => {
            match crate::mail::send(qt, shared, id) {
                Some(problem) => problem_line(qt, id, problem, ""),
                None => tell_band(qt, id, Band { state: "done", ..Band::default() }),
            }
            return;
        }
    };
    let purpose = if signs.is_some() { Purpose::Sign } else { Purpose::Open };
    let (info, pin) = match pin_for(&ident, typed.as_ref(), purpose) {
        Ok(found) => found,
        Err(CardError::Absent) => return wait_for(qt, shared, id, &ident, purpose, typed, sign_now),
        Err(error) => return failed(qt, id, error, purpose, typed.is_some()),
    };
    let Some(pin) = pin else { return ask_pin(qt, id, &info, purpose) };
    working(qt, id, if signs.is_some() { "seckey-signing" } else { "seckey-opening" });
    // Said at the moment the key is asked, when it may wait for a touch: hold it a second or two.
    // Opening the quote and signing: said for whichever slot asks a touch.
    let opening = opens.is_some().then_some(info.decrypt.as_ref()).flatten().filter(|s| s.touch.asked());
    let slot = opening.or(if signs.is_some() { info.sign.as_ref() } else { info.decrypt.as_ref() });
    let (touch_qt, context, line) = (qt.clone(), id.to_string(), touch_line(slot));
    let touch = move || tell_band(&touch_qt, &context, Band { state: "touch", line: line.clone(), ..Band::default() });
    let access = CardAccess::new(readers(), &pin, &touch);
    confirm_last_try(&access, id, typed.is_some());
    match sioul_sync::send::build_draft(&account, &draft, tr(), Some(&access)) {
        Ok(outgoing) => {
            remember(&ident, pin.clone(), access.reader(), &info);
            crate::mail::send_signed(qt, shared, id, account, outgoing);
            tell_band(qt, id, Band { state: "done", ..Band::default() });
            lift(qt, shared);
        }
        Err(BuildError::Card(CardError::Absent)) => wait_for(qt, shared, id, &ident, purpose, typed, sign_now),
        Err(BuildError::Card(error)) => {
            keep_taken(&ident, &pin, &access, &info);
            failed(qt, id, error, purpose, typed.is_some());
        }
        // A server's words, never read as a command to copy (the band shows backticked commands as such).
        Err(other) => problem_line(qt, id, other.into_sync(tr()).sentence(tr(), &account.id).replace('`', "'"), ""),
    }
}

/// Whether the security keys `a` and `b` open the same messages: the same
/// key, or a copy of it (the same decryption key on both).
fn same_key(keys: &Keys, a: &str, b: &str) -> bool {
    let decrypt = |ident: &str| keys.all_cards().find(|c| c.ident.eq_ignore_ascii_case(ident)).map(|c| c.decrypt.to_ascii_lowercase()).filter(|f| !f.is_empty());
    a.eq_ignore_ascii_case(b) || decrypt(a).is_some_and(|f| decrypt(b) == Some(f))
}

/// Opens the encrypted message a draft answers with the security key `ident`,
/// another than the one that signs: its session key is kept in memory, and
/// the draft goes on to its signature, whose key asks its own PIN.
fn open_quote_now(qt: &QtThread, shared: &Arc<Shared>, draft: &Draft, ident: &str, typed: Option<Password>) {
    let id = draft.id.as_str();
    let (info, pin) = match pin_for(ident, typed.as_ref(), Purpose::Open) {
        Ok(found) => found,
        Err(CardError::Absent) => return wait_for(qt, shared, id, ident, Purpose::Open, typed, sign_now),
        Err(error) => return failed(qt, id, error, Purpose::Open, typed.is_some()),
    };
    let Some(pin) = pin else { return ask_pin(qt, id, &info, Purpose::Open) };
    working(qt, id, "seckey-opening");
    let (touch_qt, context, line) = (qt.clone(), id.to_string(), touch_line(info.decrypt.as_ref()));
    let touch = move || tell_band(&touch_qt, &context, Band { state: "touch", line: line.clone(), ..Band::default() });
    let access = CardAccess::new(readers(), &pin, &touch);
    confirm_last_try(&access, id, typed.is_some());
    let passphrase = |fingerprint: &pgp::Fingerprint| sioul_sync::secret::pgp_passphrase(&fingerprint.to_hex());
    let unlock = pgp::Unlock::new(&passphrase, pgp::SessionKeys::global()).with_card(&access);
    let raw = crate::crypto::copy_of(draft);
    match raw.and_then(|raw| pgp::open(&raw, &Keys::load(), &unlock)) {
        Some((Some(_), _)) => {
            remember(ident, pin.clone(), access.reader(), &info);
            // Its session key kept, it opens without this key now; else said, never asked again in a loop.
            if quote_card(draft, &Keys::load()).is_some() {
                return problem_line(qt, id, tr().text("pgp-quote-locked", None), "retry");
            }
            // The PIN typed was this key's: the one that signs asks its own.
            sign_now(qt, shared, id, None);
        }
        _ => match access.failure() {
            Some(CardError::Absent) => wait_for(qt, shared, id, ident, Purpose::Open, typed, sign_now),
            Some(error) => {
                keep_taken(ident, &pin, &access, &info);
                failed(qt, id, error, Purpose::Open, typed.is_some());
            }
            None if draft.kind == DraftKind::Forward => problem_line(qt, id, tr().text("pgp-forward-locked", None), ""),
            None => problem_line(qt, id, tr().text("pgp-quote-locked", None), ""),
        },
    }
}

/// A phone: once the key has done its work, the status line says it may be taken away, or unplugged.
fn lift(qt: &QtThread, shared: &Arc<Shared>) {
    let way = way();
    if way.taps {
        tell(qt, shared, tr().text(if way.cable { "seckey-done-unplug" } else { "seckey-done-lift" }, None));
    }
}

/// What the band says when the key's slot may wait for a touch, its setting
/// read from the key this session (`Touch::words`): "If your key asks for a
/// touch…" when it could not be read. Held to a phone, the tap is the touch:
/// keep holding it.
fn touch_line(slot: Option<&securitykey::SlotInfo>) -> String {
    // Plugged into a phone, the computer's words: the key waits for a touch.
    if way().held() {
        return tr().text("seckey-holding", None);
    }
    slot.map_or(Touch::Unknown, |s| s.touch).words(tr()).unwrap_or_else(|| tr().text("seckey-touch-maybe", None))
}

/// Opens a message encrypted to your security key ("Open with your security
/// key"); its session key then stays in memory until Sioul closes, so that it
/// opens again, with its attachments and its answer, without the key.
pub(crate) fn open_message(qt: &QtThread, shared: &Arc<Shared>, key: &str, typed: String) {
    know_window(qt);
    if typed_by_the_key(&typed) {
        take_pin(typed);
        return not_a_pin(qt, key);
    }
    let typed = take_pin(typed);
    let (qt, shared, key) = (qt.clone(), Arc::clone(shared), key.to_string());
    crate::spawn_named("securitykey", move || open_now(&qt, &shared, &key, typed));
}

fn open_now(qt: &QtThread, shared: &Arc<Shared>, key: &str, typed: Option<Password>) {
    working(qt, key, "seckey-reading");
    let Some(raw) = crate::mail::locate(key).and_then(|(_, file)| crate::files::read(file).ok()) else {
        return problem_line(qt, key, tr().text("mail-message-gone", None), "");
    };
    // Which key it waits for; opened already from its session key, it is done.
    let ident = match crate::crypto::open(&raw) {
        Some((Some(_), _)) | None => return tell_band(qt, key, Band { state: "done", ..Band::default() }),
        Some((None, view)) => match view.security_key {
            Some(ident) => ident,
            None => return problem_line(qt, key, tr().text("pgp-not-opened", None), ""),
        },
    };
    let (info, pin) = match pin_for(&ident, typed.as_ref(), Purpose::Open) {
        Ok(found) => found,
        Err(CardError::Absent) => return wait_for(qt, shared, key, &ident, Purpose::Open, typed, open_now),
        Err(error) => return failed(qt, key, error, Purpose::Open, typed.is_some()),
    };
    let Some(pin) = pin else { return ask_pin(qt, key, &info, Purpose::Open) };
    working(qt, key, "seckey-opening");
    let (touch_qt, context, line) = (qt.clone(), key.to_string(), touch_line(info.decrypt.as_ref()));
    let touch = move || tell_band(&touch_qt, &context, Band { state: "touch", line: line.clone(), ..Band::default() });
    let access = CardAccess::new(readers(), &pin, &touch);
    confirm_last_try(&access, key, typed.is_some());
    let passphrase = |fingerprint: &pgp::Fingerprint| sioul_sync::secret::pgp_passphrase(&fingerprint.to_hex());
    let unlock = pgp::Unlock::new(&passphrase, pgp::SessionKeys::global()).with_card(&access);
    match pgp::open(&raw, &Keys::load(), &unlock) {
        Some((Some(_), _)) => {
            remember(&ident, pin.clone(), access.reader(), &info);
            tell_band(qt, key, Band { state: "done", ..Band::default() });
            lift(qt, shared);
        }
        _ => match access.failure() {
            Some(CardError::Absent) => wait_for(qt, shared, key, &ident, Purpose::Open, typed, open_now),
            Some(error) => {
                keep_taken(&ident, &pin, &access, &info);
                failed(qt, key, error, Purpose::Open, typed.is_some());
            }
            None => problem_line(qt, key, tr().text("pgp-not-opened", None), ""),
        },
    }
}

/// What goes on once the key is plugged in: [`sign_now`] for a draft (its
/// signature, or the message it answers opened), [`open_now`] for a message.
type Resume = fn(&QtThread, &Arc<Shared>, &str, Option<Password>);

/// The key is not plugged in: the band says so, and Sioul looks, without
/// opening any key, until it comes, "Not now", or a few minutes pass.
fn wait_for(qt: &QtThread, shared: &Arc<Shared>, context: &str, ident: &str, purpose: Purpose, typed: Option<Password>, resume: Resume) {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.insert(context.to_string());
    }
    tell_band(qt, context, Band { state: "plug", line: waiting_line(purpose), action: waiting_action(&way()), ..Band::default() });
    let (qt, shared, context, ident) = (qt.clone(), Arc::clone(shared), context.to_string(), ident.to_string());
    crate::spawn_named("securitykey", move || {
        let since = Instant::now();
        let mut seen: Option<Vec<String>> = None;
        loop {
            // A phone wakes as soon as a key is held to it; a computer looks again.
            readers().wait_change(LOOK_EVERY);
            if !WAITING.lock().is_ok_and(|w| w.contains(&context)) {
                return;
            }
            if since.elapsed() > WAIT_AT_MOST {
                if let Ok(mut waiting) = WAITING.lock() {
                    waiting.remove(&context);
                }
                return problem_line(&qt, &context, waiting_line(purpose), "retry");
            }
            // A PIN typed waits a minute for its key at most: forgotten, asked again.
            if pin_waited_too_long(typed.is_some(), since.elapsed()) {
                if let Ok(mut waiting) = WAITING.lock() {
                    waiting.remove(&context);
                }
                drop(typed);
                return tell_band(&qt, &context, Band { state: "pin", line: tr().text("seckey-pin-dropped", None), ..Band::default() });
            }
            // Held to a phone: the work goes on at once, in this one tap (never read on its own first).
            if taps() {
                match readers().present() {
                    Ok(held) if held.is_empty() => continue,
                    Ok(_) => {
                        if let Ok(mut waiting) = WAITING.lock() {
                            waiting.remove(&context);
                        }
                        return resume(&qt, &shared, &context, typed);
                    }
                    Err(error) => {
                        if let Ok(mut waiting) = WAITING.lock() {
                            waiting.remove(&context);
                        }
                        return failed(&qt, &context, error, purpose, typed.is_some());
                    }
                }
            }
            // While Sioul's own GnuPG works with a key, no look: the next turn.
            if !sioul_sync::securitykey::may_look() {
                continue;
            }
            // A key is opened only when the readers change: another key plugged in is left alone.
            let present = readers().present().ok();
            if present == seen {
                continue;
            }
            seen = present;
            match key_in(readers(), &ident) {
                Ok(_) => {
                    if let Ok(mut waiting) = WAITING.lock() {
                        waiting.remove(&context);
                    }
                    return resume(&qt, &shared, &context, typed);
                }
                // Plugged in, but GnuPG holds it: said, with "Let GnuPG release it", rather than waited for in vain.
                Err(CardError::Busy) => {
                    if let Ok(mut waiting) = WAITING.lock() {
                        waiting.remove(&context);
                    }
                    return problem_line(&qt, &context, CardError::Busy.sentence(tr(), purpose), "release");
                }
                Err(_) => {}
            }
        }
    });
}

/// "Not now": the band stops waiting for the key.
pub(crate) fn not_now(context: &str) {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.remove(context);
    }
    if let Ok(mut told) = LAST_TRY.lock() {
        told.remove(context);
    }
    if taps() {
        readers().want(false);
    }
}

/// "Open NFC settings": Android's own switch, on a phone.
pub(crate) fn open_nfc_settings() {
    #[cfg(target_os = "android")]
    crate::nfc::open_settings();
}

/// "Let GnuPG release it", pressed: GnuPG's smart card daemon stopped.
/// Returns JSON {line, done}: done, the band tries again at once.
pub(crate) fn release() -> String {
    let released = if offline() { Released::Done } else { sioul_sync::securitykey::release_gnupg() };
    json(&serde_json::json!({ "line": released.sentence(tr()), "done": released == Released::Done }))
}

/// The cardholder's name as written on the key ("Ferrand<<Noa",
/// ISO/IEC 7501-1), in the usual order ("Noa Ferrand").
fn holder_name(written: &str) -> String {
    match written.split_once("<<") {
        Some((surname, given)) => format!("{} {}", given.replace('<', " ").trim(), surname.replace('<', " ").trim()).trim().to_string(),
        None => written.replace('<', " ").trim().to_string(),
    }
}

/// "YubiKey 12 345 678, Noa Ferrand. It signs (Ed25519, made on 3 March 2026) and decrypts (Curve25519)."
fn describe(info: &CardInfo) -> String {
    let holder = holder_name(&info.holder);
    let holder = if holder.is_empty() { String::new() } else { format!(", {holder}") };
    let made = |slot: &securitykey::SlotInfo| match slot.created {
        0 => slot.algorithm.clone(),
        at => say("seckey-made-on", &[("algorithm", slot.algorithm.clone()), ("date", securitykey::full_date(tr(), i64::from(at)))]),
    };
    let (sign, decrypt) = (info.sign.as_ref().map(made), info.decrypt.as_ref().map(made));
    let id = match (&sign, &decrypt) {
        (Some(_), Some(_)) => "seckey-found-both",
        (Some(_), None) => "seckey-found-sign",
        _ => "seckey-found-decrypt",
    };
    say(id, &[("label", info.label(tr())), ("holder", holder), ("sign", sign.unwrap_or_default()), ("decrypt", decrypt.unwrap_or_default())])
}

/// "Use a security key": reads the key plugged in, without its PIN.
pub(crate) fn read_for_setup(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("securitykey", move || {
        working(&qt, SETUP_BAND, "seckey-reading");
        // A phone: the key is read when held to it; the band says where, and waits.
        if taps() && !held_for_setup(&qt) {
            return;
        }
        match securitykey::cards(readers()) {
            Ok(found) => {
                let known = securitykey::known_cards();
                // A key not set up yet comes first, when several are plugged in.
                let Some(info) = found.iter().find(|c| !known.iter().any(|k| k.ident == c.ident)).or(found.first()).cloned() else { return };
                // Known from another device of yours, its certificate with it: read here
                // now, kept at once (on a phone, this is how it comes to sign there).
                if let Some((cert, check, source)) = shared_certificate(&info) {
                    return adopt(&qt, &info, &cert, &check, &source);
                }
                let line = describe(&info);
                let fingerprint = fingerprint_of(&info);
                let commands = vec![sioul_sync::securitykey::export_command(&fingerprint)];
                if let Ok(mut setup) = SETUP.lock() {
                    *setup = Some(info);
                }
                tell_band(&qt, SETUP_BAND, Band { state: "found", line, fingerprint, commands, ..Band::default() });
            }
            Err(error) => tell_band(&qt, SETUP_BAND, setup_problem(&error, tr())),
        }
    });
}

/// A phone, at the setup: waits for a key held to it, the band saying so,
/// until one comes, "Not now", or a few minutes pass; whether one came.
fn held_for_setup(qt: &QtThread) -> bool {
    if let Ok(mut waiting) = WAITING.lock() {
        waiting.insert(SETUP_BAND.to_string());
    }
    tell_band(qt, SETUP_BAND, Band { state: "plug", line: waiting_line(Purpose::Read), action: waiting_action(&way()), ..Band::default() });
    let since = Instant::now();
    loop {
        match readers().present() {
            Ok(held) if !held.is_empty() => break,
            Ok(_) => {}
            Err(error) => {
                failed(qt, SETUP_BAND, error, Purpose::Read, false);
                break;
            }
        }
        if !WAITING.lock().is_ok_and(|w| w.contains(SETUP_BAND)) {
            return false;
        }
        if since.elapsed() > WAIT_AT_MOST {
            problem_line(qt, SETUP_BAND, waiting_line(Purpose::Read), "retry");
            break;
        }
        readers().wait_change(LOOK_EVERY);
    }
    let came = WAITING.lock().is_ok_and(|mut w| w.remove(SETUP_BAND)) && readers().present().is_ok_and(|held| !held.is_empty());
    if came {
        working(qt, SETUP_BAND, "seckey-holding");
    }
    came
}

/// The certificate your other devices made known with the key `info` (read
/// on another computer of yours, shared), when it is the key's: what the
/// setup keeps at once, with where it came from, rather than looking it up.
fn shared_certificate(info: &CardInfo) -> Option<(securitykey::Certificate, securitykey::CertCheck, String)> {
    shared_in(&Keys::load(), info)
}

fn shared_in(keys: &Keys, info: &CardInfo) -> Option<(securitykey::Certificate, securitykey::CertCheck, String)> {
    let record = keys.shared.iter().find(|c| c.ident.eq_ignore_ascii_case(&info.ident))?;
    let cert = keys.cert(&record.cert)?;
    let check = securitykey::check(cert, info).ok()?;
    Some((cert.clone(), check, record.source.clone()))
}

/// The fingerprint `gpg --export` takes for the key: its signing key's, else its decryption key's.
fn fingerprint_of(info: &CardInfo) -> String {
    info.sign.as_ref().or(info.decrypt.as_ref()).map(|s| s.fingerprint.clone()).unwrap_or_default()
}

/// The key to look up a certificate for: the one the setup read, else a key
/// known already ("Look for a newer version"), from what Sioul kept of it.
fn card_for_lookup(ident: &str) -> Result<CardInfo, CardError> {
    let read = SETUP.lock().ok().and_then(|s| s.clone()).filter(|c| ident.is_empty() || c.ident.eq_ignore_ascii_case(ident));
    let known = || securitykey::known_cards().into_iter().find(|c| c.ident.eq_ignore_ascii_case(ident)).map(|known| as_info(&known));
    match read.or_else(known) {
        Some(info) => Ok(info),
        // Neither read nor known: the key itself, which GnuPG may hold (offered to release).
        None => key_in(readers(), ident),
    }
}

/// The key `ident` as it says itself ("": the first one), read without its PIN.
fn key_in(readers: &dyn Readers, ident: &str) -> Result<CardInfo, CardError> {
    securitykey::cards(readers)?.into_iter().find(|c| ident.is_empty() || c.ident.eq_ignore_ascii_case(ident)).ok_or(CardError::Absent)
}

/// What the setup's band says when the key could not be read: a key another
/// program holds offers "Let GnuPG release it", never a dead end; one not
/// plugged in, "Try again".
fn setup_problem(error: &CardError, words: &Translator) -> Band {
    setup_problem_in(&way(), error, words)
}

fn setup_problem_in(way: &Way, error: &CardError, words: &Translator) -> Band {
    Band { state: "problem", line: sentence_in(way, error, Purpose::Read, words), warm: true, action: setup_action(error), ..Band::default() }
}

/// The setup's button for a key that could not be read: "Let GnuPG release
/// it", "Open NFC settings", else "Try again".
fn setup_action(error: &CardError) -> &'static str {
    match error.remedy() {
        Remedy::Release => "release",
        Remedy::NfcSettings => "nfc-settings",
        _ => "retry",
    }
}

/// What Sioul kept of a key, as the key would say it (fingerprints, no public parts).
fn as_info(known: &KnownCard) -> CardInfo {
    let slot = |fingerprint: &str, touch: Touch| (!fingerprint.is_empty()).then(|| securitykey::SlotInfo { fingerprint: fingerprint.to_string(), created: 0, algorithm: String::new(), touch, public: None });
    CardInfo {
        ident: known.ident.clone(),
        manufacturer: known.manufacturer,
        serial: known.serial,
        holder: known.holder.clone(),
        url: String::new(),
        sign: slot(&known.sign, known.touch_sign),
        decrypt: slot(&known.decrypt, known.touch_decrypt),
        pin_tries: known.pin_tries_full,
        reset_tries: 0,
        admin_tries: 0,
        pin_each_signature: known.pin_each_signature,
        signatures: 0,
        reader: String::new(),
    }
}

/// Your mail addresses.
fn your_addresses() -> Vec<String> {
    load_config().accounts.iter().filter(|a| a.syncs()).filter_map(|a| a.address.clone()).map(|a| a.to_ascii_lowercase()).collect()
}

/// "Look for it", "Look for a newer version": the key's certificate looked
/// up, only now that you asked, checked against the key, and kept.
pub(crate) fn look_for_certificate(qt: &QtThread, ident: &str) {
    let (qt, ident) = (qt.clone(), ident.to_string());
    crate::spawn_named("securitykey", move || {
        let info = match card_for_lookup(&ident) {
            Ok(info) => info,
            Err(error) => return tell_band(&qt, SETUP_BAND, setup_problem(&error, tr())),
        };
        working(&qt, SETUP_BAND, "seckey-looking");
        let looked = if offline() {
            // A demo profile stays off the network: its own key's certificate, as if found.
            match demo().map(|d| securitykey::certificate_in(&d.certificate, &info)) {
                Some(Ok((cert, check))) => Ok(Looked::Found { cert, check, source: "https://keys.openpgp.org/".into() }),
                _ => Ok(Looked::NotFound),
            }
        } else {
            sioul_sync::securitykey::find_certificate(&info, &your_addresses())
        };
        match looked {
            Ok(Looked::Found { cert, check, source }) => adopt(&qt, &info, &cert, &check, &source),
            Ok(Looked::Mismatch(why)) => problem_line(&qt, SETUP_BAND, why.sentence(tr()), ""),
            Ok(Looked::NotFound) => {
                let fingerprint = fingerprint_of(&info);
                let commands = vec![sioul_sync::securitykey::export_command(&fingerprint)];
                tell_band(&qt, SETUP_BAND, Band { state: "missing", line: tr().text("seckey-not-found", None), fingerprint, commands, ..Band::default() })
            }
            Err(error) => problem_line(&qt, SETUP_BAND, error.sentence(tr(), ""), "lookup"),
        }
    });
}

/// "Import a file…": the key's certificate from `gpg --export`, checked, kept.
pub(crate) fn import_certificate(qt: &QtThread, ident: &str, url: &str) {
    // Called off the window's thread (`Sioul::import_security_key_certificate`): the card asked,
    // the file read; the band says the reading meanwhile.
    tell_band(qt, SETUP_BAND, Band { state: "working", line: tr().text("import-reading", None), ..Band::default() });
    let info = match card_for_lookup(ident) {
        Ok(info) => info,
        Err(error) => return tell_band(qt, SETUP_BAND, setup_problem(&error, tr())),
    };
    // A phone's dialog names a document Android reads: copied for it first (`chosen`), that copy gone once read.
    let chosen = match crate::chosen::take(url) {
        Ok(chosen) => chosen,
        Err(e) => return problem_line(qt, SETUP_BAND, e, ""),
    };
    let read = crate::files::read(chosen.path()).map_err(|e| format!("{}: {e}", chosen.path().display()));
    drop(chosen);
    match read {
        Ok(bytes) => match securitykey::certificate_in(&bytes, &info) {
            Ok((cert, check)) => adopt(qt, &info, &cert, &check, "file"),
            Err(why) => problem_line(qt, SETUP_BAND, why.sentence(tr()), ""),
        },
        Err(e) => problem_line(qt, SETUP_BAND, e, ""),
    }
}

/// The certificate found is the key's: kept, the key made yours for the
/// addresses it names among yours, and said.
fn adopt(qt: &QtThread, info: &CardInfo, cert: &securitykey::Certificate, check: &securitykey::CertCheck, source: &str) {
    match keep(info, cert, check, source) {
        Ok(kept) => {
            // A part expired: renewed from here, where GnuPG can, or by hand, each subkey named.
            let (action, commands) = if kept.expired && renewable() { ("renew-offer", kept.commands) } else if kept.expired { ("", kept.commands) } else { ("", Vec::new()) };
            tell_band(qt, SETUP_BAND, Band { state: "done", line: kept.line, warm: kept.warm, action, ident: info.ident.clone(), commands, ..Band::default() });
            let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
        }
        Err(e) => problem_line(qt, SETUP_BAND, e, ""),
    }
}

/// What keeping a certificate says, and what it offers.
struct Kept {
    line: String,
    warm: bool,
    /// A part of it expired: said exactly, with a way to renew it.
    expired: bool,
    /// The commands that renew it by hand, each subkey named.
    commands: Vec<String>,
}


/// The certificate kept for the key, the key made yours for the addresses it
/// names among yours: what to say, and whether warmly.
fn keep(info: &CardInfo, cert: &securitykey::Certificate, check: &securitykey::CertCheck, source: &str) -> Result<Kept, String> {
    let yours = your_addresses();
    let named: Vec<String> = check.addresses.iter().filter(|a| yours.contains(a)).cloned().collect();
    // A certificate naming no address at all (keys.openpgp.org gives none
    // until you confirm one) still signs your mail; one naming others' does not.
    let addresses = if check.addresses.is_empty() { yours } else { named };
    securitykey::adopt(info, cert, source, addresses.clone(), now_unix())?;
    let names = cert.userids().map(|u| String::from_utf8_lossy(u.userid().value()).to_string()).collect::<Vec<_>>().join(", ");
    let mut line = if check.addresses.is_empty() {
        tr().text("seckey-kept-no-address", None)
    } else if addresses.is_empty() {
        say("seckey-kept-not-yours", &[("names", names)])
    } else {
        say("seckey-kept", &[("names", names), ("addresses", addresses.join(", "))])
    };
    let mut warm = addresses.is_empty();
    let (expiry, late, expired) = securitykey::expiry_words(tr(), cert, check.expires, now_unix());
    if !expiry.is_empty() {
        line = format!("{line} {expiry}");
        warm |= late;
    }
    if let Ok(mut setup) = SETUP.lock() {
        *setup = None;
    }
    Ok(Kept { line, warm, expired, commands: sioul_sync::securitykey::renew_commands(&check.cert, &securitykey::subkeys_of(cert)) })
}

/// What GnuPG did not do, in words, and what to do then.
fn gnupg_sentence(problem: &GnupgProblem, fingerprint: &str) -> String {
    match problem {
        GnupgProblem::Missing => tr().text("seckey-gnupg-missing", None),
        GnupgProblem::Sandboxed => tr().text("seckey-gnupg-sandboxed", None),
        GnupgProblem::NoSuchKey => say("seckey-gnupg-no-key", &[("fingerprint", fingerprint.to_string())]),
        GnupgProblem::TouchMissed => tr().text("seckey-gnupg-touch-missed", None),
        // Its own words, never read as a command to copy.
        GnupgProblem::Failed(detail) => say("seckey-gnupg-failed", &[("detail", detail.replace('`', "'"))]),
    }
}

/// GnuPG here, or why not; in a demo, none: the demo's key stands in.
fn gnupg() -> Result<Gnupg, GnupgProblem> {
    if offline() { Err(GnupgProblem::Missing) } else { Gnupg::find() }
}

/// "Import from GnuPG": the key's certificate as your GnuPG keeps it
/// (`gpg --export --armor`), checked against the key, kept. A demo profile
/// takes its own key's certificate, as if GnuPG had it.
pub(crate) fn import_from_gnupg(qt: &QtThread, ident: &str) {
    let (qt, ident) = (qt.clone(), ident.to_string());
    crate::spawn_named("securitykey", move || {
        let info = match card_for_lookup(&ident) {
            Ok(info) => info,
            Err(error) => return tell_band(&qt, SETUP_BAND, setup_problem(&error, tr())),
        };
        working(&qt, SETUP_BAND, "seckey-gnupg-reading");
        let fingerprint = fingerprint_of(&info);
        let exported = match demo().filter(|_| offline()) {
            Some(demo) => Ok(demo.certificate.clone()),
            None => gnupg().and_then(|g| g.export(&fingerprint)),
        };
        match exported {
            Ok(bytes) => match securitykey::certificate_in(&bytes, &info) {
                Ok((cert, check)) => adopt(&qt, &info, &cert, &check, "gnupg"),
                Err(why) => problem_line(&qt, SETUP_BAND, why.sentence(tr()), ""),
            },
            Err(problem) => {
                let commands = vec![sioul_sync::securitykey::export_command(&fingerprint)];
                tell_band(&qt, SETUP_BAND, Band { state: "problem", line: gnupg_sentence(&problem, &fingerprint), warm: true, fingerprint, commands, ..Band::default() });
            }
        }
    });
}

/// Whether GnuPG is here to renew a key: never on a phone, in a Flatpak, or
/// a demo. Whether it holds the key is asked only on "Renew for two years":
/// GnuPG is never run behind your back, nor the security key woken for it.
fn renewable() -> bool {
    gnupg().is_ok()
}

/// "Renew for two years": GnuPG renews the key, then its subkeys
/// (`gpg --quick-set-expire`, its own pinentry asking the security key's PIN,
/// and a touch); the certificate it then holds is checked and kept here.
pub(crate) fn renew(qt: &QtThread, ident: &str) {
    let (qt, ident) = (qt.clone(), ident.to_string());
    crate::spawn_named("securitykey", move || {
        let Some(known) = securitykey::known_cards().into_iter().find(|c| c.ident.eq_ignore_ascii_case(&ident)) else { return problem_line(&qt, SETUP_BAND, CardError::Absent.sentence(tr(), Purpose::Read), "") };
        let info = as_info(&known);
        let subkeys = Keys::load().cert(&known.cert).map(securitykey::subkeys_of).unwrap_or_default();
        let commands: Vec<String> = sioul_sync::securitykey::renew_commands(&known.cert, &subkeys);
        // The key GnuPG renews with is the one that certifies: on a security key, its signing key.
        let touch = known.touch_sign;
        tell_band(&qt, SETUP_BAND, Band { state: "working", line: tr().text("seckey-renewing", None), ident: ident.clone(), ..Band::default() });
        let watch = |step: GnupgStep| tell_band(&qt, SETUP_BAND, Band { state: "working", line: renew_line(step, touch, tr()), ident: ident.clone(), ..Band::default() });
        let renewed = gnupg().and_then(|g| {
            g.renew(&known.cert, "2y", &watch)?;
            g.export(&known.cert)
        });
        let failed = |line: String, action: &'static str| tell_band(&qt, SETUP_BAND, Band { state: "problem", line, warm: true, action, ident: ident.clone(), commands: commands.clone(), ..Band::default() });
        match renewed {
            Ok(bytes) => match securitykey::certificate_in(&bytes, &info) {
                // Read again, part by part: a part still expired is said, and nothing is kept as renewed.
                Ok((cert, _)) if !securitykey::expired_parts(tr(), &securitykey::parts(&cert), now_unix()).is_empty() => {
                    let still = securitykey::expired_parts(tr(), &securitykey::parts(&cert), now_unix()).join(" ");
                    failed(say("seckey-renew-incomplete", &[("parts", still)]), "renew");
                }
                Ok((cert, check)) => match keep(&info, &cert, &check, "gnupg") {
                    Ok(_) => {
                        let parts = securitykey::parts_until(tr(), &securitykey::parts(&cert));
                        tell_band(&qt, SETUP_BAND, Band { state: "done", line: say("seckey-renewed", &[("parts", parts)]), action: "publish", ident: ident.clone(), ..Band::default() });
                        let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
                    }
                    Err(e) => failed(e, ""),
                },
                Err(why) => failed(why.sentence(tr()), ""),
            },
            // GnuPG does not know the card yet: `gpg --card-status` teaches it.
            Err(GnupgProblem::NoSuchKey) => failed(tr().text("seckey-renew-unknown", None), ""),
            // The key waited for a touch in vain: said plainly, and tried again on a press.
            Err(GnupgProblem::TouchMissed) => failed(gnupg_sentence(&GnupgProblem::TouchMissed, &known.cert), "renew"),
            Err(problem) => failed(gnupg_sentence(&problem, &known.cert), ""),
        }
    });
}

/// What the setup says while GnuPG renews the key: its pinentry open, the PIN
/// typed there (then a touch, when the key may ask for one); the key's turn,
/// to touch it now and hold the finger a second or two, as long as GnuPG works
/// (`Touch::words`); else that GnuPG renews it.
fn renew_line(step: GnupgStep, touch: Touch, tr: &sioul_core::i18n::Translator) -> String {
    match (step, touch.words(tr)) {
        (GnupgStep::Pin, Some(_)) => format!("{} {}", tr.text("seckey-gnupg-pin", None), tr.text("seckey-gnupg-then-touch", None)),
        (GnupgStep::Pin, None) => tr.text("seckey-gnupg-pin", None),
        (GnupgStep::Card, Some(words)) => words,
        (GnupgStep::Card, None) => tr.text("seckey-renewing", None),
    }
}

/// "Send it to keys.openpgp.org", pressed after the sentence that says what
/// goes public: the certificate Sioul keeps for the key, its public part only,
/// sent; keys.openpgp.org then mails each address it names a link. A demo
/// profile sends nothing, and says what would come.
pub(crate) fn send_to_keys_openpgp(qt: &QtThread, ident: &str) {
    let (qt, ident) = (qt.clone(), ident.to_string());
    crate::spawn_named("securitykey", move || {
        let Some(known) = securitykey::known_cards().into_iter().find(|c| c.ident.eq_ignore_ascii_case(&ident)) else { return problem_line(&qt, SETUP_BAND, CardError::Absent.sentence(tr(), Purpose::Read), "") };
        let Some(armored) = pgp::export_public(&known.cert) else { return problem_line(&qt, SETUP_BAND, tr().text("seckey-not-found", None), "") };
        working(&qt, SETUP_BAND, "seckey-sending");
        let sent = if offline() {
            Ok(sioul_sync::securitykey::Published { fingerprint: known.cert.clone(), mailed: known.addresses.clone(), published: Vec::new() })
        } else {
            sioul_sync::securitykey::send_to_keys_openpgp(armored.as_bytes(), tr().language())
        };
        match sent {
            Ok(published) => {
                let line = if !published.mailed.is_empty() {
                    say("seckey-sent-mailed", &[("addresses", published.mailed.join(", "))])
                } else if !published.published.is_empty() {
                    say("seckey-sent-published", &[("addresses", published.published.join(", "))])
                } else {
                    tr().text("seckey-sent-no-address", None)
                };
                tell_band(&qt, SETUP_BAND, Band { state: "done", line, ..Band::default() });
            }
            Err(error) => problem_line(&qt, SETUP_BAND, error.sentence(tr(), ""), ""),
        }
    });
}

/// "Stop using this security key": it leaves Sioul's list, its certificate
/// is kept aside; the PIN held, if it was its, is forgotten.
pub(crate) fn stop_using(qt: &QtThread, shared: &Shared, ident: &str) {
    // A key this device did not read, on a device that cannot read one (a
    // phone): nothing there could take it back (review of 19 October 2026,
    // N5). Stopped on a computer that read it, it leaves every device.
    let read_here = Keys::load().cards.iter().any(|card| card.ident.eq_ignore_ascii_case(ident));
    if !may_stop(read_here, sioul_sync::securitykey::usable_here()) {
        tell(qt, shared, tr().text("seckey-stop-on-computer", None));
        return;
    }
    if PIN.lock().is_ok_and(|m| m.holder().is_some_and(|h| h.eq_ignore_ascii_case(ident))) {
        let _ = forget_pin();
    }
    let line = match securitykey::forget(ident) {
        // Read here: stopped here, its record and certificate gone from here; your other computers' own.
        Ok(true) => tr().text("seckey-stopped", None),
        // Known here only from another device: stopped here alone.
        Ok(false) => tr().text("seckey-stopped-shared", None),
        Err(e) => e,
    };
    tell(qt, shared, line);
    let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
}

/// Whether "Stop using this security key" is offered, and done: for a key
/// read here; for one another device read, only on a device that can read
/// a security key, where reading it again takes it back. Not on a phone: it
/// cannot read one yet, so a stop there could never be undone there, and
/// would only stop it encrypting your own copies (N5).
fn may_stop(read_here: bool, card_here: bool) -> bool {
    read_here || card_here
}

/// One known security key, as Accounts ▸ Encryption lists it.
#[derive(serde::Serialize)]
struct KnownView {
    ident: String,
    /// "YubiKey 12 345 678, Jane Doe".
    title: String,
    /// "Signs for jane@example.org."; or that it signs for none.
    signs_for: String,
    /// "Its certificate came from keys.openpgp.org on 7 October 2026."
    source: String,
    /// Its expiry, and whether it is said in warm colours (expired, or within a month).
    expiry: String,
    late: bool,
    /// "Touch asked to sign and to open."
    touch: String,
    /// Its PIN is held now.
    pin_held: bool,
    /// Expired or expiring, read here, and GnuPG here can renew it: "Renew for two years".
    renewable: bool,
    /// "Stop using this security key" offered (`may_stop`).
    stoppable: bool,
    /// The commands that do by hand what its buttons do, to copy ("By hand"):
    /// its certificate written into a file; expired or expiring, its renewal.
    by_hand: Vec<String>,
}

/// Your security keys, as JSON {cards: […]}, for Accounts ▸ Encryption.
pub(crate) fn known_view() -> String {
    let keys = Keys::load();
    let holder = PIN.lock().ok().and_then(|m| m.holder().map(str::to_string));
    let here = sioul_sync::securitykey::usable_here();
    let cards: Vec<KnownView> = keys
        .all_cards()
        .map(|card| {
            let name = holder_name(&card.holder);
            let title = if name.is_empty() { card.label(tr()) } else { format!("{}, {name}", card.label(tr())) };
            let read_here = keys.cards.iter().any(|known| known.ident.eq_ignore_ascii_case(&card.ident));
            let source = match card.source.as_str() {
                // Read on another computer of yours: on a computer, read it here to sign here (F18); a phone cannot yet.
                _ if !read_here && here => tr().text(read_here_words("seckey-source-shared-computer"), None),
                _ if !read_here => tr().text("seckey-source-shared", None),
                "file" => say("seckey-source-file", &[("date", securitykey::full_date(tr(), card.checked))]),
                "gnupg" => say("seckey-source-gnupg", &[("date", securitykey::full_date(tr(), card.checked))]),
                url => say("seckey-source", &[("source", host_of(url)), ("date", securitykey::full_date(tr(), card.checked))]),
            };
            let cert = keys.cert(&card.cert);
            let (expiry, late, _) = cert.map(|cert| securitykey::expiry_words(tr(), cert, securitykey::expiry_of(cert, &[&card.sign, &card.decrypt]), now_unix())).unwrap_or_default();
            let subkeys = cert.map(securitykey::subkeys_of).unwrap_or_default();
            let unknown = (card.touch_sign == Touch::Unknown && !card.sign.is_empty()) || (card.touch_decrypt == Touch::Unknown && !card.decrypt.is_empty());
            let touch = match (card.touch_sign.asked() && !card.sign.is_empty(), card.touch_decrypt.asked() && !card.decrypt.is_empty()) {
                _ if unknown => "seckey-touch-unknown",
                (true, true) => "seckey-touch-both",
                (true, false) => "seckey-touch-sign",
                (false, true) => "seckey-touch-open",
                (false, false) => "seckey-touch-none",
            };
            KnownView {
                ident: card.ident.clone(),
                title,
                signs_for: if card.addresses.is_empty() { tr().text("seckey-signs-for-none", None) } else { say("seckey-signs-for", &[("addresses", card.addresses.join(", "))]) },
                source,
                expiry,
                late,
                touch: tr().text(touch, None),
                pin_held: holder.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(&card.ident)),
                // GnuPG asked only for a key that needs it, and read here: renewing
                // looks for it among the keys read here.
                renewable: read_here && late && renewable(),
                stoppable: may_stop(read_here, here),
                by_hand: std::iter::once(sioul_sync::securitykey::export_command(&card.cert)).chain(if late { sioul_sync::securitykey::renew_commands(&card.cert, &subkeys) } else { Vec::new() }).collect(),
            }
        })
        .collect();
    json(&serde_json::json!({ "cards": cards }))
}

/// `keys.openpgp.org` from `https://keys.openpgp.org/vks/v1/…`.
fn host_of(url: &str) -> String {
    url.split_once("://").map_or(url, |(_, rest)| rest).split(['/', '?', '#']).next().unwrap_or(url).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review of 19 October 2026, N5: on a phone, a key another device read
    /// cannot be stopped (nothing there could take it back); a key read here,
    /// and any key on a computer (reading it again takes it back), can.
    #[test]
    fn a_shared_key_is_stopped_only_where_it_can_be_read_again() {
        assert!(!may_stop(false, false), "a phone, a key another device read");
        assert!(may_stop(false, true) && may_stop(true, true) && may_stop(true, false));
    }

    /// Review of 19 October 2026, F15: a forward of an encrypted message
    /// unencrypted, or of one that opens nowhere here, is refused at Send
    /// (it was only at the end of the ten seconds); every other forward goes.
    #[test]
    fn a_forward_that_cannot_go_is_refused_at_send() {
        use crate::crypto::Answered;
        assert_eq!(forward_refused(false, &Answered::Clear), None);
        for answered in [Answered::Opens(Vec::new()), Answered::AtSend, Answered::Elsewhere, Answered::NoKey] {
            assert_eq!(forward_refused(false, &answered), Some("pgp-forward-needs-encryption"));
        }
        assert_eq!(forward_refused(true, &Answered::Elsewhere), Some("seckey-forward-not-here"));
        assert_eq!(forward_refused(true, &Answered::NoKey), Some("compose-forward-sealed-no-key"));
        assert_eq!(forward_refused(true, &Answered::Opens(Vec::new())), None);
        assert_eq!(forward_refused(true, &Answered::AtSend), None);
    }

    /// On a phone (a key held to it, NFC): the PIN is asked first, from what
    /// Sioul knows of the key, never from a read of its own (one tap does
    /// everything), and never kept; on a computer, the key is read first and
    /// the PIN kept for its quiet time.
    #[test]
    fn a_phone_asks_the_pin_first_and_never_keeps_it() {
        let known = KnownCard { ident: "0006:12345678".into(), sign: "AB".repeat(20), decrypt: "CD".repeat(20), cert: "EF".repeat(20), pin_tries_full: 3, ..KnownCard::default() };
        // Any read would fail: the phone's path reads nothing.
        let phone = SoftReaders { taps: true, failure: Some(CardError::NoService), ..SoftReaders::with(Vec::new()) };
        let (info, pin) = pin_from(&phone, || Some(known.clone()), "0006:12345678", None, Purpose::Sign).unwrap();
        assert_eq!((info.ident.as_str(), info.pin_tries, pin.is_none()), ("0006:12345678", 3, true), "the band asks for the PIN");
        assert_eq!(info.sign.map(|s| s.fingerprint), Some("AB".repeat(20)));
        let typed = Password::from("123456");
        let (_, pin) = pin_from(&phone, || Some(known.clone()), "0006:12345678", Some(&typed), Purpose::Open).unwrap();
        assert!(pin.is_some(), "the PIN typed goes with the tap");
        assert_eq!(pin_from(&phone, || None, "0006:12345678", None, Purpose::Open).map(|(i, _)| i.ident), Err(CardError::Absent), "a key not known here");
        assert!(!keeps_pin(&phone));
        // A computer reads the key first (here, no service), and keeps the PIN.
        let computer = SoftReaders { failure: Some(CardError::NoService), ..SoftReaders::with(Vec::new()) };
        assert_eq!(pin_from(&computer, || Some(known.clone()), "0006:12345678", None, Purpose::Sign).map(|(i, _)| i.ident), Err(CardError::NoService));
        assert!(keeps_pin(&SoftReaders::with(Vec::new())));
    }

    /// What a phone says: hold the key or plug it in, keep holding it, a key
    /// moved away or unplugged, a touch NFC cannot give (plugged in, the
    /// computer's), a key locked, NFC missing or off while a key can still be
    /// plugged in (its settings offered), Android's refusal, another app
    /// holding the key; a computer's words unchanged. In both languages.
    #[test]
    fn a_phone_says_hold_or_plug_and_what_went_wrong() {
        let computer = Way::default();
        let held = Way { taps: true, ..Way::default() };
        let plugged = Way { taps: true, cable: true, ..Way::default() };
        for lang in ["en", "fr"] {
            let words = Translator::new(lang);
            assert_eq!(waiting_in(&held, Purpose::Sign, &words), words.text("seckey-hold", None));
            assert_eq!(waiting_in(&Way { note: Some(CardError::NoNfc), ..held.clone() }, Purpose::Sign, &words), words.text("seckey-plug-phone", None));
            let off = Way { note: Some(CardError::NfcOff), ..held.clone() };
            assert_eq!((waiting_in(&off, Purpose::Open, &words), waiting_action(&off)), (words.text("seckey-plug-nfc-off", None), "nfc-settings"));
            assert_eq!((waiting_in(&computer, Purpose::Sign, &words), waiting_action(&computer)), (CardError::Absent.sentence(&words, Purpose::Sign), ""));
            assert_eq!(waiting_action(&held), "");
            assert_eq!(sentence_in(&held, &CardError::Removed, Purpose::Sign, &words), words.text("seckey-moved-away-sign", None));
            assert_eq!(sentence_in(&held, &CardError::Removed, Purpose::Open, &words), words.text("seckey-moved-away", None));
            assert_eq!(sentence_in(&plugged, &CardError::Removed, Purpose::Sign, &words), words.text("seckey-unplugged-sign", None));
            assert_eq!(sentence_in(&plugged, &CardError::Removed, Purpose::Read, &words), words.text("seckey-unplugged", None));
            assert_eq!(sentence_in(&held, &CardError::TouchMissed, Purpose::Sign, &words), words.text("seckey-nfc-touch", None));
            assert_eq!(sentence_in(&plugged, &CardError::TouchMissed, Purpose::Sign, &words), CardError::TouchMissed.sentence(&words, Purpose::Sign));
            for way in [&held, &plugged] {
                assert_eq!(sentence_in(way, &CardError::WrongPin { left: 0 }, Purpose::Open, &words), words.text("seckey-blocked-phone", None));
            }
            assert_eq!(sentence_in(&held, &CardError::NotYours, Purpose::Open, &words), CardError::NotYours.sentence(&words, Purpose::Open));
            assert_eq!(sentence_in(&plugged, &CardError::UsbRefused, Purpose::Open, &words), words.text("seckey-usb-refused", None));
            assert_eq!(sentence_in(&plugged, &CardError::UsbBusy, Purpose::Open, &words), words.text("seckey-usb-busy", None));
            for error in [CardError::Removed, CardError::TouchMissed, CardError::Blocked] {
                assert_eq!(sentence_in(&computer, &error, Purpose::Sign, &words), error.sentence(&words, Purpose::Sign));
            }
            for id in ["seckey-hold", "seckey-holding", "seckey-done-lift", "seckey-done-unplug", "seckey-moved-away", "seckey-moved-away-sign", "seckey-unplugged", "seckey-unplugged-sign", "seckey-nfc-touch", "seckey-blocked-phone", "seckey-nfc-settings", "seckey-plug-phone", "seckey-plug-nfc-off", "seckey-usb-refused", "seckey-usb-busy", "seckey-pin-otp"] {
                let said = words.text(id, None);
                assert!(!said.is_empty() && !said.contains("seckey-"), "{lang} {id}");
            }
            let off = setup_problem_in(&held, &CardError::NfcOff, &words);
            assert_eq!((off.state, off.action, off.line), ("problem", "nfc-settings", words.text("seckey-nfc-off", None)));
            for error in [CardError::NoNfc, CardError::NotYours, CardError::UsbRefused, CardError::UsbBusy] {
                assert_eq!(setup_problem_in(&plugged, &error, &words).action, "retry", "{error:?}");
            }
        }
        assert_eq!(working_words(&held, "seckey-signing"), "seckey-holding");
        assert_eq!(working_words(&held, "seckey-opening"), "seckey-holding");
        assert_eq!(working_words(&held, "seckey-reading"), "seckey-reading");
        assert_eq!(working_words(&plugged, "seckey-signing"), "seckey-signing");
        assert_eq!(working_words(&computer, "seckey-signing"), "seckey-signing");
        assert_eq!(Way::of(&SoftReaders::with(Vec::new())), computer);
    }

    /// Yubico OTP left on: a touch while the PIN's field has the focus types
    /// a one-time password and Enter. Such a code is never given to the key
    /// as its PIN (it would cost a try); PINs, of digits or letters, are.
    #[test]
    fn a_code_the_key_typed_is_not_taken_for_its_pin() {
        // A YubiKey's OTP: 12 letters of its public id, 32 of the code, in modhex.
        assert!(typed_by_the_key("ccccccjlkgjhvbtnedkdfiricjgtilhkbhuelkljdlgf"));
        assert!(typed_by_the_key(&"c".repeat(32)) && typed_by_the_key(&"v".repeat(64)));
        // In capitals too (Caps Lock, Shift): review of 23 October 2026, F7.
        assert!(typed_by_the_key("CCCCCCJLKGJHVBTNEDKDFIRICJGTILHKBHUELKLJDLGF"));
        assert!(typed_by_the_key("Ccccccjlkgjhvbtnedkdfiricjgtilhkbhuelkljdlgf"));
        for pin in ["123456", "12345678", "correct horse", "cbdefghijk", "CBDEFGHIJK", &"c".repeat(31), &"c".repeat(65), "ccccccjlkgjhvbtnedkdfiricjgtilhkbhuelkljdlga", "CCCCCCJLKGJHVBTNEDKDFIRICJGTILHKBHUELKLJDLGA"] {
            assert!(!typed_by_the_key(pin), "{pin}");
        }
    }

    /// Review of 23 October 2026, F1: a band told that its key has one try
    /// left sends the PIN typed next there, once; a PIN typed elsewhere, or
    /// before the band said so, is not sent; a PIN held (taken before) is.
    /// F2: a PIN typed waits a minute for its key at most. F3: the plain copy
    /// of the PIN typed is wiped once taken.
    #[test]
    fn the_last_try_is_sent_only_once_said_and_a_waiting_pin_is_dropped() {
        let readers = SoftReaders::with(Vec::new());
        let pin = Password::from("123456");
        let first = CardAccess::new(&readers, &pin, &|| {});
        confirm_last_try(&first, "draft-f1", true);
        assert!(!first.last_try_allowed(), "typed, not told: not sent with one try left");
        LAST_TRY.lock().unwrap().insert("draft-f1".to_string());
        let other = CardAccess::new(&readers, &pin, &|| {});
        confirm_last_try(&other, "draft-other", true);
        assert!(!other.last_try_allowed(), "another band's word does not count");
        let again = CardAccess::new(&readers, &pin, &|| {});
        confirm_last_try(&again, "draft-f1", true);
        assert!(again.last_try_allowed(), "told, typed again: sent");
        let after = CardAccess::new(&readers, &pin, &|| {});
        confirm_last_try(&after, "draft-f1", true);
        assert!(!after.last_try_allowed(), "once only");
        let held = CardAccess::new(&readers, &pin, &|| {});
        confirm_last_try(&held, "draft-f1", false);
        assert!(held.last_try_allowed(), "a PIN held, which the key took before");
        assert!(!pin_waited_too_long(true, Duration::from_secs(59)));
        assert!(pin_waited_too_long(true, Duration::from_secs(61)));
        assert!(!pin_waited_too_long(false, Duration::from_secs(3600)), "no PIN typed: the band waits on");
        assert!(take_pin(String::new()).is_none());
        let taken = take_pin("123456".to_string()).unwrap();
        taken.map(|protected| assert_eq!(&protected[..], b"123456"));
        for lang in ["en", "fr"] {
            let words = Translator::new(lang);
            let phone = Way { taps: true, ..Way::default() };
            assert_eq!(sentence_in(&phone, &CardError::LastTry, Purpose::Sign, &words), words.text("seckey-last-try-phone", None));
            assert_eq!(sentence_in(&Way::default(), &CardError::LastTry, Purpose::Sign, &words), words.text("seckey-last-try", None));
            for id in ["seckey-last-try", "seckey-last-try-phone", "seckey-pin-dropped"] {
                assert!(!words.text(id, None).contains("seckey-"), "{lang} {id}");
            }
        }
    }

    /// "Read it here" says, on a phone, to hold the key against it; each of
    /// the phone's words exists in both languages.
    #[test]
    fn a_phone_says_to_hold_the_key_where_a_computer_says_to_plug_it() {
        for computer in ["seckey-sign-read-here", "seckey-source-shared-computer", "pgp-read-card-here"] {
            assert_eq!(read_here_in(false, computer), computer);
            let phone = read_here_in(true, computer);
            assert_eq!(phone, format!("{computer}-phone").replace("-computer-phone", "-phone"));
            for lang in ["en", "fr"] {
                let said = Translator::new(lang).text(phone, None);
                assert!(!said.is_empty() && !said.contains(phone), "{lang} {phone}");
            }
        }
        assert_eq!(read_here_in(true, "seckey-other"), "seckey-other");
    }

    /// A key your other device made known, its certificate shared, is kept at
    /// once when the phone reads it (how a phone comes to sign, F18); never a
    /// certificate that is not the key's.
    #[test]
    fn a_key_known_from_another_device_is_kept_when_held_to_the_phone() {
        let (card, bytes) = SoftCard::generate("0006:12345678", &["Jane <jane@example.org>"], "123456").unwrap();
        let (cert, check) = securitykey::certificate_in(&bytes, &card.info).unwrap();
        let record = KnownCard {
            ident: card.info.ident.clone(),
            sign: card.info.sign.as_ref().unwrap().fingerprint.clone(),
            decrypt: card.info.decrypt.as_ref().unwrap().fingerprint.clone(),
            cert: check.cert.clone(),
            source: "laptop".into(),
            ..KnownCard::default()
        };
        let keys = Keys { own: vec![cert.clone()], shared: vec![record], ..Keys::default() };
        let (kept, checked, source) = shared_in(&keys, &card.info).unwrap();
        assert_eq!((kept.fingerprint(), checked.cert, source.as_str()), (cert.fingerprint(), check.cert.clone(), "laptop"));
        assert!(checked.addresses.contains(&"jane@example.org".to_string()));
        // Another key under the same number: its keys are not the certificate's.
        let (other, _) = SoftCard::generate("0006:12345678", &["Jane <jane@example.org>"], "123456").unwrap();
        assert!(shared_in(&keys, &other.info).is_none());
        // Not known from another device: looked up as usual.
        assert!(shared_in(&Keys { own: vec![cert], ..Keys::default() }, &card.info).is_none());
    }

    #[test]
    fn the_holder_reads_in_the_usual_order() {
        assert_eq!(holder_name("Doe<<Jane<Marie"), "Jane Marie Doe");
        assert_eq!(holder_name("Jane Doe"), "Jane Doe");
        assert_eq!(holder_name(""), "");
        assert_eq!(host_of("https://keys.openpgp.org/vks/v1/by-fingerprint/ABC"), "keys.openpgp.org");
        assert_eq!(host_of("https://openpgpkey.example.org/.well-known/openpgpkey/example.org/hu/x?l=jane"), "openpgpkey.example.org");
    }

    /// What the setup says while GnuPG renews the key, step by step: the PIN
    /// in GnuPG's window, then the touch held a second or two, for as long as
    /// GnuPG works; "If your key asks for a touch…" when its setting did not
    /// read; nothing of a touch for a key that asks none.
    /// A key GnuPG holds for itself, met while adding or renewing it: the band
    /// says so and offers "Let GnuPG release it", with the line that lets
    /// both share it for good; never a dead end. With software keys only.
    #[test]
    fn a_key_gnupg_holds_offers_to_release_it() {
        let tr = sioul_core::i18n::Translator::new("en");
        let held = SoftReaders { cards: std::sync::Mutex::new(Vec::new()), busy: 1, failure: None, taps: false };
        assert_eq!(key_in(&held, "0006:12345678").map(|c| c.ident), Err(CardError::Busy));
        assert_eq!(key_in(&held, "").map(|c| c.ident), Err(CardError::Busy), "the last step of adding it, the key not read yet");
        let band = setup_problem(&CardError::Busy, &tr);
        assert_eq!((band.state, band.action, band.warm), ("problem", "release", true));
        assert!(band.line.starts_with("Another program holds your security key") && band.line.ends_with("`pcsc-shared`"), "{}", band.line);
        // Not plugged in: tried again, nothing to release.
        assert_eq!(key_in(&SoftReaders::with(Vec::new()), "").map(|c| c.ident), Err(CardError::Absent));
        assert_eq!(setup_problem(&CardError::Absent, &tr).action, "retry");
    }

    #[test]
    fn the_renewal_says_the_pin_then_the_touch() {
        let tr = sioul_core::i18n::Translator::new("en");
        let pin_then_touch = renew_line(GnupgStep::Pin, Touch::On, &tr);
        assert!(pin_then_touch.contains("PIN") && pin_then_touch.contains("hold your finger"), "{pin_then_touch}");
        let touch = renew_line(GnupgStep::Card, Touch::On, &tr);
        assert!(touch.starts_with("Touch your security key now") && touch.contains("15 seconds"), "{touch}");
        assert_eq!(renew_line(GnupgStep::Card, Touch::Fixed, &tr), touch);
        assert!(renew_line(GnupgStep::Card, Touch::Unknown, &tr).starts_with("If your key asks for a touch"));
        assert!(!renew_line(GnupgStep::Pin, Touch::Off, &tr).contains("touch"));
        assert_eq!(renew_line(GnupgStep::Card, Touch::Off, &tr), tr.text("seckey-renewing", None));
        // In French too.
        let fr = sioul_core::i18n::Translator::new("fr");
        assert!(renew_line(GnupgStep::Card, Touch::On, &fr).starts_with("Touchez votre clé de sécurité"));
    }
}
