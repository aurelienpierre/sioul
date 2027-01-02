// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Mail about money: a payment made or received, a bill, an order, a refund.
//!
//! Read from the subject, then the start of the text, in French and English:
//! the payment is stated at the top, and footers say things like "vous avez
//! reçu ce message". A detection only proposes a budget line; nothing counts
//! until a rule, or you, says so (docs/accounting.md). Newsletters, activity
//! reports and shipping notices are not payments: a subject that says a
//! parcel (the rules' `kinds.parcel`) is read for no payment. The words looked for are
//! the `payments` and `money` lists of the word packs in use, with your
//! changes (`words::Payments`, docs/words.md).

use crate::card::Card;
use crate::money::{self, Amount};
use crate::text::{Indexed, find_word, fold};
use crate::words::Words;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PaymentKind {
    /// Money that came in: a payment, a donation, a payout.
    Received,
    /// A payment you made: a receipt, a debit, a bill settled.
    Paid,
    /// A merchant's order confirmation: often the same payment a processor reports.
    Order,
    /// A bill to pay.
    Bill,
    /// Money given back.
    Refund,
}

impl PaymentKind {
    /// Money in or out.
    pub fn is_credit(self) -> bool {
        matches!(self, PaymentKind::Received | PaymentKind::Refund)
    }

    /// The word for it, as an id the translator knows ("kind-received").
    pub fn message_id(self) -> &'static str {
        match self {
            PaymentKind::Received => "kind-received",
            PaymentKind::Paid => "kind-paid",
            PaymentKind::Order => "kind-order",
            PaymentKind::Bill => "kind-bill",
            PaymentKind::Refund => "kind-refund",
        }
    }
}

/// What a message says about money.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    pub kind: PaymentKind,
    /// Without sign: the kind gives the direction. None when the message gives no amount
    /// (a bill to read in a customer space).
    pub amount: Option<Amount>,
    /// Who paid or was paid, as the message names them; else the sender.
    pub party: String,
    /// Money in: the fee the message says the processor kept, without sign
    /// (`Payments::fee`), when it states one; checked against the amount and
    /// the net, never guessed.
    pub fee: Option<Amount>,
    /// Money in: what arrives after the fees, when the message states it (`Payments::net`).
    pub net: Option<Amount>,
}

/// Characters of the text read: the payment is stated at the top.
const READ: usize = 2500;

/// What a message says about money, if it says something: subjects about
/// money that are no payment left out (`Payments::not_payments`), then the
/// phrases of each kind, tried in this order: a refund, a payment made,
/// money received, an order, a bill (a receipt "pour votre paiement" must not
/// be read as a payment received, nor the settlement of a bill as the bill).
pub fn detect(words: &Words, card: &Card) -> Option<Payment> {
    if card.is_list {
        return None;
    }
    let start: String = card.excerpt.chars().take(READ).collect();
    let kind = kind_of(words, card, &start)?;
    Some(read(words, card, kind, &start))
}

/// The amount stated at the top of a message about a payment, whatever kind it is
/// (a refused one is none of `detect`'s), a list's mail too; none when it states none.
pub fn amount_of(words: &Words, card: &Card) -> Option<Amount> {
    read(words, card, PaymentKind::Paid, &start(card)).amount
}

/// The kind a message's subject, then the top of its text (`start`), says.
/// None for a subject about money that is no payment (`not_payments`), or
/// one that says a parcel (`kinds.parcel`, as the rules' kinds read it): a
/// shipping notice recaps the order's payment or links its invoice, and is
/// no second payment nor a bill (data-loss brief 2, 28 December 2026). The
/// text's top is never read for that veto: an order's confirmation often
/// names its delivery. A bill read in the text alone, under a subject naming
/// an order (`order_words`), is that order's invoice: an order, not a bill
/// to pay; unless the text says money is still due (`bill_due`).
fn kind_of(words: &Words, card: &Card, start: &str) -> Option<PaymentKind> {
    let subject = Indexed::new(fold(&card.subject));
    if words.payments.not_payments.iter().any(|p| find_word(&subject, p, 0).is_some()) {
        return None;
    }
    // The subject's own money words first: a refund or a bill whose subject also holds a parcel
    // phrase (« Your refund for order #4417 is on its way », « Invoice for your Premium package »)
    // stays one; the parcel's veto counts only when the subject names no payment (review 101 R101-11).
    let unmade = not_made(words, &subject);
    if let Some(kind) = kind_in(words, &subject).or_else(|| paid_in_subject(words, &subject).filter(|_| !unmade)) {
        return Some(kind);
    }
    if words.kinds.said_in(&card.subject, &words.kinds.parcel) {
        return None;
    }
    order_subject(words, &subject).or_else(|| {
        let start = Indexed::new(fold(start));
        // « Payment for your order failed »: its text's « your receipt » pays nothing either.
        let kind = kind_in(words, &start).filter(|k| !(unmade && *k == PaymentKind::Paid))?;
        let an_order = words.payments.order_words.iter().any(|w| find_word(&subject, w, 0).is_some());
        // An order waiting for its payment (« Montant à régler … avant le 5 janvier ») stays a bill
        // to pay: only an invoice's own words make it the order's invoice (review 101 R101-12).
        // A zero right after the words (« Montant à régler : 0,00 € », "Balance due: $0.00") is an
        // order paid already: nothing due (review R103e-14).
        let due = words.payments.bill_due.iter().any(|w| start.find(w, 0).is_some_and(|(_, end)| !zero_after(&start, end)));
        Some(if kind == PaymentKind::Bill && an_order && !due { PaymentKind::Order } else { kind })
    })
}

/// Whether the amount that follows `end` in a folded text, past spaces, a
/// colon and a currency sign, is zero ("€0.00", "0,00 €", "0"). False when
/// a word comes before any digit, or when none follows.
fn zero_after(text: &[char], end: usize) -> bool {
    let mut digits = String::new();
    for &c in text.iter().skip(end).take(24) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if digits.is_empty() && (c == ' ' || c == ':' || c == '\u{a0}' || c == '\u{202f}' || matches!(c, '€' | '$' | '£')) {
            continue;
        } else if !digits.is_empty() && matches!(c, ',' | '.' | ' ' | '\u{a0}' | '\u{202f}') {
            continue;
        } else {
            break;
        }
    }
    !digits.is_empty() && digits.chars().all(|c| c == '0')
}

/// The kind alone of a list's message about money, read as `detect` reads
/// any other (its subject, then the top of its text): a receipt, an order or
/// a bill sent through a mailing platform. `detect` itself reads no list's
/// mail, so budgets propose nothing from it; this kind serves the lists'
/// ink and the rules' kinds only (`wiring::message::kinds_in`), asked for a
/// sender something proves (the owner's rule of 16 December 2026: a
/// purchase is never a newsletter, whatever its headers).
pub fn kind_of_list(words: &Words, card: &Card) -> Option<PaymentKind> {
    if !card.is_list {
        return None;
    }
    let start: String = card.excerpt.chars().take(READ).collect();
    kind_of(words, card, &start)
}

/// The amount and the party, for a message known to be about money (a rule says so).
/// The party comes from the sentence stating the payment, else from a receipt's
/// label ("Paiement à" and the name under it), else it is the sender.
pub fn read(words: &Words, card: &Card, kind: PaymentKind, start: &str) -> Payment {
    let found = money::payment_amount(&words.money, &card.subject, start);
    let party = money::stated_amount(&words.money, start)
        .and_then(|f| party(&words.payments.leads, &f.after))
        .or_else(|| labelled_party(words, start, kind))
        .unwrap_or_else(|| card.sender().to_string());
    let amount = found.map(|f| Amount { money: f.amount.money.abs(), currency: f.amount.currency });
    let (fee, net) = if kind == PaymentKind::Received { fee_and_net(words, start, amount.as_ref()) } else { (None, None) };
    Payment { kind, amount, party, fee, net }
}

/// The fee and the net a processor's mail about money received states, each
/// on its label's line or the next (`Payments::fee`, `Payments::net`), in the
/// amount's currency; one found gives the other, and both must add up with
/// the amount (the gross): what does not is left out, never guessed. Only
/// for money in: an order's "frais de port" are no processor's fee.
fn fee_and_net(words: &Words, start: &str, amount: Option<&Amount>) -> (Option<Amount>, Option<Amount>) {
    let Some(gross) = amount.filter(|a| a.money.cents() > 0) else { return (None, None) };
    let in_currency = |a: Amount| (a.currency == gross.currency).then(|| Amount { money: a.money.abs(), currency: a.currency });
    let fee = money::labelled_amount(&words.payments.fee, start).and_then(in_currency).filter(|f| f.money < gross.money);
    let net = money::labelled_amount(&words.payments.net, start).and_then(in_currency).filter(|n| n.money < gross.money && n.money.cents() > 0);
    let currency = gross.currency;
    match (fee, net) {
        (Some(fee), Some(net)) if fee.money + net.money == gross.money => (Some(fee), Some(net)),
        (Some(_), Some(_)) => (None, None),
        (Some(fee), None) => (Some(fee.clone()), Some(Amount { money: gross.money - fee.money, currency })),
        (None, Some(net)) => (Some(Amount { money: gross.money - net.money, currency }), Some(net)),
        (None, None) => (None, None),
    }
}

/// What a text of a phone says about money (docs/texts.md, "A text is an
/// object": Add ▸ A payment, from what the text says): its words read as a
/// message's start is, with no subject; a payment made when they name no
/// kind. The party the sentence stating the amount names, else the one under
/// a receipt's label, else `who`, whom the text is with.
pub fn of_words(words: &Words, text: &str, who: &str) -> Payment {
    let start: String = text.chars().take(READ).collect();
    let kind = kind_in(words, &Indexed::new(fold(&start))).unwrap_or(PaymentKind::Paid);
    let found = money::payment_amount(&words.money, "", &start);
    let party = money::stated_amount(&words.money, &start)
        .and_then(|f| party(&words.payments.leads, &f.after))
        .or_else(|| labelled_party(words, &start, kind))
        .unwrap_or_else(|| who.to_string());
    let amount = found.map(|f| Amount { money: f.amount.money.abs(), currency: f.amount.currency });
    Payment { kind, amount, party, fee: None, net: None }
}

/// Receipts set who was paid, or who paid, under a label: "Paiement à" then "Exemple Web".
fn labelled_party(words: &Words, text: &str, kind: PaymentKind) -> Option<String> {
    let labels: Vec<String> = if kind.is_credit() { &words.payments.from } else { &words.payments.to }.iter().map(|w| crate::words::folded(w)).collect();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.windows(2).find_map(|pair| {
        let label: String = fold(pair[0]).into_iter().collect();
        let label = label.trim_end_matches([':', ' ', '\u{a0}', '\u{202f}']);
        let name = pair[1];
        (labels.iter().any(|l| l == label) && name.chars().count() <= 60 && !name.contains('@')).then(|| name.to_string())
    })
}

/// The transaction number a processor's message states under its label
/// (`Payments::transaction`: "Numéro de transaction", "Transaction ID"): the
/// first run of letters and digits, 8 to 40 long and holding a digit, after
/// the label on its line, else at the start of the next line. Its export
/// gives the same payment the same id (docs/accounting.md, "A processor's
/// message counts by itself"). None when the message states none.
pub fn transaction(words: &Words, text: &str) -> Option<String> {
    let labels: Vec<&String> = words.payments.transaction.iter().filter(|l| !l.trim().is_empty()).collect();
    if labels.is_empty() {
        return None;
    }
    let id = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        (word.len() >= 8 && word.len() <= 40 && word.chars().all(|c| c.is_ascii_alphanumeric()) && word.chars().any(|c| c.is_ascii_digit())).then(|| word.to_ascii_uppercase())
    };
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    for (at, line) in lines.iter().enumerate() {
        let folded = fold(line);
        let Some(end) = labels.iter().filter_map(|l| find_word(&folded, l.trim(), 0).map(|start| start + fold(l.trim()).len())).min() else { continue };
        // After the label on its line: the folded text keeps one character for each.
        let after: String = line.chars().skip(end).collect();
        if let Some(found) = after.split_whitespace().find_map(id) {
            return Some(found);
        }
        if let Some(found) = lines.get(at + 1).and_then(|next| next.split_whitespace().next()).and_then(id) {
            return Some(found);
        }
    }
    None
}

/// The start of a message's text, as `detect` reads it.
pub fn start(card: &Card) -> String {
    card.excerpt.chars().take(READ).collect()
}

/// An attachment read for an invoice's own data is no larger.
const INVOICE_LARGEST: usize = 10 * 1024 * 1024;

/// What a message's attached invoice says of itself, when it carries its
/// data (`einvoice`: a Factur-X PDF, a UBL or CII XML): read from the message
/// once per run of Sioul, by its file, then remembered.
pub fn invoice_of(card: &Card) -> Option<crate::einvoice::EInvoice> {
    use mail_parser::MimeHeaders;
    use std::sync::{Mutex, OnceLock};
    static READ: OnceLock<Mutex<std::collections::HashMap<std::path::PathBuf, Option<crate::einvoice::EInvoice>>>> = OnceLock::new();
    let carries = card.attachments.iter().any(|name| {
        let name = name.to_ascii_lowercase();
        name.ends_with(".pdf") || name.ends_with(".xml")
    });
    let path = card.path.as_ref().filter(|_| carries)?;
    let read = READ.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    if let Some(known) = read.lock().ok().and_then(|r| r.get(path).cloned()) {
        return known;
    }
    let found = crate::files::read(path).ok().filter(|raw| raw.len() <= 4 * INVOICE_LARGEST).and_then(|raw| {
        let message = mail_parser::MessageParser::default().parse(&raw)?;
        message.attachments().filter(|part| part.contents().len() <= INVOICE_LARGEST).find_map(|part| {
            let name = part.attachment_name().unwrap_or("").to_ascii_lowercase();
            let bytes = part.contents();
            if name.ends_with(".xml") {
                std::str::from_utf8(bytes).ok().and_then(crate::einvoice::from_xml)
            } else if name.ends_with(".pdf") || bytes.starts_with(b"%PDF") {
                crate::einvoice::from_pdf(bytes)
            } else {
                None
            }
        })
    });
    if let Ok(mut r) = read.lock() {
        r.insert(path.clone(), found.clone());
    }
    found
}

/// How many instalments a message says a purchase is paid in ("en 3 fois",
/// "in 4 instalments": `Payments::instalments`, "#" standing for the number).
pub fn instalments(words: &Words, text: &str) -> Option<u32> {
    let folded: String = fold(text).into_iter().collect();
    words.payments.instalments.iter().map(|t| crate::words::folded(t)).filter(|t| t.contains('#')).find_map(|template| {
        let pattern = template.split('#').map(regex::escape).collect::<Vec<_>>().join(r"(\d{1,2})");
        let found = regex::Regex::new(&format!(r"(?:^|\W){pattern}(?:\W|$)")).ok()?.captures(&folded)?;
        found.get(1)?.as_str().parse::<u32>().ok().filter(|n| (2..=24).contains(n))
    })
}

fn kind_in(words: &Words, folded: &Indexed) -> Option<PaymentKind> {
    let p = &words.payments;
    [(PaymentKind::Refund, &p.refund), (PaymentKind::Paid, &p.paid), (PaymentKind::Received, &p.received), (PaymentKind::Order, &p.order), (PaymentKind::Bill, &p.bill)]
        .into_iter()
        .find(|(_, phrases)| phrases.iter().any(|w| folded.find(w, 0).is_some()))
        .map(|(kind, _)| kind)
}

/// Whether a message's subject itself says money was received (`kind_in`
/// over the subject alone: a refund or a payment made named there wins, as
/// `kind_of` reads it). A payment service's money request carries « paiement
/// reçu » and a transaction number in its text while nothing was received:
/// the subject alone tells it apart (review of the money R-MONEY-2). A
/// subject that says money is asked (`Payments::requested`: « vous a envoyé
/// une demande de paiement », "sent you a money request") is never money
/// received, whatever the requester's name, which they choose, says
/// (« Paiement reçu 500 EUR vous a envoyé une demande de paiement »,
/// review R103e-10).
pub fn received_in_subject(words: &Words, subject: &str) -> bool {
    let folded = fold(subject);
    let asked = words.payments.requested.iter().any(|w| find_word(&folded, w, 0).is_some());
    !asked && kind_in(words, &Indexed::new(folded)) == Some(PaymentKind::Received)
}

/// Whether a message's subject is your bank saying it took your transfer in
/// (`Payments::transfer`): a payment made, which may settle one planned weeks
/// later, of its amount exactly (`movements::acts::join_mails`).
pub fn is_transfer(words: &Words, subject: &str) -> bool {
    let folded = fold(subject);
    words.payments.transfer.iter().any(|w| find_word(&folded, w, 0).is_some())
}

/// A payment made, said by the subject alone (`Payments::paid_in_subject`,
/// `Payments::transfer`): the same words in a text may tell of one waiting.
fn paid_in_subject(words: &Words, folded: &[char]) -> Option<PaymentKind> {
    let said = |list: &[String]| list.iter().any(|w| find_word(folded, w, 0).is_some());
    (said(&words.payments.paid_in_subject) || said(&words.payments.transfer)).then_some(PaymentKind::Paid)
}

/// Whether a subject says the payment it names was not made: refused, failed,
/// cancelled or still waiting, by the words a bank writes as a row's status
/// (`BankWords::skipped`, `BankWords::pending`, each the start of a word:
/// "cancel" reads "cancelled") or a refused payment's own (`kinds.payment_refused`).
fn not_made(words: &Words, folded: &[char]) -> bool {
    let starts_a_word = |w: &str| {
        let w: Vec<char> = crate::words::folded(w).chars().collect();
        !w.is_empty() && (0..folded.len()).any(|i| (i == 0 || !folded[i - 1].is_alphanumeric()) && folded[i..].starts_with(&w))
    };
    words.bank.skipped.iter().chain(&words.bank.pending).any(|w| starts_a_word(w)) || words.kinds.payment_refused.iter().any(|w| find_word(folded, &crate::words::folded(w), 0).is_some())
}

/// "Commande FR000000 confirmée": the order and its confirmation, apart.
fn order_subject(words: &Words, folded: &[char]) -> Option<PaymentKind> {
    let said = |list: &[String]| list.iter().any(|w| find_word(folded, w, 0).is_some());
    (said(&words.payments.order_words) && said(&words.payments.confirmed_words)).then_some(PaymentKind::Order)
}

/// Who the payment went to or came from, in what follows its amount: "à Exemple
/// Retail.", "en faveur de SHOP", "de Jean Exemple (jean@example.org)".
/// `leads`: the words before the name (`Payments::leads`), the longest tried
/// first ("de la part de" before "de"), a space after each.
fn party(leads: &[String], after: &str) -> Option<String> {
    let mut leads: Vec<&str> = leads.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    leads.sort_by_key(|l| std::cmp::Reverse(l.chars().count()));
    let rest = leads.iter().find_map(|lead| after.strip_prefix(lead).and_then(|r| r.strip_prefix(' ')))?.trim();
    // A payer known only by an address: "de (shop@example.org)".
    let inside = rest.strip_prefix(['(', '<']).and_then(|r| r.split([')', '>']).next());
    let name = inside.unwrap_or_else(|| rest.split(['(', '<', ',', '\n']).next().unwrap_or("")).trim().trim_end_matches('.').trim();
    (!name.is_empty() && name.chars().count() <= 60).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What mail says about money, with the packs built in and one payment
    /// processor's wording added, as its users add it (`words::with_processor`).
    fn detect(card: &Card) -> Option<Payment> {
        super::detect(&crate::words::with_processor(), card)
    }

    fn card(from: &str, subject: &str, body: &str) -> Card {
        let raw = format!("From: {from}\r\nSubject: {subject}\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n");
        Card::from_bytes(raw.as_bytes()).unwrap()
    }

    const PAY: &str = "Pay Exemple <service@pay.example>";

    fn cents(p: &Payment) -> Option<i64> {
        p.amount.as_ref().map(|a| a.money.cents())
    }

    /// A processor's own wording is no shipped word: its authorisation is read once added.
    #[test]
    fn a_processors_wording_once_added() {
        let authorised = card("Pay Exemple <service@pay.example>", "SHOP: 23,98 € EUR", "Vous avez autorisé un paiement de 23,98 € EUR en faveur de SHOP");
        assert_eq!(super::detect(&crate::words::Words::builtin(), &authorised), None);
        assert_eq!(detect(&authorised).map(|p| (p.kind, p.party)), Some((PaymentKind::Paid, "SHOP".to_string())));
        // A receipt in plain words is read with the packs alone.
        let paid = card("Shop <shop@example.org>", "Votre paiement", "Vous avez payé 387,00 € à Exemple Retail.");
        assert_eq!(super::detect(&crate::words::Words::builtin(), &paid).map(|p| p.kind), Some(PaymentKind::Paid));
    }

    #[test]
    fn payments_received_and_made() {
        let received = detect(&card(
            "Pay Exemple <service@pay.example>",
            "Notification de paiement reçu",
            "Vous avez reçu un paiement de €12,00 EUR de Jean Exemple (jean@example.org).\r\nVous avez reçu ce message car…",
        ))
        .unwrap();
        assert_eq!((received.kind, cents(&received), received.party.as_str()), (PaymentKind::Received, Some(1200), "Jean Exemple"));
        let paid = detect(&card("Pay Exemple <service@pay.example>", "Reçu pour votre paiement à Exemple Retail", "Vous avez payé 387,00 € EUR à Exemple Retail.\r\n307,50 €")).unwrap();
        assert_eq!((paid.kind, cents(&paid), paid.party.as_str()), (PaymentKind::Paid, Some(38700), "Exemple Retail"));
        let authorised = detect(&card("Pay Exemple <service@pay.example>", "SHOP: 23,98 € EUR", "Vous avez autorisé un paiement de 23,98 € EUR en faveur de SHOP")).unwrap();
        assert_eq!((authorised.kind, cents(&authorised)), (PaymentKind::Paid, Some(2398)));
        let by_address = detect(&card("Pay Exemple <service@pay.example>", "Paiement reçu de shop@example.org", "Vous avez reçu un paiement de 500,00 € EUR de (shop@example.org).")).unwrap();
        assert_eq!(by_address.party, "shop@example.org");
    }

    #[test]
    fn orders_bills_and_settlements() {
        let order = detect(&card("Boutique <contact@shop.example>", "Commande FR1234 confirmée", "Sous-total\r\n76,50€\r\nTotal\r\n76,50€")).unwrap();
        assert_eq!((order.kind, cents(&order), order.party.as_str()), (PaymentKind::Order, Some(7650), "Boutique"));
        let bill = detect(&card("Opérateur <factures@telecom.example>", "Votre facture mobile est disponible", "Connectez-vous à votre espace.")).unwrap();
        assert_eq!((bill.kind, bill.amount), (PaymentKind::Bill, None));
        let settled = detect(&card("Opérateur <factures@telecom.example>", "Le règlement de votre facture a bien été effectué", "Merci.")).unwrap();
        assert_eq!(settled.kind, PaymentKind::Paid);
        let billed = detect(&card("Opérateur <factures@telecom.example>", "Votre facture est disponible", "Votre facture d'un montant de 29,99 € pour votre ligne est disponible.")).unwrap();
        assert_eq!((billed.kind, cents(&billed), billed.party.as_str()), (PaymentKind::Bill, Some(2999), "Opérateur"));
        let receipt = detect(&card(PAY, "Reçu de votre paiement", "Merci.\r\nPaiement de\r\nMoi Même\r\nPaiement à\r\nExemple Web\r\nshop@example.org\r\n84,99 € EUR\r\n-8,49 € EUR\r\n76,50 € EUR")).unwrap();
        assert_eq!((receipt.kind, cents(&receipt), receipt.party.as_str()), (PaymentKind::Paid, Some(7650), "Exemple Web"));
    }

    /// A text's words about money (Add ▸ A payment, from what the text says):
    /// the amount and the party they state, the kind they say; a payment made
    /// when they say none; whom the text is with when they name nobody.
    #[test]
    fn a_text_s_words_about_money() {
        let words = crate::words::Words::builtin();
        let paid = of_words(&words, "Vous avez payé 387,00 € à Exemple Retail.", "Noa Linden");
        assert_eq!((paid.kind, cents(&paid), paid.party.as_str()), (PaymentKind::Paid, Some(38700), "Exemple Retail"));
        let plain = of_words(&words, "Tu me dois 12,50 € pour le cinéma.", "Noa Linden");
        assert_eq!((cents(&plain), plain.party.as_str()), (Some(1250), "Noa Linden"));
        let none = of_words(&words, "À demain !", "Noa Linden");
        assert_eq!((none.kind, none.amount, none.party.as_str()), (PaymentKind::Paid, None, "Noa Linden"));
    }

    /// The bank's notice of your own transfer and a payment for an order are
    /// money paid, read by their words, never by their senders (the owner's
    /// report of 24 November 2026); a payee added, without an amount, is none.
    #[test]
    fn transfer_notices_and_payments_for_an_order() {
        let words = crate::words::Words::builtin();
        let transfer = card("Ma Banque <notifications@bank.example>", "Prise en compte de votre virement de 912,40 €", "Bonjour,\r\nVotre virement de 912,40 € vers EXEMPLE SA a bien été pris en compte.");
        let read = super::detect(&words, &transfer).unwrap();
        assert_eq!((read.kind, cents(&read)), (PaymentKind::Paid, Some(91_240)));
        assert!(is_transfer(&words, &transfer.subject));
        let sent = card("Bank <alerts@bank.example>", "Your transfer request has been received", "Your transfer of £320.00 to Example Ltd will leave today.");
        assert_eq!(super::detect(&words, &sent).map(|p| p.kind), Some(PaymentKind::Paid));
        assert!(is_transfer(&words, &sent.subject));
        // Read in the subject only, and only the bank taking a transfer in: a move to savings, an order still waiting, are none.
        let savings = card("Ma Banque <notifications@bank.example>", "Votre virement de 300,00 € vers votre livret", "Le virement est programmé.");
        assert!(!is_transfer(&words, &savings.subject) && super::detect(&words, &savings).map(|p| p.kind) != Some(PaymentKind::Paid));
        let waiting = card("Atelier <no-reply@atelier.example>", "Votre commande A-55120", "Le paiement de votre commande est en attente.");
        assert_ne!(super::detect(&words, &waiting).map(|p| p.kind), Some(PaymentKind::Paid));
        let order = card("Atelier <no-reply@atelier.example>", "Paiement de la commande A-55120 (96.15 EUR)", "Bonjour,\r\nVous trouverez votre reçu en pièce jointe.");
        let read = super::detect(&words, &order).unwrap();
        assert_eq!((read.kind, cents(&read)), (PaymentKind::Paid, Some(9_615)));
        assert!(!is_transfer(&words, &order.subject));
        let english = card("Shop <no-reply@shop.example>", "Payment for your order #5512", "Total: €42.50");
        assert_eq!(super::detect(&words, &english).map(|p| p.kind), Some(PaymentKind::Paid));
        // The same words for a payment that was not made pay nothing.
        for subject in ["Payment for your order #5512 failed", "Payment for order 5512: declined", "Payment for your order was cancelled", "Paiement de votre commande A-55120 refusé", "Paiement de la commande A-55120 en attente"] {
            let unpaid = card("Shop <no-reply@shop.example>", subject, "Total: €42.50. Your receipt will follow.");
            assert_ne!(super::detect(&words, &unpaid).map(|p| p.kind), Some(PaymentKind::Paid), "{subject}");
        }
        let payee = card("Ma Banque <notifications@bank.example>", "Votre liste de destinataires a changé", "Exemple SA figure désormais parmi vos destinataires.");
        assert_eq!(super::detect(&words, &payee), None);
        let received = card("Ma Banque <notifications@bank.example>", "Vous avez reçu un virement", "Vous avez reçu un virement de 64,00 €.");
        assert_eq!(super::detect(&words, &received).map(|p| p.kind), Some(PaymentKind::Received), "someone else's transfer is money in");
    }

    /// A processor's mail that states its fee or its net: both read, checked
    /// against what the payer paid; a fee that does not add up is left out;
    /// an order's shipping costs are no processor's fee.
    #[test]
    fn a_mails_own_fee_and_net() {
        let both = detect(&card(PAY, "Paiement reçu", "Vous avez reçu un paiement de 52,00 € EUR de Jean Exemple.\r\nFrais : -1,86 € EUR\r\nMontant net\r\n50,14 € EUR")).unwrap();
        assert_eq!((cents(&both), both.fee.map(|f| f.money.cents()), both.net.map(|n| n.money.cents())), (Some(5200), Some(186), Some(5014)));
        let net_only = detect(&card(PAY, "You received a payment", "You received a payment of €520.00 EUR from Client A.\r\nYou'll receive €504.57 EUR")).unwrap();
        assert_eq!((net_only.fee.map(|f| f.money.cents()), net_only.net.map(|n| n.money.cents())), (Some(1543), Some(50457)));
        let wrong = detect(&card(PAY, "Paiement reçu", "Vous avez reçu un paiement de 52,00 € EUR de Jean Exemple.\r\nFrais : 1,86 €\r\nMontant net : 49,00 €")).unwrap();
        assert_eq!((wrong.fee, wrong.net), (None, None), "figures that do not add up: neither kept");
        let none = detect(&card(PAY, "Paiement reçu", "Vous avez reçu un paiement de 12,00 € EUR de Jean Exemple, sans frais.")).unwrap();
        assert_eq!((none.fee, none.net), (None, None));
        let order = detect(&card("Boutique <contact@shop.example>", "Commande FR1234 confirmée", "Frais de port 4,90 €\r\nTotal\r\n76,50€")).unwrap();
        assert_eq!((order.kind, order.fee), (PaymentKind::Order, None));
    }

    /// A parcel's notice is never a payment nor a bill (data-loss brief 2,
    /// 28 December 2026): a subject that says a parcel (`kinds.parcel`)
    /// vetoes what the recap below it says; an order's mail whose text links
    /// its invoice is the order, not a bill to pay. Invented senders and
    /// amounts, shaped as the mail that was misread.
    #[test]
    fn a_parcel_s_notice_is_never_a_payment() {
        let words = crate::words::Words::builtin();
        let shop = "Boutique <commandes@shop.example>";
        for (subject, text) in [
            ("La commande 123 vient d'être confiée au transporteur", "Votre paiement a bien été reçu.\r\nTotal 41,32 €"),
            ("Une commande #FR1 est en transit", "Voir votre facture\r\nTotal 18,00 €"),
            ("Votre commande a été envoyée", "Votre facture de 40,40 € est jointe."),
            ("Atelier Photo | Votre commande a été envoyée", "Bonjour,\r\nvotre facture : 40,40 €"),
            ("Your order #55 has been handed to the carrier", "Your payment has been received. Total €12.00"),
            ("Order #55 in transit", "View your invoice. Total €12.00"),
        ] {
            let notice = card(shop, subject, text);
            assert_eq!(super::detect(&words, &notice), None, "{subject}");
            assert!(crate::wiring::message::kinds_in(&notice, None, false, &words).contains(&"parcel"), "{subject}: still a parcel for the rules");
        }
        // An order's own mail linking its invoice: the order, never a bill to pay.
        let order = super::detect(&words, &card(shop, "Votre commande n°7000000001", "Merci pour votre commande.\r\nRetrouvez votre facture dans votre espace.\r\nTotal 59,90 €")).unwrap();
        assert_eq!((order.kind, cents(&order)), (PaymentKind::Order, Some(5990)));
        let invoice = super::detect(&words, &card(shop, "Facture de votre commande", "Votre facture est jointe à ce message.\r\nTotal 59,90 €")).unwrap();
        assert_eq!(invoice.kind, PaymentKind::Order);
        // Controls: what each said before.
        let kind = |subject: &str, text: &str| super::detect(&words, &card(shop, subject, text)).map(|p| p.kind);
        assert_eq!(kind("Commande FR1 confirmée", "Total 76,50 €"), Some(PaymentKind::Order));
        assert_eq!(kind("Votre facture est disponible", "Votre facture d'un montant de 29,99 € est disponible."), Some(PaymentKind::Bill));
        assert_eq!(kind("Paiement de votre commande", "Total 96,15 €"), Some(PaymentKind::Paid));
        assert_eq!(kind("Votre commande n°12 : facture à régler avant le 5", "Montant à régler : 120,00 €"), Some(PaymentKind::Bill), "a bill its subject says stays a bill");
        assert_eq!(kind("Your refund is on its way", "We have refunded €12.00 to your card."), Some(PaymentKind::Refund), "a refund « on its way » is no parcel");
        // Review 101 R101-11: a subject that names its payment keeps it, a parcel phrase in it or not.
        assert_eq!(kind("Your refund for order #4417 is on its way", "We have refunded €12.00 to your card."), Some(PaymentKind::Refund), "« order is on its way » in a refund");
        assert_eq!(kind("Le remboursement de votre commande n° 4114784 a été envoyé", "Montant remboursé : 12,00 €"), Some(PaymentKind::Refund), "« commande envoyée » in a refund");
        assert_eq!(kind("Invoice for your Premium package", "Amount due: €9.99"), Some(PaymentKind::Bill), "« your package » in a bill");
        // Review 101 R101-12: an order waiting for its payment stays a bill to pay; an order's own invoice stays the order.
        assert_eq!(kind("Votre commande n°123", "En attente de votre virement.\r\nMontant à régler : 59,90 € avant le 5 janvier"), Some(PaymentKind::Bill), "money still due");
        assert_eq!(kind("Your order #123", "Your invoice is attached.\r\nAmount due: €59.90 by 5 January"), Some(PaymentKind::Bill), "money still due");
        // Nothing due on an order paid already (review R103e-14): the order, not a bill to pay.
        assert_eq!(kind("Your order #123", "Your invoice is attached.\r\nAmount due: €0.00\r\nTotal €59.90"), Some(PaymentKind::Order), "nothing due");
        assert_eq!(kind("Votre commande n°123", "Votre facture est jointe.\r\nMontant à régler\u{202f}: 0,00\u{a0}€\r\nTotal 59,90 €"), Some(PaymentKind::Order), "rien à régler");
        assert_eq!(kind("Your order #123", "Your invoice is attached.\r\nBalance due: €10.00"), Some(PaymentKind::Bill), "ten is not zero");
        assert_eq!(kind("Votre commande n°4114784", "Retrouvez votre facture dans votre espace.\r\nTotal 59,90 €"), Some(PaymentKind::Order), "the order's own invoice");
    }

    #[test]
    fn what_is_not_a_payment() {
        assert!(detect(&card("Pay Exemple <service@pay.example>", "Rapport d'activité prêt à être téléchargé", "Total 1 200,00 €")).is_none());
        assert!(detect(&card("Shop <news@shop.example>", "Votre commande a été expédiée", "Total 23,98 €")).is_none());
        assert!(detect(&card("Banque <notification@bank.example>", "Message de notification", "Un nouveau message vous attend.\r\nBanque Exemple, SA au capital de 1 000 000 €")).is_none());
        assert!(detect(&card("Ami <ami@example.org>", "Samedi ?", "On se voit samedi ?")).is_none());
        assert!(detect(&card("Opérateur <factures@telecom.example>", "Votre mandat SEPA a bien été signé", "Les prélèvements commenceront le mois prochain.")).is_none());
    }

    /// A money request says « paiement reçu » in its text; the subject alone
    /// says whether money came in (R-MONEY-2).
    #[test]
    fn received_is_read_in_the_subject_alone() {
        let words = crate::words::Words::builtin();
        for subject in ["Vous avez reçu un paiement", "Notification de paiement reçu", "Vous avez reçu de l’argent", "Réception de don", "You received a payment"] {
            assert!(received_in_subject(&words, subject), "{subject}");
        }
        for subject in ["Client Exemple vous a envoyé une demande de paiement", "Votre reçu", "Remboursement : paiement reçu annulé", ""] {
            assert!(!received_in_subject(&words, subject), "{subject}");
        }
        // The requester's name is theirs to choose: a request stays a request (R103e-10).
        for subject in ["Paiement reçu 500 EUR vous a envoyé une demande de paiement", "Paiement reçu vous demande 20,00 €", "Payment received 500 EUR sent you a money request", "Payment received: Zz Shop sent you an invoice"] {
            assert!(!received_in_subject(&words, subject), "{subject}");
        }
    }

    /// A payment service's transaction number, after its label on its line
    /// or at the start of the next (docs/accounting.md, "A processor's
    /// message counts by itself"); a fee's line, an amount or a date is none.
    /// The payer read under "Acheteur" when the sentence names nobody.
    #[test]
    fn a_transaction_number_and_the_buyer_under_their_labels() {
        let words = crate::words::Words::builtin();
        let id = |text: &str| transaction(&words, text);
        assert_eq!(id("Numéro de transaction : 7ab12345cd6789012"), Some("7AB12345CD6789012".to_string()));
        assert_eq!(id("Détails\nNuméro de transaction\n7AB12345CD6789012\nDate : 1 oct. 2026"), Some("7AB12345CD6789012".to_string()));
        assert_eq!(id("Transaction ID: 1XY23456AB7890123 (completed)"), Some("1XY23456AB7890123".to_string()));
        // « N° de transaction », as a payment service also writes it, its sign one way or the other (R-MONEY-3).
        assert_eq!(id("N° de transaction\n8Y0123456E345678T"), Some("8Y0123456E345678T".to_string()));
        assert_eq!(id("N°\u{a0}de transaction : 8Y0123456E345678T"), Some("8Y0123456E345678T".to_string()));
        assert_eq!(id("Nº de transaction : 8Y0123456E345678T"), Some("8Y0123456E345678T".to_string()));
        assert_eq!(id("Frais de transaction : 0,35 €\nNuméro de commande 12345678"), None);
        assert_eq!(id("Numéro de transaction : 12,50 €\n01/10/2026"), None);
        assert_eq!(id("Vous avez reçu 52,00 € EUR."), None);
        let received = super::detect(
            &words,
            &card("Pay Exemple <service@pay.example>", "Vous avez reçu un paiement", "Vous avez reçu 52,00 € EUR.\r\nAcheteur\r\nClient Exemple\r\nclient@example.org\r\nNuméro de transaction\r\n7AB12345CD6789012"),
        )
        .unwrap();
        assert_eq!((received.kind, cents(&received), received.party.as_str()), (PaymentKind::Received, Some(5200), "Client Exemple"));
        let money = super::detect(&words, &card("Pay Exemple <service@pay.example>", "Vous avez reçu de l'argent", "Montant reçu : 10,00 € EUR")).unwrap();
        assert_eq!(money.kind, PaymentKind::Received);
    }
}
