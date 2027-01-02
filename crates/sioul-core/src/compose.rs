// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Writing: Markdown in, mail out.
//!
//! You write Markdown. The message goes out as `multipart/alternative`: the
//! Markdown itself as plain text, readable as it is, and its HTML (CommonMark
//! with tables and strikethrough). A reply or a forward appends the message it
//! answers below your text, after your text was converted: in HTML, the
//! original as it was, made safe (`reading::quoted`), in a blockquote; in plain text,
//! its lines quoted with "> ". `In-Reply-To` and `References` keep the thread
//! together in every client (RFC 5322 §3.6.4).
//!
//! A draft is a small TOML file, saved as you type, so closing the window
//! never loses anything (docs/client.md, "Calm first").

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::data_dir;
use crate::i18n::{self, Translator};
use crate::mailsign::Block as Signature;
use crate::reading;
use mail_builder::MessageBuilder;
use mail_parser::{Address, MessageParser};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftKind {
    #[default]
    New,
    Reply,
    ReplyAll,
    Forward,
}

/// Where the message answered or forwarded goes when the draft is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OriginalGoes {
    /// Below your text, as it was.
    #[default]
    Below,
    /// Its words are in your text already, to be answered between or cut: nothing is added.
    InText,
    /// A forward's, whole, as one attached file, untouched.
    Attached,
}

impl OriginalGoes {
    fn is_below(&self) -> bool {
        *self == OriginalGoes::Below
    }
}

/// A message being written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// The draft's own name, to save it in place.
    #[serde(default)]
    pub id: String,
    /// The account it goes out from.
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub bcc: Vec<String>,
    #[serde(default)]
    pub subject: String,
    /// What you write, in Markdown.
    #[serde(default)]
    pub body: String,
    /// Files to attach.
    #[serde(default)]
    pub attachments: Vec<PathBuf>,
    #[serde(default)]
    pub kind: DraftKind,
    /// The message answered or forwarded, quoted below the text when sent.
    #[serde(default)]
    pub original: Option<PathBuf>,
    #[serde(default)]
    pub in_reply_to: Option<String>,
    #[serde(default)]
    pub references: Vec<String>,
    /// For a forward: the original's attachments you left out, by index.
    #[serde(default)]
    pub dropped: Vec<u32>,
    /// Signed with your OpenPGP key.
    #[serde(default)]
    pub sign: bool,
    /// Encrypted to every recipient's key.
    #[serde(default)]
    pub encrypt: bool,
    /// The signature of the address it leaves from goes below your text, drawn
    /// when the message is built (`mailsign::Block`), never typed in `body`. A
    /// draft written before 30 December 2026 has it typed in its text and no
    /// such key: it leaves as it is. An older Sioul leaves the key out and
    /// sends the draft without the signature.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signature_below: bool,
    /// Where the message answered or forwarded goes at Send. An older Sioul
    /// leaves the key out and puts it below the text.
    #[serde(default, skip_serializing_if = "OriginalGoes::is_below")]
    pub original_goes: OriginalGoes,
    /// The message answered or forwarded was held for usurped, hostile or
    /// spam when the draft was made: it is quoted in the reader's plain form,
    /// never with a look someone chose to deceive with.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quote_plain: bool,
    /// What it belongs with: a task, an event, a note (`links`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// The task it was written for, by its UID, when its own "Write…" made
    /// it: sending it does that task ("Send marks the task done"). Never set
    /// for a draft only tied to a task (context, an agent's links).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub for_task: String,
    /// The invoice it was written to carry, by its number ("Write the
    /// mail"): sent with that invoice's kept file to someone else than
    /// yourself, the invoice is sent, whatever address you typed (the
    /// second review of phase 3, R11). "" for every other mail.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub invoice: String,
    /// Its copy of the message answered or forwarded was kept as it came
    /// ([`Draft::keep_original`], from 19 October 2026): never a decrypted
    /// one, so the look at the copies written before (`draftcopies`) passes
    /// it over wherever the draft goes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub copy_as_received: bool,
    /// An invitation it carries (iMIP, RFC 6047): an iTIP object, a REQUEST
    /// or a CANCEL (`holders::invitation`), sent beside its text as a
    /// `text/calendar` part with its method (several agendas, part 3). A
    /// Sioul before 4 November 2026 leaves it out and sends the text alone,
    /// which says the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<String>,
    /// Sioul sends it itself, from this device's outbox (`Draft::outbox_folder`,
    /// never shared, never in Mail's Drafts): an invitation, its update or its
    /// cancellation, sent at once by the device that wrote the change (the
    /// owner's word of 26 November 2026), or once its account can send.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outbox: bool,
    /// When it was put in the outbox (Unix seconds): sent once the Undo of the
    /// change it tells is no longer offered.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub queued: i64,
    /// Why it waits, in a sentence (its account cannot send yet); "" while nothing stops it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub waiting: String,
    /// Sent only once this calendar file is as its server has it
    /// (`vdir::agreed_hash`): a guest taken over from a server that did not
    /// deliver, whose new mark must reach that server first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_sync: Option<PathBuf>,
    /// For such a message, what the write its take-over started from said
    /// (`organizer::written_mark`): a server's copy that came back without
    /// the mark is watched again only while it is still that write.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub taken_from: String,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// The line above a signature (RFC 3676 §4.3): readers recognise and fold what follows.
pub const SIGNATURE_LINE: &str = "-- ";

impl Draft {
    /// A new draft with its own name.
    pub fn new(account: &str) -> Draft {
        Draft { id: new_id(), account: account.to_string(), ..Draft::default() }
    }

    /// The folder drafts are kept in.
    pub fn folder() -> PathBuf {
        data_dir().join("drafts")
    }

    /// This device's outbox (`Draft::outbox`): in its state folder, which the
    /// sharing never carries, so that one device alone sends each message.
    pub fn outbox_folder() -> PathBuf {
        crate::config::state_dir().join("outbox")
    }

    pub fn path(&self) -> PathBuf {
        let folder = if self.outbox { Draft::outbox_folder() } else { Draft::folder() };
        folder.join(format!("{}.toml", self.id))
    }

    /// Every message in this device's outbox, the oldest first.
    pub fn outbox_all() -> Vec<Draft> {
        let Ok(entries) = crate::files::read_dir(Draft::outbox_folder()) else { return Vec::new() };
        let mut found: Vec<Draft> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).filter_map(|p| Draft::load(&p)).filter(|d| d.outbox).collect();
        found.sort_by(|a, b| (a.queued, &a.id).cmp(&(b.queued, &b.id)));
        found
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path = self.path();
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(folder) = path.parent() {
            crate::files::create_dir_all(folder).map_err(fail)?;
        }
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, text).map_err(fail)?;
        crate::files::rename(&temporary, &path).map_err(fail)?;
        // Saved here: its copy goes to its account's Drafts folder at the next round (`draftserver`).
        crate::draftserver::saved(self);
        // The mailbox's drafts, the outbox and the Porch are told, and its open card (`changes`).
        crate::changes::said_of(crate::changes::Kind::Drafts, std::slice::from_ref(&self.id));
        Ok(path)
    }

    pub fn load(path: &Path) -> Option<Draft> {
        toml::from_str(&crate::files::read_to_string(path).ok()?).ok()
    }

    /// Every saved draft, the newest first.
    pub fn all() -> Vec<Draft> {
        let found = Draft::listed().into_iter().filter_map(|(path, metadata)| Some((metadata.modified().ok()?, path.clone(), Draft::load(&path)?))).collect();
        Draft::in_order(found)
    }

    /// The drafts' files, each with what a look at it says (when it was
    /// written, its size): what `all` reads, and what the kept index
    /// compares to read only those that changed.
    pub fn listed() -> Vec<(PathBuf, crate::files::Metadata)> {
        let Ok(entries) = crate::files::read_dir(Draft::folder()) else { return Vec::new() };
        entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .filter_map(|p| Some((p.clone(), crate::files::metadata(&p).ok()?)))
            .collect()
    }

    /// Drafts read, with when each file was written and its path: the newest
    /// first, two written the same moment by their files' paths (one order
    /// whatever the folder lists first).
    pub fn in_order(mut found: Vec<(std::time::SystemTime, PathBuf, Draft)>) -> Vec<Draft> {
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        found.into_iter().map(|(_, _, d)| d).collect()
    }

    /// Removes the draft once sent, or when you discard it, with its copy of
    /// the original and the files Sioul copied for it from another
    /// application (`handed`): yours, where they came from, stay.
    pub fn discard(&self) {
        // Its copies in the server's Drafts folder go too, at the next round (`draftserver`).
        crate::draftserver::discarded(self);
        let _ = crate::files::remove_file(self.path());
        let _ = crate::files::remove_file(self.original_copy());
        for path in &self.attachments {
            remove_own_copy(path);
        }
        crate::textpictures::remove_all(&Draft::folder(), &self.id);
        crate::changes::said_of(crate::changes::Kind::Drafts, std::slice::from_ref(&self.id));
    }

    fn original_copy(&self) -> PathBuf {
        Draft::folder().join(format!("{}.eml", self.id))
    }

    /// The copy of the message answered or forwarded, here: where the draft
    /// says, else this device's copy beside it (a draft made on another
    /// device names that device's folder).
    pub fn original_here(&self) -> Option<PathBuf> {
        let named = self.original.as_ref()?;
        if named.present_file() {
            return Some(named.clone());
        }
        let copy = self.original_copy();
        copy.present_file().then_some(copy)
    }

    /// Keeps a copy of the message answered or forwarded next to the draft: it
    /// may be archived, deleted or renamed before the answer leaves.
    pub fn keep_original(&mut self) -> Result<(), String> {
        let Some(original) = self.original.clone() else { return Ok(()) };
        let copy = self.original_copy();
        if original == copy {
            return Ok(());
        }
        crate::files::create_dir_all(Draft::folder()).map_err(|e| e.to_string())?;
        crate::files::copy(&original, &copy).map_err(|e| format!("{}: {e}", original.display()))?;
        self.original = Some(copy);
        self.copy_as_received = true;
        Ok(())
    }

    /// A saved draft by its name, in Drafts or in this device's outbox; none
    /// for a name that is not one of Sioul's.
    pub fn by_id(id: &str) -> Option<Draft> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        Draft::load(&Draft::folder().join(format!("{id}.toml"))).or_else(|| Draft::load(&Draft::outbox_folder().join(format!("{id}.toml"))).filter(|d| d.outbox))
    }

    /// The draft left after an encrypted message went to everyone but some
    /// of its Bcc recipients (`missed`, their copies refused): addressed to
    /// them alone, in Bcc as before, so that sending it again reaches only
    /// them and its text is not lost.
    pub fn to_those_missed(&mut self, missed: &[String]) {
        let missed_one = |entry: &String| address_of(entry).is_some_and(|a| missed.iter().any(|m| m.eq_ignore_ascii_case(&a)));
        self.bcc.retain(missed_one);
        self.to.clear();
        self.cc.clear();
    }

    /// Every recipient, for the envelope: To, Cc and Bcc.
    pub fn recipients(&self) -> Vec<String> {
        self.to.iter().chain(&self.cc).chain(&self.bcc).filter_map(|r| address_of(r)).collect()
    }

    /// For a signature typed in the text (« Write it in the text », a draft
    /// written before `signature_below`): the text with the signature of the
    /// address it leaves from now. When « From » changes, the signature
    /// `before` at the end of the text (after the "-- " line, or on lines of its own) gives way to
    /// `after`'s, or goes when the new address has none, but for one line alone that closes the text
    /// without the "-- " line (a name typed); a text whose signature was changed or typed after by hand is left as
    /// it is; a text that had none (the address before had none) gets the new address's.
    pub fn signature_swapped(body: &str, before: Option<&str>, after: Option<&str>) -> String {
        let said = |signature: Option<&str>| signature.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let (before, after) = (said(before), said(after));
        if before == after {
            return body.to_string();
        }
        let rest = match before {
            Some(before) => match body.trim_end().strip_suffix(&format!("{SIGNATURE_LINE}\n{before}")) {
                Some(rest) => rest.trim_end(),
                None => {
                    // Closed with the signature's words alone: the new one's in their place.
                    let held = body.trim_end().strip_suffix(before.as_str()).filter(|rest| rest.is_empty() || rest.ends_with('\n'));
                    // Under a "-- " line, a signature written otherwise by hand.
                    return match (held.filter(|rest| !rest.lines().any(|line| line == SIGNATURE_LINE)), &after) {
                        // One line alone may be the name someone closes with: it stays.
                        (Some(rest), Some(after)) if before.contains('\n') => format!("{rest}{after}"),
                        (Some(rest), None) if before.contains('\n') => rest.trim_end().to_string(),
                        _ => body.to_string(),
                    };
                }
            },
            None => body,
        };
        let Some(after) = after else { return rest.to_string() };
        // Signed so already (a text that had no signature of the address before): as it is.
        if rest.trim_end().ends_with(&format!("{SIGNATURE_LINE}\n{after}")) {
            return rest.to_string();
        }
        // Written below the text whatever its words hold (« Jane » in « Jane
        // here. » once kept the home address's signature « Jane » out, the message unsigned).
        format!("{}\n\n{SIGNATURE_LINE}\n{after}", rest.trim_end())
    }

    /// Whether anything was written: an untouched draft is not worth keeping.
    pub fn is_empty(&self, signature: Option<&str>) -> bool {
        let body = self.body.replace(signature.unwrap_or("\u{0}").trim(), "").replace(SIGNATURE_LINE.trim_end(), "");
        body.trim().is_empty() && self.attachments.is_empty() && (self.kind != DraftKind::New || (self.to.is_empty() && self.subject.trim().is_empty()))
    }

    /// The original's attachments a forward carries, by index and name; none
    /// while it is encrypted (opened only at Send: [`Draft::forwarded_from`]).
    pub fn forwarded(&self) -> Vec<(u32, String)> {
        let raw = self.original_here().and_then(|path| crate::filelock::read_whole(&path).ok()).filter(|raw| !crate::pgp::is_encrypted(raw));
        self.forwarded_from(raw.as_deref())
    }

    /// The same from the original as it reads (`original`: opened in memory),
    /// read as the forward writes it (`reading::read_to_forward`): a picture
    /// its text carries again is not attached too; one it leaves out (too
    /// large, past the reader's bounds) is attached, never lost.
    pub fn forwarded_from(&self, original: Option<&[u8]>) -> Vec<(u32, String)> {
        let Some(raw) = original.filter(|_| self.kind == DraftKind::Forward && self.original_goes != OriginalGoes::Attached) else { return Vec::new() };
        // Its words in your text, its pictures are no longer in theirs: attached with the rest.
        let reading = if self.original_goes == OriginalGoes::InText {
            reading::read_bytes(raw)
        } else {
            reading::read_to_forward(raw, self.quote_plain).filter(|(reading, _)| !past_a_quote(reading)).map(|(reading, _)| reading)
        };
        let Some(reading) = reading else { return Vec::new() };
        reading.attachments.into_iter().filter(|a| !self.dropped.contains(&a.index)).map(|a| (a.index, a.name)).collect()
    }
}

/// The Message-ID a built message carries, bare (no angle brackets): what
/// Send ties the message to the tasks its draft was for (`wiring::engine::SENT_FOR`).
pub fn message_id_of(raw: &[u8]) -> Option<String> {
    let message = mail_parser::MessageParser::default().parse_headers(raw)?;
    message.message_id().map(crate::mailindex::bare_id).filter(|id| !id.is_empty())
}

/// A new message's own name, the left part of its Message-ID: unique to this moment and this program.
pub fn new_message_id() -> String {
    new_id()
}

/// A name unique enough for a draft or a Message-ID: the time, and a little of the process.
fn new_id() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // The time, then 32 bits from the system's secure random source (`ids`),
    // never a hash of the time alone: the shape of the ids made before.
    let random: [u8; 4] = crate::ids::random_bytes();
    format!("{:x}{:08x}", now.as_secs(), u32::from_le_bytes(random))
}

/// Whether `path` is one of the files Sioul copied for a draft from another
/// application (`handed`), which go with their draft.
pub fn is_own_copy(path: &Path) -> bool {
    own_copy_in(&crate::handed::Incoming::here().files(), path)
}

fn own_copy_in(copies: &Path, path: &Path) -> bool {
    use std::path::Component;
    path.starts_with(copies) && path.components().all(|c| !matches!(c, Component::ParentDir | Component::CurDir))
}

/// One of those copies removed, with its request's folder once empty;
/// nothing for any other file.
pub fn remove_own_copy(path: &Path) {
    remove_own_copy_in(&crate::handed::Incoming::here().files(), path);
}

fn remove_own_copy_in(copies: &Path, path: &Path) {
    if !own_copy_in(copies, path) {
        return;
    }
    let _ = crate::files::remove_file(path);
    if let Some(folder) = path.parent().filter(|folder| *folder != copies) {
        // Only when empty: another of its files may still be attached.
        let _ = crate::files::remove_dir(folder);
    }
}

/// "Jane <jane@example.org>" or "jane@example.org" → "jane@example.org".
pub fn address_of(entry: &str) -> Option<String> {
    let entry = entry.trim();
    let address = match (entry.rfind('<'), entry.rfind('>')) {
        (Some(open), Some(close)) if open < close => &entry[open + 1..close],
        _ => entry,
    };
    let address = address.trim();
    let (local, domain) = address.split_once('@')?;
    (!local.is_empty() && domain.contains('.') && !address.contains(char::is_whitespace)).then(|| address.to_string())
}

/// Splits what was typed in an address field: commas, semicolons and line
/// breaks separate, but not inside a quoted name or between "<" and ">"
/// ("\"Doe, Jane\" <jane@example.org>" is one recipient). A line whose quote
/// or "<" is left open splits at every comma and semicolon, so no one is lost.
pub fn split_addresses(field: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in field.split('\n') {
        let (mut quoted, mut escaped, mut angle) = (false, false, false);
        let mut pieces = vec![String::new()];
        for c in line.chars() {
            match c {
                _ if escaped => escaped = false,
                '\\' if quoted => escaped = true,
                '"' if !angle => quoted = !quoted,
                '<' if !quoted => angle = true,
                '>' if !quoted => angle = false,
                ',' | ';' if !quoted && !angle => {
                    pieces.push(String::new());
                    continue;
                }
                _ => {}
            }
            pieces.last_mut().into_iter().for_each(|p| p.push(c));
        }
        if quoted || angle {
            pieces = line.split([',', ';']).map(str::to_string).collect();
        }
        out.extend(pieces.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).map(str::to_string));
    }
    out
}

/// A reply, a reply to all or a forward, from the message at `original`:
/// recipients, subject and thread prefilled, the text left to you.
/// `own` holds your addresses, never answered to.
pub fn answer(original: &Path, kind: DraftKind, account: &str, own: &[String]) -> Option<Draft> {
    let raw = crate::files::read(original).ok()?;
    let message = MessageParser::default().parse(&raw)?;
    let mine = |address: &str| own.iter().any(|o| o.eq_ignore_ascii_case(address));
    let entries = |list: Option<&Address>| -> Vec<String> {
        list.map(|a| a.iter().filter_map(|p| p.address().map(|addr| entry(p.name(), addr))).collect()).unwrap_or_default()
    };
    let reply_to = entries(message.reply_to());
    let from = entries(message.from());
    // Your own message (in Sent): the answer goes where it went.
    let yours = !from.is_empty() && from.iter().all(|e| address_of(e).is_some_and(|a| mine(&a)));
    let to_answer = if yours {
        entries(message.to())
    } else if reply_to.is_empty() {
        from
    } else {
        reply_to
    };
    // The subject shown: an answer or a forward never carries a filter's tag (`subject::shown`).
    let words = crate::words::current();
    let subject = crate::subject::shown(&words, message.subject().unwrap_or("")).to_string();
    let message_id = message.message_id().map(str::to_string);
    let mut references: Vec<String> = message.references().as_text_list().map(|l| l.iter().map(|r| r.to_string()).collect()).unwrap_or_default();
    references.extend(message_id.clone());
    let mut draft = Draft::new(account);
    draft.kind = kind;
    draft.original = Some(original.to_path_buf());
    match kind {
        DraftKind::Forward => {
            draft.subject = prefixed(&subject, "Fwd:", &words.replies.forward);
        }
        DraftKind::Reply | DraftKind::ReplyAll => {
            draft.subject = prefixed(&subject, "Re:", &words.replies.reply);
            draft.in_reply_to = message_id;
            draft.references = references;
            draft.to = to_answer.into_iter().filter(|e| address_of(e).is_none_or(|a| !mine(&a))).collect();
            if kind == DraftKind::ReplyAll {
                let already: Vec<String> = draft.to.iter().filter_map(|e| address_of(e)).collect();
                let mut cc: Vec<String> = Vec::new();
                let others = if yours { Vec::new() } else { entries(message.to()) };
                for e in others.into_iter().chain(entries(message.cc())) {
                    let Some(address) = address_of(&e) else { continue };
                    let taken = mine(&address) || already.iter().chain(cc.iter().filter_map(|c| address_of(c)).collect::<Vec<_>>().iter()).any(|a| a.eq_ignore_ascii_case(&address));
                    if !taken {
                        cc.push(e);
                    }
                }
                draft.cc = cc;
            }
        }
        DraftKind::New => {}
    }
    Some(draft)
}

/// A person as an address field writes them: `Name <address>`, the name quoted where it must be.
pub fn entry(name: Option<&str>, address: &str) -> String {
    match name.filter(|n| !n.trim().is_empty() && *n != address) {
        Some(name) => format!("{} <{address}>", phrase(name.trim())),
        None => address.to_string(),
    }
}

/// A name as an address field writes it (RFC 5322 §3.2.5): as it is when it
/// holds only words, else between quotes, its quotes and backslashes escaped,
/// so that "Doe, Jane" stays one name and never ends the field or the address.
pub fn phrase(name: &str) -> String {
    let special = |c: char| matches!(c, '(' | ')' | '<' | '>' | '[' | ']' | ':' | ';' | '@' | '\\' | ',' | '.' | '"');
    if name.contains(special) { format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")) } else { name.to_string() }
}

/// "Re: Subject", once only: "Re: Re: Re:" helps nobody. `known`: the
/// prefixes your correspondents' mail programs write (`words::Replies`:
/// "TR:", "AW:"…), capitals and accents aside.
fn prefixed(subject: &str, prefix: &str, known: &[String]) -> String {
    let lower = crate::words::folded(subject);
    if known.iter().map(|k| crate::words::folded(k)).any(|k| !k.is_empty() && lower.starts_with(&k)) { subject.trim().to_string() } else { format!("{prefix} {}", subject.trim()) }
}

/// CommonMark with tables and strikethrough, as HTML. A line break typed in a
/// mail is meant, as in a chat or a GitHub comment: it is kept.
///
/// HTML written in the text (a note quoting a mail, a draft) shows as it was
/// written, never read: only marks of plain formatting (`<b>`, `<br>`) and
/// pictures of this computer or of the text itself stay, as the pictures a
/// vault's notes embed (`Vault::with_links`). A picture from elsewhere
/// ("![](https://…)", a tracking pixel) is a link to it: showing the text
/// fetches nothing.
pub fn markdown_html(markdown: &str) -> String {
    let mut out = String::new();
    pulldown_cmark::html::push_html(&mut out, shown_events(markdown, None, None).into_iter().map(|(event, _)| event));
    out
}

/// A message's text as its HTML version leaves (`build_with`, the copy on
/// the server) and as the writing window's Preview shows it: `markdown_html`'s
/// rules, except that no path of this computer is ever written. A picture
/// that is neither of the web nor written in the text (`data:image/…`) is
/// written as its words, or its file's name when it has none ("logo.png" of
/// "C:/Users/…/logo.png"), never its address; a link to a path (`path_here`)
/// as its words alone. A picture from the web stays a link to it. The notes'
/// writer is `markdown_html`, whose pictures of this computer draw.
///
/// Each element carries its own look (`looks`): mail programs leave out a
/// style said once for the whole message.
pub fn mail_html(markdown: &str) -> String {
    mail_html_of("", markdown)
}

/// The same, the pictures kept with the draft `id` (`textpictures`) left as
/// they are named: `textpictures::carried` then writes them as the message's parts.
pub(crate) fn mail_html_of(id: &str, markdown: &str) -> String {
    let mut out = String::new();
    pulldown_cmark::html::push_html(&mut out, looks(shown_events(markdown, None, Some(id)).into_iter().map(|(event, _)| event)).into_iter());
    out
}

/// A quote's look in a message that leaves: a rule on its left.
const QUOTE_LOOK: &str = "margin:0 0 0 .8ex;border-left:2px solid #999;padding-left:1ex";

/// The look of what is written, on each element itself, in the attributes and
/// the few styles every mail program draws, Outlook's (Word's drawing) too: a
/// table has its borders and its cells their alignment, a quote its rule,
/// code its fixed width, a box to tick is a character (a form's box is taken
/// out on the way). No colour of text nor of ground, so that a dark theme
/// stays readable. A quote typed is no `type="cite"`: that marks the message
/// answered, which readers fold.
fn looks<'a>(events: impl Iterator<Item = pulldown_cmark::Event<'a>>) -> Vec<pulldown_cmark::Event<'a>> {
    use pulldown_cmark::{Alignment, CowStr, Event, Tag, TagEnd};
    let html = |text: String| Event::InlineHtml(CowStr::from(text));
    let mut out = Vec::new();
    // The words of a picture written in the text go in its `alt`: left as they are.
    let mut pictures = 0usize;
    // The table being written: its columns' alignment, the cell's place in its row, whether the row is its head.
    let (mut columns, mut cell, mut head) = (Vec::new(), 0usize, false);
    for event in events {
        match event {
            Event::Start(Tag::Image { .. }) => {
                pictures += 1;
                out.push(event);
            }
            Event::End(TagEnd::Image) => {
                pictures = pictures.saturating_sub(1);
                out.push(event);
            }
            _ if pictures > 0 => out.push(event),
            Event::Start(Tag::Table(alignments)) => {
                columns = alignments;
                out.push(html("<table border=\"1\" cellpadding=\"6\" cellspacing=\"0\" style=\"border-collapse:collapse\">".into()));
            }
            Event::End(TagEnd::Table) => out.push(html("</tbody></table>\n".into())),
            Event::Start(Tag::TableHead) => {
                (cell, head) = (0, true);
                out.push(html("<thead><tr>".into()));
            }
            Event::End(TagEnd::TableHead) => {
                head = false;
                out.push(html("</tr></thead><tbody>\n".into()));
            }
            Event::Start(Tag::TableRow) => {
                cell = 0;
                out.push(html("<tr>".into()));
            }
            Event::End(TagEnd::TableRow) => out.push(html("</tr>\n".into())),
            Event::Start(Tag::TableCell) => {
                let align = match columns.get(cell) {
                    Some(Alignment::Left) => " align=\"left\"",
                    Some(Alignment::Center) => " align=\"center\"",
                    Some(Alignment::Right) => " align=\"right\"",
                    // A head's words are centred unless told otherwise, away from their column's.
                    _ if head => " align=\"left\"",
                    _ => "",
                };
                cell += 1;
                out.push(html(format!("<{}{align} style=\"border:1px solid #999\">", if head { "th" } else { "td" })));
            }
            Event::End(TagEnd::TableCell) => out.push(html(if head { "</th>" } else { "</td>" }.into())),
            Event::Start(Tag::BlockQuote(_)) => out.push(html(format!("<blockquote style=\"{QUOTE_LOOK}\">\n"))),
            Event::End(TagEnd::BlockQuote(_)) => out.push(html("</blockquote>\n".into())),
            Event::Start(Tag::CodeBlock(_)) => out.push(html("<pre style=\"font-family:monospace\"><code>".into())),
            Event::End(TagEnd::CodeBlock) => out.push(html("</code></pre>\n".into())),
            Event::Code(words) => out.push(html(format!("<code style=\"font-family:monospace\">{}</code>", escape(&words)))),
            Event::TaskListMarker(done) => out.push(Event::Text(CowStr::from(if done { "☑ " } else { "☐ " }))),
            other => out.push(other),
        }
    }
    out
}

/// A message's text as its plain version leaves: the Markdown as typed, but
/// what `mail_html` writes as words is its words here too, so that no path
/// of this computer leaves in either version. A picture written as words is
/// its words as typed (its file's name when it has none), a link to a path
/// its words, a reference that names a path (or such a picture) left out,
/// and a picture typed as HTML (`pictures_as_words`) its words.
pub fn mail_text(markdown: &str) -> String {
    use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};
    let parser = Parser::new_ext(markdown, markdown_options());
    // Each reference: its label, where it leads, its place in the text.
    let references: Vec<(String, String, std::ops::Range<usize>)> = parser.reference_definitions().iter().map(|(label, def)| (label.to_lowercase(), def.dest.to_string(), def.span.clone())).collect();
    let by_reference = |kind: LinkType| matches!(kind, LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut);
    let mut spans: Vec<Said> = Vec::new();
    // Each picture and link open: its place in `spans` when it is written as
    // its words, and its words' bytes so far. The labels of references used so.
    let mut open: Vec<Option<(usize, Option<std::ops::Range<usize>>)>> = Vec::new();
    let mut said: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (event, range) in parser.into_offset_iter() {
        if let Some(Some((_, words))) = open.last_mut()
            && !matches!(event, Event::End(TagEnd::Image | TagEnd::Link))
        {
            let words = words.get_or_insert_with(|| range.clone());
            words.start = words.start.min(range.start);
            words.end = words.end.max(range.end);
        }
        match event {
            Event::Start(Tag::Image { link_type, dest_url, id, .. }) => {
                if web_address(&dest_url) {
                    open.push(None);
                    continue;
                }
                if by_reference(link_type) {
                    said.insert(id.to_lowercase());
                }
                // One written in the text is its words too: its own is figures by the thousand.
                spans.push(Said { range, words: None, instead: if written_in(&dest_url) { String::new() } else { file_name_of(&dest_url) } });
                open.push(Some((spans.len() - 1, None)));
            }
            Event::Start(Tag::Link { link_type, dest_url, id, .. }) => {
                // An address typed as `<name@example.org>` is a mail's link (its `mailto:` added by the writer).
                if link_type == LinkType::Email || !path_here(&dest_url) {
                    open.push(None);
                    continue;
                }
                if by_reference(link_type) {
                    said.insert(id.to_lowercase());
                }
                spans.push(Said { range, words: None, instead: String::new() });
                open.push(Some((spans.len() - 1, None)));
            }
            Event::End(TagEnd::Image | TagEnd::Link) => {
                if let Some(Some((at, words))) = open.pop() {
                    // Words of blank only: a picture's file's name, as `mail_html` writes it.
                    let named = !spans[at].instead.is_empty();
                    spans[at].words = words.filter(|w| !(named && markdown[w.clone()].trim().is_empty()));
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => {
                if let std::borrow::Cow::Owned(words) = pictures_as_words(&markdown[range.clone()]) {
                    spans.push(Said { range, words: None, instead: words });
                }
            }
            _ => {}
        }
    }
    // A definition goes when a link or a picture written as its words uses it, or when it names a
    // place (a path, a share): « [Lundi]: 14h », a definition for CommonMark, stays words typed.
    for (label, dest, range) in references {
        if names_a_place(&dest) || said.contains(&label) {
            spans.push(Said { range, words: None, instead: String::new() });
        }
    }
    spans.sort_by_key(|s| (s.range.start, std::cmp::Reverse(s.range.end)));
    let mut out = String::with_capacity(markdown.len());
    plain_written(markdown, 0, markdown.len(), &spans, &mut 0, &mut out);
    out
}

/// A piece of a message's text that its plain version writes otherwise (`mail_text`).
struct Said {
    range: std::ops::Range<usize>,
    /// Its words, written in its place, what they hold written out the same way.
    words: Option<std::ops::Range<usize>>,
    /// Else what goes in its place: a picture's file's name, HTML's words, nothing.
    instead: String,
}

/// The text from `at` to `to` (`mail_text`), each span in it written as its
/// words or what goes instead; `next` is the first span not met yet. Spans
/// are sorted by where they start, the outer first, and nest or stand apart,
/// as the parser's events do: each is met once.
fn plain_written(source: &str, mut at: usize, to: usize, spans: &[Said], next: &mut usize, out: &mut String) {
    while let Some(span) = spans.get(*next) {
        if span.range.start >= to {
            break;
        }
        *next += 1;
        // Inside a span written already.
        if span.range.start < at {
            continue;
        }
        out.push_str(&source[at..span.range.start]);
        match &span.words {
            Some(words) => plain_written(source, words.start, words.end, spans, next, out),
            None => out.push_str(&span.instead),
        }
        at = span.range.end.min(to).max(at);
    }
    out.push_str(&source[at..to]);
}

/// An address of the web, "http://…" or "https://…": the only pictures a
/// message names by their address (as a link to them).
fn web_address(address: &str) -> bool {
    let lower = address.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// A picture written in the text itself (`data:image/…`): no path in it.
fn written_in(address: &str) -> bool {
    address.trim().to_ascii_lowercase().starts_with("data:image/")
}

/// The schemes a link of a message keeps (the design's rule 3: no `href`
/// holds a path): the web's, and those of a mail, a call, a text, a place
/// and a chat, which a recipient opens wherever they are.
const LINKS_THAT_LEAVE: &[&str] = &["http", "https", "mailto", "tel", "sms", "geo", "xmpp", "ftp", "sftp", "webcal", "sip", "matrix", "magnet"];

/// Whether a link's address stays here, as its words, rather than leave in a
/// message: a path of this computer or of its network (a `file:` address, a
/// drive letter "C:/…" or "C:\…", a backslash, "//host/…", no scheme at all:
/// "cv.pdf", "../a", "/home/…", "#top"), and any scheme but those a
/// recipient opens (`LINKS_THAT_LEAVE`): a thing of Sioul's (`sioul:`), a
/// share (`smb:`, `nfs:`), anything else. An empty
/// address is no link to keep from anyone.
fn path_here(address: &str) -> bool {
    let lower = address.trim().to_ascii_lowercase();
    if lower.is_empty() || web_address(&lower) {
        return false;
    }
    if lower.starts_with("file:") || lower.contains('\\') || lower.starts_with("//") {
        return true;
    }
    !scheme_of(&lower).is_some_and(|scheme| LINKS_THAT_LEAVE.contains(&scheme))
}

/// An address's scheme, when it reads as one: a letter, then letters,
/// digits, "+", "-" or "."; two characters at least (a single letter is a
/// drive). "14:30" has none.
fn scheme_of(address: &str) -> Option<&str> {
    address.split_once(':').map(|(scheme, _)| scheme).filter(|scheme| {
        scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Whether an address that stays here (`path_here`) names a place: a path
/// with a slash or a backslash, a drive letter, `file:`, or a scheme no
/// recipient opens (`sioul:`, `smb:`); not words alone ("14h", "14:30",
/// "cv.pdf"), nor a site written without its scheme ("www.example.org/page").
fn names_a_place(address: &str) -> bool {
    let address = address.trim();
    let drive = address.len() >= 2 && address.as_bytes()[0].is_ascii_alphabetic() && address.as_bytes()[1] == b':';
    let site = address.to_ascii_lowercase().starts_with("www.");
    path_here(address) && !site && (address.contains('/') || address.contains('\\') || drive || scheme_of(address).is_some())
}

/// The file a picture's address names, for its words when it has none:
/// "logo.png" of "C:\Users\…\logo.png" or "file:///home/…/my%20logo.png"
/// ("my logo.png"), never a folder; empty when the address ends with one.
/// Decoded first, then cut at its last separator: "..%2F..%2Fme%2Flogo.png"
/// is "logo.png".
fn file_name_of(address: &str) -> String {
    let path = address.trim().split(['?', '#']).next().unwrap_or_default();
    let decoded = crate::contacts::percent_decoded(path);
    let name = decoded.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    // A picture kept with a draft has no name of its own.
    if crate::textpictures::shaped(name) { String::new() } else { name.to_string() }
}

/// HTML typed in a message (`mail_html`, `mail_text`): each `<img>` whose
/// source is neither of the web nor written in (`data:image/…`), or that has
/// none, becomes its words (`alt`), or its file's name when it has none, so
/// that no path of this computer leaves; the rest as it is. Borrowed when
/// nothing changed.
fn pictures_as_words(raw: &str) -> std::borrow::Cow<'_, str> {
    let lower = raw.to_ascii_lowercase();
    let mut out: Option<String> = None;
    let (mut copied, mut from) = (0usize, 0usize);
    while let Some(at) = lower[from..].find("<img").map(|at| from + at) {
        from = at + "<img".len();
        if !raw[from..].starts_with(char::is_whitespace) {
            continue;
        }
        // The tag, to its ">" outside quotes.
        let mut quote: Option<char> = None;
        let Some(end) = raw[from..]
            .char_indices()
            .find(|&(_, c)| match quote {
                Some(q) => {
                    if c == q {
                        quote = None;
                    }
                    false
                }
                None if c == '"' || c == '\'' => {
                    quote = Some(c);
                    false
                }
                None => c == '>',
            })
            .map(|(i, _)| from + i)
        else {
            break;
        };
        let Some(attributes) = tag_attributes(raw[from..end].trim_end_matches('/')) else { continue };
        let value = |name: &str| attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.trim().to_string());
        if value("src").is_some_and(|src| web_address(&src) || written_in(&src)) {
            continue;
        }
        let words = value("alt")
            .map(|alt| alt.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
            .filter(|alt| !alt.trim().is_empty())
            .unwrap_or_else(|| value("src").map(|src| file_name_of(&src)).unwrap_or_default());
        let out = out.get_or_insert_with(|| String::with_capacity(raw.len()));
        out.push_str(&raw[copied..at]);
        out.push_str(&words);
        copied = end + 1;
        from = end + 1;
    }
    match out {
        None => std::borrow::Cow::Borrowed(raw),
        Some(mut out) => {
            out.push_str(&raw[copied..]);
            std::borrow::Cow::Owned(out)
        }
    }
}

/// The Markdown Sioul reads: CommonMark with tables, strikethrough and task lists.
fn markdown_options() -> pulldown_cmark::Options {
    use pulldown_cmark::Options;
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// A note's checklist drawn to be ticked (`note_blocks`): the line of the
/// note's file its drawn text starts on (from 0: its front matter and title
/// left out above it), and the lines of the file that hold the checklist's
/// items (`checklist::items` of the whole file), which the window may tick.
#[derive(Debug, Clone, Default)]
pub struct NoteBoxes {
    pub first: usize,
    pub listed: std::collections::BTreeSet<usize>,
}

impl NoteBoxes {
    /// The boxes of `file`, a note's whole text, drawn from its line `first`.
    pub fn of(file: &str, first: usize) -> NoteBoxes {
        NoteBoxes { first, listed: crate::checklist::items(file).iter().map(|i| i.line).collect() }
    }
}

/// A picture open while `shown_events` writes it: drawn as it is; from
/// elsewhere, written as a link to it (its address, whether it has words,
/// whether the link is its own: in a link, its words are enough); or, in a
/// message, of this computer, written as its words or its file's name.
enum Drawn {
    Kept,
    Far { address: String, words: bool, link: bool },
    Near { name: String, words: bool },
}

/// The events of `markdown` as `markdown_html` and `markdown_blocks` write
/// them, its rules applied (HTML written in it, pictures from elsewhere, line
/// breaks), each with the bytes of `markdown` it comes from.
///
/// With `boxes` (a note's), a task list's box (GFM's `[ ]` and `[x]`, and
/// `[-]`, not needed this time: `checklist`) is drawn as ☐, ☑ or ⊟, a link
/// `sioul-check:<its line in the file>` where the file's checklist holds that
/// line (`NoteBoxes::listed`), else for reading only; never in a block of
/// code, which the parser keeps as written. Without, a box is GFM's HTML.
///
/// With `mail` (a message that leaves, `mail_html`), no path of this
/// computer is written: a picture neither of the web nor written in is its
/// words, or its file's name, and a link to a path (`path_here`) its words.
/// `mail` is the draft's id, whose own pictures (`textpictures`) stay named; "" for none.
fn shown_events<'a>(markdown: &'a str, boxes: Option<&NoteBoxes>, mail: Option<&str>) -> Vec<(pulldown_cmark::Event<'a>, std::ops::Range<usize>)> {
    use pulldown_cmark::{CowStr, Event, Parser, Tag, TagEnd};
    use crate::checklist::Mark;
    let options = markdown_options();
    let mut events: Vec<(Event, std::ops::Range<usize>)> = Vec::new();
    // Links kept open around here, the lines of a block of HTML so far, each
    // picture open (`Drawn`), and whether each link open is kept (a message's
    // link to a path is its words alone).
    let (mut links, mut lines) = (0usize, 0usize);
    let mut drawn: Vec<Drawn> = Vec::new();
    let mut kept_links: Vec<bool> = Vec::new();
    // Where each line starts, for a box's line; the parser's texts merged when
    // boxes are drawn: it cuts "[-] Keys" at its bracket.
    let starts: Vec<usize> = std::iter::once(0).chain(markdown.match_indices('\n').map(|(at, _)| at + 1)).collect();
    let line_of = |offset: usize| starts.partition_point(|&s| s <= offset).saturating_sub(1);
    let mut parsed: Vec<(Event, std::ops::Range<usize>)> = Vec::new();
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        if boxes.is_some()
            && let (Event::Text(more), Some((Event::Text(text), at))) = (&event, parsed.last_mut())
            && at.end == range.start
        {
            *text = CowStr::from(format!("{text}{more}"));
            at.end = range.end;
            continue;
        }
        parsed.push((event, range));
    }
    let boxed = |mark: Mark, offset: usize| {
        let boxes = boxes.expect("drawn with boxes");
        let line = boxes.first + line_of(offset);
        Event::InlineHtml(CowStr::from(crate::description::box_html(mark, boxes.listed.contains(&line).then_some(line))))
    };
    for (event, range) in parsed {
        if let (Some(Drawn::Far { words, .. } | Drawn::Near { words, .. }), Event::Text(text) | Event::Code(text)) = (drawn.last_mut(), &event) {
            *words |= !text.trim().is_empty();
        }
        // An item's first words: "[-] …" is a box too (not needed this time), which GFM does not read.
        let first_words = boxes.is_some()
            && links == 0
            && !drawn.iter().any(|d| matches!(d, Drawn::Far { .. }))
            && matches!(events.as_slice(), [.., (Event::Start(Tag::Item), _)] | [.., (Event::Start(Tag::Item), _), (Event::Start(Tag::Paragraph), _)]);
        if let Event::Text(text) = &event
            && first_words
            && let Some(rest) = text.strip_prefix("[-]")
            && rest.starts_with(char::is_whitespace)
        {
            events.push((boxed(Mark::Skipped, range.start), range.clone()));
            events.push((Event::Text(CowStr::from(rest.trim_start().to_string())), range));
            continue;
        }
        if let Event::TaskListMarker(done) = event
            && boxes.is_some()
        {
            events.push((boxed(if done { Mark::Done } else { Mark::Open }, range.start), range));
            continue;
        }
        let mut push = |event: Event<'static>| events.push((event, range.clone()));
        match event {
            Event::SoftBreak => push(Event::HardBreak),
            Event::Start(Tag::HtmlBlock) => {
                lines = 0;
                push(Event::Start(Tag::Paragraph));
            }
            Event::End(TagEnd::HtmlBlock) => push(Event::End(TagEnd::Paragraph)),
            Event::Html(raw) => {
                if lines > 0 {
                    push(Event::HardBreak);
                }
                lines += 1;
                push(written_html(raw.trim_end_matches('\n'), mail.is_some()));
            }
            Event::InlineHtml(raw) => push(written_html(&raw, mail.is_some())),
            // A message's picture of this computer: its words pass as words, its file's name when none.
            Event::Start(Tag::Image { dest_url, .. }) if mail.is_some_and(|id| !web_address(&dest_url) && !written_in(&dest_url) && !crate::textpictures::is_name(id, &dest_url)) => {
                drawn.push(Drawn::Near { name: file_name_of(&dest_url), words: false });
            }
            Event::Start(Tag::Image { link_type, dest_url, title, id }) if !local_source(&dest_url) => {
                drawn.push(Drawn::Far { address: dest_url.to_string(), words: false, link: links == 0 });
                if links == 0 {
                    events.push((Event::Start(Tag::Link { link_type, dest_url, title, id }), range));
                }
            }
            Event::Start(Tag::Image { .. }) => {
                drawn.push(Drawn::Kept);
                events.push((event, range));
            }
            Event::End(TagEnd::Image) => match drawn.pop() {
                Some(Drawn::Far { address, words, link }) => {
                    if !words {
                        push(Event::Text(address.into()));
                    }
                    if link {
                        push(Event::End(TagEnd::Link));
                    }
                }
                Some(Drawn::Near { name, words }) => {
                    if !words && !name.is_empty() {
                        push(Event::Text(name.into()));
                    }
                }
                Some(Drawn::Kept) | None => push(Event::End(TagEnd::Image)),
            },
            Event::Start(Tag::Link { link_type, dest_url, .. }) if mail.is_some() && link_type != pulldown_cmark::LinkType::Email && path_here(&dest_url) => kept_links.push(false),
            Event::Start(Tag::Link { .. }) => {
                links += 1;
                kept_links.push(true);
                events.push((event, range));
            }
            Event::End(TagEnd::Link) => {
                if kept_links.pop().unwrap_or(true) {
                    links = links.saturating_sub(1);
                    events.push((event, range));
                }
            }
            other => events.push((other, range)),
        }
    }
    events
}

/// A block of a text at its top level, as `markdown_html` writes it: a
/// heading, a paragraph, a code block, a quote, a table, a rule, a block of
/// HTML written in it; a list at the top is cut into its items, each with
/// what it holds (a nested list stays in its item), in a list of its own that
/// keeps its number (`<ol start="4">`). The Notes page reads a note as a
/// list of these, laying out only those in sight (docs/tasks.md, "Notes: a long note opens at once").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Block {
    /// Its HTML. The blocks' joined, an item's own list said once around
    /// its list's items (`</ol>\n<ol start="5">\n` left out between them), are
    /// `markdown_html`'s.
    pub html: String,
    /// The line of the text it starts on, from 1.
    pub line: usize,
    /// The element the whole text draws its first line in, for the space
    /// above it: "p", "h1" to "h6", "ul", "ol", "pre", "blockquote", "table",
    /// "hr"; an item after the first of its list: "li" when its words start
    /// it, "li p" when a paragraph does (a list whose items are apart),
    /// "li pre", "li ul"… for another block.
    pub kind: String,
    /// The element the whole text draws its last line in, for the space
    /// under it: as `kind` for a block at the top; for an item, "li" when its
    /// own words end it, else its last block's ("ul" for a nested list).
    pub end: String,
    /// It holds a picture: its size follows the width it is shown in.
    pub picture: bool,
}

/// The element a block's tag is drawn in; none for the marks of words (a link, emphasis).
fn drawn_in(tag: &pulldown_cmark::Tag) -> Option<String> {
    use pulldown_cmark::Tag;
    Some(match tag {
        Tag::Paragraph | Tag::HtmlBlock => "p".into(),
        Tag::Heading { level, .. } => level.to_string(),
        Tag::List(Some(_)) => "ol".into(),
        Tag::List(None) => "ul".into(),
        Tag::CodeBlock(_) => "pre".into(),
        Tag::BlockQuote(_) => "blockquote".into(),
        Tag::Table(_) => "table".into(),
        _ => return None,
    })
}

/// The blocks of `markdown` at its top level (`Block`), from the events
/// `markdown_html` writes, never by cutting its HTML.
pub fn markdown_blocks(markdown: &str) -> Vec<Block> {
    blocks(markdown, None)
}

/// A note's blocks (`markdown_blocks`), its checklist's boxes drawn to be
/// ticked (`NoteBoxes`, `shown_events`): the Notes page ticks them while the
/// note is read (docs/tasks.md, "Notes").
pub fn note_blocks(markdown: &str, boxes: &NoteBoxes) -> Vec<Block> {
    blocks(markdown, Some(boxes))
}

fn blocks(markdown: &str, boxes: Option<&NoteBoxes>) -> Vec<Block> {
    use pulldown_cmark::{Event, Tag, TagEnd};
    let mut blocks = Vec::new();
    // Lines counted so far: up to which byte, and how many.
    let (mut counted, mut line) = (0usize, 1usize);
    let mut line_at = |at: usize| {
        let at = at.clamp(counted, markdown.len());
        line += markdown.as_bytes()[counted..at].iter().filter(|&&b| b == b'\n').count();
        counted = at;
        line
    };
    let mut write = |events: Vec<Event>, start: usize, kind: String, end: String| {
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, events.into_iter());
        let picture = html.contains("<img ");
        blocks.push(Block { html, line: line_at(start), kind, end, picture });
    };
    // The block being read: its events, where it starts, the elements its
    // first and last lines are drawn in. A list at the top being cut: whether
    // it is numbered, its next item's number, and whether an item of it was written.
    let mut piece: Vec<Event> = Vec::new();
    let (mut start, mut first, mut last) = (0usize, String::new(), String::new());
    let mut list: Option<(bool, Option<u64>, bool)> = None;
    let mut depth = 0usize;
    for (event, range) in shown_events(markdown, boxes, None) {
        match (&event, depth, list.is_some()) {
            // A list at the top: its items are the blocks.
            (Event::Start(Tag::List(number)), 0, _) => {
                list = Some((number.is_some(), *number, false));
                depth = 1;
            }
            (Event::End(TagEnd::List(_)), 1, true) => {
                list = None;
                depth = 0;
            }
            (Event::Start(Tag::Item), 1, true) => {
                start = range.start;
                first.clear();
                last.clear();
                depth = 2;
                piece.push(event);
            }
            (Event::End(TagEnd::Item), 2, true) => {
                piece.push(event);
                depth = 1;
                if let Some((numbered, number, written)) = list.as_mut() {
                    let kind = match (*written, first.as_str()) {
                        (false, _) => if *numbered { "ol" } else { "ul" }.to_string(),
                        (true, "" | "li") => "li".to_string(),
                        (true, block) => format!("li {block}"),
                    };
                    let end = if last.is_empty() { "li".to_string() } else { std::mem::take(&mut last) };
                    let mut events = Vec::with_capacity(piece.len() + 2);
                    events.push(Event::Start(Tag::List(*number)));
                    events.append(&mut piece);
                    events.push(Event::End(TagEnd::List(*numbered)));
                    write(events, start, kind, end);
                    *number = number.map(|n| n + 1);
                    *written = true;
                }
            }
            (_, 0, _) => {
                start = range.start;
                match &event {
                    Event::Start(opened) => {
                        first = drawn_in(opened).unwrap_or_else(|| "p".into());
                        depth = 1;
                        piece.push(event);
                    }
                    Event::Rule => write(vec![event], start, "hr".into(), "hr".into()),
                    _ => write(vec![event], start, "p".into(), "p".into()),
                }
            }
            _ => {
                // In an item, right inside it: a block of its own, or its own words.
                if list.is_some() && depth == 2 {
                    let drawn = match &event {
                        Event::Start(opened) => drawn_in(opened).unwrap_or_else(|| "li".into()),
                        _ => "li".into(),
                    };
                    if first.is_empty() {
                        first.clone_from(&drawn);
                    }
                    last = drawn;
                }
                match &event {
                    Event::Start(_) => depth += 1,
                    Event::End(_) => depth -= 1,
                    _ => {}
                }
                piece.push(event);
                if depth == 0 {
                    let kind = std::mem::take(&mut first);
                    write(std::mem::take(&mut piece), start, kind.clone(), kind);
                }
            }
        }
    }
    blocks
}

/// Marks of plain formatting kept from HTML written in Markdown: they fetch nothing.
const PLAIN_MARKS: &[&str] = &["b", "i", "u", "s", "em", "strong", "del", "sub", "sup", "mark", "kbd", "br"];

/// One piece of HTML written in Markdown: a mark of plain formatting, or a
/// picture of this computer rebuilt from its address, size and words alone;
/// anything else as text, shown as it was written. In a message (`mail`), a
/// picture of this computer is its words first (`pictures_as_words`): only
/// one written in (`data:image/…`) stays a picture.
fn written_html(raw: &str, mail: bool) -> pulldown_cmark::Event<'static> {
    use pulldown_cmark::{CowStr, Event};
    let raw = if mail { pictures_as_words(raw) } else { std::borrow::Cow::Borrowed(raw) };
    match plain_mark(&raw).or_else(|| local_picture(&raw)) {
        Some(kept) => Event::InlineHtml(CowStr::from(kept)),
        None => Event::Text(CowStr::from(raw.into_owned())),
    }
}

/// "<b>", "</b>", "<br/>": a mark of `PLAIN_MARKS`, without attributes.
fn plain_mark(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('<')?.strip_suffix('>')?;
    let (closing, name) = inner.strip_prefix('/').map_or((false, inner), |n| (true, n));
    let name = name.trim_end_matches('/').trim().to_ascii_lowercase();
    PLAIN_MARKS.contains(&name.as_str()).then(|| if closing { format!("</{name}>") } else { format!("<{name}>") })
}

/// "<img src=… width=… height=… alt=…>" whose picture is on this computer or
/// in the text itself (`local_source`); its other attributes are left out.
fn local_picture(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('<')?.strip_suffix('>')?.trim_end_matches('/');
    let rest = inner.get(..3).filter(|tag| tag.eq_ignore_ascii_case("img")).and_then(|_| inner.get(3..))?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let attributes = tag_attributes(rest)?;
    let value = |name: &str| attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.trim());
    let src = value("src").filter(|s| local_source(s))?;
    let mut out = format!("<img src=\"{}\"", escape_attribute(src));
    for name in ["width", "height"] {
        if let Some(size) = value(name).filter(|v| (1..=5).contains(&v.len()) && v.chars().all(|c| c.is_ascii_digit())) {
            out.push_str(&format!(" {name}=\"{size}\""));
        }
    }
    if let Some(alt) = value("alt") {
        out.push_str(&format!(" alt=\"{}\"", escape_attribute(alt)));
    }
    out.push('>');
    Some(out)
}

/// A tag's attributes after its name, names lowercase; none when the text is
/// not one tag's attributes (another tag, a stray quote).
fn tag_attributes(text: &str) -> Option<Vec<(String, String)>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        if i == chars.len() {
            return Some(out);
        }
        let start = i;
        while chars.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_') {
            i += 1;
        }
        if i == start {
            return None;
        }
        let name = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        let mut value = String::new();
        if chars.get(i) == Some(&'=') {
            i += 1;
            while chars.get(i).is_some_and(|c| c.is_whitespace()) {
                i += 1;
            }
            match chars.get(i) {
                Some(&quote) if quote == '"' || quote == '\'' => {
                    let end = i + 1 + chars[i + 1..].iter().position(|&c| c == quote)?;
                    value = chars[i + 1..end].iter().collect();
                    i = end + 1;
                }
                _ => {
                    let start = i;
                    while chars.get(i).is_some_and(|c| !c.is_whitespace() && !"\"'<>=`".contains(*c)) {
                        i += 1;
                    }
                    if i == start {
                        return None;
                    }
                    value = chars[start..i].iter().collect();
                }
            }
        }
        out.push((name, value));
    }
}

/// Whether a picture's address stays on this computer: a path (from the
/// note's folder, or from the root), a `file:` address without a host, or the
/// picture itself (`data:image/…`). Never "//host/…", "\\host\…" nor
/// "file://host/…", which reach a server (on Windows, with your credentials).
fn local_source(src: &str) -> bool {
    let lower = src.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.contains('\\') || lower.contains("%2f") || lower.contains("%5c") {
        return false;
    }
    if let Some(data) = lower.strip_prefix("data:") {
        return data.starts_with("image/");
    }
    if let Some(rest) = lower.strip_prefix("file://") {
        let path = rest.strip_prefix("localhost").unwrap_or(rest);
        return path.starts_with('/') && !path.starts_with("//");
    }
    // An address with a scheme ("https:", "smb:", "c:") is not a path.
    let scheme = lower.split_once(':').is_some_and(|(scheme, _)| !scheme.contains(['/', '?', '#']));
    !scheme && !lower.starts_with("//")
}

pub(crate) fn escape_attribute(text: &str) -> String {
    escape(text).replace('"', "&quot;")
}

/// What goes out, besides the bytes: who it is from and to whom it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// The message, as it goes to `recipients` and into Sent.
    pub raw: Vec<u8>,
    pub from: String,
    /// Its recipients: To, Cc, and Bcc unless it was encrypted; none when an
    /// encrypted message has only Bcc recipients (then `raw` goes to Sent alone).
    pub recipients: Vec<String>,
    /// Copies of their own, each to one recipient alone: an encrypted
    /// message's Bcc recipients, each copy encrypted to them and to you, so
    /// that no one reads which key was added for them. Empty otherwise.
    pub apart: Vec<Apart>,
}

/// A copy of a message that goes to one recipient alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apart {
    pub recipient: String,
    pub raw: Vec<u8>,
}

/// The message as it goes out, from a draft: your text, then what it quotes or
/// forwards, the attachments, the thread. `from` is the account's name and
/// address, `signature` its signature, for a draft that has it below its text.
pub fn build(draft: &Draft, from: (&str, &str), tr: &Translator, date: i64, signature: Option<&Signature>) -> Result<Outgoing, String> {
    // An encrypted original is never quoted unprotected.
    let original = draft.original_here().and_then(|path| crate::filelock::read_whole(&path).ok()).filter(|raw| !crate::pgp::is_encrypted(raw));
    build_with(draft, from, tr, date, None, None, original.as_deref(), signature)
}

/// The copy of a draft kept in its account's Drafts folder for other mail
/// programs (`draftserver`): your text, as Markdown and as HTML, your own
/// attachments with `attached` (none past `draftserver::ATTACHED_AT_MOST` in
/// all, nor a file this device does not hold), the recipients (Bcc too, as
/// mail programs keep a draft's), the subject and the thread, marked as
/// Sioul's with its id and version (`mark`, in `draftserver::HEADER`;
/// `message_id`, without its angle brackets), with the signature as it would
/// leave (`signature`). Never the message it answers
/// or forwards, which goes at Send. With `encrypt`
/// (`draftserver::wants_encryption`), it is encrypted to `own` (your
/// certificates), its subject and Bcc inside it and "..." as the outer
/// subject (protected headers); none when `own` is empty: nothing of it lies
/// on a server in clear.
#[allow(clippy::too_many_arguments)]
pub fn server_copy(draft: &Draft, from: (&str, &str), date: i64, mark: &str, message_id: &str, encrypt: bool, attached: bool, own: &[&sequoia_openpgp::Cert], signature: Option<&Signature>) -> Result<Option<Vec<u8>>, String> {
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::headers::raw::Raw;
    use mail_builder::mime::MimePart;
    if encrypt && own.is_empty() {
        return Ok(None);
    }
    // As it would leave: no path of this computer (`mail_html`, `mail_text`), another mail program may send it.
    let signed = signature.and_then(|block| block.leaving(draft, message_id)).unwrap_or_default();
    let (text_html, mut pictures) = crate::textpictures::carried(&draft.id, &draft.body, message_id);
    let html = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>{}{}</body></html>", text_html, signed.html);
    pictures.extend(signed.pictures);
    checked(&html, &pictures.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>())?;
    let html = with_pictures(MimePart::new("text/html", html), own_parts(pictures));
    let alternative = MimePart::new("multipart/alternative", vec![MimePart::new("text/plain", above_signature(mail_text(&draft.body), &signed.text)), html]);
    let held: Vec<&PathBuf> = draft.attachments.iter().filter(|p| p.present_file()).collect();
    let size: u64 = held.iter().filter_map(|p| crate::files::metadata(p).ok()).map(|m| m.len()).sum();
    let mut files = Vec::new();
    if attached && size <= crate::draftserver::ATTACHED_AT_MOST {
        for path in held {
            let bytes = crate::files::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let name = path.file_name().map_or_else(|| "attachment".to_string(), |n| n.to_string_lossy().to_string());
            files.push(MimePart::new(mime_of(&name), bytes).attachment(name));
        }
    }
    let content = if files.is_empty() {
        alternative
    } else {
        let mut parts = vec![alternative];
        parts.extend(files);
        MimePart::new("multipart/mixed", parts)
    };
    let pairs = |list: &[String]| -> Vec<(String, String)> { list.iter().filter_map(|e| Some((name_of(e), address_of(e)?))).collect() };
    let (to, cc, bcc) = (pairs(&draft.to), pairs(&draft.cc), pairs(&draft.bcc));
    let (body, subject) = if encrypt {
        // Protected headers: the subject and Bcc inside what is encrypted, "..." outside.
        // The parameter's name held apart: `attribute("…")` reads as a message's key to tools/check-messages.py.
        let protected = "protected-headers";
        let mut inner = MimePart::new(ContentType::new("multipart/mixed").attribute(protected, "v1"), vec![content]).header("Subject", mail_builder::headers::text::Text::new(draft.subject.as_str()));
        if !bcc.is_empty() {
            inner = inner.header("Bcc", mail_builder::headers::address::Address::from(bcc.clone()));
        }
        let mut entity = Vec::new();
        inner.write_part(&mut entity);
        if entity.ends_with(b"\r\n") {
            entity.truncate(entity.len() - 2);
        }
        let sealed = crate::pgp::encrypt_each(&entity, &[own.to_vec()], None)?.into_iter().next().ok_or("nothing encrypted")?;
        let part = MimePart::new(
            ContentType::new("multipart/encrypted").attribute("protocol", "application/pgp-encrypted"),
            vec![
                MimePart::new("application/pgp-encrypted", "Version: 1\r\n".as_bytes()).transfer_encoding("7bit"),
                MimePart::new(ContentType::new("application/octet-stream").attribute("name", "encrypted.asc"), sealed.into_bytes()).inline().transfer_encoding("7bit"),
            ],
        );
        (part, "...".to_string())
    } else {
        (content, draft.subject.clone())
    };
    let as_pairs = |list: &[(String, String)]| -> Vec<(String, String)> { list.to_vec() };
    let mut message = MessageBuilder::new().from(sender(from)).subject(subject).message_id(message_id).date(date).header(crate::draftserver::HEADER, Raw::new(mark)).body(body);
    if !to.is_empty() {
        message = message.to(as_pairs(&to));
    }
    if !cc.is_empty() {
        message = message.cc(as_pairs(&cc));
    }
    // An encrypted copy keeps its Bcc inside, as a sent encrypted message shows it to nobody.
    if !bcc.is_empty() && !encrypt {
        message = message.bcc(as_pairs(&bcc));
    }
    if let Some(reply_to) = &draft.in_reply_to {
        message = message.in_reply_to(reply_to.as_str());
    }
    if !draft.references.is_empty() {
        message = message.references(draft.references.iter().map(String::as_str).collect::<Vec<_>>());
    }
    message.write_to_vec().map(Some).map_err(|e| e.to_string())
}

/// How a message is protected, with one of two standards: OpenPGP, signed with your key,
/// encrypted to these keys (the recipients' and yours, to read it in Sent); or S/MIME.
#[derive(Default)]
pub struct Protection<'a> {
    /// Your key's signer: a key here, opened with its passphrase
    /// (`pgp::here_signer`), or a security key's (`securitykey::CardSigner`).
    pub sign: Option<&'a mut (dyn sequoia_openpgp::crypto::Signer + Send + Sync)>,
    /// The keys of To and Cc, and yours: the message that goes to them and to Sent.
    pub encrypt_to: Vec<&'a sequoia_openpgp::Cert>,
    /// Each Bcc recipient's address and the keys its own copy is encrypted
    /// to (theirs and yours), when the message is encrypted: never among
    /// `encrypt_to`, which every recipient can read.
    pub bcc: Vec<(String, Vec<&'a sequoia_openpgp::Cert>)>,
    /// With certificates instead: the rest is then empty.
    pub smime: Option<crate::smime::own::Sealing<'a>>,
}

/// The bodies of a message protected with S/MIME (RFC 8551), `entity` its content: one for To
/// and Cc, when any certificate is theirs or yours, then one for each Bcc recipient; or one, signed.
fn smime_bodies(entity: Vec<u8>, sealing: &crate::smime::own::Sealing, date: i64) -> Result<Vec<mail_builder::mime::MimePart<'static>>, String> {
    use crate::smime::own;
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::mime::MimePart;
    // What the CMS holds, as the header names it (RFC 8551 §3.2.2).
    const KIND: &str = "smime-type";
    let encrypted = !sealing.encrypt_to.is_empty() || !sealing.bcc.is_empty();
    let signed = match &sealing.sign {
        None => None,
        Some((yours, key)) => {
            let signature = own::sign(&entity, yours, key, date).ok_or("the certificate did not sign")?;
            Some(MimePart::new(
                ContentType::new("multipart/signed").attribute("protocol", "application/pkcs7-signature").attribute("micalg", "sha-256"),
                vec![MimePart::raw(entity.clone()), MimePart::new(ContentType::new("application/pkcs7-signature").attribute("name", "smime.p7s"), signature).attachment("smime.p7s")],
            ))
        }
    };
    if !encrypted {
        return Ok(vec![signed.ok_or("no certificate to sign with")?]);
    }
    let content = match signed {
        None => entity,
        Some(part) => {
            let mut written = Vec::new();
            part.write_part(&mut written);
            written
        }
    };
    let to_and_cc = (!sealing.encrypt_to.is_empty()).then_some(&sealing.encrypt_to);
    to_and_cc
        .into_iter()
        .chain(sealing.bcc.iter().map(|(_, certificates)| certificates))
        .map(|certificates| {
            let (sealed, kind) = own::encrypt(&content, certificates, sealing.gcm).ok_or("a certificate did not take the message")?;
            Ok(MimePart::new(ContentType::new("application/pkcs7-mime").attribute(KIND, kind).attribute("name", "smime.p7m"), sealed).attachment("smime.p7m"))
        })
        .collect()
}

/// The message as it goes out, protected when asked: PGP/MIME (RFC 3156),
/// multipart/signed for a signature alone, multipart/encrypted otherwise,
/// the signature then inside. `autocrypt` is your Autocrypt header's value.
/// `original`: the message answered or forwarded as it reads (opened in
/// memory when it came encrypted), quoted below the text, a forward's
/// attachments taken from it; none, nothing of it goes. `signature`: the
/// signature of the account it leaves from, drawn between your text and the
/// message quoted when the draft says so (`Draft::signature_below`).
#[allow(clippy::too_many_arguments)]
pub fn build_with(draft: &Draft, from: (&str, &str), tr: &Translator, date: i64, protection: Option<&mut Protection>, autocrypt: Option<&str>, original: Option<&[u8]>, signature: Option<&Signature>) -> Result<Outgoing, String> {
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::mime::MimePart;
    let recipients = draft.recipients();
    if recipients.is_empty() {
        return Err(tr.text("compose-no-recipient", None));
    }
    let quote = original.and_then(|raw| quote(raw, draft, tr));
    // Your text as it leaves, in both versions: no path of this computer (`mail_html`, `mail_text`).
    let domain = from.1.rsplit_once('@').map_or("localhost", |(_, d)| d);
    // The signature between your text and what is quoted; its pictures' Content-IDs are this message's own.
    let signed = signature.and_then(|block| block.leaving(draft, &format!("{}@{domain}", new_id()))).unwrap_or_default();
    // The pictures of your text, as parts too.
    let (own_html, mut own) = crate::textpictures::carried(&draft.id, &draft.body, &format!("{}@{domain}", new_id()));
    own.extend(signed.pictures);
    let (body_text, html_text) = (above_signature(mail_text(&draft.body), &signed.text), format!("{own_html}{}", signed.html));
    let (text, html) = match &quote {
        Some(q) => (format!("{}\n\n{}", body_text.trim_end(), q.text), format!("{html_text}\n{}", q.html)),
        None => (body_text, html_text),
    };
    let html = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body>{html}</body></html>");
    // Signed text must come out exactly as it went in: quoted-printable keeps
    // trailing spaces (the "-- " line) and long lines from being changed on the way.
    let protected = protection.is_some();
    let text_part = |kind: &'static str, body: String| match protected {
        true => MimePart::new(ContentType::new(kind).attribute("charset", "utf-8"), quoted_printable(&body)).transfer_encoding("quoted-printable"),
        false => MimePart::new(kind, body),
    };
    // The text's pictures, the signature's and a forward's beside its HTML, which names them.
    let quoted = quote.map(|q| q.pictures).unwrap_or_default();
    checked(&html, &own.iter().map(|(id, _)| id.as_str()).chain(quoted.iter().map(|p| p.id.as_str())).collect::<Vec<_>>()).map_err(|what| {
        let mut args = i18n::args();
        args.set("what", what);
        tr.text("compose-must-not-leave", Some(&args))
    })?;
    let mut pictures = own_parts(own);
    pictures.extend(quoted.into_iter().map(|picture| MimePart::new(picture.kind, picture.bytes).inline().cid(picture.id)));
    let html_part = with_pictures(text_part("text/html", html), pictures);
    let mut parts = vec![text_part("text/plain", text), html_part];
    // An invitation, as calendars read it (RFC 6047 §2.4): its part beside the text, its
    // method said, the same as the METHOD it holds; and a copy of it attached as invite.ics,
    // as the large calendars send theirs (`invitation_parts`).
    let invitation = draft.calendar.as_deref().filter(|c| !c.trim().is_empty()).map(invitation_parts);
    if let Some((part, _)) = &invitation {
        parts.push(part.clone());
    }
    let alternative = MimePart::new("multipart/alternative", parts);
    let mut files = attachments(draft, original)?;
    let whole = original.filter(|raw| goes_whole(draft, raw)).map(whole_message);
    let attached_ics = invitation.map(|(_, copy)| copy);
    let inner = if files.is_empty() && attached_ics.is_none() && whole.is_none() {
        alternative
    } else {
        let mut parts = vec![alternative];
        parts.extend(attached_ics);
        parts.extend(whole);
        parts.extend(std::mem::take(&mut files).into_iter().map(|(name, mime, bytes)| MimePart::new(mime, bytes).attachment(name)));
        MimePart::new("multipart/mixed", parts)
    };
    // The bodies: one; or, encrypted with recipients in Bcc, one for To and
    // Cc (and Sent), then one for each Bcc recipient, signed once.
    let mut bcc_to: Vec<String> = Vec::new();
    let mut to_and_cc_go = true;
    let bodies: Vec<MimePart> = match protection {
        Some(protection) if !protection.encrypt_to.is_empty() || !protection.bcc.is_empty() || protection.sign.is_some() || protection.smime.is_some() => {
            let mut entity = Vec::new();
            inner.write_part(&mut entity);
            // The line break before the next boundary belongs to the boundary (RFC 2046 §5.1.1):
            // what is signed ends without it, as receivers cut it.
            if entity.ends_with(b"\r\n") {
                entity.truncate(entity.len() - 2);
            }
            if let Some(sealing) = &protection.smime {
                if !sealing.encrypt_to.is_empty() || !sealing.bcc.is_empty() {
                    to_and_cc_go = !sealing.encrypt_to.is_empty();
                    bcc_to.extend(sealing.bcc.iter().map(|(address, _)| address.clone()));
                }
                smime_bodies(entity, sealing, date)?
            } else if !protection.encrypt_to.is_empty() || !protection.bcc.is_empty() {
                let mut groups = Vec::new();
                // No key for To, Cc and you (none of them, no key of yours): the Bcc copies alone.
                to_and_cc_go = !protection.encrypt_to.is_empty();
                if to_and_cc_go {
                    groups.push(protection.encrypt_to.clone());
                }
                for (address, keys) in &protection.bcc {
                    groups.push(keys.clone());
                    bcc_to.push(address.clone());
                }
                let sealed = crate::pgp::encrypt_each(&entity, &groups, protection.sign.as_deref_mut())?;
                sealed
                    .into_iter()
                    .map(|sealed| {
                        MimePart::new(
                            ContentType::new("multipart/encrypted").attribute("protocol", "application/pgp-encrypted"),
                            vec![
                                MimePart::new("application/pgp-encrypted", "Version: 1\r\n".as_bytes()).transfer_encoding("7bit"),
                                MimePart::new(ContentType::new("application/octet-stream").attribute("name", "encrypted.asc"), sealed.into_bytes()).inline().transfer_encoding("7bit"),
                            ],
                        )
                    })
                    .collect()
            } else {
                let signer = protection.sign.as_deref_mut().ok_or("no key to sign with")?;
                let (signature, micalg) = crate::pgp::sign_detached(&entity, signer)?;
                vec![MimePart::new(
                    ContentType::new("multipart/signed").attribute("micalg", micalg).attribute("protocol", "application/pgp-signature"),
                    vec![
                        MimePart::raw(entity),
                        MimePart::new(ContentType::new("application/pgp-signature").attribute("name", "signature.asc"), signature.into_bytes()).transfer_encoding("7bit"),
                    ],
                )]
            }
        }
        _ => vec![inner],
    };
    // One Message-ID for every copy: it is one message, which threads as one.
    let message_id = format!("{}@{domain}", new_id());
    let to: Vec<(String, String)> = draft.to.iter().filter_map(|e| Some((name_of(e), address_of(e)?))).collect();
    let cc: Vec<(String, String)> = draft.cc.iter().filter_map(|e| Some((name_of(e), address_of(e)?))).collect();
    fn as_pairs(list: &[(String, String)]) -> Vec<(&str, &str)> {
        list.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect()
    }
    // The same headers on each copy; Bcc on none.
    let write = |body: MimePart<'_>| -> Result<Vec<u8>, String> {
        let mut message = MessageBuilder::new().from(sender(from)).subject(draft.subject.as_str()).message_id(message_id.as_str()).date(date).body(body);
        if !to.is_empty() {
            message = message.to(as_pairs(&to));
        }
        if !cc.is_empty() {
            message = message.cc(as_pairs(&cc));
        }
        if let Some(reply_to) = &draft.in_reply_to {
            message = message.in_reply_to(reply_to.as_str());
        }
        if !draft.references.is_empty() {
            message = message.references(draft.references.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(autocrypt) = autocrypt {
            message = message.header("Autocrypt", mail_builder::headers::raw::Raw::new(autocrypt));
        }
        message.write_to_vec().map_err(|e| e.to_string())
    };
    let mut written = bodies.into_iter().map(write).collect::<Result<Vec<_>, _>>()?;
    if bcc_to.is_empty() {
        let raw = written.pop().ok_or("nothing written")?;
        return Ok(Outgoing { raw, from: from.1.to_string(), recipients, apart: Vec::new() });
    }
    // No message for To and Cc (only Bcc, and no key of yours): Sent keeps the first Bcc copy.
    let raw = if to_and_cc_go { written.remove(0) } else { written.first().cloned().ok_or("nothing written")? };
    let apart = bcc_to.into_iter().zip(written).map(|(recipient, raw)| Apart { recipient, raw }).collect();
    // To and Cc alone get the message; each Bcc recipient, their own copy.
    let to_and_cc = to.iter().chain(&cc).map(|(_, address)| address.clone()).collect();
    Ok(Outgoing { raw, from: from.1.to_string(), recipients: if to_and_cc_go { to_and_cc } else { Vec::new() }, apart })
}

/// Your text above the signature's own lines (`signed`, "" for none).
fn above_signature(text: String, signed: &str) -> String {
    match (signed.is_empty(), text.trim().is_empty()) {
        (true, _) => text,
        (false, true) => format!("\n{signed}"),
        (false, false) => format!("{}\n\n{signed}", text.trim_end()),
    }
}

/// The text's and the signature's pictures as parts, each under a name that says nothing:
/// never the one its file had on your computer.
fn own_parts(pictures: Vec<(String, crate::mailsign::Picture)>) -> Vec<mail_builder::mime::MimePart<'static>> {
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::mime::MimePart;
    pictures
        .into_iter()
        .enumerate()
        .map(|(i, (id, picture))| MimePart::new(picture.kind(), picture.bytes.clone()).header("Content-Disposition", ContentType::new("inline").attribute("filename", format!("image-{}.{}", i + 1, picture.extension))).cid(id))
        .collect()
}

/// A message's HTML with the pictures it names beside it (RFC 2387: the
/// HTML first, the root); without any, the HTML alone.
fn with_pictures<'x>(html: mail_builder::mime::MimePart<'x>, pictures: Vec<mail_builder::mime::MimePart<'x>>) -> mail_builder::mime::MimePart<'x> {
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::mime::MimePart;
    if pictures.is_empty() {
        return html;
    }
    let related = std::iter::once(html).chain(pictures).collect::<Vec<_>>();
    MimePart::new(ContentType::new("multipart/related").attribute("type", "text/html"), related)
}

/// The last look at a message's HTML before it leaves: it fetches nothing
/// and names nothing of this computer. Every picture is a part of this very
/// message (`parts`, their Content-IDs) or written in it, no style nor
/// attribute names an address to fetch, no element brings another document,
/// and no link leads to a file. What `mail_html`, `reading` and `mailsign`
/// write never fails it: it stands for a mistake of a later change, and the
/// message then stays here. The error names what was found.
fn checked(html: &str, parts: &[&str]) -> Result<(), String> {
    const NEVER: &[&str] = &["script", "style", "link", "iframe", "frame", "object", "embed", "form", "base", "svg", "video", "audio", "source"];
    let refused = |what: &str| Err(what.to_string());
    for (at, _) in html.match_indices('<') {
        let rest = &html[at + 1..];
        let length = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let name = rest[..length].to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if NEVER.contains(&name.as_str()) {
            return refused(&name);
        }
        let Some(attributes) = tag_end(&rest[length..]).and_then(|end| tag_attributes(rest[length..length + end].trim_end_matches('/'))) else {
            if name == "img" {
                return refused("a picture that does not read");
            }
            continue;
        };
        for (attribute, value) in &attributes {
            let value = value.trim();
            let lower = value.to_ascii_lowercase();
            match attribute.as_str() {
                "src" if name == "img" => {
                    let own = lower.starts_with("data:image/") || value.strip_prefix("cid:").is_some_and(|id| parts.iter().filter(|part| **part == id).count() == 1);
                    if !own {
                        return refused("a picture to fetch");
                    }
                }
                "src" | "srcset" | "background" | "poster" => return refused(attribute),
                "style" if lower.contains("url(") || lower.contains("@import") => return refused("a style that fetches"),
                "href" => {
                    let drive = lower.as_bytes().get(1) == Some(&b':') && lower.as_bytes()[0].is_ascii_alphabetic();
                    if drive || lower.starts_with("file:") || lower.starts_with(['/', '\\']) {
                        return refused("a path of this computer");
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Where a tag ends, from after its name: its ">", none inside a quoted value.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    text.char_indices().find_map(|(at, c)| {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(at),
            _ => {}
        }
        None
    })
}

/// An invitation's two parts (iMIP, RFC 6047 §2.4; docs/research.md, "An
/// invitation's shape"): `text/calendar` with its `method` parameter the
/// METHOD it holds (REQUEST when it says none), inside the
/// multipart/alternative beside the text, which calendars read; and the same
/// object attached as `invite.ics` (`application/ics`), as Google Calendar
/// and Outlook send theirs, which a mail program without a calendar still
/// offers to open. Its lines with CRLF, as iCalendar says (RFC 5545 §3.1).
fn invitation_parts(ics: &str) -> (mail_builder::mime::MimePart<'static>, mail_builder::mime::MimePart<'static>) {
    use mail_builder::headers::content_type::ContentType;
    use mail_builder::mime::MimePart;
    let method = crate::lines::unfold(ics).iter().find(|l| crate::lines::name(l) == "METHOD").map(|l| crate::lines::value(l).trim().to_ascii_uppercase()).unwrap_or_else(|| "REQUEST".into());
    let crlf = ics.replace("\r\n", "\n").replace('\n', "\r\n");
    let part = MimePart::new(ContentType::new("text/calendar").attribute("method", method.clone()).attribute("charset", "utf-8"), crlf.clone());
    let copy = MimePart::new(ContentType::new("application/ics").attribute("name", "invite.ics"), crlf.into_bytes()).attachment("invite.ics");
    (part, copy)
}

/// Quoted-printable (RFC 2045 §6.7), lines kept, CRLF, soft breaks before 76 characters.
fn quoted_printable(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + text.len() / 8);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.extend_from_slice(b"\r\n");
        }
        let line = line.strip_suffix('\r').unwrap_or(line).as_bytes();
        let mut width = 0;
        for (j, &byte) in line.iter().enumerate() {
            let last = j + 1 == line.len();
            let plain = (byte == b' ' || byte == b'\t') && !last || (33..=126).contains(&byte) && byte != b'=';
            let piece: Vec<u8> = if plain { vec![byte] } else { format!("={byte:02X}").into_bytes() };
            if width + piece.len() > 75 {
                out.extend_from_slice(b"=\r\n");
                width = 0;
            }
            width += piece.len();
            out.extend_from_slice(&piece);
        }
    }
    out
}

/// The From line's mailbox: your name and address, or the address alone when
/// no name is set, never an empty name (`From: "" <me@example.org>`, which
/// the invitations run of 10 December 2026 saw on an answer: some readers
/// show it as a sender with no name at all).
pub fn sender<'x>(from: (&'x str, &'x str)) -> mail_builder::headers::address::Address<'x> {
    use mail_builder::headers::address::{Address, EmailAddress};
    let name = from.0.trim();
    Address::Address(EmailAddress { name: (!name.is_empty()).then(|| name.into()), email: from.1.trim().into() })
}

/// An answer to an invitation (iMIP, RFC 6047 §2.4): a sentence for people
/// and the iTIP REPLY for their calendar, as two versions of one message
/// (`text/calendar; method=REPLY`), and the same REPLY attached as
/// `invite.ics`, the shape of Sioul's invitations (`invitation_parts`) and
/// of Thunderbird's and Google Calendar's answers: a mail program without a
/// calendar lists it by that name, never as a nameless "attachment-1" (the
/// invitations run of 10 December 2026).
pub fn invitation_answer(from: (&str, &str), to: &str, subject: &str, text: &str, ics: &str, date: i64) -> Result<Outgoing, String> {
    use mail_builder::mime::MimePart;
    let domain = from.1.rsplit_once('@').map_or("localhost", |(_, d)| d);
    let message_id = format!("{}@{domain}", new_id());
    let (calendar, copy) = invitation_parts(ics);
    let body = MimePart::new("multipart/mixed", vec![MimePart::new("multipart/alternative", vec![MimePart::new("text/plain", text), calendar]), copy]);
    let raw = MessageBuilder::new()
        .from(sender(from))
        .to(to)
        .subject(subject)
        .message_id(message_id.as_str())
        .date(date)
        .body(body)
        .write_to_vec()
        .map_err(|e| e.to_string())?;
    Ok(Outgoing { raw, from: from.1.to_string(), recipients: vec![to.to_string()], apart: Vec::new() })
}

/// An automatic reply (RFC 3834), from `from` (your name on the account,
/// the address the message came to) to `to` (its Return-Path): marked
/// `Auto-Submitted: auto-replied` (§5.2) so that no other robot answers it,
/// threaded to the message by `In-Reply-To` and `References` (§3.1.6), its
/// text plain. Sent with no Reply-To and nothing attached.
pub fn automatic_reply(from: (&str, &str), to: &str, subject: &str, text: &str, in_reply_to: Option<&str>, references: &[String], date: i64) -> Result<Outgoing, String> {
    use mail_builder::headers::raw::Raw;
    let bare = |id: &str| id.trim().trim_start_matches('<').trim_end_matches('>').to_string();
    let domain = from.1.rsplit_once('@').map_or("localhost", |(_, d)| d);
    let message_id = format!("{}@{domain}", new_id());
    let mut message = MessageBuilder::new()
        .from(sender(from))
        .to(to)
        .subject(subject)
        .message_id(message_id.as_str())
        .date(date)
        .header("Auto-Submitted", Raw::new("auto-replied"))
        .text_body(text);
    if let Some(id) = in_reply_to.map(bare).filter(|id| !id.is_empty()) {
        message = message.in_reply_to(id);
    }
    let references: Vec<String> = references.iter().map(|r| bare(r)).filter(|r| !r.is_empty()).collect();
    if !references.is_empty() {
        message = message.references(references);
    }
    let raw = message.write_to_vec().map_err(|e| e.to_string())?;
    Ok(Outgoing { raw, from: from.1.to_string(), recipients: vec![to.to_string()], apart: Vec::new() })
}

/// The name part of "Jane <jane@example.org>", else empty; a quoted name
/// ("\"Doe, Jane\" <…>") as it reads, without its quotes and escapes.
fn name_of(entry: &str) -> String {
    let Some(open) = entry.rfind('<') else { return String::new() };
    let name = entry[..open].trim();
    let Some(inner) = name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) else { return name.to_string() };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next() } else { Some(c) });
    }
    out
}

/// The files attached by hand, then, for a forward, the original's attachments.
fn attachments(draft: &Draft, original: Option<&[u8]>) -> Result<Vec<(String, &'static str, Vec<u8>)>, String> {
    let mut out = Vec::new();
    for path in &draft.attachments {
        let bytes = crate::files::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_name().map_or_else(|| "attachment".to_string(), |n| n.to_string_lossy().to_string());
        out.push((name.clone(), mime_of(&name), bytes));
    }
    if let Some(raw) = original {
        for (index, _) in draft.forwarded_from(Some(raw)) {
            if let Some((name, bytes)) = reading::attachment_from(raw, index) {
                out.push((name.clone(), mime_of(&name), bytes));
            }
        }
    }
    Ok(out)
}

/// The media type from a file's extension; unknown ones go as plain bytes.
pub fn mime_of(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
    match extension.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "md" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "ics" => "text/calendar",
        "vcf" => "text/vcard",
        "zip" => "application/zip",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "eml" => "message/rfc822",
        _ => "application/octet-stream",
    }
}

/// The original as Markdown, to be typed in the text (`OriginalGoes::InText`):
/// who wrote it and when, then its words, each line behind "> ". None when it
/// cannot be read, or is too long to be worked on in a text.
pub fn quoted_in_text(draft: &Draft, original: &[u8], tr: &Translator) -> Option<String> {
    let below = Draft { original_goes: OriginalGoes::Below, ..draft.clone() };
    let quote = quote(original, &below, tr)?;
    let said = match &quote.markup {
        Some(html) => crate::frommarkup::of_message(html),
        // Plain text reads as Markdown does: its lines as they are.
        None => quote.said.trim_end().to_string(),
    };
    let text = format!("{}\n\n{}\n", quote.head, crate::frommarkup::quoted(said.trim_matches('\n')));
    (text.len() <= LONGEST_TYPED).then_some(text)
}

/// The longest original typed in a text, beyond which it stays below it.
const LONGEST_TYPED: usize = 200 * 1024;

/// The message answered or forwarded, below your text.
struct Quote {
    /// The line that says whose it is, or a forward's fields, in Markdown.
    head: String,
    /// The original's words, and its HTML when it has some, without the head.
    said: String,
    markup: Option<String>,
    text: String,
    html: String,
    /// A forward's: the original's own pictures, parts of the new message that its HTML names (`cid:`).
    pictures: Vec<reading::Embedded>,
}

/// The HTML a message aims at staying under: past some 100 KB, Gmail cuts a
/// message and offers the rest on another page.
const HTML_AIMED: usize = 100 * 1024;

/// The longest original quoted as HTML. Past it, a forward carries the whole
/// message attached, and a reply quotes its plain text.
const LONGEST_QUOTE: usize = 1024 * 1024;

/// Whether a forward's original is too long to be written in its text.
fn past_a_quote(reading: &reading::Reading) -> bool {
    reading.html.as_ref().is_some_and(|html| html.main.len() + html.quoted.as_ref().map_or(0, String::len) > LONGEST_QUOTE)
}

/// Whether a forward carries its original as one attached file
/// (`OriginalGoes::Attached`): asked, or past what a text holds.
pub fn goes_whole(draft: &Draft, original: &[u8]) -> bool {
    if draft.kind != DraftKind::Forward || draft.original_goes != OriginalGoes::Below {
        return draft.kind == DraftKind::Forward && draft.original_goes == OriginalGoes::Attached;
    }
    // Its HTML as it came is nearly always the longer of the two: read again only when that is long.
    let long = MessageParser::default().parse(original).is_some_and(|m| reading::html_of(&m).is_some_and(|html| html.len() > LONGEST_QUOTE / 2));
    long && reading::read_to_forward(original, draft.quote_plain).is_some_and(|(reading, _)| past_a_quote(&reading))
}

/// The original as an attached file (`message/rfc822`), named after its
/// subject: its bytes as they came, their line ends those of mail. In 7 bits
/// when they are (RFC 2046 §5.2.1 allows no other coding of a message);
/// else in base64, which every large mail program reads, since a relay may
/// refuse 8 bits.
fn whole_message(raw: &[u8]) -> mail_builder::mime::MimePart<'static> {
    let subject = MessageParser::default().parse(raw).and_then(|m| m.subject().map(str::to_string)).unwrap_or_default();
    let name: String = subject.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { ' ' } else { c }).collect();
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let name = name.trim_matches(['.', ' ']);
    let mut bytes = Vec::with_capacity(raw.len() + raw.len() / 32);
    for (i, line) in raw.split(|&b| b == b'\n').enumerate() {
        if i > 0 {
            bytes.extend_from_slice(b"\r\n");
        }
        bytes.extend_from_slice(line.strip_suffix(b"\r").unwrap_or(line));
    }
    let plain = bytes.is_ascii() && !bytes.contains(&0) && bytes.split(|&b| b == b'\n').all(|line| line.len() <= 998);
    let part = mail_builder::mime::MimePart::new("message/rfc822", bytes).attachment(format!("{}.eml", if name.is_empty() { "message" } else { name }));
    if plain { part.transfer_encoding("7bit") } else { part }
}

/// The original below your text as the writing window's Preview shows it: as
/// it leaves (`quote`), read as Sioul's reader would; "" when nothing goes there.
pub fn quote_preview(draft: &Draft, original: &[u8], tr: &Translator) -> String {
    quote(original, draft, tr).map(|q| reading::quote_shown(&q.html, q.pictures)).unwrap_or_default()
}

fn quote(raw: &[u8], draft: &Draft, tr: &Translator) -> Option<Quote> {
    if draft.original_goes != OriginalGoes::Below || goes_whole(draft, raw) {
        return None;
    }
    let kind = draft.kind;
    let message = MessageParser::default().parse(raw)?;
    let mut body_text = reading::text_of(&message).unwrap_or_default();
    // Its HTML as it was (`reading::answered_html`, `read_to_forward`), or in the reader's plain form without
    // the marks only Qt's view reads. A forward writes the original's own pictures again in its text, as parts
    // of the new message (never sent loose beside it); a reply leaves them out, its correspondent has them.
    let mut pictures = Vec::new();
    let mut html = match kind {
        DraftKind::Forward => {
            let (reading, embedded) = reading::read_to_forward(raw, draft.quote_plain)?;
            pictures = embedded;
            reading.html.map(|h| format!("{}{}", h.main, h.quoted.unwrap_or_default()))
        }
        _ if draft.quote_plain => reading::read_bytes(raw)?.html.map(|h| format!("{}{}", h.main, h.quoted.unwrap_or_default())),
        _ => reading::html_of(&message).map(|html| reading::answered_html(html, true)),
    };
    if draft.quote_plain {
        html = html.map(|h| reading::sent_html(&h));
    }
    // Too long for a reply: the older messages it quotes go first, which its readers have.
    if kind != DraftKind::Forward
        && !draft.quote_plain
        && html.as_ref().is_some_and(|h| h.len() > HTML_AIMED)
        && let Some(latest) = reading::html_of(&message).map(|html| reading::answered_html(html, false)).filter(|h| !reading::words_of(h).trim().is_empty())
    {
        html = Some(latest);
    }
    html = html.filter(|h| kind == DraftKind::Forward || h.len() <= LONGEST_QUOTE);
    // Both versions say the same words, those the reader and the Preview show: the original's own
    // plain part may say others, never seen, which nobody passes on under their name.
    if let Some(h) = html.as_ref() {
        body_text = reading::words_of(h);
    }
    let sender = message.from().and_then(|a| a.first()).map_or_else(String::new, |p| entry(p.name(), p.address().unwrap_or("")));
    let date = message.date().map_or_else(String::new, |d| d.to_rfc822());
    // A plain original's links whole.
    let body_html = html.clone().unwrap_or_else(|| reading::linkify_whole(&body_text));
    let mut args = i18n::args();
    args.set("name", sender.clone());
    args.set("date", date.clone());
    if kind == DraftKind::Forward {
        let people = |list: Option<&Address>| list.map(|a| a.iter().map(|p| entry(p.name(), p.address().unwrap_or(""))).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let mut fields = vec![
            (tr.text("compose-from", None), sender),
            (tr.text("compose-date", None), date),
            (tr.text("compose-subject", None), message.subject().unwrap_or("").to_string()),
            (tr.text("compose-to", None), people(message.to())),
        ];
        let cc = people(message.cc());
        if !cc.is_empty() {
            fields.push((tr.text("compose-cc", None), cc));
        }
        let title = tr.text("compose-forwarded", None);
        let text_fields: String = fields.iter().map(|(n, v)| format!("{n}: {v}\n")).collect();
        let html_fields: String = fields.iter().map(|(n, v)| format!("<b>{}</b>: {}<br>", escape(n), escape(v))).collect();
        let head: String = std::iter::once(format!("{title}  ")).chain(fields.iter().map(|(n, v)| format!("**{n}**: {}", crate::frommarkup::typed(v)))).collect::<Vec<_>>().join("\n");
        return Some(Quote {
            head,
            said: body_text.clone(),
            markup: html,
            text: format!("{title}\n{text_fields}\n{body_text}"),
            html: format!("<p>{}<br>{html_fields}</p>\n{body_html}", escape(&title)),
            pictures,
        });
    }
    let attribution = tr.text("compose-attribution", Some(&args));
    let quoted: String = body_text.lines().map(|l| if l.is_empty() { ">\n".to_string() } else { format!("> {l}\n") }).collect();
    Some(Quote {
        head: crate::frommarkup::typed(&attribution),
        said: body_text.clone(),
        markup: html,
        text: format!("{attribution}\n{quoted}"),
        html: format!(
            "<p>{}</p>\n<blockquote type=\"cite\" style=\"{QUOTE_LOOK}\">{body_html}</blockquote>",
            escape(&attribution)
        ),
        pictures,
    })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original(dir: &Path) -> PathBuf {
        let path = dir.join("original.eml");
        let raw = "From: Jane Exemple <jane@example.org>\r\nTo: Me <me@example.net>, Other <other@example.com>\r\n\
                   Cc: me2@example.net\r\nSubject: The lease\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\
                   Message-ID: <lease1@example.org>\r\nReferences: <start@example.org>\r\n\
                   Content-Type: text/plain; charset=utf-8\r\n\r\nHere is the lease.\r\nSee https://example.org/lease\r\n";
        std::fs::write(&path, raw).unwrap();
        path
    }

    /// An answer's From carries the account's name, or the address alone,
    /// never an empty name (the invitations run of 10 December 2026 saw
    /// `From: ""` on each answer sent from an account with no name).
    #[test]
    fn an_answer_s_from_has_a_real_name_or_none() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REPLY\r\nEND:VCALENDAR\r\n";
        let from = |name: &str| {
            let sent = invitation_answer((name, "me@example.org"), "boss@example.org", "Accepted: Review", "Accepted.", ics, 1_790_000_000).unwrap();
            let raw = String::from_utf8(sent.raw).unwrap();
            raw.lines().find(|l| l.starts_with("From:")).unwrap_or_default().to_string()
        };
        assert_eq!(from(""), "From: <me@example.org>");
        assert_eq!(from("  "), "From: <me@example.org>", "a name of spaces is none");
        assert_eq!(from("Ana Example"), "From: \"Ana Example\" <me@example.org>");
        // Its shape: the sentence and the REPLY as two versions, the REPLY attached as invite.ics.
        use mail_parser::MimeHeaders;
        let sent = invitation_answer(("", "me@example.org"), "boss@example.org", "Accepted: Review", "Accepted.", "BEGIN:VCALENDAR\nVERSION:2.0\nMETHOD:REPLY\nBEGIN:VEVENT\nUID:answer-1\nEND:VEVENT\nEND:VCALENDAR\n", 1_790_000_000).unwrap();
        let parsed = MessageParser::default().parse(&sent.raw).unwrap();
        let types: Vec<String> = parsed.parts.iter().filter_map(|p| p.content_type()).map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or_default()).to_ascii_lowercase()).collect();
        assert_eq!(types, ["multipart/mixed", "multipart/alternative", "text/plain", "text/calendar", "application/ics"], "{types:?}");
        let calendar = parsed.parts.iter().find(|p| p.content_type().is_some_and(|c| c.subtype().is_some_and(|s| s.eq_ignore_ascii_case("calendar")))).unwrap();
        assert_eq!(calendar.content_type().and_then(|c| c.attribute("method")), Some("REPLY"));
        assert!(calendar.text_contents().unwrap().contains("UID:answer-1\r\n"), "its lines end in CRLF");
        assert_eq!(parsed.parts.last().unwrap().attachment_name(), Some("invite.ics"));
        assert!(parsed.body_text(0).is_some_and(|t| t.contains("Accepted.")));
        let names: Vec<String> = crate::reading::read_bytes(&sent.raw).unwrap().attachments.into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["invite.ics"], "the reader lists the REPLY once, by its name");
        let auto = automatic_reply(("", "me@example.org"), "them@example.net", "Away", "Back on Monday.", None, &[], 1_790_000_000).unwrap();
        assert!(String::from_utf8(auto.raw).unwrap().contains("From: <me@example.org>"), "an automatic reply too");
    }

    #[test]
    fn answers_are_prefilled() {
        let dir = std::env::temp_dir().join(format!("sioul-compose-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = original(&dir);
        let own = vec!["me@example.net".to_string(), "me2@example.net".to_string()];
        let reply = answer(&path, DraftKind::Reply, "me", &own).unwrap();
        assert_eq!((reply.to.clone(), reply.subject.as_str()), (vec!["Jane Exemple <jane@example.org>".to_string()], "Re: The lease"));
        assert_eq!(reply.in_reply_to.as_deref(), Some("lease1@example.org"));
        assert_eq!(reply.references, vec!["start@example.org".to_string(), "lease1@example.org".to_string()]);
        let all = answer(&path, DraftKind::ReplyAll, "me", &own).unwrap();
        assert_eq!(all.cc, vec!["Other <other@example.com>".to_string()]);
        let forward = answer(&path, DraftKind::Forward, "me", &own).unwrap();
        assert!(forward.to.is_empty() && forward.subject == "Fwd: The lease");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An answer's "Re:" and a forward's "Fwd:" go on the subject shown: a
    /// filter's tags before it never travel back to its sender.
    #[test]
    fn an_answer_never_carries_a_filter_s_tag() {
        let dir = std::env::temp_dir().join(format!("sioul-compose-tagged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = original(&dir);
        let raw = std::fs::read_to_string(&path).unwrap();
        for (subject, reply, forward) in [
            ("***SPAM*** The lease", "Re: The lease", "Fwd: The lease"),
            ("***Potentiel-SPAM*** [SPAM] The lease", "Re: The lease", "Fwd: The lease"),
            ("{Spam?} Re: The lease", "Re: The lease", "Fwd: Re: The lease"),
            ("[EXTERNAL] The lease", "Re: The lease", "Fwd: The lease"),
            ("[choir-list] The lease", "Re: [choir-list] The lease", "Fwd: [choir-list] The lease"),
            ("The lease [SPAM]", "Re: The lease [SPAM]", "Fwd: The lease [SPAM]"),
        ] {
            std::fs::write(&path, raw.replace("Subject: The lease", &format!("Subject: {subject}"))).unwrap();
            assert_eq!(answer(&path, DraftKind::Reply, "me", &[]).unwrap().subject, reply, "{subject}");
            assert_eq!(answer(&path, DraftKind::Forward, "me", &[]).unwrap().subject, forward, "{subject}");
            // The message itself keeps its subject as it came.
            assert!(std::fs::read_to_string(&path).unwrap().contains(&format!("Subject: {subject}\r\n")));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn markdown_goes_out_as_html_with_the_quote_below() {
        let dir = std::env::temp_dir().join(format!("sioul-build-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = original(&dir);
        let mut draft = answer(&path, DraftKind::Reply, "me", &["me@example.net".to_string()]).unwrap();
        draft.body = "Thanks, **received**.\n\n- signed\n- dated".into();
        let tr = Translator::new("en");
        let out = build(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap();
        let text = String::from_utf8_lossy(&out.raw).to_string();
        let parsed = MessageParser::default().parse(&out.raw).unwrap();
        let html = parsed.body_html(0).unwrap().to_string();
        let plain = parsed.body_text(0).unwrap().to_string();
        assert!(html.find("<strong>received</strong>").unwrap() < html.find("<blockquote").unwrap(), "{html}");
        assert!(html.contains("<li>signed</li>") && html.contains("Here is the lease."), "{html}");
        assert!(plain.starts_with("Thanks, **received**.") && plain.contains("> Here is the lease."), "{plain}");
        assert!(text.contains("In-Reply-To: <lease1@example.org>"), "{text}");
        assert_eq!(out.recipients, vec!["jane@example.org".to_string()]);
        assert!(parsed.message_id().unwrap().ends_with("@example.net"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A message whose plain part says other words than the HTML the person read: none of them goes
    /// out under their name, in an answer or in a forward.
    #[test]
    fn a_quote_never_says_words_that_were_not_seen() {
        let dir = std::env::temp_dir().join(format!("sioul-unseen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("original.eml");
        let raw = "From: Jane <jane@example.org>\r\nTo: me@example.net\r\nSubject: Lunch\r\nMessage-ID: <lunch@example.org>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nHiddenwords here.\r\n--b\r\nContent-Type: text/html\r\n\r\n<p>Lunch at noon?</p>\r\n--b--\r\n";
        std::fs::write(&path, raw).unwrap();
        for kind in [DraftKind::Reply, DraftKind::Forward] {
            let mut draft = answer(&path, kind, "me", &["me@example.net".to_string()]).unwrap();
            draft.to = vec!["jane@example.org".into()];
            draft.body = "Yes.".into();
            let out = build(&draft, ("Me", "me@example.net"), &Translator::new("en"), 1_790_000_000, None).unwrap();
            let parsed = MessageParser::default().parse(&out.raw).unwrap();
            let (html, plain) = (parsed.body_html(0).unwrap(), parsed.body_text(0).unwrap());
            assert!(plain.contains("Lunch at noon?") && !plain.contains("Hiddenwords") && !html.contains("Hiddenwords"), "{plain}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A draft carrying an invitation (several agendas, part 3) goes out with
    /// it as a `text/calendar` part of its method beside the text (iMIP,
    /// RFC 6047 §2.4); one without carries none, as before.
    #[test]
    fn an_invitation_goes_out_as_its_calendar_part() {
        let tr = Translator::new("en");
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:dentist-1\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let draft = Draft { to: vec!["Sam <sam@example.org>".into()], subject: "Tom’s dentist".into(), body: "Could you take it?".into(), calendar: Some(ics.into()), ..Draft::new("me") };
        let out = build(&draft, ("Alex", "alex@example.org"), &tr, 1_790_000_000, None).unwrap();
        let text = String::from_utf8_lossy(&out.raw).to_string();
        assert!(text.contains("text/calendar; method=REQUEST") || text.contains("text/calendar; method=\"REQUEST\""), "{text}");
        let parsed = MessageParser::default().parse(&out.raw).unwrap();
        assert!(parsed.parts.iter().any(|p| p.text_contents().is_some_and(|t| t.contains("UID:dentist-1"))), "{text}");
        assert!(parsed.body_text(0).unwrap().contains("Could you take it?"));
        let plain = build(&Draft { calendar: None, ..draft }, ("Alex", "alex@example.org"), &tr, 1_790_000_000, None).unwrap();
        assert!(!String::from_utf8_lossy(&plain.raw).contains("text/calendar"));
    }

    /// An invitation's shape, as the large mail providers' calendars read it
    /// (docs/research.md, "An invitation's shape"): multipart/mixed holding
    /// the multipart/alternative of its text, its HTML and its
    /// `text/calendar` part, whose method is the METHOD it holds (a
    /// CANCEL's too), and the same object attached as `invite.ics`; its lines
    /// end in CRLF; the guest's address the same in To and in its ATTENDEE.
    #[test]
    fn an_invitation_has_the_shape_calendars_read() {
        use mail_parser::MimeHeaders;
        let tr = Translator::new("en");
        let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nMETHOD:CANCEL\nBEGIN:VEVENT\nUID:shape-1\nORGANIZER:mailto:alex@example.org\nATTENDEE:mailto:sam@example.org\nEND:VEVENT\nEND:VCALENDAR\n";
        let draft = Draft { to: vec!["Sam <sam@example.org>".into()], subject: "Cancelled".into(), body: "Hello".into(), calendar: Some(ics.into()), ..Draft::new("me") };
        let out = build(&draft, ("Alex", "alex@example.org"), &tr, 1_790_000_000, None).unwrap();
        let parsed = MessageParser::default().parse(&out.raw).unwrap();
        let types: Vec<String> = parsed.parts.iter().filter_map(|p| p.content_type()).map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or_default()).to_ascii_lowercase()).collect();
        assert_eq!(types, ["multipart/mixed", "multipart/alternative", "text/plain", "text/html", "text/calendar", "application/ics"], "{types:?}");
        let calendar = parsed.parts.iter().find(|p| p.content_type().is_some_and(|c| c.subtype().is_some_and(|s| s.eq_ignore_ascii_case("calendar")))).unwrap();
        assert_eq!(calendar.content_type().and_then(|c| c.attribute("method")), Some("CANCEL"), "its method is the METHOD it holds");
        let body = calendar.text_contents().unwrap();
        assert!(body.contains("METHOD:CANCEL\r\n") && body.contains("ATTENDEE:mailto:sam@example.org\r\n"), "{body:?}");
        let copy = parsed.parts.last().unwrap();
        assert_eq!(copy.attachment_name(), Some("invite.ics"));
        assert!(String::from_utf8_lossy(copy.contents()).contains("UID:shape-1\r\n"));
        assert_eq!(out.recipients, vec!["sam@example.org".to_string()]);
    }

    #[test]
    fn line_breaks_and_signature_go_out_as_written() {
        let html = markdown_html("Hello,\nsee you soon.");
        assert!(html.contains("Hello,<br />"), "{html}");
        // A signature typed in the text, as « Write it in the text » puts it.
        let mut draft = Draft::new("me");
        draft.body = Draft::signature_swapped("", None, Some("Me\nPhotographer"));
        assert!(draft.is_empty(Some("Me\nPhotographer")));
        draft.body = Draft::signature_swapped("Thanks.", None, Some("Me\nPhotographer"));
        assert_eq!(draft.body, "Thanks.\n\n-- \nMe\nPhotographer");
        assert!(!draft.is_empty(Some("Me\nPhotographer")));
        let html = markdown_html(&draft.body);
        assert!(html.contains("<p>--<br />\nMe<br />\nPhotographer</p>"), "{html}");
    }

    /// « From » changed in the writing window: a signature typed in the text
    /// follows the address the message now leaves from (mail-html design,
    /// part 0, found 3); one changed by hand stays as it is.
    #[test]
    fn the_signature_follows_the_address_it_leaves_from() {
        let mut draft = Draft::new("work");
        draft.body = Draft::signature_swapped("Hello.", None, Some("Jane\nArchitect"));
        let home = Draft::signature_swapped(&draft.body, Some("Jane\nArchitect"), Some("Jane"));
        assert_eq!(home, "Hello.\n\n-- \nJane");
        assert_eq!(Draft::signature_swapped(&home, Some("Jane"), None), "Hello.");
        assert_eq!(Draft::signature_swapped("Hello.", None, Some("Jane")), "Hello.\n\n-- \nJane");
        // An empty draft keeps the shape a new draft has.
        let empty = Draft::signature_swapped("", None, Some("Jane\nArchitect"));
        assert_eq!(Draft::signature_swapped(&empty, Some("Jane\nArchitect"), Some("Jane")), "\n\n-- \nJane");
        // Changed by hand, or written after: left as it is.
        let edited = "Hello.\n\n-- \nJane, architect since 2010";
        assert_eq!(Draft::signature_swapped(edited, Some("Jane\nArchitect"), Some("Jane")), edited);
        let after = format!("{}\n\nP.S. See you.", draft.body);
        assert_eq!(Draft::signature_swapped(&after, Some("Jane\nArchitect"), Some("Jane")), after);
        assert_eq!(Draft::signature_swapped(&draft.body, Some("Jane\nArchitect"), Some(" Jane\nArchitect ")), draft.body);
        // The text holds the new signature's words: the new signature is written all the same.
        let signed = Draft::signature_swapped("Hello, Jane here.", None, Some("Jane Doe\nArchitect"));
        assert_eq!(Draft::signature_swapped(&signed, Some("Jane Doe\nArchitect"), Some("Jane")), "Hello, Jane here.\n\n-- \nJane");
        // Closed with the words alone, as an agent or an invoice signs: the new signature in their place.
        assert_eq!(Draft::signature_swapped("Hello.\nJane\nArchitect\n", Some("Jane\nArchitect"), Some("Work\nDesk")), "Hello.\nWork\nDesk");
        assert_eq!(Draft::signature_swapped("Hello.\nJane\nArchitect", Some("Jane\nArchitect"), None), "Hello.");
        for after in [None, Some("Jane Doe\nDesk")] {
            assert_eq!(Draft::signature_swapped("Regards,\nJane", Some("Jane"), after), "Regards,\nJane", "a name alone stays");
        }
        for kept in ["Hello.\n\n-- \nDr Jane\nJane", "I am Jane"] {
            assert_eq!(Draft::signature_swapped(kept, Some("Jane"), Some("Work")), kept);
        }
        // A text signed so already, by hand, is not signed twice.
        assert_eq!(Draft::signature_swapped("Hello.\n\n-- \nJane", None, Some("Jane")), "Hello.\n\n-- \nJane");
    }

    #[test]
    fn answering_your_own_message_goes_where_it_went() {
        let dir = std::env::temp_dir().join(format!("sioul-own-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sent.eml");
        std::fs::write(&path, "From: Me <me@example.net>\r\nTo: Jane <jane@example.org>\r\nCc: Paul <paul@example.org>\r\nSubject: Hi\r\n\r\nHi.\r\n").unwrap();
        let own = vec!["me@example.net".to_string()];
        let reply = answer(&path, DraftKind::ReplyAll, "me", &own).unwrap();
        assert_eq!(reply.to, vec!["Jane <jane@example.org>".to_string()]);
        assert_eq!(reply.cc, vec!["Paul <paul@example.org>".to_string()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn protected_messages_open_again() {
        use sequoia_openpgp::cert::prelude::*;
        let make = |address: &str| {
            CertBuilder::general_purpose(Some(format!("<{address}>"))).set_cipher_suite(CipherSuite::Cv25519).generate().unwrap().0
        };
        let (me, jane) = (make("me@example.net"), make("jane@example.org"));
        let mut draft = Draft::new("me");
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.subject = "Keys".into();
        draft.body = "Hello,\nhere it is.\n\n-- \nMe".into();
        let tr = Translator::new("en");
        let mut signer = crate::pgp::here_signer(&me, "").unwrap();
        let signed = build_with(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, Some(&mut Protection { sign: Some(&mut signer), encrypt_to: vec![], bcc: vec![], smime: None }), None, None, None).unwrap();
        let keys = crate::pgp::Keys { others: vec![me.clone().strip_secret_key_material()], ..crate::pgp::Keys::default() };
        let none = |_: &sequoia_openpgp::Fingerprint| None;
        let sessions = crate::pgp::SessionKeys::new();
        let (_, view) = crate::pgp::open(&signed.raw, &keys, &crate::pgp::Unlock::new(&none, &sessions)).unwrap();
        assert!(!view.encrypted && view.signatures.len() == 1 && view.signatures[0].good, "{view:?}");
        let sealed = build_with(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, Some(&mut Protection { sign: Some(&mut signer), encrypt_to: vec![&jane, &me], bcc: vec![], smime: None }), Some("addr=me@example.net; keydata=AAAA"), None, None).unwrap();
        let text = String::from_utf8_lossy(&sealed.raw).to_string();
        assert!(text.contains("multipart/encrypted") && !text.contains("here it is") && text.contains("Autocrypt: addr=me@example.net"), "{text}");
        let jane_keys = crate::pgp::Keys { own: vec![jane.clone()], others: vec![me.clone().strip_secret_key_material()], ..crate::pgp::Keys::default() };
        let (opened, view) = crate::pgp::open(&sealed.raw, &jane_keys, &crate::pgp::Unlock::new(&none, &sessions)).unwrap();
        let opened = opened.unwrap();
        let parsed = MessageParser::default().parse(&opened).unwrap();
        assert_eq!(parsed.subject(), Some("Keys"));
        // The "-- " line keeps its space through quoted-printable.
        assert!(parsed.body_text(0).unwrap().replace("\r\n", "\n").contains("here it is.\n\n-- \nMe"), "{:?}", parsed.body_text(0));
        assert!(view.encrypted && view.opened && view.signatures[0].good, "{view:?}");
        assert_eq!(quoted_printable("a = b \nnext"), b"a =3D b=20\r\nnext".to_vec());
    }

    /// Review of wt/mail, F7: an encrypted message sent to everyone but a
    /// Bcc recipient leaves a draft to that recipient alone, in Bcc.
    #[test]
    fn a_draft_for_those_missed_names_them_alone() {
        let mut draft = Draft::new("me");
        draft.to = vec!["Jane <jane@example.org>".into()];
        draft.cc = vec!["carol@example.org".into()];
        draft.bcc = vec!["Bob <bob@example.net>".into(), "dan@example.com".into()];
        draft.body = "The minutes.".into();
        draft.to_those_missed(&["BOB@example.net".into()]);
        assert!(draft.to.is_empty() && draft.cc.is_empty() && draft.body == "The minutes.");
        assert_eq!(draft.bcc, ["Bob <bob@example.net>"]);
    }

    #[test]
    fn addresses_as_typed() {
        assert_eq!(split_addresses("a@example.org; Jane <j@example.org>,"), vec!["a@example.org", "Jane <j@example.org>"]);
        assert_eq!(address_of("Jane <j@example.org>").as_deref(), Some("j@example.org"));
        assert_eq!(address_of("not an address"), None);
        assert_eq!(prefixed("RE: x", "Re:", &["re:".to_string()]), "RE: x");
        // A German forward, once its prefix is added; accents and capitals aside.
        assert_eq!(prefixed("WG: Termin", "Fwd:", &crate::words::Words::builtin().replies.forward), "Fwd: WG: Termin");
        assert_eq!(prefixed("WG: Termin", "Fwd:", &["wg:".to_string()]), "WG: Termin");
        assert_eq!(prefixed("RÉ : x", "Re:", &["ré :".to_string()]), "RÉ : x");
        assert_eq!(mime_of("Bail.PDF"), "application/pdf");
    }

    #[test]
    fn a_name_with_a_comma_is_one_recipient() {
        assert_eq!(entry(Some("Doe, Jane"), "jane@example.org"), "\"Doe, Jane\" <jane@example.org>");
        assert_eq!(entry(Some("Jane \"JJ\" Doe"), "jane@example.org"), "\"Jane \\\"JJ\\\" Doe\" <jane@example.org>");
        assert_eq!(entry(Some("Jane Doe"), "jane@example.org"), "Jane Doe <jane@example.org>");
        let field = "\"Doe, Jane\" <jane@example.org>, bob@example.org; \"x;y\" <x@example.org>\nPaul <paul@example.org>";
        let split = split_addresses(field);
        assert_eq!(split, vec!["\"Doe, Jane\" <jane@example.org>", "bob@example.org", "\"x;y\" <x@example.org>", "Paul <paul@example.org>"]);
        assert_eq!((name_of(&split[0]), address_of(&split[0]).as_deref()), ("Doe, Jane".to_string(), Some("jane@example.org")));
        assert_eq!(name_of(&entry(Some("Jane \"JJ\" Doe"), "j@example.org")), "Jane \"JJ\" Doe");
        // A quote left open: every comma separates, as before; no one is lost.
        assert_eq!(split_addresses("\"Doe, Jane <jane@example.org>, bob@example.org"), vec!["\"Doe", "Jane <jane@example.org>", "bob@example.org"]);
        // Answered, saved by the window (joined, split again), sent: still one person.
        let dir = std::env::temp_dir().join(format!("sioul-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comma.eml");
        std::fs::write(&path, "From: \"Doe, Jane\" <jane@example.org>\r\nTo: me@example.net\r\nSubject: Hi\r\n\r\nHi.\r\n").unwrap();
        let mut reply = answer(&path, DraftKind::Reply, "me", &["me@example.net".to_string()]).unwrap();
        assert_eq!(reply.to, vec!["\"Doe, Jane\" <jane@example.org>".to_string()]);
        reply.to = split_addresses(&reply.to.join(", "));
        reply.body = "Hello.".into();
        let out = build(&reply, ("Me", "me@example.net"), &Translator::new("en"), 1_790_000_000, None).unwrap();
        let parsed = MessageParser::default().parse(&out.raw).unwrap();
        let to: Vec<(Option<&str>, Option<&str>)> = parsed.to().unwrap().iter().map(|p| (p.name(), p.address())).collect();
        assert_eq!(to, vec![(Some("Doe, Jane"), Some("jane@example.org"))]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn html_in_the_text_is_shown_not_read() {
        // A note quoting a mail: its HTML shows as it was written, nothing loads.
        let html = markdown_html("> <img src=\"https://tracker.example/p.gif\" width=\"1\"> and <a href=\"https://example.org\">x</a>");
        assert!(!html.contains("<img") && !html.contains("<a ") && html.contains("&lt;img src="), "{html}");
        let html = markdown_html("<div>\n<img src=\"https://tracker.example/p.gif\">\n</div>\n\nAfter.");
        assert!(!html.contains("<img") && !html.contains("<div") && html.contains("<p>After.</p>"), "{html}");
        // A picture from elsewhere is a link to it, by its words or its address.
        let html = markdown_html("![chart](https://example.org/c.png) ![](//example.org/d.png)");
        assert!(!html.contains("<img") && html.contains("<a href=\"https://example.org/c.png\">chart</a>"), "{html}");
        assert!(html.contains(">//example.org/d.png</a>"), "{html}");
        // Pictures of the vault, plain marks: kept.
        let html = markdown_html("<img src=\"file:///notes/photo.png\" width=\"560\" height=\"420\" onerror=\"x\">\n\n![x](photo.png) <b>bold</b><br>");
        assert!(html.contains("<img src=\"file:///notes/photo.png\" width=\"560\" height=\"420\">"), "{html}");
        assert!(html.contains("<img src=\"photo.png\" alt=\"x\"") && html.contains("<b>bold</b><br>"), "{html}");
        for far in ["file://server/share/p.png", "\\\\server\\share\\p.png", "file:////server/p.png", "//server/p.png", "smb://server/p.png", "https://example.org/p.png", "data:text/html,x", "/%2F/server/p.png", ""] {
            assert!(!local_source(far), "{far}");
        }
        for near in ["photo.png", "../pictures/p.png", "/notes/p.png", "file:///C:/Notes/p.png", "file://localhost/notes/p.png", "data:image/png;base64,AAAA"] {
            assert!(local_source(near), "{near}");
        }
    }

    /// A picture of this computer never leaves in a message, in either
    /// version (mail-html design, part 0's table): each way of writing one, in
    /// the text and in a signature, leaves as its words or its file's name, a
    /// link to a path as its words, a reference to a path not at all; the
    /// copy on the server the same; Preview (`mail_html`) is the HTML that
    /// leaves. A note's picture still draws (`html_in_the_text_is_shown_not_read`).
    #[test]
    fn no_path_of_this_computer_leaves_in_a_message() {
        let tr = Translator::new("en");
        let written = [
            ("![](C:/Users/me/logo.png)", "logo.png"),
            ("![](C:\\Users\\me\\logo.png)", "logo.png"),
            ("![](file:///C:/Users/me/logo.png)", "logo.png"),
            ("![](/home/me/logo.png)", "logo.png"),
            ("![](logo.png)", "logo.png"),
            ("![](../me/logo.png)", "logo.png"),
            ("![](<C:/Users/me/my logo.png>)", "my logo.png"),
            ("![our **logo**](C:/Users/me/logo.png)", "logo"),
            ("<img src=\"file:///C:/Users/me/logo.png\">", "logo.png"),
            ("Our <img src=\"/home/me/logo.png\" alt=\"brand\"> inline.", "brand"),
            ("![brand][l]\n\n[l]: /home/me/logo.png", "brand"),
            ("[my CV](C:/Users/me/cv.pdf) and [the plan](/home/me/plan.pdf)", "my CV"),
            ("![share](//server/me/logo.png)", "share"),
        ];
        for (text, words) in written {
            let body = format!("Hello.\n\n{text}\n\n-- \nJane\n![](C:/Users/me/signature.png)");
            let draft = Draft { to: vec!["sam@example.org".into()], subject: "Hi".into(), body: body.clone(), ..Draft::new("me") };
            let out = build(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap();
            let parsed = MessageParser::default().parse(&out.raw).unwrap();
            let html = parsed.body_html(0).unwrap().replace("\r\n", "\n");
            let plain = parsed.body_text(0).unwrap().to_string();
            let copy = server_copy(&draft, ("Me", "me@example.net"), 1_790_000_000, "1", "copy@example.net", false, false, &[], None).unwrap().unwrap();
            let copied = MessageParser::default().parse(&copy).unwrap();
            let (copy_html, copy_plain) = (copied.body_html(0).unwrap().to_string(), copied.body_text(0).unwrap().to_string());
            for version in [&html, &plain, &copy_html, &copy_plain] {
                for path in ["C:", "Users", "/home", "file:", "../", "\\", "//server"] {
                    assert!(!version.contains(path), "{text:?} leaves {path:?}: {version}");
                }
                assert!(version.contains(words) && version.contains("signature.png") && version.contains("Hello."), "{text:?}: {version}");
            }
            // The writing window's Preview shows the HTML that leaves.
            assert!(html.contains(&mail_html(&body)), "{text:?}: {html}");
        }
        // As typed, but for the picture: its words, or its file's name.
        assert_eq!(mail_text("See ![our logo](C:/Users/me/logo.png) here."), "See our logo here.");
        assert_eq!(mail_text("![](C:\\Users\\me\\logo.png)"), "logo.png");
        // Decoded before it is cut; a definition of words alone stays, one naming a path goes.
        assert_eq!(mail_text("![](/home/me/..%2F..%2Fme%2Flogo.png)"), "logo.png");
        assert_eq!(mail_text("[Lundi]: 14h\n\nSee you on Monday."), "[Lundi]: 14h\n\nSee you on Monday.");
        assert_eq!(mail_text("[Lundi]: 14:30\n\nSee you on Monday."), "[Lundi]: 14:30\n\nSee you on Monday.", "an hour is no scheme");
        assert_eq!(mail_text("[1]: www.example.org/page\n\nSee the page."), "[1]: www.example.org/page\n\nSee the page.", "a site without its scheme is no place here");
        assert!(!mail_text("[scan]: C:notes.pdf\n\nHello.").contains("C:"), "a drive letter names a place");
        assert!(!mail_text("[note]: sioul:note/a.md\n\nHello.").contains("sioul:"), "a scheme no recipient opens");
        assert!(!mail_text("[cv]: /home/me/cv.pdf\n\nHello.").contains("/home"), "{}", mail_text("[cv]: /home/me/cv.pdf\n\nHello."));
        assert_eq!(mail_text("[cv](/home/me/cv.pdf), [site](https://example.org)"), "cv, [site](https://example.org)");
        assert_eq!(mail_text("[![logo](/home/me/logo.png)](https://example.org)"), "[logo](https://example.org)");
        let typed = "No picture, **as typed**.\n\n- a\n- b\n\n`![](C:/in/code.png)` stays code.\n";
        assert_eq!(mail_text(typed), typed);
        // The web's pictures stay links to them, pictures written in stay, web and mail links stay.
        let html = mail_html("![chart](https://example.org/c.png) ![x](data:image/png;base64,AAAA) [site](https://example.org) [mail](mailto:a@example.org)");
        assert!(html.contains("<a href=\"https://example.org/c.png\">chart</a>"), "{html}");
        assert!(html.contains("<img src=\"data:image/png;base64,AAAA\""), "{html}");
        assert!(html.contains("<a href=\"https://example.org\">site</a>") && html.contains("<a href=\"mailto:a@example.org\">mail</a>"), "{html}");
        // An address typed between angle brackets keeps its mail link, and its words as typed.
        assert!(mail_html("Write to <alex@example.org>.").contains("href=\"mailto:alex@example.org\""), "{}", mail_html("Write to <alex@example.org>."));
        assert_eq!(mail_text("Write to <alex@example.org>."), "Write to <alex@example.org>.");
        // A link to a thing of Sioul's or to a share of the network leaves as its words alone;
        // a call, a text and a place keep theirs.
        for (typed, never) in [("[the note](sioul:note/health/visit.md)", "sioul:"), ("[the scan](smb://nas.local/home/scan.pdf)", "smb:"), ("[the folder](nfs://server/share)", "nfs:")] {
            let html = mail_html(typed);
            assert!(!html.contains(never) && html.contains("the "), "{typed}: {html}");
            assert!(!mail_text(typed).contains(never), "{typed}: {}", mail_text(typed));
        }
        let kept = mail_html("[call](tel:+33100000000) [text](sms:+33100000000) [place](geo:45.5,4.5)");
        assert!(kept.contains("href=\"tel:+33100000000\"") && kept.contains("href=\"sms:+33100000000\"") && kept.contains("href=\"geo:45.5,4.5\""), "{kept}");
        // Files on a server, a calendar to subscribe to, a call, a chat room and a torrent keep theirs too.
        for address in ["ftp://ftp.example.org/pub/", "sftp://files.example.org/in/", "webcal://cal.example.org/club.ics", "sip:desk@example.org", "matrix:r/room:example.org", "magnet:?xt=urn:btih:0123456789abcdef"] {
            let typed = format!("[it]({address})");
            assert!(mail_html(&typed).contains(&format!("href=\"{address}\"")), "{address}: {}", mail_html(&typed));
            assert!(mail_text(&typed).contains(address), "{address}: {}", mail_text(&typed));
        }
        // A note's pictures of this computer still draw.
        assert!(markdown_html("![x](photo.png)").contains("<img src=\"photo.png\" alt=\"x\""));
        assert!(markdown_html("<img src=\"file:///notes/photo.png\">").contains("<img src=\"file:///notes/photo.png\">"));
    }

    /// A reply and a forward carry the original without the marks only Qt's
    /// view reads (`class="gap"`, `-qt-paragraph-type`), and a plain
    /// original's links whole, as written, never shortened to their site.
    #[test]
    fn a_quote_leaves_without_the_reader_s_own_marks() {
        let dir = std::env::temp_dir().join(format!("sioul-quote-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tr = Translator::new("en");
        let own = ["me@example.net".to_string()];
        let html = dir.join("html.eml");
        std::fs::write(&html, "From: Jane <jane@example.org>\r\nTo: me@example.net\r\nSubject: Spaced\r\nMessage-ID: <spaced@example.org>\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<div>One</div><div><br></div><div>Two</div><div><br></div>Three\r\n").unwrap();
        let shown = reading::read(&html).unwrap().html.unwrap().main;
        assert!(shown.contains("class=\"gap\"") || shown.contains("-qt-paragraph-type"), "the reader's own marks: {shown}");
        for kind in [DraftKind::Reply, DraftKind::Forward] {
            let mut draft = answer(&html, kind, "me", &own).unwrap();
            draft.to = vec!["sam@example.org".into()];
            draft.body = "See below.".into();
            let out = build(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap();
            let sent = MessageParser::default().parse(&out.raw).unwrap().body_html(0).unwrap().to_string();
            assert!(sent.contains("One") && sent.contains("Two") && sent.contains("Three"), "{kind:?}: {sent}");
            assert!(!sent.contains("class=\"gap\"") && !sent.contains("-qt-"), "{kind:?}: {sent}");
        }
        let plain = dir.join("plain.eml");
        std::fs::write(&plain, "From: Jane <jane@example.org>\r\nTo: me@example.net\r\nSubject: Link\r\nMessage-ID: <link@example.org>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nThe form: https://example.org/forms/lease?id=42\r\n").unwrap();
        let mut draft = answer(&plain, DraftKind::Reply, "me", &own).unwrap();
        draft.body = "Done.".into();
        let out = build(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap();
        let sent = MessageParser::default().parse(&out.raw).unwrap().body_html(0).unwrap().to_string();
        assert!(sent.contains(">https://example.org/forms/lease?id=42</a>"), "{sent}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A picture a message's text shows is a part of the forward, in its place
    /// in the forwarded text and named by it (`cid:`), never sent loose beside
    /// it; the original's attachments still go (mail-html design, part 0, found 5).
    #[test]
    fn a_forward_carries_the_pictures_of_the_text_in_its_text() {
        use mail_builder::mime::MimePart;
        use mail_parser::MimeHeaders;
        let dir = std::env::temp_dir().join(format!("sioul-forward-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(40u32.to_be_bytes());
        png.extend(20u32.to_be_bytes());
        png.extend([8, 6, 0, 0, 0]);
        let raw = MessageBuilder::new()
            .from(("Jane", "jane@example.org"))
            .to("me@example.net")
            .subject("The logo")
            .message_id("logo-message@example.org")
            .body(MimePart::new(
                "multipart/mixed",
                vec![
                    MimePart::new("multipart/related", vec![MimePart::new("text/html", "<p>Our logo: <img src=\"cid:logo@example.org\"></p>"), MimePart::new("image/png", png.clone()).inline().cid("logo@example.org")]),
                    MimePart::new("image/png", png.clone()).attachment("other.png").cid("unused@example.org"),
                    MimePart::new("application/pdf", b"%PDF-1.4 lease".to_vec()).attachment("lease.pdf"),
                ],
            ))
            .write_to_vec()
            .unwrap();
        let path = dir.join("logo.eml");
        std::fs::write(&path, &raw).unwrap();
        let mut draft = answer(&path, DraftKind::Forward, "me", &["me@example.net".to_string()]).unwrap();
        draft.to = vec!["sam@example.org".into()];
        draft.body = "Here it is.".into();
        let names: Vec<String> = draft.forwarded().into_iter().map(|(_, name)| name).collect();
        assert_eq!(names, ["other.png", "lease.pdf"], "the picture of the text is not among what a forward attaches");
        let out = build(&draft, ("Me", "me@example.net"), &Translator::new("en"), 1_790_000_000, None).unwrap();
        let parsed = MessageParser::default().parse(&out.raw).unwrap();
        let html = parsed.body_html(0).unwrap().to_string();
        let id = html.split("cid:").nth(1).and_then(|rest| rest.split('"').next()).expect("the picture named in the text").to_string();
        let embedded = parsed.parts.iter().find(|p| p.content_id().map(|c| c.trim_matches(['<', '>'])) == Some(id.as_str())).expect("the picture, a part of the forward");
        assert_eq!(embedded.contents(), png.as_slice());
        assert!(!html.contains("data:") && html.contains("Our logo:"), "{html}");
        let attached: Vec<String> = parsed.attachments().filter_map(|p| p.attachment_name().map(str::to_string)).collect();
        assert!(attached.contains(&"lease.pdf".to_string()) && attached.contains(&"other.png".to_string()), "{attached:?}");
        assert_eq!(parsed.parts.iter().filter(|p| p.contents() == png.as_slice()).count(), 2, "the picture in the text and the attachment, nothing loose");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invented notes holding every kind of block the reader meets.
    const BLOCK_NOTES: &[&str] = &[
        "",
        "One line, no blank line at its end",
        "# Plan\n\nWords on\ntwo lines.\n\nUnderlined\n==========\n\nSecond\n------\n\n### Third, **marked** and [linked](sioul:note/a.md)\n",
        "- one\n  - inside\n    - deeper\n      text of it\n  - back\n- two\n- three\n",
        "3. third\n4. fourth\n   1. inner one\n   2. inner two\n5. fifth\n\nAfter the list.\n",
        "- [ ] open line\n- [x] done line\n\n1. [ ] numbered task\n",
        "```rust\nfn main() {\n\n    // after a blank line\n}\n```\n\n    indented code\n\n    still code\n",
        "> Quoted words\n> - a list\n> - in the quote\n>\n> > nested quote\n",
        "| Day | What |\n|---|:-:|\n| Monday | the *lease* |\n| Tuesday | `code` |\n\nText after the table.\n",
        "Above the rule\n\n---\n\n***\n\nBelow the rules\n",
        "<div>\n<b>bold</b> and <script>x()</script>\n</div>\n\nA <img src=\"https://tracker.example/p.gif\"> pixel and <img src=\"file:///notes/p.png\" width=\"900\" height=\"300\">.\n",
        "![local](pictures/photo.png)\n\n![far](https://example.org/far.png)\n\n[![inside a link](https://example.org/b.png)](https://example.org)\n",
        "A note[^1] with what looks like a footnote.\n\n[^1]: Written at the end.\n",
        "- loose one\n\n- loose two\n\n  its second paragraph\n- loose three\n",
        "- a dash list\n+ a plus list\n* a star list\n",
        "1) one\n2) two\n\n7. seven\n8. eight\n",
        "Para\n# Heading right after\nPara again\n- list right after\n> quote right after\n",
        "- \n- empty item above\n",
        "- **marked** first words\n- *leaning* first words\n- [a link](https://example.org) first\n",
    ];

    /// The blocks' HTML joined, each item's own list said once around its
    /// list's items: what `markdown_html` writes for the whole text.
    fn joined(blocks: &[Block]) -> String {
        let mut out = String::new();
        for block in blocks {
            let mut html = block.html.as_str();
            if block.kind.starts_with("li") {
                for close in ["</ul>\n", "</ol>\n"] {
                    if out.ends_with(close) {
                        out.truncate(out.len() - close.len());
                    }
                }
                let open = html.find('\n').map_or(0, |end| end + 1);
                assert!(html.starts_with("<ul>") || html.starts_with("<ol"), "an item in a list of its own: {html}");
                html = &html[open..];
            }
            out.push_str(html);
        }
        out
    }

    /// A note's checklist drawn to be ticked: each box a link naming its line in
    /// the file (from its first drawn line on), nested, numbered, `*` and `+`
    /// items too, `[-]` a box; never one in a block of code, fenced or
    /// indented; one in a quote, which the checklist does not hold, for
    /// reading only. Without boxes the blocks are as before.
    #[test]
    fn a_note_s_boxes_link_their_line() {
        let file = "---\ntags: [x]\n---\n# Plan\nWords.\n\n- [ ] one\n  - [x] nested\n* [ ] star\n+ [X] plus\n1. [ ] numbered\n- [-] Keys and wallet\n\n```\n- [ ] fenced\n```\n\nText.\n\n    - [ ] indented\n\n> - [ ] quoted\n";
        // Drawn from line 4 ("Words."): its front matter and title above it.
        let body: String = file.split_inclusive('\n').skip(4).collect();
        let blocks = note_blocks(&body, &NoteBoxes::of(file, 4));
        let html: String = blocks.iter().map(|b| b.html.as_str()).collect();
        for (line, glyph) in [(6, '\u{2610}'), (7, '\u{2611}'), (8, '\u{2610}'), (9, '\u{2611}'), (10, '\u{2610}'), (11, '\u{229f}')] {
            assert!(html.contains(&format!("<a href=\"sioul-check:{line}\">{glyph}</a>")), "line {line}: {html}");
        }
        assert_eq!(html.matches("sioul-check:").count(), 6, "{html}");
        assert!(html.contains("Keys and wallet") && !html.contains("[-]"), "{html}");
        assert!(html.contains("- [ ] fenced") && html.contains("- [ ] indented"), "code as written: {html}");
        assert!(html.contains("\u{2610}\u{a0}quoted"), "a quote's box, not a link: {html}");
        assert!(!html.contains("<input"), "{html}");
        // Every line a link names is an item the writer ticks.
        for line in [6, 7, 8, 9, 10, 11] {
            assert!(crate::checklist::ticked(file, line, crate::checklist::Mark::Done).is_ok(), "line {line}");
        }
        // Without boxes: GFM's own, as every other text.
        assert!(markdown_blocks(&body).iter().any(|b| b.html.contains("<input")));
        assert_eq!(joined(&markdown_blocks(&body)), markdown_html(&body));
    }

    #[test]
    fn a_text_cut_in_blocks_says_what_its_html_says() {
        for text in BLOCK_NOTES {
            let blocks = markdown_blocks(text);
            assert_eq!(joined(&blocks), markdown_html(text), "{text:?}\n{blocks:#?}");
            for block in &blocks {
                assert_eq!(block.picture, block.html.contains("<img "), "{block:?}");
                assert!(block.line >= 1 && block.line <= text.lines().count().max(1), "{block:?} in {text:?}");
            }
        }
        assert!(markdown_blocks("").is_empty());
        assert!(markdown_blocks("\n\n  \n").is_empty());
        // A list at the top: one block per item, its nested lists inside, its numbers kept.
        let blocks = markdown_blocks(BLOCK_NOTES[4]);
        let shape: Vec<(&str, usize)> = blocks.iter().map(|b| (b.kind.as_str(), b.line)).collect();
        assert_eq!(shape, vec![("ol", 1), ("li", 2), ("li", 5), ("p", 7)]);
        assert!(blocks[0].html.starts_with("<ol start=\"3\">\n<li>third</li>"), "{}", blocks[0].html);
        assert!(blocks[1].html.starts_with("<ol start=\"4\">\n<li>fourth\n<ol>\n<li>inner one</li>"), "{}", blocks[1].html);
        assert!(blocks[2].html.starts_with("<ol start=\"5\">"), "{}", blocks[2].html);
        let deep = markdown_blocks(BLOCK_NOTES[3]);
        assert_eq!(deep.len(), 3, "three items at the top: {deep:#?}");
        assert!(deep[0].html.contains("deeper") && deep[0].html.matches("<ul>").count() == 3, "{}", deep[0].html);
        // An item's first and last lines: its words, or the nested list that ends it.
        let ends: Vec<(&str, &str)> = deep.iter().map(|b| (b.kind.as_str(), b.end.as_str())).collect();
        assert_eq!(ends, vec![("ul", "ul"), ("li", "li"), ("li", "li")]);
        let marked: Vec<(String, String)> = markdown_blocks(BLOCK_NOTES[18]).into_iter().map(|b| (b.kind, b.end)).collect();
        assert_eq!(marked, vec![("ul".into(), "li".into()), ("li".into(), "li".into()), ("li".into(), "li".into())], "marks of words are no blocks");
        assert_eq!(markdown_blocks("# Title\n\nWords.\n").iter().map(|b| (b.kind.as_str(), b.end.as_str())).collect::<Vec<_>>(), vec![("h1", "h1"), ("p", "p")]);
        // Apart: each item after the first says its first line is a paragraph.
        let loose: Vec<(String, String)> = markdown_blocks(BLOCK_NOTES[13]).into_iter().map(|b| (b.kind, b.end)).collect();
        assert_eq!(loose, vec![("ul".into(), "p".into()), ("li p".into(), "p".into()), ("li p".into(), "p".into())]);
        // Three bullets, three lists; ")" and "." numbers, two lists.
        let kinds = |text: &str| markdown_blocks(text).into_iter().map(|b| b.kind).collect::<Vec<_>>();
        assert_eq!(kinds(BLOCK_NOTES[14]), vec!["ul", "ul", "ul"]);
        assert_eq!(kinds(BLOCK_NOTES[15]), vec!["ol", "li", "ol", "li"]);
        // A code block and a table are never cut; a quote holds its list.
        let code = markdown_blocks(BLOCK_NOTES[6]);
        assert_eq!((code.len(), code[0].kind.as_str(), code[1].line), (2, "pre", 8));
        assert!(code[0].html.contains("fn main() {\n\n    // after a blank line"), "{}", code[0].html);
        let quote = markdown_blocks(BLOCK_NOTES[7]);
        assert_eq!(quote.len(), 1);
        assert!(quote[0].html.contains("<ul>") && quote[0].html.matches("<blockquote>").count() == 2);
        let table = markdown_blocks(BLOCK_NOTES[8]);
        assert_eq!(table.iter().map(|b| b.kind.as_str()).collect::<Vec<_>>(), vec!["table", "p"]);
        assert_eq!(kinds(BLOCK_NOTES[9]), vec!["p", "hr", "hr", "p"]);
        // HTML written in a note stays words; a picture from elsewhere a link; one of this computer a picture.
        let written = markdown_blocks(BLOCK_NOTES[10]);
        assert!(!written[0].html.contains("<script") && written[0].html.contains("&lt;script&gt;") && !written[0].picture, "{}", written[0].html);
        assert!(!written[1].html.contains("tracker.example/p.gif\">") && written[1].picture, "{}", written[1].html);
        let pictures = markdown_blocks(BLOCK_NOTES[11]);
        assert_eq!(pictures.iter().map(|b| b.picture).collect::<Vec<_>>(), vec![true, false, false]);
        assert!(pictures[1].html.contains("<a href=\"https://example.org/far.png\">far</a>"), "{}", pictures[1].html);
    }

    /// Each heading of a note's outline starts a block of its own, at its line.
    #[test]
    fn each_heading_of_the_outline_is_a_block() {
        for text in BLOCK_NOTES {
            let blocks = markdown_blocks(text);
            for heading in crate::notes::outline(text) {
                let found: Vec<&Block> = blocks.iter().filter(|b| b.line == heading.line).collect();
                assert_eq!(found.len(), 1, "{heading:?} in {text:?}");
                assert_eq!(found[0].kind, format!("h{}", heading.level), "{heading:?}");
                assert!(found[0].html.starts_with(&format!("<h{}>", heading.level)), "{}", found[0].html);
            }
        }
        let lines: Vec<usize> = markdown_blocks(BLOCK_NOTES[2]).iter().map(|b| b.line).collect();
        assert_eq!(lines, vec![1, 3, 6, 9, 12]);
        let outline: Vec<usize> = crate::notes::outline(BLOCK_NOTES[2]).iter().map(|h| h.line).collect();
        assert_eq!(outline, vec![1, 6, 9, 12]);
    }

    #[test]
    fn copies_from_other_applications_go_with_their_draft() {
        let root = std::env::temp_dir().join(format!("sioul-own-copies-{}", std::process::id()));
        let copies = root.join("files");
        let shared = copies.join("r1");
        std::fs::create_dir_all(&shared).unwrap();
        let (photo, pdf, yours) = (shared.join("photo.jpg"), shared.join("lease.pdf"), root.join("yours.txt"));
        for path in [&photo, &pdf, &yours] {
            std::fs::write(path, b"x").unwrap();
        }
        // Yours, or a way out of the folder: never.
        assert!(!own_copy_in(&copies, &yours) && !own_copy_in(&copies, &shared.join("..").join("..").join("yours.txt")));
        remove_own_copy_in(&copies, &yours);
        assert!(yours.exists());
        // One taken off: its folder stays while another file is in it.
        remove_own_copy_in(&copies, &photo);
        assert!(!photo.exists() && shared.exists());
        remove_own_copy_in(&copies, &pdf);
        assert!(!shared.exists() && copies.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// What is written in Markdown leaves with its look on each element, and
    /// Sioul's own reader shows its table as a table.
    #[test]
    fn a_table_a_quote_and_code_leave_with_their_look() {
        let html = mail_html("| Day | Price |\n|---|---:|\n| Monday | **12 €** |\n\n> A quote\n\n```rust\nlet a = 1 < 2;\n```\n\nSay `a<b`.\n\n- [ ] Call\n- [x] Write");
        assert_eq!(
            html,
            "<table border=\"1\" cellpadding=\"6\" cellspacing=\"0\" style=\"border-collapse:collapse\"><thead><tr>\
             <th align=\"left\" style=\"border:1px solid #999\">Day</th><th align=\"right\" style=\"border:1px solid #999\">Price</th></tr></thead><tbody>\n\
             <tr><td style=\"border:1px solid #999\">Monday</td><td align=\"right\" style=\"border:1px solid #999\"><strong>12 €</strong></td></tr>\n\
             </tbody></table>\n\
             <blockquote style=\"margin:0 0 0 .8ex;border-left:2px solid #999;padding-left:1ex\">\n<p>A quote</p>\n</blockquote>\n\
             <pre style=\"font-family:monospace\"><code>let a = 1 &lt; 2;\n</code></pre>\n\
             <p>Say <code style=\"font-family:monospace\">a&lt;b</code>.</p>\n\
             <ul>\n<li>☐ Call</li>\n<li>☑ Write</li>\n</ul>\n"
        );
        assert_eq!(checked(&html, &[]), Ok(()));
        let read = reading::safe_html(&html);
        assert!(read.quoted.is_none(), "a quote typed is no older message: {read:?}");
        assert!(read.main.contains("<table border=\"1\"") && read.main.contains("<td><strong>12 €</strong></td>") && !read.main.contains("style=\"border"), "{}", read.main);
        assert!(reading::safe_html(&mail_html("Not ~~never~~ today")).main.contains("<s>never</s>"));
        // The notes' writer is as it was.
        assert!(markdown_html("| a |\n|---|\n| b |").contains("<table><thead>"));
    }

    fn html_original(dir: &Path, name: &str, subject: &str, html: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("From: Jane <jane@example.org>\r\nTo: me@example.net\r\nSubject: {subject}\r\nMessage-ID: <{name}@example.org>\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{html}\r\n")).unwrap();
        path
    }

    /// The original leaves below the text as it was, in a reply and a forward,
    /// both versions saying the same words; Preview shows it.
    #[test]
    fn the_original_leaves_as_it_was() {
        let dir = std::env::temp_dir().join(format!("sioul-faithful-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tr = Translator::new("en");
        let path = html_original(&dir, "offer.eml", "Offer", "<h1 style=\"color:#036\">Offer</h1><div style=\"display:none\">preheader</div><table border=\"1\"><tr><td>Chair</td><td>40</td></tr></table><img src=\"https://shop.example/a.png\" alt=\"A chair\">");
        for kind in [DraftKind::Reply, DraftKind::Forward] {
            let mut draft = answer(&path, kind, "me", &["me@example.net".to_string()]).unwrap();
            draft.to = vec!["sam@example.org".into()];
            draft.body = "See below.".into();
            let send = |draft: &Draft| MessageParser::default().parse(&build(draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap().raw).unwrap().into_owned();
            let sent = send(&draft);
            let (html, text) = (sent.body_html(0).unwrap().to_string(), sent.body_text(0).unwrap().to_string());
            assert!(html.contains("<h1 style=\"color:#036\">Offer</h1>") && html.contains("<table border=\"1\">") && !html.contains("<img"), "{kind:?}: {html}");
            assert!(text.contains("Chair") && !html.contains("preheader") && !text.contains("preheader"), "{kind:?}: {text}");
            let raw = std::fs::read(&path).unwrap();
            let shown = quote_preview(&draft, &raw, &tr);
            assert!(shown.contains("Offer") && shown.contains("<table") && !shown.contains("<h1"), "{kind:?}, as the reader shows it: {shown}");
            // Typed in the text, in lines that quote it, its table a table.
            let typed = quoted_in_text(&draft, &raw, &tr).unwrap();
            let chair = if kind == DraftKind::Forward { "[A chair](https://shop.example/a.png)" } else { "A chair" };
            assert!(typed.ends_with(&format!("\n\n> # Offer\n>\n> | Chair | 40 |\n> |---|---|\n>\n> {chair}\n")), "{kind:?}: {typed}");
            assert!(typed.contains("Jane <jane@example.org>"), "{kind:?}: {typed}");
            // Its words in the text already: nothing added.
            let in_text = Draft { original_goes: OriginalGoes::InText, ..draft.clone() };
            assert!(!send(&in_text).body_html(0).unwrap().contains("Offer") && quote_preview(&in_text, &raw, &tr).is_empty());
            // Held for usurped: its words without its look.
            let plain = Draft { quote_plain: true, ..draft.clone() };
            assert!(!send(&plain).body_html(0).unwrap().contains("#036"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Past what Gmail shows whole, a reply leaves out the messages its
    /// original quotes, in both versions, never the message answered; a
    /// forward leaves nothing out, and past a megabyte carries it attached.
    #[test]
    fn a_long_original_leaves_its_history_or_goes_attached() {
        let dir = std::env::temp_dir().join(format!("sioul-long-quote-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tr = Translator::new("en");
        let long = |bytes: usize| format!("<p>Latest words</p><div class=\"gmail_quote\">{}</div>", "<p>Older words</p>\r\n".repeat(bytes / 20));
        let sent = |name: &str, html: &str, kind| {
            let path = html_original(&dir, name, "The: lease/2026", html);
            let mut draft = answer(&path, kind, "me", &["me@example.net".to_string()]).unwrap();
            draft.to = vec!["sam@example.org".into()];
            let raw = build(&draft, ("Me", "me@example.net"), &tr, 1_790_000_000, None).unwrap().raw;
            (MessageParser::default().parse(&raw).unwrap().into_owned(), goes_whole(&draft, &std::fs::read(&path).unwrap()))
        };
        let (short, _) = sent("short.eml", &long(2_000), DraftKind::Reply);
        assert!(short.body_html(0).unwrap().contains("Older"));
        let (reply, _) = sent("reply.eml", &long(150_000), DraftKind::Reply);
        for version in [reply.body_html(0).unwrap(), reply.body_text(0).unwrap()] {
            assert!(version.contains("Latest words") && !version.contains("Older"), "{}", version.len());
        }
        let (forward, whole) = sent("forward.eml", &long(150_000), DraftKind::Forward);
        assert!(!whole && forward.body_html(0).unwrap().contains("Older"));
        let (attached, whole) = sent("attached.eml", &long(1_400_000), DraftKind::Forward);
        assert!(whole && !attached.body_html(0).unwrap().contains("Latest"));
        assert_eq!(attached.attachment_count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// « Attach the whole message »: the original as one file, byte for byte,
    /// named after its subject; its own attachments stay inside it.
    #[test]
    fn a_forward_can_carry_the_whole_message() {
        use mail_parser::MimeHeaders;
        let dir = std::env::temp_dir().join(format!("sioul-whole-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (body, coded) in [("Plain words.", "7bit"), ("Des mots accentués.", "base64")] {
            let path = html_original(&dir, "whole.eml", "The: lease/2026", body);
            let raw = std::fs::read(&path).unwrap();
            let mut draft = answer(&path, DraftKind::Forward, "me", &[]).unwrap();
            draft.to = vec!["sam@example.org".into()];
            draft.original_goes = OriginalGoes::Attached;
            assert!(draft.forwarded().is_empty(), "nothing of it apart");
            let out = build(&draft, ("Me", "me@example.net"), &Translator::new("en"), 1_790_000_000, None).unwrap().raw;
            assert!(String::from_utf8_lossy(&out).contains(coded), "{}", String::from_utf8_lossy(&out));
            let parsed = MessageParser::default().parse(&out).unwrap();
            let part = parsed.attachments().next().unwrap();
            assert!(part.content_type().is_some_and(|t| t.ctype() == "message" && t.subtype() == Some("rfc822")));
            assert_eq!(part.attachment_name(), Some("The lease 2026.eml"));
            let inner = part.message().expect("a message in the message");
            assert_eq!(inner.subject(), Some("The: lease/2026"));
            assert_eq!(reading::attachment_from(&out, 0).unwrap().1.trim_ascii_end(), raw.trim_ascii_end(), "untouched");
            assert!(!parsed.body_html(0).unwrap().contains("words"), "not quoted too");
        }
        // An answer never does.
        let path = html_original(&dir, "answer.eml", "Lease", "Words");
        let answered = Draft { original_goes: OriginalGoes::Attached, ..answer(&path, DraftKind::Reply, "me", &[]).unwrap() };
        assert!(!goes_whole(&answered, b""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The last look before a message leaves: what fetches, and what names
    /// a file of this computer, is refused; what Sioul writes passes.
    #[test]
    fn nothing_that_fetches_leaves() {
        let own = ["a@example.net"];
        for fine in [
            "<p>Hello <a href=\"https://example.org/?a=1&amp;b=2\">there</a><br /></p>",
            "<p><img src=\"cid:a@example.net\" width=\"4\" alt=\"a &gt; b\"></p>",
            "<img src=\"data:image/png;base64,AAAA\" alt=\"\" />",
            "<p>2 &lt; 3, &lt;script&gt;</p><table style=\"margin-top:16px\"><tr><td>x</td></tr></table>",
            "<a href=\"mailto:a@example.org\">a</a> <a href=\"tel:+33199001234\">b</a>",
        ] {
            assert_eq!(checked(fine, &own), Ok(()), "{fine}");
        }
        for never in [
            "<img src=\"https://example.org/pixel.gif\">",
            "<IMG SRC='http://example.org/pixel.gif'>",
            "<img src=\"cid:other@example.net\">",
            "<img src=\"file:///home/jane/a.png\">",
            "<img src=\"photo.png\" alt=\"a > b\">",
            "<img src=\"cid:a@example.net\" srcset=\"https://example.org/a.png 2x\">",
            "<td background=\"https://example.org/a.png\">",
            "<div style=\"background:url(https://example.org/a.png)\">",
            "<link rel=\"stylesheet\" href=\"https://example.org/a.css\">",
            "<script>x</script>",
            "<iframe src=\"https://example.org\"></iframe>",
            "<a href=\"file:///home/jane/a.txt\">a</a>",
            "<a href=\"C:\\a.txt\">a</a>",
            "<a href=\"/home/jane/a.txt\">a</a>",
        ] {
            assert!(checked(never, &own).is_err(), "{never}");
        }
        // Two parts of one name: the picture shown would not be sure.
        assert!(checked("<img src=\"cid:a@example.net\">", &["a@example.net", "a@example.net"]).is_err());
    }
}
