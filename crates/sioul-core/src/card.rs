// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A card: what the Porch knows about one message before you open it.

use crate::headers::RawHeaders;
use mail_parser::{MessageParser, MimeHeaders};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Characters of the body kept for the detectors and the preview.
const EXCERPT_LIMIT: usize = 6000;

/// Where a message sits on its server: the folder's UIDVALIDITY and the message's
/// UID, which together name it for good (RFC 9051 §2.3.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ImapOrigin {
    pub validity: u32,
    pub uid: u32,
}

/// One message, read once, kept small.
#[derive(Debug, Clone)]
pub struct Card {
    /// Where the message is stored, when it came from disk.
    pub path: Option<PathBuf>,
    /// The account it came through, when it was read from one.
    pub account: Option<String>,
    /// Where it sits on the server, when Sioul fetched it.
    pub origin: Option<ImapOrigin>,
    pub from_name: Option<String>,
    pub from_address: Option<String>,
    /// To whom it went: names, else addresses.
    pub to: Vec<String>,
    /// Every other address it names as written from or to (`parties_of`), lowercase.
    pub parties: Vec<String>,
    pub subject: String,
    /// The Date header, as Unix seconds.
    pub date: Option<i64>,
    pub message_id: Option<String>,
    /// The start of the text body (HTML-only mail is converted by mail-parser).
    pub excerpt: String,
    pub attachments: Vec<String>,
    /// A newsletter or a mailing list (List-Id, List-Unsubscribe, Precedence: bulk/list).
    pub is_list: bool,
    pub headers: RawHeaders,
    /// What it is made of: its text and HTML versions, its other parts (the spam filter's features).
    pub shape: Shape,
    /// Whether a list's message carries a one-time code, when a folder's
    /// index said it already (`mailcache::Line::code`, read from the whole
    /// message once; other mail is not looked at, and false); none:
    /// `codes::detect_message` reads the card.
    pub code: Option<bool>,
}

impl Card {
    /// Reads a raw RFC 5322 message; none if it cannot be parsed at all.
    pub fn from_bytes(raw: &[u8]) -> Option<Card> {
        let raw = &*crate::smime::plain(raw);
        let message = MessageParser::default().parse(raw)?;
        Some(Card::from_parsed(raw, &message))
    }

    /// A card from a message parsed already (`mailcache`: one parse gives
    /// the card and the calendar part it may carry).
    pub fn from_parsed(raw: &[u8], message: &mail_parser::Message<'_>) -> Card {
        let from = message.from().and_then(|a| a.first());
        let headers = RawHeaders::parse(raw);
        let excerpt = excerpt_of(message);
        // What was proven, never your provider's tag no one signed: the Subject
        // without the tags Sioul's own check took off before a signature verified
        // over it (`trust::restored_tags`, part 2 of 4 November 2026).
        let subject = message.subject().unwrap_or("");
        let subject = match crate::trust::own_stamp_id().and_then(|own| crate::trust::restored_tags(&headers, &own)) {
            Some(tags) => crate::trust::subject_without_tags(subject, tags),
            None => subject.to_string(),
        };
        let signature = crate::smime::signature_part(message);
        Card {
            path: None,
            account: None,
            origin: None,
            from_name: from.and_then(|a| a.name()).map(str::to_string),
            from_address: from.and_then(|a| a.address()).map(|a| a.to_ascii_lowercase()),
            to: message.to().map(|a| a.iter().filter_map(|p| p.name().or(p.address()).map(str::to_string)).collect()).unwrap_or_default(),
            parties: parties_of(message),
            subject,
            date: message.date().map(|d| d.to_timestamp()),
            message_id: message.message_id().map(str::to_string),
            excerpt,
            attachments: message.attachments().filter(|p| !is_pgp_part(p) && !is_smime_signature(p) && signature.is_none_or(|s| !std::ptr::eq(s, *p))).filter_map(|p| p.attachment_name()).map(str::to_string).collect(),
            is_list: is_list(&headers),
            headers,
            shape: shape_of(message),
            code: None,
        }
    }

    /// Whether Sioul's own check took your provider's tag off its Subject
    /// before a signature verified (`trust::restored_tags`): the Subject shown
    /// is the signed one, with one quiet mark, "Your provider marked it as spam."
    pub fn provider_tag_restored(&self) -> bool {
        crate::trust::own_stamp_id().is_some_and(|own| crate::trust::restored_tags(&self.headers, &own).is_some())
    }

    /// Encrypted (PGP/MIME, S/MIME): its words are not read here. A message signed with
    /// S/MIME whose text is inside its signature is not: its card is its text's.
    pub fn encrypted(&self) -> bool {
        let kind = self.headers.first("Content-Type").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
        ["multipart/encrypted", "application/pkcs7-mime", "application/x-pkcs7-mime"].iter().any(|k| kind.starts_with(k))
    }

    /// The domain of the sender's address.
    pub fn sender_domain(&self) -> Option<&str> {
        self.from_address.as_deref()?.rsplit_once('@').map(|(_, d)| d)
    }

    /// The name to show: the display name, else the address.
    pub fn sender(&self) -> &str {
        self.from_name.as_deref().or(self.from_address.as_deref()).unwrap_or("unknown sender")
    }

    /// The whole text of the message, read again from disk: plain text only,
    /// HTML read as words (`htmlwords`), so nothing remote loads and nothing runs.
    pub fn full_text(&self) -> Option<String> {
        let raw = crate::files::read(self.path.as_ref()?).ok()?;
        let raw = crate::smime::plain(&raw);
        let message = MessageParser::default().parse(&*raw)?;
        Some(crate::reading::text_of(&message).unwrap_or_default())
    }

    /// The start of its text as an agent is given it, or as the masks look
    /// through it for a code: `excerpt`, its HTML read as words (`htmlwords`),
    /// a number in a block or a cell of its own never stuck to its
    /// neighbours. Read again from disk; `excerpt` itself, which the spam
    /// filter's model counts its words from, stays as it is.
    ///
    /// `maildir::read_with_words` gives a card and these words from one reading.
    pub fn words_start(&self) -> String {
        if self.all_plain() {
            return self.excerpt.clone();
        }
        let Some(raw) = self.path.as_ref().and_then(|path| crate::files::read(path).ok()) else { return self.excerpt.clone() };
        let raw = crate::smime::plain(&raw);
        crate::maildir::parsed_once();
        let Some(message) = MessageParser::default().parse(&*raw) else { return self.excerpt.clone() };
        self.words_in(&message)
    }

    /// A raw message's card and its `words_start`, parsed once.
    pub fn with_words(raw: &[u8]) -> Option<(Card, String)> {
        let raw = &*crate::smime::plain(raw);
        let message = MessageParser::default().parse(raw)?;
        let card = Card::from_parsed(raw, &message);
        let words = card.words_in(&message);
        Some((card, words))
    }

    /// `words_start`, from the message parsed already.
    fn words_in(&self, message: &mail_parser::Message<'_>) -> String {
        if self.all_plain() {
            return self.excerpt.clone();
        }
        start_of(&crate::reading::text_of(message).unwrap_or_default(), || message.body_html(0).map(|html| crate::reading::words_of(&html)))
    }

    /// Whether the message is all in plain text: its excerpt is its only reading.
    fn all_plain(&self) -> bool {
        self.headers.first("Content-Type").is_none_or(|v| v.trim().to_ascii_lowercase().starts_with("text/plain"))
    }
}

/// Below this many characters shown (web addresses and spaces aside), a text
/// version may be a stand-in for the HTML one.
const STUB: usize = 160;

/// The addresses a message is from or to beside its first sender: From, Sender,
/// Reply-To, To, Cc and Bcc, lowercase, each once, a thousand at most.
fn parties_of(message: &mail_parser::Message<'_>) -> Vec<String> {
    let first = message.from().and_then(|a| a.first()).and_then(|a| a.address()).map(str::to_ascii_lowercase);
    let mut out: Vec<String> = Vec::new();
    for list in [message.from(), message.sender(), message.reply_to(), message.to(), message.cc(), message.bcc()].into_iter().flatten() {
        for address in list.iter().filter_map(|a| a.address()).map(|a| a.trim().to_ascii_lowercase()).filter(|a| !a.is_empty()) {
            if out.len() == 1000 {
                return out;
            }
            if first.as_ref() != Some(&address) && !out.contains(&address) {
                out.push(address);
            }
        }
    }
    out
}

/// `Card::parties` from a message's headers alone (`head`, as
/// `mailcache::headers_of` gives them); None where the message itself may say
/// them, sealed in its body (S/MIME).
pub fn parties_in(head: &[u8]) -> Option<Vec<String>> {
    let message = mail_parser::MessageParser::default().parse_headers([head, b"\r\n\r\n"].concat().as_slice()).map(|m| m.into_owned())?;
    let sealed = message.content_type().is_some_and(|t| t.subtype().is_some_and(|s| s.to_ascii_lowercase().contains("pkcs7")));
    (!sealed).then(|| parties_of(&message))
}

/// The start of the text: the text version; when it is a stand-in that says
/// much less than the HTML version ("View this email in your browser", or
/// nothing but links), the HTML read as text after it, so that the code or
/// the link a site sent is read where it is.
fn excerpt_of(message: &mail_parser::Message<'_>) -> String {
    start_of(&message.body_text(0).unwrap_or_default(), || message.body_html(0).map(|html| mail_parser::decoders::html::html_to_text(&html)))
}

/// `excerpt_of`, from the message's `text` and the words of its HTML version
/// (`html`, read only when the text may be a stand-in).
fn start_of(text: &str, html: impl FnOnce() -> Option<String>) -> String {
    // Its start is enough to tell: a stand-in is short.
    let start: String = text.chars().take(EXCERPT_LIMIT).collect();
    let shown = crate::text::visible_len(&start);
    let html = (shown < STUB)
        .then(html)
        .flatten()
        .filter(|html| crate::text::visible_len(html) > 2 * shown.max(1));
    match html {
        Some(html) if shown == 0 => html.chars().take(EXCERPT_LIMIT).collect(),
        Some(html) => format!("{}\n\n{html}", text.trim_end()).chars().take(EXCERPT_LIMIT).collect(),
        None => start,
    }
}

/// An OpenPGP signature or encrypted payload: part of the message's protection, not something attached.
fn is_pgp_part(part: &mail_parser::MessagePart) -> bool {
    use mail_parser::MimeHeaders;
    part.content_type().is_some_and(|t| {
        let kind = format!("{}/{}", t.ctype(), t.subtype().unwrap_or("")).to_ascii_lowercase();
        matches!(kind.as_str(), "application/pgp-signature" | "application/pgp-encrypted" | "application/pgp-keys")
            || (kind == "application/octet-stream" && t.attribute("name").is_some_and(|n| n.eq_ignore_ascii_case("encrypted.asc")))
    })
}

/// An S/MIME message's own signature (`smime.p7s`): nothing attached either.
/// The spam filter's shape still counts it, as it learned it.
fn is_smime_signature(part: &mail_parser::MessagePart) -> bool {
    use mail_parser::MimeHeaders;
    part.content_type().is_some_and(|t| crate::reading::is_protection(&format!("{}/{}", t.ctype(), t.subtype().unwrap_or("")), part.attachment_name().unwrap_or("")))
}

/// What a message is made of, for the spam filter (`spam::features`): whether
/// it has a text version and an HTML version to read, and the name and type
/// of each of its other parts, attached or inline (an OpenPGP part is none).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shape {
    /// A text/plain part to read.
    pub text: bool,
    /// A text/html part to read.
    pub html: bool,
    /// Every other part: its file name ("" when it has none) and its MIME type, lowercase.
    pub parts: Vec<(String, String)>,
}

fn shape_of(message: &mail_parser::Message<'_>) -> Shape {
    use mail_parser::PartType;
    // mail-parser lends an HTML-only message's HTML as its text, and the reverse: the parts' own types say.
    let text = message.text_bodies().any(|p| matches!(p.body, PartType::Text(_)));
    let html = message.html_bodies().any(|p| matches!(p.body, PartType::Html(_)));
    let parts = message
        .attachments()
        .filter(|p| !is_pgp_part(p))
        .map(|p| {
            let kind = p.content_type().map_or_else(String::new, |t| format!("{}/{}", t.ctype(), t.subtype().unwrap_or("")).to_ascii_lowercase());
            (p.attachment_name().unwrap_or("").to_string(), kind)
        })
        .collect();
    Shape { text, html, parts }
}

fn is_list(headers: &RawHeaders) -> bool {
    let bulk = headers
        .first("Precedence")
        .is_some_and(|p| matches!(p.trim().to_ascii_lowercase().as_str(), "bulk" | "list"));
    bulk || headers.has("List-Id") || headers.has("List-Unsubscribe")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `smime.p7s` is the message's own signature; a document's signature,
    /// named after it, is a file sent with it.
    #[test]
    fn an_smime_signature_is_no_attachment() {
        let mail = |name: &str| {
            format!(
                "From: a@example.org\r\nSubject: Report\r\nMIME-Version: 1.0\r\nContent-Type: multipart/signed; protocol=\"application/pkcs7-signature\"; micalg=sha-256; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nHello.\r\n--b\r\nContent-Type: application/pkcs7-signature; name=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\r\nMIAGCSqGSIb3DQEHAqCAMIACAQExDzANBglghkgBZQMEAgEFADCABgkqhkiG9w0BBwEAAA==\r\n--b--\r\n"
            )
        };
        let card = |name: &str| Card::from_bytes(mail(name).as_bytes()).expect("read").attachments;
        assert!(card("smime.p7s").is_empty());
        assert_eq!(card("contract.pdf.p7s"), ["contract.pdf.p7s"]);
        let shown = |name: &str| crate::reading::read_bytes(mail(name).as_bytes()).expect("read").attachments.iter().filter(|a| !a.is_protection()).count();
        assert_eq!((shown("smime.p7s"), shown("contract.pdf.p7s")), (0, 1));
    }

    #[test]
    fn reads_a_simple_message() {
        let raw = b"From: \"Jane Doe\" <Jane@Example.org>\r\nSubject: =?UTF-8?Q?R=C3=A9union?=\r\nList-Id: <news.example.org>\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\r\nHello.\r\n";
        let card = Card::from_bytes(raw).unwrap();
        assert_eq!(card.sender(), "Jane Doe");
        assert_eq!(card.from_address.as_deref(), Some("jane@example.org"));
        assert_eq!(card.sender_domain(), Some("example.org"));
        assert_eq!(card.subject, "Réunion");
        assert!(card.is_list);
        assert!(card.date.is_some());
    }
}
