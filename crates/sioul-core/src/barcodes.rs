// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a barcode or a QR code says for a supply (docs/supplies.md, "Codes"):
//! the text a decoder read (ZXing-C++ in the window, `cpp/codereader.cpp`)
//! made into what it can fill, with no network.
//!
//! - **EAN-13, EAN-8, UPC-A, UPC-E**: a GTIN and nothing else. Codes a shop
//!   or a country makes itself (prefixes 02 and 20–29: goods by weight, a
//!   shop's own labels) name nothing outside that shop: kept, never looked
//!   up. 978 and 979 are books (ISBN).
//! - **GS1-128, GS1 DataMatrix, GS1 DataBar Expanded**: application
//!   identifiers, read in their human form, `(01)…(17)…(10)…`: the GTIN
//!   (01, or 02 for a case's contents), the expiry (17 use by, 15 best
//!   before, 7003), the batch (10), the count (37, 30), the net weight in
//!   kilograms (3100–3105).
//! - **GS1 Digital Link**: a web address carrying the same identifiers,
//!   `https://<any domain>/01/<gtin>/10/<batch>?17=<yymmdd>`; read from the
//!   address alone.
//! - **Any other QR code**: a web address (a link for the product) or a text
//!   (a note).
//! - **A GS1 code read as it is** (`read`): ZXing writes a GS1 code's human form
//!   only when every field passes GS1's syntax dictionary; a medicine's Data
//!   Matrix with a field it refuses (a serial longer than its 20 characters,
//!   a field it does not know) came as the content itself, escaped, and filled
//!   no expiry (a trial of 5 December 2026). The content as read (`raw`, the
//!   group separator 0x1D between fields, or ZXing's `<GS>`, a symbology prefix
//!   such as `]d2` before it) is then read by GS1's own rule: each identifier's
//!   length from its first two digits, the fields of a predefined length
//!   (01, 17, 11–19, 20, 31nn–36nn, 41n…) without a separator, the others up
//!   to the next separator. A code that does not say it holds GS1 data is read
//!   so only when it is a Data Matrix starting with a GTIN (01 and 14 digits,
//!   its check digit right): a French medicine box printed without its FNC1.
//!
//! Sources, read 4 December 2026: the GS1 syntax dictionary
//! (github.com/gs1/gs1-syntax-dictionary, c63d8a1), GS1 Digital Link URI
//! Syntax 1.7.0 (ref.gs1.org/standards/digital-link/uri-syntax/).

use crate::supplies::Qty;
use serde::Serialize;

/// The kind of code read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A product's EAN or UPC, alone.
    #[default]
    Product,
    /// A GS1 code: identifiers beside the GTIN (expiry, batch, count…).
    Gs1,
    /// A code a shop made itself (02, 20–29): the product's own code, never looked up.
    Shop,
    /// A book's EAN (978, 979).
    Book,
    /// A web address.
    Link,
    /// A text.
    Text,
}

/// What a code says, as a supply's fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub kind: Kind,
    /// The GTIN as printed (8, 12, 13 or 14 digits); "" none.
    pub gtin: String,
    /// The expiry or best-before day, "2027-01-31".
    pub expiry: String,
    /// The expiry is a best-before day (AI 15), not a use-by.
    pub best_before: bool,
    /// The batch or lot.
    pub batch: String,
    /// How many items (AI 37 or 30).
    pub count: Option<Qty>,
    /// The code said a count that does not read as one.
    pub count_unread: bool,
    /// The net weight in kilograms (AI 310n).
    pub kilograms: Option<Qty>,
    /// A web address (a QR code's, a Digital Link's own).
    pub link: String,
    /// A QR code's text.
    pub text: String,
    /// The box's own serial number (AI 21), of a medicine's box alone
    /// (`is_medicine`): what tells two boxes of one lot apart, and a box read
    /// twice (`healthsupplies::box_of_serial`). "" for any other product, whose
    /// serial is read and left aside; never sent anywhere, never shown
    /// outside the health list of supplies.
    pub serial: String,
}

impl Reading {
    /// Whether a lookup may send its GTIN: a product's, never a shop's own
    /// code, a book's, nor a medicine's (`is_medicine`: what one takes is health
    /// data, never sent to a product base or a search).
    pub fn can_look_up(&self) -> bool {
        !self.gtin.is_empty() && matches!(self.kind, Kind::Product | Kind::Gs1) && !is_shop_code(&self.gtin) && !is_book(&self.gtin) && !is_medicine(&self.gtin)
    }
}

/// A GTIN as typed or read, its spaces and dashes taken out: 8, 12, 13 or 14
/// digits whose last is the check digit (GS1's modulo 10); none otherwise.
pub fn gtin(text: &str) -> Option<String> {
    let digits: String = text.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '\u{202f}' && *c != '\u{a0}').collect();
    if !matches!(digits.len(), 8 | 12 | 13 | 14) || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let values: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    let (body, check) = values.split_at(values.len() - 1);
    // From the right, the body's digits weigh 3, 1, 3, 1…
    let sum: u32 = body.iter().rev().enumerate().map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d }).sum();
    ((10 - sum % 10) % 10 == check[0]).then_some(digits)
}

/// The GTIN on 14 digits, zeros before it: how GS1 compares them.
pub fn gtin14(gtin: &str) -> String {
    format!("{gtin:0>14}")
}

/// Whether two GTINs name the same product (an EAN-13 and its GTIN-14 with a 0 before it).
pub fn same_gtin(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && gtin14(a) == gtin14(b)
}

/// A code a shop or a country makes itself: GTIN-13 prefixes 02 and 20–29
/// (a GTIN-8 starting with 0 or 2 likewise).
pub fn is_shop_code(gtin: &str) -> bool {
    let thirteen = gtin14(gtin);
    let thirteen = &thirteen[1..];
    if gtin.len() == 8 {
        return gtin.starts_with('0') || gtin.starts_with('2');
    }
    thirteen.starts_with("02") || thirteen.starts_with('2')
}

/// A book's EAN (978, 979: ISBN).
pub fn is_book(gtin: &str) -> bool {
    let thirteen = gtin14(gtin);
    thirteen[1..].starts_with("978") || thirteen[1..].starts_with("979")
}

/// What a decoder read, all it gives (`cpp/codereader.cpp`): `text` in its human
/// form, `raw` the content with GS1's separators, `symbology` its identifier
/// ("]d2"), `format`, `gs1`. As `reading`, then, when that found no GS1 fields,
/// the content read as GS1's element string (the module's "A GS1 code read as it is").
pub fn read(text: &str, raw: &str, symbology: &str, format: &str, gs1: bool, today: jiff::civil::Date) -> Reading {
    let first = reading(text, format, gs1, today);
    if matches!(first.kind, Kind::Gs1 | Kind::Product | Kind::Shop | Kind::Book) || first.kind == Kind::Link {
        return first;
    }
    let source = if raw.trim().is_empty() { text } else { raw };
    match element_string(source, symbology, format, gs1) {
        Some(pairs) => {
            let found = of_pairs(&pairs, today, String::new());
            if found.kind == Kind::Gs1 { found } else { first }
        }
        None => first,
    }
}

/// A French medicine's GTIN (its CIP13 code, prefix 3400): said as a
/// medicine's code, and never sent anywhere (`Reading::can_look_up`,
/// `sioul_sync::products::look_up`, a supply's « Chercher » and « Comparer »).
/// Typed with its spaces or read as a GTIN-14 alike. Once the medicines'
/// table is on the device, a code it knows counts too.
pub fn is_medicine(gtin: &str) -> bool {
    let digits: String = gtin.chars().filter(char::is_ascii_digit).collect();
    !digits.is_empty() && gtin14(&digits).get(1..).is_some_and(|thirteen| thirteen.starts_with("3400"))
}

/// The `(ai, value)` pairs of a GS1 element string as read (`read`): none when it
/// is not one (a code that does not say it holds GS1 data and is not a Data Matrix
/// starting with a GTIN, a character outside ASCII, an identifier that is no digits).
fn element_string(source: &str, symbology: &str, format: &str, flagged: bool) -> Option<Vec<(String, String)>> {
    const GS: char = '\u{1d}';
    let mut text = source.trim().replace("<GS>", "\u{1d}").replace("<FNC1>", "\u{1d}");
    let mut sure = flagged || matches!(symbology, "]d2" | "]C1" | "]e0" | "]Q3" | "]J1");
    for prefix in ["]d2", "]C1", "]e0", "]Q3", "]J1"] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.to_string();
            sure = true;
        }
    }
    let text = text.trim_start_matches(GS);
    if !text.is_ascii() || text.is_empty() {
        return None;
    }
    // Not flagged: only a Data Matrix (a French medicine box printed without its FNC1, the
    // one case seen) whose content starts with 01 and a GTIN of 14 plain digits. A QR code or a
    // Code 128 holding a number of 16 digits (a ticket, a reference) stays a text.
    let matrix = format.to_ascii_lowercase().replace(['-', ' ', '_'], "") == "datamatrix";
    if !sure && !(matrix && text.len() >= 16 && text.starts_with("01") && text[2..16].bytes().all(|b| b.is_ascii_digit()) && gtin(&text[2..16]).is_some()) {
        return None;
    }
    let mut pairs = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        rest = rest.trim_start_matches(GS);
        if rest.is_empty() {
            break;
        }
        let length = ai_length(rest)?;
        if rest.len() < length || !rest[..length].bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (ai, after) = rest.split_at(length);
        let end = match fixed_length(ai) {
            Some(n) => n.min(after.len()),
            None => after.find(GS).unwrap_or(after.len()),
        };
        pairs.push((ai.to_string(), after[..end].to_string()));
        rest = &after[end..];
    }
    (!pairs.is_empty()).then_some(pairs)
}

/// An identifier's length by its first two digits (GS1 General Specifications, 3.2).
fn ai_length(text: &str) -> Option<usize> {
    let two = text.get(..2)?;
    match two {
        "00" | "01" | "02" | "03" | "04" | "10" | "11" | "12" | "13" | "14" | "15" | "16" | "17" | "18" | "19" | "20" | "21" | "22" | "30" | "37" | "90" | "91" | "92" | "93" | "94" | "95" | "96" | "97" | "98" | "99" => Some(2),
        "23" | "24" | "25" | "40" | "41" | "42" => Some(3),
        "31" | "32" | "33" | "34" | "35" | "36" | "39" | "43" | "70" | "71" | "72" | "73" | "74" | "77" | "78" | "79" | "80" | "81" | "82" => Some(4),
        _ => None,
    }
}

/// A value's predefined length, whose field needs no separator after it (GS1
/// General Specifications, Figure 7.8.5-2); none: up to the next separator.
fn fixed_length(ai: &str) -> Option<usize> {
    match &ai[..2] {
        "00" => Some(18),
        "01" | "02" | "03" => Some(14),
        "04" => Some(16),
        "11" | "12" | "13" | "14" | "15" | "16" | "17" | "18" | "19" => Some(6),
        "20" => Some(2),
        "31" | "32" | "33" | "34" | "35" | "36" => Some(6),
        "41" => Some(13),
        _ => None,
    }
}

/// Whether a value read up to the end of a code typed in a field may have taken the fields after
/// it: a field drops the separator that ends a lot or a count. True when what follows its first
/// character, anywhere, could begin one: a known identifier and a value it may hold. `typed` is
/// the whole code: one that still shows its fields apart leaves no doubt.
pub fn may_run_on(typed: &str, value: &str) -> bool {
    let typed = typed.trim();
    if typed.starts_with('(') || typed.contains('\u{1d}') || typed.contains("<GS>") || typed.contains("<FNC1>") || typed.contains("://") {
        return false;
    }
    value.char_indices().skip(1).any(|(at, _)| {
        let rest = &value[at..];
        let Some((ai, after)) = ai_length(rest).and_then(|length| rest.split_at_checked(length)) else { return false };
        ai.bytes().all(|b| b.is_ascii_digit())
            && match fixed_length(ai) {
                Some(n) => after.get(..n).is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit())),
                None => !after.is_empty(),
            }
    })
}

/// What a decoder read: `text` in ZXing's human form (GS1 codes as
/// `(01)…(17)…`), `format` its name ("EAN-13", "QRCode", "DataMatrix"…),
/// `gs1` whether the symbol says it holds GS1 data. `today` decides the
/// century of a GS1 date.
pub fn reading(text: &str, format: &str, gs1: bool, today: jiff::civil::Date) -> Reading {
    let text = text.trim();
    let format = format.to_ascii_lowercase().replace(['-', ' ', '_'], "");
    let linear_product = ["ean13", "ean8", "upca", "upce", "isbn", "eanupc"].iter().any(|f| format == *f);
    if linear_product && let Some(code) = gtin(text) {
        return product(code);
    }
    if gs1 || text.starts_with("(01)") || text.starts_with("(02)") {
        let pairs = gs1_pairs(text);
        if !pairs.is_empty() {
            return of_pairs(&pairs, today, String::new());
        }
    }
    if text.starts_with("http://") || text.starts_with("https://") {
        if let Some(pairs) = digital_link(text) {
            return of_pairs(&pairs, today, text.to_string());
        }
        return Reading { kind: Kind::Link, link: text.to_string(), ..Reading::default() };
    }
    // A code of digits alone with a right check digit, from a format that holds anything (an ITF-14, a QR code of an EAN).
    if let Some(code) = gtin(text) {
        return product(code);
    }
    Reading { kind: Kind::Text, text: text.to_string(), ..Reading::default() }
}

fn product(code: String) -> Reading {
    let kind = if is_shop_code(&code) {
        Kind::Shop
    } else if is_book(&code) {
        Kind::Book
    } else {
        Kind::Product
    };
    Reading { kind, gtin: code, ..Reading::default() }
}

/// `(ai)value` pairs of a GS1 code's human form.
fn gs1_pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.strip_prefix('(') {
        let Some((ai, after)) = open.split_once(')') else { break };
        if ai.is_empty() || ai.len() > 4 || !ai.chars().all(|c| c.is_ascii_digit()) {
            break;
        }
        // A value runs to the next "(" that opens an identifier: digits, then ")".
        let opens = |i: usize| after[i + 1..].split_once(')').is_some_and(|(a, _)| !a.is_empty() && a.len() <= 4 && a.chars().all(|c| c.is_ascii_digit()));
        let end = after.char_indices().find(|(i, c)| *c == '(' && opens(*i)).map_or(after.len(), |(i, _)| i);
        out.push((ai.to_string(), after[..end].to_string()));
        rest = &after[end..];
    }
    out
}

/// The identifiers of a GS1 Digital Link address: the path's pairs from
/// the primary key (01) on, and its query's numeric keys; none when it is
/// no Digital Link (no `/01/` and 14 digits, or its short name `gtin`).
fn digital_link(address: &str) -> Option<Vec<(String, String)>> {
    let without_scheme = address.split_once("://")?.1;
    let (path_query, _) = without_scheme.split_once('#').unwrap_or((without_scheme, ""));
    let (path, query) = path_query.split_once('?').unwrap_or((path_query, ""));
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    fn short(key: &str) -> &str {
        match key {
            "gtin" => "01",
            "lot" => "10",
            "ser" => "21",
            "exp" => "17",
            other => other,
        }
    }
    let start = segments.iter().position(|s| short(s) == "01")?;
    let mut pairs = Vec::new();
    let mut i = start;
    while i + 1 < segments.len() {
        pairs.push((short(segments[i]).to_string(), percent_decoded(segments[i + 1])));
        i += 2;
    }
    if !pairs.first().is_some_and(|(ai, v)| ai == "01" && v.len() == 14 && v.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = short(key);
        if key.chars().all(|c| c.is_ascii_digit()) && (2..=4).contains(&key.len()) {
            pairs.push((key.to_string(), percent_decoded(value)));
        }
    }
    Some(pairs)
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(hex) = text.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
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

fn of_pairs(pairs: &[(String, String)], today: jiff::civil::Date, link: String) -> Reading {
    let mut reading = Reading { kind: Kind::Gs1, link, ..Reading::default() };
    let mut expiry_rank = 0;
    // Kept only once the code is known a medicine's: the pairs come in any order.
    let mut serial = String::new();
    for (ai, value) in pairs {
        match ai.as_str() {
            "01" | "02" if reading.gtin.is_empty() || ai == "01" => {
                if let Some(code) = gtin(value) {
                    // A GTIN-14 with a 0 before an EAN-13 is that EAN.
                    reading.gtin = if code.len() == 14 && code.starts_with('0') { code[1..].to_string() } else { code };
                }
            }
            // A use-by day first, then a best-before, then an expiry time; a day of 00 is the month's last.
            "17" | "7003" | "15" => {
                let rank = match ai.as_str() {
                    "17" => 3,
                    "7003" => 2,
                    _ => 1,
                };
                // Its first six characters, never a cut through one: a QR code's text may hold any.
                let six: String = value.chars().take(6).collect();
                if rank > expiry_rank && let Some(day) = gs1_day(&six, today) {
                    reading.expiry = day;
                    reading.best_before = ai == "15";
                    expiry_rank = rank;
                }
            }
            "10" => reading.batch = value.trim().to_string(),
            "21" => serial = value.trim().to_string(),
            "37" | "30" => {
                reading.count = value.parse::<i64>().ok().filter(|n| *n > 0).map(Qty::whole);
                reading.count_unread = reading.count.is_none();
            }
            weight if weight.len() == 4 && weight.starts_with("310") => {
                let decimals = weight[3..].parse::<u32>().unwrap_or(0).min(5);
                if let Ok(raw) = value.parse::<i64>() {
                    let mut text = raw.to_string();
                    if decimals > 0 {
                        while text.len() <= decimals as usize {
                            text.insert(0, '0');
                        }
                        text.insert(text.len() - decimals as usize, '.');
                    }
                    reading.kilograms = Qty::parse(&text);
                }
            }
            _ => {}
        }
    }
    if reading.gtin.is_empty() && reading.expiry.is_empty() && reading.batch.is_empty() {
        reading.kind = Kind::Text;
        reading.text = pairs.iter().map(|(a, v)| format!("({a}){v}")).collect();
    }
    if reading.kind == Kind::Gs1 && is_shop_code(&reading.gtin) && !reading.gtin.is_empty() && reading.expiry.is_empty() && reading.batch.is_empty() {
        reading.kind = Kind::Shop;
    }
    if reading.kind == Kind::Gs1 && is_medicine(&reading.gtin) {
        reading.serial = serial;
    }
    reading
}

/// A GS1 day, YYMMDD: its century the one that puts it within 49 years
/// before and 50 after `today` (GS1 General Specifications, 7.12); a day
/// of 00 is the month's last.
pub fn gs1_day(text: &str, today: jiff::civil::Date) -> Option<String> {
    if text.len() != 6 || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let yy: i16 = text[0..2].parse().ok()?;
    let month: i8 = text[2..4].parse().ok()?;
    let day: i8 = text[4..6].parse().ok()?;
    let this = today.year();
    let century = this - this.rem_euclid(100);
    let mut year = century + yy;
    let difference = year - this;
    if difference >= 51 {
        year -= 100;
    } else if difference <= -50 {
        year += 100;
    }
    let first = jiff::civil::Date::new(year, month, 1).ok()?;
    let date = if day == 0 { first.last_of_month() } else { jiff::civil::Date::new(year, month, day).ok()? };
    Some(date.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> jiff::civil::Date {
        jiff::civil::date(2026, 12, 5)
    }

    #[test]
    fn a_gtin_s_check_digit_is_verified() {
        assert_eq!(gtin("4006381333931").as_deref(), Some("4006381333931"));
        assert_eq!(gtin(" 4006 3813 3393-1 ").as_deref(), Some("4006381333931"), "spaces and dashes are taken out");
        assert_eq!(gtin("96385074").as_deref(), Some("96385074"), "an EAN-8");
        assert_eq!(gtin("036000291452").as_deref(), Some("036000291452"), "a UPC-A");
        assert_eq!(gtin("09520123456788").as_deref(), Some("09520123456788"), "a GTIN-14");
        assert!(gtin("4006381333932").is_none(), "a wrong check digit");
        assert!(gtin("12345").is_none() && gtin("abc").is_none() && gtin("").is_none());
        assert!(same_gtin("9520123456788", "09520123456788"));
    }

    #[test]
    fn an_ean_is_a_product_and_shop_codes_and_books_are_never_looked_up() {
        let r = reading("4006381333931", "EAN-13", false, today());
        assert_eq!((r.kind, r.gtin.as_str(), r.can_look_up()), (Kind::Product, "4006381333931", true));
        let shop = reading("2012345000018", "EAN-13", false, today());
        assert_eq!(shop.kind, Kind::Shop, "a code a shop makes itself (prefix 20–29)");
        assert!(!shop.can_look_up());
        let book = reading("9782070612758", "EAN-13", false, today());
        assert_eq!(book.kind, Kind::Book);
        assert!(!book.can_look_up());
    }

    /// A medicine's code, linear (a CIP13 printed as an EAN-13) or in its box's
    /// Data Matrix, is never offered for a lookup: what one takes is health data.
    #[test]
    fn a_medicine_s_code_is_never_looked_up() {
        let linear = reading("3400930000120", "EAN-13", false, today());
        assert_eq!(linear.gtin, "3400930000120");
        assert!(!linear.can_look_up(), "a CIP13 read as an EAN-13");
        let boxed = read("(01)03400930000120(17)280331(10)AB12(21)0123456789", "", "]d2", "DataMatrix", true, today());
        assert_eq!(boxed.gtin, "3400930000120");
        assert!(!boxed.can_look_up(), "a box's Data Matrix");
        assert!(is_medicine("3400 9300 0012 0") && is_medicine("03400930000120"));
        assert!(!is_medicine("") && !is_medicine("4006381333931") && !is_medicine("036000291452"));
    }

    #[test]
    fn a_gs1_code_fills_expiry_batch_count_and_weight() {
        let r = reading("(01)09520123456788(17)270131(10)ABC1(21)12345", "DataMatrix", true, today());
        assert_eq!(r.kind, Kind::Gs1);
        assert_eq!(r.gtin, "9520123456788", "a GTIN-14 with a 0 before it is its EAN-13");
        assert_eq!(r.expiry, "2027-01-31");
        assert!(!r.best_before);
        assert_eq!(r.batch, "ABC1");
        let r = reading("(02)09520123456788(37)12(15)270600(3102)001250", "Code128", true, today());
        assert_eq!(r.count, Some(Qty::whole(12)));
        assert_eq!(r.expiry, "2027-06-30", "a day of 00 is the month's last");
        assert!(r.best_before);
        assert_eq!(r.kilograms.map(Qty::text).as_deref(), Some("12.5"));
        // A use-by day wins over a best-before, whatever their order.
        let r = reading("(01)09520123456788(15)270101(17)261231", "DataMatrix", true, today());
        assert_eq!((r.expiry.as_str(), r.best_before), ("2026-12-31", false));
    }

    /// What ZXing-C++ 3.2.1 gave for two of its own sample images (test/samples,
    /// read through cpp/codereader.cpp's options on 5 December 2026), as the window passes it.
    #[test]
    fn what_the_reader_gives_is_read_as_it_comes() {
        let r = reading("(01)98898765432106(15)991231(3103)001750(10)12A(422)123(21)123456(423)012345678901", "DataBar Expanded", true, today());
        assert_eq!((r.kind, r.gtin.as_str(), r.batch.as_str()), (Kind::Gs1, "98898765432106", "12A"));
        assert_eq!((r.expiry.as_str(), r.best_before), ("1999-12-31", true));
        assert_eq!(r.kilograms.map(Qty::text).as_deref(), Some("1.75"));
        assert_eq!(reading("9780596008574", "EAN-13", false, today()).kind, Kind::Book);
        assert_eq!(reading("H15-03-34", "QR Code", false, today()).text, "H15-03-34");
    }

    /// A code made to harm (a QR code's text, a Digital Link's address): read
    /// as what it is, or as a text, never a crash of the window.
    #[test]
    fn a_hostile_code_is_read_without_a_crash() {
        let r = reading("(01)09520123456788(17)abcdeé(10)L1", "QRCode", false, today());
        assert_eq!((r.kind, r.expiry.as_str(), r.batch.as_str()), (Kind::Gs1, "", "L1"));
        let r = reading("https://id.example/01/09520123456788?17=éééé&15=27013é", "QRCode", false, today());
        assert_eq!((r.kind, r.expiry.as_str()), (Kind::Gs1, ""));
        for text in ["(17)ééééééé", "(01)", "(01)(", "((((", "(3103)é", "(3105)99999999999999999999", "(37)-5", "https://x/01/é/10/é", "%", "é%4"] {
            let _ = reading(text, "DataMatrix", true, today());
            let _ = reading(text, "QRCode", false, today());
        }
    }

    /// A medicine box's GS1 Data Matrix (GTIN 01, expiry 17, lot 10, serial 21), in the
    /// shapes a reader may give it, all synthetic: its human form; its content with the
    /// group separator, ZXing's `<GS>` or a symbology prefix, when ZXing could not write
    /// the human form (a serial longer than GS1 allows: a trial of 5 December 2026);
    /// and printed without its FNC1, starting with its GTIN. Each fills the expiry and the lot.
    #[test]
    fn a_medicine_s_code_fills_its_expiry_and_lot_however_it_is_read() {
        let human = "(01)03400930000120(17)280331(10)AB12(21)0123456789";
        let raw = "010340093000012017280331".to_string() + "10AB12\u{1d}21012345678901234567890123";
        let shapes: [(&str, &str, &str, bool); 6] = [
            (human, "", "]d2", true),
            ("010340093000012017280331<GS>10AB12<GS>21012345678901234567890123", &raw, "]d2", true),
            (&raw, &raw, "]d2", true),
            ("]d2010340093000012017280331<GS>10AB12<GS>21SERIAL", "", "", false),
            (&raw, &raw, "]d1", false),
            ("01034009300001201728033110AB12", "", "", false),
        ];
        for (text, raw, symbology, gs1) in shapes {
            let r = read(text, raw, symbology, "DataMatrix", gs1, today());
            assert_eq!((r.kind, r.gtin.as_str(), r.expiry.as_str(), r.batch.as_str()), (Kind::Gs1, "3400930000120", "2028-03-31", "AB12"), "{text:?}");
            assert!(is_medicine(&r.gtin));
        }
        // Fields in another order, a day of 00 (the month's last), a lot last with nothing after it.
        let r = read("x", "0103400930000120\u{1d}21XY\u{1d}1728030010L-9", "]d2", "DataMatrix", true, today());
        assert_eq!((r.expiry.as_str(), r.batch.as_str()), ("2028-03-31", "L-9"));
        // Not GS1, and starting with no GTIN: a text, never guessed.
        let r = read("0112345", "0112345", "]d1", "DataMatrix", false, today());
        assert_eq!(r.kind, Kind::Text);
        let r = read("Lot 12 exp 2028", "", "", "QRCode", false, today());
        assert_eq!(r.kind, Kind::Text);
        // Starting with 01 and a right GTIN, but not a Data Matrix, or with spaces in it: never
        // guessed as GS1 (a ticket's number in a QR code, a reference in a Code 128).
        for (text, format) in [("0103400930000120172803311", "QRCode"), ("0103400930000120", "Code128"), ("01 3400 9300 0012 017280331", "DataMatrix")] {
            let r = read(text, text, "", format, false, today());
            assert_ne!(r.kind, Kind::Gs1, "{text:?} ({format})");
            assert!(r.expiry.is_empty(), "{text:?} ({format})");
        }
        // Flagged GS1, any format: read (a GS1-128 printed with its FNC1).
        let r = read("x", "01034009300001201728033110AB12", "]C1", "Code128", true, today());
        assert_eq!((r.kind, r.expiry.as_str(), r.batch.as_str()), (Kind::Gs1, "2028-03-31", "AB12"));
        // A plain EAN stays a product's number, whatever its raw content.
        let r = read("3760123456784", "3760123456784", "]E0", "EAN-13", false, today());
        assert_eq!((r.kind, r.expiry.as_str()), (Kind::Product, ""));
        assert!(!is_medicine("4006381333931"));
    }

    /// A medicine's box says which box it is (its serial, AI 21), however its code is read and
    /// wherever the serial stands in it; any other product's serial is read and left aside.
    #[test]
    fn a_medicine_s_box_keeps_its_serial_and_a_product_s_never() {
        let r = read("(01)03400930000120(17)280331(10)AB12(21)71203984512345", "", "]d2", "DataMatrix", true, today());
        assert_eq!((r.serial.as_str(), r.batch.as_str()), ("71203984512345", "AB12"));
        // The serial before the expiry and the lot, in the content with its separators.
        let r = read("x", "0103400930000120\u{1d}21XY-7\u{1d}1728033110L-9", "]d2", "DataMatrix", true, today());
        assert_eq!((r.serial.as_str(), r.batch.as_str(), r.expiry.as_str()), ("XY-7", "L-9", "2028-03-31"));
        // A box that carries none.
        let r = read("(01)03400930000120(17)280331(10)AB12", "", "]d2", "DataMatrix", true, today());
        assert_eq!(r.serial, "");
        // A product that is no medicine: its lot is kept, its serial never.
        let r = read("(01)04006381333931(10)L1(21)S-123", "", "]d2", "DataMatrix", true, today());
        assert_eq!((r.kind, r.batch.as_str(), r.serial.as_str()), (Kind::Gs1, "L1", ""));
        assert!(!is_medicine(&r.gtin));
    }

    /// The element string's reader takes no harm from a hostile code.
    #[test]
    fn a_hostile_element_string_is_read_without_a_crash() {
        for text in ["01", "0103400930000120", "01034009300001201", "]d2", "]d2\u{1d}", "]d2é", "]d201é", "]d2010340093000012017", "]d2\u{1d}\u{1d}10", "]d2ab", "]d23100", "]d299"] {
            let _ = read(text, text, "]d2", "DataMatrix", true, today());
            let _ = read(text, "", "", "QRCode", false, today());
        }
    }

    #[test]
    fn a_gs1_year_takes_the_nearest_century() {
        assert_eq!(gs1_day("761231", today()).as_deref(), Some("2076-12-31"));
        assert_eq!(gs1_day("771231", today()).as_deref(), Some("1977-12-31"), "51 years ahead is the century before");
        assert_eq!(gs1_day("271340", today()), None, "no 13th month");
    }

    #[test]
    fn a_digital_link_is_read_from_its_address_alone() {
        let address = "https://id.gs1.org/01/09520123456788/10/ABC%2F1/21/12345?17=270426&3103=000500";
        let r = reading(address, "QRCode", false, today());
        assert_eq!(r.kind, Kind::Gs1);
        assert_eq!(r.gtin, "9520123456788");
        assert_eq!(r.batch, "ABC/1");
        assert_eq!(r.expiry, "2027-04-26");
        assert_eq!(r.kilograms.map(Qty::text).as_deref(), Some("0.5"));
        assert_eq!(r.link, address);
        // Any domain, and the short name gtin.
        assert_eq!(reading("https://example.com/shop/gtin/09520123456788", "QRCode", false, today()).gtin, "9520123456788");
    }

    #[test]
    fn a_plain_qr_code_is_a_link_or_a_text() {
        let r = reading("https://example.com/our-envelopes", "QRCode", false, today());
        assert_eq!((r.kind, r.link.as_str()), (Kind::Link, "https://example.com/our-envelopes"));
        let r = reading("Ref. ENV-C5-100", "QRCode", false, today());
        assert_eq!((r.kind, r.text.as_str()), (Kind::Text, "Ref. ENV-C5-100"));
        assert!(!r.can_look_up());
    }
}
