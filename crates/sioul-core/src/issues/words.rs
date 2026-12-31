// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an issue may hold of what was said to Sioul.
//!
//! - **Kept** (`kept`, `request`): the server's words as they came, on one
//!   line, without a secret: the account's own by its value, in each form a
//!   server or a library may repeat it, then whatever has a secret's shape
//!   (`extensions::state::scrub`). No address keeps its query.
//! - **For others** (`for_others`): the same words as anyone may read them,
//!   cleared as the crash log's are (`crashlog::Scrubber`): no address, no
//!   link, no path, no long number, nothing between quotes, but the names
//!   of iCalendar, vCard and HTTP, which say what a server refuses
//!   (`You supplied "UID"`). An issue's id is made from them.

use base64::Engine;

/// The most characters of a server's words, and of another answer kept beside them.
pub const MOST: usize = 500;
pub const SAMPLE: usize = 200;

/// What stands where a secret was.
const HIDDEN: &str = "[hidden]";

/// `text` on one line, `most` characters at most, without the marks that
/// turn the direction of a text: it can neither break the line it is shown
/// on nor pass for another.
pub fn one_line(text: &str, most: usize) -> String {
    let turns = |c: char| matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let flat = text.replace(turns, "").split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= most {
        return flat;
    }
    flat.chars().take(most.saturating_sub(1)).chain(['…']).collect()
}

/// `text` as an issue keeps it: no secret, one line, `most` characters.
pub fn kept(text: &str, secrets: &[String], most: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    // Before the cut, so that half a secret never stays; what a server says past this is not read.
    let whole = one_line(text, 16 << 10);
    one_line(&crate::extensions::state::scrub(&secrets_out(&whole, secrets)), most)
}

/// Each of `secrets` taken out of `text`: as it is, percent-encoded, in
/// base64 (alone, or after a login as `Basic` writes it), and escaped as JSON.
pub fn secrets_out(text: &str, secrets: &[String]) -> String {
    let mut forms: Vec<String> = Vec::new();
    for secret in secrets.iter().filter(|s| !s.is_empty()) {
        forms.push(secret.clone());
        forms.push(percent(secret));
        forms.push(serde_json::to_string(secret).unwrap_or_default().trim_matches('"').to_string());
        // Three places a byte may have in a group of base64: what is certain of each.
        for skipped in 0..3_usize {
            let padded = [vec![0; skipped], secret.as_bytes().to_vec()].concat();
            for engine in [&base64::engine::general_purpose::STANDARD_NO_PAD, &base64::engine::general_purpose::URL_SAFE_NO_PAD] {
                let coded = engine.encode(&padded);
                let from = [0, 2, 3][skipped];
                let to = coded.len() - usize::from(padded.len() % 3 != 0);
                forms.push(coded.get(from..to).unwrap_or_default().to_string());
            }
        }
    }
    // The longest first; one of a letter or two is in every word.
    forms.retain(|f| f.chars().count() >= 4);
    forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
    forms.dedup();
    forms.iter().fold(text.to_string(), |text, form| text.replace(form.as_str(), HIDDEN))
}

fn percent(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            out += &format!("%{b:02X}");
        }
        out
    })
}

/// A request as an issue keeps it: its method and its address, without the
/// address's user, query and fragment, a part of its path that looks like a
/// key hidden.
pub fn request(said: &str, secrets: &[String]) -> String {
    let said = secrets_out(&one_line(said, 2000), secrets);
    let (method, address) = said.split_once(' ').unwrap_or(("", &said));
    let address = address.split(['?', '#']).next().unwrap_or_default();
    let address = match address.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.find('/').map_or((rest, ""), |at| rest.split_at(at));
            let host = host.rsplit('@').next().unwrap_or_default();
            format!("{scheme}://{host}{}", path.split('/').map(segment).collect::<Vec<_>>().join("/"))
        }
        None => address.split('/').map(segment).collect::<Vec<_>>().join("/"),
    };
    one_line(&format!("{method} {address}"), 300)
}

/// A part of a path: hidden when it holds a run of twenty letters and digits
/// or more, both (the key of a calendar's private address); a UUID is not one.
fn segment(part: &str) -> &str {
    let key = part.split(|c: char| !c.is_ascii_alphanumeric()).any(|run| run.len() >= 20 && run.bytes().any(|b| b.is_ascii_digit()) && run.bytes().any(|b| b.is_ascii_alphabetic()));
    if key || part.starts_with("private-") { HIDDEN } else { part }
}

/// A server's name and port, whatever address it came in.
pub fn host(said: &str) -> String {
    let said = said.split_once("://").map_or(said, |(_, rest)| rest);
    let said = said.split(['/', '?', '#', ' ']).next().unwrap_or_default();
    one_line(said.rsplit('@').next().unwrap_or_default(), 200)
}

/// Whether an address of what an issue touches names nothing of the
/// person's: Sioul's own address of an item, never a file's path.
pub fn names_nothing(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("sioul:") else { return false };
    let Some((kind, id)) = rest.split_once('/') else { return false };
    !matches!(kind, "note" | "paper" | "letter" | "file" | "contact" | "mail") && !id.contains(['/', '@', ' ', '%'])
}

/// `text` as anyone may read it, `hidden` (a login, a server's name) taken out of it.
pub fn for_others(text: &str, hidden: &[&str]) -> String {
    cleared(text, hidden, crate::crashlog::Scrubber::line)
}

/// `for_others`, each file's place gone whole, a name with spaces too.
pub fn unplaced(text: &str) -> String {
    cleared(text, &[], crate::crashlog::Scrubber::line_unplaced)
}

fn cleared(text: &str, hidden: &[&str], line: impl Fn(&crate::crashlog::Scrubber, &str) -> String) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut said = text.to_string();
    let mut hidden: Vec<&str> = hidden.iter().copied().filter(|h| !h.is_empty()).collect();
    hidden.sort_by_key(|h| std::cmp::Reverse(h.len()));
    for word in hidden {
        said = without(&said, word);
    }
    let guarded = protocol_words(&said);
    let cleared = line(&crate::crashlog::log_scrubber(), &guarded);
    cleared.replace(OPENS, "\"").replace(CLOSES, "\"")
}

/// Two characters of no alphabet, in place of the quotes around a protocol's word.
const OPENS: char = '\u{E000}';
const CLOSES: char = '\u{E001}';

/// `word` out of `text`, whatever its case (of the letters every name of a server has).
fn without(text: &str, word: &str) -> String {
    let (lower, word) = (text.to_ascii_lowercase(), word.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&word) {
        out.push_str(&text[at..at + found]);
        out.push('…');
        at += found + word.len();
    }
    out + &text[at..]
}

/// The quotes around a name of iCalendar, vCard or HTTP set aside: what lies
/// between them is a rule's word, never the person's.
fn protocol_words(text: &str) -> String {
    let text = text.replace([OPENS, CLOSES], " ");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find(['"', '\'']) {
        let quote = &rest[at..=at];
        let after = &rest[at + 1..];
        let word: &str = after.split(quote).next().unwrap_or_default();
        out.push_str(&rest[..at]);
        if after.len() > word.len() && of_a_protocol(word) {
            out.push(OPENS);
            out.push_str(word);
            out.push(CLOSES);
            rest = &after[word.len() + 1..];
        } else {
            out.push_str(quote);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// The names a server may quote when it refuses an item or a request.
fn of_a_protocol(word: &str) -> bool {
    const NAMES: [&str; 91] = [
        // iCalendar: its parts, its properties, its parameters and their values.
        "VCALENDAR", "VEVENT", "VTODO", "VJOURNAL", "VFREEBUSY", "VTIMEZONE", "VALARM", "STANDARD", "DAYLIGHT", "UID", "DTSTAMP", "DTSTART", "DTEND", "DURATION", "DUE", "COMPLETED", "CREATED", "LAST-MODIFIED", "SEQUENCE", "STATUS", "SUMMARY", "DESCRIPTION", "LOCATION", "GEO",
        "CLASS", "TRANSP", "PRIORITY", "PERCENT-COMPLETE", "RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID", "ORGANIZER", "ATTENDEE", "ATTACH", "CATEGORIES", "RELATED-TO", "CONTACT", "URL", "TRIGGER", "ACTION", "REPEAT", "TZID", "TZOFFSETFROM", "TZOFFSETTO", "TZNAME", "TZURL",
        "PRODID", "VERSION", "METHOD", "CALSCALE", "VALUE", "TEXT", "DATE", "DATE-TIME", "BINARY", "INTEGER", "BOOLEAN", "URI", "CONFERENCE", "IMAGE", "COLOR",
        // vCard.
        "VCARD", "FN", "N", "NICKNAME", "PHOTO", "BDAY", "ANNIVERSARY", "GENDER", "ADR", "TEL", "EMAIL", "IMPP", "LANG", "TZ", "TITLE", "ROLE", "LOGO", "ORG", "MEMBER", "RELATED", "NOTE", "SOUND", "KEY", "REV",
        // HTTP and WebDAV.
        "PUT", "PROPFIND", "REPORT", "PROPPATCH",
    ];
    // As a protocol writes them: in capitals. `Note` between quotes may be a title.
    NAMES.contains(&word) || (word.len() <= 40 && word.strip_prefix("X-SIOUL-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_uppercase() || b == b'-')))
}

/// `text` as two devices say it alike: small letters, single spaces, each
/// run of digits one `#`, a long word of letters and digits (a request's
/// number, new at each answer) one `#` too, 120 characters.
pub fn norm(text: &str) -> String {
    let mut out = String::new();
    let small = one_line(text, 4000).to_lowercase();
    let in_word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    let mut folded = String::new();
    for word in small.split_inclusive(|c| !in_word(c)) {
        let bare = word.trim_end_matches(|c| !in_word(c));
        if bare.chars().count() >= 8 && bare.contains(|c: char| c.is_ascii_digit()) && bare.contains(char::is_alphabetic) {
            folded.push('#');
            folded.push_str(&word[bare.len()..]);
        } else {
            folded.push_str(word);
        }
    }
    for c in folded.chars() {
        let c = if c.is_ascii_digit() { '#' } else { c };
        if c == '#' && out.ends_with('#') {
            continue;
        }
        out.push(c);
    }
    out.chars().take(120).collect()
}
