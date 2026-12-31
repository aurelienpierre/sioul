// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What is never handed to an AI as it is (docs/ai.md, "Masking"): the
//! one-time code, password or sign-in link a message carries, IBANs, payment
//! card numbers and French social security numbers (NIR). Each number is
//! checked by its own rule (ISO 13616's mod 97, Luhn's, the NIR's key), so an
//! order number or a phone number stays as written. The window shows them all.
//!
//! One mask for every AI Sioul hands mail to: the agents of `sioul mcp`
//! (sioul-cli's `mcp::mask`, which uses this module) and the AI shield's
//! reading of a protected address (`shield::ai_prompt`): the shield needs a
//! message's tone, not its numbers (decided 26 November 2026).
//!
//! For the agents, each of the two parts is a protection of Settings ▸ AI
//! agents (`agents::Protection`, the owner's plan of 14 December 2026),
//! masked by default, which the person may open: one-time codes and
//! passwords (`Mask::codes`); account, card and social security numbers and
//! sign-in links (`Mask::numbers`). `message_as`, `text_as` and `json_as`
//! mask what the person keeps masked; `message`, `text` and `json` mask
//! everything, for every other AI and wherever the person's choice is not known.

use crate::codes::{self, CodeKind};
use crate::words::Words;
use serde_json::Value;

/// IBANs, card numbers and social security numbers hidden: the core's own,
/// which rules use too for what they copy from a message.
use crate::masking::{NIR, card_at, iban_at, nir_at};

const CODE: &str = "[code hidden]";
const LINK: &str = "[link hidden]";
const PASSWORD: &str = "[This message gives a password: its words stay in Sioul's window.]";

/// The masks' own marks, as an agent may give them back: a text holding one
/// is what the agent was shown, not what the person wrote.
const MARKS: &[&str] = &[CODE, LINK, NIR, "[This message gives a password", "[IBAN …", "[card …"];

/// The first of the masks' marks a text holds, if any.
pub fn mark_in(text: &str) -> Option<&'static str> {
    MARKS.iter().copied().find(|mark| text.contains(mark))
}

/// What is masked for an AI, part by part (Settings ▸ AI agents,
/// `agents::Access::mask`): `codes`, the one-time codes and passwords a
/// message carries; `numbers`, IBANs, card and social security numbers, a
/// bank account's number in its name, and the links that sign in, reset or
/// confirm. True is masked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mask {
    pub codes: bool,
    pub numbers: bool,
}

impl Mask {
    /// Everything masked: every AI but the person's agents, and wherever their choice is not known.
    pub const ALL: Mask = Mask { codes: true, numbers: true };
    /// Nothing masked: both protections opened.
    pub const NONE: Mask = Mask { codes: false, numbers: false };
}

/// A message's subject and text as an agent gets them, when it carries a
/// short-lived secret (`codes::detect_text`): every code hidden wherever it is
/// written, spaced or not; every link hidden, as good as the code (a reset,
/// a sign-in link, an address to confirm); a password's message kept whole
/// from the agent, as where the password sits is not known. Then the numbers
/// `text` hides. `words`: what the codes detector looks for, as the
/// configuration makes it (`Words::of`), so that a code it finds in the
/// window is hidden from the agent too. The subject is the one the window
/// shows, without the tags a filter on the way wrote before it
/// (`subject::shown`): every subject an agent reads comes through here.
pub fn message(words: &Words, subject: &str, body: &str) -> (String, String) {
    message_as(words, subject, body, Mask::ALL)
}

/// `message`, masking only what `mask` keeps (Settings ▸ AI agents): with
/// the codes open, no code is looked for and a password's message is given
/// as written; with the numbers open, no number is hidden, nor a link, even
/// in a message that carries a code (the code itself is hidden there all the
/// same, inside a link too, while the codes stay masked).
pub fn message_as(words: &Words, subject: &str, body: &str, mask: Mask) -> (String, String) {
    let subject = crate::subject::shown(words, subject);
    if !mask.codes {
        return (text_as(subject, mask), text_as(body, mask));
    }
    let found = secrets(words, subject, body);
    if found.kinds.is_empty() {
        return (text_as(subject, mask), text_as(body, mask));
    }
    // An IBAN, a card or a social security number is a number, never a code (its groups of four
    // digits look like codes beside "security code"): left to the numbers' own switch.
    let hide = |text: &str| {
        outside_numbers(text, |part| {
            // Links first: a code inside one goes with it.
            let part = if mask.numbers { hide_links(part) } else { part.to_string() };
            found.codes.iter().fold(part, |part, code| hide_code(&part, code))
        })
    };
    if found.kinds.contains(&CodeKind::Password) {
        let own = secrets(words, subject, "").kinds.contains(&CodeKind::Password);
        return (if own { PASSWORD.to_string() } else { text_as(&hide(subject), mask) }, PASSWORD.to_string());
    }
    (text_as(&hide(subject), mask), text_as(&hide(body), mask))
}

/// The stretches of a text that are numbers with a check of their own (an
/// IBAN by its mod 97, a social security number by its key, a card number by
/// Luhn's), as `text` finds them, each from its first character to past its
/// last: never codes, whatever a phrase near them says. A link is passed
/// over whole: what it holds goes with it.
fn number_spans(chars: &[char]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = link_end(chars, i) {
            i = end;
            continue;
        }
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
        if starts_word && let Some((end, _)) = iban_at(chars, i).or_else(|| nir_at(chars, i)).or_else(|| card_at(chars, i)) {
            spans.push((i, end));
            i = end;
            continue;
        }
        i += 1;
    }
    spans
}

/// `hide` applied to the stretches of a text between its numbers
/// (`number_spans`), the numbers kept as written for `text_as`.
fn outside_numbers(text: &str, hide: impl Fn(&str) -> String) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end) in number_spans(&chars) {
        out.push_str(&hide(&chars[from..start].iter().collect::<String>()));
        out.extend(&chars[start..end]);
        from = end;
    }
    out.push_str(&hide(&chars[from..].iter().collect::<String>()));
    out
}

/// The secrets one message carries, looked for once in its subject and all
/// its texts (its text, its HTML version, its headers' values, an
/// attachment's text, a draft beside the message it answers), so that each
/// of them is masked alike (`Carried::hide`): a code one of them says is
/// hidden in all, wherever it is written, even where that text alone would
/// not tell it. A text with tags has its own way (`Carried::html_as`).
pub struct Carried(Secrets, Words, String);

/// What a message's `subject` and `texts` carry, as `message` reads its text.
pub fn carried(words: &Words, subject: &str, texts: &[&str]) -> Carried {
    Carried(secrets(words, subject, &texts.join("\n")), words.clone(), subject.to_string())
}

impl Carried {
    /// One of the message's texts as an agent gets it: its links and codes
    /// hidden when the message carries a secret, all of it kept back for a
    /// password's message (where the password sits is not known), as
    /// `message` hides its text; then the numbers `text` hides.
    pub fn hide(&self, other: &str) -> String {
        self.hide_as(other, Mask::ALL)
    }

    /// `hide`, masking only what `mask` keeps (Settings ▸ AI agents), as
    /// `message_as` masks a message's text: with the codes open, no code
    /// is hidden and a password's message is given; with the numbers open,
    /// no number nor link. A number with a check of its own is never a code
    /// (`outside_numbers`).
    pub fn hide_as(&self, other: &str, mask: Mask) -> String {
        if !mask.codes || self.0.kinds.is_empty() {
            return text_as(other, mask);
        }
        if self.0.kinds.contains(&CodeKind::Password) {
            return PASSWORD.to_string();
        }
        let hidden = outside_numbers(other, |part| {
            let part = if mask.numbers { hide_links(part) } else { part.to_string() };
            self.0.codes.iter().fold(part, |part, code| hide_code(&part, code))
        });
        text_as(&hidden, mask)
    }
}

impl Carried {
    /// The message's HTML version, or an attachment written with tags, as an agent gets it. None
    /// while the codes are kept and the message carries any secret: tags cut a code in ways no
    /// search finds ("<td>4</td><td>8</td>…"); none either when a number is still read once the
    /// tags are out.
    pub fn html_as(&self, html: &str, mask: Mask) -> Option<String> {
        if mask.codes && !self.0.kinds.is_empty() {
            return None;
        }
        // Its words once the tags are out: as they stand, and with the digits of neighbouring cells
        // joined (« 4 », « 8 », « 2 »…). A code its text does not say may be there alone.
        let words = crate::reading::words_of(html);
        if mask.codes && [&words, &digits_joined(&words)].into_iter().any(|read| !secrets(&self.1, &self.2, read).kinds.is_empty()) {
            return None;
        }
        let hidden = self.hide_as(html, mask);
        let read = crate::reading::words_of(&hidden);
        if text_as(&read, mask) != read {
            return None;
        }
        // The numbers its tags cut in pieces; its links were looked at above, whole.
        let plain = read.split_whitespace().filter(|w| !w.contains("://") && !w.starts_with("www.")).collect::<Vec<_>>();
        let cut = [plain.join(" "), digits_joined(&plain.join(" ")), plain.concat()];
        (!mask.numbers || !cut.iter().any(|text| holds_a_number(text))).then_some(hidden)
    }
}

/// A text whose digits stand side by side, whatever blank was between them.
fn digits_joined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            blank.push(c);
            continue;
        }
        if !(c.is_ascii_digit() && out.ends_with(|b: char| b.is_ascii_digit())) {
            out.push_str(&blank);
        }
        blank.clear();
        out.push(c);
    }
    out
}

/// Whether a text says an IBAN, a card's or a social security's number.
fn holds_a_number(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    (0..chars.len()).any(|i| (i == 0 || !chars[i - 1].is_alphanumeric()) && (iban_at(&chars, i).is_some() || nir_at(&chars, i).is_some() || card_at(&chars, i).is_some()))
}

/// Another text of a message as an agent gets it (its HTML version, a
/// header's value, an attachment's text), masked with what its subject,
/// its text and this one carry (`Carried::hide`).
pub fn alongside(words: &Words, subject: &str, body: &str, other: &str) -> String {
    carried(words, subject, &[body, other]).hide(other)
}

/// `alongside`, masking only what `mask` keeps (Settings ▸ AI agents).
pub fn alongside_as(words: &Words, subject: &str, body: &str, other: &str, mask: Mask) -> String {
    carried(words, subject, &[body, other]).hide_as(other, mask)
}

/// What a message carries: the kinds of secret, and the codes themselves.
#[derive(Default)]
struct Secrets {
    kinds: Vec<CodeKind>,
    codes: Vec<String>,
}

/// Characters `codes::detect` is given at once to find a secret that is not
/// a code (it reads 6000), and how far two of these pieces overlap: more than
/// any of its phrases.
const PIECE: usize = 5000;
const OVERLAP: usize = 200;

/// Every secret of a message. `codes::detect_text` reads a text with its
/// line breaks (a label at a line's start counts: "Bring the cake\nCode:
/// 7319"), the first 6000 characters, the first phrase it knows and the code
/// beside it, and says one kind: so each number that could be a code is
/// asked about with the words around it, in a text where codes printed apart
/// ("4 8 2 9 1 3") are joined too; and the rest is read piece by piece with
/// every digit blanked, so that a password or a link further on is not
/// hidden behind a code. A piece cut inside a line never starts one (`piece_of`).
fn secrets(words: &Words, subject: &str, body: &str) -> Secrets {
    let mut chars: Vec<char> = format!("{subject}\n{body}").chars().collect();
    // The numbers with a check of their own are no codes: their digits are not looked at.
    for (start, end) in number_spans(&chars) {
        chars[start..end].iter_mut().filter(|c| c.is_ascii_digit()).for_each(|c| *c = '_');
    }
    let mut found = Secrets::default();
    let joined = squeezed(&chars);
    for text in [&chars, &joined] {
        for code in codes_in(words, text) {
            if !found.codes.contains(&code) {
                found.codes.push(code);
            }
        }
    }
    if !found.codes.is_empty() {
        found.kinds.push(CodeKind::Code);
    }
    let blank: Vec<char> = chars.iter().map(|c| if c.is_ascii_digit() { '_' } else { *c }).collect();
    let mut start = 0;
    loop {
        let end = (start + PIECE).min(blank.len());
        if let Some(kind) = codes::detect_text(&words.codes, &piece_of(&blank, start, end)).map(|s| s.kind)
            && !found.kinds.contains(&kind)
        {
            found.kinds.push(kind);
        }
        if end == blank.len() {
            break;
        }
        start = end - OVERLAP;
    }
    found
}

/// How far around a number `codes::detect` is asked about it: its phrases sit
/// up to 160 characters before a code, or 100 after it (codes.rs). A piece
/// that starts nearer is tried too, as `detect` reads only the first phrase
/// of a piece ("never share your code… your code: 482913").
const BEFORE: [usize; 4] = [250, 170, 90, 30];
const AFTER: usize = 170;

/// A stretch of a text as `codes::detect_text` is given it: cut inside a
/// line, it starts after "… ", so that a label the cut left at its start is
/// not taken for one at a line's start ("…at 10:30, bring your Password:
/// open Settings" is none, wherever the cut falls).
fn piece_of(chars: &[char], start: usize, end: usize) -> String {
    let text: String = chars[start..end].iter().collect();
    if start > 0 && !matches!(chars[start - 1], '\n' | '\r') { format!("… {text}") } else { text }
}

/// The codes a text holds, as `codes::detect_text` reads them.
fn codes_in(words: &Words, chars: &[char]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for at in (0..chars.len()).filter(|&i| could_be_code(chars, i)) {
        let end = (at + AFTER).min(chars.len());
        for before in BEFORE {
            let piece = piece_of(chars, at.saturating_sub(before), end);
            // The codes found already, hidden: the next one comes out.
            let mut piece = found.iter().fold(piece, |piece, code| hide_code(&piece, code));
            let mut new = false;
            for _ in 0..4 {
                let Some(code) = codes::detect_text(&words.codes, &piece).and_then(|s| s.code) else { break };
                piece = hide_code(&piece, &code);
                if !found.contains(&code) {
                    found.push(code);
                }
                new = true;
            }
            if new {
                break;
            }
        }
    }
    found
}

/// Whether a code could start here, as `codes::detect` takes one: four to
/// eight digits that are not a year, or three and three ("482 913"); or
/// capitals and digits as a code of letters and digits is printed ("F7G2K",
/// "AB12CD", "K7Q-2M9"), which the detector reads right after its phrase.
fn could_be_code(chars: &[char], at: usize) -> bool {
    if at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '+') {
        return false;
    }
    if mixed_at(chars, at) {
        return true;
    }
    if !chars[at].is_ascii_digit() {
        return false;
    }
    let run = chars[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    let digits: String = chars[at..at + run].iter().collect();
    match run {
        3 => chars.get(at + 3).is_some_and(|c| apart(*c)) && chars.get(at + 4..at + 7).is_some_and(|w| w.iter().all(char::is_ascii_digit)),
        4 => !digits.parse::<u32>().is_ok_and(|year| (1900..=2099).contains(&year)),
        5..=8 => true,
        _ => false,
    }
}

/// A token of a letters-and-digits code's shape starts here, as the detector
/// takes one (`codes`' mixed codes): five to ten capitals, digits and single
/// hyphens, two capitals and two digits at least, a word of its own.
fn mixed_at(chars: &[char], at: usize) -> bool {
    let run = chars[at..].iter().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || **c == '-').count();
    if chars.get(at + run).is_some_and(|c| c.is_alphanumeric()) {
        return false;
    }
    let token: String = chars[at..at + run].iter().collect::<String>().trim_end_matches('-').to_string();
    let letters = token.chars().filter(char::is_ascii_uppercase).count();
    let digits = token.chars().filter(char::is_ascii_digit).count();
    (5..=10).contains(&token.chars().count()) && letters >= 2 && digits >= 2 && !token.contains("--") && !token.starts_with('-')
}

/// What may stand between the characters of a code as it is printed: a
/// space of any width, a hyphen, a dot, or the line break or tab of a table
/// made text.
fn apart(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}' | '-' | '.' | '\n' | '\r' | '\t')
}

/// The text with short groups of digits joined when together they make four
/// to eight ("4 8 2 9 1 3", "48 29 13", "482 913"): a code printed in boxes,
/// or by a table turned into text, read as one. A longer series (a phone
/// number) stays as it is.
fn squeezed(chars: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() || (i > 0 && chars[i - 1].is_alphanumeric()) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // The groups from here, one separator between two.
        let (mut end, mut digits, mut groups, mut short) = (i, Vec::new(), 0, true);
        loop {
            let length = chars[end..].iter().take_while(|c| c.is_ascii_digit()).count();
            digits.extend_from_slice(&chars[end..end + length]);
            short &= length <= 3;
            groups += 1;
            end += length;
            if end + 1 < chars.len() && apart(chars[end]) && chars[end + 1].is_ascii_digit() {
                end += 1;
            } else {
                break;
            }
        }
        let alone = end == chars.len() || !chars[end].is_alphanumeric();
        if groups > 1 && short && alone && (4..=8).contains(&digits.len()) {
            out.extend(digits);
        } else {
            out.extend_from_slice(&chars[i..end]);
        }
        i = end;
    }
    out
}

/// Every place `code` is written, its characters next to each other or
/// apart ("482 913", "482-913", "4 8 2 9 1 3"), as a word of its own; and
/// for a code printed with letters before it ("G-482913"), its digits alone too.
fn hide_code(text: &str, code: &str) -> String {
    let digits = code.split_once('-').map(|(_, d)| d).filter(|d| d.len() >= 4 && d.chars().all(|c| c.is_ascii_digit()));
    let text = hide_code_as(text, code);
    digits.map_or(text.clone(), |digits| hide_code_as(&text, digits))
}

fn hide_code_as(text: &str, code: &str) -> String {
    let wanted: Vec<char> = code.chars().filter(|c| c.is_alphanumeric()).collect();
    let chars: Vec<char> = text.chars().collect();
    if wanted.is_empty() {
        return text.to_string();
    }
    // Where the code written from `start` ends, if it is.
    let ends_at = |start: usize| -> Option<usize> {
        let mut at = start;
        for (n, want) in wanted.iter().enumerate() {
            if n > 0 && at < chars.len() && apart(chars[at]) && chars.get(at + 1) == Some(want) {
                at += 1;
            }
            if chars.get(at) != Some(want) {
                return None;
            }
            at += 1;
        }
        (at == chars.len() || !chars[at].is_alphanumeric()).then_some(at)
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if (i == 0 || !chars[i - 1].is_alphanumeric()) && let Some(end) = ends_at(i) {
            out.push_str(CODE);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `text`, while `mask` keeps the numbers masked; as written once the
/// person opened them (Settings ▸ AI agents).
pub fn text_as(text: &str, mask: Mask) -> String {
    if mask.numbers { self::text(text) } else { text.to_string() }
}

/// `json`, while `mask` keeps the numbers masked; as it is once the person opened them.
pub fn json_as(value: Value, mask: Mask) -> Value {
    if mask.numbers { json(value) } else { value }
}

/// A text with its IBANs, card numbers and social security numbers hidden;
/// the last four characters of an IBAN or a card stay, to tell them apart.
pub fn text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
        if starts_word && let Some((end, hidden)) = bank_key_at(&chars, i) {
            out.push_str(&hidden);
            i = end;
            continue;
        }
        if let Some(end) = signing_link_at(&chars, i) {
            out.push_str(LINK);
            i = end;
            continue;
        }
        if starts_word && let Some((end, hidden)) = iban_at(&chars, i).or_else(|| nir_at(&chars, i)).or_else(|| card_at(&chars, i)) {
            out.push_str(&hidden);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// A bank line's or a hold's key (`bank:<account>/<id>`, `hold:<account>/<id>`,
/// alone or in a movement's address) whose account is an export's own name
/// for it: its whole number said by its last four (`bank::masked_name`), as
/// a card's name is. A declared account's key names its card instead, and
/// stays whole. Returns where the account's name ends (its `/`) and what replaces it.
fn bank_key_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    let head: String = chars.get(start..start + 5)?.iter().collect();
    if head != "bank:" && head != "hold:" {
        return None;
    }
    let from = start + 5;
    let slash = chars[from..].iter().take(60).position(|c| *c == '/')? + from;
    if slash == from || chars[from..slash].iter().any(|c| matches!(c, '\n' | '\r' | '"' | '<' | '>')) {
        return None;
    }
    let account: String = chars[from..slash].iter().collect();
    let masked = crate::bank::masked_name(&account);
    (masked != account).then(|| (slash, format!("{head}{masked}")))
}

/// Every text of an answer's data masked as `text` masks it: the data says
/// no more than the lines do.
pub fn json(value: Value) -> Value {
    match value {
        Value::String(s) => Value::String(text(&s)),
        Value::Array(items) => Value::Array(items.into_iter().map(json).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, value)| (key, json(value))).collect()),
        other => other,
    }
}

/// Every web address replaced: one with a scheme ("https://", "HTTPS://",
/// an app's own "name://"), one that starts with "www.", or a host and a path
/// ("bank.example/reset/…"), as a mail turned into text writes them.
fn hide_links(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if let Some(end) = link_end(&chars, i) {
            out.push_str(LINK);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Where the link that starts at `i` ends, if one does: its characters up to
/// a space or a bracket, a sentence's own stop left after it.
fn link_end(chars: &[char], i: usize) -> Option<usize> {
    // With its scheme written, it starts after any sign ("link=https://…"); a bare host only after
    // one that is no part of a name.
    let starts = i == 0 || !(chars[i - 1].is_alphanumeric() || (!schemed(&chars[i..]) && matches!(chars[i - 1], '+' | '-' | '.' | '_' | '/' | '@' | '%' | '=')));
    if !starts || !link_at(&chars[i..]) {
        return None;
    }
    // A bracket ends it, unless it closes inside it ("…/(S(4f…))/login?token=…").
    let stops = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '[' | ']' | '{' | '}');
    let mut end = i;
    let mut open = 0;
    while end < chars.len() && !stops(chars[end]) {
        match chars[end] {
            '(' if open == 0 && !closes(&chars[end..], stops) => break,
            '(' => open += 1,
            ')' if open == 0 => break,
            ')' => open -= 1,
            _ => {}
        }
        end += 1;
    }
    while end > i + 1 && matches!(chars[end - 1], '.' | ',' | ';' | ':' | '!' | '?') {
        end -= 1;
    }
    Some(end)
}

/// Whether the "(" that starts `rest` closes before the link does.
fn closes(rest: &[char], stops: impl Fn(char) -> bool) -> bool {
    let mut open = 0;
    for &c in rest.iter().take_while(|c| !stops(**c)) {
        match c {
            '(' => open += 1,
            ')' if open == 1 => return true,
            ')' => open -= 1,
            _ => {}
        }
    }
    false
}

/// A link that starts at `i` and opens something signed in, wherever it is
/// written (an order's "see your order" link, a meeting's link with its
/// password, a magic link): where it ends. Such a link is as good as a
/// password, in any message, whatever else it says (`carries_secret`).
fn signing_link_at(chars: &[char], i: usize) -> Option<usize> {
    let end = link_end(chars, i)?;
    let link: String = chars[i..end].iter().collect();
    carries_secret(&link).then_some(end)
}

/// The names of a link's parameters that hand a secret over, whatever their
/// value of eight characters or more: the key, the token, the signature, the
/// password. Compared lowercase, "_", "-" and "." aside; a name ending in
/// "token" or "key" ("access_token", "apikey") or naming an authorisation
/// ("auth", "authcode", "authorization"; never "author") counts too.
const SECRET_NAMES: &[&str] = &["key", "token", "otp", "sig", "signature", "jwt", "pwd", "pass", "password", "passwd", "secret", "oobcode"];

/// Names of a code or a password that is short by nature: any value of four characters or more ("?pin=4821").
const SHORT_NAMES: &[&str] = &["otp", "pin", "pwd", "pass", "password", "passwd", "passcode", "onetimecode"];

/// Names that end in "code" and say a place, a thing or a price, never a one-time code.
const PLAIN_CODES: &[&str] = &["postcode", "postalcode", "zipcode", "countrycode", "areacode", "langcode", "productcode", "barcode", "qrcode", "promocode", "couponcode", "discountcode", "errorcode", "statuscode"];

/// Names that hand a secret over only with an opaque value (`opaque`): "?login=jdupont" is a name, "?login=9fK2…" signs in.
const OPAQUE_NAMES: &[&str] = &["login", "signin", "session", "sessionid", "sid", "ticket", "magic", "code", "state", "nonce", "hash"];

/// Words of a path that say a link signs in, resets or confirms: with an
/// opaque value beside them (`opaque`), the link carries what signs in.
const SIGNING_PATHS: &[&str] = &[
    "authenticate", "authentication", "auth", "login", "log-in", "signin", "sign-in", "sign_in", "magic", "magic-link", "magiclink", "sso", "verify", "verification", "confirm",
    "confirmation", "activate", "activation", "reset", "reset-password", "password", "passwordless", "token", "otp", "unlock",
];

/// Whether a link carries what signs in whoever opens it, without the
/// message saying so: a password before its host ("ftp://user:pass@host");
/// a parameter named for a key, a token, a signature or a password whose
/// value is eight characters or more ("…/authenticate?key=…", "…/j/123?pwd=…"),
/// or for a session or a login whose value is opaque, in its query, after its
/// "#", or in a link it wraps ("?url=https%3A…%3Ftoken%3D…"); a path word that
/// signs in, resets or confirms beside an opaque value ("…/login/magic/9fK2…");
/// or a token in its path alone (a JWT, or an opaque value of 32 characters
/// or more). A plain page ("…/login", "…/orders/1234", "?author=jean-dupont",
/// a campaign's "?utm_campaign=2026-11-weekly-digest", a tracking link's
/// "?upn=…") is none.
fn carries_secret(link: &str) -> bool {
    let lower = link.to_ascii_lowercase();
    // A link wrapped in another, itself wrapped: read down to the innermost.
    let mut decoded = percent_decoded(&lower);
    for _ in 0..3 {
        let once_more = percent_decoded(&decoded);
        if once_more == decoded {
            break;
        }
        decoded = once_more;
    }
    // A password before the host.
    let after_scheme = |text: &str| text.split_once("://").map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or("").to_string());
    if after_scheme(&lower).is_some_and(|authority| authority.split_once('@').is_some_and(|(user, _)| user.contains(':'))) {
        return true;
    }
    // Every parameter, of the link and of any link it wraps.
    let mut values = Vec::new();
    for param in decoded.split(['?', '&', '#']).skip(1).map(|p| p.trim_start_matches("amp;")) {
        let Some((name, value)) = param.split_once('=') else { continue };
        let name: String = name.chars().filter(|c| !matches!(c, '_' | '-' | '.')).collect();
        let authorises = (name.starts_with("auth") && !name.starts_with("author")) || name == "authorization";
        let strong = SECRET_NAMES.contains(&name.as_str()) || name.ends_with("token") || name.ends_with("key") || authorises || name.contains("signature");
        let length = value.chars().count();
        // "?code=482913", "?verification_code=…" is what a message's one-time code is; "?code=summer" or a parcel's long number is none.
        let one_time = name.ends_with("code") && !PLAIN_CODES.contains(&name.as_str()) && (4..=8).contains(&length) && value.chars().all(|c| c.is_ascii_digit());
        if (strong && length >= 8) || (SHORT_NAMES.contains(&name.as_str()) && length >= 4) || one_time || (OPAQUE_NAMES.contains(&name.as_str()) && opaque(value)) {
            return true;
        }
        // A campaign's or a tracking link's own words are no token.
        if !name.starts_with("utm") {
            values.push(value.to_string());
        }
    }
    // The path after its host.
    let path = decoded.split(['?', '#']).next().unwrap_or("");
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let segments: Vec<&str> = path.split('/').skip(1).filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| jwt(s) || (opaque(s) && s.chars().count() >= 32)) {
        return true;
    }
    let signing = segments.iter().any(|s| SIGNING_PATHS.contains(s));
    signing && segments.iter().map(|s| s.to_string()).chain(values).any(|v| opaque(&v))
}

/// A link's "%XX" read once ("%3D" is "="), so that a link it wraps is read too.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A value no person types: twenty characters or more of letters, digits,
/// "-", "_", "." and "%", with a run of eight or more that mixes letters and
/// digits ("9fK2a8Lm", never "2026-11-weekly-digest", whose parts are words and a date);
/// or twenty digits or more, longer than any order's or parcel's number.
fn opaque(value: &str) -> bool {
    if value.len() >= 20 && value.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let mixed = value.split(['-', '_', '.', '%']).any(|run| run.chars().count() >= 8 && run.chars().all(|c| c.is_ascii_alphanumeric()) && run.chars().any(|c| c.is_ascii_digit()) && run.chars().any(|c| c.is_ascii_alphabetic()));
    value.chars().count() >= 20 && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '%' | '.')) && mixed
}

/// A JSON Web Token: three parts of base64url joined by dots, the first a JSON object's ("eyJ").
fn jwt(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3 && parts[0].starts_with("eyj") && parts.iter().all(|p| p.len() >= 4 && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
}

/// Whether a scheme starts the text: a letter, then letters, digits, "+", "-" or ".", then "://".
fn schemed(rest: &[char]) -> bool {
    let scheme = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')).count();
    rest.first().is_some_and(char::is_ascii_alphabetic) && rest.get(scheme..scheme + 3) == Some(&[':', '/', '/'][..])
}

/// Whether a link starts the text.
fn link_at(rest: &[char]) -> bool {
    let lower: String = rest.iter().take(4).map(char::to_ascii_lowercase).collect();
    if lower == "www." {
        return true;
    }
    if !rest.first().is_some_and(char::is_ascii_alphanumeric) {
        return false;
    }
    if schemed(rest) {
        return true;
    }
    // A host and a path: names and dots, a top-level name of letters, then "/".
    let host: String = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.')).collect();
    let top = host.rsplit('.').next().unwrap_or("");
    rest.get(host.chars().count()) == Some(&'/') && host.contains('.') && top.len() >= 2 && top.chars().all(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each protection of Settings ▸ AI agents opens its own part alone
    /// (`agents::Protection::Codes`, `agents::Protection::Numbers`): masked
    /// by default, a code, a link that signs in and an IBAN are each given
    /// once their own switch is on, and only then.
    #[test]
    fn an_iban_beside_a_code_is_a_number_never_codes() {
        // CI run 49359678508: with the numbers open and the codes masked, an IBAN's groups of four
        // digits came out as codes ("FR76 [code hidden] [code hidden] …"), beside "security code".
        let words = Words::of(&crate::config::Config::default());
        let body = "Your security code is: 482 913.\nRefunds go to FR76 3000 6000 0112 3456 7890 189.";
        let all = message(&words, "Your security code", body).1;
        assert!(all.contains("[IBAN …0189]") && all.contains(CODE) && !all.contains("482 913"), "the IBAN said by its last four, the code hidden: {all}");
        let numbers = message_as(&words, "Your security code", body, Mask { codes: true, numbers: false }).1;
        assert!(numbers.contains("FR76 3000 6000 0112 3456 7890 189") && !numbers.contains("482 913"), "the IBAN as written, the code hidden: {numbers}");
    }

    /// A short code or password in a link, a link wrapped twice, a long
    /// token of digits alone; what only looks like one stays.
    #[test]
    fn a_link_s_short_code_its_wrapped_link_and_its_long_number_are_secrets() {
        for secret in [
            "https://door.example/open?pin=4821",
            "https://shop.example/in?otp=48213",
            "https://shop.example/in?code=482913",
            "https://meet.example/j/123?pwd=abc12",
            "https://a.example/r?u=https%253A%252F%252Fb.example%252Fin%253Ftoken%253D9fK2aQ7xZ1",
            "https://shop.example/in?session=123456789012345678901234",
            "https://shop.example/confirm/12345678901234567890",
            "https://shop.example/in?verification_code=482913",
        ] {
            assert!(carries_secret(secret), "{secret}");
        }
        for plain in ["https://shop.example/sale?code=summer", "https://shop.example/near?postcode=69003", "https://post.example/track?code=6123456789012", "https://shop.example/orders/1234", "https://shop.example/p?pin=1", "https://shop.example/confirm/1234", "https://a.example/r?u=https%3A%2F%2Fb.example%2Fnews"] {
            assert!(!carries_secret(plain), "{plain}");
        }
    }

    /// A link with brackets of its own is one link, and one written after a sign starts there; the
    /// bracket around a link stays the sentence's.
    #[test]
    fn a_link_is_hidden_whole_whatever_stands_in_it_or_before_it() {
        let hidden = |text: &str| hide_links(text);
        assert_eq!(hidden("see https://portal.example/(S(lit3))/login?token=9fK2aQ7xZ1bV8cN3 now"), format!("see {LINK} now"));
        assert_eq!(hidden("(see https://a.example/x)"), format!("(see {LINK})"));
        assert_eq!(hidden("link=https://bank.example/login?token=9fK2aQ7xZ1"), format!("link={LINK}"));
        assert_eq!(hidden("https://a.example/x(open"), format!("{LINK}(open"));
        let words = Words::of(&crate::config::Config::default());
        for secret in ["https://portal.example/(S(lit3))/login?token=9fK2aQ7xZ1bV8cN3", "link=https://bank.example/login?token=9fK2aQ7xZ1"] {
            let said = message(&words, "Hello", secret).1;
            assert!(!said.contains("9fK2"), "{said}");
        }
    }

    #[test]
    fn each_protection_opens_its_own_part_alone() {
        let words = Words::of(&crate::config::Config::default());
        let body = "Your security code is: 482 913.\nIt is valid for 10 minutes, or open https://bank.example/login?token=9fK2aQ7xZ1bV8cN3 now.\nRefunds go to FR76 3000 6000 0112 3456 7890 189.";
        let all = message(&words, "Your security code", body).1;
        assert!(!all.contains("482 913") && !all.contains("482913") && !all.contains("FR76 3000") && !all.contains("token="), "{all}");
        assert_eq!(message_as(&words, "Your security code", body, Mask::ALL), message(&words, "Your security code", body), "ALL is what every other AI gets");
        let codes = message_as(&words, "Your security code", body, Mask { codes: false, numbers: true }).1;
        assert!(codes.contains("482 913") && !codes.contains("FR76 3000") && codes.contains(LINK) && !codes.contains("token="), "codes open, numbers and links masked: {codes}");
        let numbers = message_as(&words, "Your security code", body, Mask { codes: true, numbers: false }).1;
        assert!(!numbers.contains("482 913") && numbers.contains("FR76 3000") && numbers.contains("https://bank.example/login?token="), "numbers and links open, the code masked: {numbers}");
        assert_eq!(message_as(&words, "Your security code", body, Mask::NONE).1, body, "both open: as written");
        // A password's message: withheld while the codes are masked, given once they are open.
        let password = "Hello\nPassword: Lune-Rouge-58";
        assert_eq!(message(&words, "", password).1, PASSWORD);
        assert_eq!(message_as(&words, "", password, Mask { codes: false, numbers: true }).1, password);
        // Numbers alone, and data.
        assert_eq!(text_as("IBAN FR76 3000 6000 0112 3456 7890 189", Mask::ALL), "IBAN [IBAN …0189]");
        assert_eq!(text_as("IBAN FR76 3000 6000 0112 3456 7890 189", Mask { codes: true, numbers: false }), "IBAN FR76 3000 6000 0112 3456 7890 189");
        let data = serde_json::json!({ "card": "4111 1111 1111 1111" });
        assert_eq!(json_as(data.clone(), Mask::ALL)["card"], "[card …1111]");
        assert_eq!(json_as(data.clone(), Mask::NONE), data);
    }
}

// Apart from the module's other tests: a message's other texts.
#[cfg(test)]
mod carried_tests {
    use super::*;

    /// Another text of a message (its HTML, a header's value) hides the code
    /// its text says, even inside tags where it alone would not tell it, and
    /// the links beside it; a password's message is kept whole there too; an
    /// ordinary message's other text keeps its links, its numbers hidden.
    #[test]
    fn another_text_of_a_message_hides_what_its_text_says() {
        let words = Words::builtin_ref();
        let html = "<p>Your code:</p><table><tr><td><b>482913</b></td></tr></table><a href=\"https://bank.example/login?c=482913\">Sign in</a>";
        let masked = alongside(words, "Your security code", "Your security code is: 482913.", html);
        assert!(!masked.contains("482913") && masked.contains(CODE), "{masked}");
        assert!(!masked.contains("bank.example/login"), "{masked}");
        assert_eq!(alongside(words, "Your temporary password", "Your temporary password is Xy7-kd2.", "<p>Xy7-kd2</p>"), PASSWORD);
        let plain = "<a href=\"https://shop.example/order/77\">Your order</a> FR76 3000 6000 0112 3456 7890 189";
        let kept = alongside(words, "Your order", "It ships tomorrow.", plain);
        assert!(kept.contains("https://shop.example/order/77") && !kept.contains("0112 3456"), "{kept}");
    }

    /// A page is given whole or not at all: never when its tags cut a code its text does not say,
    /// nor a number; given when it only shows a link with a dated sentence after it.
    #[test]
    fn a_page_is_given_only_when_its_tags_hide_nothing() {
        let words = Words::builtin_ref();
        let long = "Open this message in a program that shows HTML to read it whole. ".repeat(5);
        let page = |subject: &str, html: &str| carried(words, subject, &[&long, html]).html_as(html, Mask::ALL);
        let cells: String = "482913".chars().map(|c| format!("<td>{c}</td>")).collect();
        assert_eq!(page("Signing in", &format!("<p>Your security code is</p><table><tr>{cells}</tr></table>")), None);
        assert_eq!(page("Signing in", "<p>Your security code is <b>482</b><b>913</b></p>"), None);
        assert_eq!(page("Your account", "<p>Pay to</p><table><tr><td>FR76</td><td>3000</td><td>6000</td><td>0112</td><td>3456</td><td>7890</td><td>189</td></tr></table>"), None);
        let news = "<p><a href=\"https://news.example/article\">https://news.example/article</a></p><p>Published 31 December 2026 by the team</p>";
        assert_eq!(page("News of the week", news).as_deref(), Some(news));
    }

    /// Another text of a message follows the person's protections as its
    /// text does (Settings ▸ AI agents, merged 15 December 2026): the codes
    /// opened, the code in its HTML is given; the numbers opened, its IBAN
    /// and its links are, the code still hidden.
    #[test]
    fn another_text_follows_each_protection() {
        let words = Words::builtin_ref();
        let html = "<p>Your code:</p><b>482913</b> <a href=\"https://bank.example/login?c=482913\">Sign in</a> FR76 3000 6000 0112 3456 7890 189";
        let body = "Your security code is: 482913.";
        assert_eq!(alongside_as(words, "Your security code", body, html, Mask::ALL), alongside(words, "Your security code", body, html));
        let codes = alongside_as(words, "Your security code", body, html, Mask { codes: false, numbers: true });
        assert!(codes.contains("482913") && !codes.contains("0112 3456"), "{codes}");
        let numbers = alongside_as(words, "Your security code", body, html, Mask { codes: true, numbers: false });
        assert!(numbers.contains("FR76 3000 6000 0112 3456 7890 189") && numbers.contains(CODE) && !numbers.contains(">482913<"), "{numbers}");
        assert_eq!(alongside_as(words, "Your temporary password", "Your temporary password is Xy7-kd2.", "<p>Xy7-kd2</p>", Mask { codes: false, numbers: true }), "<p>Xy7-kd2</p>");
    }
}
