// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The engine (docs/rules.md, "How rules run"): rules made to converge, not
//! to fire. For each rule that runs and each object among those it is
//! handed that matches its "when", its result must exist, and every device
//! comes to the same state:
//!
//! - **Once, on every device**: what a rule makes has an identifier worked
//!   out from the rule's id and the object's address (`task_uid`,
//!   `paper_id`), and its bytes are stamped from the message's arrival, never
//!   from a device's clock, so that two devices that both act write the same
//!   bytes; every act is written in the shared record (`acts`), which every
//!   device reads before acting: a rule never acts twice on one object.
//! - **Undone everywhere**: an act undone (`undo`), or said "not for this
//!   one", is a state of the record: at each pass, and when the record
//!   arrives from another device, each device takes back what it wrote of
//!   that pair (`take_back`), and no device writes it again.
//! - **Refusals wait**: a rule that matched but could not act for a reason
//!   that may pass (a write that failed, a list missing, the notices kept by
//!   another device) leaves a pending line, tried again at each pass for a
//!   week (`acts::PENDING_MS`), said once.
//! - **The guards, here and not in each action** (design, parts 3 and 5):
//!   never at an address's first fetch, never on what came before the rule
//!   (`Rule::since`) nor on mail more than a week old, never on what the
//!   person sent; only mail the Porch lets through from a sender something
//!   proves: never what it sets aside, holds (the screener, a public
//!   address), finds hostile, what your spam filter caught, nor what lies in
//!   a junk or a trash folder (`held`); never what sends, deletes, pays, or
//!   writes a setting, a rule or health (`declare::forbidden`), never a
//!   read-only list; never on what the same rule made, and a chain stops at
//!   `declare::CHAIN` steps.
//! - **Nothing kept from agents leaks through what a rule makes**: a task
//!   or a paper is in its message's project unless the rule names another,
//!   and consent follows what was made of a message (`consent`); a message
//!   holding a code gives no subject to a title, a name or a notice, and the
//!   numbers a mask hides are hidden there too (`masking`).
//! - **Said once, with Undo**: each act comes back as a `Done`, its line
//!   (`words::act_line`) and its record (`agentwrites::Said`) for the
//!   status line; `undo` puts it back while it is as the rule left it, and
//!   says "not for this one" either way.
//! - **What it would do** (`preview`), over the mail of the last 30 days,
//!   writes nothing and scans nothing; "also the last 30 days"
//!   (`for_already_here`) acts once on each, never where a rule doing the
//!   same acted already.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::agentwrites::{FileChange, Said};
use crate::card::Card;
use crate::config::Config;
use crate::i18n::Translator;
use crate::links::{self, Edge, LocalLinks};
use crate::notice::{self, Notice};
use crate::porch::{Lane, SenderList, Senders, Triaged};
use crate::projects::ProjectStore;
use crate::routetasks::{self, Workdays};
use crate::storage::Places;
use crate::topics::labels;
use crate::vdir::Collection;
use crate::wiring::acts::{self, Act, Acts};
use crate::wiring::dispatch::{self, Call, Doing, Mode, Pass, Signal, Subject, Undoing, Work};
use crate::wiring::declare;
use crate::wiring::message::{self, Seen};
use crate::wiring::store::{self, Model, ModelRef, Param, Rule, Rules};
use crate::wiring::words::Names;
use crate::words::Words;
use jiff::Zoned;
use jiff::tz::TimeZone;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The line a task a rule made carries: the rule's id, so that its card
/// says "made by the rule …" (an X- property, which a phone's account
/// manager keeps as any).
pub const RULE: &str = "X-SIOUL-RULE";

/// How what a rule made of a message is tied to it in `links.toml` ("Made
/// from" / "Made into"), as a route's task is (`routetasks::MADE`).
pub const MADE: &str = routetasks::MADE;

/// How Send ties a message sent to the task its draft was for (`links.toml`:
/// the message, `source` of the task: "made from" it), which "Send marks the
/// task done" follows.
pub const SENT_FOR: &str = "source";

/// How a site's notice is tied to its site (`tie-to-site`).
pub const SITE_TIE: &str = "site-notice";

/// Whether something does `kind`/`action` on this device now: a preset the
/// engine runs that is on, or a rule of yours that runs (the Porch folds a
/// site's notices only while one does).
pub fn acting(config: &Config, kind: &str, action: &str) -> bool {
    let doing = |r: &Rule| r.then.kind == kind && r.then.action == action;
    presets_on(config).iter().any(doing) || Rules::load_for(&store::path(), config).is_ok_and(|rules| rules.running().any(doing))
}

/// The mail folders of one account, for an action that looks for one message (a
/// code, a message sent): the account of the message at hand alone, never every account's.
fn roots_of_account(roots: &[crate::mailindex::Root], account: Option<&str>) -> Vec<crate::mailindex::Root> {
    roots.iter().filter(|r| account.is_none_or(|a| r.account == a)).cloned().collect()
}

/// How a sign-in notice is tied to the code before it (`join-code`).
pub const CODE_TIE: &str = "joins";

/// How a delivery report is tied to the message you sent (`tie-to-sent`).
pub const BOUNCE_TIE: &str = "answers";

/// The models of task that are Sioul's own, which a preset names: each its id, its words
/// (`<words>`, `<words>-prefix`), for the next business day.
const BUILTIN: &[(&str, &str)] = &[(declare::PAYMENT_REFUSED_MODEL, "rules-model-payment-refused"), (declare::CONFIRM_MODEL, "rules-model-confirm")];

/// The model of task a preset names that is Sioul's own (`BUILTIN`),
/// named in your language; none for any other id.
pub fn builtin_model(id: &str, tr: &Translator) -> Option<Model> {
    let (id, words) = BUILTIN.iter().find(|(own, _)| *own == id)?;
    Some(Model { id: (*id).to_string(), name: tr.text(words, None), prefix: tr.text(&format!("{words}-prefix"), None), business_days: Some(1), ..Model::default() })
}

/// The Message-IDs a delivery report quotes, bare: each `Message-ID:` line
/// of the headers it returns first (the message that failed), then its
/// In-Reply-To and References.
pub fn reported_ids(raw: &[u8], card: &Card) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |id: &str| {
        let id = crate::mailindex::bare_id(id);
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    };
    // The returned headers' Message-ID first (the message that failed), past the report's own head.
    let text = String::from_utf8_lossy(raw);
    let body = text.split_once("\r\n\r\n").or_else(|| text.split_once("\n\n")).map_or("", |(_, body)| body);
    for line in body.lines() {
        let line = line.trim_start();
        // Bytes 10 and 11 may be one letter ("0123456789é"): no cut there, and no panic.
        if line.get(..11).is_some_and(|head| head.eq_ignore_ascii_case("message-id:")) {
            add(line[11..].trim());
        }
    }
    if let Some(message) = mail_parser::MessageParser::default().parse(raw) {
        for id in message.in_reply_to().as_text_list().unwrap_or_default().iter().chain(message.references().as_text_list().unwrap_or_default().iter()) {
            add(id);
        }
    }
    let own = card.message_id.as_deref().map(crate::mailindex::bare_id).unwrap_or_default();
    out.retain(|id| *id != own);
    out
}

/// How long "also for the messages already here" and the preview look back.
pub const LOOK_BACK_DAYS: u32 = 30;

/// Mail older than this, when it is fetched (a device offline for weeks, a
/// folder fetched late), is left alone by the rules: they act on what
/// comes, unless asked for the past (seconds).
pub const NEWEST: i64 = 7 * 86_400;

/// The largest file a rule keeps as a paper (bytes).
pub const LARGEST_FILE: usize = 25 << 20;

/// The presets whose notice takes the Dates row of What reaches you, as
/// before they moved into the rules (a paper's renewal, a contract's
/// notice, an invoice due); every other rule's takes What your rules tell you.
pub const TOLD_AS_DATES: &[&str] = &["preset:paper-renewal-told", "preset:contract-notice-told", "preset:invoice-due-told"];

/// Files a rule keeps only when its "name" names them, whatever their
/// type: pages and pictures that run code, documents with macros.
const NAMED_ONLY: &[&str] = &["html", "htm", "xhtml", "mht", "mhtml", "svg", "svgz", "docm", "dotm", "xlsm", "xltm", "xlsb", "pptm", "potm", "ppsm"];

/// What the antivirus said of a file a rule would keep (sioul-sync's
/// `antivirus::for_rules` answers it on a computer and on a phone alike).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scanned {
    /// Read, and nothing found.
    Clean,
    /// Refused: never kept, and the rule never keeps that message's files;
    /// a paper of these bytes kept elsewhere unchecked is taken out.
    Infected(String),
    /// No antivirus can be asked where Sioul runs (a phone): kept with the
    /// mark `unchecked`, which a device with an antivirus reads later.
    NoAntivirus,
    /// None answered on a computer (none installed, none running, the file
    /// too large for it): kept with the mark `unchecked`, as on a phone.
    Unanswered(String),
}

/// Where the engine writes on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// This device's name in the sharing (sioul-sync's `share::Here::id`).
    pub device: String,
    /// The record of acts' folder (every device's logs).
    pub acts: PathBuf,
    /// `links.toml`.
    pub ties: PathBuf,
    /// The topics' state folder (`topics::labels`).
    pub topics: PathBuf,
}

impl Place {
    /// This device's places.
    pub fn here(device: &str) -> Place {
        Place { device: device.to_string(), acts: acts::folder(), ties: LocalLinks::default_path(), topics: labels::state() }
    }

    /// This device's own log of acts.
    pub fn log(&self) -> PathBuf {
        acts::own_log(&self.acts, &self.device)
    }
}

/// The UID of the task a rule makes of an object: the same on every device.
pub fn task_uid(rule: &str, object: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("rule\n{rule}\n{object}"))
}

/// The id of the paper a rule keeps from an object's file of this digest.
pub fn paper_id(rule: &str, object: &str, digest: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("rule-paper\n{rule}\n{object}\n{digest}"))
}

/// A text's or a file's digest, as an act records it.
pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// What a rule does, as a short digest of its "then": two rules doing the
/// same act once on an object between them ("also the last 30 days" after
/// a rule was removed and made again).
pub fn same(rule: &Rule) -> String {
    digest(serde_json::to_string(&rule.then).unwrap_or_default().as_bytes())[..16].to_string()
}

/// A file's name from a message, made safe to keep and unique by its
/// content: its last part only; no control character, none Windows refuses,
/// no leading dot, no device's name; its stem 60 characters at most, its
/// extension in lower case; the first eight characters of its digest after
/// the stem (`bill-9e1c03ab.pdf`), so that two files of one name are two
/// files and two devices name the same bytes alike.
pub fn kept_name(name: &str, sum: &str) -> String {
    let clean = crate::papers::portable_name_of(name);
    let clean = clean.trim_start_matches(['.', '_', ' ']);
    let (stem, extension) = match clean.rsplit_once('.') {
        Some((stem, extension)) if (1..=8).contains(&extension.len()) && extension.chars().all(|c| c.is_ascii_alphanumeric()) => (stem, extension.to_ascii_lowercase()),
        _ => (clean, String::new()),
    };
    let stem: String = stem.chars().filter(|c| !c.is_control()).take(60).collect();
    let stem = stem.trim().trim_end_matches(['.', ' ']);
    let stem = if stem.is_empty() { "attachment" } else { stem };
    let short = &sum[..sum.len().min(8)];
    if extension.is_empty() { format!("{stem}-{short}") } else { format!("{stem}-{short}.{extension}") }
}

/// Whether a file's bytes are what its declared kind says (`rules::KINDS`):
/// a PDF begins as one, a picture as a picture (never SVG, which runs
/// code), an invitation holds a calendar, an archive or an office document
/// is a ZIP or an older office file; the other kinds by their name alone.
pub fn content_agrees(kind: &str, bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(16)];
    let starts = |magic: &[u8]| head.starts_with(magic);
    match kind {
        "pdf" => starts(b"%PDF-"),
        "image" => starts(b"\x89PNG") || starts(b"\xff\xd8\xff") || starts(b"GIF8") || starts(b"II*\0") || starts(b"MM\0*") || (starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")) || bytes.get(4..12).is_some_and(|b| b.starts_with(b"ftyp")),
        "calendar" => String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).contains("BEGIN:VCALENDAR"),
        "archive" => starts(b"PK\x03\x04") || starts(b"7z\xbc\xaf") || starts(b"\x1f\x8b") || starts(b"Rar!"),
        "document" => starts(b"PK\x03\x04") || starts(b"\xd0\xcf\x11\xe0") || starts(b"{\\rtf") || std::str::from_utf8(&bytes[..bytes.len().min(4096)]).is_ok(),
        _ => true,
    }
}

/// Whether the Porch keeps a message from every rule: set aside (forged,
/// blocked, a borrowed name, your provider's spam no route protects),
/// hostile, held (a stranger in the screener, a stranger to a public
/// address), what your own spam filter caught, what nothing proves comes
/// from its sender, and what lies in a junk or a trash folder.
pub fn held(judged: &Triaged) -> bool {
    let unproven = judged.trust == crate::trust::Trust::Forged || judged.reasons.contains(&crate::porch::Reason::NotAuthenticated);
    matches!(judged.lane, Lane::SetAside | Lane::Forged | Lane::Hostile | Lane::Review | Lane::Screener | Lane::Public(_)) || unproven || in_junk_or_trash(&judged.card)
}

/// Whether the Porch holds a message only because its sender is a stranger
/// in the screener, something proving who sent it, in no junk or trash
/// folder: the one held mail a rule may act on, and only to say a delivery
/// report on the message you sent (`tie-to-sent`), which needs that message
/// here and writes nothing but a tie. Also one set aside for the brand its
/// name borrows and nothing else, from the daemon of one of `yours` (your
/// own domains, your accounts' servers: `report_domains`): Exchange signs its
/// reports "Microsoft Outlook" from your own server's postmaster, which the
/// Porch sets aside as a borrowed name, rightly, and which stays set aside;
/// only the tie is said. Any other domain's daemon under a borrowed name is
/// the classic non-delivery lure, never said (review of 10 December, F6).
fn report_in_screener(judged: &Triaged, yours: &[String]) -> bool {
    use crate::porch::Reason;
    let unproven = judged.trust == crate::trust::Trust::Forged || judged.reasons.contains(&Reason::NotAuthenticated);
    let domain = judged.card.from_address.as_deref().and_then(|a| a.rsplit_once('@')).map(|(_, d)| d.trim().trim_end_matches('.').to_ascii_lowercase()).unwrap_or_default();
    let your_server = !domain.is_empty() && yours.iter().any(|d| domain == *d || domain.ends_with(&format!(".{d}")));
    let borrowed_name_only = judged.lane == Lane::Forged
        && judged.reasons.iter().any(|r| matches!(r, Reason::Impersonation { .. }))
        && judged.reasons.iter().all(|r| matches!(r, Reason::Trust(_) | Reason::Impersonation { .. }))
        && message::from_daemon(&judged.card)
        && your_server;
    (judged.lane == Lane::Screener || borrowed_name_only) && !unproven && !in_junk_or_trash(&judged.card)
}

/// The domains whose daemons' reports are yours: your own domains
/// (`Config::own_domains`, and those of `own`, your addresses; a shared
/// provider's aside) and the registrable domains of your accounts' servers
/// (receiving and sending).
fn report_domains(config: &Config, own: &[String]) -> Vec<String> {
    let mut out = config.own_domains();
    for domain in crate::lookalike::own_domains(&crate::words::Words::of(config).brands.shared, own.iter().map(String::as_str)) {
        if !out.contains(&domain) {
            out.push(domain);
        }
    }
    for account in &config.accounts {
        for host in [account.host.as_deref(), account.smtp_host.as_deref()].into_iter().flatten() {
            let domain = crate::spam::tokenize::registrable(&host.trim().to_ascii_lowercase());
            if domain.contains('.') && !out.contains(&domain) {
                out.push(domain);
            }
        }
    }
    out.iter().map(|d| d.to_ascii_lowercase()).collect()
}

/// Whether a message's file lies in its account's junk or trash folder.
fn in_junk_or_trash(card: &Card) -> bool {
    use crate::folders::Role;
    matches!(folder_role(card), Some(Role::Junk | Role::Trash | Role::Forged))
}

/// The role of the folder a message's file lies in: as the folders saved at
/// the last sync say (the server's mark, else the folder's name then,
/// `folders::saved`), whatever the provider calls it; by the directory's name
/// alone only when no folder of the account is saved. None for the inbox.
fn folder_role(card: &Card) -> Option<crate::folders::Role> {
    let dir = card.path.as_deref().and_then(Path::parent).and_then(Path::parent)?;
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Maildir++: ".Junk" for a folder; the account's own directory is its inbox, no file read for it.
    if !name.starts_with('.') {
        return None;
    }
    let saved = card.account.as_deref().map(crate::folders::saved).unwrap_or_default();
    Some(match saved.iter().find(|f| f.local == name) {
        Some(folder) => folder.role,
        None => crate::folders::role_of(name.trim_start_matches('.'), None),
    })
}

/// Whether a message is one you sent: from one of your addresses (`own`), in
/// its account's Sent folder, so that mail that only shows your address in
/// its From, in your inbox, is never taken for yours.
pub fn sent_by_you(card: &Card, own: &[String]) -> bool {
    card.from_address.as_deref().is_some_and(|from| own.iter().any(|o| o.eq_ignore_ascii_case(from.trim()))) && folder_role(card) == Some(crate::folders::Role::Sent)
}

/// How long before a sign-in notice its sender's code may have come, to be
/// joined to it (seconds): twenty minutes.
pub const CODE_BEFORE: i64 = 20 * 60;

/// Whether this device has anything for the engine to do, which
/// `arrival::arrived` and the window's and the phone's settling ask before
/// building it: a rule that runs; an act an Undo elsewhere took back that
/// this device has not taken back yet, even once no rule is left; or what
/// `more` says (a paper kept unchecked, where an antivirus can be asked).
pub fn has_work(rules: &Rules, record: &Acts, device: &str, more: impl FnOnce() -> bool) -> bool {
    rules.running().next().is_some() || !record.to_take_back(&acts::device_name(device)).is_empty() || more()
}

/// The presets the engine runs on mail, tasks and events (`declare::BY_ENGINE`;
/// the calls' run on their phone, `wiring::call`) that your settings leave on
/// (`[presets.<id>]`, on unless said), each as its rule.
pub fn presets_on(config: &Config) -> Vec<Rule> {
    presets_from(config, presets_since(), &Moved::here(config))
}

/// When the presets that moved into the engine from a module of their own
/// act from on this device (`declare::moved_in`): from the first time this
/// device ran their phase (`moved_since`), and from the last time each was
/// turned on (`turned_on`): what their module told or did while the preset
/// was off is never told or done a second time once it is on again
/// (review of 0.3.0, S4). Read once when an engine is made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved {
    /// The moment this device first ran each phase whose presets moved.
    pub phases: std::collections::BTreeMap<u8, i64>,
    /// The moment each moved preset was last turned on; absent while off.
    pub on: std::collections::BTreeMap<String, i64>,
    /// The moment this device first told the three dates through the
    /// reminders again (`declare::MOVED_BACK`, `dates_back_at`): from then
    /// the engine runs none of them; none while it never did.
    pub back: Option<i64>,
}

impl Moved {
    /// As this device keeps them, brought up to date with the presets' switches now.
    pub fn here(config: &Config) -> Moved {
        let phases: std::collections::BTreeMap<u8, i64> = declare::MOVED_PHASES.iter().map(|p| (*p, moved_since(*p))).collect();
        let on = turned_on(&turned_on_path(), config, &phases, crate::zone::now().timestamp().as_second());
        Moved { phases, on, back: dates_back_at() }
    }

    /// Every moved preset on, each acting from `at` (tests).
    #[cfg(test)]
    pub fn at(at: i64) -> Moved {
        let phases = declare::MOVED_PHASES.iter().map(|p| (*p, at)).collect();
        let on = declare::presets().iter().filter(|p| declare::moved_in(p.id).is_some()).map(|p| (p.id.to_string(), at)).collect();
        Moved { phases, on, back: None }
    }

    /// Whether the engine leaves `preset` to the reminders on this device:
    /// one of the three dates, once the reminders took them back.
    pub fn given_back(&self, preset: &str) -> bool {
        self.back.is_some() && declare::MOVED_BACK.contains(&preset)
    }

    /// From when a moved preset acts: none while it is off.
    pub fn since(&self, preset: &str) -> Option<i64> {
        let phase = declare::moved_in(preset)?;
        let first = self.phases.get(&phase).copied().unwrap_or(0);
        self.on.get(preset).map(|on| first.max(*on))
    }
}

/// The file of the moments the moved presets were turned on, in the rules' state.
pub fn turned_on_path() -> PathBuf {
    crate::config::state_dir().join("rules").join("presets-on.toml")
}

/// The moment each moved preset was last turned on, as the file at `path`
/// keeps it (one line `<id> = <Unix seconds>`, 0 while it is off), brought up
/// to date with the switches: a preset on that the file names off (or never
/// names, its phase run after `now`) is on from `now`; one never named that
/// is on is on from its phase's first moment (the upgrade keeps what it had);
/// one off is written 0. Written only when it changed. Those on. A moment
/// the switch wrote in the settings (`[presets.<id>] since`, which travel)
/// that is later wins: turned off and on again on another device while this
/// one did not run, it acts only from then (review of rules-3-4, A2).
pub fn turned_on(path: &Path, config: &Config, phases: &std::collections::BTreeMap<u8, i64>, now: i64) -> std::collections::BTreeMap<String, i64> {
    let kept: std::collections::BTreeMap<String, i64> = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    let mut next = kept.clone();
    for preset in declare::presets().iter().filter(|p| declare::moved_in(p.id).is_some()) {
        let on = crate::wiring::call::preset_on(config, preset.id);
        let first = declare::moved_in(preset.id).and_then(|phase| phases.get(&phase)).copied().unwrap_or(now);
        let at = match (on, kept.get(preset.id)) {
            (false, _) => 0,
            (true, Some(at)) if *at > 0 => *at,
            (true, Some(_)) => now,
            (true, None) => first,
        };
        let said = crate::wiring::call::preset_settings(config, preset.id).since.filter(|_| on).unwrap_or(0);
        next.insert(preset.id.to_string(), at.max(said));
    }
    if next != kept {
        let text = toml::to_string(&next).unwrap_or_default();
        let temporary = path.with_file_name(format!(".presets-on.{}.tmp", std::process::id()));
        let _ = crate::files::create_dir_all(path.parent().unwrap_or(path)).and_then(|()| crate::files::write_whole(path, &temporary, text));
    }
    next.into_iter().filter(|(_, at)| *at > 0).collect()
}

/// Whether a moved preset's moment that begins at `from` (Unix seconds) is
/// the engine's on this device, as the module it left asks before telling
/// or doing it itself: the preset on, this device's rules not a newer
/// Sioul's (it then runs nothing), its phase run here, and the moment no
/// earlier than the preset acts from (`Moved::since`).
pub fn by_rules(config: &Config, preset: &str, from: i64) -> bool {
    Claims::here(config).claims(preset, from)
}

/// What the engine claims of the moved presets on this device, read once
/// (the rules' list, the presets' switches and the moments they act from)
/// and asked as often as a module needs: once per re-plan rather than once
/// per block or per preparation (review of bindings-1, L1).
#[derive(Debug, Clone, Default)]
pub struct Claims {
    /// The phases this device ran and the moments the moved presets act
    /// from; none when this device's rules' list is a newer Sioul's (its
    /// engine runs nothing, so the modules keep everything).
    moved: Option<Moved>,
    /// The moved presets switched on, whatever the engine runs.
    on: std::collections::BTreeSet<String>,
    /// When it was read (Unix seconds).
    now: i64,
}

impl Claims {
    /// As this device has them now.
    pub fn here(config: &Config) -> Claims {
        let now = crate::zone::now().timestamp().as_second();
        let on = declare::presets().iter().filter(|p| declare::moved_in(p.id).is_some() && crate::wiring::call::preset_on(config, p.id)).map(|p| p.id.to_string()).collect();
        if Rules::load(&store::path()).is_ok_and(|r| r.read_only()) {
            return Claims { moved: None, on, now };
        }
        let phases: std::collections::BTreeMap<u8, i64> = declare::MOVED_PHASES.iter().filter_map(|p| moved_at(*p).map(|at| (*p, at))).collect();
        let moved = Moved { on: turned_on(&turned_on_path(), config, &phases, now), phases, back: dates_back_at() };
        Claims { moved: Some(moved), on, now }
    }

    /// Made from what a test gives: `moved` as the engine has it, the presets on, read at `now`.
    #[cfg(test)]
    pub fn of(moved: Option<Moved>, on: &[&str], now: i64) -> Claims {
        Claims { moved, on: on.iter().map(|id| (*id).to_string()).collect(), now }
    }

    /// Whether a moved preset's moment that begins at `from` (Unix seconds)
    /// is the engine's on this device: the preset on, its phase run here,
    /// and the moment no earlier than the preset acts from (`Moved::since`).
    pub fn claims(&self, preset: &str, from: i64) -> bool {
        let (Some(moved), Some(phase)) = (&self.moved, declare::moved_in(preset)) else { return false };
        !moved.given_back(preset) && moved.phases.contains_key(&phase) && moved.since(preset).is_some_and(|since| from >= since)
    }

    /// `claims`, and the moment within the week the engine reads (`NEWEST`):
    /// what the engine will act on itself. Older, it is the module's, so
    /// that nothing falls between the two (a step's completion dated two
    /// weeks back, a device off for longer than a week).
    pub fn engine_does(&self, preset: &str, from: i64) -> bool {
        self.claims(preset, from) && from >= self.now - NEWEST
    }

    /// Whether the module a preset left does this moment itself: the preset
    /// on (off means off, whoever would do it: review of bindings-1, H1) and
    /// the engine not doing it (`engine_does`).
    pub fn module_does(&self, preset: &str, from: i64) -> bool {
        self.is_on(preset) && !self.engine_does(preset, from)
    }

    /// Whether a moved preset is switched on.
    pub fn is_on(&self, preset: &str) -> bool {
        self.on.contains(preset)
    }
}

/// The same, acting from `since` (an engine's `presets_since`, read once when
/// it was made); those that moved into the engine from a module of their own
/// from when they act (`moved`, an engine's `Moved`): what their module told
/// before (a paper's renewal, a contract's notice) is never told again.
pub fn presets_from(config: &Config, since: i64, moved: &Moved) -> Vec<Rule> {
    let off = store::types_off(config);
    declare::presets()
        .into_iter()
        .filter(|p| p.runs == "engine" && p.rule.when.kind != "call" && crate::wiring::call::preset_on(config, p.id) && !moved.given_back(p.id))
        // A preset about a type whose optional feature is off does nothing (docs/features.md).
        .filter(|p| off.is_empty() || !(off.contains(&p.rule.when.kind) || off.contains(&p.rule.then.kind)))
        .map(|p| {
            let since = if declare::moved_in(p.id).is_some() { since.max(moved.since(p.id).unwrap_or(i64::MAX)) } else { since };
            // One off until you turn it on acts on what comes from then, never on the week before; so does
            // the session to write, turned on again.
            let since = if declare::OFF_UNTIL_SAID.contains(&p.id) || p.id == declare::SESSION_TO_WRITE { since.max(crate::wiring::call::preset_settings(config, p.id).since.unwrap_or(0)) } else { since };
            Rule { since, ..preset_with_params(config, &p) }
        })
        .collect()
}

/// The moment this device first ran the presets that moved into the engine
/// in `phase` (`declare::moved_in`), kept in its own state as
/// `presets_since` keeps phase 2's; written the first time it is asked.
pub fn moved_since(phase: u8) -> i64 {
    since_in(&crate::config::state_dir().join("rules").join(format!("presets-since-{phase}")))
}

/// The file of the moment this device first told the three dates through
/// the reminders again (design §14, step 5), in the rules' state as the
/// phases' marks are: this device's own, never shared.
pub fn dates_back_path() -> PathBuf {
    crate::config::state_dir().join("rules").join("dates-back")
}

/// The moment this device first told the three dates through the reminders
/// again (`declare::MOVED_BACK`): a paper's renewal, a contract's notice, an
/// invoice due. Written the first time the reminders' minute asks (the
/// window's, the watcher's), as `moved_since` is; from then the engine runs
/// none of the three here (`Moved::given_back`), and what it told before
/// stays told (the rules' record, read by `reminders::engine_told`).
pub fn dates_back_since() -> i64 {
    since_in(&dates_back_path())
}

/// `dates_back_since`, read only: none while this device never told them so.
pub fn dates_back_at() -> Option<i64> {
    crate::files::read_to_string(dates_back_path()).ok().and_then(|t| t.trim().parse().ok())
}

/// `moved_since`, read only: none while this device never ran them (the
/// modules they left keep telling everything until then).
pub fn moved_at(phase: u8) -> Option<i64> {
    crate::files::read_to_string(crate::config::state_dir().join("rules").join(format!("presets-since-{phase}"))).ok().and_then(|t| t.trim().parse().ok())
}

/// The file where the sharing's job keeps whether every other device runs
/// `phase` of the rules (`say_every_device_runs`).
fn every_device_path(phase: u8) -> PathBuf {
    crate::config::state_dir().join("rules").join(format!("every-device-runs-{phase}"))
}

/// Whether every other device that counts runs `phase` of the rules, as the
/// sharing's job last found it after an exchange (as `supplies::compat_retired`
/// reads phase 5's); never found yet: no. The window offers the Undo of an act
/// an older device would do again (`declare::OLDER_REDOES`) only then.
pub fn every_device_runs_here(phase: u8) -> bool {
    crate::supplies::engine_only_in(&every_device_path(phase))
}

/// `every_device_runs_here`'s answer, said by the sharing's job after each
/// exchange; written only when it changes.
pub fn say_every_device_runs(phase: u8, every: bool) {
    crate::supplies::say_engine_only_in(&every_device_path(phase), every);
}

/// A preset's rule with the parameters you changed (`[presets.<id>] params`),
/// each one its action declares and the preset does not fix in its "when":
/// a number for a number, else words.
pub fn preset_with_params(config: &Config, preset: &declare::Preset) -> Rule {
    let mut rule = preset.rule.clone();
    let Some(set) = config.presets.get(preset.id) else { return rule };
    let action = declare::of(&rule.then.kind).and_then(|t| t.action(&rule.then.action));
    for (key, said) in &set.params {
        let Some(decl) = action.and_then(|a| a.param(key)) else { continue };
        let param = match decl.value {
            declare::Value::Number => said.trim().parse().map(Param::Number).unwrap_or_else(|_| Param::Text(said.clone())),
            _ => Param::Text(said.clone()),
        };
        if said.trim().is_empty() {
            rule.then.with.remove(key);
        } else {
            rule.then.with.insert(key.clone(), param);
        }
    }
    rule
}

/// The moment the presets of phase 2 act from on this device: when it first
/// ran them, kept in its own state (never mail that reached the server
/// before, fetched late). Written the first time it is asked.
pub fn presets_since() -> i64 {
    since_in(&crate::config::state_dir().join("rules").join("presets-since"))
}

/// The moment this device first looked for sessions to write, the person having a kind of record
/// that appointments make: what was over before is never told, on an update as for a first kind.
pub(crate) fn sessions_since() -> i64 {
    since_in(&crate::config::state_dir().join("rules").join("sessions-since"))
}

/// The moment a file of the rules' state says, written now when there is none, and when it
/// says one later than now by more than a day: a clock set ahead then would silence what waits
/// for it until that day.
pub(super) fn since_in(path: &Path) -> i64 {
    since_at(path, crate::zone::now().timestamp().as_second())
}

/// `since_in`, `now` being what the clock says. A moment much later than now is either one
/// written by a clock set ahead, or one written well and read by a clock gone back: it is kept
/// beside (`<name>.later`, one a line: a clock may be wrong both ways in turn) before now takes its
/// place, and takes it again once the clock has passed it: the latest of them, the others still to come.
pub(super) fn since_at(path: &Path, now: i64) -> i64 {
    const AHEAD: i64 = 86_400;
    let read = |path: &Path| crate::files::read_to_string(path).ok().and_then(|t| t.trim().parse::<i64>().ok());
    let later = path.with_extension("later");
    let mut beside: Vec<i64> = crate::files::read_to_string(&later).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect();
    let keep = |beside: &[i64]| write_moment(&later, &beside.iter().map(i64::to_string).collect::<Vec<_>>().join("\n"));
    if let Some(at) = beside.iter().copied().filter(|at| *at <= now).max() {
        // The one in place said by a clock ahead waits too, unless it is the nearest of now.
        let there = read(path).filter(|there| *there > now + AHEAD && !beside.contains(there));
        beside.extend(there);
        beside.retain(|at| *at > now);
        // Kept beside until it is in its place.
        if write_moment(path, &at.to_string()).is_ok() {
            let _ = if beside.is_empty() { crate::files::remove_file(&later) } else { keep(&beside) };
        }
        return at;
    }
    if let Some(at) = read(path) {
        if at <= now + AHEAD {
            return at;
        }
        // Not kept beside: left as it is, and from now, as each pass is asked.
        if !beside.contains(&at) {
            beside.push(at);
            if keep(&beside).is_err() {
                return now;
            }
        }
    }
    let _ = write_moment(path, &now.to_string());
    now
}

fn write_moment(path: &Path, words: &str) -> std::io::Result<()> {
    // Written whole (a temporary file renamed over it): a reader at the same
    // moment (the window and the watcher starting together) never finds it
    // empty and takes its own now for a first run. Not written (a read-only
    // state): from now, as each pass is asked.
    let temporary = path.with_file_name(format!(".presets-since.{}.{:?}.tmp", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
    crate::files::create_dir_all(path.parent().unwrap_or(path)).and_then(|()| crate::files::write_whole(path, &temporary, words))
}

/// When a message reached your provider (its file's time, `maildir::store`),
/// else its Date: what "it came before the rule" is judged by, and what a
/// rule stamps what it makes with, the same on every device.
pub fn arrived_at(card: &Card) -> Option<i64> {
    let file = card.path.as_ref().and_then(|p| crate::files::metadata(p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok());
    file.or(card.date)
}

/// The papers this process asked an antivirus about already, by their
/// list's place, id, and their file's size and time, whatever it answered:
/// each asked once a run, no file read to know it.
static SCANNED: std::sync::Mutex<Vec<(PathBuf, String, String)>> = std::sync::Mutex::new(Vec::new());

/// One act done, said once with Undo.
#[derive(Debug, Clone, Serialize)]
pub struct Done {
    pub act: Act,
    /// The status line's sentence (`words::act_line`).
    pub line: String,
    /// The record of the act with its Undo: the files it wrote, as they were
    /// before and after (a task's); a tie, a topic, a paper are put back by
    /// `undo`, which the window's Undo calls.
    pub said: Said,
}

/// A rule that matched but did not act, and why (a message id); `waits`:
/// it is tried again (a pending line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refused {
    pub rule: String,
    pub object: String,
    pub why: &'static str,
    pub waits: bool,
}

/// What a pass did.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome {
    pub done: Vec<Done>,
    /// The notices of `tell`, for the caller to post where this device keeps
    /// the notices, as the moment allows.
    #[serde(skip)]
    pub notices: Vec<Notice>,
    /// Refused now: said once per rule by the caller.
    pub refused: Vec<Refused>,
    /// Papers taken out because an antivirus refused their file, by title:
    /// said once by the device that read them.
    pub taken_out: Vec<String>,
    /// A timer stopped with a task a rule closed: the caller says so wherever
    /// the time running shows.
    #[serde(skip)]
    pub timer_stopped: bool,
    /// What could not be written after a task a rule closed (its turn, its
    /// steps), for the caller to say.
    pub unfinished: Vec<String>,
    /// What could not be written, said once.
    pub problems: Vec<String>,
}

impl Outcome {
    pub fn is_empty(&self) -> bool {
        self.done.is_empty() && self.notices.is_empty() && self.refused.is_empty() && self.taken_out.is_empty() && self.problems.is_empty() && !self.timer_stopped && self.unfinished.is_empty()
    }
}

/// What a rule would have done to one message (`preview`).
#[derive(Debug, Clone, Serialize)]
pub struct Would {
    pub rule: String,
    pub object: String,
    pub subject: String,
    /// Its sender, as the message names them.
    pub from: String,
    /// When it came, Unix seconds.
    pub arrived: i64,
    pub act: Act,
    /// In words (`words::act_line`).
    pub line: String,
    /// The rule acted on it already, or was told not to.
    pub done_already: bool,
    /// Why it would not act, a message id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<&'static str>,
}

/// What Undo did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Undone {
    /// Put back, or gone already; false: it changed since and stays as it is.
    pub put_back: bool,
}

/// The engine, with what it reads on this device.
pub struct Engine<'a> {
    pub config: Config,
    pub rules: Rules,
    /// The general models and the projects' (`store::models`).
    pub models: Vec<ModelRef>,
    /// The projects, with the mail tied to them.
    pub store: Option<ProjectStore>,
    /// Where Sioul's lists and the papers' files are.
    pub places: Option<Places>,
    pub senders: Senders,
    pub words: std::sync::Arc<Words>,
    pub sources: Vec<crate::config::Source>,
    /// Every device's acts, as read when the engine was made: once per fetch.
    pub acts: Acts,
    pub place: Place,
    /// When the presets of phase 2 act from on this device (`presets_since`),
    /// read once when the engine is made.
    pub presets_since: i64,
    /// When the presets that moved into the engine from a module of their
    /// own act from on this device (`Moved`), read once when the engine is made.
    pub moved: Moved,
    pub workdays: Workdays,
    /// The person's own addresses: what they send is never acted on.
    pub own: Vec<String>,
    /// This device keeps the notices (the "notices" lease): it tells; the
    /// others leave a pending line, told where the lease moves.
    pub tells_here: bool,
    /// The list a model's tasks go into (`routetasks::list_for`).
    pub lists: Box<dyn Fn(&Model) -> Option<Collection> + 'a>,
    /// A list by "account/id", for Undo; every task list, to find a task moved.
    pub find_list: Box<dyn Fn(&str) -> Option<Collection> + 'a>,
    pub all_lists: Box<dyn Fn() -> Vec<Collection> + 'a>,
    /// Whether a task of this UID is known (the window's tasks).
    pub known: Box<dyn Fn(&str) -> bool + 'a>,
    /// A message's topic's id (`topics::rules::Lookup`), asked only when a rule reads it.
    pub topic_of: Box<dyn Fn(&Card) -> Option<String> + 'a>,
    /// A message's file here by its address, for a pending act tried again.
    pub find_mail: Box<dyn Fn(&str) -> Option<PathBuf> + 'a>,
    /// The antivirus, for a file a rule would keep (`Scanned`).
    pub scan: Box<dyn Fn(&Path) -> Scanned + 'a>,
    /// Whether an antivirus can be asked here at all (a computer with one):
    /// without one, a file a rule keeps is marked unchecked at once, and the
    /// papers kept unchecked are not looked at.
    pub can_scan: bool,
    /// Whether a rule's notice may come now (a phone asks `notice::decide`):
    /// else it waits on a pending line, told when the moment comes within
    /// the week. A computer's window holds a notice until its moment itself.
    pub moment: Box<dyn Fn(&Notice) -> bool + 'a>,
    /// Where files to scan are written first.
    pub scratch: PathBuf,
    pub zone: TimeZone,
    pub now: Zoned,
    /// What could not be read (the rules' list), said once.
    pub problems: Vec<String>,
    /// Every object of the types named, as this device has them now (each
    /// type's reader, `items::read`): what a pass over what you keep reads,
    /// and reads again after a rule wrote.
    pub reread: Box<dyn Fn(&std::collections::BTreeSet<&'static str>) -> Vec<crate::wiring::objects::Item> + 'a>,
    /// The mail folders the index is built from, when an action needs it
    /// (a code to join, a message sent to find): your accounts'.
    pub mail_roots: Vec<crate::mailindex::Root>,
    /// The external invoices' folder and the world they are tied in, given
    /// (tests); none: this device's own, read when a preset first needs it
    /// (`wiring::external`).
    pub external: Option<(PathBuf, crate::invoice::external::ties::World)>,
    /// The clients' files, given (tests); none: those open in this program
    /// (`clients::door::opened`), asked when a preset first needs them.
    pub clients: Option<std::sync::Arc<dyn crate::clients::door::Door>>,
    /// How this device's own calendars and lists read for a pull (`moves::Pull::of_with`):
    /// the window and the phone give the sharing's last exchange that went through whole,
    /// while the sharing carries them (`share::local_pull`), so that a step done on another
    /// device and not exchanged yet is waited for, never set aside over (review of
    /// bindings-1, M3); else, as for a test or the command line, they follow at once.
    pub local_pull: crate::moves::Pull,
    /// Every task file of this device's lists by UID, read once per engine (one pass) the
    /// first time a task is not found as `<UID>.ics` (`task_path`); a UID it lacks, or whose
    /// file is gone, reads the lists again (review of bindings-1, L1).
    pub task_index: std::cell::RefCell<Option<std::collections::BTreeMap<String, (Collection, PathBuf)>>>,
    /// Whom you deal with (`spam::vouched::Dealings`), for a rule that asks
    /// whether you deal with a message's sender (`dealt-with`): given
    /// (tests), else gathered as the spam filter gathers them, the first
    /// time a rule asks (`dealings`).
    pub dealings: std::cell::OnceCell<std::sync::Arc<crate::spam::vouched::Dealings>>,
}

impl Engine<'static> {
    /// The engine as this device has it now: its rules, models, projects,
    /// senders, acts. No antivirus until the caller gives one (`scan`):
    /// without it, a file a rule keeps is marked unchecked. `tells_here`
    /// false until the caller says.
    pub fn here(config: &Config, device: &str, now: &Zoned) -> Engine<'static> {
        let mut problems = Vec::new();
        let rules = Rules::load(&store::path()).unwrap_or_else(|e| {
            problems.push(e);
            Rules::default()
        });
        let ties = LocalLinks::load(&LocalLinks::default_path());
        let places = config.places();
        let store = places.as_ref().and_then(|p| ProjectStore::open(p).ok()).map(|s| s.with_ties(&ties).with_people(config));
        Engine::of(config, device, now, rules, store, Senders::load(config), problems)
    }
}

impl<'a> Engine<'a> {
    /// The engine from what the caller read already.
    pub fn of(config: &Config, device: &str, now: &Zoned, mut rules: Rules, store: Option<ProjectStore>, senders: Senders, problems: Vec<String>) -> Engine<'a> {
        // An agent's rule runs within the projects open to agents now (`Rule::agent_scope`),
        // on the person's own health only while it is open to agents.
        rules.open_to_agents = store::open_projects(store.as_ref(), config);
        rules.own_health_to_agents = store::own_health_to_agents(config);
        // A rule about a type whose optional feature is off does nothing (docs/features.md).
        rules.types_off = store::types_off(config);
        let models = store::models(&rules, store.as_ref());
        let sources = config.mail_sources();
        let own = crate::porch::own_addresses(&sources);
        let for_lists = config.clone();
        let for_topics = config.clone();
        let for_mail = config.clone();
        let lookup: RefCell<Option<crate::topics::rules::Lookup>> = RefCell::new(None);
        Engine {
            models,
            places: config.places(),
            words: Words::of(config),
            sources,
            acts: Acts::read(&acts::folder()),
            place: Place::here(device),
            presets_since: presets_since(),
            moved: Moved::here(config),
            workdays: Workdays::of(config),
            own,
            tells_here: false,
            lists: Box::new(move |model: &Model| routetasks::list_for(&model.as_project_model(), &for_lists)),
            find_list: Box::new(|id: &str| crate::tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == id)),
            all_lists: Box::new(crate::tasks::lists),
            known: Box::new(|_: &str| false),
            topic_of: Box::new(move |card: &Card| {
                let mut kept = lookup.borrow_mut();
                let lookup = kept.get_or_insert_with(|| crate::topics::rules::Lookup::load(&for_topics));
                let folder = card.path.as_ref().and_then(|p| p.parent()?.parent()?.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                lookup.tagged(card, card.account.as_deref().unwrap_or_default(), &folder).map(|(topic, _)| topic.id.clone())
            }),
            find_mail: Box::new(move |address: &str| match crate::mailfind::find(&crate::mailindex::MailIndex::roots_of(&for_mail), &crate::mailfind::MailRef::of(address)) {
                crate::mailfind::Found::Here(here) => Some(here.path),
                _ => None,
            }),
            scan: Box::new(|_: &Path| Scanned::Unanswered("no antivirus given".to_string())),
            can_scan: false,
            moment: Box::new(|_: &Notice| true),
            scratch: crate::config::cache_dir().join("attachments").join("rules"),
            zone: now.time_zone().clone(),
            now: now.clone(),
            mail_roots: crate::mailindex::MailIndex::roots_of(config),
            reread: Box::new(crate::wiring::items::read),
            external: None,
            clients: None,
            local_pull: crate::moves::Pull::default(),
            task_index: std::cell::RefCell::new(None),
            dealings: std::cell::OnceCell::new(),
            config: config.clone(),
            rules,
            store,
            senders,
            problems,
        }
    }

    /// Whom you deal with: as given, else gathered once for this engine.
    fn dealings(&self) -> &crate::spam::vouched::Dealings {
        self.dealings.get_or_init(crate::spam::vouched::current)
    }

    /// Messages' files as the Porch judges them (with your spam filter's verdict).
    pub fn judge(&self, files: &[PathBuf]) -> Vec<Triaged> {
        crate::porch::judge(files, &self.sources, self.store.as_ref(), &SenderList::default(), &self.senders, self.now.timestamp().as_second())
    }

    /// The rules that run, for mail just fetched: first what was undone
    /// elsewhere taken back, the pending acts tried again and the papers
    /// kept unchecked read by this device's antivirus; then nothing at an
    /// address's first fetch (`first`), what each rule takes from its
    /// `since` on and within the week; each act written, its record kept,
    /// said in the outcome.
    pub fn on_arrival(&self, judged: &[Triaged], first: bool, tr: &Translator) -> Outcome {
        let mut out = self.settle(tr);
        if first || !self.may_act() {
            return out;
        }
        let presets = self.presets();
        // What is done on the server (a move, a mark, the trash, a reply) is the fetch's (`fetch`), never this pass's.
        let rules: Vec<&Rule> = self.rules.running().chain(&presets).filter(|r| r.when.kind == "message" && matches!(r.when.event.as_str(), "arrives" | "is-sent") && !declare::at_fetch(&r.then.kind, &r.then.action)).collect();
        let pass = self.pass(&rules, judged, Mode::Arrival, tr).0;
        out.absorb(pass);
        out
    }

    /// Whether the rules act on this device now: their list is of a format
    /// this Sioul knows, and every device's record of acts read
    /// (`Acts::whole`: with one that does not, what was done is not known,
    /// and a rule would do it again).
    pub fn may_act(&self) -> bool {
        !self.rules.read_only() && self.acts.whole()
    }

    /// What did not read when the engine was made, the record of acts' own
    /// logs among it, each named.
    pub(crate) fn said_problems(&self, tr: &Translator) -> Vec<String> {
        let mut out = self.problems.clone();
        out.extend(self.acts.problems(tr));
        out
    }

    /// What every pass begins with, and what the caller runs when the
    /// rules' record or the papers arrive from another device: what this
    /// device wrote of pairs undone elsewhere taken back; the pending acts
    /// of the rules that run tried again; the mark "not checked" put back
    /// where an older Sioul dropped it (`restore_marks`); the papers kept
    /// unchecked read by this device's antivirus, those it refuses taken out.
    /// First, a rules' list that says an older format says this one's
    /// (`Rules::say_format`), before anything more is recorded.
    pub fn settle(&self, tr: &Translator) -> Outcome {
        let mut out = Outcome { problems: self.said_problems(tr), ..Outcome::default() };
        // A list that does not read is said already.
        if let Err(e) = self.rules.say_format()
            && !out.problems.contains(&e)
        {
            out.problems.push(e);
        }
        // What was taken back already, or a mark taken off, may be said in the very lines lost:
        // what was given again by hand since would be taken back a second time.
        if self.acts.whole() {
            if let Err(e) = self.take_back() {
                out.problems.push(e);
            }
            self.restore_marks();
        }
        out.taken_out.extend(self.scan_unchecked());
        if self.may_act() {
            out.absorb(self.retry(tr));
        }
        out
    }

    /// What this device wrote that an Undo on any device took back (the
    /// very result it names: one paper of two stays), put back here while
    /// it is as the rule left it (a task, a tie, a topic's word, a paper):
    /// Undo is a state every device comes to. Each once: a line `taken`
    /// follows, so that what you give again by hand afterwards stays. "Not
    /// for this one" takes nothing back. What was put back.
    pub fn take_back(&self) -> Result<Vec<Act>, String> {
        let me = acts::device_name(&self.place.device);
        let now_ms = self.now.timestamp().as_millisecond();
        let (mut back, mut lines, mut problems) = (Vec::new(), Vec::new(), Vec::new());
        for act in self.acts.to_take_back(&me) {
            match dispatch::put_back(act, &Undoing { place: &self.place, places: self.places.as_ref(), find_list: &*self.find_list, all_lists: &*self.all_lists, now_ms }) {
                Ok(put) => {
                    if put {
                        back.push(act.clone());
                    }
                    lines.push(Act { at: now_ms, rule: act.rule.clone(), object: act.object.clone(), result: act.result.clone(), taken: true, ..Act::default() });
                }
                // Nothing this device could put back (a notice told, a server's act, an act
                // this Sioul does not know): taken all the same, never asked again.
                Err(e) if e == "rules-act-no-undo" => {
                    lines.push(Act { at: now_ms, rule: act.rule.clone(), object: act.object.clone(), result: act.result.clone(), taken: true, ..Act::default() });
                }
                Err(e) => problems.push(e),
            }
        }
        if let Err(e) = acts::append(&self.place.log(), &lines) {
            problems.push(e);
        }
        if problems.is_empty() { Ok(back) } else { Err(problems.join("; ")) }
    }

    /// The pending acts of the rules that run, younger than a week, their
    /// messages found again here, tried again.
    fn retry(&self, tr: &Translator) -> Outcome {
        let now_ms = self.now.timestamp().as_millisecond();
        let pending = self.acts.pending(now_ms);
        let mut out = Outcome::default();
        let presets = self.presets();
        for act in pending {
            let Some(rule) = self.rules.running().chain(&presets).find(|r| r.id == act.rule) else { continue };
            if rule.when.kind != "message" {
                continue;
            }
            let Some(file) = (self.find_mail)(&act.object) else { continue };
            let judged = self.judge(&[file]);
            out.absorb(self.pass(&[rule], &judged, Mode::Retry, tr).0);
        }
        out
    }

    /// "Also for the messages already here": one rule that runs, on the
    /// messages handed (the last 30 days: `recent_files`), each once; what
    /// came before the rule taken too, since it is asked; never where a rule
    /// doing the same acted already. Nothing told.
    pub fn for_already_here(&self, rule: &str, judged: &[Triaged], tr: &Translator) -> Outcome {
        let nothing = || Outcome { problems: self.said_problems(tr), ..Outcome::default() };
        if !self.may_act() {
            return nothing();
        }
        let Some(rule) = self.rules.running().find(|r| r.id == rule) else { return nothing() };
        self.pass(&[rule], judged, Mode::Asked, tr).0
    }

    /// What `rule` (saved or not, on or off) would do to the messages
    /// handed: nothing written, nothing told, no file scanned.
    pub fn preview(&self, rule: &Rule, judged: &[Triaged], tr: &Translator) -> Vec<Would> {
        let mut rule = rule.clone();
        rule.on = true;
        if rule.problem().is_some() {
            return Vec::new();
        }
        self.pass(&[&rule], judged, Mode::Preview, tr).1
    }

    /// The names an act's sentence gives, with the subjects of the messages at hand.
    pub(crate) fn names(&self, subjects: &[(String, String)]) -> Names {
        let mut names = Names::default();
        for project in self.store.as_ref().map(|s| s.projects.as_slice()).unwrap_or_default() {
            names.projects.insert(project.id.clone(), project.title.clone());
        }
        for topic in &self.config.topics {
            names.topics.insert(topic.id.clone(), topic.name.clone());
        }
        for model in &self.models {
            names.models.insert(model.id.clone(), model.model.name.clone());
        }
        names.subjects.extend(subjects.iter().cloned());
        names
    }

    /// The presets this engine runs (`presets_from`), from its own moments.
    pub(crate) fn presets(&self) -> Vec<Rule> {
        presets_from(&self.config, self.presets_since, &self.moved)
    }

    /// The instant a message's arrival stamps what a rule makes of it with,
    /// in this device's zone; now for a message with no time at all.
    pub(crate) fn stamp(&self, arrived: Option<i64>) -> Zoned {
        arrived.and_then(|at| jiff::Timestamp::from_second(at).ok()).map_or_else(|| self.now.clone(), |t| t.to_zoned(self.zone.clone()))
    }

    /// A subject as a rule may copy it: none when the message holds a code
    /// (a sign-in link, a reset…), the numbers a mask hides hidden.
    fn shown_subject(seen: &Seen) -> Option<String> {
        let coded = seen.kinds.iter().any(|k| matches!(*k, "code" | "password" | "password-reset" | "sign-in-link" | "confirmation"));
        (!coded).then(|| crate::masking::text(seen.card().subject.trim()))
    }

    /// The message pass: each message raises its signal (it arrived, or you
    /// sent it), past the Porch's guards: what you sent only for a rule about
    /// what you send; what came only when the Porch lets it through, but a
    /// delivery report it holds, which may be said on the message you sent
    /// alone. The rules manager does the rest (`dispatch`).
    fn pass(&self, rules: &[&Rule], judged: &[Triaged], mode: Mode, tr: &Translator) -> (Outcome, Vec<Would>) {
        if rules.is_empty() {
            return (Outcome::default(), Vec::new());
        }
        let mut pass = Pass::new(&self.place);
        let needs_topic = rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "topic"));
        let your_domains = report_domains(&self.config, &self.own);
        // What now is for (your days off, work…), read once for the pass when a rule asks.
        let moments = if rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "moment")) { crate::wiring::fetch::moments_now(&self.config, &self.now) } else { Vec::new() };
        // Whom you deal with, gathered only when a rule asks.
        let needs_dealings = rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "dealt-with"));
        // The task of a payment its sender had refused, looked for only when a rule asks.
        let needs_refused = rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "refused-payment") || r.then.with.contains_key("refused-payment"));
        let rules: Vec<(&Rule, String)> = rules.iter().map(|r| (*r, same(r))).collect();
        let now = self.now.timestamp().as_second();
        // In the order they came, so that what one follows (a payment through, after the refused one) is there first.
        let mut judged: Vec<&Triaged> = judged.iter().collect();
        if mode != Mode::Preview {
            judged.sort_by_cached_key(|t| arrived_at(&t.card));
        }
        for t in judged {
            let Some((_, address)) = routetasks::message_of(&t.card) else { continue };
            let yours = t.card.from_address.as_deref().is_some_and(|from| self.own.iter().any(|own| own.eq_ignore_ascii_case(from.trim())));
            let sent = yours && sent_by_you(&t.card, &self.own);
            if !sent && yours {
                continue;
            }
            let held_here = !sent && held(t);
            if held_here && !report_in_screener(t, &your_domains) {
                continue;
            }
            let arrived = arrived_at(&t.card);
            if mode == Mode::Arrival && arrived.is_none_or(|at| at < now - NEWEST) {
                continue;
            }
            let signal = Signal { kind: "message", event: if sent { "is-sent" } else { "arrives" }, object: address.clone(), at: arrived, only: held_here.then_some(("message", "tie-to-sent")) };
            let hooked = self.hooked(&signal, &rules, mode, &pass.work);
            if hooked.is_empty() {
                continue;
            }
            let topic = if needs_topic { (self.topic_of)(&t.card) } else { None };
            let mut seen = message::seen(t, &self.senders, self.store.as_ref(), &self.words, topic);
            seen.moments = moments.clone();
            seen.dealt = needs_dealings && message::dealt_with(t, &self.senders, self.dealings());
            if needs_refused && !sent {
                seen.refused = self.refused_payment(&pass.work, &seen, arrived);
            }
            let sent_for = |kind: links::Kind| pass.work.ties.links.iter().filter(|e| e.how == SENT_FOR && e.from == address && links::kind_of(&e.to) == kind).map(|e| e.to.clone()).collect::<Vec<_>>();
            seen.tasks = sent_for(links::Kind::Task);
            seen.letters = if sent { sent_for(links::Kind::Letter) } else { Vec::new() };
            self.dispatch(&signal, &Subject::Message(seen), &hooked, mode, &mut pass, tr);
        }
        self.finish(pass, mode, tr)
    }

    /// The fixed text of a parameter; none when it is not given, empty, or taken from the object.
    pub(crate) fn fixed(rule: &Rule, key: &str) -> Option<String> {
        rule.then.with.get(key).and_then(Param::text).filter(|t| !t.is_empty())
    }

    /// The project what a rule makes goes in: the one the rule names; else
    /// its object's, so that it is kept from agents as that object is; else
    /// its model's.
    pub(crate) fn project_for(&self, rule: &Rule, subject: &Subject, model: Option<&Model>) -> Result<Option<String>, &'static str> {
        match rule.then.with.get("project") {
            Some(Param::From { .. }) | None => Ok(subject.projects().first().cloned().or_else(|| model.map(|m| m.project.clone()).filter(|p| !p.is_empty()))),
            Some(given) => match given.text().filter(|t| !t.is_empty()) {
                Some(id) => match self.store.as_ref().and_then(|s| s.get(&id)) {
                    // Closed or archived: nothing new goes into it.
                    Some(p) if !p.is_current() => Err("rules-refused-project-closed"),
                    Some(p) => Ok(Some(p.id.clone())),
                    None => Err("rules-refused-no-project"),
                },
                None => Ok(subject.projects().first().cloned()),
            },
        }
    }

    /// Tie it to a project: the tie the routes write (`how = "project"`),
    /// found when it is there already.
    pub(crate) fn tie(&self, rule: &Rule, seen: &Seen, base: Act, work: &Work) -> Result<Vec<Doing>, &'static str> {
        let id = match rule.then.with.get("project") {
            Some(Param::From { .. }) => seen.projects.first().cloned(),
            _ => Self::fixed(rule, "project"),
        }
        .ok_or("rules-refused-no-project")?;
        let project = self.store.as_ref().and_then(|s| s.get(&id)).ok_or("rules-refused-no-project")?;
        // Closed or archived: its mail stops coming in; what it took before stays.
        if !project.is_current() {
            return Err("rules-refused-project-closed");
        }
        let project = project.id.clone();
        let to = links::project_uri(&project);
        let object = base.object.clone();
        let there = work.ties.links.iter().chain(&work.new_ties).any(|e| e.how == "project" && ((e.from == object && e.to == to) || (e.to == object && e.from == to)));
        let ties = if there { Vec::new() } else { vec![Edge { from: object, to: to.clone(), how: "project".into() }] };
        Ok(vec![Doing { act: Act { act: "tie".into(), result: to, wrote: !there, ..base }, ties, ..Doing::default() }])
    }

    /// Give it a topic: a word on the message in this device's topics' log,
    /// stamped with its arrival, never over a word of yours on it.
    pub(crate) fn topic(&self, rule: &Rule, seen: &Seen, base: Act, arrived: Option<i64>, work: &mut Work) -> Result<Vec<Doing>, &'static str> {
        let topic = Self::fixed(rule, "topic").ok_or("rules-refused-no-topic")?;
        if !self.config.topics.iter().any(|t| t.id == topic) {
            return Err("rules-refused-no-topic");
        }
        let id = seen.card().message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty()).ok_or("rules-refused-no-id")?;
        let root = self.place.topics.clone();
        let said = work.topics.get_or_insert_with(|| labels::Said::of(&labels::read_all_in(&root)));
        let pending = work.topic_lines.iter().any(|line| matches!(line, labels::Act::Message { message_id, .. } if *message_id == id));
        if said.message(&id).is_some() || pending {
            return Err("rules-refused-your-word");
        }
        let line = labels::Act::Message { at: self.stamp(arrived).timestamp().as_second(), message_id: id, topic: Some(topic.clone()), forget: false };
        Ok(vec![Doing { act: Act { act: "topic".into(), result: topic, wrote: true, ..base }, topic: Some(line), ..Doing::default() }])
    }

    /// Who sent a message, as the record of acts names them (`Act::sender`):
    /// a digest of their organisation's domain, or of their address at a
    /// domain millions share; none for a sender nothing proves.
    fn sender_named(&self, seen: &Seen) -> Option<String> {
        seen.sender().and_then(|from| crate::spam::vouched::sender_key(&self.words, &from)).map(|who| crate::wiring::fetch::sender_key(&who))
    }

    /// The open tasks `rule` made, one per sender, for `sender` (as
    /// `sender_named`), the first made first: those the record of acts names,
    /// and those another device made from a message this one joined (the same
    /// UID, `task_uid`). A task done, set aside or gone is none of them.
    fn sender_tasks(&self, work: &Work, rule: &str, sender: &str) -> Vec<(String, crate::tasks::Task)> {
        let mut uids: Vec<String> = Vec::new();
        for act in self.acts.all.iter().chain(&work.records).filter(|a| a.rule == rule && a.sender == sender && matches!(a.act.as_str(), "task" | "task-joined")) {
            for uid in [links::id_of(&act.result), task_uid(rule, &act.object)] {
                if !uids.contains(&uid) {
                    uids.push(uid);
                }
            }
        }
        let open = |uid: &String| {
            let (_, path) = self.task_path(uid)?;
            crate::files::read_to_string(&path).ok().and_then(|text| crate::tasks::task_of_text(&text, &self.zone)).filter(|t| matches!(t.status, crate::tasks::Status::NeedsAction | crate::tasks::Status::InProcess))
        };
        uids.into_iter().filter_map(|uid| open(&uid).map(|task| (uid, task))).collect()
    }

    /// The tasks made for a payment the sender of a message had refused, that
    /// this message may close (`message/refused-payment`): still open, made
    /// for a message that came before it, never closed by a rule already
    /// (one you opened again is yours to close), and for the amount this
    /// message states: each notice of the task states that same amount
    /// (`Act::amount`). An amount that one of them does not say may be
    /// another payment's: the task is left to you.
    fn refused_payment(&self, work: &Work, seen: &Seen, arrived: Option<i64>) -> Vec<String> {
        let Some((sender, arrived)) = self.sender_named(seen).zip(arrived) else { return Vec::new() };
        let amount = self.amount_stated(seen);
        if amount.is_empty() {
            return Vec::new();
        }
        let rule = format!("preset:{}", declare::PAYMENT_REFUSED);
        let same_amount = |uid: &str| {
            let of_it = |a: &&Act| a.rule == rule && matches!(a.act.as_str(), "task" | "task-joined") && (links::id_of(&a.result) == uid || task_uid(&rule, &a.object) == uid);
            self.acts.all.iter().chain(&work.records).filter(of_it).all(|a| a.amount == amount)
        };
        let closed = |uid: &str| {
            let task = links::task_uri(uid);
            self.acts.all.iter().chain(&work.records).any(|a| a.act == "paid-closed" && a.result == task)
        };
        self.sender_tasks(work, &rule, &sender).into_iter().filter(|(uid, task)| task.created <= arrived && !closed(uid) && same_amount(uid)).map(|(uid, _)| uid).collect()
    }

    /// The amount a message states, as the record of acts keeps it
    /// (`Act::amount`): "12.34 EUR"; empty when it states none.
    fn amount_stated(&self, seen: &Seen) -> String {
        crate::payments::amount_of(&self.words, seen.card()).map(|a| format!("{}.{:02} {}", a.money.cents() / 100, a.money.cents() % 100, a.currency)).unwrap_or_default()
    }

    /// Make a task from a model: in the model's list (else the usual one),
    /// in the project the rule names, else its object's; its UID from the
    /// rule and the object, its stamps from the moment it happened, so that
    /// two devices write the same bytes; tied to its object as made; found
    /// when another device made it, or it is known, or its tie is there.
    pub(crate) fn make_task(&self, c: &mut Call) -> Result<Vec<Doing>, &'static str> {
        let rule = c.rule;
        let id = Self::fixed(rule, "model").ok_or("rules-refused-no-model")?;
        let model = builtin_model(&id, c.tr).or_else(|| store::model(&self.models, &id).map(|m| m.model.clone())).ok_or("rules-refused-no-model")?;
        let confirms = model.id == declare::CONFIRM_MODEL;
        let project = self.project_for(rule, c.subject, Some(&model))?;
        let shown = c.subject.shown_title();
        let title = match (rule.then.with.get("title"), &shown, c.subject) {
            (Some(Param::Text(text)), _, _) if !text.trim().is_empty() => format!("{} {}", model.prefix.trim(), crate::masking::text(text.trim())).trim().to_string(),
            (_, Some(subject), Subject::Message(_)) => {
                let words: Vec<String> = rule.when.conditions.iter().filter(|c| c.field == "subject" && c.test == "has-words").flat_map(|c| c.value.clone()).collect();
                routetasks::title(subject, &words, &model.prefix, &model.name)
            }
            (_, Some(title), Subject::Item(_)) => format!("{} {}", model.prefix.trim(), title).trim().to_string(),
            // A message holding a code gives its title nothing of its subject.
            (_, None, _) => format!("{} {}", model.prefix.trim(), model.name.trim()).trim().to_string(),
        };
        let said_days = match rule.then.with.get("days") {
            Some(Param::Number(n)) => u32::try_from(*n).ok(),
            Some(Param::Text(t)) => t.trim().parse().ok(),
            _ => None,
        };
        // A letter's task carries the date the letter asks, unless the rule names its days.
        let asked = said_days.is_none().then(|| c.subject.item().filter(|i| i.kind == "letter").and_then(|i| i.memo.get("asked")).and_then(|d| d.parse::<jiff::civil::Date>().ok())).flatten();
        let days = said_days.or(model.business_days).unwrap_or(routetasks::UNSAID_DAYS);
        let list = match Self::fixed(rule, "list") {
            Some(named) => (self.find_list)(&named),
            None => (self.lists)(&model),
        }
        .ok_or("rules-refused-no-list")?;
        if list.read_only {
            return Err("rules-refused-read-only");
        }
        let object = crate::wiring::objects::base_of(&c.base.object).to_string();
        // One per sender: while a task of this rule is open for who sent this, the message is tied to it, and makes none.
        let sender = matches!(rule.then.with.get("one-per-sender"), Some(Param::Flag(true))).then(|| c.subject.seen().and_then(|seen| self.sender_named(seen))).flatten().unwrap_or_default();
        let amount = if sender.is_empty() { String::new() } else { c.subject.seen().map(|seen| self.amount_stated(seen)).unwrap_or_default() };
        if !sender.is_empty()
            && let Some((uid, _)) = self.sender_tasks(c.work, &rule.id, &sender).into_iter().find(|(uid, _)| *uid != task_uid(&rule.id, &c.base.object))
        {
            let edge = Edge { from: links::task_uri(&uid), to: object, how: MADE.into() };
            let there = c.work.ties.links.contains(&edge) || c.work.new_ties.contains(&edge);
            let act = Act { act: "task-joined".into(), result: edge.from.clone(), wrote: !there, sender, amount, ..c.base.clone() };
            return Ok(vec![Doing { act, ties: if there { Vec::new() } else { vec![edge] }, ..Doing::default() }]);
        }
        // A route's task converted into a rule keeps the route's identifier: the route on an older
        // device and the rule here write the same task, once.
        let uid = match (rule.origin.split('/').collect::<Vec<_>>().as_slice(), c.subject.seen()) {
            // The route's own name for the message: its bare id, as `routetasks::make` writes it.
            (["project", project, "route", _, "task"], Some(seen)) => routetasks::uid(project, &routetasks::message_of(seen.card()).map(|(name, _)| name).unwrap_or_default()),
            _ => task_uid(&rule.id, &c.base.object),
        };
        let task = links::task_uri(&uid);
        let path = list.dir.join(format!("{uid}.ics"));
        let tied = c.work.ties.links.iter().chain(&c.work.new_ties).any(|e| e.how == MADE && (e.from == task || e.to == task));
        let found = (self.known)(&uid) || path.present() || tied;
        let stamp = self.stamp(c.at);
        let due = asked.unwrap_or_else(|| self.workdays.date_asked(stamp.date(), days));
        let ties = if tied { Vec::new() } else { vec![Edge { from: task.clone(), to: object.clone(), how: MADE.into() }] };
        let mut doing = Doing { act: Act { act: "task".into(), result: task, wrote: !found, list: format!("{}/{}", list.account, list.id), sender, amount, ..c.base.clone() }, ties, ..Doing::default() };
        if !found {
            // Its supplies, the person's own in a list someone shares with them (review-2 S6).
            let supplies = crate::supplies::for_list(&model.supplies, &list, &self.own);
            let edit = crate::tasks::TaskEdit { title, due: due.to_string(), estimate: model.estimate.unwrap_or(0), projects: project.into_iter().collect(), supplies, kind: if confirms { "write".into() } else { String::new() }, ..crate::tasks::TaskEdit::default() };
            // To write to whom the call was with.
            let with = c.subject.item().filter(|_| confirms).map(|i| i.with.iter().map(crate::tasks::contact_line).collect::<Vec<_>>()).unwrap_or_default();
            let text = crate::tasks::new_task(&edit, &uid, &self.zone, &stamp)
                .and_then(|text| if with.is_empty() { Ok(text) } else { crate::tasks::add_lines(&text, &with, &stamp) })
                .and_then(|text| crate::tasks::add_lines(&text, &[format!("{}:{}", routetasks::ORIGIN, crate::lines::escape(&object)), format!("{RULE}:{}", crate::lines::escape(&rule.id))], &stamp))
                .map_err(|e| {
                    c.work.problems.push(e);
                    "rules-refused-write"
                })?;
            doing.act.digest = digest(text.as_bytes());
            if c.mode != Mode::Preview {
                crate::vdir::write_item(&path, &text).map_err(|e| {
                    c.work.problems.push(e);
                    "rules-refused-write"
                })?;
            }
            doing.files.push(FileChange { path, before: None, after: Some(text) });
        }
        Ok(vec![doing])
    }

    /// Tell: a notice to know about the object, as What reaches you allows
    /// (its row, the rule's own, its sender's: `Notice::as_rule`), from
    /// the device that keeps the notices; another device leaves a pending
    /// line, told where the lease moves within the week, and so does a
    /// moment that does not let it come (`moment`); quietly, said and kept
    /// only. Never for mail already here, nor for a code, which its own
    /// notice tells.
    pub(crate) fn tell(&self, c: &mut Call) -> Result<Vec<Doing>, &'static str> {
        let rule = c.rule;
        let tr = c.tr;
        let level = Self::fixed(rule, "level").unwrap_or_else(|| "now".to_string());
        if !declare::LEVELS.iter().any(|l| l.id == level) {
            return Err("rules-problem-value");
        }
        if c.mode == Mode::Asked {
            return Ok(Vec::new());
        }
        // A message holding a code, a sign-in link, a reset: its own notice tells it.
        let Some(shown) = c.subject.shown_title() else { return Err("rules-refused-code-told") };
        if matches!(c.mode, Mode::Arrival | Mode::Retry) && level == "now" && !self.tells_here {
            return Err("rules-refused-elsewhere");
        }
        let title = Self::fixed(rule, "words").map(|w| crate::masking::text(&w)).unwrap_or_else(|| tr.text(if matches!(c.subject, Subject::Item(_)) { "rules-tell-title-item" } else { "rules-tell-title" }, None));
        let object = c.base.object.clone();
        // Its row in What reaches you (design of 11 December 2026, §7.3): a renewal, a notice and an
        // invoice due as the dates were; any other rule's, What your rules tell you.
        let row = if TOLD_AS_DATES.contains(&rule.id.as_str()) { crate::attention::Kind::Dates } else { crate::attention::Kind::Told };
        let notice = (level == "now").then(|| match c.subject {
            Subject::Message(seen) => {
                let card = seen.card();
                let from = card.from_name.clone().filter(|n| !n.trim().is_empty() && seen.proven()).or_else(|| card.from_address.clone()).unwrap_or_default();
                let mut args = crate::i18n::args();
                args.set("from", from);
                args.set("subject", shown.clone());
                let body = tr.text("rules-tell-body", Some(&args));
                let hint = card.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                // Never before its sender's own mail: weighed as the Porch does, nobody when unproven.
                let who = if seen.facts.unproven { crate::reach::Who::Stranger } else { seen.facts.who.unwrap_or(crate::reach::Who::Stranger) };
                let sender = crate::attention::Source::Mail { who, circle: false, always: false, lane: crate::attention::Lane::Usual };
                Notice::new(object.clone(), notice::Kind::Own(row), title.clone(), body).hint(hint.clone()).action(tr.text("notify-open-message", None), notice::Act::Open { address: object.clone(), hint }).of_rule(rule.id.clone(), Some(sender))
            }
            // A task in the background asks for you (TODO 15p): its title, and what asks (its return time
            // come, or someone's words, plain); Go back to it, and Ten more minutes for a return time.
            Subject::Item(item) if item.kind == "task" && c.event == "asks-for-you" => {
                let (body, more) = background_asks(item, &shown, tr);
                let uid = links::id_of(&item.address);
                let heading = if Self::fixed(rule, "words").is_some() { title.clone() } else { shown.clone() };
                let mut said = Notice::new(object.clone(), notice::Kind::Own(row), heading, body).action(tr.text("background-back", None), notice::Act::Verb(format!("{}{uid}", crate::background::VERB_BACK)));
                if more {
                    said = said.action(tr.text("background-more", None), notice::Act::Verb(format!("{}{uid}", crate::background::VERB_MORE)));
                }
                // Open last: a phone's notice keeps it alone (its verbs are the window's).
                said.action(tr.text("notify-open-message", None), notice::Act::Open { address: item.address.clone(), hint: String::new() }).of_rule(rule.id.clone(), None)
            }
            // A client's appointment over (phase 39): when it was, never its title nor the client.
            Subject::Item(item) if c.event == crate::wiring::objects::SESSION => {
                let start = crate::wiring::objects::sessions_of(item).into_iter().find(|(o, _, _)| *o == object).map(|(_, start, _)| start);
                let at = start.and_then(|s| jiff::Timestamp::from_second(s).ok()).map(|t| t.to_zoned(self.zone.clone()));
                let all_day = item.field("all-day").first().is_some_and(|y| y == "yes");
                let time = at.as_ref().filter(|_| !all_day).map(|at| at.strftime("%H:%M").to_string());
                let day = at.as_ref().filter(|at| at.date() != self.now.date()).map(|at| tr.day_in(at.date(), self.now.date()));
                let mut args = crate::i18n::args();
                args.set("when", day.into_iter().chain(time).collect::<Vec<_>>().join(", "));
                let heading = if Self::fixed(rule, "words").is_some() { title.clone() } else { tr.text("rules-tell-session", None) };
                Notice::new(object.clone(), notice::Kind::Own(row), heading, tr.text("rules-tell-session-body", Some(&args))).action(tr.text("notify-open-message", None), notice::Act::Open { address: item.address.clone(), hint: String::new() }).of_rule(rule.id.clone(), None)
            }
            Subject::Item(item) => {
                let mut args = crate::i18n::args();
                args.set("title", shown.clone());
                args.set("event", format!("{}-{}", item.kind, c.event));
                let body = tr.text("rules-tell-body-item", Some(&args));
                Notice::new(object.clone(), notice::Kind::Own(row), title.clone(), body).action(tr.text("notify-open-message", None), notice::Act::Open { address: item.address.clone(), hint: String::new() }).of_rule(rule.id.clone(), None)
            }
        });
        // Not now (a pause, a do-not-disturb): never recorded as told; a pending line waits for the moment.
        if let Some(notice) = &notice
            && matches!(c.mode, Mode::Arrival | Mode::Retry)
            && !(self.moment)(notice)
        {
            return Err("rules-refused-moment");
        }
        Ok(vec![Doing { act: Act { act: "tell".into(), result: level.clone(), wrote: level == "now", ..c.base.clone() }, notice, ..Doing::default() }])
    }

    /// « Proposer des moments » (shared availability, design §8): for an
    /// event, up to three times free for you and the people its cards name
    /// (`together::event_people`, `event_request`, `find`), told once about
    /// that event, as `tell` tells (its level, the moment's word), the times
    /// in its words. It writes nothing: no file, no invitation, no move; the
    /// event's own time is never counted against it. Refused when the event
    /// names nobody but you. Reads every agenda, the cards and your hours:
    /// the engine's pass runs off the window's thread.
    pub(crate) fn propose_times(&self, c: &mut Call) -> Result<Vec<Doing>, &'static str> {
        let rule = c.rule;
        let tr = c.tr;
        let level = Self::fixed(rule, "level").unwrap_or_else(|| "now".to_string());
        if !declare::LEVELS.iter().any(|l| l.id == level) {
            return Err("rules-problem-value");
        }
        if c.mode == Mode::Asked {
            return Ok(Vec::new());
        }
        let Subject::Item(item) = c.subject else { return Err("rules-refused-no-event") };
        if item.kind != "event" || item.start == 0 {
            return Err("rules-refused-no-event");
        }
        let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
        let people = crate::together::event_people(&item.contacts, &persons);
        if people.len() < 2 {
            return Err("rules-refused-nobody-else");
        }
        if matches!(c.mode, Mode::Arrival | Mode::Retry) && level == "now" && !self.tells_here {
            return Err("rules-refused-elsewhere");
        }
        let now = self.now.timestamp().as_second();
        let request = crate::together::event_request(item.start, item.end, now, &self.zone);
        let uid = links::id_of(&item.address);
        let contacts = crate::contacts::all();
        let found = self.times_for(&people, &request, &uid, &persons, &contacts);
        let name = |who: &crate::together::Who| match who {
            crate::together::Who::Person(id) => persons.get(id).map(|p| p.name.clone()).unwrap_or_default(),
            crate::together::Who::Card(uid) => contacts.iter().find(|c| c.uid == *uid).map(|c| c.name.clone()).unwrap_or_default(),
            crate::together::Who::Me => String::new(),
        };
        let at = |t: i64| jiff::Timestamp::from_second(t).map(|t| t.to_zoned(self.zone.clone())).ok();
        let lines: Vec<String> = found
            .times
            .iter()
            .filter_map(|time| {
                let (start, end) = (at(time.start)?, at(time.end)?);
                let mut line = format!("{} {}–{}", tr.day_short(start.date()), start.strftime("%H:%M"), end.strftime("%H:%M"));
                let cannot: Vec<String> = time.cannot.iter().filter_map(|id| crate::together::Who::parse(id)).map(|w| name(&w)).filter(|n| !n.is_empty()).collect();
                if !cannot.is_empty() {
                    let mut args = crate::i18n::args();
                    args.set("who", cannot.join(", "));
                    line = format!("{line} ({})", tr.text("together-cannot", Some(&args)));
                }
                Some(line)
            })
            .collect();
        let mut args = crate::i18n::args();
        args.set("title", item.title.clone());
        let body = if lines.is_empty() {
            args.set("to", at(request.window.1).map(|z| tr.day_short(z.date())).unwrap_or_default());
            tr.text("rules-propose-none", Some(&args))
        } else {
            args.set("times", lines.join(" · "));
            tr.text("rules-propose-times", Some(&args))
        };
        let title = Self::fixed(rule, "words").map(|w| crate::masking::text(&w)).unwrap_or_else(|| tr.text("rules-propose-title", None));
        let object = c.base.object.clone();
        let notice = (level == "now").then(|| {
            Notice::new(object.clone(), notice::Kind::Own(crate::attention::Kind::Told), title, body.clone())
                .action(tr.text("notify-open-message", None), notice::Act::Open { address: item.address.clone(), hint: String::new() })
                .of_rule(rule.id.clone(), None)
        });
        if let Some(notice) = &notice
            && matches!(c.mode, Mode::Arrival | Mode::Retry)
            && !(self.moment)(notice)
        {
            return Err("rules-refused-moment");
        }
        // Nothing written: no Undo to give (`dispatch::put_back` passes an act that wrote nothing).
        Ok(vec![Doing { act: Act { act: "propose-times".into(), result: body, wrote: false, ..c.base.clone() }, notice, ..Doing::default() }])
    }

    /// `propose_times`' reading: your time as the plan's settings keep it, each
    /// other person's from their agendas here (`together::owners`), the
    /// event `ignore` never counted, and the times `together::find` gives.
    fn times_for(&self, people: &[crate::together::Who], request: &crate::together::Request, ignore: &str, persons: &crate::persons::Persons, contacts: &[crate::contacts::Contact]) -> crate::together::Found {
        use crate::together::{self, Who};
        let (from, to) = request.window;
        let all: Vec<crate::agenda::Occurrence> = together::leaving_out(crate::agenda::occurrences(from - 86_400, to + 86_400), &[ignore.to_string()]);
        let collections = crate::vdir::collections(crate::vdir::Kind::Calendars);
        let agendas: Vec<crate::agendas::Agenda> = crate::agendas::all(&self.config).into_iter().map(|a| a.with_persons(persons)).collect();
        let owners = together::owners(&agendas, &crate::agendas::addresses(&collections, &self.config), contacts, persons);
        let read = crate::agendas::last_read(&collections, &self.config);
        let needs = crate::needs::Needs::read(&crate::health::Health::default_path());
        let overrides = crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path());
        let settings = crate::plan::Settings::of_hours(&self.config.day_hours(), crate::areas::TaskAreas::usual())
            .with_needs(&needs, std::collections::BTreeMap::new())
            .with_days(crate::needs::Days::load(&crate::needs::Days::default_path()))
            .with_for_you(&self.config.for_you, &overrides.for_you)
            .with_pins(crate::blocks::Blocks::of(&all, &crate::tasks::all(&self.zone), self.now.timestamp().as_second(), &self.zone));
        let known: Vec<together::Known> = people
            .iter()
            .map(|who| match who {
                Who::Me => together::mine(&settings, &all, (from, to), &self.zone, self.now.date()),
                _ => {
                    let sources: Vec<(String, Option<i64>)> = owners.get(who).cloned().unwrap_or_default().into_iter().map(|p| { let at = read.get(&p).copied().flatten(); (p, at) }).collect();
                    together::theirs(who.clone(), &sources, &all, (from, to))
                }
            })
            .collect();
        let mut work_hours = Vec::new();
        let mut day = jiff::Timestamp::from_second(from).map(|t| t.to_zoned(self.zone.clone()).date()).unwrap_or(self.now.date());
        while day.to_zoned(self.zone.clone()).is_ok_and(|z| z.timestamp().as_second() < to) {
            work_hours.extend(settings.hours_on(day, &self.zone).into_iter().filter(|h| h.2.work).map(|h| (h.0, h.1)));
            let Ok(next) = day.tomorrow() else { break };
            day = next;
        }
        together::find(request, &known, &work_hours, self.now.timestamp().as_second(), &self.zone)
    }

    /// Mark done the tasks the object is for: after a message you sent, those
    /// its draft was tied to, as Send wrote it (`SENT_FOR`: the sent message
    /// `source` of the task); after a task's last step done, that task itself
    /// (`declare::on_itself`, phase 12: a bigger task closes with its last
    /// step); with `refused-payment`, those made for a payment the message's
    /// sender had refused (`refused_payment`); after anything else, the tasks tied to it (`links.toml`). Each
    /// open and in a list you can write, closed once, stamped by the moment
    /// (the last step's own completion for a bigger task, the same on every
    /// device), its Undo opens it again while it is as the rule left it. None
    /// tied: nothing to do (refused, never waiting).
    pub(crate) fn mark_done(&self, c: &mut Call) -> Result<Vec<Doing>, &'static str> {
        let object = crate::wiring::objects::base_of(&c.base.object).to_string();
        // The tasks of a payment its sender had refused (phase 37), rather than those tied to the message.
        let paid = matches!(c.rule.then.with.get("refused-payment"), Some(Param::Flag(true)));
        let tied: Vec<String> = match c.subject.seen() {
            Some(seen) if paid => seen.refused.iter().map(|uid| links::task_uri(uid)).collect(),
            Some(seen) if c.event == "is-sent" => seen.tasks.clone(),
            _ if declare::on_itself(c.subject.kind(), c.event, "task", "mark-done") => vec![object.clone()],
            _ => c.work.tied_of(&object, links::Kind::Task).into_iter().filter(|t| *t != object).collect(),
        };
        let tasks: Vec<String> = tied.iter().map(|t| links::id_of(t)).collect();
        if tasks.is_empty() {
            return Err("rules-refused-no-task");
        }
        let stamp = self.stamp(c.at);
        // Every task checked and closed in memory before any is written: a refusal on one (a list you may
        // only read, open steps) leaves them all as they were, never some written and none recorded.
        let mut planned = Vec::new();
        for uid in tasks {
            let Some((list, path)) = self.task_path(&uid) else {
                continue;
            };
            if list.read_only {
                return Err("rules-refused-read-only");
            }
            let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
            let Some(task) = crate::tasks::task_of_text(&text, &self.zone) else { continue };
            // Health's errand: never a rule's to close (objects.md §2).
            if !matches!(task.status, crate::tasks::Status::NeedsAction | crate::tasks::Status::InProcess) || crate::health::is_errand(&task, &crate::wiring::objects::recorded_errands()) {
                continue;
            }
            // A task with steps still open, or waiting for another, is more than this: left to you.
            if self.open_steps_or_waits(&uid, &task) {
                return Err("rules-refused-open-steps");
            }
            // A routine timed, or a step of it, since the moment, its timer running here or stopped: its turn is
            // being done after it, and that time would be the next one's.
            if task.comes_back() {
                let since = stamp.timestamp().as_second();
                let timed: Vec<String> = crate::timelog::running().filter(|r| r.start > since).map(|r| r.task).into_iter().chain(crate::timelog::sessions().into_iter().filter(|s| s.start > since).map(|s| s.task)).collect();
                if !timed.is_empty() {
                    let tasks = super::kept::every_task(self);
                    let family = crate::turns::family(&tasks, &uid);
                    if timed.iter().any(|t| family.contains(t.as_str())) {
                        return Err("rules-refused-timed");
                    }
                }
            }
            let done = crate::tasks::set_status(&text, crate::tasks::Status::Completed, &self.zone, &stamp).map_err(|_| "rules-refused-write")?;
            planned.push((uid, list, path, text, done, task));
        }
        let mut doings = Vec::new();
        let before = if c.mode == Mode::Preview || planned.is_empty() { Vec::new() } else { super::kept::every_task(self) };
        for (uid, list, path, text, done, was) in planned {
            let mut files = vec![FileChange { path: path.clone(), before: Some(text), after: Some(done.clone()) }];
            if c.mode != Mode::Preview {
                crate::vdir::write_item(&path, &done).map_err(|_| "rules-refused-write")?;
                // Its timer, its turn and its steps, as after any tick.
                let after = crate::turns::after_done(&before, std::slice::from_ref(&uid), &stamp, self.config.tasks.estimate.unwrap_or(30));
                FileChange::joined(&mut files, after.files);
                c.work.timer_stopped |= after.stopped.is_some();
                c.work.unfinished.extend(after.problems);
            }
            // A bigger task closed with its last step says so (`whole-done`), another task tied to the object `closed`.
            // A cooking ended as its meal began says so (`cooked`, preset B.17, phase 25).
            let name = match (declare::on_itself(c.subject.kind(), c.event, "task", "mark-done"), c.event) {
                (true, "meal-starts") => "cooked",
                (true, _) => "whole-done",
                _ if paid => "paid-closed",
                _ => "closed",
            };
            let act = Act { act: name.into(), result: links::task_uri(&uid), wrote: true, list: format!("{}/{}", list.account, list.id), digest: digest(done.as_bytes()), was: if was.comes_back() { super::kept::ended_was(&was, files[0].before.as_deref().unwrap_or_default(), &files[1..], &self.zone) } else { String::new() }, ..c.base.clone() };
            doings.push(Doing { act, files, ..Doing::default() });
        }
        Ok(doings)
    }

    /// A task's file by its UID among this device's lists, and its list:
    /// `<UID>.ics` first, as a rule names what it makes; else the file that
    /// holds that UID, from an index of every task file read once for this
    /// engine (`task_index`), read again for a UID it lacks or a file gone.
    pub(crate) fn task_path(&self, uid: &str) -> Option<(Collection, PathBuf)> {
        let lists = (self.all_lists)();
        let name = format!("{uid}.ics");
        if let Some(found) = lists.iter().find_map(|l| {
            let path = l.dir.join(&name);
            path.present().then(|| (l.clone(), path))
        }) {
            return Some(found);
        }
        if let Some(found) = self.task_index.borrow().as_ref().and_then(|index| index.get(uid)).filter(|(_, path)| path.present()).cloned() {
            return Some(found);
        }
        let mut index: std::collections::BTreeMap<String, (Collection, PathBuf)> = std::collections::BTreeMap::new();
        for list in lists {
            for path in list.items() {
                if let Some(held) = crate::files::read_to_string(&path).ok().and_then(|text| crate::holders::uid_of(&text)) {
                    index.entry(held).or_insert_with(|| (list.clone(), path));
                }
            }
        }
        let found = index.get(uid).cloned();
        *self.task_index.borrow_mut() = Some(index);
        found
    }

    /// Whether a task has a step still open (a task whose PARENT it is) or
    /// waits, for a task or for the end of a delay, in the lists this device has.
    pub(crate) fn open_steps_or_waits(&self, uid: &str, task: &crate::tasks::Task) -> bool {
        let others: Vec<crate::tasks::Task> = (self.all_lists)().iter().flat_map(|l| l.items()).filter_map(|f| crate::files::read_to_string(&f).ok().and_then(|t| crate::tasks::task_of_text(&t, &self.zone))).collect();
        let open = |t: &crate::tasks::Task| matches!(t.status, crate::tasks::Status::NeedsAction | crate::tasks::Status::InProcess);
        let step = others.iter().any(|t| open(t) && t.relations.iter().any(|r| r.kind.eq_ignore_ascii_case("PARENT") && r.uid == uid));
        // Its waits as the plan reads them (`possible::wait_among`): a task still to be done, or a
        // delay still running after one (« two weeks after X », « 1 h 30 after X »), per turn.
        let waits = crate::composed::waits_open_at(&others, task, &self.now);
        step || waits
    }

    /// A tie from the message to another thing, `how`, as an act `act`
    /// (Undo takes that tie apart), found when it is there already.
    fn tie_with(base: Act, work: &Work, to: String, how: &str, act: &str) -> Vec<Doing> {
        let object = base.object.clone();
        let edge = Edge { from: object, to: to.clone(), how: how.into() };
        let there = work.ties.links.contains(&edge) || work.new_ties.contains(&edge);
        vec![Doing { act: Act { act: act.into(), result: to, wrote: !there, ..base }, ties: if there { Vec::new() } else { vec![edge] }, ..Doing::default() }]
    }

    /// Fold a site's notice into its site's row: tied to the site whose mail it
    /// is (`sites::announcing`, by its sender, proven), `how = "for"`; the
    /// Porch shows the newest of a site's notices, counting the others.
    pub(crate) fn tie_to_site(&self, seen: &Seen, base: Act, work: &Work) -> Result<Vec<Doing>, &'static str> {
        let sender = seen.sender().ok_or("rules-refused-no-site")?;
        let sites = crate::sites::sites(&self.config);
        let site = crate::sites::announcing(&sites, &sender).ok_or("rules-refused-no-site")?;
        Ok(Self::tie_with(base, work, links::site_uri(&site.id), SITE_TIE, "site"))
    }

    /// Join a sign-in notice to the code its sender sent just before (within
    /// `CODE_BEFORE`, the same domain, proven): tied to that message, `how =
    /// "joins"`, so that the Porch shows the code alone and the notice on its
    /// card. No such code here: nothing to join (refused, never waiting).
    pub(crate) fn join_code(&self, seen: &Seen, base: Act, arrived: Option<i64>, work: &mut Work) -> Result<Vec<Doing>, &'static str> {
        let domain = seen.sender().and_then(|s| s.rsplit_once('@').map(|(_, d)| d.to_string())).ok_or("rules-refused-no-code")?;
        let at = arrived.or(seen.card().date).ok_or("rules-refused-no-code")?;
        let account = seen.card().account.clone().unwrap_or_default();
        let index = work.index.entry(account.clone()).or_insert_with(|| crate::mailindex::MailIndex::build_ranked(&roots_of_account(&self.mail_roots, Some(&account).filter(|a| !a.is_empty()).map(String::as_str))));
        let mut found: Option<(i64, String)> = None;
        for (_, mail) in index.iter() {
            if mail.date > at || mail.date < at - CODE_BEFORE || !message::domain_matches(mail.address.rsplit_once('@').map_or("", |(_, d)| d), &domain) {
                continue;
            }
            let Some(card) = crate::maildir::read_one(&mail.path) else { continue };
            let Some((_, address)) = routetasks::message_of(&card) else { continue };
            if address == base.object || crate::codes::detect_message(&self.words.codes, &card).is_none() {
                continue;
            }
            // The code's message proven and let in, as the codes' own notice wants it: never a forged one.
            if self.judge(std::slice::from_ref(&mail.path)).first().is_none_or(held) {
                continue;
            }
            if found.as_ref().is_none_or(|(when, _)| mail.date > *when) {
                found = Some((mail.date, address));
            }
        }
        let (_, code) = found.ok_or("rules-refused-no-code")?;
        Ok(Self::tie_with(base, work, code, CODE_TIE, "code"))
    }

    /// Say a delivery report on the message you sent that it reports: tied
    /// to it (`how = "answers"`: the sent message's card lists the report as
    /// answering it), found by the Message-ID the report quotes (its
    /// In-Reply-To, its References, the returned headers). Not here: refused.
    pub(crate) fn tie_to_sent(&self, seen: &Seen, base: Act, work: &mut Work) -> Result<Vec<Doing>, &'static str> {
        // A report nothing proves the sender of could say anything of your mail: never said.
        if !seen.proven() {
            return Err("rules-refused-no-sent");
        }
        let card = seen.card();
        let raw = card.path.as_ref().and_then(|p| crate::files::read(p).ok()).unwrap_or_default();
        let quoted = reported_ids(&raw, card);
        let account = card.account.clone().unwrap_or_default();
        let index = work.index.entry(account.clone()).or_insert_with(|| crate::mailindex::MailIndex::build_ranked(&roots_of_account(&self.mail_roots, Some(&account).filter(|a| !a.is_empty()).map(String::as_str))));
        // Only a message you sent: never the one you were answering, which a report's References name too.
        let yours = |id: &String| index.get(id.as_str()).is_some_and(|mail| self.own.iter().any(|o| o.eq_ignore_ascii_case(mail.address.trim())));
        let sent = quoted.iter().find(|id| yours(id)).ok_or("rules-refused-no-sent")?;
        Ok(Self::tie_with(base, work, links::mail_uri(sent), BOUNCE_TIE, "sent"))
    }

    /// Keep its attachments in Papers: the files the rule names (PDF unless
    /// it says another kind or any; whose name holds its words), each whose
    /// bytes are what its kind says, no larger than `LARGEST_FILE`, never a
    /// program, never a page, an SVG or a document with macros unless its
    /// "name" names it; each read by the antivirus first: one refused keeps
    /// none of the message's and the rule never keeps them since, and a
    /// paper of those bytes kept elsewhere unchecked is taken out; without
    /// an antivirus, kept with the mark `unchecked`. Each kept once, under a
    /// name carrying its digest, by a paper id from the rule, the message
    /// and its digest; a file kept as a paper already (by a rule, by hand)
    /// gets the tie instead, and is read by the antivirus if it never was.
    /// The message itself is never changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn papers(&self, rule: &Rule, seen: &Seen, base: Act, arrived: Option<i64>, mode: Mode, work: &mut Work, tr: &Translator) -> Result<Vec<Doing>, &'static str> {
        let places = self.places.as_ref().ok_or("rules-refused-no-papers")?;
        let card = seen.card();
        let raw = card.path.as_ref().and_then(|p| crate::files::read(p).ok()).ok_or("rules-refused-no-attachment")?;
        let wanted = Self::fixed(rule, "type").unwrap_or_else(|| "pdf".to_string());
        let named = Self::fixed(rule, "name").map(|n| crate::rules::fold(&n)).filter(|n| !n.is_empty());
        let names_it = |name: &str| named.as_ref().is_some_and(|n| crate::rules::fold(name).contains(n.as_str()));
        let extension = |name: &str| name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let files: Vec<(String, Vec<u8>)> = attachments(&raw)
            .into_iter()
            .filter(|(name, _, _)| !links::is_program(name) && !links::is_phone_program(name))
            .filter(|(name, _, _)| named.is_none() || names_it(name))
            .filter(|(name, _, bytes)| names_it(name) || (!NAMED_ONLY.contains(&extension(name).as_str()) && !bytes.trim_ascii_start().starts_with(b"<")))
            .filter(|(name, mime, bytes)| {
                let kind = crate::rules::attachment_kind(name, mime);
                (wanted == "any" || kind == wanted) && content_agrees(kind, bytes)
            })
            .map(|(name, _, bytes)| (name, bytes))
            .collect();
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let files: Vec<(String, Vec<u8>)> = files.into_iter().filter(|(_, bytes)| bytes.len() <= LARGEST_FILE).collect();
        if files.is_empty() {
            return Err("rules-refused-too-large");
        }
        let message = base.object.clone();
        let made_tie = |paper: &str| Edge { from: links::paper_uri(paper), to: message.clone(), how: MADE.into() };
        let mut wallet = crate::papers::Wallet::load_at(places).map_err(|e| {
            work.problems.push(e);
            "rules-refused-no-papers"
        })?;
        let mut doings = Vec::new();
        // Each file: kept already (and whether it was ever read by an antivirus), or new.
        let mut found: Vec<(String, Vec<u8>, String, Option<String>)> = Vec::new();
        for (name, bytes) in files {
            let sum = digest(&bytes);
            let id = paper_id(&rule.id, &message, &sum);
            let kept = wallet.get(&id).map(|p| p.id.clone()).or_else(|| self.paper_with(&wallet, &sum, bytes.len() as u64, work));
            found.push((name, bytes, sum, kept));
        }
        if mode == Mode::Preview {
            for (_, _, sum, kept) in found {
                let id = kept.clone().unwrap_or_else(|| paper_id(&rule.id, &message, &sum));
                doings.push(Doing { act: Act { act: "paper".into(), result: links::paper_uri(&id), wrote: kept.is_none(), digest: sum, ..base.clone() }, ..Doing::default() });
            }
            return Ok(doings);
        }
        // Every file read by the antivirus before any is kept, but those kept
        // already and read by one: one refused keeps the message's files out,
        // for good, and takes out a paper of its bytes kept unchecked elsewhere.
        let folder = self.scratch.join(base.object.chars().filter(char::is_ascii_alphanumeric).take(24).collect::<String>());
        let mut scratch: Vec<PathBuf> = Vec::new();
        let clear = |paths: &[PathBuf]| {
            for path in paths {
                let _ = crate::filelock::remove_wiping(path);
            }
        };
        let mut unchecked: Vec<bool> = Vec::new();
        for (name, bytes, sum, kept) in &found {
            let read_before = kept.as_ref().is_some_and(|id| wallet.get(id).is_some_and(|p| !p.unchecked));
            if read_before {
                unchecked.push(false);
                continue;
            }
            if !self.can_scan {
                unchecked.push(true);
                continue;
            }
            let file = folder.join(kept_name(name, sum));
            if let Err(e) = crate::files::create_dir_all(&folder).and_then(|()| crate::files::write(&file, bytes)) {
                work.problems.push(format!("{}: {e}", file.display()));
                clear(&scratch);
                return Err("rules-refused-write");
            }
            scratch.push(file.clone());
            match (self.scan)(&file) {
                Scanned::Clean => unchecked.push(false),
                Scanned::NoAntivirus | Scanned::Unanswered(_) => unchecked.push(true),
                Scanned::Infected(_) => {
                    clear(&scratch);
                    // Its bytes kept unchecked as a paper elsewhere: taken out, on every device.
                    for (_, _, _, kept) in &found {
                        if let Some(id) = kept.as_ref().filter(|id| wallet.get(id).is_some_and(|p| p.unchecked)) {
                            work.taken_out.extend(take_out(places, &self.place, id).ok().flatten());
                            work.papers = None;
                        }
                    }
                    work.records.push(Act { act: "paper".into(), undone: true, ..base.clone() });
                    return Err("rules-refused-infected");
                }
            }
        }
        let movement = self.movement_of(places, &message);
        let person = Self::fixed(rule, "for").filter(|p| p.as_str() != crate::persons::ME);
        let stamp = self.stamp(arrived);
        // What this pass keeps: taken out again when a copy fails, so that the act waits whole.
        let mut kept_now: Vec<String> = Vec::new();
        let mut failed = false;
        for ((name, bytes, sum, kept), unchecked) in found.iter().zip(unchecked) {
            if let Some(id) = kept {
                // Kept already: tied to this message; read clean here now, its mark taken off.
                if !unchecked && wallet.get(id).is_some_and(|p| p.unchecked) {
                    let id = id.clone();
                    let _ = crate::papers::Wallet::change_at(places, |w| {
                        if let Some(mut paper) = w.get(&id).cloned() {
                            paper.unchecked = false;
                            w.put(paper);
                        }
                    });
                    work.records.push(mark_off(&id, base.at));
                }
                let tie = made_tie(id);
                let there = work.ties.links.contains(&tie) || work.new_ties.contains(&tie);
                doings.push(Doing { act: Act { act: "paper".into(), result: links::paper_uri(id), wrote: false, digest: sum.clone(), ..base.clone() }, ties: if there { Vec::new() } else { vec![tie] }, ..Doing::default() });
                continue;
            }
            let id = paper_id(&rule.id, &message, sum);
            let title = self.paper_title(rule, seen, name, arrived, tr);
            let kind = Self::fixed(rule, "kind").map(|k| crate::papers::Kind::of(&k)).or_else(|| crate::papers::Kind::guess(&self.words, name)).or_else(|| Self::shown_subject(seen).and_then(|s| crate::papers::Kind::guess(&self.words, &s))).unwrap_or_default();
            let file = folder.join(kept_name(name, sum));
            if !file.present()
                && let Err(e) = crate::files::create_dir_all(&folder).and_then(|()| crate::files::write(&file, bytes))
            {
                work.problems.push(format!("{}: {e}", file.display()));
                failed = true;
                break;
            }
            scratch.push(file.clone());
            let kept = keep_named(&wallet, &file, name, sum).and_then(|path| {
                let holder = person.as_ref().map(|p| {
                    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
                    crate::persons::holder_text(&persons, std::slice::from_ref(p), &[], "")
                });
                let paper = crate::papers::Paper { id: id.clone(), kind, title, file: path, holder: holder.unwrap_or_default(), added: Some(stamp.date()), unchecked, ..crate::papers::Paper::default() };
                crate::papers::Wallet::change_at(places, |w| w.put(paper))
            });
            if let Err(e) = kept {
                work.problems.push(e);
                failed = true;
                break;
            }
            kept_now.push(id.clone());
            if let Ok(again) = crate::papers::Wallet::load_at(places) {
                wallet = again;
            }
            let mut ties = vec![made_tie(&id)];
            if let Some(movement) = &movement {
                ties.push(Edge { from: links::paper_uri(&id), to: links::movement_uri(movement), how: "link".into() });
            }
            doings.push(Doing { act: Act { act: "paper".into(), result: links::paper_uri(&id), wrote: true, digest: sum.clone(), unchecked, ..base.clone() }, ties, ..Doing::default() });
        }
        clear(&scratch);
        let _ = crate::files::remove_dir(&folder);
        work.papers = None;
        if failed {
            // Nothing of a message kept by halves: what this pass kept goes out again, and the act waits.
            for id in &kept_now {
                if let Err(e) = remove_paper(places, id) {
                    work.problems.push(e);
                }
            }
            return Err("rules-refused-write");
        }
        if let Some(person) = &person {
            let path = self.place.ties.clone();
            for id in &kept_now {
                let _ = LocalLinks::change(&path, |local| crate::persons::tie_paper(local, id, std::slice::from_ref(person)));
            }
        }
        Ok(doings)
    }

    /// The papers kept unchecked whose file is here, read by this device's
    /// antivirus once a run (none asked where none can be): clean, their
    /// mark taken off; refused, taken out of the wallet with their file, on
    /// every device (the wallet and the papers' folder travel). Their
    /// titles, to say once.
    pub fn scan_unchecked(&self) -> Vec<String> {
        if !self.can_scan {
            return Vec::new();
        }
        let Some(places) = self.places.as_ref() else { return Vec::new() };
        let Ok(wallet) = crate::papers::Wallet::load_at(places) else { return Vec::new() };
        let (mut out, mut off) = (Vec::new(), Vec::new());
        for paper in wallet.papers.iter().filter(|p| p.unchecked) {
            let Some(file) = wallet.file_path(paper) else { continue };
            let Ok(meta) = crate::files::metadata(&file) else { continue };
            if !meta.present_file() {
                continue;
            }
            let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
            let key = (places.records.clone(), paper.id.clone(), format!("{} {changed}", meta.len()));
            {
                let Ok(mut asked) = SCANNED.lock() else { continue };
                if asked.contains(&key) {
                    continue;
                }
                asked.push(key);
            }
            match (self.scan)(&file) {
                Scanned::Clean => {
                    let id = paper.id.clone();
                    let _ = crate::papers::Wallet::change_at(places, |w| {
                        if let Some(mut paper) = w.get(&id).cloned() {
                            paper.unchecked = false;
                            w.put(paper);
                        }
                    });
                    off.push(mark_off(&paper.id, self.now.timestamp().as_millisecond()));
                }
                Scanned::Infected(_) => out.extend(take_out(places, &self.place, &paper.id).ok().flatten()),
                Scanned::NoAntivirus | Scanned::Unanswered(_) => {}
            }
        }
        let _ = acts::append(&self.place.log(), &off);
        out
    }

    /// The mark "not checked by an antivirus" put back on the papers a rule
    /// kept unchecked (`Act::unchecked`) whose mark is gone though no
    /// antivirus read them: a device still on 0.1.0 rewrote the wallet, and
    /// knows no such mark. Put back while the paper's file is the very one
    /// the rule kept (its digest); never once a `mark-off` line says an
    /// antivirus read it clean, or that its file was replaced (written here
    /// the first time that is seen). Their ids.
    pub fn restore_marks(&self) -> Vec<String> {
        let kept: Vec<&Act> = self.acts.all.iter().filter(|a| matches!(a.act.as_str(), "paper" | "paper-kept") && a.wrote && a.unchecked && !a.digest.is_empty()).collect();
        if kept.is_empty() {
            return Vec::new();
        }
        let Some(places) = self.places.as_ref() else { return Vec::new() };
        let Ok(wallet) = crate::papers::Wallet::load_at(places) else { return Vec::new() };
        let gone: std::collections::HashSet<&str> = self.acts.all.iter().filter(|a| a.act == acts::MARK_OFF).map(|a| a.result.as_str()).collect();
        let (mut back, mut off): (Vec<String>, Vec<Act>) = (Vec::new(), Vec::new());
        for act in kept {
            let id = links::id_of(&act.result);
            if gone.contains(act.result.as_str()) || back.contains(&id) {
                continue;
            }
            let Some(paper) = wallet.get(&id).filter(|p| !p.unchecked) else { continue };
            let Some(bytes) = wallet.file_path(paper).and_then(|file| crate::files::read(file).ok()) else { continue };
            if digest(&bytes) == act.digest {
                back.push(id);
            } else {
                // Another file now (yours): the mark is never put back on it.
                off.push(mark_off(&id, self.now.timestamp().as_millisecond()));
            }
        }
        if !back.is_empty() {
            let _ = crate::papers::Wallet::change_at(places, |w| {
                for id in &back {
                    if let Some(mut paper) = w.get(id).cloned() {
                        paper.unchecked = true;
                        w.put(paper);
                    }
                }
            });
        }
        let _ = acts::append(&self.place.log(), &off);
        back
    }

    /// The paper whose file holds these bytes (its digest), among those kept here.
    pub(crate) fn paper_with(&self, wallet: &crate::papers::Wallet, sum: &str, size: u64, work: &mut Work) -> Option<String> {
        let files = work.papers.get_or_insert_with(|| wallet.papers.iter().filter_map(|p| wallet.file_path(p).map(|path| (p.id.clone(), crate::files::metadata(&path).map_or(0, |m| m.len()), path))).collect());
        files.iter().filter(|(_, len, _)| *len == size).find(|(_, _, path)| crate::files::read(path).is_ok_and(|bytes| digest(&bytes) == sum)).map(|(id, _, _)| id.clone())
    }

    /// The movement the money reader joined this message to, when it did.
    fn movement_of(&self, places: &Places, message: &str) -> Option<String> {
        let store = crate::movements::Store::load(&places.records).ok()?;
        store.links.iter().find(|l| l.source == message).map(|l| l.movement.clone())
    }

    /// A paper's title: the rule's pattern with its inserts ({sender}: the
    /// sender's card's name, else the name it gives, else its address;
    /// {month}: the month and year it came; {year}; {subject}, nothing for a
    /// message holding a code; {file}: the file's name without its
    /// extension); without one, as "Keep in papers" guesses it, from the
    /// file's name. The numbers a mask hides, hidden.
    fn paper_title(&self, rule: &Rule, seen: &Seen, name: &str, arrived: Option<i64>, tr: &Translator) -> String {
        let card = seen.card();
        let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ")).unwrap_or_default();
        let subject = Self::shown_subject(seen).unwrap_or_default();
        let Some(pattern) = Self::fixed(rule, "title") else {
            return crate::masking::text(if stem.trim().is_empty() { &subject } else { &stem });
        };
        let sender = seen
            .cards
            .first()
            .and_then(|uid| self.senders.contacts.find(uid))
            .and_then(|i| self.senders.contacts.card(i))
            .map(|c| c.name.clone())
            .filter(|n| !n.trim().is_empty())
            .or_else(|| card.from_name.clone().filter(|n| !n.trim().is_empty() && seen.proven()))
            .or_else(|| card.from_address.clone())
            .unwrap_or_default();
        let day = self.stamp(arrived).date();
        let filled = pattern.replace("{sender}", sender.trim()).replace("{month}", &tr.month_year(day)).replace("{year}", &day.year().to_string()).replace("{subject}", subject.trim()).replace("{file}", stem.trim());
        let filled = filled.split_whitespace().collect::<Vec<_>>().join(" ");
        crate::masking::text(if filled.is_empty() { &stem } else { &filled })
    }
}

impl Outcome {
    /// Another pass's outcome added to this one.
    fn absorb(&mut self, other: Outcome) {
        self.done.extend(other.done);
        self.notices.extend(other.notices);
        self.refused.extend(other.refused);
        self.taken_out.extend(other.taken_out);
        self.timer_stopped |= other.timer_stopped;
        self.unfinished.extend(other.unfinished);
        for problem in other.problems {
            if !self.problems.contains(&problem) {
                self.problems.push(problem);
            }
        }
    }
}

/// A paper taken out of the wallet with its file (no other paper naming
/// it), on every device: its title. The act that made it, if a rule did,
/// stays recorded; a line says why it went.
fn take_out(places: &Places, place: &Place, id: &str) -> Result<Option<String>, String> {
    let title = remove_paper(places, id)?;
    if title.is_some() {
        acts::append(&place.log(), &[Act { at: jiff::Timestamp::now().as_millisecond(), object: links::paper_uri(id), act: "paper".into(), result: links::paper_uri(id), refused: "rules-refused-infected".into(), ..Act::default() }])?;
    }
    Ok(title)
}

/// The line that says a paper's mark "not checked" came off for good: an
/// antivirus read it clean, or its file was replaced.
fn mark_off(id: &str, at: i64) -> Act {
    Act { at, object: links::paper_uri(id), act: acts::MARK_OFF.into(), result: links::paper_uri(id), ..Act::default() }
}

/// A paper out of the wallet, its file deleted unless another paper names
/// it: its title, none when it was not there.
fn remove_paper(places: &Places, id: &str) -> Result<Option<String>, String> {
    let wallet = crate::papers::Wallet::load_at(places)?;
    let Some(paper) = wallet.get(id).cloned() else { return Ok(None) };
    let file = wallet.file_path(&paper);
    let shared = wallet.papers.iter().any(|p| p.id != id && p.file == paper.file);
    crate::papers::Wallet::change_at(places, |w| w.remove(id))?;
    if let Some(file) = file.filter(|f| f.present() && !shared) {
        crate::filelock::remove_wiping(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(Some(paper.title))
}

/// A message's attachments: each one's name (as a folder takes it), its
/// type as the message says it, its bytes.
pub fn attachments(raw: &[u8]) -> Vec<(String, String, Vec<u8>)> {
    let Some(message) = mail_parser::MessageParser::default().parse(raw) else { return Vec::new() };
    let mut out = Vec::new();
    for (index, part) in message.attachments().enumerate() {
        use mail_parser::MimeHeaders;
        let mime = part.content_type().map(|t| format!("{}/{}", t.ctype(), t.subtype().unwrap_or_default()).to_ascii_lowercase()).unwrap_or_default();
        let Some((name, bytes)) = crate::reading::attachment_from(raw, u32::try_from(index).unwrap_or(u32::MAX)) else { continue };
        out.push((name, mime, bytes));
    }
    out
}

/// A file copied into the papers' folder under its name carrying its digest
/// (`kept_name`), or found there already with the same bytes (another device
/// kept it, the folder came with the sharing); else under a free name. Its
/// path as the list names it.
pub(crate) fn keep_named(wallet: &crate::papers::Wallet, file: &Path, name: &str, sum: &str) -> Result<String, String> {
    let named = kept_name(name, sum);
    let there = wallet.docs.folder.join(&named);
    if crate::files::read(&there).is_ok_and(|bytes| digest(&bytes) == sum) {
        return Ok(wallet.docs.named(&there));
    }
    // Always a copy: a source that lies in the papers' folder already (a letter's scan kept there, a
    // download placed there) stays its own, and Undo of the paper never takes it away.
    wallet.copy_file(file, &named)
}

/// The messages of the last `days` days in the mail index, one copy each,
/// for "also the last 30 days" and the preview.
pub fn recent_files(index: &crate::mailindex::MailIndex, now: i64, days: u32) -> Vec<PathBuf> {
    let since = now - i64::from(days) * 86_400;
    index.iter().map(|(_, mail)| mail).chain(index.without_id().map(|(_, mail)| mail)).filter(|mail| mail.date >= since).map(|mail| mail.path.clone()).collect()
}

/// A task's file by its UID: in the list the act names, else in any list
/// (moved since); named by its UID or not (`task_in`).
pub(crate) fn task_file(uid: &str, list: &str, find_list: &dyn Fn(&str) -> Option<Collection>, all_lists: &dyn Fn() -> Vec<Collection>) -> Option<PathBuf> {
    find_list(list).and_then(|l| task_in(vec![l], uid)).or_else(|| task_in(all_lists(), uid)).map(|(_, path)| path)
}

/// A task's file by its UID among `lists`, and its list: `<UID>.ics`, as a
/// rule names the tasks it makes, else the file that holds that UID. A task
/// made in the window or by an agent (`tasks::new_path`), moved to another
/// list, or brought by a server (its own file name) is named otherwise: a
/// rule that looked for `<UID>.ics` alone never found it, and acted on
/// nothing (CI run 49281764248: a bigger task an agent made never closed
/// with its last step).
pub(crate) fn task_in(lists: Vec<Collection>, uid: &str) -> Option<(Collection, PathBuf)> {
    let name = format!("{uid}.ics");
    if let Some(found) = lists.iter().find_map(|l| {
        let path = l.dir.join(&name);
        path.present().then(|| (l.clone(), path))
    }) {
        return Some(found);
    }
    lists.into_iter().find_map(|l| {
        let path = l.items().into_iter().find(|p| crate::files::read_to_string(p).ok().and_then(|text| crate::holders::uid_of(&text)).as_deref() == Some(uid))?;
        Some((l, path))
    })
}

/// The acts whose change lives in a file that travels by itself (CalDAV,
/// CardDAV, the notes' folder): put back on the device where Undo is
/// pressed, never a second time by the device that wrote it (`undo`).
pub const TRAVELS: &[&str] = &["done", "waiting", "closed", "whole-done", "prepared", "unprepared", "prepared-again", "way-kept", "ended", "unblocked", "followed", "dated", "tagged", "aside", "listed", "shifted", "categorised", "grouped", "note-tag", "note-tie", "paper-for", "letter-project", "letter-done", "letter-sent", "project-waits", "planned", "same", "placed", "contract-made", "skipped", "freed", "billing-filled", "hours-found", "office-card", "office-tied", "office-placed", "hours-followed", "place-renewed", "bring-listed", "status-set", "cooked", "firm", "unfirm", "pay-planned", "pay-followed", "pay-unplanned", "paid-closed"];

/// An act put back while it is as the rule left it (`put_back`), and the
/// rule never does it again for that object either way. Put back (or gone
/// already), the line says `back` with its result: every device that wrote
/// that same result takes its own copy back (`Engine::take_back`), and this
/// device's `taken` line follows. Changed since, it stays everywhere, as
/// after "not for this one". `find_list` finds a task's list by
/// "account/id"; a task moved since is looked for in every list
/// (`crate::tasks::lists`).
pub fn undo(act: &Act, place: &Place, places: Option<&Places>, find_list: &dyn Fn(&str) -> Option<Collection>, now_ms: i64) -> Result<Undone, String> {
    let put = dispatch::put_back(act, &Undoing { place, places, find_list, all_lists: &crate::tasks::lists, now_ms })?;
    let mark = Act { at: now_ms, rule: act.rule.clone(), object: act.object.clone(), result: act.result.clone(), ..Act::default() };
    // A task a call closed, opened again here, travels as the task itself (CalDAV): no other
    // device opens it a second time (two writes of one task, a conflict on its server). The same
    // for every change a rule made inside a file that travels by itself (a task's date, tag, list or
    // status, an appointment moved or its category, a card's group, a note's header).
    let back = put && !TRAVELS.contains(&act.act.as_str());
    let mut lines = vec![Act { undone: true, back, ..mark.clone() }];
    if back {
        lines.push(Act { taken: true, ..mark });
    }
    acts::append(&place.log(), &lines)?;
    Ok(Undone { put_back: put })
}

/// "Not for this one": the rule never acts on that object again, on any
/// device; what it made stays where it is.
pub fn not_for_this_one(rule: &str, object: &str, place: &Place, now_ms: i64) -> Result<(), String> {
    acts::append(&place.log(), &[Act { at: now_ms, rule: rule.to_string(), object: object.to_string(), undone: true, ..Act::default() }])
}

/// What a task in the background that asks for you says (`Engine::tell`,
/// TODO 15p), from what its reader marked (`objects::in_background`):
/// someone's words, plain, when they asked last, else "{title}: 15 min have
/// passed."; and whether Ten more minutes is offered (for a return time).
/// Their words are someone else's: one line, codes and links hidden.
pub fn background_asks(item: &crate::wiring::objects::Item, title: &str, tr: &Translator) -> (String, bool) {
    if let Some(words) = item.memo.get("asks").filter(|w| !w.trim().is_empty()) {
        return (crate::masking::text(&crate::background::one_line(words)), false);
    }
    let mut args = crate::i18n::args();
    args.set("title", title.to_string());
    args.set("minutes", item.memo.get("away").and_then(|m| m.parse::<i64>().ok()).unwrap_or(0));
    (tr.text("background-called-back", Some(&args)), true)
}
