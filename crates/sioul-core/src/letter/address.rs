// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The address block (docs/letters.md, "The address block and its check"),
//! and the placeholders of a letter's words ("The body and the
//! placeholders").
//!
//! Typed lines are never reordered: Sioul trims them, drops empty ones, and
//! writes the last line as the format asks (in France, capitals without
//! accents or punctuation, as La Poste asks). An address in fields is set on
//! lines by the rules of the country it goes to, its country named last, in
//! capitals, when it leaves the sender's.

use super::format::Format;
use super::header::Recipient;

/// The last line as the format writes it.
fn last_line(line: &str, rule: &str) -> String {
    match rule {
        "plain-capitals" => {
            let plain: String = line.chars().map(|c| if c.is_alphanumeric() { crate::text::fold_char(c) } else { ' ' }).collect();
            plain.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
        }
        "capitals" => line.to_uppercase(),
        _ => line.to_string(),
    }
}

/// Lines trimmed, empty ones dropped.
fn lines_of(text: &str) -> Vec<String> {
    text.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect()
}

/// A recipient's block as it prints: the name, the attention line, then the
/// address's lines, the last as the format writes it.
pub fn recipient_lines(recipient: &Recipient, format: &Format) -> Vec<String> {
    let mut out = lines_of(&recipient.name);
    out.extend(lines_of(&recipient.attention));
    out.extend(lines_of(&recipient.address));
    typed(out, format)
}

/// Typed lines, the last as the format writes it.
pub fn typed(mut lines: Vec<String>, format: &Format) -> Vec<String> {
    lines.retain(|l| !l.trim().is_empty());
    if let Some(last) = lines.last_mut() {
        *last = last_line(last, &format.address.last_line);
    }
    lines
}

/// An address in fields set on lines by `format`'s rules (`city_line`): the
/// street's lines, the town's line, then the country's name in capitals, in
/// `language`, when `country` is not `home`'s.
pub fn from_fields(street: &[String], postcode: &str, city: &str, state: &str, country: &str, home: &str, language: &str, format: &Format) -> Vec<String> {
    let mut out: Vec<String> = street.iter().flat_map(|l| lines_of(l)).collect();
    let town = format.address.city_line.replace("{postcode}", postcode.trim()).replace("{city}", city.trim()).replace("{state}", state.trim());
    let town = town.split_whitespace().collect::<Vec<_>>().join(" ");
    let abroad = !country.trim().is_empty() && !country.trim().eq_ignore_ascii_case(home.trim());
    if !town.is_empty() {
        // The town's line is the last one at home, and keeps the format's rule abroad too.
        out.push(last_line(&town, &format.address.last_line));
    }
    if abroad {
        let name = crate::clients::country(country.trim()).map_or_else(|| country.trim().to_string(), |c| c.name(language).to_string());
        out.push(last_line(&name, "capitals"));
    }
    out
}

/// What the format's rules say of a block's lines: too many lines; the
/// lines longer than allowed, each with its number (from 1) and length.
pub fn rule_remarks(lines: &[String], format: &Format) -> (Option<usize>, Vec<(usize, usize)>) {
    let too_many = (format.address.max_lines > 0 && lines.len() > format.address.max_lines).then_some(lines.len());
    let long = lines.iter().enumerate().map(|(i, l)| (i + 1, l.chars().count())).filter(|(_, n)| format.address.max_chars > 0 && *n > format.address.max_chars).collect();
    (too_many, long)
}

/// The placeholders a letter knows, each with its value.
pub type Values = Vec<(&'static str, String)>;

/// `text` with its placeholders (`{to.name}`) replaced by their values. A
/// placeholder Sioul does not know stays as typed and is returned among the
/// unknown ones; `\{` is a brace. With `markdown`, the values are escaped so
/// that Markdown prints them as they are, and `\{` is left for Markdown,
/// which prints a brace.
pub fn fill(text: &str, values: &Values, markdown: bool, unknown: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1) == Some(&'{') {
            if markdown {
                out.push_str("\\{");
            } else {
                out.push('{');
            }
            i += 2;
            continue;
        }
        if c == '{'
            && let Some(len) = chars[i + 1..].iter().position(|c| *c == '}')
        {
            let name: String = chars[i + 1..i + 1 + len].iter().collect();
            let well_formed = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_');
            if well_formed {
                match values.iter().find(|(k, _)| *k == name) {
                    Some((_, value)) => {
                        if markdown {
                            for v in value.chars() {
                                if "\\`*_{}[]<>()#+-!|~".contains(v) {
                                    out.push('\\');
                                }
                                out.push(v);
                            }
                        } else {
                            out.push_str(value);
                        }
                    }
                    None => {
                        if !unknown.contains(&name) {
                            unknown.push(name.clone());
                        }
                        out.push('{');
                        out.push_str(&name);
                        out.push('}');
                    }
                }
                i += len + 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// The city of an address's last town line ("69003 LYON" → "Lyon"): the
/// words after a postcode, each with a capital first. Empty when none.
pub fn city_of(lines: &[String]) -> String {
    let Some(town) = lines.iter().rev().find(|l| l.split_whitespace().any(|w| w.len() >= 4 && w.chars().all(|c| c.is_ascii_digit()))) else {
        return String::new();
    };
    let words: Vec<&str> = town.split_whitespace().skip_while(|w| !w.chars().all(|c| c.is_ascii_digit())).skip(1).filter(|w| !w.eq_ignore_ascii_case("cedex") && !w.chars().all(|c| c.is_ascii_digit())).collect();
    words.iter().map(|w| title(w)).collect::<Vec<_>>().join(" ")
}

/// "SAINT-ETIENNE" → "Saint-Etienne"; a word in mixed case stays as typed.
fn title(word: &str) -> String {
    if word.chars().any(|c| c.is_lowercase()) {
        return word.to_string();
    }
    let mut out = String::new();
    let mut first = true;
    for c in word.chars() {
        if first {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        first = !c.is_alphabetic();
    }
    out
}
