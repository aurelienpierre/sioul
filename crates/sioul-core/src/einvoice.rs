// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Invoices that carry their own data (docs/accounting.md, "Matching"):
//! Factur-X (ZUGFeRD), a PDF carrying its invoice as UN/CEFACT CII XML, and
//! UBL 2.1, the two forms of France's electronic invoices (every business
//! receives them since 1 September 2026; small ones issue them from 1
//! September 2027: impots.gouv.fr). What they say is the invoice's own
//! word: its number, its amount due, its day due, who sends it, the payment
//! reference and the SEPA mandate a bank's line will carry (the keys of
//! `matching`), and its whole content: its kind, both parties with their
//! identifiers, lines, taxes, totals, what it cites. An IBAN is kept to tell
//! a payment, not to display.
//!
//! What is read is what the file says: nothing is computed, no sign turned (a
//! credit note's amounts are above zero in both forms), no missing value made
//! a 0. Elements are found by their local names, namespaces aside, so that
//! Factur-X, ZUGFeRD 1 and 2, XRechnung and Peppol read the same way.
//!
//! **Amounts** are exact, in hundredths of the currency's unit whatever the
//! currency (12000 yen is 1200000), with no float. Finer than a hundredth,
//! an amount is rounded half away from zero, except in a currency of three
//! decimals or more, where that digit is money: then it is none. An amount
//! whose `currencyID` is another currency than the invoice's is none too.
//! Quantities, prices and rates keep every decimal (`Decimal`).
//!
//! **A file from anywhere** is read without trusting it: no DTD (so no entity
//! of its own), its depth, attributes, nodes and size bounded before its tree
//! is made (`within_bounds`), long texts and long lists cut and said so
//! (`EInvoice::cut`). XML in UTF-8, UTF-16, and Latin-1 or Windows-1252 when
//! it says so.
//!
//! **A PDF** is not parsed: a stream is always written in the open, even when
//! the catalog, the attachments' names and the file's table are compressed in
//! object streams. Each stream said to be an embedded file, or that says no
//! type, is a candidate when its first bytes are XML's (`embedded_files`).
//! Not found: a file in an encrypted PDF, behind a predictor, behind another
//! filter than Flate when it says no type, or behind a filter written as a
//! reference to one that is not Flate.

use crate::invoice::ids::compact;
use crate::invoice::record::{Note, rounded};
use crate::money::Money;
use crate::party::{Address, Identifier, Party};
use jiff::civil::Date;
use std::cell::Cell;

/// What an electronic invoice says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EInvoice {
    /// Its number (CII `ExchangedDocument/ID`, UBL `ID`).
    pub number: String,
    pub issued: Option<Date>,
    pub due: Option<Date>,
    /// Who sends it, and to whom: the names alone, as the matching reads
    /// them (UBL: the trade name first).
    pub seller: String,
    pub buyer: String,
    /// What is due (CII `DuePayableAmount`, else `GrandTotalAmount`; UBL `PayableAmount`).
    pub amount: Option<Money>,
    /// ISO 4217; the amount due's own when the invoice names none, "EUR" when neither does.
    pub currency: String,
    /// The reference a transfer for it should carry (CII `PaymentReference`, UBL `PaymentID`).
    pub payment_reference: String,
    /// The SEPA mandate a direct debit of it carries (RUM), and the creditor's identifier (ICS).
    pub mandate: String,
    pub creditor: String,
    /// The account it is to be paid to.
    pub iban: String,
    pub kind: Kind,
    /// Its kind's code as written (UNTDID 1001: "380", "389" made by the buyer); "" unsaid.
    pub code: String,
    /// Both parties whole: the legal name (a contact person on a second
    /// line), the address, the identifiers under the presets' kinds
    /// (`Ids::take`). Their own `kind` is never said by the file: "business".
    pub seller_party: Party,
    pub buyer_party: Party,
    /// The seller's trade name, when it gives one.
    pub seller_trade_name: String,
    pub lines: Vec<Line>,
    /// Discounts and charges on the whole invoice.
    pub adjustments: Vec<Adjustment>,
    /// The tax by category and rate.
    pub taxes: Vec<Tax>,
    pub totals: Totals,
    /// The invoices it cites (BG-3): the one a credit note credits or a
    /// corrected one replaces, the deposits a final one deducts.
    pub cites: Vec<Cited>,
    /// The buyer's order (BT-13).
    pub order: String,
    pub notes: Vec<Note>,
    /// Payment terms in words (BT-20).
    pub terms: String,
    /// The period it bills (BG-14), and the day of supply (BT-72).
    pub period_from: Option<Date>,
    pub period_to: Option<Date>,
    pub delivered: Option<Date>,
    /// Something was longer, or more, than what is kept of it: its original says the rest.
    pub cut: bool,
}

/// What the document is, from its code (UNTDID 1001); a code not known here is an invoice's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Invoice,
    /// 381 and its like, and any UBL `CreditNote`.
    CreditNote,
    /// 386: a deposit (prepayment) invoice.
    Deposit,
    /// 384: an invoice that replaces the one it cites.
    Corrected,
}

impl Kind {
    fn of(code: &str) -> Kind {
        match code {
            "81" | "83" | "261" | "262" | "296" | "308" | "381" | "396" | "420" | "458" | "502" | "503" | "532" => Kind::CreditNote,
            "386" | "500" => Kind::Deposit,
            "384" | "471" | "472" | "473" => Kind::Corrected,
            _ => Kind::Invoice,
        }
    }
}

/// One line (BG-25).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub description: String,
    pub details: String,
    pub quantity: Option<Decimal>,
    /// UN/ECE Recommendation 20: "HUR", "C62".
    pub unit: String,
    /// The net price of `base` units (one when it says none).
    pub price: Option<Decimal>,
    pub base: Option<Decimal>,
    /// UNTDID 5305: "S", "E".
    pub category: String,
    /// In percent.
    pub rate: Option<Decimal>,
    pub adjustments: Vec<Adjustment>,
    /// Its net amount.
    pub amount: Option<Money>,
}

/// An amount off (a discount) or on (a charge) a line or the invoice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Adjustment {
    pub charge: bool,
    pub amount: Option<Money>,
    pub reason: String,
    pub reason_code: String,
    /// Its VAT, on the whole invoice; a line's is the line's.
    pub category: String,
    pub rate: Option<Decimal>,
}

/// The tax of one category and rate (BG-23).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tax {
    /// The tax: "VAT".
    pub scheme: String,
    pub category: String,
    pub rate: Option<Decimal>,
    pub base: Option<Money>,
    pub tax: Option<Money>,
    /// Why there is none, in words and as a VATEX code.
    pub reason: String,
    pub reason_code: String,
}

/// The totals (BG-22), each as written; none when unsaid or not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    pub lines: Option<Money>,
    pub discounts: Option<Money>,
    pub charges: Option<Money>,
    /// Without tax, the tax in the invoice's currency, with tax.
    pub net: Option<Money>,
    pub tax: Option<Money>,
    pub gross: Option<Money>,
    /// Paid already (BT-113).
    pub paid: Option<Money>,
    /// Added to round what is due (BT-114).
    pub rounding: Option<Money>,
    pub due: Option<Money>,
}

/// Another invoice, cited.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cited {
    pub number: String,
    pub issued: Option<Date>,
}

/// An exact decimal as XML writes one ("0.083333", "-12.50", no exponent):
/// its trailing zeros are not kept, so that 1.50 is 1.5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decimal {
    digits: i128,
    places: u32,
}

impl Decimal {
    /// None for anything else, or past 15 digits before the point or 20 after.
    pub fn read(text: &str) -> Option<Decimal> {
        let text = text.trim();
        let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
        let (whole, part) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        if whole.len() + part.len() == 0 || !whole.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (whole, part) = (whole.trim_start_matches('0'), part.trim_end_matches('0'));
        if whole.len() > 15 || part.len() > 20 {
            return None;
        }
        let digits = format!("0{whole}{part}").parse::<i128>().ok()?;
        Some(Decimal { digits: if text.starts_with('-') { -digits } else { digits }, places: u32::try_from(part.len()).ok()? })
    }

    /// In `places` decimals as a whole number, when it fits exactly: a rate in
    /// basis points with 2, a quantity in thousandths with 3.
    pub fn scaled(self, places: u32) -> Option<i64> {
        let more = places.checked_sub(self.places)?;
        self.digits.checked_mul(10i128.checked_pow(more)?)?.try_into().ok()
    }

    /// In hundredths, rounded half away from zero.
    pub fn cents(self) -> Option<i64> {
        match self.places {
            0..=2 => self.scaled(2),
            more => rounded(self.digits, 10i128.pow(more - 2)).try_into().ok(),
        }
    }
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scale = 10u128.pow(self.places);
        let all = self.digits.unsigned_abs();
        write!(f, "{}{}", if self.digits < 0 { "-" } else { "" }, all / scale)?;
        if self.places > 0 {
            write!(f, ".{:0width$}", all % scale, width = self.places as usize)?;
        }
        Ok(())
    }
}

impl EInvoice {
    /// Its references, as the matching compares them (`matching::references`).
    pub fn references(&self) -> Vec<String> {
        let compact = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
        let mut out: Vec<String> = [("ref", &self.number), ("ref", &self.payment_reference), ("rum", &self.mandate), ("ics", &self.creditor)]
            .into_iter()
            .map(|(kind, value)| (kind, compact(value)))
            .filter(|(_, value)| value.len() >= 4)
            .map(|(kind, value)| format!("{kind}:{value}"))
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// The largest XML read, and the most all the embedded files of one PDF inflate to together.
const LARGEST: usize = 64 * 1024 * 1024;
/// The most an embedded file behind several filters may be, and what each counts for at least.
const LARGEST_CHAINED: usize = 16 * 1024 * 1024;
const CHAINED_COST: usize = 8 * 1024 * 1024;
/// The most streams of a PDF looked at.
const MOST_STREAMS: usize = 100_000;

/// An XML's elements are no deeper (its tree is made by recursion), have no
/// more attributes, and its nodes (texts between elements too) are no more:
/// some fourteen thousand lines.
const DEEPEST: usize = 100;
const MOST_ATTRIBUTES: usize = 100;
const MOST_NODES: u32 = 1_000_000;
/// The namespaces copied from element to element, in all.
const MOST_NAMESPACES: usize = 5_000_000;

/// The most lines kept, and the most of any other list.
const MOST_LINES: usize = 10_000;
const MOST: usize = 200;
/// The longest name, and the longest free text, in characters.
const LONGEST_NAME: usize = 1_000;
const LONGEST_TEXT: usize = 20_000;

/// The invoice a Factur-X PDF carries, from the first of its embedded files
/// that is an invoice's XML; none when it carries none.
pub fn from_pdf(bytes: &[u8]) -> Option<EInvoice> {
    embedded_files(bytes, |file| from_bytes(&file))
}

/// The invoice an XML file is, whatever encoding it is in.
pub fn from_bytes(bytes: &[u8]) -> Option<EInvoice> {
    if bytes.len() > LARGEST {
        return None;
    }
    from_xml(&xml_text(bytes)?)
}

/// The invoice an XML text is: CII (`CrossIndustryInvoice`, ZUGFeRD 1's
/// `CrossIndustryDocument`) or UBL (`Invoice`, `CreditNote`).
pub fn from_xml(text: &str) -> Option<EInvoice> {
    let text = text.trim_start_matches('\u{feff}');
    if text.len() > LARGEST || !within_bounds(text) {
        return None;
    }
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: MOST_NODES, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).ok()?;
    let root = doc.root_element();
    match root.tag_name().name() {
        "CrossIndustryInvoice" | "CrossIndustryDocument" => Some(cii(root)),
        "Invoice" | "CreditNote" => Some(ubl(root)),
        _ => None,
    }
}

/// An XML file's text: UTF-16 by its mark or its first "<", UTF-8 when it is,
/// Latin-1 or Windows-1252 when it says so; none for any other, and for
/// bytes that are not what they say.
fn xml_text(bytes: &[u8]) -> Option<String> {
    let utf16 = |unit: fn([u8; 2]) -> u16| {
        let pairs = bytes.chunks_exact(2);
        if !pairs.remainder().is_empty() {
            return None;
        }
        char::decode_utf16(pairs.map(|p| unit([p[0], p[1]]))).collect::<Result<String, _>>().ok()
    };
    match bytes {
        [0xff, 0xfe, ..] | [b'<', 0, ..] => return utf16(u16::from_le_bytes),
        [0xfe, 0xff, ..] | [0, b'<', ..] => return utf16(u16::from_be_bytes),
        _ => {}
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.to_string());
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
    let declared = start.split_once("encoding").and_then(|(_, rest)| rest.split(['"', '\'']).nth(1).map(str::to_string))?;
    matches!(declared.as_str(), "iso-8859-1" | "latin1" | "windows-1252" | "cp1252").then(|| crate::csv::decode(bytes))
}

/// Whether an XML text can be made a tree without harm: no DTD, no element
/// too deep, with too many attributes, or repeating too many namespaces. Read
/// in one pass that keeps nothing.
fn within_bounds(text: &str) -> bool {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    // The namespaces in scope at each open element.
    let mut open: Vec<usize> = Vec::new();
    let mut copied = 0usize;
    loop {
        let event = reader.read_event();
        match event {
            Ok(Event::Start(ref element) | Event::Empty(ref element)) => {
                let tag = element.attributes_raw();
                if tag.matches('=').count() > MOST_ATTRIBUTES || open.len() >= DEEPEST {
                    return false;
                }
                let declared = tag.matches("xmlns").count();
                let scope = open.last().copied().unwrap_or(0) + declared;
                if declared > 0 {
                    copied += scope;
                }
                if copied > MOST_NAMESPACES {
                    return false;
                }
                if matches!(event, Ok(Event::Start(_))) {
                    open.push(scope);
                }
            }
            Ok(Event::End(_)) => {
                open.pop();
            }
            Ok(Event::Eof) => return true,
            Ok(Event::DocType(_)) | Err(_) => return false,
            Ok(_) => {}
        }
    }
}

type Node<'a, 'input> = roxmltree::Node<'a, 'input>;

/// Whether an element has one of `names` ("ID|IssuerAssignedID") as its local name.
fn named(node: Node, names: &str) -> bool {
    node.is_element() && names.split('|').any(|name| node.tag_name().name() == name)
}

/// The element down `names`, by local names.
fn at<'a, 'input>(node: Node<'a, 'input>, names: &[&str]) -> Option<Node<'a, 'input>> {
    names.iter().try_fold(node, |n, name| n.children().find(|c| named(*c, name)))
}

/// Every child element named so.
fn all<'a, 'input: 'a>(node: Option<Node<'a, 'input>>, names: &'a str) -> impl Iterator<Item = Node<'a, 'input>> {
    node.into_iter().flat_map(|n| n.children()).filter(move |c| named(*c, names))
}

/// An element's own text, whole even when a comment cuts it in two.
fn value(node: Node) -> String {
    node.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect::<String>().trim().to_string()
}

fn text(node: Node, names: &[&str]) -> String {
    at(node, names).map(value).unwrap_or_default()
}

/// `text`, of a node that may be missing.
fn of(node: Option<Node>, names: &[&str]) -> String {
    node.map(|n| text(n, names)).unwrap_or_default()
}

/// An attribute's value, trimmed; "" when missing.
fn attribute<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.attribute(name).unwrap_or("").trim()
}

/// "20261105" (CII's format 102) or "2026-11-05".
fn day(value: &str) -> Option<Date> {
    let v = value.trim();
    if v.len() == 8 && v.chars().all(|c| c.is_ascii_digit()) {
        return Date::new(v[..4].parse().ok()?, v[4..6].parse().ok()?, v[6..8].parse().ok()?).ok();
    }
    v.get(..10)?.parse().ok()
}

/// A day of CII, in an element of its own.
fn cii_day(node: Option<Node>, names: &[&str]) -> Option<Date> {
    let node = at(node?, names)?;
    day(&text(node, &["DateTimeString|DateTime|Date"]))
}

/// The currencies with three decimals or four (ISO 4217).
const FINER: &[&str] = &["BHD", "IQD", "JOD", "KWD", "LYD", "OMR", "TND", "CLF", "UYW"];

/// An amount in hundredths of `currency`'s unit, as the module says. One
/// written as people do ("84,20", "1 234.50") is read too, when its decimals
/// are one or two: with three, a thousand and a decimal look the same.
fn money(text: &str, currency: &str) -> Option<Money> {
    if let Some(exact) = Decimal::read(text) {
        let finer = FINER.iter().any(|c| c.eq_ignore_ascii_case(currency));
        return if finer { exact.scaled(2) } else { exact.cents() }.map(Money);
    }
    let after = text.rfind([',', '.']).map_or(0, |last| text[last + 1..].chars().filter(char::is_ascii_digit).count());
    if !text.contains(|c: char| c.is_ascii_digit()) || after > 2 { None } else { crate::bank::parse_amount(text) }
}

/// One invoice being read: its currency, and whether anything of it was cut.
struct Reading {
    currency: String,
    cut: Cell<bool>,
}

impl Reading {
    fn of(currency: [String; 2]) -> Reading {
        Reading { currency: currency.into_iter().find(|c| !c.is_empty()).unwrap_or_else(|| "EUR".into()), cut: Cell::new(false) }
    }

    fn cut_to(&self, mut text: String, longest: usize) -> String {
        if let Some((end, _)) = text.char_indices().nth(longest) {
            text.truncate(end);
            self.cut.set(true);
        }
        text
    }

    /// A name or a code: short.
    fn name(&self, node: Option<Node>, names: &[&str]) -> String {
        self.cut_to(of(node, names), LONGEST_NAME)
    }

    /// A name on one line.
    fn one_line(&self, node: Option<Node>, names: &[&str]) -> String {
        self.cut_to(of(node, names).split_whitespace().collect::<Vec<_>>().join(" "), LONGEST_NAME)
    }

    fn words(&self, node: Option<Node>, names: &[&str]) -> String {
        self.cut_to(of(node, names), LONGEST_TEXT)
    }

    /// The first `most` of a list.
    fn list<T>(&self, mut items: impl Iterator<Item = T>, most: usize) -> Vec<T> {
        let kept = items.by_ref().take(most).collect();
        if items.next().is_some() {
            self.cut.set(true);
        }
        kept
    }

    /// Whether an amount is in the invoice's currency: it says so, or says none.
    fn ours(&self, node: Node) -> bool {
        let own = attribute(node, "currencyID");
        own.is_empty() || own.eq_ignore_ascii_case(&self.currency)
    }

    /// The first child so named in the invoice's currency (a tax total is
    /// often given again in the seller's).
    fn amount(&self, node: Option<Node>, name: &str) -> Option<Money> {
        all(node, name).find(|n| self.ours(*n)).and_then(|n| money(&value(n), &self.currency))
    }

    fn decimal(&self, node: Option<Node>, names: &[&str]) -> Option<Decimal> {
        at(node?, names).filter(|n| self.ours(*n)).and_then(|n| Decimal::read(&value(n)))
    }
}

/// A party's identifiers, each once.
struct Ids<'r> {
    reading: &'r Reading,
    country: String,
    list: Vec<Identifier>,
}

impl Ids<'_> {
    fn add(&mut self, kind: &str, value: String) {
        if value.is_empty() || self.list.iter().any(|i| i.kind == kind && i.value == value) {
            return;
        }
        // An identifier cut short would be another's.
        if value.chars().count() > LONGEST_NAME || self.list.len() >= MOST {
            self.reading.cut.set(true);
            return;
        }
        self.list.push(Identifier { kind: kind.to_string(), value, printed: true });
    }

    fn has(&self, kind: &str) -> bool {
        self.list.iter().any(|i| i.kind == kind)
    }

    /// An identifier under its scheme (ISO 6523's code, or CII's `VA` and
    /// `FC`), as the presets name it: 0002 "siren", 0009 "siret" (each when it
    /// has as many digits), VA "vat", 0183 "uid", FC the seller's tax number
    /// ("steuernummer" in Germany, "utr" in the United Kingdom, "tax-id"
    /// elsewhere). 0225, France's address on the platforms, begins with the
    /// SIREN: kept under "0225", its SIREN too when no other gives it. Any
    /// other scheme is its own kind ("0088"); without one, "other".
    fn take(&mut self, scheme: &str, value: &str) {
        let value = value.trim();
        let plain = compact(value);
        let digits = |text: &str, count: usize| text.len() == count && text.bytes().all(|b| b.is_ascii_digit());
        match scheme.trim().to_ascii_uppercase().as_str() {
            "EM" | "SEPA" => {}
            "0002" | "0009" | "SIREN" | "SIRET" | "FR:SIREN" | "FR:SIRENE" | "FR:SIRET" if digits(&plain, 9) => self.add("siren", plain),
            "0002" | "0009" | "SIREN" | "SIRET" | "FR:SIREN" | "FR:SIRENE" | "FR:SIRET" if digits(&plain, 14) => self.add("siret", plain),
            "0225" => {
                self.add("0225", value.to_string());
                let first = value.split('_').next().unwrap_or("").trim();
                if digits(first, 9) && !self.has("siren") {
                    self.add("siren", first.to_string());
                }
            }
            "VA" | "VAT" => self.add("vat", plain),
            "0183" => self.add("uid", value.to_string()),
            // The SIREN again, as the French franchise writes it (`invoice::cii`), is no other number;
            // a registration in words ("Foretaksregisteret") is none.
            "FC" => {
                if value.bytes().any(|b| b.is_ascii_digit()) && !self.list.iter().any(|i| i.kind == "siren" && i.value == plain) {
                    let kind = match self.country.as_str() {
                        "DE" => "steuernummer",
                        "GB" => "utr",
                        _ => "tax-id",
                    };
                    self.add(kind, value.to_string());
                }
            }
            "" => {
                if !self.list.iter().any(|i| i.value == value || i.value == plain) {
                    self.add(if self.country == "CH" && plain.starts_with("CHE") { "uid" } else { "other" }, value.to_string());
                }
            }
            _ => self.add(scheme.trim(), value.to_string()),
        }
    }

    /// « RCS Lyon » among what the register says: the preset's "rcs".
    fn register(&mut self, words: &str) {
        if let Some(city) = words.trim().strip_prefix("RCS ") {
            self.add("rcs", city.trim().to_string());
        }
    }
}

/// A party from what both forms give: a contact person goes on a second line.
fn party(name: String, person: String, address: Address, ids: Vec<Identifier>, email: String) -> Party {
    let name = if person.is_empty() || person == name { name } else { [name, person].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join("\n") };
    Party { kind: "business".into(), name, address, delivery: None, ids, email }
}

/// Where goods go, when it is another address than the party's.
fn elsewhere(party: &mut Party, delivery: Address) {
    if !delivery.is_empty() && delivery != party.address {
        party.delivery = Some(delivery);
    }
}

/// UN/CEFACT Cross Industry Invoice, as Factur-X and ZUGFeRD carry it (EN
/// 16931); ZUGFeRD 1's own names beside.
fn cii(root: Node) -> EInvoice {
    let document = at(root, &["ExchangedDocument|HeaderExchangedDocument"]);
    let trade = at(root, &["SupplyChainTradeTransaction|SpecifiedSupplyChainTradeTransaction"]);
    let part = |names: &str| trade.and_then(|t| at(t, &[names]));
    let agreement = part("ApplicableHeaderTradeAgreement|ApplicableSupplyChainTradeAgreement");
    let delivery = part("ApplicableHeaderTradeDelivery|ApplicableSupplyChainTradeDelivery");
    let settlement = part("ApplicableHeaderTradeSettlement|ApplicableSupplyChainTradeSettlement");
    let sums = settlement.and_then(|s| at(s, &["SpecifiedTradeSettlementHeaderMonetarySummation|SpecifiedTradeSettlementMonetarySummation"]));
    let due = sums.and_then(|s| at(s, &["DuePayableAmount"]).or_else(|| at(s, &["GrandTotalAmount"])));
    let r = Reading::of([of(settlement, &["InvoiceCurrencyCode"]), due.map(|d| attribute(d, "currencyID").to_string()).unwrap_or_default()]);
    let totals = Totals {
        lines: r.amount(sums, "LineTotalAmount"),
        discounts: r.amount(sums, "AllowanceTotalAmount"),
        charges: r.amount(sums, "ChargeTotalAmount"),
        net: r.amount(sums, "TaxBasisTotalAmount"),
        tax: r.amount(sums, "TaxTotalAmount"),
        gross: r.amount(sums, "GrandTotalAmount"),
        paid: r.amount(sums, "TotalPrepaidAmount"),
        rounding: r.amount(sums, "RoundingAmount"),
        due: r.amount(sums, "DuePayableAmount"),
    };
    let seller = agreement.and_then(|a| at(a, &["SellerTradeParty"]));
    let buyer = agreement.and_then(|a| at(a, &["BuyerTradeParty"]));
    let mut buyer_party = cii_party(&r, buyer);
    elsewhere(&mut buyer_party, cii_address(&r, delivery.and_then(|d| at(d, &["ShipToTradeParty"]))));
    let period = settlement.and_then(|s| at(s, &["BillingSpecifiedPeriod"]));
    let code = r.name(document, &["TypeCode"]);
    let adjustments = all(settlement, "SpecifiedTradeAllowanceCharge|SpecifiedLogisticsServiceCharge").map(|n| cii_adjustment(&r, n));
    let taxes = all(settlement, "ApplicableTradeTax").map(|n| Tax {
        scheme: r.name(Some(n), &["TypeCode"]),
        category: r.name(Some(n), &["CategoryCode"]),
        rate: r.decimal(Some(n), &["RateApplicablePercent|ApplicablePercent"]),
        base: r.amount(Some(n), "BasisAmount"),
        tax: r.amount(Some(n), "CalculatedAmount"),
        reason: r.words(Some(n), &["ExemptionReason"]),
        reason_code: r.name(Some(n), &["ExemptionReasonCode"]),
    });
    let cites = all(settlement, "InvoiceReferencedDocument").map(|n| Cited { number: r.name(Some(n), &["IssuerAssignedID|ID"]), issued: cii_day(Some(n), &["FormattedIssueDateTime|IssueDateTime"]) });
    let notes = all(document, "IncludedNote").map(|n| Note {
        text: r.cut_to(all(Some(n), "Content").map(value).collect::<Vec<_>>().join("\n"), LONGEST_TEXT),
        subject: r.name(Some(n), &["SubjectCode"]),
        ..Note::default()
    });
    EInvoice {
        number: r.name(document, &["ID"]),
        issued: cii_day(document, &["IssueDateTime"]),
        due: cii_day(settlement, &["SpecifiedTradePaymentTerms", "DueDateDateTime"]),
        seller: r.name(seller, &["Name"]),
        buyer: r.name(buyer, &["Name"]),
        amount: totals.due.or(totals.gross),
        payment_reference: r.name(settlement, &["PaymentReference"]),
        mandate: r.name(settlement, &["SpecifiedTradePaymentTerms", "DirectDebitMandateID"]),
        creditor: r.name(settlement, &["CreditorReferenceID"]),
        iban: r.name(settlement, &["SpecifiedTradeSettlementPaymentMeans", "PayeePartyCreditorFinancialAccount", "IBANID"]),
        kind: Kind::of(&code),
        code,
        seller_party: cii_party(&r, seller),
        buyer_party,
        seller_trade_name: r.one_line(seller, &["SpecifiedLegalOrganization", "TradingBusinessName"]),
        lines: r.list(all(trade, "IncludedSupplyChainTradeLineItem").map(|n| cii_line(&r, n)), MOST_LINES),
        adjustments: r.list(adjustments, MOST),
        taxes: r.list(taxes, MOST),
        totals,
        cites: r.list(cites.filter(|c| !c.number.is_empty()), MOST),
        order: r.name(agreement, &["BuyerOrderReferencedDocument", "IssuerAssignedID|ID"]),
        notes: r.list(notes.filter(|n| !n.text.is_empty()), MOST),
        terms: r.words(settlement, &["SpecifiedTradePaymentTerms", "Description"]),
        period_from: cii_day(period, &["StartDateTime"]),
        period_to: cii_day(period, &["EndDateTime"]),
        delivered: cii_day(delivery, &["ActualDeliverySupplyChainEvent", "OccurrenceDateTime"]),
        cut: r.cut.get(),
        currency: r.currency,
    }
}

fn cii_line(r: &Reading, line: Node) -> Line {
    let product = at(line, &["SpecifiedTradeProduct"]);
    let price = at(line, &["SpecifiedLineTradeAgreement|SpecifiedSupplyChainTradeAgreement", "NetPriceProductTradePrice"]);
    let quantity = at(line, &["SpecifiedLineTradeDelivery|SpecifiedSupplyChainTradeDelivery", "BilledQuantity"]);
    let settlement = at(line, &["SpecifiedLineTradeSettlement|SpecifiedSupplyChainTradeSettlement"]);
    let (description, details) = named_or_described(r.words(product, &["Name"]), r.words(product, &["Description"]));
    Line {
        id: r.name(Some(line), &["AssociatedDocumentLineDocument", "LineID"]),
        description,
        details,
        quantity: r.decimal(quantity, &[]),
        unit: quantity.map(|q| r.cut_to(attribute(q, "unitCode").to_string(), LONGEST_NAME)).unwrap_or_default(),
        price: r.decimal(price, &["ChargeAmount"]),
        base: r.decimal(price, &["BasisQuantity"]),
        category: r.name(settlement, &["ApplicableTradeTax", "CategoryCode"]),
        rate: r.decimal(settlement, &["ApplicableTradeTax", "RateApplicablePercent|ApplicablePercent"]),
        adjustments: r.list(all(settlement, "SpecifiedTradeAllowanceCharge").map(|n| cii_adjustment(r, n)), MOST),
        amount: r.amount(settlement.and_then(|s| at(s, &["SpecifiedTradeSettlementLineMonetarySummation|SpecifiedTradeSettlementMonetarySummation"])), "LineTotalAmount"),
    }
}

/// A line's name and its details; details alone are its name.
fn named_or_described(name: String, details: String) -> (String, String) {
    if name.is_empty() { (details, name) } else { (name, details) }
}

/// A discount or a charge; ZUGFeRD's freight and packing are charges.
fn cii_adjustment(r: &Reading, node: Node) -> Adjustment {
    let tax = at(node, &["CategoryTradeTax|AppliedTradeTax"]);
    let indicator = at(node, &["ChargeIndicator"]);
    let said = of(indicator, &["Indicator"]);
    Adjustment {
        charge: named(node, "SpecifiedLogisticsServiceCharge") || truth(&if said.is_empty() { of(indicator, &[]) } else { said }),
        amount: r.amount(Some(node), "ActualAmount|AppliedAmount"),
        reason: r.words(Some(node), &["Reason|Description"]),
        reason_code: r.name(Some(node), &["ReasonCode"]),
        category: r.name(tax, &["CategoryCode"]),
        rate: r.decimal(tax, &["RateApplicablePercent|ApplicablePercent"]),
    }
}

/// XML's true.
fn truth(text: &str) -> bool {
    matches!(text, "true" | "1")
}

/// The postal address inside a party; empty when it has none.
fn cii_address(r: &Reading, party: Option<Node>) -> Address {
    let place = party.and_then(|p| at(p, &["PostalTradeAddress"]));
    let lines = ["LineOne", "LineTwo", "LineThree"].map(|name| r.one_line(place, &[name]));
    Address {
        lines: lines.into_iter().filter(|l| !l.is_empty()).collect(),
        postcode: r.one_line(place, &["PostcodeCode"]),
        city: r.one_line(place, &["CityName"]),
        country: r.one_line(place, &["CountryID"]).to_uppercase(),
    }
}

fn cii_party(r: &Reading, node: Option<Node>) -> Party {
    let address = cii_address(r, node);
    let mut ids = Ids { reading: r, country: address.country.clone(), list: Vec::new() };
    let legal = node.and_then(|n| at(n, &["SpecifiedLegalOrganization"]));
    let registrations = all(node, "SpecifiedTaxRegistration").filter_map(|t| at(t, &["ID"]));
    let electronic: Vec<Node> = all(node, "URIUniversalCommunication").filter_map(|u| at(u, &["URIID"])).collect();
    // Those without a scheme come last: one may be a number given already.
    let (with, without): (Vec<Node>, Vec<Node>) = all(legal, "ID").chain(registrations).chain(all(node, "GlobalID|ID")).chain(electronic.iter().copied()).partition(|n| !attribute(*n, "schemeID").is_empty());
    for id in with.into_iter().chain(without) {
        ids.take(if value(id).contains('@') { "EM" } else { attribute(id, "schemeID") }, &value(id));
    }
    ids.register(&of(node, &["Description"]));
    let contact = node.and_then(|n| at(n, &["DefinedTradeContact"]));
    let mail = electronic.iter().map(|n| value(*n)).find(|v| v.contains('@')).unwrap_or_else(|| of(contact, &["EmailURIUniversalCommunication", "URIID|CompleteNumber"]));
    let name = Some(r.one_line(node, &["Name"])).filter(|n| !n.is_empty()).unwrap_or_else(|| r.one_line(legal, &["TradingBusinessName"]));
    party(name, r.one_line(contact, &["PersonName"]), address, ids.list, r.cut_to(mail, LONGEST_NAME))
}

/// OASIS UBL 2.1, an invoice or a credit note.
fn ubl(root: Node) -> EInvoice {
    let supplier = at(root, &["AccountingSupplierParty", "Party"]);
    let customer = at(root, &["AccountingCustomerParty", "Party"]);
    let sums = at(root, &["LegalMonetaryTotal"]);
    let due = sums.and_then(|s| at(s, &["PayableAmount"]));
    let r = Reading::of([text(root, &["DocumentCurrencyCode"]), due.map(|d| attribute(d, "currencyID").to_string()).unwrap_or_default()]);
    let party_name = |party: Option<Node>| Some(r.name(party, &["PartyName", "Name"])).filter(|n| !n.is_empty()).unwrap_or_else(|| r.name(party, &["PartyLegalEntity", "RegistrationName"]));
    let means = at(root, &["PaymentMeans"]);
    // The creditor's identifier (EN 16931, BT-90): a party identification of scheme "SEPA".
    let creditor = [supplier, at(root, &["PayeeParty"])]
        .into_iter()
        .flat_map(|party| all(party, "PartyIdentification"))
        .filter_map(|id| at(id, &["ID"]))
        .find(|id| attribute(*id, "schemeID").eq_ignore_ascii_case("SEPA"))
        .map(|id| r.cut_to(value(id), LONGEST_NAME))
        .unwrap_or_default();
    // The tax in the invoice's currency: a second total may say it in the seller's.
    let tax_totals: Vec<Node> = all(Some(root), "TaxTotal").filter(|t| at(*t, &["TaxAmount"]).is_some_and(|a| r.ours(a))).collect();
    let totals = Totals {
        lines: r.amount(sums, "LineExtensionAmount"),
        discounts: r.amount(sums, "AllowanceTotalAmount"),
        charges: r.amount(sums, "ChargeTotalAmount"),
        net: r.amount(sums, "TaxExclusiveAmount"),
        tax: if tax_totals.is_empty() { None } else { tax_totals.iter().map(|t| r.amount(Some(*t), "TaxAmount")).sum() },
        gross: r.amount(sums, "TaxInclusiveAmount"),
        paid: r.amount(sums, "PrepaidAmount"),
        rounding: r.amount(sums, "PayableRoundingAmount"),
        due: r.amount(sums, "PayableAmount"),
    };
    let taxes = tax_totals.iter().flat_map(|t| all(Some(*t), "TaxSubtotal")).map(|n| {
        let category = at(n, &["TaxCategory"]);
        Tax {
            scheme: r.name(category, &["TaxScheme", "ID"]),
            category: r.name(category, &["ID"]),
            rate: r.decimal(category, &["Percent"]).or_else(|| r.decimal(Some(n), &["Percent"])),
            base: r.amount(Some(n), "TaxableAmount"),
            tax: r.amount(Some(n), "TaxAmount"),
            reason: r.words(category, &["TaxExemptionReason"]),
            reason_code: r.name(category, &["TaxExemptionReasonCode"]),
        }
    });
    let cites = all(Some(root), "BillingReference").flat_map(|b| all(Some(b), "InvoiceDocumentReference|CreditNoteDocumentReference")).map(|n| Cited { number: r.name(Some(n), &["ID"]), issued: day(&text(n, &["IssueDate"])) });
    let notes = all(Some(root), "Note").map(|n| {
        // "#PMT#words": the subject's code before the words, as France and EN 16931's binding write it.
        let whole = r.cut_to(value(n), LONGEST_TEXT);
        let (subject, text) = whole.strip_prefix('#').and_then(|rest| rest.split_once('#')).filter(|(code, _)| code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or(("", &whole));
        Note { text: text.trim().to_string(), subject: subject.to_string(), ..Note::default() }
    });
    let mut buyer_party = ubl_party(&r, customer);
    elsewhere(&mut buyer_party, ubl_address(&r, at(root, &["Delivery", "DeliveryLocation", "Address"])));
    let code = r.name(Some(root), &["InvoiceTypeCode|CreditNoteTypeCode"]);
    let credit = named(root, "CreditNote");
    EInvoice {
        number: r.name(Some(root), &["ID"]),
        issued: day(&text(root, &["IssueDate"])),
        due: day(&text(root, &["DueDate"])).or_else(|| day(&of(means, &["PaymentDueDate"]))),
        seller: party_name(supplier),
        buyer: party_name(customer),
        amount: totals.due,
        payment_reference: r.name(means, &["PaymentID"]),
        mandate: r.name(means, &["PaymentMandate", "ID"]),
        creditor,
        iban: r.name(means, &["PayeeFinancialAccount", "ID"]),
        kind: if credit { Kind::CreditNote } else { Kind::of(&code) },
        code,
        seller_party: ubl_party(&r, supplier),
        buyer_party,
        seller_trade_name: r.one_line(supplier, &["PartyName", "Name"]),
        lines: r.list(all(Some(root), "InvoiceLine|CreditNoteLine").map(|n| ubl_line(&r, n)), MOST_LINES),
        adjustments: r.list(all(Some(root), "AllowanceCharge").map(|n| ubl_adjustment(&r, n)), MOST),
        taxes: r.list(taxes, MOST),
        totals,
        cites: r.list(cites.filter(|c| !c.number.is_empty()), MOST),
        order: r.name(Some(root), &["OrderReference", "ID"]),
        notes: r.list(notes.filter(|n| !n.text.is_empty()), MOST),
        terms: r.words(Some(root), &["PaymentTerms", "Note"]),
        period_from: day(&text(root, &["InvoicePeriod", "StartDate"])),
        period_to: day(&text(root, &["InvoicePeriod", "EndDate"])),
        delivered: day(&text(root, &["Delivery", "ActualDeliveryDate"])),
        cut: r.cut.get(),
        currency: r.currency,
    }
}

fn ubl_line(r: &Reading, line: Node) -> Line {
    let item = at(line, &["Item"]);
    let quantity = at(line, &["InvoicedQuantity|CreditedQuantity"]);
    let tax = item.and_then(|i| at(i, &["ClassifiedTaxCategory"]));
    let price = at(line, &["Price"]);
    let (description, details) = named_or_described(r.words(item, &["Name"]), r.words(item, &["Description"]));
    Line {
        id: r.name(Some(line), &["ID"]),
        description,
        details,
        quantity: r.decimal(quantity, &[]),
        unit: quantity.map(|q| r.cut_to(attribute(q, "unitCode").to_string(), LONGEST_NAME)).unwrap_or_default(),
        price: r.decimal(price, &["PriceAmount"]),
        base: r.decimal(price, &["BaseQuantity"]),
        category: r.name(tax, &["ID"]),
        rate: r.decimal(tax, &["Percent"]),
        adjustments: r.list(all(Some(line), "AllowanceCharge").map(|n| ubl_adjustment(r, n)), MOST),
        amount: r.amount(Some(line), "LineExtensionAmount"),
    }
}

fn ubl_adjustment(r: &Reading, node: Node) -> Adjustment {
    let tax = at(node, &["TaxCategory"]);
    Adjustment {
        charge: truth(&text(node, &["ChargeIndicator"])),
        amount: r.amount(Some(node), "Amount"),
        reason: r.words(Some(node), &["AllowanceChargeReason"]),
        reason_code: r.name(Some(node), &["AllowanceChargeReasonCode"]),
        category: r.name(tax, &["ID"]),
        rate: r.decimal(tax, &["Percent"]),
    }
}

fn ubl_address(r: &Reading, place: Option<Node>) -> Address {
    let more = place.and_then(|p| at(p, &["AddressLine"]));
    let lines = [r.one_line(place, &["StreetName"]), r.one_line(place, &["AdditionalStreetName"]), r.one_line(more, &["Line"])];
    Address {
        lines: lines.into_iter().filter(|l| !l.is_empty()).collect(),
        postcode: r.one_line(place, &["PostalZone"]),
        city: r.one_line(place, &["CityName"]),
        country: r.one_line(place, &["Country", "IdentificationCode"]).to_uppercase(),
    }
}

fn ubl_party(r: &Reading, node: Option<Node>) -> Party {
    let address = ubl_address(r, node.and_then(|n| at(n, &["PostalAddress"])));
    let mut ids = Ids { reading: r, country: address.country.clone(), list: Vec::new() };
    let legal = node.and_then(|n| at(n, &["PartyLegalEntity"]));
    let own = all(legal, "CompanyID").chain(all(node, "PartyIdentification").filter_map(|p| at(p, &["ID"]))).chain(all(node, "EndpointID"));
    let (with, without): (Vec<Node>, Vec<Node>) = own.partition(|n| !attribute(*n, "schemeID").is_empty());
    for id in with {
        ids.take(attribute(id, "schemeID"), &value(id));
    }
    for tax in all(node, "PartyTaxScheme") {
        // A VAT number, unless it says another tax.
        let vat = matches!(text(tax, &["TaxScheme", "ID"]).to_ascii_uppercase().as_str(), "" | "VAT" | "VA");
        ids.take(if vat { "VA" } else { "FC" }, &text(tax, &["CompanyID"]));
    }
    for id in without {
        ids.take("", &value(id));
    }
    ids.register(&of(legal, &["CompanyLegalForm"]));
    let contact = node.and_then(|n| at(n, &["Contact"]));
    let mail = all(node, "EndpointID").filter(|n| attribute(*n, "schemeID").eq_ignore_ascii_case("EM")).map(value).next().unwrap_or_else(|| of(contact, &["ElectronicMail"]));
    let name = Some(r.one_line(legal, &["RegistrationName"])).filter(|n| !n.is_empty()).unwrap_or_else(|| r.one_line(node, &["PartyName", "Name"]));
    party(name, r.one_line(contact, &["Name"]), address, ids.list, r.cut_to(mail, LONGEST_NAME))
}

/// A stream that may be an embedded file: what its dictionary says, and where its data is.
struct Embedded {
    object: u32,
    typed: bool,
    filters: Vec<String>,
    length: Option<usize>,
    start: usize,
    end: usize,
}

/// The embedded files of a PDF that begin as XML does, given to `read` until
/// it takes one: the newest writing of each object before the older ones (a
/// PDF changed in place keeps both), those typed as embedded files first.
/// Their inflated sizes are counted together (`LARGEST`).
fn embedded_files<T>(pdf: &[u8], mut read: impl FnMut(Vec<u8>) -> Option<T>) -> Option<T> {
    let mut newest = std::collections::HashMap::new();
    let mut found = streams(pdf, &mut newest);
    found.sort_by_key(|e| (newest.get(&e.object) != Some(&e.start), !e.typed));
    let mut left = LARGEST;
    for file in &found {
        // Read to the stream's `/Length` when its dictionary writes it:
        // compressed data may end with a byte that reads as a line's end.
        // Else, or when that does not read, up to "endstream": what follows
        // the compressed data, or the XML, is a line's end.
        let to_end = &pdf[file.start..file.end];
        let by_length = file.length.and_then(|n| to_end.get(..n));
        let inflated = by_length.into_iter().chain([to_end]).find_map(|data| decoded(data, &file.filters, &mut left));
        if let Some(taken) = inflated.and_then(&mut read) {
            return Some(taken);
        }
    }
    None
}

/// Every stream of a PDF that may be an embedded file; `newest`, the last
/// place each object that is a stream is written at.
fn streams(pdf: &[u8], newest: &mut std::collections::HashMap<u32, usize>) -> Vec<Embedded> {
    let find = |needle: &[u8], from: usize| pdf.get(from..).and_then(|rest| rest.windows(needle.len()).position(|w| w == needle)).map(|at| at + from);
    let mut out = Vec::new();
    let mut from = 0;
    let mut looked = 0;
    while let Some(keyword) = find(b"stream", from) {
        from = keyword + 6;
        // Its dictionary ends just before ("endstream" is no stream's start).
        let head = pdf[keyword.saturating_sub(4096)..keyword].trim_ascii_end();
        if !head.ends_with(b">>") {
            continue;
        }
        looked += 1;
        if looked > MOST_STREAMS {
            break;
        }
        let Some((object, dictionary)) = object_start(head) else { continue };
        let mut start = keyword + 6;
        if pdf.get(start) == Some(&b'\r') {
            start += 1;
        }
        if pdf.get(start) == Some(&b'\n') {
            start += 1;
        }
        newest.insert(object, start);
        let dictionary = String::from_utf8_lossy(dictionary);
        let compact: String = dictionary.chars().filter(|c| !c.is_whitespace()).collect();
        // Its type may be left out (ISO 32000, table 44).
        let typed = compact.contains("/Type/EmbeddedFile");
        if !typed && compact.contains("/Type/") {
            continue;
        }
        let Some(filters) = filters(&compact) else { continue };
        // Without a type it may be a picture or a page: only what is told apart at its first bytes.
        if !typed && !filters.is_empty() && filters != ["FlateDecode"] {
            continue;
        }
        let Some(end) = find(b"endstream", start) else { break };
        out.push(Embedded { object, typed, filters, length: direct_length(&dictionary), start, end });
        from = end + 9;
    }
    out
}

/// The object a stream's head is in, "12 0 obj": its number, and what follows.
fn object_start(head: &[u8]) -> Option<(u32, &[u8])> {
    let mut end = head.len();
    while let Some(at) = head[..end].windows(3).rposition(|w| w == b"obj") {
        // Its generation, then its number, backwards.
        let number = |before: &[u8]| {
            let before = before.trim_ascii_end();
            let digits = before.iter().rev().take_while(|b| b.is_ascii_digit()).count();
            (digits > 0).then_some((before.len() - digits, before.len()))
        };
        if let Some((generation, _)) = number(&head[..at])
            && let Some((first, last)) = number(&head[..generation])
            && let Some(object) = std::str::from_utf8(&head[first..last]).ok().and_then(|n| n.parse().ok())
        {
            return Some((object, &head[at + 3..]));
        }
        end = at;
    }
    None
}

/// The filters a dictionary without its spaces names, in order; none when a
/// predictor was applied, which no writer does to a file. A reference to them
/// is taken for Flate, the one in use.
fn filters(compact: &str) -> Option<Vec<String>> {
    let predicted = compact.split("/Predictor").skip(1).any(|rest| rest.split(|c: char| !c.is_ascii_digit()).next() != Some("1"));
    if predicted {
        return None;
    }
    let names = |text: &str| text.split('/').skip(1).map(str::to_string).collect::<Vec<_>>();
    let Some((_, rest)) = compact.split_once("/Filter") else { return Some(Vec::new()) };
    Some(match rest.chars().next() {
        Some('[') => names(rest.split(']').next().unwrap_or("")),
        Some('/') => vec![rest[1..].split(['/', '<', '>', '[', ']', '(']).next().unwrap_or("").to_string()],
        _ => vec!["FlateDecode".into()],
    })
}

/// Whether bytes begin as an XML file does, its marks and spaces aside.
fn begins_as_xml(bytes: &[u8]) -> bool {
    let rest = [&b"\xef\xbb\xbf"[..], b"\xff\xfe", b"\xfe\xff"].iter().find_map(|mark| bytes.strip_prefix(*mark)).unwrap_or(bytes);
    rest.trim_ascii_start().strip_prefix(b"\0").unwrap_or(rest.trim_ascii_start()).starts_with(b"<")
}

/// A stream's data behind its filters, when it begins as XML: what it
/// inflates to, read or not, is taken off `left`. None when it is no XML, does
/// not inflate, or is larger than what is left.
fn decoded(data: &[u8], filters: &[String], left: &mut usize) -> Option<Vec<u8>> {
    use std::io::Read;
    match filters {
        [] => (begins_as_xml(data) && data.len() <= *left).then(|| {
            *left -= data.len();
            data.to_vec()
        }),
        [one] if one == "FlateDecode" => {
            let mut stream = flate2::read::ZlibDecoder::new(data);
            let mut file = Vec::new();
            // A few bytes tell most streams that are no XML (pages, fonts).
            stream.by_ref().take(64).read_to_end(&mut file).ok()?;
            if !begins_as_xml(&file) {
                return None;
            }
            let whole = stream.take(*left as u64).read_to_end(&mut file);
            let fits = file.len() <= *left;
            *left = left.saturating_sub(file.len());
            whole.ok().filter(|_| fits).map(|_| file)
        }
        several => {
            use lopdf::{Object, Stream, dictionary};
            let names: Vec<Object> = several.iter().map(|name| Object::Name(name.clone().into_bytes())).collect();
            let most = (*left).min(LARGEST_CHAINED);
            let file = Stream::new(dictionary! { "Filter" => names }, data.to_vec()).decompressed_content_with_limit(most);
            // What each filter made between is not known: each such file counts for some.
            *left = left.saturating_sub(file.as_ref().map_or(0, Vec::len).max(CHAINED_COST));
            file.ok().filter(|f| begins_as_xml(f))
        }
    }
}

/// A stream dictionary's `/Length` when it is written there as a number;
/// None when it is a reference to another object (`/Length 12 0 R`) or
/// missing. `/Length1`, a font's, is another key.
fn direct_length(dictionary: &str) -> Option<usize> {
    let mut rest = dictionary;
    while let Some(at) = rest.find("/Length") {
        rest = &rest[at + "/Length".len()..];
        if rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            continue;
        }
        let value = rest.trim_start();
        let digits = value.len() - value.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let after = value[digits..].trim_start();
        if digits == 0 || after.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        return value[..digits].parse().ok();
    }
    None
}

#[cfg(test)]
#[path = "einvoice_tests.rs"]
mod whole_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const CII: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100" xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">
  <rsm:ExchangedDocument>
    <ram:ID>FA-2026-0042</ram:ID>
    <ram:IssueDateTime><udt:DateTimeString format="102">20261102</udt:DateTimeString></ram:IssueDateTime>
  </rsm:ExchangedDocument>
  <rsm:SupplyChainTradeTransaction>
    <ram:ApplicableHeaderTradeAgreement>
      <ram:SellerTradeParty><ram:Name>Énergie Exemple</ram:Name></ram:SellerTradeParty>
      <ram:BuyerTradeParty><ram:Name>Camille Exemple</ram:Name></ram:BuyerTradeParty>
    </ram:ApplicableHeaderTradeAgreement>
    <ram:ApplicableHeaderTradeSettlement>
      <ram:CreditorReferenceID>FR12ZZZ123456</ram:CreditorReferenceID>
      <ram:PaymentReference>CLT-778899</ram:PaymentReference>
      <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>
      <ram:SpecifiedTradeSettlementPaymentMeans><ram:PayeePartyCreditorFinancialAccount><ram:IBANID>FR7600000000000000000000000</ram:IBANID></ram:PayeePartyCreditorFinancialAccount></ram:SpecifiedTradeSettlementPaymentMeans>
      <ram:SpecifiedTradePaymentTerms>
        <ram:DueDateDateTime><udt:DateTimeString format="102">20261120</udt:DateTimeString></ram:DueDateDateTime>
        <ram:DirectDebitMandateID>RUM-EX-0001</ram:DirectDebitMandateID>
      </ram:SpecifiedTradePaymentTerms>
      <ram:SpecifiedTradeSettlementHeaderMonetarySummation>
        <ram:GrandTotalAmount>84.20</ram:GrandTotalAmount>
        <ram:DuePayableAmount>84.20</ram:DuePayableAmount>
      </ram:SpecifiedTradeSettlementHeaderMonetarySummation>
    </ram:ApplicableHeaderTradeSettlement>
  </rsm:SupplyChainTradeTransaction>
</rsm:CrossIndustryInvoice>"#;

    /// A PDF holding `xml` as an embedded file, Flate-compressed, as a Factur-X writer makes it.
    fn pdf_with(xml: &str) -> Vec<u8> {
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(xml.as_bytes()).unwrap();
        let data = z.finish().unwrap();
        let mut pdf = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n5 0 obj\n<< /Type /EmbeddedFile /Subtype /text#2Fxml /Filter /FlateDecode /Length ".to_vec();
        pdf.extend(format!("{} >>\nstream\r\n", data.len()).bytes());
        pdf.extend(&data);
        pdf.extend(b"\r\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
        pdf
    }

    /// A Factur-X invoice: its number, amounts, days, parties and the keys a bank's line will carry.
    #[test]
    fn a_factur_x_pdf_says_its_invoice() {
        let invoice = from_pdf(&pdf_with(CII)).expect("an invoice");
        assert_eq!((invoice.number.as_str(), invoice.amount, invoice.due, invoice.issued), ("FA-2026-0042", Some(Money(8420)), "2026-11-20".parse().ok(), "2026-11-02".parse().ok()));
        assert_eq!((invoice.seller.as_str(), invoice.currency.as_str()), ("Énergie Exemple", "EUR"));
        assert_eq!(invoice.references(), vec!["ics:FR12ZZZ123456", "ref:CLT778899", "ref:FA20260042", "rum:RUMEX0001"]);
        // A PDF with nothing embedded, or something else embedded: none.
        assert_eq!(from_pdf(b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\n"), None);
        assert_eq!(from_pdf(&pdf_with("<note>hello</note>")), None);
    }

    /// A stream is read to its `/Length`: compressed data whose last byte
    /// reads as a line's end stays whole; a length that is a reference
    /// falls back to the line before "endstream".
    #[test]
    fn a_stream_is_read_to_its_length() {
        use std::io::Write;
        let deflated = |text: &str| {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(text.as_bytes()).unwrap();
            z.finish().unwrap()
        };
        let xml = (0..100_000).map(|n| format!("{CII}<!-- {n} -->")).find(|x| deflated(x).last() == Some(&b'\n')).expect("an XML whose stream ends with a line feed");
        assert_eq!(from_pdf(&pdf_with(&xml)).map(|i| i.number), Some("FA-2026-0042".into()));
        assert_eq!((direct_length("<< /Length 1741 /Type /EmbeddedFile >>"), direct_length("<</Length 12 0 R>>"), direct_length("<< /Length1 900 /Length 31 >>")), (Some(1741), None, Some(31)));
    }

    #[test]
    fn a_ubl_invoice_says_the_same() {
        let ubl = r#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">
  <cbc:ID>INV-7781</cbc:ID><cbc:IssueDate>2026-11-01</cbc:IssueDate><cbc:DueDate>2026-12-01</cbc:DueDate><cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>
  <cac:AccountingSupplierParty><cac:Party><cac:PartyIdentification><cbc:ID schemeID="SEPA">FR99ZZZ654321</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>Hébergeur Exemple</cbc:Name></cac:PartyName></cac:Party></cac:AccountingSupplierParty>
  <cac:PaymentMeans><cbc:PaymentMeansCode>58</cbc:PaymentMeansCode><cbc:PaymentID>HOST-2026-11</cbc:PaymentID></cac:PaymentMeans>
  <cac:LegalMonetaryTotal><cbc:PayableAmount currencyID="EUR">12.00</cbc:PayableAmount></cac:LegalMonetaryTotal>
</Invoice>"#;
        let invoice = from_xml(ubl).unwrap();
        assert_eq!((invoice.number.as_str(), invoice.amount, invoice.due, invoice.seller.as_str(), invoice.creditor.as_str()), ("INV-7781", Some(Money(1200)), "2026-12-01".parse().ok(), "Hébergeur Exemple", "FR99ZZZ654321"));
        assert!(invoice.references().contains(&"ref:HOST202611".to_string()));
    }
}
