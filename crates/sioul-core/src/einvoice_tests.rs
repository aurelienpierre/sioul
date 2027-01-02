// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An electronic invoice read whole: Sioul's own samples field by field, the
//! forms services write, amounts, files made to harm, and the ways a PDF
//! holds its embedded file.

use super::*;
use crate::invoice::{cii, ids::compact, record, samples};
use std::io::Write;

fn date(text: &str) -> Option<Date> {
    text.parse().ok()
}

fn dec(text: &str) -> Option<Decimal> {
    Some(Decimal::read(text).expect("a decimal"))
}

fn ids(party: &Party) -> Vec<(&str, &str)> {
    party.ids.iter().map(|i| (i.kind.as_str(), i.value.as_str())).collect()
}

/// A number of `places` decimals as a record keeps it, whole.
fn kept(n: Option<Decimal>, places: u32) -> Option<i64> {
    n.and_then(|n| n.scaled(places))
}

/// Each sample Sioul writes, read back field by field.
#[test]
fn sioul_reads_its_own_invoices_whole() {
    for s in samples::valid() {
        let (own, name) = (&s.invoice, s.name);
        let read = from_xml(&cii::xml(own).unwrap()).unwrap();
        let kind = match own.kind {
            record::Kind::Invoice => Kind::Invoice,
            record::Kind::CreditNote => Kind::CreditNote,
            record::Kind::Deposit => Kind::Deposit,
        };
        assert_eq!((read.kind, read.code.as_str(), read.number.as_str()), (kind, own.kind.code().to_string().as_str(), own.number.as_str()), "{name}");
        assert_eq!((read.issued, read.due, read.currency.as_str(), read.order.as_str()), (date(&own.date), date(&own.due), own.currency.as_str(), own.order.trim()), "{name}");
        let to = if own.period_to.is_empty() { &own.period_from } else { &own.period_to };
        assert_eq!((read.period_from, read.period_to), (date(&own.period_from), date(to)), "{name}");

        // The parties: names, addresses, mails.
        let seller = &read.seller_party;
        assert_eq!((seller.name.as_str(), read.seller_trade_name.as_str(), seller.email.as_str()), (own.issuer.name.as_str(), own.issuer.trade_name.as_str(), own.issuer.email.as_str()), "{name}");
        assert_eq!((&seller.address, &seller.delivery), (&own.issuer.address, &None), "{name}");
        let buyer = &read.buyer_party;
        assert_eq!((&buyer.name, &buyer.address, &buyer.delivery, &buyer.email), (&own.client.name, &own.client.address, &own.client.delivery, &own.client.email), "{name}");

        // Their identifiers: a SIRET is written as its SIREN; outside the scope
        // of VAT, no VAT number; a liable Swiss UID is a VAT number.
        let outside = own.totals.breakdown.iter().any(|b| b.category == "O");
        let written = |ids: &[Identifier]| {
            let mut out: Vec<(String, String)> = ids
                .iter()
                .filter(|i| !(outside && i.kind == "vat"))
                .map(|i| match i.kind.as_str() {
                    "siret" | "siren" => ("siren".to_string(), compact(&i.value)[..9].to_string()),
                    "vat" => ("vat".into(), compact(&i.value)),
                    "uid" if own.issuer.scheme == "liable" => ("vat".into(), compact(&i.value)),
                    kind => (kind.to_string(), i.value.clone()),
                })
                .collect();
            out.sort();
            out
        };
        let found = |party: &Party| {
            let mut out: Vec<(String, String)> = party.ids.iter().map(|i| (i.kind.clone(), i.value.clone())).collect();
            out.sort();
            out
        };
        assert_eq!((found(seller), found(buyer)), (written(&own.issuer.ids), written(&own.client.ids)), "{name}");

        // Its lines.
        assert_eq!(read.lines.len(), own.lines.len(), "{name}");
        for (n, (line, mine)) in read.lines.iter().zip(&own.lines).enumerate() {
            assert_eq!((line.id.as_str(), line.description.as_str(), line.details.as_str(), line.unit.as_str()), ((n + 1).to_string().as_str(), mine.description.trim(), mine.details.trim(), mine.unit.as_str()), "{name}");
            assert_eq!((kept(line.quantity, 3), kept(line.price, 2), line.base.map_or(Some(1), |b| b.scaled(0))), (Some(mine.quantity), Some(mine.price), Some(mine.base)), "{name}");
            assert_eq!((line.category.as_str(), kept(line.rate, 2), line.amount), (mine.category.as_str(), (mine.category != "O").then_some(mine.rate), Some(Money(mine.amount))), "{name}");
            let discounts: Vec<_> = line.adjustments.iter().map(|a| (a.charge, a.amount, a.reason_code.as_str())).collect();
            assert_eq!(discounts, if mine.discount == 0 { vec![] } else { vec![(false, Some(Money(mine.discount)), "95")] }, "{name}");
        }

        // Its taxes and its totals.
        let t = &own.totals;
        assert_eq!(read.taxes.len(), t.breakdown.len(), "{name}");
        for (tax, mine) in read.taxes.iter().zip(&t.breakdown) {
            assert_eq!((tax.scheme.as_str(), tax.category.as_str(), tax.base, tax.tax), ("VAT", mine.category.as_str(), Some(Money(mine.base)), Some(Money(mine.tax))), "{name}");
            assert_eq!(kept(tax.rate, 2), (mine.category != "O").then_some(mine.rate), "{name}");
            if !mine.reason.is_empty() && !matches!(mine.category.as_str(), "S" | "Z") {
                assert_eq!(tax.reason, mine.reason.trim(), "{name}");
            }
            if !mine.reason_code.is_empty() && !matches!(mine.category.as_str(), "S" | "Z") {
                assert_eq!(tax.reason_code, mine.reason_code, "{name}");
            }
        }
        let totals = Totals {
            lines: Some(Money(t.lines)),
            net: Some(Money(t.without_tax)),
            tax: Some(Money(t.tax)),
            gross: Some(Money(t.with_tax)),
            paid: (t.deposits != 0).then_some(Money(t.deposits)),
            due: Some(Money(t.due)),
            ..Totals::default()
        };
        assert_eq!(read.totals, totals, "{name}");

        let cited: Vec<Cited> = own.corrects.iter().chain(&own.deposits).map(|c| Cited { number: c.number.clone(), issued: date(&c.date) }).collect();
        assert_eq!(read.cites, cited, "{name}");
        let notes: Vec<(&str, &str)> = own.notes.iter().filter(|n| !n.text.trim().is_empty()).map(|n| (n.text.trim(), n.subject.as_str())).collect();
        assert_eq!(read.notes.iter().map(|n| (n.text.as_str(), n.subject.as_str())).collect::<Vec<_>>(), notes, "{name}");
        assert_eq!(read.terms, if own.kind == record::Kind::CreditNote { "" } else { own.issuer.payment.trim() }, "{name}");
        assert!(!read.cut && read.adjustments.is_empty(), "{name}");
    }
}

/// A CII invoice: the document's head, then lines, then what the settlement holds.
fn cii_of(code: &str, lines: &str, settlement: &str) -> String {
    format!(
        r#"<rsm:CrossIndustryInvoice xmlns:rsm="r" xmlns:ram="a" xmlns:udt="u"><rsm:ExchangedDocument><ram:ID>F-1</ram:ID><ram:TypeCode>{code}</ram:TypeCode></rsm:ExchangedDocument>
<rsm:SupplyChainTradeTransaction>{lines}<ram:ApplicableHeaderTradeSettlement>{settlement}</ram:ApplicableHeaderTradeSettlement></rsm:SupplyChainTradeTransaction></rsm:CrossIndustryInvoice>"#
    )
}

fn sums(inner: &str) -> String {
    format!("<ram:SpecifiedTradeSettlementHeaderMonetarySummation>{inner}</ram:SpecifiedTradeSettlementHeaderMonetarySummation>")
}

/// CII with what Sioul never writes: discounts and charges on the whole, two
/// rates, a rounding, the tax again in another currency, a corrected invoice.
#[test]
fn a_cii_invoice_with_discounts_charges_and_rounding() {
    let settlement = format!(
        "<ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>\
<ram:ApplicableTradeTax><ram:CalculatedAmount>20.00</ram:CalculatedAmount><ram:TypeCode>VAT</ram:TypeCode><ram:BasisAmount>100.00</ram:BasisAmount><ram:CategoryCode>S</ram:CategoryCode><ram:RateApplicablePercent>20.00</ram:RateApplicablePercent></ram:ApplicableTradeTax>\
<ram:ApplicableTradeTax><ram:CalculatedAmount>0.55</ram:CalculatedAmount><ram:TypeCode>VAT</ram:TypeCode><ram:BasisAmount>10.00</ram:BasisAmount><ram:CategoryCode>S</ram:CategoryCode><ram:RateApplicablePercent>5.5</ram:RateApplicablePercent></ram:ApplicableTradeTax>\
<ram:SpecifiedTradeAllowanceCharge><ram:ChargeIndicator><udt:Indicator>false</udt:Indicator></ram:ChargeIndicator><ram:ActualAmount>5.00</ram:ActualAmount><ram:Reason>Loyalty</ram:Reason><ram:CategoryTradeTax><ram:CategoryCode>S</ram:CategoryCode><ram:RateApplicablePercent>20</ram:RateApplicablePercent></ram:CategoryTradeTax></ram:SpecifiedTradeAllowanceCharge>\
<ram:SpecifiedTradeAllowanceCharge><ram:ChargeIndicator><udt:Indicator>true</udt:Indicator></ram:ChargeIndicator><ram:ActualAmount>3.00</ram:ActualAmount><ram:ReasonCode>FC</ram:ReasonCode></ram:SpecifiedTradeAllowanceCharge>{}\
<ram:InvoiceReferencedDocument><ram:IssuerAssignedID>F-0</ram:IssuerAssignedID></ram:InvoiceReferencedDocument>",
        sums("<ram:LineTotalAmount>112.00</ram:LineTotalAmount><ram:ChargeTotalAmount>3.00</ram:ChargeTotalAmount><ram:AllowanceTotalAmount>5.00</ram:AllowanceTotalAmount><ram:TaxBasisTotalAmount>110.00</ram:TaxBasisTotalAmount><ram:TaxTotalAmount currencyID=\"PLN\">88.00</ram:TaxTotalAmount><ram:TaxTotalAmount currencyID=\"EUR\">20.55</ram:TaxTotalAmount><ram:RoundingAmount>-0.05</ram:RoundingAmount><ram:GrandTotalAmount>130.55</ram:GrandTotalAmount><ram:TotalPrepaidAmount>30.00</ram:TotalPrepaidAmount><ram:DuePayableAmount>100.50</ram:DuePayableAmount>")
    );
    let read = from_xml(&cii_of("384", "", &settlement)).unwrap();
    assert_eq!((read.kind, read.amount), (Kind::Corrected, Some(Money(10050))));
    let m = |n| Some(Money(n));
    assert_eq!(read.totals, Totals { lines: m(11200), discounts: m(500), charges: m(300), net: m(11000), tax: m(2055), gross: m(13055), paid: m(3000), rounding: m(-5), due: m(10050) });
    assert_eq!(read.taxes.iter().map(|t| (t.rate, t.base, t.tax)).collect::<Vec<_>>(), [(dec("20"), m(10000), m(2000)), (dec("5.5"), m(1000), m(55))]);
    assert_eq!(read.adjustments.iter().map(|a| (a.charge, a.amount, a.reason.as_str(), a.reason_code.as_str(), a.rate)).collect::<Vec<_>>(), [(false, m(500), "Loyalty", "", dec("20")), (true, m(300), "", "FC", None)]);
    assert_eq!(read.cites, [Cited { number: "F-0".into(), issued: None }]);
}

/// Each kind by its code, an unknown one kept as written; totals below zero stay so.
#[test]
fn the_kind_is_the_codes() {
    for (code, kind) in [("380", Kind::Invoice), ("389", Kind::Invoice), ("381", Kind::CreditNote), ("384", Kind::Corrected), ("386", Kind::Deposit), ("999", Kind::Invoice), ("", Kind::Invoice)] {
        let read = from_xml(&cii_of(code, "", &sums("<ram:DuePayableAmount>-12.30</ram:DuePayableAmount>"))).unwrap();
        assert_eq!((read.kind, read.code.as_str(), read.amount), (kind, code, Some(Money(-1230))), "{code}");
        let ubl = format!("<Invoice><ID>1</ID><InvoiceTypeCode>{code}</InvoiceTypeCode></Invoice>");
        assert_eq!(from_xml(&ubl).unwrap().kind, kind, "{code}");
    }
}

/// ZUGFeRD 1, its own names of elements and its four decimals.
#[test]
fn a_zugferd_1_invoice_reads() {
    let text = r#"<rsm:CrossIndustryDocument xmlns:rsm="r" xmlns:ram="a" xmlns:udt="u"><rsm:HeaderExchangedDocument><ram:ID>471102</ram:ID><ram:Name>RECHNUNG</ram:Name><ram:TypeCode>380</ram:TypeCode><ram:IssueDateTime><udt:DateTimeString format="102">20260305</udt:DateTimeString></ram:IssueDateTime></rsm:HeaderExchangedDocument>
<rsm:SpecifiedSupplyChainTradeTransaction><ram:ApplicableSupplyChainTradeAgreement><ram:SellerTradeParty><ram:GlobalID schemeID="0088">4000001123452</ram:GlobalID><ram:Name>Lieferant GmbH</ram:Name><ram:PostalTradeAddress><ram:PostcodeCode>80333</ram:PostcodeCode><ram:LineOne>Beispielstraße 20</ram:LineOne><ram:CityName>München</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress><ram:SpecifiedTaxRegistration><ram:ID schemeID="FC">201/113/40209</ram:ID></ram:SpecifiedTaxRegistration><ram:SpecifiedTaxRegistration><ram:ID schemeID="VA">DE123456789</ram:ID></ram:SpecifiedTaxRegistration></ram:SellerTradeParty></ram:ApplicableSupplyChainTradeAgreement>
<ram:ApplicableSupplyChainTradeDelivery><ram:ActualDeliverySupplyChainEvent><ram:OccurrenceDateTime><udt:DateTimeString format="102">20260304</udt:DateTimeString></ram:OccurrenceDateTime></ram:ActualDeliverySupplyChainEvent></ram:ApplicableSupplyChainTradeDelivery>
<ram:ApplicableSupplyChainTradeSettlement><ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode><ram:SpecifiedLogisticsServiceCharge><ram:Description>Versand</ram:Description><ram:AppliedAmount currencyID="EUR">5.80</ram:AppliedAmount></ram:SpecifiedLogisticsServiceCharge>
<ram:SpecifiedTradeSettlementMonetarySummation><ram:TaxTotalAmount currencyID="EUR">37.6200</ram:TaxTotalAmount><ram:GrandTotalAmount currencyID="EUR">235.6200</ram:GrandTotalAmount></ram:SpecifiedTradeSettlementMonetarySummation></ram:ApplicableSupplyChainTradeSettlement>
<ram:IncludedSupplyChainTradeLineItem><ram:AssociatedDocumentLineDocument><ram:LineID>1</ram:LineID></ram:AssociatedDocumentLineDocument><ram:SpecifiedSupplyChainTradeAgreement><ram:NetPriceProductTradePrice><ram:ChargeAmount currencyID="EUR">9.9050</ram:ChargeAmount></ram:NetPriceProductTradePrice></ram:SpecifiedSupplyChainTradeAgreement><ram:SpecifiedSupplyChainTradeDelivery><ram:BilledQuantity unitCode="C62">20.0000</ram:BilledQuantity></ram:SpecifiedSupplyChainTradeDelivery><ram:SpecifiedSupplyChainTradeSettlement><ram:ApplicableTradeTax><ram:CategoryCode>S</ram:CategoryCode><ram:ApplicablePercent>19.00</ram:ApplicablePercent></ram:ApplicableTradeTax><ram:SpecifiedTradeSettlementMonetarySummation><ram:LineTotalAmount currencyID="EUR">198.10</ram:LineTotalAmount></ram:SpecifiedTradeSettlementMonetarySummation></ram:SpecifiedSupplyChainTradeSettlement><ram:SpecifiedTradeProduct><ram:Name>Trennblätter A4</ram:Name></ram:SpecifiedTradeProduct></ram:IncludedSupplyChainTradeLineItem>
</rsm:SpecifiedSupplyChainTradeTransaction></rsm:CrossIndustryDocument>"#;
    let read = from_xml(text).unwrap();
    assert_eq!((read.number.as_str(), read.issued, read.delivered, read.amount, read.totals.tax), ("471102", date("2026-03-05"), date("2026-03-04"), Some(Money(23562)), Some(Money(3762))));
    assert_eq!(ids(&read.seller_party), [("steuernummer", "201/113/40209"), ("vat", "DE123456789"), ("0088", "4000001123452")]);
    let line = &read.lines[0];
    assert_eq!((line.description.as_str(), line.quantity, line.price, line.rate, line.amount), ("Trennblätter A4", dec("20"), dec("9.905"), dec("19"), Some(Money(19810))));
    assert_eq!((read.adjustments[0].charge, read.adjustments[0].amount, read.adjustments[0].reason.as_str()), (true, Some(Money(580)), "Versand"));
}

/// A UBL credit note as Peppol and France write it: amounts above zero, the
/// invoice credited, identifiers by their schemes, notes by their subjects.
#[test]
fn a_ubl_credit_note_reads_whole() {
    let text = r#"<CreditNote xmlns="urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2" xmlns:cac="c" xmlns:cbc="b">
<cbc:ID>AV-9</cbc:ID><cbc:IssueDate>2026-12-01</cbc:IssueDate><cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode><cbc:Note>#PMT#Indemnité de 40 €</cbc:Note><cbc:Note>Merci # bien</cbc:Note><cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode><cbc:TaxCurrencyCode>SEK</cbc:TaxCurrencyCode>
<cac:InvoicePeriod><cbc:StartDate>2026-11-01</cbc:StartDate><cbc:EndDate>2026-11-30</cbc:EndDate></cac:InvoicePeriod><cac:OrderReference><cbc:ID>BC-7</cbc:ID></cac:OrderReference>
<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>F-8</cbc:ID><cbc:IssueDate>2026-11-02</cbc:IssueDate></cac:InvoiceDocumentReference></cac:BillingReference>
<cac:AccountingSupplierParty><cac:Party><cbc:EndpointID schemeID="0225">732829320_73282932000017</cbc:EndpointID><cac:PartyIdentification><cbc:ID schemeID="0009">732 829 320 00017</cbc:ID></cac:PartyIdentification><cac:PartyIdentification><cbc:ID schemeID="SEPA">FR99ZZZ654321</cbc:ID></cac:PartyIdentification><cac:PartyName><cbc:Name>Lumen</cbc:Name></cac:PartyName><cac:PostalAddress><cbc:StreetName>1 rue de l’Exemple</cbc:StreetName><cbc:CityName>Lyon</cbc:CityName><cbc:PostalZone>69001</cbc:PostalZone><cac:Country><cbc:IdentificationCode>FR</cbc:IdentificationCode></cac:Country></cac:PostalAddress><cac:PartyTaxScheme><cbc:CompanyID>FR44732829320</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme><cac:PartyLegalEntity><cbc:RegistrationName>Lumen Conseil SASU</cbc:RegistrationName></cac:PartyLegalEntity></cac:Party></cac:AccountingSupplierParty>
<cac:AccountingCustomerParty><cac:Party><cac:PartyLegalEntity><cbc:RegistrationName>Studio Exemple</cbc:RegistrationName><cbc:CompanyID schemeID="0002">904123452</cbc:CompanyID></cac:PartyLegalEntity><cac:Contact><cbc:Name>Anna Exemple</cbc:Name><cbc:ElectronicMail>anna@example.org</cbc:ElectronicMail></cac:Contact></cac:Party></cac:AccountingCustomerParty>
<cac:Delivery><cbc:ActualDeliveryDate>2026-11-30</cbc:ActualDeliveryDate><cac:DeliveryLocation><cac:Address><cbc:CityName>Lille</cbc:CityName></cac:Address></cac:DeliveryLocation></cac:Delivery>
<cac:AllowanceCharge><cbc:ChargeIndicator>true</cbc:ChargeIndicator><cbc:AllowanceChargeReason>Port</cbc:AllowanceChargeReason><cbc:Amount currencyID="EUR">2.00</cbc:Amount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>20</cbc:Percent></cac:TaxCategory></cac:AllowanceCharge>
<cac:TaxTotal><cbc:TaxAmount currencyID="SEK">40.00</cbc:TaxAmount></cac:TaxTotal>
<cac:TaxTotal><cbc:TaxAmount currencyID="EUR">4.00</cbc:TaxAmount><cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">20.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">4.00</cbc:TaxAmount><cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>20</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal></cac:TaxTotal>
<cac:LegalMonetaryTotal><cbc:LineExtensionAmount currencyID="EUR">18.00</cbc:LineExtensionAmount><cbc:TaxExclusiveAmount currencyID="EUR">20.00</cbc:TaxExclusiveAmount><cbc:TaxInclusiveAmount currencyID="EUR">24.00</cbc:TaxInclusiveAmount><cbc:ChargeTotalAmount currencyID="EUR">2.00</cbc:ChargeTotalAmount><cbc:PrepaidAmount currencyID="EUR">1.00</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID="EUR">0.02</cbc:PayableRoundingAmount><cbc:PayableAmount currencyID="EUR">23.02</cbc:PayableAmount></cac:LegalMonetaryTotal>
<cac:CreditNoteLine><cbc:ID>a</cbc:ID><cbc:CreditedQuantity unitCode="KWH">0.083333</cbc:CreditedQuantity><cbc:LineExtensionAmount currencyID="EUR">18.00</cbc:LineExtensionAmount><cac:Item><cbc:Name>Énergie</cbc:Name><cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>20.0</cbc:Percent></cac:ClassifiedTaxCategory></cac:Item><cac:Price><cbc:PriceAmount currencyID="EUR">216.000864</cbc:PriceAmount><cbc:BaseQuantity unitCode="KWH">1</cbc:BaseQuantity></cac:Price></cac:CreditNoteLine>
</CreditNote>"#;
    let read = from_xml(text).unwrap();
    assert_eq!((read.kind, read.number.as_str(), read.amount, read.order.as_str()), (Kind::CreditNote, "AV-9", Some(Money(2302)), "BC-7"));
    assert_eq!((read.seller.as_str(), read.seller_party.name.as_str(), read.seller_trade_name.as_str(), read.creditor.as_str()), ("Lumen", "Lumen Conseil SASU", "Lumen", "FR99ZZZ654321"));
    assert_eq!(ids(&read.seller_party), [("siret", "73282932000017"), ("0225", "732829320_73282932000017"), ("siren", "732829320"), ("vat", "FR44732829320")]);
    assert_eq!((read.buyer_party.name.as_str(), ids(&read.buyer_party), read.buyer_party.email.as_str()), ("Studio Exemple\nAnna Exemple", vec![("siren", "904123452")], "anna@example.org"));
    assert_eq!(read.buyer_party.delivery.as_ref().map(|d| d.city.as_str()), Some("Lille"));
    assert_eq!(read.cites, [Cited { number: "F-8".into(), issued: date("2026-11-02") }]);
    assert_eq!(read.notes.iter().map(|n| (n.subject.as_str(), n.text.as_str())).collect::<Vec<_>>(), [("PMT", "Indemnité de 40 €"), ("", "Merci # bien")]);
    assert_eq!((read.totals.tax, read.totals.paid, read.totals.rounding, read.taxes.len()), (Some(Money(400)), Some(Money(100)), Some(Money(2)), 1));
    assert_eq!((read.period_from, read.period_to, read.delivered), (date("2026-11-01"), date("2026-11-30"), date("2026-11-30")));
    let line = &read.lines[0];
    assert_eq!((line.quantity, line.unit.as_str(), line.price, line.base, line.rate), (dec("0.083333"), "KWH", dec("216.000864"), dec("1"), dec("20")));
    assert_eq!(line.quantity.unwrap().to_string(), "0.083333");
}

/// An amount is exact or none, never 0 nor a thousand times itself.
#[test]
fn an_amount_is_exact_or_none() {
    let eur = |text: &str| money(text, "EUR").map(|m| m.0);
    for (text, cents) in [("84.20", 8420), ("84.2000", 8420), ("100.000", 10000), ("+.5", 50), ("7.", 700), ("-0.005", -1), ("1.005", 101), ("1.00499", 100), ("84,20", 8420), ("1 234.50", 123450), ("999999999999999.99", 99_999_999_999_999_999)] {
        assert_eq!(eur(text), Some(cents), "{text}");
    }
    for text in ["", " ", ".", "-", "abc", "1e3", "NaN", "1,234", "1.234,567", "99999999999999999999"] {
        assert_eq!(eur(text), None, "{text}");
    }
    // No cents, and three decimals: hundredths of the unit, or none when that is not exact.
    assert_eq!((money("12000", "JPY"), money("12.340", "KWD"), money("12.345", "KWD"), money("12.345", "tnd")), (Some(Money(1_200_000)), Some(Money(1234)), None, None));
    // One that does not read, or in another currency, is none beside the others.
    let read = from_xml(&cii_of("380", "", &format!("<ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>{}", sums("<ram:LineTotalAmount>x</ram:LineTotalAmount><ram:GrandTotalAmount>5.00</ram:GrandTotalAmount><ram:DuePayableAmount currencyID=\"USD\">6.00</ram:DuePayableAmount>")))).unwrap();
    assert_eq!((read.totals.lines, read.totals.net, read.totals.gross, read.totals.due), (None, None, Some(Money(500)), None));
    // A comment inside an amount cuts nothing off it; the amount's currency stands when the invoice names none.
    let read = from_xml("<Invoice><ID>1</ID><LegalMonetaryTotal><PayableAmount currencyID=\"USD\">1<!-- -->2.00</PayableAmount></LegalMonetaryTotal></Invoice>").unwrap();
    assert_eq!((read.amount, read.currency.as_str()), (Some(Money(1200)), "USD"));
    assert_eq!((dec("-0.50").unwrap().to_string(), dec("0.0").unwrap().to_string(), dec("1.2345").unwrap().scaled(3)), ("-0.5".into(), "0".into(), None));
}

/// XML made to harm is refused before its tree is made; long texts and lists are cut, and it says so.
#[test]
fn hostile_xml_is_bounded() {
    let laughs = r#"<!DOCTYPE x [<!ENTITY a "ha"><!ENTITY b "&a;&a;&a;&a;">]><Invoice><ID>&b;</ID></Invoice>"#;
    assert_eq!(from_xml(laughs), None);
    assert_eq!(from_xml(r#"<!DOCTYPE x SYSTEM "file:///etc/hostname"><Invoice><ID>1</ID></Invoice>"#), None);
    // A hundred thousand elements one in the other: no stack is spent on them.
    let deep = format!("<Invoice>{}{}</Invoice>", "<a>".repeat(100_000), "</a>".repeat(100_000));
    assert_eq!(from_xml(&deep), None);
    let attributes: String = (0..50_000).map(|n| format!(" a{n}=\"\"")).collect();
    assert_eq!(from_xml(&format!("<Invoice{attributes}/>")), None);
    let scopes: String = (0..90).map(|n| format!(" xmlns:a{n}=\"{n}\"")).collect();
    assert_eq!(from_xml(&format!("<Invoice{scopes}>{}</Invoice>", "<a xmlns:b=\"b\"/>".repeat(60_000))), None);
    // A million lines: refused. Twelve thousand: the first ten thousand, and its totals.
    let line = "<InvoiceLine><ID>1</ID></InvoiceLine>";
    let with = |count: usize| format!("<Invoice><ID>N</ID>{}<LegalMonetaryTotal><PayableAmount>1.00</PayableAmount></LegalMonetaryTotal></Invoice>", line.repeat(count));
    assert_eq!(from_xml(&with(1_000_000)), None);
    let many = from_xml(&with(12_000)).unwrap();
    assert_eq!((many.lines.len(), many.cut, many.amount), (MOST_LINES, true, Some(Money(100))));
    // A huge name is cut at a character; a huge identifier is left out.
    let huge = from_xml(&format!("<Invoice><ID>N</ID><AccountingSupplierParty><Party><PartyIdentification><ID>{0}</ID></PartyIdentification><PartyName><Name>{0}</Name></PartyName></Party></AccountingSupplierParty></Invoice>", "é".repeat(3_000_000))).unwrap();
    assert_eq!((huge.seller.chars().count(), huge.seller_party.ids.len(), huge.cut), (LONGEST_NAME, 0, true));
    assert_eq!(from_xml("<Invoice><ID>1</Invoice>"), None);
}

/// UTF-16 with its mark or without, and Latin-1 that says so, are read; bytes that are not what they say are none.
#[test]
fn an_xml_in_another_encoding_reads() {
    let text = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><Invoice><ID>É-1</ID></Invoice>";
    let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let number = |bytes: &[u8]| from_bytes(bytes).map(|i| i.number);
    for bytes in [little.clone(), big.clone(), [&[0xff, 0xfe][..], &little].concat(), [&[0xfe, 0xff][..], &big].concat(), [&[0xef, 0xbb, 0xbf][..], text.as_bytes()].concat()] {
        assert_eq!(number(&bytes), Some("É-1".into()), "{:?}", &bytes[..4]);
    }
    assert_eq!(number(b"<?xml version='1.0' encoding='ISO-8859-1'?><Invoice><ID>\xc9-1</ID></Invoice>"), Some("É-1".into()));
    assert_eq!(number(b"<Invoice><ID>\xc9-1</ID></Invoice>"), None, "no encoding said");
    assert_eq!(number(&little[..little.len() - 1]), None, "half a character");
    assert_eq!(number(&[&b"<\0"[..], &[0x00, 0xd8], b"a\0"].concat()), None, "half a pair");
}

const UBL: &str = "<Invoice><ID>PDF-1</ID></Invoice>";

fn deflated(bytes: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(bytes).unwrap();
    z.finish().unwrap()
}

/// A PDF of these streams: each one's dictionary, and its data.
fn pdf(streams: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    for (n, (dictionary, data)) in streams.iter().enumerate() {
        out.extend(format!("{} 0 obj\n<< {dictionary} >>\nstream\n", n + 5).bytes());
        out.extend(*data);
        out.extend(b"\nendstream\nendobj\n");
    }
    out.extend(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    out
}

fn number(pdf: &[u8]) -> Option<String> {
    from_pdf(pdf).map(|i| i.number)
}

/// A PDF as services write them, by another library: everything but streams
/// in compressed object streams, the table compressed too, the file with or
/// without its type.
#[test]
fn a_file_is_found_beside_object_streams() {
    use lopdf::{Dictionary, Document, Object, Stream, dictionary};
    for typed in [true, false] {
        let mut doc = Document::with_version("1.7");
        let mut said: Dictionary = dictionary! { "Subtype" => "text/xml", "Filter" => "FlateDecode" };
        if typed {
            said.set("Type", "EmbeddedFile");
        }
        let file = doc.add_object(Stream::new(said, deflated(UBL.as_bytes())));
        let spec = doc.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal("factur-x.xml"), "EF" => dictionary! { "F" => file } });
        let pages = doc.add_object(dictionary! { "Type" => "Pages", "Kids" => Vec::<Object>::new(), "Count" => 0 });
        let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages, "AF" => vec![Object::Reference(spec)] });
        doc.trailer.set("Root", root);
        let mut bytes = Vec::new();
        doc.save_modern(&mut bytes).unwrap();
        let holds = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
        assert!(holds(b"ObjStm") && !holds(b"Filespec") && !holds(b"Catalog") && holds(b"EmbeddedFile") == typed, "its objects are compressed");
        assert_eq!(number(&bytes), Some("PDF-1".into()), "typed: {typed}");
    }
}

/// The ways a stream is written: its length elsewhere, several filters, none,
/// a dictionary with the word "object" in it, UTF-16, an older writing of the
/// same object.
#[test]
fn a_file_is_found_however_its_stream_is_written() {
    let flate = deflated(UBL.as_bytes());
    let hex: Vec<u8> = flate.iter().flat_map(|b| format!("{b:02x}").into_bytes()).chain(*b">").collect();
    let hex_alone: Vec<u8> = UBL.bytes().flat_map(|b| format!("{b:02X}").into_bytes()).chain(*b">").collect();
    let utf16 = deflated(&UBL.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    for (dictionary, data) in [
        ("/Type /EmbeddedFile /Filter /FlateDecode /Length 12 0 R", &flate[..]),
        ("/Type /EmbeddedFile /Filter /FlateDecode /Length 18446744073709551615", &flate),
        ("/Type /EmbeddedFile /Filter [ /FlateDecode ] /Length 3", &flate),
        ("/Type /EmbeddedFile /Filter [/ASCIIHexDecode /FlateDecode]", &hex),
        ("/Type /EmbeddedFile /Filter /ASCIIHexDecode", &hex_alone),
        ("/Type /EmbeddedFile /Filter 9 0 R", &flate),
        ("/Type /EmbeddedFile /Desc (an object of obj) /Filter /FlateDecode", &flate),
        ("/Type /EmbeddedFile", UBL.as_bytes()),
        ("/Type/EmbeddedFile/Filter/FlateDecode", &utf16),
        ("/Filter /FlateDecode", &flate),
    ] {
        assert_eq!(number(&pdf(&[("/Filter /FlateDecode", &deflated(b"q 1 0 0 1 0 0 cm Q")), (dictionary, data)])), Some("PDF-1".into()), "{dictionary}");
    }
    // Compressed data that ends as a line does, its length elsewhere.
    let ends = (0..256).map(|n| deflated(format!("{UBL}<!-- {} -->", "!".repeat(n)).as_bytes())).find(|d| d.last() == Some(&b'\n')).unwrap();
    assert_eq!(number(&pdf(&[("/Type /EmbeddedFile /Filter /FlateDecode /Length 12 0 R", &ends)])), Some("PDF-1".into()));
    // Changed in place: object 5 written again after the first.
    let newer = UBL.replace("PDF-1", "PDF-2");
    let twice = [pdf(&[("/Type /EmbeddedFile", UBL.as_bytes())]), pdf(&[("/Type /EmbeddedFile", newer.as_bytes())])].concat();
    assert_eq!(number(&twice), Some("PDF-2".into()));
    // What is not read: behind a predictor; metadata is no embedded file.
    assert_eq!(number(&pdf(&[("/Type /EmbeddedFile /Filter /FlateDecode /DecodeParms << /Predictor 12 >>", &flate)])), None);
    assert_eq!(number(&pdf(&[("/Type /Metadata /Subtype /XML", UBL.as_bytes())])), None);
}

/// Many embedded files, and some that inflate without end: bounded together,
/// what is no XML costing nothing of it.
#[test]
fn a_pdf_of_bombs_is_bounded() {
    let said = "/Type /EmbeddedFile /Filter /FlateDecode";
    let flate = deflated(UBL.as_bytes());
    let zeros = deflated(&vec![0u8; LARGEST + 1]);
    let bomb = deflated(format!("<a>{}</a>", " ".repeat(LARGEST / 2)).as_bytes());
    // Files that are no XML, then the invoice.
    let mut files: Vec<(&str, &[u8])> = vec![(said, &zeros[..]); 20];
    files.push((said, &flate));
    assert_eq!(number(&pdf(&files)), Some("PDF-1".into()));
    // Each fits alone; together they do not, and nothing after is read.
    assert_eq!(number(&pdf(&[(said, &bomb), (said, &flate)])), Some("PDF-1".into()));
    assert_eq!(number(&pdf(&[(said, &bomb), (said, &bomb), (said, &flate)])), None);
    let mut left = LARGEST;
    assert_eq!(decoded(&zeros, &["FlateDecode".into(), "FlateDecode".into()], &mut left), None);
    assert_eq!(left, LARGEST - CHAINED_COST);
    // The keyword over and over ends.
    assert_eq!(number(&b"5 0 obj << >>\nstream\n".repeat(20_000)), None);
    assert_eq!(number(&b"stream obj endobj >>".repeat(50_000)), None);
}
