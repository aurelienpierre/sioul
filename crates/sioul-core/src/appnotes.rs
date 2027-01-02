// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Other apps' notifications on a phone (docs/android.md, "Notifications from
//! other apps"; research: docs/research/android-chats.md, 7 and 8). Android
//! hands Sioul's listener every notification the person lets it see;
//! Sioul decides, notification by notification, whether it comes now or
//! waits, and Android holds it (it is snoozed: Android brings it back at its
//! time, whole, with its own tap and actions; Sioul never cancels one).
//!
//! Two kinds, decided per notification, not per app:
//! - **between people**: SMS, chats, mail, a missed call. Who wrote, as far
//!   as the app says it (a number, an address, a contact of the phone's
//!   address book, else a name), then what reaches you when (the matrix of
//!   `attention`, its Messages rows; a mail app's, its Mail rows; a missed
//!   call, its Calls rows). A group is judged as the conversation, on its
//!   own row, never by a member's name; "always through" goes by
//!   conversation, which the app identifies, never by a name, which anyone
//!   can take (research 9.3); the blocked never, whatever a conversation says.
//! - **from an automaton**: everything else (shops, news, social networks,
//!   a browser's sites). Gathered: it comes at the next of the times set for
//!   that, `[reminders] gathered` (three a day unless set otherwise, as the
//!   sites' notifications on a computer), never while you sleep, pause or
//!   take free time.
//!
//! When each kind may come is the matrix of what reaches you's to say
//! (`attention`: its people's rows, the rows of automatons and of the apps
//! you set to come at once); the times above are its usual values.
//!
//! Never held: calls, alarms, what runs (music, a call in progress, a
//! download), the reminders you set, Sioul's own; codes and sign-ins or
//! payments to approve (`codes::detect` on the notification's words, the
//! approval phrases below, and Android 15's redaction, which says the
//! phone's own assistant judged it a code).
//!
//! What is kept, on the phone alone and never shared: the person's choices
//! (`Choices`, `app-notes.toml` in the configuration), and what Sioul held,
//! by a hash of Android's key, with the apps' and conversations' names it
//! saw in the last weeks, so that the person can choose for them (`Ledger`,
//! `app-notes-seen.toml` in the state); the channels of other apps Sioul made
//! silent itself, with what each was, to give it back (`Silenced`,
//! `app-notes-channels.toml` in the state). Never what a notification says.
//!
//! The sound (docs/android.md; docs/research/android-holding.md): Android
//! starts a notification's sound before Sioul sees it, and stops it once
//! Sioul holds it (the snooze's `cancelNotificationLocked` clears it); from
//! Android 13 QPR1, a held one rings again when it comes back. What Sioul gathers comes back in a
//! quiet window (`Held::quiet`, AppNotes.java); linked to one of your
//! devices (a companion-device association), Sioul makes the gathered apps'
//! channels silent itself (`channels_plan`), and gives each back when the
//! app is no longer gathered or you ask.

use crate::areas::Area;
use crate::attention::{self, Attention, Event, Level, Source};
use crate::i18n::Translator;
use crate::quiet::Mode;
use crate::reach::{Channel, Who};
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Sioul's own package: its notifications are never touched.
pub const OWN: &str = "com.aurelienpierre.sioul";
/// A gathered time still counts this long after it (seconds): what arrives
/// in the very minute of a gathering comes with it.
pub const GRACE: i64 = 60;
/// How far ahead a moment is looked for (days).
pub const HORIZON_DAYS: i64 = 8;
/// Held with no moment found in the coming days (a pause, which lasts until
/// you come back): asked again this late (seconds). Sioul brings it back
/// sooner when what moves its time changes (the pause ends: `review`).
pub const RECHECK: i64 = 6 * 3600;
/// Do-not-disturb's switch or a focus session without a known end: asked again this soon.
pub const GATE_RECHECK: i64 = 30 * 60;
/// Held for good (a blocked sender, a conversation set to never): looked at again weekly.
pub const FOR_GOOD: i64 = 7 * 86_400;
/// Held again on its return for less than this (seconds)…
pub const AGAIN_SHORT: i64 = 5 * 60;
/// …this many times in a row, it is let through rather than held again and
/// again: the times worked out disagree with the time it is. A long hold (a
/// pause, the night) is no such loop and never counts.
pub const AGAIN_MAX: u32 = 3;
/// A gathered notification brought back this long after its gathering
/// (seconds) still comes with it (`Decision::on_time`): Sioul's own alarm
/// opens the quiet window a little after a gathering when one of Sioul's own
/// reminders rings then, and Android's own timer, a few minutes after the
/// gathering, is the safety net when Sioul's alarm never comes
/// (AppNotes.java, `QuietWindow.SAFETY_MS`).
pub const LATE: i64 = 15 * 60;
/// Apps and sites seen are forgotten this long after (seconds), unless chosen for.
const SEEN_KEPT: i64 = 30 * 86_400;
/// Conversations seen, the same.
const TALK_KEPT: i64 = 7 * 86_400;
/// At most so many conversations kept seen.
const TALKS_MAX: usize = 60;
/// What came back is said on the Porch this long after.
const BACK_SAID: i64 = 2 * 3600;

// ---------------------------------------------------------------- what Java hands

/// A person as an app names them in its notification (`android.app.Person`),
/// with what the phone's address book says of them when Java could ask it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// The app's own key for them.
    pub key: String,
    /// "tel:+33…", "mailto:…", a contact's lookup address, or nothing.
    pub uri: String,
    /// The phone's address book: the numbers and addresses of the contact
    /// its lookup address names.
    pub numbers: Vec<String>,
    pub emails: Vec<String>,
    /// The phone's address book again: those of the one contact with this
    /// name, when the app gave a name alone. Counted only for an app that
    /// names people as the address book does (`Sender::Named::book`).
    pub by_name: Vec<String>,
    pub emails_by_name: Vec<String>,
    pub bot: bool,
}

/// One message of a conversation (`Notification.MessagingStyle`); no sender: the person themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Message {
    pub sender: Option<Person>,
    pub text: String,
    /// When it was sent (ms, `MessagingStyle.Message.getTimestamp`, as Java
    /// hands it with each message); 0 unsaid.
    pub at: i64,
}

/// A notification as the listener hands it (AppNotes.java): what Android
/// says of it, its words included. Read in memory to decide, never kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Posted {
    /// Android's key: the same notification updated keeps it.
    pub key: String,
    pub package: String,
    /// The app's name as the phone shows it.
    pub app: String,
    /// Its app's channel (a conversation's parent, when Android gave the conversation one of its own).
    pub channel: String,
    pub channel_name: String,
    /// The channel Android ranked it on, whose importance `importance` is: a
    /// conversation's own, once Android gave it one; else `channel`. "" when
    /// Java says nothing of it.
    pub ranked_channel: String,
    /// It sounded or vibrated as it came (`Ranking.getLastAudiblyAlertedMillis`).
    pub alerted: bool,
    /// Its importance (`Ranking.getImportance`): under 3, its channel makes
    /// no sound (made silent); unknown, under 0.
    #[serde(default = "unknown_importance")]
    pub importance: i32,
    /// Android's own do-not-disturb held it (no sound, no banner).
    pub intercepted: bool,
    /// `Notification.category`: "msg", "email", "call", "promo"…
    pub category: String,
    pub tag: String,
    pub group: String,
    /// A group's summary: Android takes it with its last child.
    pub summary: bool,
    /// Ongoing, a foreground service's, or not clearable: never touched.
    pub ongoing: bool,
    /// A full-screen intent: a call ringing, an alarm.
    pub full_screen: bool,
    /// "android.app.Notification$MessagingStyle", "…$BigTextStyle"…
    pub template: String,
    pub title: String,
    pub text: String,
    pub sub: String,
    pub big: String,
    pub lines: Vec<String>,
    /// The conversation's title (a group's name, `<server> #<channel>`).
    pub conversation: String,
    pub group_conversation: bool,
    /// Android counts it as a conversation (`Ranking.isConversation`).
    pub is_conversation: bool,
    /// The conversation's shortcut.
    pub shortcut: String,
    pub messages: Vec<Message>,
    /// The person themselves, as the conversation names them (`EXTRA_MESSAGING_PERSON`).
    pub user: Option<Person>,
    /// `EXTRA_PEOPLE_LIST`, and the older `EXTRA_PEOPLE` as people with a URI only.
    pub people: Vec<Person>,
    /// The phone's own assistant judged it sensitive (a code), and Android
    /// gave Sioul a redacted copy (Android 15).
    pub redacted: bool,
    /// The phone's default SMS app.
    pub sms_app: bool,
    /// Sioul may read the phone's address book (Android's `READ_CONTACTS`),
    /// so that Java asked it of the person who wrote (a contact's link, a
    /// `tel:` number, a `mailto:` address, a name): a number or an address it
    /// found nowhere is a stranger's. Absent (an older listener), it could not:
    /// nobody can tell then, and the sender is judged as a contact (`who_of`,
    /// held apps phase 1, A1).
    pub contacts: bool,
}

fn unknown_importance() -> i32 {
    -1
}

// ---------------------------------------------------------------- what it is

/// Who wrote, as the notification identifies them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// Numbers and addresses: from the app (tel:, mailto:) or from the phone's
    /// address book. `contact`: the phone's address book has them, so they
    /// are someone you know (neutral) even when Sioul's address books do not.
    /// `asked`: the phone's address book could be asked (`Posted::contacts`):
    /// without it, a number none of Sioul's lists knows says nothing of who
    /// wrote, and is no stranger's (held apps phase 1, A1).
    Known { numbers: Vec<String>, emails: Vec<String>, contact: bool, asked: bool },
    /// A name only. `book`: the app names people as the phone's address book
    /// does (SMS apps, WhatsApp): a name that says who; else a name anyone
    /// can take, which may only hold more (`named`).
    Named { name: String, book: bool },
    /// Nobody named.
    Unknown,
}

/// A conversation, as the app identifies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// Hashed, the app's own id within (its shortcut, else its title): `talk_key`.
    pub key: String,
    /// As the app titles it: a group's name, `<server> #<channel>`, a person's name.
    pub title: String,
    pub group: bool,
    /// Its key came from the one who wrote last (no shortcut, no conversation
    /// title): it names a person, not a conversation; two groups where the
    /// same person wrote last share it (`replies::check` refuses a group's
    /// reply so keyed).
    pub by_writer: bool,
}

/// Between people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    pub via: Channel,
    pub sender: Sender,
    pub conversation: Option<Conversation>,
    /// The address it came to (a mail app's sub-text), for that address's area.
    pub to: String,
    /// That address is one of your accounts' whose area you did not say
    /// (`attention::Event::unsaid`): work's hours, but none closed for your
    /// safe senders. Set by the window's listener, which reads the accounts.
    pub to_unsaid: bool,
    /// An SMS: a sender named only and found in no address book is a
    /// business's sender id ("AMELI"), an automaton.
    pub sms: bool,
}

/// What a notification is, for whether it may come now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Never held: calls, alarms, what runs, the reminders you set, Sioul's own.
    Untouched,
    /// A code, a sign-in or a payment to approve: at once, whatever the time.
    Code,
    /// The app or the site set to come at once.
    AtOnce,
    People(Talk),
    /// From an automaton: the app, or a site in a browser (its host).
    Automaton { site: String },
}

/// Categories never held: what runs or shows a state, what the person set.
const UNTOUCHED: &[&str] = &[
    "call", "alarm", "navigation", "transport", "stopwatch", "location_sharing", "sys", "service", "progress", "status", "err", "car_emergency",
    "car_warning", "car_information", "workout", "reminder", "event",
];

/// Apps that name people as the phone's address book does: their names say who.
const BOOK_APPS: &[&str] = &["com.whatsapp", "com.whatsapp.w4b"];

/// SMS apps, besides the phone's default one (`Posted::sms_app`); the ones
/// the listener's second look reads (`AppNotes.looksAt`, asked once).
pub const SMS_APPS: &[&str] = &[
    "com.google.android.apps.messaging", "com.android.messaging", "com.android.mms", "com.samsung.android.messaging", "org.fossify.messages",
    "com.simplemobiletools.smsmessenger", "com.moez.QKSMS", "dev.octoshrimpy.quik", "foundation.e.message",
];

/// Mail apps: their notifications are mail, judged on the Mail row.
const MAIL_APPS: &[&str] = &[
    "ch.protonmail.android", "com.google.android.gm", "com.fsck.k9", "net.thunderbird.android", "net.thunderbird.android.beta", "eu.faircode.email",
    "com.microsoft.office.outlook", "foundation.e.mail", "de.tutao.tutanota", "org.kman.AquaMail", "com.samsung.android.email.provider",
    "com.yahoo.mobile.client.android.mail", "me.proton.android.mail",
];

/// Firefox's browsers post every site's notification on this one channel, the site in the sub-text.
const FIREFOX_SITES: &str = "mozac.feature.webnotifications.generic.channel";

/// Whether a notification hands over a code or asks for an approval now:
/// a code as mail gives one (`codes::detect`); words asking for an approval
/// (a sign-in, a payment, an identity to confirm); "is this you?" beside what
/// it is about (a friend's "is this you on the photo?" is none); a channel
/// named for codes or sign-ins (Proton Mail's "login" channel). Read folded
/// (case and accents aside), as whole words (`words::Approvals`).
pub fn is_code(p: &Posted, words: &crate::words::Words) -> bool {
    if p.redacted {
        return true;
    }
    let body = words_of(p);
    if crate::codes::detect(&words.codes, subject_of(p), &body).is_some() {
        return true;
    }
    let folded: Vec<char> = crate::text::fold(&format!("{}\n{body}", p.title)).into_iter().map(|c| if c == '\n' { ' ' } else { c }).collect();
    let said = |phrases: &[String]| phrases.iter().any(|phrase| crate::text::find_word(&folded, phrase, 0).is_some());
    let approvals = &words.approvals;
    if said(&approvals.phrases) || (said(&approvals.asks) && said(&approvals.asked_about)) {
        return true;
    }
    let channel: Vec<char> = crate::text::fold(&format!("{} {}", p.channel.replace(['_', '.'], " "), p.channel_name));
    approvals.channels.iter().any(|word| crate::text::find_word(&channel, word, 0).is_some())
}

/// The newest message of someone else in a conversation's notification, by
/// its place among `Posted::messages`: the one with the greatest time and,
/// of the same time, the last; when their times say nothing (none given, or
/// all the same) and there are several, the first and the last, since an
/// app may list them either way (Android asks for the oldest first). Empty
/// for a notification without messages, or whose messages are all the
/// person's own.
pub fn newest_from_others(p: &Posted) -> Vec<usize> {
    let others: Vec<usize> = p.messages.iter().enumerate().filter(|(_, m)| m.sender.as_ref().is_some_and(|s| !is_user(p, s))).map(|(i, _)| i).collect();
    let (Some(&first), Some(&last)) = (others.first(), others.last()) else { return Vec::new() };
    let timed = others.iter().any(|&i| p.messages[i].at != p.messages[first].at);
    if !timed && first != last {
        return vec![first, last];
    }
    others.into_iter().max_by_key(|&i| (p.messages[i].at, i)).into_iter().collect()
}

/// What a notification says, its title aside, as `is_code` reads it with the
/// title: a conversation's newest message of someone else alone, its earlier
/// ones, still unread, saying nothing of it (a promotion before a code, a
/// code before a payment's notice, an older code before a newer one: review
/// of 25 November 2026, should-fix 2); else its text, its expanded text, its
/// sub-text and its lines, one per line.
fn words_of(p: &Posted) -> String {
    let newest = newest_from_others(p);
    if !newest.is_empty() {
        return newest.iter().map(|&i| p.messages[i].text.as_str()).collect::<Vec<_>>().join("\n");
    }
    let mut body = vec![p.text.as_str(), p.big.as_str(), p.sub.as_str()];
    body.extend(p.lines.iter().map(String::as_str));
    body.extend(p.messages.iter().map(|m| m.text.as_str()));
    body.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

/// The code a notification hands over, as `is_code` reads it
/// (`codes::detect`); none for an approval, a channel named for codes or a
/// copy Android redacted, which say a code came without giving it.
pub fn code_of(p: &Posted, words: &crate::words::Words) -> Option<crate::codes::OneTimeCode> {
    if p.redacted {
        return None;
    }
    crate::codes::detect(&words.codes, subject_of(p), &words_of(p))
}

/// The code one message's own words hand over, read as `is_code` reads the
/// newest (`subject_of` its subject): an earlier message of a conversation
/// that holds one never leaves the phone in its words
/// (`phonemsgs::messages_of`), and keeps its notification let through while
/// its code lasts (sioul-app's `decide_at`).
pub fn code_in_message(p: &Posted, text: &str, words: &crate::words::Words) -> Option<crate::codes::OneTimeCode> {
    crate::codes::detect(&words.codes, subject_of(p), text)
}

/// The codes of a conversation's earlier messages of someone else (all but
/// its newest, `newest_from_others`), each with its message's time (ms, 0
/// unsaid): what keeps its notification let through while one lasts.
pub fn earlier_codes(p: &Posted, words: &crate::words::Words) -> Vec<(i64, crate::codes::OneTimeCode)> {
    let newest = newest_from_others(p);
    p.messages
        .iter()
        .enumerate()
        .filter(|(i, m)| !newest.contains(i) && m.sender.as_ref().is_some_and(|s| !is_user(p, s)))
        .filter_map(|(_, m)| code_in_message(p, &m.text, words).map(|code| (m.at, code)))
        .collect()
}

/// Whether a notification is a texting app's: the phone's SMS app, or one of
/// the texting apps Sioul knows (`SMS_APPS`).
pub fn texting(p: &Posted) -> bool {
    p.sms_app || SMS_APPS.contains(&p.package.as_str())
}

/// What a notification gives the detector as its subject: its title; but a
/// texting app's title that is only a number (a short number, a phone
/// number) names who wrote, never a code (`36123` taken for the code beside
/// "ce code").
fn subject_of(p: &Posted) -> &str {
    let title = p.title.trim();
    if texting(p) && (short_code(title) || number_in(title).is_some()) { "" } else { p.title.as_str() }
}

/// A browser's site the notification is from, as its host: Chromium's
/// browsers name it in the tag ("p#https://site#…", "n#…"), the channel
/// ("web:https://site;…") and the group ("Web:site"); Firefox's in the
/// sub-text, on their one channel for sites (research 8.1).
pub fn site_of(p: &Posted) -> Option<String> {
    let tagged = p.tag.strip_prefix("p#").or_else(|| p.tag.strip_prefix("n#")).and_then(|rest| rest.split('#').next());
    let channel = p.channel.strip_prefix("web:").and_then(|rest| rest.split(';').next());
    let grouped = p.group.strip_prefix("Web:");
    let firefox = (p.channel == FIREFOX_SITES).then_some(p.sub.as_str());
    [tagged, channel, grouped, firefox].into_iter().flatten().map(host_of).find(|h| !h.is_empty())
}

/// `https://Mail.Example.org:443/inbox` → `mail.example.org`; `""` when it is no host.
fn host_of(origin: &str) -> String {
    let rest = origin.trim().split_once("://").map_or(origin.trim(), |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = host.split(':').next().unwrap_or("").trim_end_matches('.').to_lowercase();
    let fine = host.contains('.') && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-');
    if fine { host } else { String::new() }
}

/// A phone number as written in a notification: digits, at least seven (a
/// short code has six at most), with spaces, dots, dashes, brackets and a
/// leading "+" allowed ("+262 6 39 98 01 01").
pub fn number_in(text: &str) -> Option<String> {
    let text = text.trim().trim_start_matches('\u{202a}').trim_end_matches('\u{202c}').trim();
    let fine = !text.is_empty() && text.chars().enumerate().all(|(i, c)| c.is_ascii_digit() || " .-()/\u{a0}\u{202f}".contains(c) || (c == '+' && i == 0));
    let digits = text.chars().filter(char::is_ascii_digit).count();
    (fine && digits >= 7).then(|| text.to_string())
}

/// A short code an SMS comes from ("38015", "36179"): a business's, an automaton.
fn short_code(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.len() <= 6 && text.chars().all(|c| c.is_ascii_digit())
}

/// An e-mail address as an app writes a sender: "alice@example.org", "Alice <alice@example.org>".
fn address_in(text: &str) -> Option<String> {
    let text = text.trim();
    let inner = text.rsplit_once('<').and_then(|(_, rest)| rest.split_once('>')).map_or(text, |(a, _)| a).trim();
    let (local, domain) = inner.split_once('@')?;
    let fine = !local.is_empty() && domain.contains('.') && !inner.contains(char::is_whitespace);
    fine.then(|| inner.to_lowercase())
}

/// What a person is, as the app identifies them: their numbers and
/// addresses (the app's URI, the phone's address book), else their name.
/// `asked`: the phone's address book could be asked (`Posted::contacts`).
fn sender_of(person: &Person, book: bool, asked: bool) -> Sender {
    let mut numbers = person.numbers.clone();
    let mut emails = person.emails.clone();
    if book && person.uri.trim().is_empty() {
        numbers.extend(person.by_name.iter().cloned());
        emails.extend(person.emails_by_name.iter().cloned());
    }
    let contact = !numbers.is_empty() || !emails.is_empty();
    let uri = person.uri.trim();
    if let Some(number) = uri.strip_prefix("tel:") {
        numbers.insert(0, percent_decoded(number));
    } else if let Some(address) = uri.strip_prefix("mailto:") {
        emails.insert(0, percent_decoded(address).to_lowercase());
    }
    numbers.retain(|n| !n.trim().is_empty());
    emails.retain(|e| !e.trim().is_empty());
    if !numbers.is_empty() || !emails.is_empty() {
        return Sender::Known { numbers, emails, contact, asked };
    }
    // An app's name for someone may be their number or their address itself.
    if let Some(number) = number_in(&person.name) {
        return Sender::Known { numbers: vec![number], emails: Vec::new(), contact: false, asked };
    }
    if let Some(address) = address_in(&person.name) {
        return Sender::Known { numbers: Vec::new(), emails: vec![address], contact: false, asked };
    }
    let name = one_line(&person.name);
    if name.is_empty() { Sender::Unknown } else { Sender::Named { name, book } }
}

/// "%2B262639980101" → "+262639980101": what a URI keeps encoded.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// A name on one line: an app's words never break Sioul's.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A notification's key as the ledger keeps it: hashed, Android's own key
/// naming the app and its tags (a site, a chat's id).
pub fn key_hash(key: &str) -> String {
    format!("{:016x}", fnv(key))
}

/// A conversation's key: the app and its own id for it, hashed.
pub fn talk_key(package: &str, id: &str) -> String {
    format!("{:016x}", fnv(&format!("{package}\u{1f}{id}")))
}

/// The conversation a notification belongs to: its shortcut, else its
/// title (a group), else, for a conversation between two, the one who
/// writes; for an SMS app's plain notification, its title (the address
/// book's name, or the number).
fn conversation_of(p: &Posted, sender: Option<&Person>, sms: bool) -> Option<Conversation> {
    // A group as the app says it, or as its messages show it: two people or more write in it, the person aside.
    let mut writers: Vec<String> = p.messages.iter().filter_map(|m| m.sender.as_ref()).filter(|s| !is_user(p, s)).map(|s| if s.key.trim().is_empty() { one_line(&s.name) } else { s.key.trim().to_string() }).filter(|w| !w.is_empty()).collect();
    writers.sort();
    writers.dedup();
    let group = p.group_conversation || writers.len() >= 2;
    let title = [p.conversation.as_str(), sender.map_or("", |s| s.name.as_str()), p.title.as_str()].into_iter().map(one_line).find(|t| !t.is_empty()).unwrap_or_default();
    let from = sender.map_or("", |s| if s.key.trim().is_empty() { s.name.trim() } else { s.key.trim() });
    let plain = if sms { p.title.trim() } else { "" };
    let id = [p.shortcut.trim(), p.conversation.trim(), from, plain].into_iter().find(|i| !i.is_empty())?;
    let by_writer = p.shortcut.trim().is_empty() && p.conversation.trim().is_empty() && !from.is_empty();
    Some(Conversation { key: talk_key(&p.package, id), title, group, by_writer })
}

/// Whether a message's sender is the person themselves, as the conversation
/// names them (some apps name them rather than leave the sender out).
fn is_user(p: &Posted, sender: &Person) -> bool {
    p.user.as_ref().is_some_and(|user| {
        let (key, name) = (user.key.trim(), one_line(&user.name));
        (!key.is_empty() && key == sender.key.trim()) || (!name.is_empty() && name == one_line(&sender.name))
    })
}

/// What a notification is (`Kind`), as its app and Android say it, and as
/// the person chose for its app and site (`Choices`).
pub fn classify(p: &Posted, choices: &Choices, words: &crate::words::Words) -> Kind {
    if untouched(p) {
        return Kind::Untouched;
    }
    if is_code(p, words) {
        return Kind::Code;
    }
    beside_its_words(p, choices, false)
}

/// What a notification is with what it says left aside, codes and
/// approvals, a copy Android redacted included: who wrote it, its app, its
/// site; a texting app's short number read as the number it is (never an
/// automaton's text here), so that your lists can judge it. What a code, or a
/// short number's text, from someone you blocked is read as, so that it is
/// held as their every text is, whatever it says (the owner's yes of 26
/// November 2026 to the codes' choice 4; the review of 28 November 2026, F2:
/// a short number named by its digits alone, as /e/OS's Message names it).
pub fn classify_sender(p: &Posted, choices: &Choices) -> Kind {
    if untouched(p) { Kind::Untouched } else { beside_its_words(p, choices, true) }
}

/// Never held: Sioul's own, what runs or rings, a group's summary, the
/// categories of `UNTOUCHED`.
fn untouched(p: &Posted) -> bool {
    p.package == OWN || p.ongoing || p.full_screen || p.summary || UNTOUCHED.contains(&p.category.as_str())
}

/// `classify` once neither untouched nor a code: its app's and its site's
/// kind, else who wrote; a texting app's short number an automaton's, or,
/// `short_as_number`, a person's message from that number.
fn beside_its_words(p: &Posted, choices: &Choices, short_as_number: bool) -> Kind {
    let app = choices.app(&p.package);
    if app.kind == AppKind::AtOnce {
        return Kind::AtOnce;
    }
    let site = site_of(p);
    if let Some(site) = &site
        && choices.site.get(site).is_some_and(|s| s.at_once)
    {
        return Kind::AtOnce;
    }
    let automaton = Kind::Automaton { site: site.clone().unwrap_or_default() };
    if app.kind == AppKind::Automaton || (app.kind == AppKind::Usual && site.is_some()) {
        return automaton;
    }
    let mail = MAIL_APPS.contains(&p.package.as_str()) || p.category == "email";
    let sms = p.sms_app || SMS_APPS.contains(&p.package.as_str());
    let via = if matches!(p.category.as_str(), "missed_call" | "voicemail") {
        Channel::Calls
    } else if mail {
        Channel::Mail
    } else {
        Channel::Messages
    };
    let styled = p.template.ends_with("$MessagingStyle") || !p.messages.is_empty() || p.is_conversation || !p.shortcut.trim().is_empty();
    let identified = p.people.iter().any(|person| person.uri.starts_with("tel:") || person.uri.starts_with("mailto:"));
    let between = app.kind == AppKind::People || via != Channel::Messages || styled || identified || sms || p.category == "msg";
    let advert = matches!(p.category.as_str(), "promo" | "social" | "recommendation");
    if !between || (advert && app.kind != AppKind::People) {
        return automaton;
    }
    // SMS apps and the phone's own (a missed call) name people as the address book does.
    let book = sms || via == Channel::Calls || BOOK_APPS.contains(&p.package.as_str());
    // Who wrote: the last message's sender, else the people named, else the title.
    let last = p.messages.iter().rev().find_map(|m| m.sender.as_ref().filter(|s| !is_user(p, s)));
    let person = last.or_else(|| p.people.first());
    // A machine that says it is one (a bank's assistant, a bot in a chat).
    if person.is_some_and(|s| s.bot) && app.kind != AppKind::People {
        return automaton;
    }
    let sender = match person {
        Some(person) => sender_of(person, book, p.contacts),
        None => {
            let title = one_line(&p.title);
            if sms && short_code(&title) && !short_as_number {
                return automaton;
            }
            sender_of(&Person { name: title, ..Person::default() }, book, p.contacts)
        }
    };
    let sender = match sender {
        Sender::Named { name, .. } if sms && short_code(&name) => {
            if !short_as_number {
                return automaton;
            }
            Sender::Known { numbers: vec![name], emails: Vec::new(), contact: false, asked: p.contacts }
        }
        other => other,
    };
    let to = if via == Channel::Mail { address_in(&p.sub).unwrap_or_default() } else { String::new() };
    let conversation = if via == Channel::Messages { conversation_of(p, person, sms) } else { None };
    Kind::People(Talk { via, sender, conversation, to, to_unsaid: false, sms })
}

/// Who wrote, from what the address books and lists say of a name
/// (`found`: none when no card has it): an app that names people as the
/// phone's address book does is taken at its word; a name anyone can take
/// may only hold more (restricted and blocked kept), and otherwise says
/// nothing of who wrote: none, which `decide` judges as a contact's
/// (`unidentified_as`), never as one of your people nor a safe sender, and
/// never as a stranger (held apps phase 1, A1).
pub fn named(found: Option<Who>, book: bool) -> Option<Who> {
    match found {
        Some(who) if book => Some(who),
        Some(who @ (Who::Restricted | Who::Blocked)) => Some(who),
        _ => None,
    }
}

/// How a sender Sioul cannot tell is judged (held apps phase 1, A1): a
/// stranger is someone whose number or address Sioul could read and whom no
/// address book knows; nobody named, a name anyone can take, a number the
/// phone's address book could not be asked about, is judged as a contact's
/// message (`Who::Neutral`): at once when you are awake, held while you
/// sleep, pause or take Free time. A missed call keeps the call screening's
/// reading, a stranger's: calls are not touched.
pub fn unidentified_as(via: Channel) -> Who {
    if via == Channel::Calls { Who::Stranger } else { Who::Neutral }
}

/// Whether a person's message comes from someone Sioul could not tell, and
/// is judged as a contact's (`unidentified_as`): nobody of your lists nor of
/// your address books knows them and nothing proves they are a stranger.
/// Never a missed call, nor a text named only, gathered as a business's.
/// For the log and the tab, which say it without a name.
pub fn unidentified(kind: &Kind, who: Option<Who>) -> bool {
    matches!(kind, Kind::People(talk) if who.is_none() && talk.via != Channel::Calls && !(talk.sms && matches!(talk.sender, Sender::Named { .. })))
}

// ---------------------------------------------------------------- the person's choices

/// What an app is, as the person says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppKind {
    /// Notification by notification: between people, or from an automaton.
    #[default]
    Usual,
    /// Messages between people, all of them.
    People,
    /// An automaton's: gathered, all of them.
    Automaton,
    /// At once, as Sioul's own notifications come.
    AtOnce,
}

impl AppKind {
    pub const ALL: [AppKind; 4] = [AppKind::Usual, AppKind::People, AppKind::Automaton, AppKind::AtOnce];

    pub fn id(self) -> &'static str {
        match self {
            AppKind::Usual => "usual",
            AppKind::People => "people",
            AppKind::Automaton => "automaton",
            AppKind::AtOnce => "at-once",
        }
    }

    pub fn read(id: &str) -> Option<AppKind> {
        AppKind::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// When a conversation comes, as the person says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Through {
    /// As who writes says: a group, as people you do not know.
    #[default]
    Usual,
    /// At once, whatever the time: sleep, pauses and do-not-disturb included.
    Always,
    /// With the automatons' notifications, at the gathered times.
    Gathered,
    /// Held for good.
    Never,
}

impl Through {
    pub const ALL: [Through; 4] = [Through::Usual, Through::Always, Through::Gathered, Through::Never];

    pub fn id(self) -> &'static str {
        match self {
            Through::Usual => "usual",
            Through::Always => "always",
            Through::Gathered => "gathered",
            Through::Never => "never",
        }
    }

    pub fn read(id: &str) -> Option<Through> {
        Through::ALL.into_iter().find(|t| t.id() == id)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppChoice {
    #[serde(default)]
    pub kind: AppKind,
    /// What the app is for: its automaton's notifications then come only in
    /// that area's times, and its messages from anyone but your safe people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// Its name, as last seen.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Its sound given back ("Give its sound back"): Sioul never makes its
    /// channels silent itself, gathered or not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_sound: bool,
    /// Its channels, by id, you asked Sioul to make silent itself ("Make it
    /// silent", linked to your computer), whatever the app is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<String>,
}

impl AppChoice {
    /// Whether it says nothing but the usual: then not kept.
    pub fn is_usual(&self) -> bool {
        self.kind == AppKind::Usual && self.area.is_none() && !self.keep_sound && self.silent.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkChoice {
    #[serde(default)]
    pub through: Through,
    /// Its title and its app's name, to show it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteChoice {
    #[serde(default)]
    pub at_once: bool,
}

/// The person's choices, this phone's own (`$XDG_CONFIG_HOME/sioul/app-notes.toml`):
/// never shared, like what the listener sees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    /// Holding at all; off, everything comes as the apps send it.
    #[serde(default = "yes")]
    pub hold: bool,
    /// Hold people's messages too, by who writes and when (held apps phase
    /// 1, A2); `hold` stays the master switch. Off, a message between people
    /// comes at once, but from the blocked, a conversation set to gathered or
    /// never, and a conversation, a person or an app with times of their own
    /// (`route`). None until worked out, once (`work_out_people`): on where
    /// anything was ever chosen for other apps on this phone, off where
    /// nothing was; written then, so that a phone set up by its person keeps
    /// what it does and a new one holds no one's message by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<bool>,
    /// By the app's package.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app: BTreeMap<String, AppChoice>,
    /// By the conversation's key (`talk_key`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conversation: BTreeMap<String, TalkChoice>,
    /// By the site's host.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub site: BTreeMap<String, SiteChoice>,
    /// Sioul makes the gathered apps' channels silent itself, once Android
    /// links it to one of your devices ("Let Sioul make them silent");
    /// off, it gives back every sound it took, then lets the link go.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silence: bool,
    /// You pressed Stop: every sound Sioul took is to be given back, which the
    /// listener finishes whenever it is bound and linked, a restart between;
    /// the tab says so until nothing is left, then that it is done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// A line of Sioul's own in the phone's shade while it holds anything
    /// that will come back (held apps phase 1, B1: `held_line`), without a
    /// sound, with Show now; on unless turned off, so only `false` is written.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shade: bool,
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

impl Default for Choices {
    fn default() -> Choices {
        Choices { hold: true, people: None, app: BTreeMap::new(), conversation: BTreeMap::new(), site: BTreeMap::new(), silence: false, stopped: false, shade: true }
    }
}

impl Choices {
    pub fn default_path() -> PathBuf {
        crate::config::config_dir().join("app-notes.toml")
    }

    /// As kept; what does not read is no choice at all (everything as usual).
    pub fn load(path: &Path) -> Choices {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// As kept; none when missing; one that does not read is an error, never
    /// the usual choices: what acts on other apps' channels must not read a
    /// broken file as "off" and give every sound back.
    pub fn read(path: &Path) -> Result<Choices, String> {
        match crate::files::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Choices::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        // Never over a file that does not read: what it holds would be lost (the audit of 24 December 2026).
        crate::filelock::writable_over::<Choices>(path, crate::filelock::Form::Toml)?;
        self.household_held(path)?;
        write_whole(path, &toml::to_string(self).map_err(|e| e.to_string())?)
    }

    /// An app's area newly saying « Ménage », refused until the settings
    /// beside this file are in format 6 (`areas::household_held`): a Sioul of
    /// before reads an app's area strictly, and would lose every app's choice.
    /// An app that already said it keeps it.
    fn household_held(&self, path: &Path) -> Result<(), String> {
        let saying = |c: &Choices| c.app.iter().filter(|(_, a)| a.area.is_some_and(|a| a.household)).map(|(p, _)| p.clone()).collect::<Vec<_>>();
        let new = saying(self);
        if new.is_empty() {
            return Ok(());
        }
        let had = saying(&Choices::load(path));
        let format = crate::config::format_at(&path.with_file_name("config.toml"));
        match new.iter().find(|p| !had.contains(p)) {
            Some(package) => crate::areas::household_held("household", format).map_err(|e| format!("{}: {package}: {e}", path.display())),
            None => Ok(()),
        }
    }

    pub fn app(&self, package: &str) -> AppChoice {
        self.app.get(package).cloned().unwrap_or_default()
    }

    pub fn through(&self, conversation: &str) -> Through {
        self.conversation.get(conversation).map_or(Through::Usual, |c| c.through)
    }

    /// Whether people's messages are held by who writes and when: holding on,
    /// and `people` on; unset, as before this switch (held), until the app
    /// works it out at its first read and writes it (`work_out_people`).
    pub fn holds_people(&self) -> bool {
        self.hold && self.people != Some(false)
    }

    /// Whether anything was ever chosen for other apps on this phone (held
    /// apps phase 1, A2): an app, a conversation or a site here, or an app's
    /// or a conversation's own row by time in `[attention]`. A person's own
    /// row is no choice for other apps: it is set from their card, for every
    /// device.
    pub fn chose_for_apps(&self, attention: &Attention) -> bool {
        !self.app.is_empty() || !self.conversation.is_empty() || !self.site.is_empty() || attention.sources().keys().any(|id| id.starts_with(attention::APP_ROW) || id.starts_with(attention::CONVERSATION_ROW))
    }

    /// `people` worked out when unset: on where anything was ever chosen for
    /// other apps on this phone (`chose_for_apps`), off otherwise. Whether it
    /// was worked out now, to be written.
    pub fn work_out_people(&mut self, attention: &Attention) -> bool {
        if self.people.is_some() {
            return false;
        }
        self.people = Some(self.chose_for_apps(attention));
        true
    }
}

/// Written whole under another name, then renamed: never half a file.
fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    let temporary = path.with_extension(format!("toml.{}", std::process::id()));
    crate::files::write(&temporary, text).map_err(fail)?;
    crate::files::rename(&temporary, path).map_err(fail)
}

// ---------------------------------------------------------------- when

/// What time it is at any moment (`reach::Clock`, through `Live`): sleep, a
/// pause, free time, the hours, as they stand now.
pub trait TimeSource {
    fn mode(&self, at: &Zoned) -> Mode;
    /// Where what time it is changes between `from` and `until`: each
    /// frame's start, in order, after `from`.
    fn starts(&self, from: &Zoned, until: &Zoned) -> Vec<Zoned>;
}

/// The clock as it stands now (`reach::Clock`): what a decision asks of it.
#[derive(Debug, Clone)]
pub struct Live {
    pub clock: crate::reach::Clock,
}

impl TimeSource for Live {
    fn mode(&self, at: &Zoned) -> Mode {
        self.clock.mode(at)
    }

    fn starts(&self, from: &Zoned, until: &Zoned) -> Vec<Zoned> {
        let stamp = from.timestamp().as_second();
        self.clock.frames(from, until).into_iter().filter(|f| f.start > stamp).filter_map(|f| jiff::Timestamp::from_second(f.start).ok()).map(|t| t.to_zoned(from.time_zone().clone())).collect()
    }
}

/// Do-not-disturb's switch or a focus session, holding now: a layer of the
/// matrix (as usual, only Always through's messages come, docs/attention.md).
pub struct Gate {
    /// When it ends, when known (Unix seconds); else asked again in half an hour.
    pub until: Option<i64>,
}

/// What a decision asks of the moment.
pub struct Ask<'a> {
    pub now: &'a Zoned,
    pub clock: &'a dyn TimeSource,
    /// What reaches you when (`attention`, `[attention]`).
    pub attention: &'a Attention,
    /// The gathered times, "09:00" (`[reminders] gathered`).
    pub gathered: &'a [String],
    /// What the app (or the address a mail came to) is for, when said.
    pub area: Option<Area>,
    pub gate: Option<Gate>,
    /// One of today's slots of time for you then (`attention::Slots`): a layer of the matrix.
    pub slot_at: &'a dyn Fn(&Zoned) -> bool,
    /// Free time's "Nothing at all", for this Free time.
    pub nothing: bool,
    /// Where things change that the clock does not know (Unix seconds): the
    /// ends of slots of time for you, of do-not-disturb's switch.
    pub also: &'a [i64],
    /// The notification's own rows in the matrix, its conversation's then its
    /// app's (`attention::source_rows`): read over its usual row when set.
    pub sources: &'a [String],
    /// Reachable until then (Unix seconds; part 3 of "What reaches you"):
    /// while it lasts, everyone not blocked comes at once (`attention::Now::reachable`).
    pub reachable: Option<i64>,
    /// "Let everything through" until then (Unix seconds; `i64::MAX` until
    /// you stop it; docs/do-not-disturb.md, "Let everything through"): while
    /// it lasts, every notification comes at once, the automatons' too, but
    /// what you hold for good (a blocked sender, a conversation set to never).
    pub through: Option<i64>,
    /// Android silences this notification now (its ranking does not match
    /// the interruption filter: Sioul's mode or yours): a text whose cell says
    /// ◑ comes then, without a sound, and waits otherwise (`attention::Now::silenced`).
    pub silenced: bool,
    /// The sender's card is one of your people's (`porch::Judged::circle`):
    /// their message reads the row Your people, when they are judged safe
    /// (`attention::Person::of`). For `decide` and `cause`; a held one is
    /// worked out again by what it was held with (`Held::circle`).
    pub circle: bool,
}

impl Ask<'_> {
    fn stamp(&self) -> i64 {
        self.now.timestamp().as_second()
    }

    /// Reachable holds now (`reachable`).
    fn reachable_now(&self) -> bool {
        self.reachable.is_some_and(|until| self.stamp() < until) || self.through_now()
    }

    /// "Let everything through" holds now (`through`).
    pub fn through_now(&self) -> bool {
        self.through.is_some_and(|until| self.stamp() < until)
    }

    /// Do-not-disturb's switch or a focus session holding at `at`.
    fn gated(&self, at: &Zoned) -> bool {
        self.gate.as_ref().is_some_and(|g| at.timestamp().as_second() < g.until.unwrap_or(self.stamp() + GATE_RECHECK))
    }

    /// The moments after now where what may come can change: where what
    /// time it is changes, the ends the clock does not know, the end of
    /// do-not-disturb (or when to ask again, without one), in order.
    fn moments(&self) -> Vec<Zoned> {
        let stamp = self.stamp();
        let Ok(until) = self.now.checked_add(jiff::Span::new().hours(HORIZON_DAYS * 24)) else { return Vec::new() };
        let mut moments = self.clock.starts(self.now, &until);
        let gate_end = self.gate.as_ref().map(|g| g.until.unwrap_or(stamp + GATE_RECHECK));
        for second in self.also.iter().copied().chain(gate_end).chain(self.reachable).filter(|s| *s > stamp && *s < until.timestamp().as_second()) {
            if let Ok(t) = jiff::Timestamp::from_second(second) {
                moments.push(t.to_zoned(self.now.time_zone().clone()));
            }
        }
        moments.sort_by_key(Zoned::timestamp);
        moments.dedup_by_key(|z| z.timestamp());
        moments
    }

    /// The moment at `at` as the matrix reads it: what time it is then, a
    /// slot of time for you, do-not-disturb, Free time's "Nothing at all".
    fn moment(&self, at: &Zoned, mode: &Mode) -> attention::Now {
        let mut now = attention::Now::of(mode).layers((self.slot_at)(at), self.gated(at));
        now.nothing = self.nothing && mode.free();
        now.reachable = self.reachable.is_some_and(|until| at.timestamp().as_second() < until);
        // Known for this moment alone: ahead, what the filter will be is not known.
        now.silenced = self.silenced && at.timestamp().as_second() <= self.stamp();
        now
    }

    /// What the matrix says of a kind at `at`.
    fn level(&self, kind: attention::Kind, at: &Zoned, mode: &Mode) -> Level {
        self.attention.level(attention::Row::Own(kind), &self.moment(at, mode))
    }

    /// Whether the app is for that time on this phone (its area against the
    /// phone's cell then, `Mode::brings`), or says nothing of it. While
    /// Reachable lasts at `at`, the phone keeps nothing back: the hours
    /// alone, before any device step (review of phase 2, N5).
    fn area_fits(&self, at: &Zoned, mode: &Mode) -> bool {
        let reachable = self.reachable.is_some_and(|until| at.timestamp().as_second() < until);
        self.area.is_none_or(|a| if reachable { crate::areas::in_view(a, mode.time, mode.week) } else { mode.brings(a) })
    }
}

/// Why a notification comes now or waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Never held: calls, alarms, what runs, the reminders you set.
    Untouched,
    /// A code, a sign-in or a payment to approve.
    Code,
    /// As you chose for this app or conversation at this time (its own row in the matrix).
    Times,
    /// Holding is off.
    Off,
    /// The app or the site comes at once.
    AtOnce,
    /// Someone who may reach you now.
    Allowed,
    /// A conversation let through always.
    Always,
    /// Someone who may not reach you now: until they may.
    Waiting,
    /// From an automaton: at the next gathered time.
    Gathered,
    /// Held for good: blocked, or a conversation set to never.
    Never,
    /// Held again and again within minutes on its return: let through.
    Again,
    /// A conversation you answered from a computer in the last twenty
    /// minutes (`replies::answered_lately`): let through, but in a pause.
    Answered,
    /// Held before a release you asked (Reachable pressed, or "Let what
    /// your phone holds through" on a computer: part 3): let through once.
    Released,
    /// People's messages are not held on this phone (`Choices::people` off,
    /// held apps phase 1, A2): a person's message comes at once.
    PeopleOff,
}

impl Why {
    pub fn id(self) -> &'static str {
        match self {
            Why::Untouched => "untouched",
            Why::Code => "code",
            Why::Times => "times",
            Why::Off => "off",
            Why::AtOnce => "at-once",
            Why::Allowed => "allowed",
            Why::Always => "always",
            Why::Waiting => "waiting",
            Why::Gathered => "gathered",
            Why::Never => "never",
            Why::Again => "again",
            Why::Answered => "answered",
            Why::Released => "released",
            Why::PeopleOff => "people-off",
        }
    }
}

/// Now, or held until then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    /// Unix seconds; none: it comes now.
    pub until: Option<i64>,
    pub why: Why,
}

impl Decision {
    pub fn through(why: Why) -> Decision {
        Decision { until: None, why }
    }

    pub fn held(until: i64, why: Why) -> Decision {
        Decision { until: Some(until), why }
    }

    /// Of a conversation you answered from a computer within twenty minutes
    /// (`replies::ANSWERED_MS`), outside a pause, which the caller says: what
    /// would wait comes at once, their answer to your answer; held for good
    /// (the blocked, a conversation set to never) stays held.
    pub fn answered(self) -> Decision {
        if self.until.is_some() && self.why != Why::Never { Decision::through(Why::Answered) } else { self }
    }

    /// Of a notification held at or before the last release applied
    /// (`Ledger::released_before`; Reachable pressed, or "Let what your phone
    /// holds through" on a computer: part 3): what would wait comes now, every
    /// kind; held for good (the blocked, a conversation set to never) stays
    /// held, and what was held after the release waits as decided.
    pub fn released(self, held: &Held, ledger: &Ledger) -> Decision {
        if self.until.is_some() && self.why != Why::Never && ledger.released_before(held) { Decision::through(Why::Released) } else { self }
    }

    /// Of a gathered notification whose gathering has come, `now` less than
    /// `LATE` after it (Unix seconds), while the matrix still gathers it now
    /// (`gathers`, `gathers_now`: no pause, sleep or do-not-disturb begun
    /// since, which hold it as before): what would wait for the next
    /// gathering comes now, with the one it waited for. A gathering counts a
    /// minute (`GRACE`), but Sioul's quiet window may open later, moved off
    /// Sioul's own reminders, and Android's safety net brings it back
    /// minutes after: either way it is no reason to wait half a day more.
    /// A person's message held until a gathered time its row gathers it at
    /// (◎ by day, held apps phase 1, A3), brought back as late, still comes
    /// with that gathering, as long as its row gathers it now
    /// (`gathers_held_now`).
    pub fn on_time(self, held: &Held, now: i64, gathers: bool) -> Decision {
        let automaton = matches!(self.why, Why::Gathered | Why::Times) && held.kind == "gathered";
        let person = matches!(self.why, Why::Waiting | Why::Times) && held.kind == "people";
        if self.until.is_none() || !(automaton || person) || !gathers || held.until > now || now - held.until > LATE {
            return self;
        }
        Decision::through(match self.why {
            _ if automaton => Why::Gathered,
            Why::Waiting => Why::Allowed,
            other => other,
        })
    }
}

/// The first moment from now on, within the coming days, when `fits`
/// holds: now itself, else where something changes (`Ask::moments`).
pub fn first_moment(ask: &Ask, fits: &dyn Fn(&Zoned, &Mode) -> bool) -> Option<Zoned> {
    if fits(ask.now, &ask.clock.mode(ask.now)) {
        return Some(ask.now.clone());
    }
    ask.moments().into_iter().find(|at| fits(at, &ask.clock.mode(at)))
}

/// The gathered times as times of day, in order; "8:30" reads as 08:30.
/// None that reads: 09:00, 13:00 and 18:00.
pub fn times_of(gathered: &[String]) -> Vec<jiff::civil::Time> {
    let read = |text: &str| {
        let (h, m) = text.trim().split_once([':', 'h', 'H'])?;
        let (h, m) = (h.trim().parse::<i8>().ok()?, if m.trim().is_empty() { 0 } else { m.trim().parse::<i8>().ok()? });
        jiff::civil::Time::new(h, m, 0, 0).ok()
    };
    let mut times: Vec<jiff::civil::Time> = gathered.iter().filter_map(|t| read(t)).collect();
    if times.is_empty() {
        times = [9, 13, 18].iter().filter_map(|h| jiff::civil::Time::new(*h, 0, 0, 0).ok()).collect();
    }
    times.sort();
    times.dedup();
    times
}

/// The next gathering from now in which an automaton's notification may
/// come: one the notification matrix gathers at (as usual, not while you
/// sleep, pause or take free time, nor in a slot of time for you or under
/// do-not-disturb), within its app's area. One that began less than a minute
/// ago counts. None within the coming days.
pub fn next_gathering(ask: &Ask) -> Option<Zoned> {
    let times = times_of(ask.gathered);
    let zone = ask.now.time_zone().clone();
    let stamp = ask.stamp();
    for day in 0..=HORIZON_DAYS {
        let Ok(date) = ask.now.date().checked_add(jiff::Span::new().days(day)) else { continue };
        for time in &times {
            let Ok(at) = date.to_datetime(*time).to_zoned(zone.clone()) else { continue };
            if at.timestamp().as_second() + GRACE <= stamp {
                continue;
            }
            let mode = ask.clock.mode(&at);
            if ask.level(attention::Kind::AppAutomatons, &at, &mode) == Level::Gathered && ask.area_fits(&at, &mode) {
                return Some(at);
            }
        }
    }
    None
}

/// Whether the matrix gathers an automaton's notification at this very
/// moment (◎, its app's own row read over the automatons'), within its app's
/// area: nothing else holds it now, but that no gathering is now.
pub fn gathers_now(ask: &Ask) -> bool {
    let mode = ask.clock.mode(ask.now);
    let event = Event::own(attention::Kind::AppAutomatons).for_area(ask.area).from_sources(ask.sources.to_vec());
    ask.attention.decide(&event, &ask.moment(ask.now, &mode)).level == Level::Gathered && ask.area_fits(ask.now, &mode)
}

/// Whether the matrix gathers a held notification at this very moment, for
/// `Decision::on_time`: an automaton's as `gathers_now` says; a person's
/// message held until one of the gathered times, when its row (its own rows
/// read over it) says At the gathered times now (◎, held apps phase 1, A3).
pub fn gathers_held_now(held: &Held, ask: &Ask) -> bool {
    if held.kind != "people" {
        return gathers_now(ask);
    }
    let Ok(until) = jiff::Timestamp::from_second(held.until) else { return false };
    if !times_of(ask.gathered).contains(&until.to_zoned(ask.now.time_zone().clone()).time()) {
        return false;
    }
    let via = Channel::read(&held.via).unwrap_or(Channel::Messages);
    let who = Who::read(&held.who).unwrap_or_else(|| unidentified_as(via));
    let event = Event::of(Source::Message { via, who, circle: held.circle, group: held.group, always: held.admitted }).for_area(ask.area).from_sources(ask.sources.to_vec());
    who != Who::Blocked && ask.attention.decide(&event, &ask.moment(ask.now, &ask.clock.mode(ask.now))).level == Level::Gathered
}

/// The gathered times from now on, within the coming days, in order; one
/// that began less than a minute ago among them.
fn gatherings(ask: &Ask) -> Vec<Zoned> {
    let zone = ask.now.time_zone().clone();
    let stamp = ask.stamp();
    let times = times_of(ask.gathered);
    let mut out = Vec::new();
    for day in 0..=HORIZON_DAYS {
        let Ok(date) = ask.now.date().checked_add(jiff::Span::new().days(day)) else { continue };
        for time in &times {
            if let Ok(at) = date.to_datetime(*time).to_zoned(zone.clone())
                && at.timestamp().as_second() + GRACE > stamp
            {
                out.push(at);
            }
        }
    }
    out
}

/// The first moment from now on, within the coming days, when what the
/// matrix says of a notification lets it come (`level_at`): at once (●) now
/// or where something changes; at the gathered times (◎) at a gathered time.
pub fn first_time(ask: &Ask, level_at: &dyn Fn(&Zoned, &Mode) -> Level) -> Option<Zoned> {
    let mut candidates: Vec<(Zoned, bool)> = vec![(ask.now.clone(), false)];
    candidates.extend(ask.moments().into_iter().map(|at| (at, false)));
    candidates.extend(gatherings(ask).into_iter().map(|at| (at, true)));
    candidates.sort_by_key(|(at, gathering)| (at.timestamp(), !*gathering));
    candidates
        .into_iter()
        .find(|(at, gathering)| match level_at(at, &ask.clock.mode(at)) {
            Level::Now => true,
            Level::Gathered => *gathering,
            _ => false,
        })
        .map(|(at, _)| at)
}

/// When a notification comes, by what the matrix says of it at each moment
/// (`Attention::decide`, its app's and conversation's own rows read over its
/// usual one): through now, or held until its first time (`first_time`), the
/// next event tried when one finds none (its area left aside: nothing waits
/// for good). Why: `now` or `later`, or as you chose for this time
/// (`Why::Times`) when a source's own cell decides it now.
fn by_matrix(ask: &Ask, events: &[Event], now: Why, later: Why) -> Decision {
    let stamp = ask.stamp();
    let Some(first) = events.first() else { return Decision::through(now) };
    let chosen = ask.attention.decide(first, &ask.moment(ask.now, &ask.clock.mode(ask.now))).step == attention::Step::Chosen;
    let why = |usual: Why| if chosen { Why::Times } else { usual };
    let next = events.iter().find_map(|event| first_time(ask, &|at, mode| ask.attention.decide(event, &ask.moment(at, mode)).level));
    match next {
        Some(at) if at.timestamp().as_second() <= stamp => Decision::through(why(now)),
        Some(at) => Decision::held(at.timestamp().as_second(), why(later)),
        None => Decision::held(stamp + RECHECK, why(later)),
    }
}

/// Gathered: held until the next gathered time the matrix gathers at (an
/// automaton's row, as usual three a day but not while you sleep, pause,
/// take Free time or have do-not-disturb on), within the app's area; through
/// when it is this very one, or when the row says at once now (as the
/// preset More reachable does at work). Its app's own row read over it.
fn gathered(ask: &Ask) -> Decision {
    let event = Event::own(attention::Kind::AppAutomatons).for_area(ask.area).from_sources(ask.sources.to_vec());
    by_matrix(ask, &[event], Why::Gathered, Why::Gathered)
}

/// At once, at the times the matrix lets these apps come (as usual, as
/// Sioul's own notifications come): else when it does. Its app's own row
/// read over it, when set.
fn at_once(ask: &Ask) -> Decision {
    if ask.attention.has_sources(ask.sources) {
        let event = Event::own(attention::Kind::AppAtOnce).for_area(ask.area).from_sources(ask.sources.to_vec());
        return by_matrix(ask, &[event], Why::AtOnce, Why::AtOnce);
    }
    match first_moment(ask, &|at, mode| ask.level(attention::Kind::AppAtOnce, at, mode) == Level::Now && ask.area_fits(at, mode)) {
        Some(at) if at.timestamp().as_second() <= ask.stamp() => Decision::through(Why::AtOnce),
        Some(at) => Decision::held(at.timestamp().as_second(), Why::AtOnce),
        None => Decision::held(ask.stamp() + RECHECK, Why::AtOnce),
    }
}

/// Someone's message: now when the matrix lets them through
/// (`attention::Attention::decide`: their row on its channel, a group's own
/// row, Always through's, the time, its layers), the notification's area
/// fitting now for all but Always through and your safe people's chats (a
/// mail app's, from your safe senders too: as mail to an address for another
/// time, docs/areas.md); else at their next time, by the level the matrix
/// says at each moment (`first_time`): at once (●) as soon as a moment begins
/// where it comes, at the gathered times (◎) at the next gathering where it
/// says so (held apps phase 1, A3: by day, never in sleep, a pause, Free time
/// nor under do-not-disturb's shade).
fn person(talk: &Talk, who: Who, circle: bool, group: bool, always: bool, ask: &Ask) -> Decision {
    if who == Who::Blocked {
        return Decision::held(ask.stamp() + FOR_GOOD, Why::Never);
    }
    // Its app's or conversation's own row, set: at once, gathered or held as it says at each time.
    if ask.attention.has_sources(ask.sources) {
        let event = Event::of(Source::Message { via: talk.via, who, circle, group, always }).from_sources(ask.sources.to_vec());
        return by_matrix(ask, &[event.clone().for_area(ask.area).area_unsaid(talk.to_unsaid), event], Why::Allowed, Why::Waiting);
    }
    let level = |at: &Zoned, mode: &Mode, area: Option<Area>| ask.attention.decide(&Event::of(Source::Message { via: talk.via, who, circle, group, always }).for_area(area).area_unsaid(talk.to_unsaid && area.is_some()), &ask.moment(at, mode)).level;
    // This device for its area at no moment of the coming days: the hours alone, as on a device
    // nothing is said of, so that a device never lets through what the hours hold (review of
    // phase 2, M1); its area and its times never meeting even so, the matrix alone decides:
    // nothing waits for good.
    let by_hours = |mode: &Mode| Mode { here: crate::areas::Here::default(), ..mode.clone() };
    let next = first_time(ask, &|at, mode| level(at, mode, ask.area))
        .or_else(|| first_time(ask, &|at, mode| level(at, &by_hours(mode), ask.area)))
        .or_else(|| first_time(ask, &|at, mode| level(at, mode, None)));
    match next {
        Some(at) if at.timestamp().as_second() <= ask.stamp() => Decision::through(Why::Allowed),
        Some(at) => Decision::held(at.timestamp().as_second(), Why::Waiting),
        None => Decision::held(ask.stamp() + RECHECK, Why::Waiting),
    }
}

/// A conversation let through always: Always through's row (at once at any
/// time, as usual), read against who writes, or the group's row.
fn always(talk: &Talk, who: Who, circle: bool, group: bool, ask: &Ask) -> Decision {
    match person(talk, who, circle, group, true, ask) {
        Decision { until: None, why: Why::Allowed } => Decision::through(Why::Always),
        other => other,
    }
}

/// Which way a notification is decided (`route`): `decide` follows it, and
/// `cause` reads it again to say what held one.
enum Route<'a> {
    /// It comes now, whatever the time: never held, a code, holding off.
    Through(Why),
    /// The app or the site set to come at once.
    AtOnce,
    /// Gathered with the automatons.
    Gathered(Gathering),
    /// Held for good: a blocked sender, a conversation set to never.
    ForGood,
    /// Someone's message, by who wrote and the time: `always` on Always
    /// through's row; `conversation`, a conversation let through always.
    Person { talk: &'a Talk, who: Who, group: bool, always: bool, conversation: bool },
}

/// The way `decide` takes: what the notification is, then who wrote and
/// what you chose for its conversation. The blocked never, whatever their
/// conversation says (blocked beats Always through, docs/attention.md, Q3).
/// People's messages not held on this phone (`Choices::holds_people`, A2):
/// at once, but the blocked, a conversation set to gathered or never, a text
/// named only (a business's, gathered with the automatons) and what has rows
/// of its own by time (`sourced`: its conversation's, its person's, its
/// app's, which decide as before); a missed call as before (calls are not
/// touched).
fn route<'a>(kind: &'a Kind, who: Option<Who>, listed: bool, choices: &Choices, sourced: bool) -> Route<'a> {
    match kind {
        Kind::Untouched => Route::Through(Why::Untouched),
        Kind::Code => Route::Through(Why::Code),
        _ if !choices.hold => Route::Through(Why::Off),
        Kind::AtOnce => Route::AtOnce,
        Kind::Automaton { .. } => Route::Gathered(Gathering::Automaton),
        Kind::People(talk) => {
            if who == Some(Who::Blocked) {
                return Route::ForGood;
            }
            // A group is judged as the conversation, on its own row: anyone in it may write.
            let group = talk.conversation.as_ref().is_some_and(|c| c.group);
            let through = talk.conversation.as_ref().map_or(Through::Usual, |c| choices.through(&c.key));
            // Someone Sioul cannot tell: as a contact, never a stranger (A1); a missed call as before.
            let known = who.unwrap_or_else(|| unidentified_as(talk.via));
            // People's messages not held here (A2), but what has times of its own; a missed call as before.
            let off = !choices.holds_people() && !sourced && talk.via != Channel::Calls;
            match through {
                Through::Gathered => Route::Gathered(Gathering::Conversation),
                Through::Never => Route::ForGood,
                // An SMS named only, whom no address book knows: a business's sender id.
                Through::Usual if talk.sms && who.is_none() && matches!(talk.sender, Sender::Named { .. }) => Route::Gathered(Gathering::Named),
                _ if off => Route::Through(Why::PeopleOff),
                Through::Always => Route::Person { talk, who: known, group, always: true, conversation: true },
                Through::Usual => Route::Person { talk, who: known, group, always: listed && !group, conversation: false },
            }
        }
    }
}

/// A conversation you set "with the automatons": at their gathered times;
/// at once while Reachable lasts, as everyone not blocked comes then (review
/// of part 3, L3); one set to never stays held.
fn conversation_gathered(ask: &Ask) -> Decision {
    if ask.reachable_now() { Decision::through(Why::Allowed) } else { gathered(ask) }
}

/// Whether a notification comes now, or until when it waits.
/// `who`: the sender as the address books and lists judge them (`named` for
/// a name), none when nobody can tell who they are (judged as a contact:
/// `unidentified_as`); `listed`: the Always through list
/// holds them. The blocked never, whatever their conversation says (blocked
/// beats Always through, docs/attention.md, Q3).
pub fn decide(kind: &Kind, who: Option<Who>, listed: bool, choices: &Choices, ask: &Ask) -> Decision {
    let route = route(kind, who, listed, choices, ask.attention.has_sources(ask.sources));
    // "Let everything through": at once, but what you hold for good.
    if ask.through_now() && !matches!(route, Route::Through(_) | Route::ForGood) {
        return Decision::through(Why::Allowed);
    }
    match route {
        Route::Through(why) => Decision::through(why),
        Route::AtOnce => at_once(ask),
        Route::Gathered(Gathering::Conversation) => conversation_gathered(ask),
        Route::Gathered(_) => gathered(ask),
        Route::ForGood => Decision::held(ask.stamp() + FOR_GOOD, Why::Never),
        Route::Person { talk, who, group, conversation: true, .. } => always(talk, who, ask.circle, group, ask),
        Route::Person { talk, who, group, always, .. } => person(talk, who, ask.circle, group, always, ask),
    }
}

/// What gathers a notification with the automatons (`Cause`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gathering {
    /// An automaton's: shops, news, a browser's site, a short number's text.
    Automaton,
    /// Its app, as you set it: "An automaton: gathered".
    App,
    /// Its conversation, as you set it: gathered.
    Conversation,
    /// A text whose sender came as a name alone, which no card has: taken
    /// for a business's sender id ("AMELI").
    Named,
    /// A text from a number nobody knows from a root ARCEP keeps for
    /// automated systems, while the call screening sends their calls to
    /// voicemail (the app's `machine_number`; review of part 2, F11).
    Machine,
    /// A person's message whose row says At the gathered times now (◎, held
    /// apps phase 1, A3): by day, at the next gathering.
    Time,
}

/// Which own row decides a notification now (`Cause`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    Conversation,
    /// A person's own row (decision 16).
    Person,
    App,
}

/// What held a notification, at the moment it was held: for the
/// listener's line in the phone's log (docs/android.md, "In the phone's
/// log"). Never who wrote: no name, no number, no list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cause {
    /// Held for good: a blocked sender, or a conversation set to never.
    pub for_good: bool,
    /// Gathered, and what gathers it.
    pub gathered: Option<Gathering>,
    /// Its conversation's or its app's own row decides it now.
    pub own: Option<Own>,
    /// What it is for (its app's area, the address a mail came to), not now.
    pub area: Option<Area>,
    /// This phone, and not the hour, keeps what it is for back now
    /// (docs/areas.md, "What each device is for").
    pub device: bool,
    /// The columns of the matrix that hold it now (`Attention::holding`):
    /// the time's, each layer by itself.
    pub columns: Vec<attention::Column>,
    /// Free time's "Nothing at all" holds now.
    pub nothing: bool,
    /// Sioul could not tell who wrote, and judges it as a contact's message
    /// (`unidentified`; held apps phase 1, A1): said so that it is never
    /// taken for a real contact's, without a name.
    pub unknown: bool,
}

/// What held a notification that `decide` holds, now (`Cause`): the way
/// `decide` took (`route`), then, of the event it asked the matrix about,
/// the own row that decides it, what it is for, and the columns that hold
/// it at this moment. None for one that comes now whatever the time.
/// `package`: its app's, for an app you set as an automaton.
pub fn cause(package: &str, kind: &Kind, who: Option<Who>, listed: bool, choices: &Choices, ask: &Ask) -> Option<Cause> {
    let mode = ask.clock.mode(ask.now);
    let moment = ask.moment(ask.now, &mode);
    let mut cause = Cause { nothing: moment.nothing, ..Cause::default() };
    let sources = ask.sources.to_vec();
    let event = match route(kind, who, listed, choices, ask.attention.has_sources(ask.sources)) {
        Route::Through(_) => return None,
        Route::ForGood => {
            cause.for_good = true;
            return Some(cause);
        }
        Route::Gathered(how) => {
            cause.gathered = Some(if how == Gathering::Automaton && choices.app(package).kind == AppKind::Automaton { Gathering::App } else { how });
            Event::own(attention::Kind::AppAutomatons)
        }
        Route::AtOnce => Event::own(attention::Kind::AppAtOnce),
        Route::Person { talk, who: judged, group, always, .. } => {
            cause.unknown = unidentified(kind, who);
            Event::of(Source::Message { via: talk.via, who: judged, circle: ask.circle, group, always }).area_unsaid(talk.to_unsaid)
        }
    };
    let event = event.for_area(ask.area).from_sources(sources);
    let out = ask.attention.decide(&event, &moment);
    // A person's message its row gathers now, by day (◎, A3): at the next gathering, said with the time's column.
    let by_day = matches!(event.source, Source::Message { .. }) && out.level == Level::Gathered && out.step != attention::Step::Chosen;
    if by_day {
        cause.gathered = Some(Gathering::Time);
    }
    if out.step == attention::Step::Chosen {
        let rows = if matches!(event.source, Source::Message { always: true, .. }) { event.sources.iter().filter(|id| id.starts_with(attention::CONVERSATION_ROW)).cloned().collect() } else { event.sources.clone() };
        cause.own = ask.attention.chosen_source(&rows, &moment).map(|id| if id.starts_with(attention::CONVERSATION_ROW) { Own::Conversation } else if attention::is_person(id) { Own::Person } else { Own::App });
    }
    if matches!(out.step, attention::Step::Area | attention::Step::Device) {
        cause.area = ask.area;
        cause.device = out.step == attention::Step::Device;
    }
    cause.columns = ask.attention.holding(&event, &moment);
    if by_day && cause.columns.is_empty() {
        cause.columns = moment.times.clone();
    }
    // An app at once held at a rest by what it is for (`at_once`), which the matrix leaves to the hours.
    if cause.gathered.is_none() && cause.own.is_none() && cause.area.is_none() && cause.columns.is_empty() && !ask.area_fits(ask.now, &mode) {
        cause.area = ask.area;
        // While Reachable, the hours alone held it, never this device.
        cause.device = !ask.reachable_now() && ask.area.is_some_and(|area| mode.keeps_back(area));
    }
    Some(cause)
}

// ---------------------------------------------------------------- what Sioul held

/// What a held notification waits for, to work its time out again when
/// something changes (a pause ends, the hours or the choices change: `review`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The app's package and name.
    pub app: String,
    pub label: String,
    /// "people", "gathered", "at-once", "never".
    pub kind: String,
    /// The channel (`Channel::id`) and who wrote (`Who::id`), for a message.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub via: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// The sender's card was one of your people's (`Ask::circle`). An older
    /// Sioul passes over it: their row is Safe's there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub circle: bool,
    /// The Always through list holds the sender.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub admitted: bool,
    /// A group's conversation: its own row, whoever writes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub conversation: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub site: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    pub since: i64,
    pub until: i64,
    /// When it was first held (Unix seconds), held again on its return
    /// since (`since` is the latest hold): what a release lets through is
    /// what was held before it, however often it came back held meanwhile, a
    /// pause first (review of part 3, F5). 0: held once (`since`).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub first: i64,
    /// Held again on its return so many times.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub again: u32,
    /// The person's own rows it reads (`porch::Senders::person_rows`: a card's
    /// UID, a number's key, an address; never a name), for when it is worked
    /// out again: a row set since applies. Kept on the phone alone, as the
    /// ledger is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub persons: Vec<String>,
}

impl Held {
    /// When it was first held (Unix seconds): `first`, else `since`.
    pub fn first_held(&self) -> i64 {
        if self.first > 0 { self.first } else { self.since }
    }

    /// Whether its return must come without a sound (docs/android.md,
    /// "The quiet window"): an automaton's, gathered; one held for good (the
    /// blocked, a conversation set to never), which comes back weekly only
    /// to be held again; and a person's message (held apps phase 1, B2),
    /// which comes back in Sioul's window without a sound of its own, Sioul
    /// telling it once with a notice that rings (`waited`, `waited_line`). An
    /// app you let through at once rings when it comes back.
    pub fn quiet(&self) -> bool {
        matches!(self.kind.as_str(), "gathered" | "never" | "people")
    }

    /// Whether it is a message between people (held apps phase 1, B2):
    /// planned on every Android version, its return told once.
    pub fn person(&self) -> bool {
        self.kind == "people"
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// An app as Sioul saw it last: its name, when, what came of it, the channels that rang while held.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenApp {
    pub label: String,
    pub seen: i64,
    /// The last decision: `Why::id`, and until when when held.
    pub why: String,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub until: i64,
    /// Its channels that sounded while Sioul held their notification, by
    /// channel id: their names and when. Made silent, they are taken off.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rang: BTreeMap<String, Rang>,
    /// When one of its notifications was last an automaton's (Unix seconds).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub gathered: i64,
    /// When it last brought a message between people (Unix seconds), or it
    /// is an SMS or mail app: then Sioul never makes it silent by itself.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub talked: i64,
    /// Its channels that carried a code, a sign-in or payment to approve, or
    /// something never held (a reminder, an alarm), by id, with when last:
    /// never made silent by Sioul, even named, and given back if they were.
    /// Kept as long as the app is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vital: BTreeMap<String, i64>,
    /// Its channels that carried a person's message or a notification you
    /// let through at once, by id, with when last: never made silent by Sioul
    /// by itself (only if you name them). A channel used for everything (an
    /// app's "miscellaneous", its push service's fallback) is so as soon as
    /// it carried one. Kept as long as the app is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mixed: BTreeMap<String, i64>,
}

fn is_zero_i64(n: &i64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rang {
    pub name: String,
    pub at: i64,
    /// What rang was an automaton's, gathered: Sioul may make this channel silent itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gathered: bool,
}

/// A conversation seen: to choose for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenTalk {
    pub app: String,
    pub label: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    pub seen: i64,
}

/// A browser's site seen: to choose for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenSite {
    pub app: String,
    pub seen: i64,
}

/// What came back at its time, for the Porch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Back {
    pub at: i64,
    pub apps: Vec<String>,
}

/// What Sioul held and saw, on this phone (`$XDG_STATE_HOME/sioul/app-notes-seen.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    /// Held now, by `key_hash`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, Held>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub apps: BTreeMap<String, SeenApp>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conversations: BTreeMap<String, SeenTalk>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sites: BTreeMap<String, SeenSite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub back: Vec<Back>,
    /// When the listener last heard from Android (Unix seconds): the access works.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub heard: i64,
    /// The latest release applied before releases were kept by device (the
    /// build of 20 October 2026): every device's stamps up to it count as
    /// applied. Never written again.
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub released: i64,
    /// The latest release applied, by the device that asked it
    /// (milliseconds, its stamp: `everywhere::Switch::release_stamps`): each
    /// device's stamps applied once, apart, so that one far ahead never
    /// stands in the way of another's (review of part 3, F3).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub released_by: BTreeMap<String, i64>,
    /// The stamp each of those marks was applied for (milliseconds, as it
    /// was asked), when it was ahead of this phone's clock: applied once,
    /// though the mark is the phone's now (check of a23cf0c, C-1).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub applied: BTreeMap<String, i64>,
    /// What the releases let through: what was held at or before then (Unix
    /// seconds, this phone's clock; a stamp ahead of it read as its own now
    /// when applied, never releasing what is held after).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub released_through: i64,
    /// Stamps passed over, more than `RELEASE_AHEAD` ahead of this phone's
    /// clock when first met, by device: said once in the log, and never
    /// applied later, when the phone's clock comes within a day of them
    /// (review of part 3, R-2).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ahead: BTreeMap<String, i64>,
}

/// A release stamp further ahead of this phone's clock than this (seconds)
/// is a clock gone wrong or a garbled table: passed over, said once.
pub const RELEASE_AHEAD: i64 = 24 * 3600;

impl Ledger {
    /// The releases asked (`stamps`, by device, milliseconds, each device's
    /// clock), applied at `now` (Unix seconds), each device's once: whether
    /// one is new, and the devices whose stamp is passed over now, too far
    /// ahead (said once). What was held at or before a stamp's time, or
    /// before `now` for a stamp ahead of this phone's clock, then comes back
    /// (`released_before`). Never during a pause: the caller waits (F5).
    pub fn apply_releases(&mut self, stamps: &[(String, i64)], now: i64) -> (bool, Vec<String>) {
        let (mut applied, mut ahead) = (false, Vec::new());
        for (device, stamp) in stamps {
            let done = self.released_by.get(device).copied().unwrap_or(0).max(self.released);
            // Passed over once for being too far ahead: for good, never applied a day later (R-2);
            // applied already, kept as the stamp it was (C-1).
            if *stamp <= done || self.ahead.get(device) == Some(stamp) || self.applied.get(device) == Some(stamp) {
                continue;
            }
            if stamp / 1000 > now.saturating_add(RELEASE_AHEAD) {
                if self.ahead.get(device) != Some(stamp) {
                    self.ahead.insert(device.clone(), *stamp);
                    ahead.push(device.clone());
                }
                continue;
            }
            // Its mark at the phone's now at most, the stamp kept beside so that it applies once: a
            // device whose clock was hours ahead, once set right, is never shadowed by its own stamp
            // for those hours (check of a23cf0c, C-1).
            self.released_by.insert(device.clone(), (*stamp).min(now.saturating_mul(1000)));
            self.applied.insert(device.clone(), *stamp);
            self.released_through = self.released_through.max((stamp / 1000).min(now));
            applied = true;
        }
        (applied, ahead)
    }

    /// Whether a notification held now was first held at or before the last release applied.
    pub fn released_before(&self, held: &Held) -> bool {
        self.released_through > 0 && held.first_held() <= self.released_through
    }

    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("app-notes-seen.toml")
    }

    /// As kept; empty when missing or unreadable (what was held comes back at its time all the same).
    pub fn load(path: &Path) -> Ledger {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        write_whole(path, &toml::to_string(self).map_err(|e| e.to_string())?)
    }

    /// A notification decided: the app, its conversation or site seen; held, kept to be worked out again.
    pub fn note(&mut self, p: &Posted, kind: &Kind, who: Option<Who>, circle: bool, admitted: bool, area: Option<Area>, decision: &Decision, now: i64) {
        self.heard = now;
        let label = if p.app.trim().is_empty() { p.package.clone() } else { one_line(&p.app) };
        let app = self.apps.entry(p.package.clone()).or_default();
        app.label = label.clone();
        app.seen = now;
        app.why = decision.why.id().to_string();
        app.until = decision.until.unwrap_or(0);
        let automaton = matches!(kind, Kind::Automaton { .. });
        if automaton {
            app.gathered = now;
        }
        // An app of messages between people, by what it brought or what it is: never made silent by Sioul.
        let package = p.package.as_str();
        if matches!(kind, Kind::People(_)) || p.sms_app || SMS_APPS.contains(&package) || MAIL_APPS.contains(&package) {
            app.talked = now;
        }
        // A channel that sounded while held: the guide to make it silent. Made silent: no more (its own
        // importance, never a conversation's own channel's).
        if !p.channel.is_empty() {
            let ranked_here = p.ranked_channel.is_empty() || p.ranked_channel == p.channel;
            if decision.until.is_some() && p.alerted && !p.intercepted {
                app.rang.insert(p.channel.clone(), Rang { name: one_line(&p.channel_name), at: now, gathered: automaton });
            } else if ranked_here && (0..3).contains(&p.importance) {
                app.rang.remove(&p.channel);
            }
            // What else the channel carries, for whether Sioul may make it silent (`channels_plan`). A group's
            // summary says nothing of its own: it rides on its children's channel.
            match kind {
                Kind::Code => {
                    app.vital.insert(p.channel.clone(), now);
                }
                Kind::Untouched if !p.summary => {
                    app.vital.insert(p.channel.clone(), now);
                }
                Kind::People(_) | Kind::AtOnce => {
                    app.mixed.insert(p.channel.clone(), now);
                }
                _ => {}
            }
        }
        match kind {
            Kind::People(talk) => {
                if let Some(c) = &talk.conversation {
                    self.conversations.insert(c.key.clone(), SeenTalk { app: p.package.clone(), label: label.clone(), title: c.title.clone(), group: c.group, seen: now });
                }
            }
            Kind::Automaton { site } if !site.is_empty() => {
                self.sites.insert(site.clone(), SeenSite { app: p.package.clone(), seen: now });
            }
            _ => {}
        }
        let hash = key_hash(&p.key);
        let Some(until) = decision.until else {
            self.held.remove(&hash);
            return;
        };
        let (kind_id, via, conversation, site) = match kind {
            Kind::People(talk) => ("people", talk.via.id(), talk.conversation.as_ref().map(|c| c.key.clone()).unwrap_or_default(), String::new()),
            Kind::Automaton { site } => ("gathered", "", String::new(), site.clone()),
            Kind::AtOnce => ("at-once", "", String::new(), String::new()),
            _ => ("gathered", "", String::new(), String::new()),
        };
        let kind_id = match decision.why {
            Why::Never => "never",
            Why::Gathered => "gathered",
            _ => kind_id,
        };
        // A group is judged as the conversation, on its own row, whoever wrote in it (`decide`);
        // the one who wrote kept, for the blocked.
        let group = matches!(kind, Kind::People(t) if t.conversation.as_ref().is_some_and(|c| c.group));
        let admitted = admitted && !group;
        let again = self.held.get(&hash).map_or(0, |h| h.again);
        let first = self.held.get(&hash).map_or(0, Held::first_held);
        self.held.insert(hash, Held { app: p.package.clone(), label, kind: kind_id.into(), via: via.to_string(), who: who.map(|w| w.id().to_string()).unwrap_or_default(), circle: circle && who == Some(Who::Safe), admitted, group, conversation, site, area, since: now, until, first, again, persons: Vec::new() });
    }

    /// A held notification Android brought back and that comes now: no
    /// longer held, and said on the Porch with what came back with it.
    pub fn came_back(&mut self, hash: &str, now: i64) {
        let Some(held) = self.held.remove(hash) else { return };
        match self.back.last_mut() {
            Some(back) if now - back.at < 120 => {
                if !back.apps.contains(&held.label) {
                    back.apps.push(held.label);
                }
            }
            _ => self.back.push(Back { at: now, apps: vec![held.label] }),
        }
    }

    /// What Android lost of what Sioul held (held apps phase 1, B3): at the
    /// first look after the phone started, each mark whose notification
    /// Android neither holds nor shows (`present`: the hashes of their keys,
    /// `key_hash`) is forgotten; those that would have come back are
    /// returned, to be said once (`lost_line`), what was held for good
    /// forgotten without a word.
    pub fn lost(&mut self, present: &std::collections::BTreeSet<String>) -> Vec<Held> {
        let gone: Vec<String> = self.held.keys().filter(|hash| !present.contains(*hash)).cloned().collect();
        let mut lost: Vec<Held> = gone.iter().filter_map(|hash| self.held.remove(hash)).filter(|held| held.kind != "never").collect();
        lost.sort_by_key(|held| (held.since, held.label.clone()));
        lost
    }

    /// Whether this notification is one Sioul held that Android brings back now (or a little before its time).
    pub fn returning(&self, hash: &str, now: i64) -> bool {
        self.held.get(hash).is_some_and(|h| now >= h.until - 120)
    }

    /// The old forgotten: held marks long past their time (the app took the
    /// notification away meanwhile), apps, sites and conversations not seen
    /// for weeks (unless chosen for), what came back yesterday.
    pub fn forget_old(&mut self, now: i64, choices: &Choices) {
        self.held.retain(|_, h| h.until + 86_400 > now);
        self.apps.retain(|package, a| now - a.seen < SEEN_KEPT || choices.app.contains_key(package));
        self.sites.retain(|host, s| now - s.seen < SEEN_KEPT || choices.site.contains_key(host));
        self.conversations.retain(|key, c| now - c.seen < TALK_KEPT || choices.conversation.contains_key(key));
        if self.conversations.len() > TALKS_MAX {
            let mut by_age: Vec<(i64, String)> = self.conversations.iter().filter(|(k, _)| !choices.conversation.contains_key(*k)).map(|(k, c)| (c.seen, k.clone())).collect();
            by_age.sort();
            for (_, key) in by_age.into_iter().take(self.conversations.len() - TALKS_MAX) {
                self.conversations.remove(&key);
            }
        }
        for app in self.apps.values_mut() {
            app.rang.retain(|_, r| now - r.at < TALK_KEPT);
        }
        self.back.retain(|b| now - b.at < 86_400);
    }
}

/// Whether a held notification that comes now (`decision`) is a person's
/// message that waited and came at its time, which Sioul tells once (held
/// apps phase 1, B2: "Four messages waited: …"): never an automaton's, never
/// one you let through yourself (a release, Reachable, a conversation you
/// answered from a computer, holding turned off), since you are at a screen
/// then.
pub fn waited(held: &Held, decision: &Decision) -> bool {
    decision.until.is_none() && held.person() && !matches!(decision.why, Why::Released | Why::Answered | Why::Off | Why::PeopleOff)
}

/// A held notification's time worked out again, as things stand now (a
/// pause ended, the hours or the choices changed): its new time, none when it
/// may come now. `who`, `admitted` and the rest as kept when it was held.
pub fn again(held: &Held, choices: &Choices, ask: &Ask) -> Decision {
    if !choices.hold {
        return Decision::through(Why::Off);
    }
    let app = choices.app(&held.app);
    if app.kind == AppKind::AtOnce || (!held.site.is_empty() && choices.site.get(&held.site).is_some_and(|s| s.at_once)) {
        return at_once(ask);
    }
    let who = Who::read(&held.who);
    // The blocked never, whatever their conversation says.
    if who == Some(Who::Blocked) {
        return Decision::held(held.until.max(ask.stamp() + 60), Why::Never);
    }
    // "Let everything through": at once, but a conversation you set to never.
    if ask.through_now() && !(!held.conversation.is_empty() && matches!(choices.through(&held.conversation), Through::Never)) {
        return Decision::through(Why::Allowed);
    }
    let talk = Talk { via: Channel::read(&held.via).unwrap_or(Channel::Messages), sender: Sender::Unknown, conversation: None, to: String::new(), to_unsaid: false, sms: false };
    // Kept without a who: Sioul could not tell who wrote, judged as a contact (A1); a missed call as before.
    let known = who.unwrap_or_else(|| unidentified_as(talk.via));
    // People's messages not held here (A2), but what has times of its own; a missed call as before.
    let off = !choices.holds_people() && !ask.attention.has_sources(ask.sources) && talk.via != Channel::Calls;
    if !held.conversation.is_empty() {
        match choices.through(&held.conversation) {
            Through::Always if off => return Decision::through(Why::PeopleOff),
            Through::Always => return always(&talk, known, held.circle, held.group, ask),
            Through::Gathered => return conversation_gathered(ask),
            Through::Never => return Decision::held(held.until.max(ask.stamp() + 60), Why::Never),
            Through::Usual => {}
        }
    }
    match held.kind.as_str() {
        _ if app.kind == AppKind::Automaton => gathered(ask),
        "people" | "never" if off => Decision::through(Why::PeopleOff),
        "people" | "never" => person(&talk, known, held.circle, held.group, held.admitted, ask),
        _ => gathered(ask),
    }
}

// ---------------------------------------------------------------- channels made silent

/// The format of `Silenced`'s file: a file of a later one is read, never written.
pub const SILENCED_FORMAT: u32 = 1;

/// A channel Sioul made silent, and what it was.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// Its name, as Android gave it, to show it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its importance before, as Android says it (3: a sound; 4: a sound and a banner).
    pub was: i32,
    /// When Sioul made it silent (Unix seconds).
    pub at: i64,
    /// You gave it its sound back in Android's settings since: left as you
    /// set it, never made silent again by Sioul, nothing to give back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
}

/// The channels of other apps Sioul made silent itself (option 2 of
/// docs/research/android-holding.md), each with what it was, by the app's
/// package then the channel's id (`$XDG_STATE_HOME/sioul/app-notes-channels.toml`):
/// written before a channel changes, so that it can always be given back;
/// this phone's alone, never shared. Android gives no app a word at its
/// uninstall: what Sioul made silent stays so then (the guide says how to
/// undo it by hand).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silenced {
    /// Its format (`SILENCED_FORMAT`); 0 for no file yet.
    #[serde(default)]
    pub format: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app: BTreeMap<String, BTreeMap<String, Kept>>,
}

impl Silenced {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("app-notes-channels.toml")
    }

    /// As kept; none when missing. One that does not read is an error, never
    /// none: it holds what to give back, and nothing is written over it.
    pub fn load(path: &Path) -> Result<Silenced, String> {
        match crate::files::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Silenced::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Written whole, its format said first; one of a later Sioul is left as it is.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if self.later() {
            return Err(format!("{}: written by a later Sioul (format {}): left as it is", path.display(), self.format));
        }
        let out = Silenced { format: SILENCED_FORMAT, app: self.app.clone() };
        let text = format!("# The channels of other apps Sioul made silent, and what each was (docs/android.md).\n{}", toml::to_string(&out).map_err(|e| e.to_string())?);
        // On the disk before Android's change follows: a power cut never leaves a channel silent and nothing to give back.
        crate::health::write_synced(path, text.as_bytes())
    }

    /// Written by a later Sioul: read only.
    pub fn later(&self) -> bool {
        self.format > SILENCED_FORMAT
    }

    /// Whether Sioul holds this channel silent now (not given back by hand).
    pub fn holds(&self, package: &str, channel: &str) -> bool {
        self.app.get(package).and_then(|channels| channels.get(channel)).is_some_and(|kept| !kept.by_hand)
    }

    /// A channel noted before Sioul makes it silent.
    pub fn keep(&mut self, package: &str, channel: &str, name: &str, was: i32, now: i64) {
        self.app.entry(package.to_string()).or_default().insert(channel.to_string(), Kept { name: one_line(name), was, at: now, by_hand: false });
    }

    /// A channel done with (given back, gone, or never changed); "" for every channel of the app.
    pub fn forget(&mut self, package: &str, channel: &str) {
        if channel.is_empty() {
            self.app.remove(package);
        } else if let Some(channels) = self.app.get_mut(package) {
            channels.remove(channel);
            if channels.is_empty() {
                self.app.remove(package);
            }
        }
    }
}

/// Whether Sioul gathers an app's notifications as an automaton's, for its
/// channels' sound: you set it as an automaton; or, as usual, one of its
/// notifications was an automaton's and none ever a message between people,
/// nor is it an SMS or mail app. Never one you let through at once, set as
/// messages between people, or whose sound you gave back.
pub fn gathered_app(package: &str, ledger: &Ledger, choices: &Choices) -> bool {
    let chosen = choices.app(package);
    if chosen.keep_sound {
        return false;
    }
    match chosen.kind {
        AppKind::Automaton => true,
        AppKind::People | AppKind::AtOnce => false,
        AppKind::Usual => ledger.apps.get(package).is_some_and(|seen| seen.gathered > 0 && seen.talked == 0),
    }
}

/// What Sioul makes silent and gives back now (`channels_plan`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelPlan {
    /// (package, channel) to make silent, their importance noted first.
    pub silence: Vec<(String, String)>,
    /// (package, channel, importance) to give back.
    pub restore: Vec<(String, String, i32)>,
    /// (package, channel) given back by hand, to forget: nothing to give back.
    pub forget: Vec<(String, String)>,
    /// Off, and nothing left to give back: the link to your device let go.
    pub unlink: bool,
}

/// What to make silent and what to give back, as things stand (option 2 of
/// docs/research/android-holding.md). `linked`: Android links Sioul to one
/// of your devices (a companion-device association), without which it may
/// change no other app's channel. With it, and your word ("Let Sioul make
/// them silent"), Sioul makes silent the channels that rang while it held an
/// automaton's notification, of the apps it gathers (`gathered_app`), and
/// those you named; chats, texts and mail keep their sound, so that the
/// people let through still ring. It gives each back once the app is no
/// longer gathered (set at once or as messages between people, a person's
/// message came from it, holding turned off), when you give it its sound
/// back, or when you turn it off; then the link goes. A channel you gave its
/// sound back in Android's settings is left as you set it. Never anything
/// with a file of a later Sioul.
pub fn channels_plan(ledger: &Ledger, choices: &Choices, silenced: &Silenced, linked: bool) -> ChannelPlan {
    let mut plan = ChannelPlan::default();
    if silenced.later() {
        return plan;
    }
    let on = linked && choices.silence;
    let seen = |package: &str| ledger.apps.get(package);
    // Never a channel that carried a code, an approval or a reminder; by itself, never one that carried a
    // person's message or an app let through at once.
    let vital = |package: &str, channel: &str| seen(package).is_some_and(|s| s.vital.contains_key(channel));
    let mixed = |package: &str, channel: &str| seen(package).is_some_and(|s| s.mixed.contains_key(channel));
    // An app Sioul gathered and then forgot, unseen for thirty days (`Ledger::forget_old`): what it made
    // silent stays so, as long as you set the app neither at once nor as messages between people (the
    // owner's yes of 26 November 2026; its sound came back before).
    let forgotten = |package: &str| seen(package).is_none() && choices.app(package).kind == AppKind::Usual;
    let wanted = |package: &str, channel: &str| {
        let chosen = choices.app(package);
        let named = chosen.silent.iter().any(|c| c == channel);
        on && !chosen.keep_sound && !vital(package, channel) && (named || (choices.hold && (gathered_app(package, ledger, choices) || forgotten(package)) && !mixed(package, channel)))
    };
    for (package, channels) in &silenced.app {
        for (channel, kept) in channels {
            if kept.by_hand {
                if !wanted(package, channel) {
                    plan.forget.push((package.clone(), channel.clone()));
                }
            } else if linked && !wanted(package, channel) {
                plan.restore.push((package.clone(), channel.clone(), kept.was));
            }
        }
    }
    if on {
        let known = |package: &str, channel: &str| silenced.app.get(package).is_some_and(|channels| channels.contains_key(channel));
        let mut packages: Vec<&String> = ledger.apps.keys().chain(choices.app.keys()).collect();
        packages.sort();
        packages.dedup();
        for package in packages {
            let chosen = choices.app(package);
            // Sioul's own channels are never another app's to silence: its doses' least of all.
            if chosen.keep_sound || package == OWN {
                continue;
            }
            let mut channels: Vec<String> = chosen.silent.clone();
            if choices.hold && gathered_app(package, ledger, choices)
                && let Some(seen) = ledger.apps.get(package.as_str())
            {
                channels.extend(seen.rang.iter().filter(|(channel, rang)| rang.gathered && !seen.mixed.contains_key(*channel)).map(|(channel, _)| channel.clone()));
            }
            channels.sort();
            channels.dedup();
            for channel in channels {
                if !channel.is_empty() && !known(package, &channel) && !vital(package, &channel) {
                    plan.silence.push((package.clone(), channel));
                }
            }
        }
    }
    plan.unlink = linked && !choices.silence && plan.restore.is_empty() && silenced.app.values().all(|channels| channels.values().all(|kept| kept.by_hand));
    plan
}

// ---------------------------------------------------------------- words

/// "Discord", "Discord and Le Monde", "Discord, Le Monde and WhatsApp",
/// "Discord, Le Monde, WhatsApp and two other apps": numbers in words,
/// "many other apps" past twelve.
pub fn apps_in_words(tr: &Translator, labels: &[String]) -> String {
    let and = tr.text("word-and", None);
    match labels {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} {and} {b}"),
        [a, b, c] => format!("{a}, {b} {and} {c}"),
        [a, b, c, rest @ ..] => {
            let others = if rest.len() > 12 { tr.text("appnotes-others-many", None) } else { tr.text("appnotes-others", Some(&tr.counted(rest.len()))) };
            format!("{a}, {b}, {c} {and} {others}")
        }
    }
}

/// What waits, in one sentence: "Notifications held until 13:00: Discord, Le
/// Monde and two other apps.", or, at several times, "Notifications held:
/// …; the first at 13:00." Of `held`, those still to come back (their time
/// to come; held for good never counts), apps' names only, never a count
/// past twelve; none when nothing waits.
fn waiting_sentence<'a>(tr: &Translator, held: impl Iterator<Item = &'a Held>, now: &Zoned) -> Option<String> {
    let stamp = now.timestamp().as_second();
    let mut waiting: Vec<&Held> = held.filter(|h| waits(h, stamp)).collect();
    waiting.sort_by_key(|h| (h.until, h.label.clone()));
    let first = waiting.first()?;
    let mut labels: Vec<String> = Vec::new();
    for h in &waiting {
        if !labels.contains(&h.label) {
            labels.push(h.label.clone());
        }
    }
    let mut args = crate::i18n::args();
    args.set("apps", apps_in_words(tr, &labels));
    args.set("when", when_text(tr, first.until, now));
    let one_time = waiting.iter().all(|h| h.until == first.until);
    Some(tr.text(if one_time { "appnotes-porch-held" } else { "appnotes-porch-held-first" }, Some(&args)))
}

/// Held until a time still to come: held for good never waits.
fn waits(held: &Held, stamp: i64) -> bool {
    held.kind != "never" && held.until > stamp
}

/// How many notifications wait now, as `porch_line` counts them (the card
/// « Maintenant »: « Afficher les 3 notifications retenues »).
pub fn waiting_count(ledger: &Ledger, now: &Zoned) -> usize {
    let stamp = now.timestamp().as_second();
    ledger.held.values().filter(|h| waits(h, stamp)).count()
}

/// The Porch's line on other apps (docs/porch.md): what waits and until
/// when, what came back lately. Names and words, never a count past twelve.
pub fn porch_line(tr: &Translator, ledger: &Ledger, now: &Zoned) -> String {
    let stamp = now.timestamp().as_second();
    let mut sentences = Vec::new();
    if let Some(waiting) = waiting_sentence(tr, ledger.held.values(), now) {
        sentences.push(waiting);
    }
    if let Some(back) = ledger.back.iter().rev().find(|b| stamp - b.at < BACK_SAID && !b.apps.is_empty()) {
        let mut args = crate::i18n::args();
        args.set("apps", apps_in_words(tr, &back.apps));
        args.set("when", when_text(tr, back.at, now));
        sentences.push(tr.text("appnotes-porch-back", Some(&args)));
    }
    sentences.join(" ")
}

/// The standing line in the phone's shade (held apps phase 1, B1;
/// AppNotes.java, `HeldNotices`): the Porch's sentence on what waits, of the
/// notifications Android holds now (`present`: the hashes of its keys,
/// `key_hash`), so that one its app took away while held is never counted.
/// Held for good never counts; apps' names only, never who wrote nor a
/// conversation. None when nothing waits: the line goes.
pub fn held_line(tr: &Translator, ledger: &Ledger, present: &std::collections::BTreeSet<String>, now: &Zoned) -> Option<String> {
    waiting_sentence(tr, ledger.held.iter().filter(|(hash, _)| present.contains(*hash)).map(|(_, held)| held), now)
}

/// Sioul's notice once people's messages came back (held apps phase 1, B2):
/// "Four messages waited: Signal and WhatsApp.", the count in words, "Many
/// messages" past twelve; apps' names only, never who wrote.
pub fn waited_line(tr: &Translator, count: usize, labels: &[String]) -> String {
    let mut args = if count > 12 { crate::i18n::args() } else { tr.counted(count) };
    args.set("apps", apps_in_words(tr, labels));
    tr.text(if count > 12 { "appnotes-waited-many" } else { "appnotes-waited" }, Some(&args))
}

/// Sioul's notice after a restart of the phone (held apps phase 1, B3):
/// "Before the restart, Sioul was holding two notifications from Signal:
/// open it to read them." `count` held, from `labels` (the apps' names, in
/// order); the count in words, "many" past twelve; never a word of a message,
/// never who wrote nor a conversation.
pub fn lost_line(tr: &Translator, count: usize, labels: &[String]) -> String {
    let mut args = crate::i18n::args();
    args.set("apps", apps_in_words(tr, labels));
    let many = count > 12;
    args.set("count", if many { tr.text("appnotes-many", None) } else { tr.count(count, false, false) });
    args.set("countf", if many { tr.text("appnotes-many-f", None) } else { tr.count(count, false, true) });
    let id = match (count, labels.len()) {
        (0 | 1, _) => "appnotes-lost-one",
        (_, 0 | 1) => "appnotes-lost-app",
        _ => "appnotes-lost-apps",
    };
    tr.text(id, Some(&args))
}

/// "13:00", "tomorrow at 09:00", "Monday 12 October at 09:00".
fn when_text(tr: &Translator, at: i64, now: &Zoned) -> String {
    match jiff::Timestamp::from_second(at) {
        Ok(t) => crate::quiet::until_text(tr, &t.to_zoned(now.time_zone().clone()), now),
        Err(_) => String::new(),
    }
}

/// Why an app's last notification came or waits, in a sentence (the setup page).
pub fn why_text(tr: &Translator, why: &str, until: i64, now: &Zoned) -> String {
    let mut args = crate::i18n::args();
    args.set("when", if until > 0 { when_text(tr, until, now) } else { String::new() });
    let held = until > now.timestamp().as_second();
    let id = match (why, held) {
        ("waiting", true) | ("gathered", true) | ("machine", true) | ("at-once", true) | ("never", true) | ("times", true) | ("unknown", true) => format!("appnotes-why-{why}-held"),
        _ => format!("appnotes-why-{why}"),
    };
    tr.text(&id, Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a notification is, with the packs built in (French and English).
    fn classify(p: &Posted, choices: &Choices) -> Kind {
        super::classify(p, choices, crate::words::Words::builtin_ref())
    }

    fn is_code(p: &Posted) -> bool {
        super::is_code(p, crate::words::Words::builtin_ref())
    }
    use crate::attention::{Column, Person, Row};
    use crate::needs::{Days, Needs};
    use crate::quiet::{Blocks, Overrides};
    use crate::window::AdminWindow;

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    /// Working hours Monday to Friday 09:00–17:00, Health's meals, naps and
    /// night (bed at 23:00, winding down from 22:00, waking at 07:00), the
    /// overrides given (a pause, free time).
    struct TestClock {
        overrides: Overrides,
    }

    impl TestClock {
        fn new() -> TestClock {
            TestClock { overrides: Overrides::default() }
        }
    }

    fn week() -> Vec<AdminWindow> {
        ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect()
    }

    impl TimeSource for TestClock {
        fn mode(&self, at: &Zoned) -> Mode {
            let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
            crate::quiet::mode(&week(), &crate::vacations::DaysOff::default(), &self.overrides, &Blocks::of(&needs, &Days::default(), &[], at), at)
        }

        fn starts(&self, from: &Zoned, until: &Zoned) -> Vec<Zoned> {
            // Every five minutes, kept where what time it is changes.
            let mut out = Vec::new();
            let mut last = self.mode(from);
            let mut at = from.clone();
            while at.timestamp() < until.timestamp() {
                at = at.checked_add(jiff::Span::new().minutes(5)).unwrap();
                let mode = self.mode(&at);
                if (mode.time, mode.reason.clone()) != (last.time, last.reason.clone()) {
                    out.push(at.clone());
                    last = mode;
                }
            }
            out
        }
    }

    fn never_slot(_: &Zoned) -> bool {
        false
    }

    /// The matrix of what reaches you as usual, but the neutral in leisure on
    /// mail and messages too (as these tests' people come then).
    fn usual() -> &'static Attention {
        static USUAL: std::sync::OnceLock<Attention> = std::sync::OnceLock::new();
        USUAL.get_or_init(|| {
            let mut matrix = Attention::usual();
            for channel in [Channel::Mail, Channel::Messages] {
                matrix.set(Row::People(channel, Person::Neutral), Column::Leisure, Level::Now).unwrap();
            }
            matrix
        })
    }

    fn ask<'a>(now: &'a Zoned, clock: &'a TestClock, area: Option<Area>, gate: Option<Gate>) -> Ask<'a> {
        static GATHERED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let gathered = GATHERED.get_or_init(|| vec!["09:00".into(), "13:00".into(), "18:00".into()]);
        Ask { reachable: None, through: None, silenced: false, now, clock, attention: usual(), gathered, area, gate, slot_at: &never_slot, nothing: false, also: &[], sources: &[], circle: false }
    }

    fn posted(json: &str) -> Posted {
        serde_json::from_str(json).unwrap()
    }

    fn until_of(d: Decision) -> String {
        d.until.map(|u| jiff::Timestamp::from_second(u).unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Paris").unwrap()).datetime().to_string()).unwrap_or_default()
    }

    // Fixtures, as AppNotes.java hands them (invented people and numbers).
    const SMS_NUMBER: &str = r#"{"key":"0|com.google.android.apps.messaging|1|sms|10001","package":"com.google.android.apps.messaging","app":"Messages","category":"msg","template":"android.app.Notification$MessagingStyle","title":"+262 6 39 98 01 01","text":"Tu es où ?","messages":[{"sender":{"name":"+262 6 39 98 01 01","key":"+262639980101"},"text":"Tu es où ?"}],"sms_app":true,"shortcut":"conv-41"}"#;
    const SMS_CONTACT: &str = r#"{"key":"0|com.google.android.apps.messaging|2|sms|10001","package":"com.google.android.apps.messaging","app":"Messages","category":"msg","template":"android.app.Notification$MessagingStyle","title":"Maman","messages":[{"sender":{"name":"Maman","uri":"tel:%2B262639980102"},"text":"Rappelle-moi"}],"sms_app":true}"#;
    const SMS_SENDER_ID: &str = r#"{"key":"0|foundation.e.message|3|null|10002","package":"foundation.e.message","app":"Message","title":"AMELI","text":"Votre attestation est disponible dans votre compte.","messages":[{"sender":{"name":"AMELI"},"text":"Votre attestation est disponible dans votre compte."}],"sms_app":true}"#;
    const SMS_SHORT: &str = r#"{"key":"0|foundation.e.message|4|null|10002","package":"foundation.e.message","app":"Message","title":"38015","text":"Votre colis arrive demain entre 9h et 13h.","sms_app":true}"#;
    const SMS_CODE: &str = r#"{"key":"0|foundation.e.message|5|null|10002","package":"foundation.e.message","app":"Message","title":"BANQUE","text":"Votre code de vérification : 482913. Ne le communiquez à personne.","sms_app":true}"#;
    const WHATSAPP_PERSON: &str = r#"{"key":"0|com.whatsapp|1|262639980103@s.whatsapp.net|10100","package":"com.whatsapp","app":"WhatsApp","category":"msg","template":"android.app.Notification$MessagingStyle","title":"Jeanne Martin","shortcut":"262639980103@s.whatsapp.net","is_conversation":true,"messages":[{"sender":{"name":"Jeanne Martin","key":"1","uri":"content://com.android.contacts/contacts/lookup/0r1-ABC/1","numbers":["+262 6 39 98 01 03"]},"text":"On se voit demain ?"}]}"#;
    const WHATSAPP_GROUP: &str = r#"{"key":"0|com.whatsapp|1|120363000000000001@g.us|10100","package":"com.whatsapp","app":"WhatsApp","category":"msg","template":"android.app.Notification$MessagingStyle","title":"École Jules Ferry","conversation":"École Jules Ferry","group_conversation":true,"shortcut":"120363000000000001@g.us","is_conversation":true,"messages":[{"sender":{"name":"Mme Durand"},"text":"Sortie annulée demain, les enfants restent à l'école."}]}"#;
    const DISCORD_SERVER: &str = r##"{"key":"0|com.discord|7|null|10200","package":"com.discord","app":"Discord","channel":"messages","channel_name":"Messages","category":"msg","group":"GROUP_MESSAGE_CREATE","template":"android.app.Notification$MessagingStyle","title":"Rust FR #général","conversation":"Rust FR #général","group_conversation":true,"shortcut":"110022003344556677","is_conversation":true,"messages":[{"sender":{"name":"ferris","key":"ferris"},"text":"Nouvelle version ce soir"}]}"##;
    const DISCORD_DM: &str = r#"{"key":"0|com.discord|8|null|10200","package":"com.discord","app":"Discord","channel":"dm","category":"msg","template":"android.app.Notification$MessagingStyle","title":"alice","shortcut":"110022003344556688","is_conversation":true,"messages":[{"sender":{"name":"alice","key":"alice"},"text":"tu as vu ?"}]}"#;
    const CHROME_SITE: &str = r#"{"key":"0|com.android.chrome|-1|p#https://forum.example.net#2|10300","package":"com.android.chrome","app":"Chrome","tag":"p#https://forum.example.net#2","channel":"web:https://forum.example.net;1759000000000","group":"Web:forum.example.net","title":"Nouvelle réponse","text":"Quelqu'un a répondu à votre sujet","sub":"forum.example.net"}"#;
    const FIREFOX_SITE: &str = r#"{"key":"0|org.mozilla.fennec_fdroid|5|a1b2|10301","package":"org.mozilla.fennec_fdroid","app":"Fennec","channel":"mozac.feature.webnotifications.generic.channel","title":"New post","text":"Your feed has news","sub":"news.example.com"}"#;
    const PROTON: &str = r#"{"key":"0|ch.protonmail.android|42|null|10400","package":"ch.protonmail.android","app":"Proton Mail","channel":"v7_email_channel_id","channel_name":"Emails","title":"Alice Martin","text":"Dîner vendredi","sub":"me@proton.example"}"#;
    const PROTON_LOGIN: &str = r#"{"key":"0|ch.protonmail.android|43|null|10400","package":"ch.protonmail.android","app":"Proton Mail","channel":"v7_login_channel_id","channel_name":"Login","title":"New sign-in to your account","text":"A new device signed in."}"#;
    const SHOP: &str = r#"{"key":"0|com.shop.example|1|null|10500","package":"com.shop.example","app":"Shop","category":"promo","channel":"offers","title":"-30 % sur les chaussures","text":"Jusqu'à dimanche seulement","alerted":true}"#;
    const BANK_CODE: &str = r#"{"key":"0|com.bank.example|1|null|10600","package":"com.bank.example","app":"Bank","title":"Your security code","text":"Your security code is 482913. It expires in 5 minutes."}"#;
    const BANK_APPROVAL: &str = r#"{"key":"0|com.bank.example|2|null|10600","package":"com.bank.example","app":"Banque","title":"Paiement en ligne","text":"Validez votre paiement de 42,00 € dans l'application."}"#;
    const REDACTED: &str = r#"{"key":"0|com.otp.example|1|null|10700","package":"com.otp.example","app":"Authenticator","title":"Authenticator","text":"Sensitive notification content hidden","redacted":true}"#;

    #[test]
    fn what_a_notification_is() {
        let choices = Choices::default();
        let talk = |json: &str| match classify(&posted(json), &choices) {
            Kind::People(t) => t,
            other => panic!("{other:?}"),
        };
        // SMS: a number is someone, a contact's tel: URI too; a sender id or a short code is an automaton.
        let sms = talk(SMS_NUMBER);
        assert_eq!((sms.via, sms.sms), (Channel::Messages, true));
        assert_eq!(sms.sender, Sender::Known { numbers: vec!["+262 6 39 98 01 01".into()], emails: vec![], contact: false, asked: false });
        assert_eq!(talk(SMS_CONTACT).sender, Sender::Known { numbers: vec!["+262639980102".into()], emails: vec![], contact: false, asked: false });
        assert_eq!(talk(SMS_SENDER_ID).sender, Sender::Named { name: "AMELI".into(), book: true });
        assert_eq!(classify(&posted(SMS_SHORT), &choices), Kind::Automaton { site: String::new() });
        assert_eq!(classify(&posted(SMS_CODE), &choices), Kind::Code);
        // WhatsApp: a person by the phone's address book; a group by its conversation.
        let jeanne = talk(WHATSAPP_PERSON);
        assert_eq!(jeanne.sender, Sender::Known { numbers: vec!["+262 6 39 98 01 03".into()], emails: vec![], contact: true, asked: false }, "the phone's contact");
        let school = talk(WHATSAPP_GROUP);
        let conversation = school.conversation.clone().unwrap();
        assert_eq!((conversation.title.as_str(), conversation.group), ("École Jules Ferry", true));
        assert_eq!(conversation.key, talk_key("com.whatsapp", "120363000000000001@g.us"));
        assert_eq!(school.sender, Sender::Named { name: "Mme Durand".into(), book: true });
        // A name alone, found in the phone's address book: WhatsApp's counts, Discord's does not.
        let by_name = r#"{"key":"k","package":"com.whatsapp","app":"WhatsApp","category":"msg","template":"android.app.Notification$MessagingStyle","title":"Paul","messages":[{"sender":{"name":"Paul","by_name":["+262 6 39 98 01 04"]},"text":"Salut"}]}"#;
        assert_eq!(talk(by_name).sender, Sender::Known { numbers: vec!["+262 6 39 98 01 04".into()], emails: vec![], contact: true, asked: false });
        let discord_by_name = by_name.replace("com.whatsapp", "com.discord");
        assert_eq!(talk(discord_by_name.as_str()).sender, Sender::Named { name: "Paul".into(), book: false });
        // A bot says it is one: an automaton. A six-digit short code is no phone number.
        let bot = r#"{"key":"b","package":"com.bank.example","app":"Bank","category":"msg","template":"android.app.Notification$MessagingStyle","title":"Assistant","messages":[{"sender":{"name":"Assistant","bot":true},"text":"Votre relevé est prêt."}]}"#;
        assert_eq!(classify(&posted(bot), &choices), Kind::Automaton { site: String::new() });
        assert_eq!(classify(&posted(r#"{"key":"s6","package":"foundation.e.message","title":"123456","text":"Votre colis est arrivé.","sms_app":true}"#), &choices), Kind::Automaton { site: String::new() });
        assert_eq!(number_in("06 39 98 01"), Some("06 39 98 01".into()), "eight digits");
        // The person's own replies, named by the app: neither who wrote nor a second writer.
        let replied = talk(r#"{"key":"r","package":"com.discord","category":"msg","user":{"name":"Me","key":"me"},"messages":[{"sender":{"name":"alice","key":"alice"},"text":"tu viens ?"},{"sender":{"name":"Me","key":"me"},"text":"oui"}]}"#);
        assert_eq!(replied.sender, Sender::Named { name: "alice".into(), book: false });
        assert!(!replied.conversation.unwrap().group);
        // Two people writing in a conversation the app does not call a group: a group all the same.
        let two = talk(r#"{"key":"t","package":"org.example.chat","category":"msg","conversation":"Voisins","messages":[{"sender":{"name":"Ana"},"text":"Bonjour"},{"sender":{"name":"Bob"},"text":"Salut"}]}"#);
        assert!(two.conversation.unwrap().group);
        // A missed call: the phone's names are the address book's.
        let missed = talk(r#"{"key":"m","package":"com.android.dialer","category":"missed_call","title":"Maman"}"#);
        assert_eq!((missed.via, missed.sender), (Channel::Calls, Sender::Named { name: "Maman".into(), book: true }));
        // An SMS app's plain notification: its title is the conversation.
        let plain = talk(r#"{"key":"k2","package":"com.android.mms","app":"SMS","title":"Paul","text":"Salut"}"#);
        assert_eq!(plain.conversation.map(|c| c.key), Some(talk_key("com.android.mms", "Paul")));
        // Discord: names anyone can take; a server's channel is a group, a direct message is not.
        let server = talk(DISCORD_SERVER);
        assert!(server.conversation.as_ref().unwrap().group);
        assert_eq!(server.sender, Sender::Named { name: "ferris".into(), book: false });
        let dm = talk(DISCORD_DM);
        assert_eq!((dm.conversation.as_ref().unwrap().group, dm.conversation.as_ref().unwrap().title.as_str()), (false, "alice"));
        // Browsers: the site, by Chromium's tag and channel, by Firefox's sub-text.
        assert_eq!(classify(&posted(CHROME_SITE), &choices), Kind::Automaton { site: "forum.example.net".into() });
        assert_eq!(classify(&posted(FIREFOX_SITE), &choices), Kind::Automaton { site: "news.example.com".into() });
        // Proton Mail: mail, a sender's name, the address it came to; its sign-ins never held.
        let proton = talk(PROTON);
        assert_eq!((proton.via, proton.to.as_str()), (Channel::Mail, "me@proton.example"));
        assert_eq!(proton.sender, Sender::Named { name: "Alice Martin".into(), book: false });
        assert_eq!(classify(&posted(PROTON_LOGIN), &choices), Kind::Code);
        // A shop's promotion: an automaton. A bank's code, its approval, a redacted copy: at once.
        assert_eq!(classify(&posted(SHOP), &choices), Kind::Automaton { site: String::new() });
        for json in [BANK_CODE, BANK_APPROVAL, REDACTED] {
            assert_eq!(classify(&posted(json), &choices), Kind::Code, "{json}");
        }
        let asked = |text: &str| is_code(&Posted { title: "Alice".into(), text: text.into(), ..Posted::default() });
        assert!(asked("Is this you signing in from Lyon?") && asked("Est-ce bien vous qui tentez une connexion ?"));
        assert!(!asked("Is this you on the photo? Haha") && !asked("C'est bien vous sur la photo ?"));
        // Your words: a German bank's approval, once its words are added.
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"fr\", \"en\"]\ncountries = [\"FR\"]\n[words.approvals.phrases]\nadd = [\"Zahlung freigeben\"]\n").unwrap();
        let german = Posted { title: "Bank".into(), text: "Bitte Zahlung freigeben in der App.".into(), ..Posted::default() };
        assert!(!is_code(&german) && super::is_code(&german, &crate::words::Words::of(&config)));
        // Never held: a call, an alarm, what runs, a summary, a reminder you set, Sioul's own.
        for json in [
            r#"{"package":"com.whatsapp","category":"call","title":"Jeanne"}"#,
            r#"{"package":"org.fossify.clock","category":"alarm","full_screen":true}"#,
            r#"{"package":"org.example.music","ongoing":true,"title":"A song"}"#,
            r#"{"package":"com.whatsapp","summary":true,"title":"3 messages"}"#,
            r#"{"package":"ws.xsoh.etar","category":"event","title":"Dentist at 14:00"}"#,
            r#"{"package":"com.aurelienpierre.sioul","title":"Taken"}"#,
        ] {
            assert_eq!(classify(&posted(json), &choices), Kind::Untouched, "{json}");
        }
        // The person's word for an app or a site comes first.
        let mut chosen = Choices::default();
        chosen.app.insert("com.discord".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        chosen.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::AtOnce, ..AppChoice::default() });
        chosen.site.insert("forum.example.net".into(), SiteChoice { at_once: true });
        assert_eq!(classify(&posted(DISCORD_DM), &chosen), Kind::Automaton { site: String::new() });
        assert_eq!(classify(&posted(SHOP), &chosen), Kind::AtOnce);
        assert_eq!(classify(&posted(CHROME_SITE), &chosen), Kind::AtOnce);
        // An app said to carry messages between people: its plain notifications too.
        chosen.app.insert("org.example.old.sms".into(), AppChoice { kind: AppKind::People, ..AppChoice::default() });
        let old = classify(&posted(r#"{"package":"org.example.old.sms","title":"+262 6 39 98 01 05","text":"Coucou"}"#), &chosen);
        assert!(matches!(old, Kind::People(Talk { sender: Sender::Known { .. }, .. })), "{old:?}");
    }

    /// Held apps phase 1, A1: a name anyone can take may only hold more (a
    /// restricted or blocked contact's name holds as theirs); any other name,
    /// a safe contact's included, says nothing of who wrote: none, judged as
    /// a contact's, never one of your people nor a stranger. An app that
    /// names people as the address book does is taken at its word.
    #[test]
    fn a_bare_name_is_nobody_known_unless_it_holds_more() {
        assert_eq!(named(Some(Who::Safe), true), Some(Who::Safe), "WhatsApp names people as the address book does");
        assert_eq!(named(Some(Who::Safe), false), None, "a safe contact's name in Signal or Discord: anyone's");
        assert_eq!(named(Some(Who::Neutral), false), None);
        assert_eq!(named(None, false), None, "a name in no card");
        assert_eq!(named(Some(Who::Restricted), false), Some(Who::Restricted), "a restricted contact's name holds");
        assert_eq!(named(Some(Who::Blocked), false), Some(Who::Blocked));
        assert_eq!(named(None, true), None, "the address book's name, in no card of Sioul's");
        // Judged as a contact, never a stranger; a missed call keeps the screening's reading.
        assert_eq!((unidentified_as(Channel::Messages), unidentified_as(Channel::Mail), unidentified_as(Channel::Calls)), (Who::Neutral, Who::Neutral, Who::Stranger));
    }

    /// Held apps phase 1, A1: who wrote, when Sioul cannot tell (nobody
    /// named, a name anyone can take, a number the phone's address book could
    /// not be asked about), is judged as a contact: a bare name in a chat app
    /// at 20:30 comes at once (a stranger's waited until the next working
    /// hour), at night it waits for waking, and what held it says so, without
    /// a name. A business's text named only stays gathered; a missed call
    /// from someone nobody knows is a stranger's as before.
    #[test]
    fn unknown_is_judged_as_a_contact_never_a_stranger() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let night = at("2026-10-06T23:30[Europe/Paris]");
        let decided = |json: &str, who: Option<Who>, now: &Zoned| decide(&classify(&posted(json), &choices), who, false, &choices, &ask(now, &clock, None, None));
        // A chat app's bare name, a safe contact's or anyone's: as a contact's message.
        assert_eq!(decided(DISCORD_DM, named(Some(Who::Safe), false), &evening), Decision::through(Why::Allowed));
        let held = decided(DISCORD_DM, None, &night);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T07:00:00"), "held in sleep, as a contact's");
        let said = cause("com.discord", &classify(&posted(DISCORD_DM), &choices), None, false, &choices, &ask(&night, &clock, None, None)).unwrap();
        assert!(said.unknown && said.columns == [Column::Sleep], "{said:?}");
        assert!(unidentified(&classify(&posted(DISCORD_DM), &choices), None));
        // A restricted contact's name holds as theirs.
        assert!(decided(DISCORD_DM, named(Some(Who::Restricted), false), &evening).until.is_some(), "restricted: held");
        assert!(!unidentified(&classify(&posted(DISCORD_DM), &choices), Some(Who::Restricted)));
        // Nobody named at all: the same.
        let nobody = r#"{"key":"u","package":"org.example.chat","category":"msg","template":"android.app.Notification$MessagingStyle","messages":[{"sender":{"name":" "},"text":"Bonjour"}]}"#;
        assert!(matches!(classify(&posted(nobody), &choices), Kind::People(Talk { sender: Sender::Unknown, .. })));
        assert_eq!(decided(nobody, None, &evening), Decision::through(Why::Allowed));
        // A business's text named only ("AMELI") is still gathered; never said unknown.
        assert_eq!(decided(SMS_SENDER_ID, None, &evening).why, Why::Gathered);
        assert!(!unidentified(&classify(&posted(SMS_SENDER_ID), &choices), None));
        // A missed call nobody knows: a stranger's, as the call screening reads it (calls are not touched).
        let missed = classify(&posted(r#"{"key":"m","package":"com.android.dialer","category":"missed_call","title":"+262 6 39 98 01 07"}"#), &choices);
        assert_eq!(decide(&missed, None, false, &choices, &ask(&evening, &clock, None, None)).why, Why::Waiting);
        assert!(!unidentified(&missed, None));
        // Worked out again, a message kept without a who: as a contact's; a missed call's as a stranger's.
        let kept = Held { app: "com.discord".into(), label: "Discord".into(), kind: "people".into(), via: "messages".into(), since: 0, until: 0, ..Held::default() };
        assert_eq!(again(&kept, &choices, &ask(&evening, &clock, None, None)), Decision::through(Why::Allowed));
        assert!(again(&Held { via: "calls".into(), ..kept }, &choices, &ask(&evening, &clock, None, None)).until.is_some());
    }

    /// Held apps phase 1, A2: `people` unset is worked out once, from what
    /// was ever chosen for other apps on this phone: on with an app, a
    /// conversation or a site chosen, or an app's or a conversation's own row
    /// by time; off with nothing, a person's own row aside. Unset, it holds
    /// as before; once worked out it is written, and read back.
    #[test]
    fn people_unset_is_worked_out_from_what_was_chosen_on_this_phone() {
        let usual = Attention::usual();
        let mut nothing = Choices::default();
        assert!(nothing.holds_people(), "unset: as before, until worked out");
        assert!(nothing.work_out_people(&usual) && nothing.people == Some(false) && !nothing.holds_people());
        assert!(!nothing.work_out_people(&usual), "once");
        let chose = |mut choices: Choices, attention: &Attention| {
            choices.work_out_people(attention);
            choices.people
        };
        let mut app = Choices::default();
        app.app.insert("com.discord".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        assert_eq!(chose(app, &usual), Some(true), "an app chosen");
        let mut talk = Choices::default();
        talk.conversation.insert("c1".into(), TalkChoice { through: Through::Always, ..TalkChoice::default() });
        assert_eq!(chose(talk, &usual), Some(true), "a conversation chosen");
        let mut site = Choices::default();
        site.site.insert("forum.example.net".into(), SiteChoice { at_once: true });
        assert_eq!(chose(site, &usual), Some(true), "a site chosen");
        for row in ["app.com.discord", "conversation.8c1f0e5a2b7d4c69"] {
            let mut rows = usual.clone();
            rows.set_source(row, Column::Work, Level::Now).unwrap();
            assert_eq!(chose(Choices::default(), &rows), Some(true), "{row}");
        }
        let mut theirs = usual.clone();
        theirs.set_source("person.contact:card-1", Column::Leisure, Level::Later).unwrap();
        assert_eq!(chose(Choices::default(), &theirs), Some(false), "a person's own row is set from their card, for every device");
        assert_eq!(chose(Choices { people: Some(true), ..Choices::default() }, &usual), Some(true), "set: kept");
        // Holding off: nothing held at all, people's messages neither.
        assert!(!Choices { hold: false, people: Some(true), ..Choices::default() }.holds_people());
        // Written once worked out, read back; unset is not written.
        let text = toml::to_string(&Choices { people: Some(false), ..Choices::default() }).unwrap();
        assert!(text.contains("people = false"), "{text}");
        assert_eq!(toml::from_str::<Choices>(&text).unwrap().people, Some(false));
        assert!(!toml::to_string(&Choices::default()).unwrap().contains("people"));
        assert_eq!(toml::from_str::<Choices>("hold = true\n").unwrap().people, None);
    }

    /// Held apps phase 1, A2: people's messages not held on this phone. A
    /// stranger's text in the evening, a contact's at night and a mail app's
    /// come at once, said as such, and nothing is said to hold them; the
    /// blocked stay held for good; a conversation set to gathered waits for
    /// its gathered time; a conversation, a person or an app with times of
    /// their own decides as before; a business's text named only, the
    /// automatons and a missed call as before. Worked out again, what was
    /// held comes, but the blocked's.
    #[test]
    fn with_people_off_a_person_s_message_comes_at_once_but_what_was_set_apart() {
        let clock = TestClock::new();
        let off = Choices { people: Some(false), ..Choices::default() };
        let (morning, evening, night) = (at("2026-10-06T10:00[Europe/Paris]"), at("2026-10-06T20:30[Europe/Paris]"), at("2026-10-06T23:30[Europe/Paris]"));
        let decided = |json: &str, who: Option<Who>, choices: &Choices, now: &Zoned| decide(&classify(&posted(json), choices), who, false, choices, &ask(now, &clock, None, None));
        assert_eq!(decided(SMS_NUMBER, Some(Who::Stranger), &off, &evening), Decision::through(Why::PeopleOff));
        assert_eq!(decided(WHATSAPP_PERSON, Some(Who::Neutral), &off, &night), Decision::through(Why::PeopleOff));
        assert_eq!(decided(PROTON, Some(Who::Stranger), &off, &night), Decision::through(Why::PeopleOff), "a mail app's alike");
        assert_eq!(Why::PeopleOff.id(), "people-off");
        assert!(cause("com.whatsapp", &classify(&posted(WHATSAPP_PERSON), &off), Some(Who::Neutral), false, &off, &ask(&night, &clock, None, None)).is_none(), "nothing holds it");
        assert_eq!(decided(SMS_CONTACT, Some(Who::Blocked), &off, &evening).why, Why::Never, "the blocked held for good");
        // A conversation set to gathered: its gathered time.
        let mut gathered_talk = off.clone();
        gathered_talk.conversation.insert(talk_key("com.whatsapp", "120363000000000001@g.us"), TalkChoice { through: Through::Gathered, ..TalkChoice::default() });
        let held = decided(WHATSAPP_GROUP, None, &gathered_talk, &morning);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Gathered, "2026-10-06T13:00:00"));
        // Its app's own row by time: as before.
        let dm = classify(&posted(DISCORD_DM), &off);
        let key = match &dm {
            Kind::People(t) => t.conversation.as_ref().map(|c| c.key.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        let rows = attention::source_rows("com.discord", &key);
        let mut work_only = usual().clone();
        for column in Column::ALL {
            work_only.set_source("app.com.discord", column, if column == Column::Work { Level::Now } else { Level::Later }).unwrap();
        }
        let sourced = Ask { attention: &work_only, sources: &rows, ..ask(&evening, &clock, None, None) };
        let held = decide(&dm, Some(Who::Stranger), false, &off, &sourced);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Times, "2026-10-07T09:00:00"), "its app's row decides");
        // A business's text named only and a shop: gathered as before; a missed call nobody knows: as before.
        assert_eq!(decided(SMS_SENDER_ID, None, &off, &evening).why, Why::Gathered);
        assert_eq!(decided(SHOP, None, &off, &evening).why, Why::Gathered);
        let missed = r#"{"key":"m","package":"com.android.dialer","category":"missed_call","title":"+262 6 39 98 01 07"}"#;
        assert_eq!(decided(missed, Some(Who::Stranger), &off, &evening).why, Why::Waiting);
        // People on: as before.
        let on = Choices { people: Some(true), ..Choices::default() };
        assert_eq!(decided(SMS_NUMBER, Some(Who::Stranger), &on, &evening).why, Why::Waiting);
        // Worked out again: a message held before comes, the blocked's stays.
        let kept = Held { app: "com.whatsapp".into(), label: "WhatsApp".into(), kind: "people".into(), via: "messages".into(), who: "stranger".into(), since: 0, until: 0, ..Held::default() };
        assert_eq!(again(&kept, &off, &ask(&evening, &clock, None, None)), Decision::through(Why::PeopleOff));
        assert_eq!(again(&Held { who: "blocked".into(), ..kept }, &off, &ask(&evening, &clock, None, None)).why, Why::Never);
    }

    /// Held apps phase 1, A2: a conversation set to never stays held with
    /// people's messages not held, decided or worked out again.
    #[test]
    fn a_conversation_set_to_never_is_still_held_with_people_off() {
        let clock = TestClock::new();
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let school = talk_key("com.whatsapp", "120363000000000001@g.us");
        let mut never = Choices { people: Some(false), ..Choices::default() };
        never.conversation.insert(school.clone(), TalkChoice { through: Through::Never, ..TalkChoice::default() });
        let group = classify(&posted(WHATSAPP_GROUP), &never);
        assert_eq!(decide(&group, Some(Who::Safe), false, &never, &ask(&evening, &clock, None, None)).why, Why::Never);
        assert_eq!(cause("com.whatsapp", &group, Some(Who::Safe), false, &never, &ask(&evening, &clock, None, None)), Some(Cause { for_good: true, ..Cause::default() }));
        let kept = Held { app: "com.whatsapp".into(), label: "WhatsApp".into(), kind: "never".into(), via: "messages".into(), who: "safe".into(), group: true, conversation: school, since: 0, until: 0, ..Held::default() };
        assert_eq!(again(&kept, &never, &ask(&evening, &clock, None, None)).why, Why::Never);
    }

    /// Held apps phase 1, A3: a stranger's message in leisure (a Saturday,
    /// 10:30) comes at the next gathered time, 13:00, never at Monday's first
    /// working hour as before, and the hold says so; one arriving in the
    /// minute of a gathering comes with it; at night it waits for waking,
    /// then for the first gathering; under do-not-disturb (until 14:00) it
    /// waits for its end, then for the next gathering; a restricted sender's
    /// row is the person's own restriction, unchanged: Monday; your contacts
    /// at once, as usual, and at the gathered times with Quieter, groups too.
    #[test]
    fn a_stranger_s_message_in_leisure_comes_at_the_next_gathered_time() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_NUMBER), &choices);
        let saturday = at("2026-10-10T10:30[Europe/Paris]");
        let decided = |who: Who, ask: &Ask| decide(&sms, Some(who), false, &choices, ask);
        let held = decided(Who::Stranger, &ask(&saturday, &clock, None, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-10T13:00:00"), "not Monday 09:00");
        assert_eq!(cause(&posted(SMS_NUMBER).package, &sms, Some(Who::Stranger), false, &choices, &ask(&saturday, &clock, None, None)), Some(Cause { gathered: Some(Gathering::Time), columns: vec![Column::Leisure], ..Cause::default() }));
        assert_eq!(decided(Who::Stranger, &ask(&at("2026-10-10T13:00:20[Europe/Paris]"), &clock, None, None)), Decision::through(Why::Allowed), "in the minute of a gathering");
        assert_eq!(until_of(decided(Who::Stranger, &ask(&at("2026-10-10T23:30[Europe/Paris]"), &clock, None, None))), "2026-10-11T09:00:00", "waking, then the first gathering");
        let gate = Gate { until: Some(at("2026-10-10T14:00[Europe/Paris]").timestamp().as_second()) };
        assert_eq!(until_of(decided(Who::Stranger, &ask(&saturday, &clock, None, Some(gate)))), "2026-10-10T18:00:00", "do-not-disturb's end, then the next gathering");
        assert_eq!(until_of(decided(Who::Restricted, &ask(&saturday, &clock, None, None))), "2026-10-12T09:00:00", "restricted: unchanged");
        assert_eq!(decided(Who::Neutral, &ask(&saturday, &clock, None, None)), Decision::through(Why::Allowed));
        let quieter = attention::Preset::Quieter.matrix();
        let quiet = Ask { attention: &quieter, ..ask(&saturday, &clock, None, None) };
        assert_eq!(until_of(decided(Who::Neutral, &quiet)), "2026-10-10T13:00:00", "Quieter: your contacts at the gathered times");
        let group = classify(&posted(WHATSAPP_GROUP), &choices);
        assert_eq!(until_of(decide(&group, Some(Who::Safe), false, &choices, &quiet)), "2026-10-10T13:00:00", "Quieter: groups too");
    }

    /// Held apps phase 1, A3: a person's message held until a gathered time
    /// its row gathers it at, brought back a few minutes late (a window moved,
    /// Android's own timer as the safety net), still comes with that
    /// gathering, decided or worked out again; past a quarter of an hour it
    /// waits for the next. One held until waking and brought back late waits
    /// for the first gathering, as it would have; one whose row no longer
    /// gathers it now is as decided.
    #[test]
    fn a_person_s_message_brought_back_late_still_comes_with_its_gathering() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_NUMBER), &choices);
        let one = at("2026-10-10T13:00[Europe/Paris]").timestamp().as_second();
        let held = Held { app: "com.google.android.apps.messaging".into(), label: "Messages".into(), kind: "people".into(), via: "messages".into(), who: "stranger".into(), since: one - 3600, until: one, ..Held::default() };
        for (late, comes) in [("2026-10-10T13:04:00[Europe/Paris]", true), ("2026-10-10T13:16:00[Europe/Paris]", false)] {
            let now = at(late);
            let asked = ask(&now, &clock, None, None);
            let stamp = now.timestamp().as_second();
            let decided = decide(&sms, Some(Who::Stranger), false, &choices, &asked).on_time(&held, stamp, gathers_held_now(&held, &asked));
            assert_eq!(decided.until.is_none(), comes, "{late}: {decided:?}");
            let again = again(&held, &choices, &asked).on_time(&held, stamp, gathers_held_now(&held, &asked));
            assert_eq!(again.until.is_none(), comes, "{late}, worked out again: {again:?}");
            if comes {
                assert_eq!(decided.why, Why::Allowed);
            }
        }
        let waking = Held { until: at("2026-10-11T07:00[Europe/Paris]").timestamp().as_second(), ..held.clone() };
        let now = at("2026-10-11T07:05[Europe/Paris]");
        let asked = ask(&now, &clock, None, None);
        assert!(!gathers_held_now(&waking, &asked), "07:00 is no gathered time");
        assert_eq!(until_of(decide(&sms, Some(Who::Stranger), false, &choices, &asked).on_time(&waking, now.timestamp().as_second(), gathers_held_now(&waking, &asked))), "2026-10-11T09:00:00");
        assert!(!gathers_held_now(&Held { who: "restricted".into(), ..held.clone() }, &ask(&at("2026-10-10T13:04:00[Europe/Paris]"), &clock, None, None)), "a restricted's row holds them now");
    }

    /// Held apps phase 1, A1: whether the phone's address book could be asked
    /// travels with each sender (`Posted::contacts`, absent: it could not).
    #[test]
    fn whether_the_phone_s_book_was_asked_travels_with_the_sender() {
        let choices = Choices::default();
        let sender = |json: &str| match classify(&posted(json), &choices) {
            Kind::People(talk) => talk.sender,
            other => panic!("{other:?}"),
        };
        let asked = SMS_NUMBER.replacen("\"sms_app\":true", "\"sms_app\":true,\"contacts\":true", 1);
        assert_eq!(sender(&asked), Sender::Known { numbers: vec!["+262 6 39 98 01 01".into()], emails: vec![], contact: false, asked: true });
        assert_eq!(sender(SMS_NUMBER), Sender::Known { numbers: vec!["+262 6 39 98 01 01".into()], emails: vec![], contact: false, asked: false }, "an older listener: not asked");
        // Java found the tel: number in the phone's address book: its numbers, a contact.
        let found = r#"{"key":"k","package":"org.example.chat","category":"msg","contacts":true,"messages":[{"sender":{"name":"Noa","uri":"tel:%2B33199001234","numbers":["+33 1 99 00 12 34"]},"text":"Salut"}]}"#;
        assert!(matches!(sender(found), Sender::Known { contact: true, asked: true, .. }));
    }

    #[test]
    fn who_and_when_decide() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let kind = |json: &str| classify(&posted(json), &choices);
        // Tuesday 6 October 2026, 10:00: working hours.
        let morning = at("2026-10-06T10:00[Europe/Paris]");
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let night = at("2026-10-06T23:30[Europe/Paris]");
        let decide_at = |json: &str, who: Option<Who>, now: &Zoned| decide(&kind(json), who, false, &choices, &ask(now, &clock, None, None));
        // A stranger's SMS: now in work time; in the evening, held until work starts on Wednesday.
        assert_eq!(decide_at(SMS_NUMBER, Some(Who::Stranger), &morning), Decision::through(Why::Allowed));
        let held = decide_at(SMS_NUMBER, Some(Who::Stranger), &evening);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T09:00:00"));
        // Someone in the address book: in the evening yes, during the night no, until… leisure at waking.
        assert_eq!(decide_at(WHATSAPP_PERSON, Some(Who::Neutral), &evening), Decision::through(Why::Allowed));
        let held = decide_at(WHATSAPP_PERSON, Some(Who::Neutral), &night);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T07:00:00"));
        // Safe people in the evening; in the night held until waking (docs/attention.md, Q4: before, let through);
        // on the Always through list, at once; the blocked held for good, on the list or not.
        assert_eq!(decide_at(SMS_CONTACT, Some(Who::Safe), &evening), Decision::through(Why::Allowed));
        let held = decide_at(SMS_CONTACT, Some(Who::Safe), &night);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T07:00:00"));
        assert_eq!(decide(&kind(SMS_CONTACT), Some(Who::Safe), true, &choices, &ask(&night, &clock, None, None)), Decision::through(Why::Allowed));
        assert_eq!(decide_at(SMS_CONTACT, Some(Who::Blocked), &morning).why, Why::Never);
        assert_eq!(decide(&kind(SMS_CONTACT), Some(Who::Blocked), true, &choices, &ask(&morning, &clock, None, None)).why, Why::Never);
        // A business's SMS id nobody knows: gathered; the same name found in a card: a person.
        let ameli = decide_at(SMS_SENDER_ID, None, &morning);
        assert_eq!((ameli.why, until_of(ameli).as_str()), (Why::Gathered, "2026-10-06T13:00:00"));
        assert_eq!(decide_at(SMS_SENDER_ID, Some(Who::Neutral), &morning), Decision::through(Why::Allowed));
        // A group: its own row, whoever wrote in it; in the evening at once (decision 14 of 18 October
        // 2026: a group of friends on a Saturday), in the night held until waking.
        assert_eq!(decide_at(WHATSAPP_GROUP, Some(Who::Safe), &evening), Decision::through(Why::Allowed));
        let group = decide_at(WHATSAPP_GROUP, Some(Who::Safe), &night);
        assert_eq!((group.why, until_of(group).as_str()), (Why::Waiting, "2026-10-07T07:00:00"));
        // The school's group let through always: in the evening and in the night.
        let mut chosen = Choices::default();
        let school = talk_key("com.whatsapp", "120363000000000001@g.us");
        chosen.conversation.insert(school.clone(), TalkChoice { through: Through::Always, title: "École Jules Ferry".into(), app: "WhatsApp".into() });
        for now in [&evening, &night] {
            assert_eq!(decide(&kind(WHATSAPP_GROUP), None, false, &chosen, &ask(now, &clock, None, None)), Decision::through(Why::Always));
        }
        // Blocked beats Always through (Q3): a blocked person writing there is held (before: let through).
        assert_eq!(decide(&kind(WHATSAPP_GROUP), Some(Who::Blocked), false, &chosen, &ask(&evening, &clock, None, None)).why, Why::Never);
        // A noisy group gathered, another never.
        chosen.conversation.insert(school.clone(), TalkChoice { through: Through::Gathered, ..TalkChoice::default() });
        let gathered = decide(&kind(WHATSAPP_GROUP), None, false, &chosen, &ask(&morning, &clock, None, None));
        assert_eq!((gathered.why, until_of(gathered).as_str()), (Why::Gathered, "2026-10-06T13:00:00"));
        chosen.conversation.insert(school, TalkChoice { through: Through::Never, ..TalkChoice::default() });
        assert_eq!(decide(&kind(WHATSAPP_GROUP), None, false, &chosen, &ask(&morning, &clock, None, None)).why, Why::Never);
        // Codes and untouched ones come whatever the time; holding off, everything comes.
        assert_eq!(decide_at(BANK_CODE, None, &night), Decision::through(Why::Code));
        let off = Choices { hold: false, ..Choices::default() };
        assert_eq!(decide(&kind(SHOP), None, false, &off, &ask(&night, &clock, None, None)), Decision::through(Why::Off));
        // An app at once comes as Sioul's own notifications: now in the evening, at waking in the night.
        let mut at_once = Choices::default();
        at_once.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::AtOnce, ..AppChoice::default() });
        let shop = classify(&posted(SHOP), &at_once);
        assert_eq!(decide(&shop, None, false, &at_once, &ask(&evening, &clock, None, None)), Decision::through(Why::AtOnce));
        let waking = decide(&shop, None, false, &at_once, &ask(&night, &clock, None, None));
        assert_eq!((waking.why, until_of(waking).as_str()), (Why::AtOnce, "2026-10-07T07:00:00"));
    }

    /// The text of 24 November 2026 (its shape, an invented code, amount and
    /// shop): a payment service's code from a short number, the code before
    /// its word. A code: let through at every time, in a pause, in Free time
    /// and under do-not-disturb, whatever its conversation's, its app's or a
    /// person's rows say; never gathered as a short number's text. A text from
    /// the same short number that only looks like a code is gathered as before.
    #[test]
    fn a_payment_code_from_a_short_number_comes_at_every_time() {
        let payment = r#"{"key":"0|foundation.e.message|7|null|10123","package":"foundation.e.message","app":"Message","channel":"notifications_default","category":"msg","title":"36123","text":"ExamplePay: 482913 est le code de votre transaction de 23,90 EUR chez Boutique Exemple. Gardez ce code pour vous","sms_app":true,"intercepted":true}"#;
        let english = payment.replace("est le code de votre transaction de 23,90 EUR chez Boutique Exemple. Gardez ce code pour vous", "is the code for your transaction of 23.90 EUR at Example Shop. Keep this code to yourself");
        let parcel = payment.replace("ExamplePay: 482913 est le code de votre transaction de 23,90 EUR chez Boutique Exemple. Gardez ce code pour vous", "Votre colis 48291357 sera livré demain entre 9 h et 13 h.");
        let words = crate::words::Words::builtin_ref();
        let clock = TestClock::new();
        let paused = TestClock { overrides: Overrides { paused_since: Some(at("2026-10-06T08:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let free = TestClock { overrides: Overrides { free_since: Some(at("2026-10-06T15:00[Europe/Paris]").timestamp().as_second()), free_nothing: Some(true), ..Overrides::default() } };
        // Every app and conversation row saying no: the app an automaton's, its conversation never.
        let mut chosen = Choices::default();
        chosen.app.insert("foundation.e.message".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        for json in [payment, english.as_str()] {
            let p = posted(json);
            assert!(super::is_code(&p, words), "{json}");
            assert_eq!(code_of(&p, words).and_then(|c| c.code).as_deref(), Some("482913"));
            for choices in [&Choices::default(), &chosen] {
                let kind = classify(&p, choices);
                assert_eq!(kind, Kind::Code);
                // Work, leisure in the evening, sleep, the night, a meal, a pause, Free time's "Nothing at all".
                for (time, clock) in [("2026-10-06T10:00", &clock), ("2026-10-06T21:40", &clock), ("2026-10-06T23:30", &clock), ("2026-10-06T03:00", &clock), ("2026-10-06T12:30", &clock), ("2026-10-06T21:40", &paused), ("2026-10-06T16:00", &free)] {
                    let now = at(&format!("{time}[Europe/Paris]"));
                    for dnd in [false, true] {
                        for who in [None, Some(Who::Stranger), Some(Who::Restricted)] {
                            assert_eq!(decide(&kind, who, false, choices, &ask(&now, clock, None, dnd.then_some(Gate { until: None }))), Decision::through(Why::Code), "{time} do-not-disturb {dnd} {who:?}");
                        }
                    }
                }
            }
        }
        // The same short number, no code: an automaton's, gathered until 09:00 at night.
        let p = posted(&parcel);
        assert!(!super::is_code(&p, words));
        let kind = classify(&p, &Choices::default());
        assert_eq!(kind, Kind::Automaton { site: String::new() });
        let held = decide(&kind, None, false, &Choices::default(), &ask(&at("2026-10-06T21:40[Europe/Paris]"), &clock, None, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Gathered, "2026-10-07T09:00:00"));
    }

    /// The review of 28 November 2026, F2: a texting app's short number,
    /// named by its digits alone (title, or its message's sender), is an
    /// automaton's for `classify`, and, judged with its words left aside
    /// (`classify_sender`), the number it is, so that the blocked list holds
    /// its texts, its codes among them; a sender id ("AMELI") stays a name.
    #[test]
    fn a_short_number_is_judged_as_its_number() {
        let none = Choices::default();
        let titled = posted(SMS_SHORT);
        let messaged = posted(r#"{"key":"0|foundation.e.message|8|null|10125","package":"foundation.e.message","app":"Message","category":"msg","title":"36111","text":"Votre code de validation est 482913.","messages":[{"sender":{"name":"36111"},"text":"Votre code de validation est 482913."}],"sms_app":true,"contacts":true}"#);
        for (p, number, asked) in [(&titled, "38015", false), (&messaged, "36111", true)] {
            assert!(matches!(beside_its_words(p, &none, false), Kind::Automaton { .. }), "{number}");
            let Kind::People(talk) = classify_sender(p, &none) else { panic!("{number}: a person's message") };
            assert_eq!(talk.sender, Sender::Known { numbers: vec![number.to_string()], emails: Vec::new(), contact: false, asked }, "{number}");
            assert!(talk.sms);
        }
        assert!(matches!(classify(&titled, &none), Kind::Automaton { .. }), "as before for everything else");
        let Kind::People(talk) = classify_sender(&posted(SMS_SENDER_ID), &none) else { panic!("a sender id") };
        assert_eq!(talk.sender, Sender::Named { name: "AMELI".into(), book: true });
    }

    /// Review of 25 November 2026, must-fix 1 (b): a texting app's title that
    /// is only a number names who wrote, never a code: beside "ce code" or a
    /// code's phrase with no code, the short number is not taken for one.
    #[test]
    fn a_short_number_is_never_the_code() {
        for text in ["Merci pour votre achat. Conservez ce code de suivi : 6A12345678901.", "ExamplePay : ne communiquez jamais votre code de sécurité."] {
            for title in ["36123", "+33 6 12 34 56 78"] {
                let json = serde_json::json!({ "key": "0|foundation.e.message|7|null|10123", "package": "foundation.e.message", "app": "Message", "category": "msg", "title": title, "text": text, "sms_app": true }).to_string();
                let p = posted(&json);
                assert!(!is_code(&p), "{title}: {text}");
                assert_eq!(code_of(&p, crate::words::Words::builtin_ref()), None, "{title}: {text}");
            }
        }
        // Another app's title still reads as it did: a chat's subject may hold its code.
        let chat = posted(r#"{"key":"k","package":"org.example.chat","title":"482913 est votre code Exemple","text":"Bienvenue"}"#);
        assert!(is_code(&chat));
    }

    /// Review of 25 November 2026, should-fix 2: a conversation's
    /// notification is read for its newest message of someone else alone:
    /// a code before a payment's notice is no code any more; a promotion
    /// before a code takes nothing from it; of two codes, the newer.
    #[test]
    fn a_conversation_is_read_for_its_newest_message() {
        let words = crate::words::Words::builtin_ref();
        // Two messages of the same short number, each with the time Java hands (ms), in the order given.
        let listed = |messages: &[(&str, i64)]| {
            let messages: Vec<serde_json::Value> = messages.iter().map(|(text, at)| serde_json::json!({ "text": text, "sender": { "name": "36123" }, "at": at })).collect();
            posted(&serde_json::json!({
                "key": "0|foundation.e.message|7|null|10123", "package": "foundation.e.message", "app": "Message", "category": "msg",
                "template": "android.app.Notification$MessagingStyle", "title": "36123", "text": messages.last().map_or("", |m| m["text"].as_str().unwrap_or("")), "sms_app": true,
                "messages": messages,
            }).to_string())
        };
        let conversation = |older: &str, newest: &str| listed(&[(older, 1_795_553_000_000), (newest, 1_795_553_060_000)]);
        let code = "ExamplePay: 482913 est le code de votre transaction de 23,90 EUR chez Boutique Exemple.";
        let paid = conversation(code, "Votre paiement de 23,90 EUR a été accepté.");
        assert!(!super::is_code(&paid, words), "an older code does not make a later message one");
        assert_ne!(classify(&paid, &Choices::default()), Kind::Code);
        let after_promo = conversation("Profitez de -10 % avec le code promo EXEMPLE10.", code);
        assert_eq!(classify(&after_promo, &Choices::default()), Kind::Code, "an older promotion takes nothing from a code");
        assert_eq!(code_of(&after_promo, words).and_then(|c| c.code).as_deref(), Some("482913"));
        let two = conversation("222222 est le code de votre transaction de 23,90 EUR chez Boutique Exemple.", "Votre code de sécurité est 111111.");
        assert_eq!(code_of(&two, words).and_then(|c| c.code).as_deref(), Some("111111"), "the newer code");
        // The person's own reply after the code: the code is still the newest of someone else's.
        let mut replied = conversation("Bonjour", code);
        replied.messages.push(Message { sender: None, text: "Merci".into(), at: 1_795_553_120_000 });
        assert_eq!(code_of(&replied, words).and_then(|c| c.code).as_deref(), Some("482913"));
        assert_eq!(newest_from_others(&replied), [1]);
        // Found by its time, never by its place (review of 25 November 2026, second round, fix 4): the newest
        // listed first; and times that say nothing read the first and the last.
        let newest_first = listed(&[(code, 1_795_553_060_000), ("Profitez de -10 % avec le code promo EXEMPLE10.", 1_795_553_000_000)]);
        assert_eq!(classify(&newest_first, &Choices::default()), Kind::Code);
        assert_eq!(code_of(&newest_first, words).and_then(|c| c.code).as_deref(), Some("482913"));
        let untimed = listed(&[(code, 0), ("Votre paiement de 23,90 EUR a été accepté.", 0)]);
        assert_eq!(newest_from_others(&untimed), [0, 1]);
        assert_eq!(code_of(&untimed, words).and_then(|c| c.code).as_deref(), Some("482913"), "either may be the newest");
    }

    #[test]
    fn mail_and_areas() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let proton = classify(&posted(PROTON), &choices);
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let morning = at("2026-10-06T10:00[Europe/Paris]");
        // A name only, in Proton Mail: nobody Sioul can tell, judged as a contact (A1); to a work address,
        // in the evening: tomorrow's work.
        let who = named(Some(Who::Safe), false);
        let held = decide(&proton, who, false, &choices, &ask(&evening, &clock, Some(Area::WORK), None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T09:00:00"));
        // Someone known writing to a leisure address in work time: held until the evening's leisure.
        let held = decide(&proton, Some(Who::Neutral), false, &choices, &ask(&morning, &clock, Some(Area::LEISURE), None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-06T17:00:00"));
        // Safe people to an address for another time: held until then too (here lunch, a
        // leisure time), as Sioul's own notification of the same message waits (decision 2
        // of 13 November 2026); to an address for now, at once.
        let held = decide(&proton, Some(Who::Safe), false, &choices, &ask(&morning, &clock, Some(Area::LEISURE), None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-06T12:10:00"));
        assert_eq!(decide(&proton, Some(Who::Safe), false, &choices, &ask(&evening, &clock, Some(Area::LEISURE), None)).why, Why::Allowed);
        // An automaton for work: its gatherings in work time only.
        let shop = classify(&posted(SHOP), &choices);
        let held = decide(&shop, None, false, &choices, &ask(&evening, &clock, Some(Area::WORK), None));
        assert_eq!(until_of(held), "2026-10-07T09:00:00");
        // An app for leisure in work time: the 18:00 gathering, after work.
        let held = decide(&shop, None, false, &choices, &ask(&morning, &clock, Some(Area::LEISURE), None));
        assert_eq!(until_of(held), "2026-10-06T18:00:00");
    }

    #[test]
    fn gathered_times_across_midnight_sleep_and_pauses() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let shop = classify(&posted(SHOP), &choices);
        let when = |now: &str, clock: &TestClock| until_of(decide(&shop, None, false, &choices, &ask(&at(now), clock, None, None)));
        // n times a day: 09:00, 13:00, 18:00.
        assert_eq!(when("2026-10-06T08:00[Europe/Paris]", &clock), "2026-10-06T09:00:00");
        assert_eq!(when("2026-10-06T09:30[Europe/Paris]", &clock), "2026-10-06T13:00:00");
        assert_eq!(when("2026-10-06T13:20[Europe/Paris]", &clock), "2026-10-06T18:00:00");
        // After the last one, across midnight, to the first of the next day.
        assert_eq!(when("2026-10-06T18:30[Europe/Paris]", &clock), "2026-10-07T09:00:00");
        // Arriving within the minute of a gathering: it comes with it.
        assert_eq!(decide(&shop, None, false, &choices, &ask(&at("2026-10-06T13:00:30[Europe/Paris]"), &clock, None, None)), Decision::through(Why::Gathered));
        // A gathering in the night, or at lunch, is skipped: never while you sleep; meals are leisure, so 13:00 is free.
        let late = vec!["06:30".to_string(), "13:00".into(), "22:30".into()];
        let ask_late = |now: &'static str| {
            let now = Box::leak(Box::new(at(now)));
            Ask { reachable: None, through: None, silenced: false, now, clock: &clock, attention: usual(), gathered: &late, area: None, gate: None, slot_at: &never_slot, nothing: false, also: &[], sources: &[], circle: false }
        };
        assert_eq!(until_of(decide(&shop, None, false, &choices, &ask_late("2026-10-06T20:00[Europe/Paris]"))), "2026-10-07T13:00:00", "22:30 and 06:30 are asleep");
        // A pause: nothing gathered until it ends; asked again six hours on, brought back when it ends (`again`).
        let paused = TestClock { overrides: Overrides { paused_since: Some(at("2026-10-06T08:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let now = at("2026-10-06T08:30[Europe/Paris]");
        let held = decide(&shop, None, false, &choices, &ask(&now, &paused, None, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Gathered, "2026-10-06T14:30:00"));
        // Free time: automatons wait for it to end (the night's start ends it), then the next gathering.
        let free = TestClock { overrides: Overrides { free_since: Some(at("2026-10-06T15:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let held = decide(&shop, None, false, &choices, &ask(&at("2026-10-06T16:00[Europe/Paris]"), &free, None, None));
        assert_eq!(until_of(held), "2026-10-07T09:00:00", "18:00 falls in free time, which lasts until the night");
        // Do-not-disturb's switch until 18:30: the 18:00 gathering skipped.
        let gate = Gate { until: Some(at("2026-10-06T18:30[Europe/Paris]").timestamp().as_second()) };
        let held = decide(&shop, None, false, &choices, &ask(&at("2026-10-06T14:00[Europe/Paris]"), &clock, None, Some(gate)));
        assert_eq!(until_of(held), "2026-10-07T09:00:00");
        // A slot of time for you at 13:00: that gathering skipped.
        let slot = |z: &Zoned| z.date() == at("2026-10-06T00:00[Europe/Paris]").date() && z.hour() == 13;
        let now = at("2026-10-06T10:00[Europe/Paris]");
        let usual = vec!["09:00".to_string(), "13:00".into(), "18:00".into()];
        let with_slot = Ask { reachable: None, through: None, silenced: false, now: &now, clock: &clock, attention: self::usual(), gathered: &usual, area: None, gate: None, slot_at: &slot, nothing: false, also: &[], sources: &[], circle: false };
        assert_eq!(until_of(decide(&shop, None, false, &choices, &with_slot)), "2026-10-06T18:00:00");
        // No time that reads: three a day.
        assert_eq!(times_of(&["later".into()]).len(), 3);
        assert_eq!(times_of(&["8h30".into(), "08:30".into(), " 17:00 ".into()]).iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["08:30:00", "17:00:00"]);
    }

    #[test]
    fn do_not_disturb_lets_its_list_through() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_CONTACT), &choices);
        let morning = at("2026-10-06T10:00[Europe/Paris]");
        let gate = || Some(Gate { until: Some(at("2026-10-06T11:00[Europe/Paris]").timestamp().as_second()) });
        // Mum is Always through: she comes during focus; someone neutral waits for its end.
        assert_eq!(decide(&sms, Some(Who::Neutral), true, &choices, &ask(&morning, &clock, None, gate())).why, Why::Allowed);
        let held = decide(&sms, Some(Who::Neutral), false, &choices, &ask(&morning, &clock, None, gate()));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-06T11:00:00"));
        // A focus session without a known end: asked again in half an hour.
        let open = Some(Gate { until: None });
        let held = decide(&sms, Some(Who::Neutral), false, &choices, &ask(&morning, &clock, None, open));
        assert_eq!(until_of(held), "2026-10-06T10:30:00");
    }

    /// What held a notification, as the listener's line says it (`cause`):
    /// do-not-disturb by itself at work, the night, a text named only
    /// gathered, an automaton, an app or a conversation set to gathered, the
    /// blocked and Never for good, what it is for, its own row, Free time's
    /// "Nothing at all", a slot; nothing for what comes whatever the time. And
    /// whatever holds, something says why: at every hour, with or without
    /// do-not-disturb and a slot, for every fixture and every sender.
    #[test]
    fn what_held_one_is_said() {
        use crate::attention::Column as C;
        let clock = TestClock::new();
        let choices = Choices::default();
        let gathered = vec!["09:00".to_string(), "13:00".into(), "18:00".into()];
        let morning = at("2026-10-06T10:00[Europe/Paris]");
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let night = at("2026-10-06T23:30[Europe/Paris]");
        // What held a fixture, as the app asks it: its package, its kind with these choices.
        let said = |json: &str, who: Option<Who>, choices: &Choices, ask: &Ask| {
            let p = posted(json);
            cause(&p.package, &classify(&p, choices), who, false, choices, ask)
        };
        let columns = |columns: &[C]| Cause { columns: columns.to_vec(), ..Cause::default() };
        // A contact's text at work during a focus session: do-not-disturb alone holds it, until the session's end.
        let focus = ask(&morning, &clock, None, Some(Gate { until: Some(at("2026-10-06T10:50[Europe/Paris]").timestamp().as_second()) }));
        assert_eq!(until_of(decide(&classify(&posted(SMS_CONTACT), &choices), Some(Who::Neutral), false, &choices, &focus)), "2026-10-06T10:50:00");
        assert_eq!(said(SMS_CONTACT, Some(Who::Neutral), &choices, &focus), Some(columns(&[C::Dnd])));
        // In the night: the night. A stranger's text in the evening under do-not-disturb: both.
        assert_eq!(said(WHATSAPP_PERSON, Some(Who::Neutral), &choices, &ask(&night, &clock, None, None)), Some(columns(&[C::Sleep])));
        // A stranger's in the evening under do-not-disturb: do-not-disturb holds it (leisure would gather it: A3).
        assert_eq!(said(SMS_NUMBER, Some(Who::Stranger), &choices, &ask(&evening, &clock, None, Some(Gate { until: None }))), Some(columns(&[C::Dnd])));
        // A text named only that no card has: gathered as a business's, in the evening too; in the night, the night holds the gathering.
        let named = |columns: &[C]| Some(Cause { gathered: Some(Gathering::Named), columns: columns.to_vec(), ..Cause::default() });
        assert_eq!(said(SMS_SENDER_ID, None, &choices, &ask(&morning, &clock, None, None)), named(&[]));
        assert_eq!(said(SMS_SENDER_ID, None, &choices, &ask(&evening, &clock, None, None)), named(&[]));
        assert_eq!(said(SMS_SENDER_ID, None, &choices, &ask(&night, &clock, None, None)), named(&[C::Sleep]));
        // An automaton; an app you set as one; a conversation you set to gathered.
        let gathering = |json: &str, choices: &Choices| said(json, None, choices, &ask(&morning, &clock, None, None)).and_then(|c| c.gathered);
        assert_eq!(gathering(SHOP, &choices), Some(Gathering::Automaton));
        let mut set = Choices::default();
        set.app.insert("com.discord".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        assert_eq!(gathering(DISCORD_DM, &set), Some(Gathering::App));
        let school = talk_key("com.whatsapp", "120363000000000001@g.us");
        set.conversation.insert(school.clone(), TalkChoice { through: Through::Gathered, ..TalkChoice::default() });
        assert_eq!(gathering(WHATSAPP_GROUP, &set), Some(Gathering::Conversation));
        // The blocked and a conversation set to never: for good, and nothing more.
        let for_good = Some(Cause { for_good: true, ..Cause::default() });
        assert_eq!(said(SMS_CONTACT, Some(Who::Blocked), &choices, &ask(&morning, &clock, None, None)), for_good);
        set.conversation.insert(school, TalkChoice { through: Through::Never, ..TalkChoice::default() });
        assert_eq!(said(WHATSAPP_GROUP, Some(Who::Safe), &set, &ask(&morning, &clock, None, None)), for_good);
        // A mail to an address for leisure, in work time: what it is for, no column.
        assert_eq!(said(PROTON, Some(Who::Neutral), &choices, &ask(&morning, &clock, Some(Area::LEISURE), None)), Some(Cause { area: Some(Area::LEISURE), ..Cause::default() }));
        // Codes and what is never held: no cause at all.
        assert_eq!(said(BANK_CODE, None, &choices, &ask(&night, &clock, None, None)), None);
        // Its own row: Discord held in the evening by its app's row, a server's channel at work by its conversation's.
        let key = |json: &str| match classify(&posted(json), &choices) {
            Kind::People(t) => t.conversation.map(|c| c.key).unwrap_or_default(),
            _ => String::new(),
        };
        let dm_rows = attention::source_rows("com.discord", &key(DISCORD_DM));
        let server_rows = attention::source_rows("com.discord", &key(DISCORD_SERVER));
        let mut rows = usual().clone();
        rows.set_source("app.com.discord", C::Leisure, Level::Later).unwrap();
        rows.set_source(&server_rows[0], C::Work, Level::Later).unwrap();
        let own = Ask { reachable: None, through: None, silenced: false, now: &evening, clock: &clock, attention: &rows, gathered: &gathered, area: None, gate: None, slot_at: &never_slot, nothing: false, also: &[], sources: &dm_rows, circle: false };
        assert_eq!(said(DISCORD_DM, Some(Who::Safe), &choices, &own), Some(Cause { own: Some(Own::App), columns: vec![C::Leisure], ..Cause::default() }));
        let own = Ask { now: &morning, sources: &server_rows, ..own };
        assert_eq!(said(DISCORD_SERVER, Some(Who::Stranger), &choices, &own), Some(Cause { own: Some(Own::Conversation), columns: vec![C::Work], ..Cause::default() }));
        // A person's own row, between the conversation's and the app's: said as theirs (review of part 6, F6).
        let person_rows = attention::source_rows_with("com.discord", &key(DISCORD_DM), &["person.contact:card-1".to_string()]);
        let mut theirs = usual().clone();
        theirs.set_source("person.contact:card-1", C::Leisure, Level::Later).unwrap();
        let own = Ask { now: &evening, attention: &theirs, sources: &person_rows, ..own };
        assert_eq!(said(DISCORD_DM, Some(Who::Safe), &choices, &own), Some(Cause { own: Some(Own::Person), columns: vec![C::Leisure], ..Cause::default() }));
        // Free time's "Nothing at all": your safe people wait, and it says so.
        let free = TestClock { overrides: Overrides { free_since: Some(at("2026-10-06T15:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let afternoon = at("2026-10-06T16:00[Europe/Paris]");
        let nothing = Ask { reachable: None, through: None, silenced: false, now: &afternoon, clock: &free, attention: usual(), gathered: &gathered, area: None, gate: None, slot_at: &never_slot, nothing: true, also: &[], sources: &[], circle: false };
        assert_eq!(said(SMS_CONTACT, Some(Who::Safe), &choices, &nothing), Some(Cause { columns: vec![C::Free], nothing: true, ..Cause::default() }));
        // A slot of time for you at nine: an automaton waits it out.
        let in_slot = |z: &Zoned| z.hour() == 9;
        let nine = at("2026-10-06T09:20[Europe/Paris]");
        let slotted = Ask { reachable: None, through: None, silenced: false, now: &nine, clock: &clock, attention: usual(), gathered: &gathered, area: None, gate: None, slot_at: &in_slot, nothing: false, also: &[], sources: &[], circle: false };
        assert_eq!(said(SHOP, None, &choices, &slotted), Some(Cause { gathered: Some(Gathering::Automaton), columns: vec![C::Slot], ..Cause::default() }));
        // Whatever holds, something says why: every fixture, hour, sender, area, layer; an app at once
        // for work, which the matrix lets come in the night, held there by what it is for.
        let mut at_once = Choices::default();
        at_once.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::AtOnce, area: Some(Area::WORK), ..AppChoice::default() });
        let mut awake = usual().clone();
        awake.set(Row::Own(attention::Kind::AppAtOnce), C::Sleep, Level::Now).unwrap();
        let fixtures = [SMS_NUMBER, SMS_CONTACT, SMS_SENDER_ID, SMS_SHORT, WHATSAPP_PERSON, WHATSAPP_GROUP, DISCORD_SERVER, DISCORD_DM, CHROME_SITE, FIREFOX_SITE, PROTON, SHOP];
        // The test clock's times with no change looked for ahead: whether one waits is decided at now alone.
        struct AtNow<'a>(&'a TestClock);
        impl TimeSource for AtNow<'_> {
            fn mode(&self, at: &Zoned) -> Mode {
                self.0.mode(at)
            }
            fn starts(&self, _: &Zoned, _: &Zoned) -> Vec<Zoned> {
                Vec::new()
            }
        }
        let quick = AtNow(&clock);
        let mut held = 0;
        for (choices, matrix) in [(&Choices::default(), usual()), (&at_once, &awake)] {
            for fixture in fixtures {
                let p = posted(fixture);
                let kind = classify(&p, choices);
                for hour in ["03:00", "08:30", "09:20", "10:00", "12:30", "13:00", "17:30", "20:00", "22:30"] {
                    let now = at(&format!("2026-10-06T{hour}[Europe/Paris]"));
                    for (dnd, slot) in [(false, false), (true, false), (false, true)] {
                        let slot_at = move |z: &Zoned| slot && z.hour() == 9;
                        for area in [None, Some(Area::WORK), Some(Area::LEISURE)] {
                            for who in [None, Some(Who::Safe), Some(Who::Neutral), Some(Who::Restricted), Some(Who::Stranger), Some(Who::Blocked)] {
                                let ask = Ask { now: &now, clock: &quick, attention: matrix, gathered: &gathered, area, gate: dnd.then_some(Gate { until: None }), slot_at: &slot_at, nothing: false, also: &[], sources: &[], reachable: None, through: None, silenced: false, circle: false };
                                if decide(&kind, who, false, choices, &ask).until.is_none() {
                                    continue;
                                }
                                held += 1;
                                let c = cause(&p.package, &kind, who, false, choices, &ask).expect("a held one has a cause");
                                assert!(c.for_good || c.gathered.is_some() || c.own.is_some() || c.area.is_some() || !c.columns.is_empty(), "{fixture} {hour} {who:?} {area:?} dnd {dnd} slot {slot}: {c:?}");
                            }
                        }
                    }
                }
            }
        }
        assert!(held > 1_000, "{held} holds tried");
    }

    #[test]
    fn the_matrix_changes_when() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_CONTACT), &choices);
        let shop = classify(&posted(SHOP), &choices);
        let gathered = vec!["09:00".to_string(), "13:00".into(), "18:00".into()];
        let decided = |kind: &Kind, who: Option<Who>, listed: bool, matrix: &Attention, now: &Zoned, clock: &TestClock, gate: Option<Gate>| {
            decide(kind, who, listed, &choices, &Ask { reachable: None, through: None, silenced: false, now, clock, attention: matrix, gathered: &gathered, area: None, gate, slot_at: &never_slot, nothing: false, also: &[], sources: &[], circle: false })
        };
        let mut matrix = usual().clone();
        // Always through under do-not-disturb: at once whatever their row (Q2), as usual; their row's times with ☆.
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        let gate = || Some(Gate { until: Some(at("2026-10-06T21:00[Europe/Paris]").timestamp().as_second()) });
        assert_eq!(decided(&sms, Some(Who::Stranger), true, &matrix, &evening, &clock, gate()).why, Why::Allowed);
        matrix.set(Row::People(Channel::Messages, Person::Always), Column::Leisure, Level::As).unwrap();
        matrix.set(Row::People(Channel::Messages, Person::Always), Column::Dnd, Level::Through).unwrap();
        assert_eq!(decided(&sms, Some(Who::Stranger), true, &matrix, &evening, &clock, gate()).why, Why::Waiting, "a stranger's row in the evening");
        assert_eq!(decided(&sms, Some(Who::Neutral), true, &matrix, &evening, &clock, gate()).why, Why::Allowed, "the neutral come in leisure");
        assert_eq!(decided(&sms, Some(Who::Safe), false, &matrix, &evening, &clock, gate()).why, Why::Waiting, "not on the list: do-not-disturb holds them");
        // Messages from people in Free time: your safe people's come, as usual; held when you say so, until it ends
        // at the night, and the night holds them too (Q4: before, they came at 22:00): at waking.
        let free = TestClock { overrides: Overrides { free_since: Some(at("2026-10-06T15:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let afternoon = at("2026-10-06T16:00[Europe/Paris]");
        assert_eq!(decided(&sms, Some(Who::Safe), false, &matrix, &afternoon, &free, None).why, Why::Allowed, "as usual");
        matrix.set(Row::People(Channel::Messages, Person::Safe), Column::Free, Level::Later).unwrap();
        let held = decided(&sms, Some(Who::Safe), false, &matrix, &afternoon, &free, None);
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T07:00:00"));
        // Automatons not gathered in working hours: Tuesday's 09:00 and 13:00 skipped, 18:00 kept.
        let morning = at("2026-10-06T08:00[Europe/Paris]");
        assert_eq!(until_of(decided(&shop, None, false, &matrix, &morning, &clock, None)), "2026-10-06T09:00:00", "as usual");
        matrix.set(Row::Own(crate::attention::Kind::AppAutomatons), Column::Work, Level::Later).unwrap();
        assert_eq!(until_of(decided(&shop, None, false, &matrix, &morning, &clock, None)), "2026-10-06T18:00:00");
        // Time for you everywhere (Q12): the listener reads the slots, which hold automatons as the window's did.
        let in_slot = |z: &Zoned| z.hour() == 9;
        let slotted = Ask { reachable: None, through: None, silenced: false, now: &morning, clock: &clock, attention: usual(), gathered: &gathered, area: None, gate: None, slot_at: &in_slot, nothing: false, also: &[], sources: &[], circle: false };
        assert_eq!(until_of(decide(&shop, None, false, &choices, &slotted)), "2026-10-06T13:00:00");
        // "Nothing at all" in Free time: the safe wait too, Always through comes.
        let nothing = Ask { reachable: None, through: None, silenced: false, now: &afternoon, clock: &free, attention: usual(), gathered: &gathered, area: None, gate: None, slot_at: &never_slot, nothing: true, also: &[], sources: &[], circle: false };
        assert_eq!(decide(&sms, Some(Who::Safe), false, &choices, &nothing).why, Why::Waiting);
        assert_eq!(decide(&sms, Some(Who::Safe), true, &choices, &nothing).why, Why::Allowed);
        // A mail app's notification takes the Mail rows (Q5): a safe sender's at night waits for waking (before: let through).
        let proton = classify(&posted(PROTON), &choices);
        let night = at("2026-10-06T23:30[Europe/Paris]");
        let held = decide(&proton, Some(Who::Safe), false, &choices, &ask(&night, &clock, None, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Waiting, "2026-10-07T07:00:00"));
        // A missed call by the Calls row (Q23): a stranger's in work time, never at night.
        let missed = classify(&posted(r#"{"key":"m","package":"com.android.dialer","category":"missed_call","title":"+262 6 39 98 01 07"}"#), &choices);
        assert_eq!(decide(&missed, Some(Who::Stranger), false, &choices, &ask(&at("2026-10-06T10:00[Europe/Paris]"), &clock, None, None)).why, Why::Allowed);
        assert_eq!(decide(&missed, Some(Who::Stranger), false, &choices, &ask(&night, &clock, None, None)).why, Why::Waiting);
    }

    #[test]
    fn what_was_held_and_came_back() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let now = at("2026-10-06T10:00[Europe/Paris]");
        let stamp = now.timestamp().as_second();
        let mut ledger = Ledger::default();
        for json in [SHOP, DISCORD_SERVER, CHROME_SITE, WHATSAPP_GROUP] {
            let p = posted(json);
            let kind = classify(&p, &choices);
            let decision = decide(&kind, Some(Who::Stranger), false, &choices, &ask(&now, &clock, None, None));
            ledger.note(&p, &kind, Some(Who::Stranger), false, false, None, &decision, stamp);
        }
        // The shop's sounded while held: its channel to make silent.
        assert_eq!(ledger.apps["com.shop.example"].rang.keys().collect::<Vec<_>>(), ["offers"]);
        assert_eq!(ledger.conversations.len(), 2, "Discord's channel and the school's group");
        assert!(ledger.sites.contains_key("forum.example.net"));
        assert_eq!(ledger.held.len(), 2, "the shop and the site wait for 13:00; strangers write in work time");
        let tr = Translator::new("en");
        assert_eq!(porch_line(&tr, &ledger, &now), "Notifications held until 13:00: Chrome and Shop.");
        let fr = Translator::new("fr");
        assert_eq!(porch_line(&fr, &ledger, &now), "Notifications retenues jusqu’à 13:00\u{202f}: Chrome et Shop.");
        // Android brings them back at 13:00: they come, and the Porch says so for two hours.
        let one = at("2026-10-06T13:00[Europe/Paris]");
        let hash = key_hash(&posted(SHOP).key);
        assert!(ledger.returning(&hash, one.timestamp().as_second()) && !ledger.returning(&hash, stamp));
        ledger.came_back(&hash, one.timestamp().as_second());
        ledger.came_back(&key_hash(&posted(CHROME_SITE).key), one.timestamp().as_second() + 5);
        assert!(ledger.held.is_empty());
        assert_eq!(porch_line(&tr, &ledger, &one), "Back in your notifications at 13:00: Shop and Chrome.");
        assert_eq!(porch_line(&tr, &ledger, &at("2026-10-06T15:30[Europe/Paris]")), "");
        // Nothing of what the notifications said is kept: names of apps and conversations only.
        let text = toml::to_string(&ledger).unwrap();
        for said in ["chaussures", "Sortie", "Nouvelle version", "répondu", "+33", "Mme Durand", "ferris", "120363"] {
            assert!(!text.contains(said), "{said} kept: {text}");
        }
        assert!(text.contains("École Jules Ferry") && text.contains("Rust FR #général"), "{text}");
        // Kept a day, then forgotten; a conversation unseen for a week forgotten unless chosen for.
        let mut chosen = Choices::default();
        let school = talk_key("com.whatsapp", "120363000000000001@g.us");
        chosen.conversation.insert(school.clone(), TalkChoice { through: Through::Always, ..TalkChoice::default() });
        ledger.forget_old(stamp + 8 * 86_400, &chosen);
        assert!(ledger.back.is_empty());
        assert_eq!(ledger.conversations.keys().collect::<Vec<_>>(), [&school]);
    }

    /// The standing line in the shade (held apps phase 1, B1): the Porch's
    /// sentence, of what Android holds now alone, what will come back only
    /// (held for good never counts), apps' names, never who wrote nor a
    /// conversation; none when nothing waits. The switch is on unless turned
    /// off, and only "off" is written.
    #[test]
    fn the_standing_line_says_what_android_holds_by_app_only() {
        let now = at("2026-10-06T10:00[Europe/Paris]");
        let stamp = now.timestamp().as_second();
        let one = at("2026-10-06T13:00[Europe/Paris]").timestamp().as_second();
        let mut ledger = Ledger::default();
        let held = |label: &str, kind: &str, until: i64| Held { app: format!("org.example.{}", label.to_lowercase()), label: label.into(), kind: kind.into(), via: "messages".into(), who: "neutral".into(), conversation: "c-noa".into(), since: stamp - 60, until, ..Held::default() };
        ledger.held.insert("a".into(), held("Signal", "people", one));
        ledger.held.insert("b".into(), held("Shop", "gathered", one));
        ledger.held.insert("c".into(), held("WhatsApp", "never", stamp + FOR_GOOD));
        ledger.held.insert("d".into(), held("Discord", "people", one));
        ledger.conversations.insert("c-noa".into(), SeenTalk { app: "org.example.signal".into(), label: "Signal".into(), title: "Noa Martin".into(), group: false, seen: stamp });
        let tr = Translator::new("en");
        let all: std::collections::BTreeSet<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
        assert_eq!(held_line(&tr, &ledger, &all, &now).as_deref(), Some("Notifications held until 13:00: Discord, Shop and Signal."), "held for good never counts");
        // Discord's taken away by its app while held: Android no longer holds it, the line no longer names it.
        let some: std::collections::BTreeSet<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let line = held_line(&tr, &ledger, &some, &now).unwrap();
        assert_eq!(line, "Notifications held until 13:00: Shop and Signal.");
        for never in ["Noa", "Martin", "WhatsApp", "c-noa", "neutral"] {
            assert!(!line.contains(never), "{never} in {line}");
        }
        let fr = Translator::new("fr");
        assert_eq!(held_line(&fr, &ledger, &some, &now).as_deref(), Some("Notifications retenues jusqu’à 13:00\u{202f}: Shop et Signal."));
        // Only what is held for good, or nothing Android holds: no line.
        let never: std::collections::BTreeSet<String> = ["c".to_string()].into();
        assert_eq!(held_line(&tr, &ledger, &never, &now), None);
        assert_eq!(held_line(&tr, &ledger, &std::collections::BTreeSet::new(), &now), None);
        // Its time past (coming back now): no longer said as waiting.
        assert_eq!(held_line(&tr, &ledger, &some, &at("2026-10-06T13:00:30[Europe/Paris]")), None);
        // The Porch says the same sentence.
        assert!(porch_line(&tr, &ledger, &now).starts_with("Notifications held until 13:00: Discord, Shop and Signal."));
        // On unless turned off; only "off" written; a file of an older Sioul reads as on.
        assert!(Choices::default().shade);
        assert!(!toml::to_string(&Choices::default()).unwrap().contains("shade"));
        assert!(toml::to_string(&Choices { shade: false, ..Choices::default() }).unwrap().contains("shade = false"));
        assert!(toml::from_str::<Choices>("hold = true\npeople = false\n").unwrap().shade);
        assert!(!Choices { shade: false, ..Choices::default() }.chose_for_apps(usual()), "the line is no choice for other apps");
    }

    /// One sound at each return (held apps phase 1, B2): a person's message
    /// come back at its time is told once, never an automaton's nor one you
    /// let through yourself (a release, a conversation answered from a
    /// computer, holding or people's messages turned off), nor one still
    /// held. The notice's words: counted in words, "many" past twelve, apps'
    /// names only.
    #[test]
    fn a_person_s_message_back_at_its_time_is_told_once() {
        let talk = Held { app: "org.thoughtcrime.securesms".into(), label: "Signal".into(), kind: "people".into(), via: "messages".into(), who: "neutral".into(), ..Held::default() };
        let shop = Held { kind: "gathered".into(), label: "Shop".into(), ..Held::default() };
        for why in [Why::Allowed, Why::Times, Why::Always, Why::Again] {
            assert!(waited(&talk, &Decision::through(why)), "{why:?}");
        }
        for why in [Why::Released, Why::Answered, Why::Off, Why::PeopleOff] {
            assert!(!waited(&talk, &Decision::through(why)), "{why:?}: you are at a screen");
        }
        assert!(!waited(&talk, &Decision::held(1, Why::Waiting)), "held again: not come");
        assert!(!waited(&shop, &Decision::through(Why::Gathered)), "an automaton's gathering stays silent");
        assert!(!waited(&Held { kind: "never".into(), ..talk.clone() }, &Decision::through(Why::Allowed)));
        let apps = ["Signal".to_string(), "WhatsApp".to_string()];
        let tr = Translator::new("en");
        assert_eq!(waited_line(&tr, 4, &apps), "Four messages waited: Signal and WhatsApp.");
        assert_eq!(waited_line(&tr, 1, &apps[..1]), "One message waited: Signal.");
        assert_eq!(waited_line(&tr, 13, &apps), "Many messages waited: Signal and WhatsApp.");
        let fr = Translator::new("fr");
        assert_eq!(waited_line(&fr, 4, &apps), "Quatre messages ont attendu\u{202f}: Signal et WhatsApp.");
        assert_eq!(waited_line(&fr, 1, &apps[..1]), "Un message a attendu\u{202f}: Signal.");
    }

    /// After a restart (held apps phase 1, B3): what Android neither holds
    /// nor shows was lost, forgotten from the ledger; what would have come
    /// back is said once, by app, held for good forgotten without a word;
    /// what Android still holds or shows is kept. The words: counted in
    /// words, "many" past twelve, "open it" for one app, never who wrote.
    #[test]
    fn what_a_restart_lost_is_said_once_by_app() {
        let held = |app: &str, label: &str, kind: &str, since: i64| Held { app: app.into(), label: label.into(), kind: kind.into(), via: "messages".into(), who: "neutral".into(), conversation: "c-noa".into(), since, until: since + 3600, ..Held::default() };
        let mut ledger = Ledger::default();
        ledger.held.insert("a".into(), held("org.thoughtcrime.securesms", "Signal", "people", 10));
        ledger.held.insert("b".into(), held("org.thoughtcrime.securesms", "Signal", "people", 20));
        ledger.held.insert("c".into(), held("com.whatsapp", "WhatsApp", "never", 5));
        ledger.held.insert("d".into(), held("com.shop.example", "Shop", "gathered", 30));
        ledger.held.insert("e".into(), held("com.whatsapp", "WhatsApp", "people", 40));
        // Android still holds Shop's (its app posted it again at the start) and shows WhatsApp's.
        let present: std::collections::BTreeSet<String> = ["d", "e"].iter().map(|s| s.to_string()).collect();
        let lost = ledger.lost(&present);
        assert_eq!(lost.iter().map(|h| h.label.as_str()).collect::<Vec<_>>(), ["Signal", "Signal"], "held for good never said");
        assert_eq!(ledger.held.keys().collect::<Vec<_>>(), ["d", "e"], "the lost forgotten, held for good with them");
        assert!(ledger.lost(&present).is_empty(), "once");
        let tr = Translator::new("en");
        let signal = ["Signal".to_string()];
        let two = ["Signal".to_string(), "WhatsApp".to_string()];
        assert_eq!(lost_line(&tr, 2, &signal), "Before the restart, Sioul was holding two notifications from Signal: open it to read them.");
        assert_eq!(lost_line(&tr, 1, &signal), "Before the restart, Sioul was holding a notification from Signal: open it to read it.");
        assert_eq!(lost_line(&tr, 3, &two), "Before the restart, Sioul was holding three notifications from Signal and WhatsApp: open them to read them.");
        assert_eq!(lost_line(&tr, 20, &two), "Before the restart, Sioul was holding many notifications from Signal and WhatsApp: open them to read them.");
        let fr = Translator::new("fr");
        assert_eq!(lost_line(&fr, 2, &signal), "Avant le redémarrage, Sioul retenait deux notifications de Signal\u{202f}: ouvrez l’application pour les lire.");
        assert_eq!(lost_line(&fr, 20, &two), "Avant le redémarrage, Sioul retenait de nombreuses notifications de Signal et WhatsApp\u{202f}: ouvrez ces applications pour les lire.");
        for line in [lost_line(&tr, 2, &signal), lost_line(&fr, 3, &two)] {
            assert!(!line.contains("Noa") && !line.contains("c-noa"), "{line}");
        }
    }

    #[test]
    fn held_ones_worked_out_again() {
        let choices = Choices::default();
        let paused = TestClock { overrides: Overrides { paused_since: Some(at("2026-10-06T08:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let back = TestClock { overrides: Overrides { paused_since: Some(at("2026-10-06T08:00[Europe/Paris]").timestamp().as_second()), paused_ended: Some(at("2026-10-06T10:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() } };
        let held = Held { app: "com.shop.example".into(), label: "Shop".into(), kind: "gathered".into(), since: 0, until: at("2026-10-06T11:30[Europe/Paris]").timestamp().as_second(), ..Held::default() };
        let now = at("2026-10-06T10:00:30[Europe/Paris]");
        // Still paused: after the pause, asked again.
        assert_eq!(again(&held, &choices, &ask(&now, &paused, None, None)).why, Why::Gathered);
        // The pause over at 10:00: the next gathering, 13:00.
        assert_eq!(until_of(again(&held, &choices, &ask(&now, &back, None, None))), "2026-10-06T13:00:00");
        // A message from a stranger held in the evening; its conversation now let through always: now.
        let talk = Held { kind: "people".into(), via: "messages".into(), who: "stranger".into(), conversation: "c1".into(), ..held.clone() };
        let mut chosen = Choices::default();
        chosen.conversation.insert("c1".into(), TalkChoice { through: Through::Always, ..TalkChoice::default() });
        let evening = at("2026-10-06T20:30[Europe/Paris]");
        assert_eq!(again(&talk, &chosen, &ask(&evening, &TestClock::new(), None, None)), Decision::through(Why::Always));
        assert_eq!(until_of(again(&talk, &choices, &ask(&evening, &TestClock::new(), None, None))), "2026-10-07T09:00:00");
        // A group held in the night, a safe person writing in it: still a group's row on review.
        let clock = TestClock::new();
        let night = at("2026-10-06T23:30[Europe/Paris]");
        let mut ledger = Ledger::default();
        let p = posted(WHATSAPP_GROUP);
        let kind = classify(&p, &choices);
        let decision = decide(&kind, Some(Who::Safe), true, &choices, &ask(&night, &clock, None, None));
        ledger.note(&p, &kind, Some(Who::Safe), false, true, None, &decision, night.timestamp().as_second());
        let group = ledger.held.values().next().unwrap().clone();
        assert_eq!((group.who.as_str(), group.admitted, group.group), ("safe", false, true));
        assert_eq!(until_of(again(&group, &choices, &ask(&night, &clock, None, None))), "2026-10-07T07:00:00");
        // Its conversation set to gathered, then to always: back now.
        let mut gathered_then_always = Choices::default();
        gathered_then_always.conversation.insert(group.conversation.clone(), TalkChoice { through: Through::Always, ..TalkChoice::default() });
        let gathered_held = Held { kind: "gathered".into(), ..group.clone() };
        assert_eq!(again(&gathered_held, &gathered_then_always, &ask(&evening, &clock, None, None)), Decision::through(Why::Always));
        // Holding switched off: everything back now.
        let off = Choices { hold: false, ..Choices::default() };
        assert_eq!(again(&held, &off, &ask(&now, &paused, None, None)), Decision::through(Why::Off));
    }

    /// The quiet window (docs/android.md): the shop's notification, gathered
    /// for 13:00, comes back at 13:01:10, its window moved off one of Sioul's
    /// own reminders, or at 13:05, by Android's safety net: past the minute a
    /// gathering counts, it still comes with it, never held until 18:00; a
    /// quarter of an hour on, it waits for the next. A person's message whose
    /// row does not gather it then is none of it (one its row gathers by day:
    /// `a_person_s_message_brought_back_late_still_comes_with_its_gathering`),
    /// and its return is the one that rings; an automaton's and one held for
    /// good come back quiet.
    #[test]
    fn a_gathering_brought_back_late_still_comes_with_it() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let one = at("2026-10-06T13:00[Europe/Paris]").timestamp().as_second();
        let shop = classify(&posted(SHOP), &choices);
        let held = Held { app: "com.shop.example".into(), label: "Shop".into(), kind: "gathered".into(), since: one - 3 * 3600, until: one, ..Held::default() };
        for (late, comes) in [("2026-10-06T13:00:30[Europe/Paris]", true), ("2026-10-06T13:01:10[Europe/Paris]", true), ("2026-10-06T13:05:00[Europe/Paris]", true), ("2026-10-06T13:16:00[Europe/Paris]", false)] {
            let now = at(late);
            let stamp = now.timestamp().as_second();
            let asked = ask(&now, &clock, None, None);
            assert!(gathers_now(&asked), "{late}: the matrix gathers it then");
            let decided = decide(&shop, None, false, &choices, &asked).on_time(&held, stamp, gathers_now(&asked));
            assert_eq!(decided.until.is_none(), comes, "{late}: {decided:?}");
            let again = again(&held, &choices, &asked).on_time(&held, stamp, gathers_now(&asked));
            assert_eq!(again.until.is_none(), comes, "{late}, worked out again: {again:?}");
            if !comes {
                assert_eq!(until_of(decided), "2026-10-06T18:00:00");
            }
        }
        // Before its gathering, nothing changes: it waits for it.
        let early = at("2026-10-06T12:40[Europe/Paris]");
        assert_eq!(until_of(decide(&shop, None, false, &choices, &ask(&early, &clock, None, None)).on_time(&held, early.timestamp().as_second(), true)), "2026-10-06T13:00:00");
        // A pause begun since its gathering: held as the pause holds everything, never let through late.
        let paused = TestClock { overrides: Overrides { paused_since: Some(one + 60), ..Overrides::default() } };
        let late = at("2026-10-06T13:03[Europe/Paris]");
        let in_pause = ask(&late, &paused, None, None);
        assert!(!gathers_now(&in_pause));
        assert!(decide(&shop, None, false, &choices, &in_pause).on_time(&held, late.timestamp().as_second(), gathers_now(&in_pause)).until.is_some());
        // A person's message held until their time, whose row does not gather them (a contact's, at once):
        // none of it, whatever the clock.
        let talk = Held { kind: "people".into(), via: "messages".into(), who: "neutral".into(), ..held.clone() };
        let waiting = Decision::held(one + 3600, Why::Waiting);
        let late = at("2026-10-06T13:01[Europe/Paris]");
        let gathers = gathers_held_now(&talk, &ask(&late, &clock, None, None));
        assert!(!gathers, "a contact's row lets them through at once: no gathering");
        assert_eq!(waiting.on_time(&talk, one + 60, gathers), waiting);
        // Held for good stays so.
        let never = Held { kind: "never".into(), ..held.clone() };
        let for_good = Decision::held(one + FOR_GOOD, Why::Never);
        assert_eq!(for_good.on_time(&never, one + 60, true), for_good);
        // Whose return comes without a sound: the automaton's, held for good, and a person's message, which
        // Sioul tells once (held apps phase 1, B2).
        assert!(held.quiet() && never.quiet() && talk.quiet() && talk.person() && !held.person());
        assert!(!Held { kind: "at-once".into(), ..held.clone() }.quiet(), "an app you let through at once rings when it comes back");
    }

    /// Other apps by time (docs/attention.md, §1.3): Discord let through
    /// during work and held otherwise, a conversation's row over its app's,
    /// gathered, under do-not-disturb, worked out again; nothing changes for
    /// an app without a row of its own; the blocked and codes as before; an
    /// automaton the matrix lets through at once comes at once.
    /// Part 3, Reachable in the listener (decision 7): the people who write
    /// come at once at every hour while it lasts, the blocked never, an app's
    /// automatic notifications at their gathered times as before; once it is
    /// over, as usual again.
    #[test]
    fn reachable_lets_people_through_and_leaves_automatons_gathered() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_CONTACT), &choices);
        let shop = classify(&posted(SHOP), &choices);
        for hour in ["03:00", "10:00", "12:30", "20:00", "23:30"] {
            let now = at(&format!("2026-10-06T{hour}[Europe/Paris]"));
            let until = now.timestamp().as_second() + 3600;
            for gated in [false, true] {
                let gate = || gated.then_some(Gate { until: None });
                let usual = ask(&now, &clock, None, gate());
                let reach = Ask { reachable: Some(until), ..ask(&now, &clock, None, gate()) };
                for who in [Who::Safe, Who::Neutral, Who::Restricted, Who::Stranger] {
                    let d = decide(&sms, Some(who), false, &choices, &reach);
                    assert_eq!(d.until, None, "{who:?} at {hour}, gated {gated}: {d:?}");
                }
                assert_eq!(decide(&sms, Some(Who::Blocked), false, &choices, &reach).why, Why::Never, "{hour}");
                assert_eq!(until_of(decide(&shop, None, false, &choices, &reach)), until_of(decide(&shop, None, false, &choices, &usual)), "an automaton keeps its gathered time at {hour}");
            }
        }
        // At night, over: a contact's text waits again.
        let night = at("2026-10-06T23:30[Europe/Paris]");
        let over = Ask { reachable: Some(night.timestamp().as_second() - 60), ..ask(&night, &clock, None, None) };
        assert!(decide(&sms, Some(Who::Neutral), false, &choices, &over).until.is_some(), "at night, after Reachable, a contact's text waits");
    }

    /// "Let everything through" (docs/do-not-disturb.md): while it lasts, a
    /// held app's notification comes at once, a bank's confirmation app's
    /// automatic one among them, at every hour, under do-not-disturb, and
    /// what was held comes at a review; a blocked sender and a conversation
    /// set to never stay held; once over, as usual again.
    #[test]
    fn letting_everything_through_brings_a_held_app_at_once() {
        let clock = TestClock::new();
        let mut choices = Choices::default();
        choices.app.insert("com.bank.example".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        let bank = posted(r#"{"key":"0|com.bank.example|3|null|10777","package":"com.bank.example","app":"Bank","channel":"auth","title":"Confirm an operation","text":"Open the app to confirm."}"#);
        let bank = classify(&bank, &choices);
        assert!(matches!(bank, Kind::Automaton { .. }), "held today, gathered with the automatons: {bank:?}");
        let sms = classify(&posted(SMS_CONTACT), &choices);
        for hour in ["03:00", "10:00", "20:00", "23:30"] {
            let now = at(&format!("2026-10-06T{hour}[Europe/Paris]"));
            let until = now.timestamp().as_second() + 15 * 60;
            let usual = ask(&now, &clock, None, Some(Gate { until: None }));
            assert!(decide(&bank, None, false, &choices, &usual).until.is_some(), "held as usual at {hour}");
            let through = Ask { through: Some(until), reachable: Some(until), ..ask(&now, &clock, None, Some(Gate { until: None })) };
            assert_eq!(decide(&bank, None, false, &choices, &through), Decision::through(Why::Allowed), "{hour}");
            assert_eq!(decide(&sms, Some(Who::Stranger), false, &choices, &through), Decision::through(Why::Allowed), "{hour}");
            assert_eq!(decide(&sms, Some(Who::Blocked), false, &choices, &through).why, Why::Never, "the blocked stay blocked at {hour}");
            let held = Held { app: "com.bank.example".into(), label: "Bank".into(), kind: "automaton".into(), via: "messages".into(), who: String::new(), circle: false, admitted: false, group: false, conversation: String::new(), site: String::new(), area: None, since: now.timestamp().as_second() - 600, until: until + 3600, first: 0, again: 0, persons: Vec::new() };
            assert_eq!(again(&held, &choices, &through), Decision::through(Why::Allowed), "held before, it comes at a review at {hour}");
            // Until stopped: the same, a day on.
            let open = Ask { through: Some(i64::MAX), reachable: Some(i64::MAX), ..ask(&now, &clock, None, None) };
            assert_eq!(decide(&bank, None, false, &choices, &open), Decision::through(Why::Allowed));
            // Over: held again.
            let over = Ask { through: Some(now.timestamp().as_second() - 1), ..ask(&now, &clock, None, Some(Gate { until: None })) };
            assert!(decide(&bank, None, false, &choices, &over).until.is_some(), "over at {hour}");
        }
        let mut never = choices.clone();
        never.conversation.insert("conv-9".into(), TalkChoice { through: Through::Never, ..TalkChoice::default() });
        let now = at("2026-10-06T10:00[Europe/Paris]");
        let through = Ask { through: Some(now.timestamp().as_second() + 900), ..ask(&now, &clock, None, None) };
        let held = Held { app: "org.example.chat".into(), label: "Chat".into(), kind: "people".into(), via: "messages".into(), who: "neutral".into(), circle: false, admitted: false, group: false, conversation: "conv-9".into(), site: String::new(), area: None, since: 0, until: i64::MAX / 2, first: 0, again: 0, persons: Vec::new() };
        assert!(again(&held, &never, &through).until.is_some(), "a conversation set to never stays held");
    }

    /// Decision 13 in the listener: a contact's text during a focus session
    /// (do-not-disturb's layer) comes when Android silences it (Sioul's mode
    /// or yours: its ranking said so), without a sound, and waits for the
    /// session's end otherwise; a stranger's waits either way; at a review,
    /// the phone silenced now, what waited comes.
    #[test]
    fn a_text_in_the_shade_comes_when_the_phone_silences_it() {
        let clock = TestClock::new();
        let choices = Choices::default();
        let sms = classify(&posted(SMS_CONTACT), &choices);
        let morning = at("2026-10-06T10:00[Europe/Paris]");
        let end = morning.timestamp().as_second() + 1800;
        let gate = || Some(Gate { until: Some(end) });
        let loud = ask(&morning, &clock, None, gate());
        let silenced = Ask { silenced: true, ..ask(&morning, &clock, None, gate()) };
        assert_eq!(decide(&sms, Some(Who::Neutral), false, &choices, &loud).until, Some(end), "not silenced: it waits for the session's end");
        assert_eq!(decide(&sms, Some(Who::Neutral), false, &choices, &silenced), Decision::through(Why::Allowed));
        assert_eq!(decide(&sms, Some(Who::Safe), false, &choices, &silenced), Decision::through(Why::Allowed));
        assert!(decide(&sms, Some(Who::Restricted), false, &choices, &silenced).until.is_some(), "restricted: held, as before");
        let held = Held { app: "com.google.android.apps.messaging".into(), label: "Messages".into(), kind: "people".into(), via: "messages".into(), who: "neutral".into(), circle: false, admitted: false, group: false, conversation: String::new(), site: String::new(), area: None, since: end - 3600, until: end, first: 0, again: 0, persons: Vec::new() };
        assert_eq!(again(&held, &choices, &silenced).until, None, "a review, the phone silenced now: it comes");
        assert_eq!(again(&held, &choices, &loud).until, Some(end));
    }

    /// Re-check of part 3, R-2: a release stamped two days ahead is passed
    /// over, said once, and never applied a day later, when the phone's
    /// clock has come within a day of it.
    #[test]
    fn a_release_passed_over_as_ahead_is_passed_over_for_good() {
        let now = 1_790_000_000;
        let stamps = vec![("odd".to_string(), (now + 2 * 86_400) * 1000)];
        let mut ledger = Ledger::default();
        assert_eq!(ledger.apply_releases(&stamps, now), (false, vec!["odd".to_string()]));
        let later = now + 86_400 + 60;
        assert_eq!(ledger.apply_releases(&stamps, later), (false, vec![]), "never applied later");
        assert_eq!(ledger.released_through, 0);
        // Its next release, of another stamp, as any.
        assert!(ledger.apply_releases(&[("odd".to_string(), later * 1000)], later).0);
    }

    /// Review of part 3, L3: under Reachable, a conversation you set "with
    /// the automatons" comes at once, as everyone not blocked does; one set
    /// to never stays held; Reachable over, it waits for its gathered time.
    #[test]
    fn under_reachable_a_conversation_gathered_comes_at_once() {
        let clock = TestClock::new();
        let mut choices = Choices::default();
        let talk = classify(&posted(WHATSAPP_GROUP), &choices);
        let key = match &talk {
            Kind::People(t) => t.conversation.as_ref().unwrap().key.clone(),
            _ => unreachable!(),
        };
        choices.conversation.insert(key.clone(), TalkChoice { through: Through::Gathered, ..TalkChoice::default() });
        let evening = at("2026-10-06T20:00[Europe/Paris]");
        let until = evening.timestamp().as_second() + 3600;
        let reach = Ask { reachable: Some(until), ..ask(&evening, &clock, None, None) };
        assert_eq!(decide(&talk, Some(Who::Neutral), false, &choices, &reach), Decision::through(Why::Allowed));
        let held = Held { app: "com.whatsapp".into(), label: "WhatsApp".into(), kind: "people".into(), via: "messages".into(), who: "neutral".into(), circle: false, admitted: false, group: true, conversation: key.clone(), site: String::new(), area: None, since: until - 7200, until: until + 7200, first: 0, again: 0, persons: Vec::new() };
        assert_eq!(again(&held, &choices, &reach).until, None, "looked at again under Reachable: at once");
        let usual = ask(&evening, &clock, None, None);
        assert!(decide(&talk, Some(Who::Neutral), false, &choices, &usual).until.is_some(), "as usual: its gathered time");
        choices.conversation.insert(key, TalkChoice { through: Through::Never, ..TalkChoice::default() });
        assert_eq!(decide(&talk, Some(Who::Neutral), false, &choices, &reach).why, Why::Never, "set to never: held");
    }

    /// Part 3, the release (3.3 of the proposal): each stamp applied once;
    /// what was held at or before it comes back, not what is held after; a
    /// stamp ahead of the phone's clock read as the phone's now.
    #[test]
    fn a_release_lets_through_what_was_held_before_it_once() {
        let held = |since: i64| Held { app: "com.example".into(), label: "Example".into(), kind: "people".into(), via: String::new(), who: String::new(), circle: false, admitted: false, group: false, conversation: String::new(), site: String::new(), area: None, since, until: since + 3600, first: 0, again: 0, persons: Vec::new() };
        let mut ledger = Ledger::default();
        assert!(!ledger.released_before(&held(1_000)), "no release yet");
        let one = |stamp: i64| vec![("desk".to_string(), stamp)];
        assert!(ledger.apply_releases(&one(2_000_000), 5_000).0);
        assert!(ledger.released_before(&held(1_000)) && ledger.released_before(&held(2_000)));
        assert!(!ledger.released_before(&held(2_001)), "held after the press: not released");
        assert!(!ledger.apply_releases(&one(2_000_000), 6_000).0, "the same stamp, applied once");
        assert!(!ledger.apply_releases(&one(1_000_000), 6_000).0, "an older stamp: passed over");
        // A computer's clock ahead of the phone's: what the phone holds after its own now stays held.
        assert!(ledger.apply_releases(&one(9_000_000), 3_000 + 4_000).0);
        assert_eq!(ledger.released_through, 7_000);
        assert!(!ledger.released_before(&held(7_001)));
        // Kept across a restart.
        let back: Ledger = toml::from_str(&toml::to_string(&ledger).unwrap()).unwrap();
        assert_eq!((back.released_by.get("desk").copied(), back.applied.get("desk").copied(), back.released_through), (Some(7_000_000), Some(9_000_000), 7_000), "its mark the phone's now, the stamp kept beside (C-1)");
        assert!(!back.clone().apply_releases(&one(9_000_000), 8_000).0, "the same stamp ahead, once");
        // A ledger of the build that kept one stamp for all: every device's stamps up to it applied already.
        let older: Ledger = toml::from_str("released = 9000000\nreleased_through = 7000\n").unwrap();
        let mut older = older;
        assert!(!older.apply_releases(&[("phone".to_string(), 8_000_000)], 7_500).0);
        assert!(older.apply_releases(&[("phone".to_string(), 9_500_000)], 9_600).0);
        // What a release lets through: what waited, every kind, held before it; never what is held for good;
        // an automaton held after it keeps its gathered time; what comes already, as it is.
        let before = held(6_000);
        assert_eq!(Decision::held(9_000, Why::Gathered).released(&before, &ledger), Decision::through(Why::Released));
        assert_eq!(Decision::held(9_000, Why::Waiting).released(&before, &ledger), Decision::through(Why::Released));
        assert_eq!(Decision::held(i64::MAX, Why::Never).released(&before, &ledger), Decision::held(i64::MAX, Why::Never), "the blocked, a conversation set to never");
        assert_eq!(Decision::held(9_000, Why::Gathered).released(&held(7_500), &ledger), Decision::held(9_000, Why::Gathered), "held after the release: its gathered time");
        assert_eq!(Decision::through(Why::Allowed).released(&before, &ledger), Decision::through(Why::Allowed));
        assert_eq!(Decision::held(9_000, Why::Gathered).released(&before, &Ledger::default()), Decision::held(9_000, Why::Gathered), "no release");
    }

    #[test]
    fn an_app_s_own_row_decides_when() {
        fn with<'a>(now: &'a Zoned, clock: &'a TestClock, attention: &'a Attention, gathered: &'a [String], sources: &'a [String], gate: Option<Gate>) -> Ask<'a> {
            Ask { reachable: None, through: None, silenced: false, now, clock, attention, gathered, area: None, gate, slot_at: &never_slot, nothing: false, also: &[], sources, circle: false }
        }
        let clock = TestClock::new();
        let choices = Choices::default();
        let gathered = vec!["09:00".to_string(), "13:00".into(), "18:00".into()];
        let (morning, evening) = (at("2026-10-06T10:00[Europe/Paris]"), at("2026-10-06T20:00[Europe/Paris]"));
        let dm = classify(&posted(DISCORD_DM), &choices);
        let server = classify(&posted(DISCORD_SERVER), &choices);
        let key = |k: &Kind| match k {
            Kind::People(t) => t.conversation.as_ref().map(|c| c.key.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        let dm_rows = attention::source_rows("com.discord", &key(&dm));
        let server_rows = attention::source_rows("com.discord", &key(&server));
        assert_eq!(server_rows, vec![format!("conversation.{}", key(&server)), "app.com.discord".to_string()]);
        // Nothing set: every fixture at every hour as before, its rows read or not.
        for fixture in [SMS_NUMBER, SMS_SENDER_ID, WHATSAPP_PERSON, WHATSAPP_GROUP, DISCORD_SERVER, DISCORD_DM, CHROME_SITE, PROTON, SHOP, BANK_CODE] {
            let p = posted(fixture);
            let kind = classify(&p, &choices);
            let rows = attention::source_rows(&p.package, &key(&kind));
            for hour in ["03:00", "08:30", "10:00", "12:30", "17:30", "20:00", "22:30"] {
                let now = at(&format!("2026-10-06T{hour}[Europe/Paris]"));
                for who in [None, Some(Who::Safe), Some(Who::Stranger)] {
                    assert_eq!(decide(&kind, who, false, &choices, &with(&now, &clock, usual(), &gathered, &rows, None)), decide(&kind, who, false, &choices, &with(&now, &clock, usual(), &gathered, &[], None)), "{fixture} {hour} {who:?}");
                }
            }
        }
        // An example: Discord through during work, held otherwise.
        let mut work_only = usual().clone();
        for column in Column::ALL {
            work_only.set_source("app.com.discord", column, if column == Column::Work { Level::Now } else { Level::Later }).unwrap();
        }
        assert_eq!(decide(&dm, Some(Who::Stranger), false, &choices, &with(&morning, &clock, &work_only, &gathered, &dm_rows, None)), Decision::through(Why::Times));
        let held = decide(&dm, Some(Who::Stranger), false, &choices, &with(&evening, &clock, &work_only, &gathered, &dm_rows, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Times, "2026-10-07T09:00:00"));
        // A safe friend's message too, which comes in the evening as usual.
        assert_eq!(decide(&dm, Some(Who::Safe), false, &choices, &with(&evening, &clock, usual(), &gathered, &dm_rows, None)), Decision::through(Why::Allowed));
        assert_eq!(until_of(decide(&dm, Some(Who::Safe), false, &choices, &with(&evening, &clock, &work_only, &gathered, &dm_rows, None))), "2026-10-07T09:00:00");
        // The blocked never, a code always, whatever the row says.
        assert_eq!(decide(&dm, Some(Who::Blocked), false, &choices, &with(&morning, &clock, &work_only, &gathered, &dm_rows, None)).why, Why::Never);
        let code = classify(&posted(BANK_CODE), &choices);
        let mut code_held = usual().clone();
        code_held.set_source("app.com.bank.example", Column::Work, Level::Later).unwrap();
        let code_rows = attention::source_rows("com.bank.example", "");
        assert_eq!(decide(&code, None, false, &choices, &with(&morning, &clock, &code_held, &gathered, &code_rows, None)), Decision::through(Why::Code));
        // A conversation's choice wins over its app's: the server comes in the evening, the rest of Discord waits.
        let mut server_evening = work_only.clone();
        server_evening.set_source(&server_rows[0], Column::Leisure, Level::Now).unwrap();
        assert_eq!(decide(&server, Some(Who::Stranger), false, &choices, &with(&evening, &clock, &server_evening, &gathered, &server_rows, None)), Decision::through(Why::Times));
        assert_eq!(decide(&dm, Some(Who::Stranger), false, &choices, &with(&evening, &clock, &server_evening, &gathered, &dm_rows, None)).why, Why::Times);
        assert!(decide(&dm, Some(Who::Stranger), false, &choices, &with(&evening, &clock, &server_evening, &gathered, &dm_rows, None)).until.is_some());
        // Gathered by day: the next gathered time.
        let mut by_day = usual().clone();
        for column in [Column::Work, Column::Admin, Column::Meals] {
            by_day.set_source("app.com.discord", column, Level::Gathered).unwrap();
        }
        let held = decide(&dm, Some(Who::Stranger), false, &choices, &with(&morning, &clock, &by_day, &gathered, &dm_rows, None));
        assert_eq!((held.why, until_of(held).as_str()), (Why::Times, "2026-10-06T13:00:00"));
        // Under do-not-disturb's switch until 11:00: its cell holds (held here), as usual too; set at once, through.
        let gate = || Some(Gate { until: Some(at("2026-10-06T11:00[Europe/Paris]").timestamp().as_second()) });
        assert_eq!(until_of(decide(&dm, Some(Who::Stranger), false, &choices, &with(&morning, &clock, &work_only, &gathered, &dm_rows, gate()))), "2026-10-06T11:00:00");
        let mut through_dnd = work_only.clone();
        through_dnd.set_source("app.com.discord", Column::Dnd, Level::As).unwrap();
        assert_eq!(until_of(decide(&dm, Some(Who::Stranger), false, &choices, &with(&morning, &clock, &through_dnd, &gathered, &dm_rows, gate()))), "2026-10-06T11:00:00");
        through_dnd.set_source("app.com.discord", Column::Dnd, Level::Now).unwrap();
        assert_eq!(decide(&dm, Some(Who::Stranger), false, &choices, &with(&morning, &clock, &through_dnd, &gathered, &dm_rows, gate())), Decision::through(Why::Times));
        // An automaton's app at once in the evening, as usual held until the next gathering.
        let shop = classify(&posted(SHOP), &choices);
        let shop_rows = attention::source_rows("com.shop.example", "");
        let mut shop_evening = usual().clone();
        shop_evening.set_source("app.com.shop.example", Column::Leisure, Level::Now).unwrap();
        assert_eq!(decide(&shop, None, false, &choices, &with(&evening, &clock, &shop_evening, &gathered, &shop_rows, None)), Decision::through(Why::Times));
        assert_eq!(until_of(decide(&shop, None, false, &choices, &with(&evening, &clock, usual(), &gathered, &shop_rows, None))), "2026-10-07T09:00:00");
        // The automatons' row at once at work (More reachable): at once, not at the next gathering.
        let reachable = crate::attention::Preset::Reachable.matrix();
        assert_eq!(decide(&shop, None, false, &choices, &with(&morning, &clock, &reachable, &gathered, &[], None)), Decision::through(Why::Gathered));
        // Worked out again: a message held in the evening comes once work begins, or now when its row says so.
        let kept = Held { app: "com.discord".into(), label: "Discord".into(), kind: "people".into(), via: "messages".into(), who: "stranger".into(), conversation: key(&dm), since: 0, until: 0, ..Held::default() };
        assert_eq!(again(&kept, &choices, &with(&morning, &clock, &work_only, &gathered, &dm_rows, None)), Decision::through(Why::Times));
        assert_eq!(until_of(again(&kept, &choices, &with(&evening, &clock, &work_only, &gathered, &dm_rows, None))), "2026-10-07T09:00:00");
        let mut dm_evening = work_only.clone();
        dm_evening.set_source(&dm_rows[0], Column::Leisure, Level::Now).unwrap();
        assert_eq!(again(&kept, &choices, &with(&evening, &clock, &dm_evening, &gathered, &dm_rows, None)), Decision::through(Why::Times));
    }

    #[test]
    fn choices_and_ledger_read_and_written() {
        let dir = std::env::temp_dir().join(format!("sioul-appnotes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut choices = Choices::default();
        assert!(choices.hold, "holding is on until switched off");
        choices.app.insert("com.discord".into(), AppChoice { kind: AppKind::Automaton, area: Some(Area::LEISURE), label: "Discord".into(), ..Default::default() });
        choices.conversation.insert("c1".into(), TalkChoice { through: Through::Always, title: "École".into(), app: "WhatsApp".into() });
        let path = dir.join("app-notes.toml");
        choices.save(&path).unwrap();
        assert_eq!(Choices::load(&path), choices);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("kind = \"automaton\"") && text.contains("area = \"leisure\"") && text.contains("through = \"always\""), "{text}");
        assert_eq!(Choices::load(&dir.join("none.toml")), Choices::default());
        std::fs::write(&path, "hold = false\n").unwrap();
        assert!(!Choices::load(&path).hold);
        std::fs::write(&path, "hold = [broken").unwrap();
        assert_eq!(Choices::load(&path), Choices::default(), "a file that does not read is no choice at all");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(AppKind::read("at-once"), Some(AppKind::AtOnce));
        assert_eq!(Through::read("never"), Some(Through::Never));
    }

    /// Option 2 of docs/research/android-holding.md: the shop's channel rang
    /// while Sioul held one of its notifications, gathered; the chat's while
    /// it held a person's. Linked to your computer and with your word, Sioul
    /// makes the shop's silent, never the chat's, nor the SMS app's, which a
    /// business's text gathered; a channel you named, whatever its app. Each
    /// given back when its app is no longer gathered, its sound given back,
    /// holding off (but what you named), or the whole turned off, then the
    /// link let go; one you gave its sound back by hand is left, and
    /// forgotten once nothing wants it. Without the link, nothing changes:
    /// Sioul may touch no other app's channel then.
    /// Your own alarms are free (docs/android.md, "Your clock's alarms"):
    /// the clock app's alarm is never held, even with the app said to be an
    /// automaton, gathered, and its channel never made silent, even named by
    /// hand: an alarm's channel is vital once it carried one.
    #[test]
    fn a_clock_app_s_alarm_is_never_held_and_its_channel_never_made_silent() {
        let clock = TestClock::new();
        let now = at("2026-10-06T23:30[Europe/Paris]");
        let stamp = now.timestamp().as_second();
        let mut chosen = Choices { silence: true, ..Choices::default() };
        chosen.app.insert("com.android.deskclock".into(), AppChoice { kind: AppKind::Automaton, silent: vec!["Firing".into(), "Upcoming".into()], ..AppChoice::default() });
        let mut ledger = Ledger::default();
        for json in [
            r#"{"key":"0|com.android.deskclock|1|null|10164","package":"com.android.deskclock","app":"Clock","channel":"Firing","category":"alarm","full_screen":true,"ongoing":true,"title":"Alarm","alerted":true}"#,
            r#"{"key":"0|com.android.deskclock|2|null|10164","package":"com.android.deskclock","app":"Clock","channel":"Upcoming","category":"alarm","title":"Upcoming alarm","text":"Thu 07:00","alerted":true}"#,
        ] {
            let p = posted(json);
            let kind = classify(&p, &chosen);
            assert_eq!(kind, Kind::Untouched, "{json}");
            let decision = decide(&kind, None, false, &chosen, &ask(&now, &clock, None, Some(Gate { until: None })));
            assert!(decision.until.is_none(), "comes at once, at night, under do-not-disturb: {json}");
            ledger.note(&p, &kind, None, false, false, None, &decision, stamp);
        }
        let plan = channels_plan(&ledger, &chosen, &Silenced::default(), true);
        assert!(plan.silence.iter().all(|(package, _)| package != "com.android.deskclock"), "{:?}", plan.silence);
    }

    #[test]
    fn which_channels_sioul_makes_silent_and_gives_back() {
        let clock = TestClock::new();
        let none = Choices::default();
        // In the evening: strangers wait for the morning, automatons for the next gathering.
        let now = at("2026-10-06T20:30[Europe/Paris]");
        let stamp = now.timestamp().as_second();
        let mut ledger = Ledger::default();
        let mut sms = posted(SMS_SENDER_ID);
        sms.channel = "incoming".into();
        sms.alerted = true;
        let mut chat = posted(DISCORD_DM);
        chat.alerted = true;
        let mut site = posted(CHROME_SITE);
        site.alerted = true;
        for p in [posted(SHOP), chat, sms, site] {
            let kind = classify(&p, &none);
            let decision = decide(&kind, Some(Who::Stranger), false, &none, &ask(&now, &clock, None, None));
            assert!(decision.until.is_some(), "{} held", p.package);
            ledger.note(&p, &kind, Some(Who::Stranger), false, false, None, &decision, stamp);
        }
        assert!(ledger.apps["com.shop.example"].rang["offers"].gathered && !ledger.apps["com.discord"].rang["dm"].gathered);
        assert!(gathered_app("com.shop.example", &ledger, &none) && gathered_app("com.android.chrome", &ledger, &none));
        assert!(!gathered_app("com.discord", &ledger, &none), "a person's message came from it");
        assert!(!gathered_app("foundation.e.message", &ledger, &none), "an SMS app, though the text was a business's");
        let silence = |plan: &ChannelPlan| plan.silence.iter().map(|(p, c)| format!("{p} {c}")).collect::<Vec<_>>();
        // Not linked: nothing. Linked but not asked (stopped): nothing made silent, the link let go.
        let on = Choices { silence: true, ..Choices::default() };
        assert_eq!(channels_plan(&ledger, &on, &Silenced::default(), false), ChannelPlan::default());
        assert_eq!(channels_plan(&ledger, &none, &Silenced::default(), true), ChannelPlan { unlink: true, ..ChannelPlan::default() });
        // Linked and asked: the shop's and the site's channel, gathered.
        let plan = channels_plan(&ledger, &on, &Silenced::default(), true);
        assert_eq!(silence(&plan), ["com.android.chrome web:https://forum.example.net;1759000000000", "com.shop.example offers"]);
        assert!(plan.restore.is_empty() && !plan.unlink);
        // Noted, then made silent: asked no more; a channel you named, a chat's, joins.
        let mut silenced = Silenced::default();
        silenced.keep("com.shop.example", "offers", "Offers", 4, stamp);
        silenced.keep("com.android.chrome", "web:https://forum.example.net;1759000000000", "forum.example.net", 3, stamp);
        let mut named = on.clone();
        named.app.insert("com.discord".into(), AppChoice { silent: vec!["dm".into()], ..AppChoice::default() });
        let plan = channels_plan(&ledger, &named, &silenced, true);
        assert_eq!(silence(&plan), ["com.discord dm"]);
        assert!(plan.restore.is_empty());
        // The shop let through at once: its channel given back, as it was.
        let mut at_once = on.clone();
        at_once.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::AtOnce, ..AppChoice::default() });
        assert_eq!(channels_plan(&ledger, &at_once, &silenced, true).restore, [("com.shop.example".to_string(), "offers".to_string(), 4)]);
        // Its sound given back from the tab: the same, and never made silent again.
        let mut kept = on.clone();
        kept.app.insert("com.shop.example".into(), AppChoice { keep_sound: true, ..AppChoice::default() });
        let plan = channels_plan(&ledger, &kept, &silenced, true);
        assert_eq!(plan.restore.len(), 1);
        assert!(channels_plan(&ledger, &kept, &Silenced::default(), true).silence.iter().all(|(p, _)| p != "com.shop.example"));
        // A person's message from the shop's app: not gathered any more, given back.
        let mut talked = ledger.clone();
        talked.apps.get_mut("com.shop.example").unwrap().talked = stamp;
        assert_eq!(channels_plan(&talked, &on, &silenced, true).restore.len(), 1);
        // Holding off: every gathered one given back, but what you named.
        let mut off_named = Choices { hold: false, ..named.clone() };
        off_named.silence = true;
        let mut with_dm = silenced.clone();
        with_dm.keep("com.discord", "dm", "Direct messages", 4, stamp);
        let plan = channels_plan(&ledger, &off_named, &with_dm, true);
        assert_eq!(plan.restore.len(), 2);
        assert!(plan.restore.iter().all(|(p, _, _)| p != "com.discord"));
        // Turned off: everything given back; once nothing is left, the link let go.
        let off = Choices::default();
        let plan = channels_plan(&ledger, &off, &with_dm, true);
        assert_eq!((plan.restore.len(), plan.unlink), (3, false));
        assert!(channels_plan(&ledger, &off, &Silenced::default(), true).unlink);
        assert!(!channels_plan(&ledger, &off, &Silenced::default(), false).unlink, "nothing to let go");
        // The link gone (taken away in Android's settings): nothing can be given back from here.
        assert!(channels_plan(&ledger, &off, &with_dm, false).restore.is_empty());
        // Given its sound back by hand in Android's settings: left, never made silent again; forgotten once off.
        let mut by_hand = silenced.clone();
        by_hand.app.get_mut("com.shop.example").unwrap().get_mut("offers").unwrap().by_hand = true;
        assert!(!by_hand.holds("com.shop.example", "offers") && by_hand.holds("com.android.chrome", "web:https://forum.example.net;1759000000000"));
        let plan = channels_plan(&ledger, &on, &by_hand, true);
        assert!(plan.silence.is_empty() && plan.restore.is_empty() && plan.forget.is_empty());
        let plan = channels_plan(&ledger, &off, &by_hand, true);
        assert_eq!(plan.forget, [("com.shop.example".to_string(), "offers".to_string())]);
        assert_eq!(plan.restore.len(), 1);
        // Sioul's own channels, named or seen: never.
        let mut own = on.clone();
        own.app.insert(OWN.into(), AppChoice { kind: AppKind::Automaton, silent: vec!["doses".into()], ..AppChoice::default() });
        assert!(channels_plan(&ledger, &own, &Silenced::default(), true).silence.iter().all(|(p, _)| p != OWN));
        // A file of a later Sioul: nothing at all.
        let later = Silenced { format: SILENCED_FORMAT + 1, ..silenced.clone() };
        assert_eq!(channels_plan(&ledger, &off, &later, true), ChannelPlan::default());
        // Unseen for thirty days, forgotten by the ledger: its channels stay silent (the owner's yes of 26
        // November 2026), unless you set it at once; nothing new is made silent for it.
        let mut later_on = ledger.clone();
        later_on.forget_old(stamp + SEEN_KEPT + 60, &on);
        assert!(!later_on.apps.contains_key("com.shop.example"), "forgotten by the ledger");
        let plan = channels_plan(&later_on, &on, &silenced, true);
        assert!(plan.restore.is_empty() && plan.silence.is_empty() && !plan.unlink, "{plan:?}");
        assert_eq!(channels_plan(&later_on, &at_once, &silenced, true).restore, [("com.shop.example".to_string(), "offers".to_string(), 4)]);
        assert_eq!(channels_plan(&later_on, &off, &silenced, true).restore.len(), 2, "turned off: given back all the same");
        // An app forgotten when given back for good.
        let mut gone = silenced.clone();
        gone.forget("com.shop.example", "");
        gone.forget("com.android.chrome", "web:https://forum.example.net;1759000000000");
        assert!(gone.app.is_empty());
    }

    /// What else a channel carries (the review of phase 4, M3): a shop's
    /// "offers" channel rang while Sioul held a promotion; then a payment to
    /// approve came on it: never made silent, even named, and given back if
    /// it was. Its app's catch-all channel ("miscellaneous", as Android names
    /// its default one) carried a person's message once: never made silent by
    /// Sioul by itself, only if you name it. A reminder on another channel
    /// marks it too; a group's summary marks nothing. A conversation's own
    /// channel ringing says nothing of its app's channel.
    #[test]
    fn a_channel_that_carries_codes_reminders_or_people_keeps_its_sound() {
        let clock = TestClock::new();
        let none = Choices::default();
        let now = at("2026-10-06T20:30[Europe/Paris]");
        let stamp = now.timestamp().as_second();
        let mut ledger = Ledger::default();
        let note = |ledger: &mut Ledger, json: &str, edit: &dyn Fn(&mut Posted)| {
            let mut p = posted(json);
            edit(&mut p);
            let kind = classify(&p, &none);
            let decision = decide(&kind, Some(Who::Stranger), false, &none, &ask(&now, &clock, None, None));
            ledger.note(&p, &kind, Some(Who::Stranger), false, false, None, &decision, stamp);
        };
        note(&mut ledger, SHOP, &|_| {});
        note(&mut ledger, r#"{"key":"0|com.shop.example|2|null|10500","package":"com.shop.example","app":"Shop","category":"promo","channel":"miscellaneous","title":"Soldes","text":"Tout à -50 %","alerted":true}"#, &|_| {});
        let on = Choices { silence: true, ..Choices::default() };
        let plan = channels_plan(&ledger, &on, &Silenced::default(), true);
        assert_eq!(plan.silence.len(), 2, "both rang while a promotion was held: {plan:?}");
        // A payment to approve on "offers"; a person's message on "miscellaneous"; a reminder on "orders";
        // a group's summary on "summaries".
        note(&mut ledger, BANK_APPROVAL, &|p| {
            p.package = "com.shop.example".into();
            p.key = "0|com.shop.example|3|null|10500".into();
            p.channel = "offers".into();
        });
        note(&mut ledger, r#"{"key":"0|com.shop.example|4|null|10500","package":"com.shop.example","app":"Shop","category":"msg","channel":"miscellaneous","template":"android.app.Notification$MessagingStyle","title":"Service client","messages":[{"sender":{"name":"Léa","uri":"tel:%2B33199001234"},"text":"Votre commande est prête"}]}"#, &|_| {});
        note(&mut ledger, r#"{"key":"0|com.shop.example|5|null|10500","package":"com.shop.example","app":"Shop","category":"reminder","channel":"orders","title":"Retrait","text":"Votre retrait est à 18:00"}"#, &|_| {});
        note(&mut ledger, r#"{"key":"0|com.shop.example|6|null|10500","package":"com.shop.example","app":"Shop","category":"promo","channel":"summaries","summary":true,"title":"Shop"}"#, &|_| {});
        let seen = &ledger.apps["com.shop.example"];
        assert_eq!(seen.vital.keys().collect::<Vec<_>>(), ["offers", "orders"]);
        assert_eq!(seen.mixed.keys().collect::<Vec<_>>(), ["miscellaneous"]);
        // The person's message made it no automaton's app any more: name the channels to see each rule alone.
        let mut named = on.clone();
        named.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::Automaton, silent: vec!["offers".into(), "miscellaneous".into()], ..AppChoice::default() });
        let plan = channels_plan(&ledger, &named, &Silenced::default(), true);
        assert_eq!(plan.silence, [("com.shop.example".to_string(), "miscellaneous".to_string())], "named: a person's channel may be; a payment's never");
        let mut automaton = on.clone();
        automaton.app.insert("com.shop.example".into(), AppChoice { kind: AppKind::Automaton, ..AppChoice::default() });
        assert!(channels_plan(&ledger, &automaton, &Silenced::default(), true).silence.is_empty(), "by itself: neither");
        // Made silent before the payment came: given back as it was.
        let mut silenced = Silenced::default();
        silenced.keep("com.shop.example", "offers", "Offers", 4, stamp);
        assert_eq!(channels_plan(&ledger, &named, &silenced, true).restore, [("com.shop.example".to_string(), "offers".to_string(), 4)]);
        // A conversation's own channel at importance 4 leaves its app's channel's "rang" mark alone; its own
        // importance under 3 takes it off.
        let mut ledger = Ledger::default();
        note(&mut ledger, SHOP, &|_| {});
        let quiet_talk = |ledger: &mut Ledger, ranked: &str, importance: i32| {
            let mut p = posted(SHOP);
            p.key = "0|com.shop.example|9|null|10500".into();
            p.alerted = false;
            p.importance = importance;
            p.ranked_channel = ranked.into();
            ledger.note(&p, &Kind::AtOnce, None, false, false, None, &Decision::through(Why::AtOnce), stamp);
        };
        quiet_talk(&mut ledger, "offers:conversation-1", 2);
        assert!(ledger.apps["com.shop.example"].rang.contains_key("offers"), "another channel's importance");
        quiet_talk(&mut ledger, "offers", 2);
        assert!(!ledger.apps["com.shop.example"].rang.contains_key("offers"), "its own, made silent");
        // Choices that do not read are an error to whoever acts on channels, never "off".
        let dir = std::env::temp_dir().join(format!("sioul-appnotes-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app-notes.toml");
        assert_eq!(Choices::read(&path), Ok(Choices::default()), "missing: the usual");
        std::fs::write(&path, "silence = true\n").unwrap();
        assert!(Choices::read(&path).unwrap().silence);
        std::fs::write(&path, "silence = [broken").unwrap();
        assert!(Choices::read(&path).is_err());
        assert_eq!(Choices::load(&path), Choices::default(), "elsewhere, as usual");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The channels' file (`Silenced`): written whole with its format; read
    /// back; missing, none; one that does not read, an error, never none,
    /// since it holds what to give back; one of a later Sioul, read, never
    /// written.
    #[test]
    fn the_channels_file_keeps_what_to_give_back() {
        let dir = std::env::temp_dir().join(format!("sioul-appnotes-channels-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("app-notes-channels.toml");
        assert_eq!(Silenced::load(&path), Ok(Silenced::default()));
        let mut silenced = Silenced::default();
        silenced.keep("com.shop.example", "offers", "Offers\nand more", 4, 1_793_000_000);
        silenced.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# ") && text.contains("format = 1") && text.contains("was = 4") && text.contains("name = \"Offers and more\""), "{text}");
        let read = Silenced::load(&path).unwrap();
        assert_eq!((read.format, read.app), (SILENCED_FORMAT, silenced.app.clone()));
        std::fs::write(&path, "format = [broken").unwrap();
        assert!(Silenced::load(&path).is_err(), "never read as none");
        std::fs::write(&path, "format = 2\n[app.\"com.shop.example\".offers]\nwas = 4\nat = 1\n").unwrap();
        let later = Silenced::load(&path).unwrap();
        assert!(later.later() && later.save(&path).is_err());
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("format = 2"), "left as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn words_in_both_languages() {
        let now = at("2026-10-06T10:00[Europe/Paris]");
        let names = |n: usize| (1..=n).map(|i| format!("App{i}")).collect::<Vec<_>>();
        for (language, n, said) in [
            ("en", 1, "App1"),
            ("en", 2, "App1 and App2"),
            ("en", 3, "App1, App2 and App3"),
            ("en", 4, "App1, App2, App3 and one other app"),
            ("en", 6, "App1, App2, App3 and three other apps"),
            ("en", 15, "App1, App2, App3 and twelve other apps"),
            ("en", 16, "App1, App2, App3 and many other apps"),
            ("fr", 2, "App1 et App2"),
            ("fr", 4, "App1, App2, App3 et une autre application"),
            ("fr", 5, "App1, App2, App3 et deux autres applications"),
            ("fr", 20, "App1, App2, App3 et beaucoup d’autres applications"),
        ] {
            assert_eq!(apps_in_words(&Translator::new(language), &names(n)), said, "{language} {n}");
        }
        let tr = Translator::new("en");
        let at13 = at("2026-10-06T13:00[Europe/Paris]").timestamp().as_second();
        assert_eq!(why_text(&tr, "gathered", at13, &now), "From an automaton: held until 13:00, a gathered time.");
        assert_eq!(why_text(&tr, "allowed", 0, &now), "From someone who may reach you now: let through.");
        let fr = Translator::new("fr");
        assert_eq!(why_text(&fr, "gathered", at13, &now), "D’un automate\u{202f}: retenue jusqu’à 13:00, une heure de regroupement.");
        assert_eq!(why_text(&tr, "times", at13, &now), "As you chose for this time: held until 13:00.");
        // A text gathered because its number is one ARCEP keeps for machines: said so (review of part 2, F11).
        assert_eq!(why_text(&tr, "machine", at13, &now), "From a number kept for automated systems: held until 13:00, a gathered time.");
        assert_eq!(why_text(&tr, "released", 0, &now), "Held before you asked your phone to let what it held through: let through.");
        // Someone Sioul could not tell, judged as a contact (held apps phase 1, A1): never said as a contact's.
        assert_eq!(why_text(&tr, "unknown", 0, &now), "Sioul could not tell who wrote: let through as a contact's message would be.");
        assert_eq!(why_text(&tr, "unknown", at13, &now), "Sioul could not tell who wrote: held until 13:00, as a contact's message would be.");
        for why in ["untouched", "code", "off", "at-once", "allowed", "always", "waiting", "gathered", "machine", "never", "again", "times", "released", "unknown"] {
            for tr in [&tr, &fr] {
                let said = why_text(tr, why, 0, &now);
                assert!(!said.starts_with("appnotes-"), "{why}: {said}");
                let held = why_text(tr, why, at13, &now);
                assert!(!held.starts_with("appnotes-"), "{why}: {held}");
            }
        }
    }

    /// An app "For work" on a phone said personal, beside a computer for
    /// work: a colleague's message on a Tuesday at 21:15 waits for
    /// Wednesday 09:00 there too, as the hours alone say. No moment of the
    /// coming days brings work on that phone; the device never lets through
    /// what the hours hold (review of phase 2, M1).
    #[test]
    fn a_work_app_on_a_personal_phone_waits_as_the_hours_say() {
        use crate::areas::{Line, Lines};
        struct OnPhone {
            inner: TestClock,
            lines: Lines,
        }
        impl TimeSource for OnPhone {
            fn mode(&self, at: &Zoned) -> Mode {
                self.inner.mode(at).on(&self.lines)
            }
            fn starts(&self, from: &Zoned, until: &Zoned) -> Vec<Zoned> {
                self.inner.starts(from, until)
            }
        }
        let evening = at("2026-10-06T21:15[Europe/Paris]");
        let plain = TestClock::new();
        let phone = OnPhone { inner: TestClock::new(), lines: Lines::of(Line::for_area(Area::PERSONAL), &[Line::for_area(Area::WORK)]) };
        let choices = Choices::default();
        let kind = classify(&posted(DISCORD_DM), &choices);
        let gathered = vec!["09:00".to_string(), "13:00".to_string(), "18:00".to_string()];
        let before = decide(&kind, Some(Who::Neutral), false, &choices, &ask(&evening, &plain, Some(Area::WORK), None));
        let on_phone = Ask { reachable: None, through: None, silenced: false, now: &evening, clock: &phone, attention: usual(), gathered: &gathered, area: Some(Area::WORK), gate: None, slot_at: &never_slot, nothing: false, also: &[], sources: &[], circle: false };
        let after = decide(&kind, Some(Who::Neutral), false, &choices, &on_phone);
        assert!(before.until.is_some(), "by the hours, it waits for work");
        assert_eq!((after.until, until_of(after)), (before.until, until_of(before)), "the same wait on the phone");
        // A safe person in it still comes at once, as on a device nothing is said of.
        let safe = decide(&kind, Some(Who::Safe), false, &choices, &on_phone);
        assert_eq!(safe.until, decide(&kind, Some(Who::Safe), false, &choices, &ask(&evening, &plain, Some(Area::WORK), None)).until);
    }
}
