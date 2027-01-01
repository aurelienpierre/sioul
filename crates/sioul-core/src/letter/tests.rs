// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The written letters' tests (docs/letters.md, "Tests"): the header there
//! and back, the placeholders, the address lines, the address inside each
//! envelope's window at every size, nothing else in the window's zone, the
//! pages, hyphenation and line breaking, and one source giving one PDF.
//! Every name and address here is invented.

use super::address::{self, Values};
use super::format;
use super::header::{self, Header, Recipient, Sender};
use super::layout::{Part, Placed};
use super::typeset::{self, Face, Fonts, Hyphenation, Run, Setting};
use super::*;
use jiff::civil::date;

const EXAMPLE: &str = "---
letter: 1
id: 2026-12-12-5e1c09a7
format: fr
from: me/home
to:
  - contact: sioul:contact/3f2a9c1e-5b7d-4e21-9a40-c1d2e3f4a5b6
    name: Caisse des eaux du Val
    attention: Service clients
    address: |
      12 rue des Tilleuls
      69003 Lyon
date: 2026-12-12
your_ref: Contrat 48-2231
subject: Résiliation du contrat 48-2231
opening: Madame, Monsieur,
closing: Je vous prie d'agréer, Madame, Monsieur, mes salutations distinguées.
enclosures:
  - Copie du dernier relevé
registered: true
envelope: dl
colour_of_the_paper: ivoire   # a key a later Sioul may write
---

Je vous informe que je résilie le contrat cité en référence, à compter du 31 janvier 2027.

Je vous remercie de m'envoyer :

- la facture de clôture ;
- la confirmation écrite de la résiliation.
";

/// An invented sender, as the profile would give it.
struct Invented;

impl Profile for Invented {
    fn sender(&self, person: &str, place: &str) -> Option<ProfileSender> {
        (person == "me" && place == "home").then(|| ProfileSender {
            name: "Camille Exemple".into(),
            lines: vec!["8 impasse des Glycines".into(), "69007 Lyon".into()],
            city: "Lyon".into(),
            country: "FR".into(),
            phone: "04 00 00 00 00".into(),
            email: "camille@example.org".into(),
            ..ProfileSender::default()
        })
    }
}

fn context(profile: &dyn Profile) -> Context<'_> {
    Context::new(date(2026, 12, 12), profile)
}

fn letter(format: &str, envelope: &str, to: &[&str], body: &str) -> String {
    let mut h = Header { format: format.into(), envelope: envelope.into(), subject: "Test".into(), opening: "Madame, Monsieur,".into(), closing: "Salutations.".into(), date: "2026-12-12".into(), ..Header::default() };
    h.from = Sender { person: "me".into(), place: "home".into(), ..Sender::default() };
    let (name, rest) = to.split_first().map(|(n, r)| (n.to_string(), r.join("\n"))).unwrap_or_default();
    h.to = vec![Recipient { name, address: rest, ..Recipient::default() }];
    header::write(&h, body)
}

fn placed(laid: &Laid, part: Part) -> Vec<Placed> {
    laid.placed.iter().filter(|p| p.part == part).copied().collect()
}

#[test]
fn the_header_reads_and_writes_back_the_same() {
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    assert_eq!((h.id.as_str(), h.format.as_str(), h.from.person.as_str(), h.from.place.as_str()), ("2026-12-12-5e1c09a7", "fr", "me", "home"));
    assert_eq!(h.to.len(), 1);
    assert_eq!(h.to[0].address, "12 rue des Tilleuls\n69003 Lyon", "text on several lines, its last break dropped");
    assert_eq!(h.to[0].contact, "sioul:contact/3f2a9c1e-5b7d-4e21-9a40-c1d2e3f4a5b6");
    assert_eq!(h.opening, "Madame, Monsieur,");
    assert_eq!(h.registered, Some(String::new()), "true: the format's own mention");
    assert_eq!(h.enclosures, vec!["Copie du dernier relevé".to_string()]);
    assert_eq!(h.extra.len(), 1, "{:?}", h.extra);
    assert!(h.extra[0].1.contains("colour_of_the_paper: ivoire"), "kept as written: {:?}", h.extra);
    assert!(body.starts_with("Je vous informe"), "{body}");
    let written = header::write(&h, &body);
    let (again, body_again) = header::parse(&written).unwrap().unwrap();
    assert_eq!(again, h, "{written}");
    assert_eq!(body_again, body);
    assert_eq!(header::write(&again, &body_again), written, "written twice, the same text");
    assert!(written.contains("colour_of_the_paper: ivoire"), "{written}");
}

#[test]
fn awkward_texts_survive_the_round_trip() {
    let mut h = Header::default();
    h.subject = "Objet: une question, et un « guillemet »".into();
    h.our_ref = "00123".into();
    h.your_ref = "2026-12-12".into();
    h.answers = "sioul:letter/2026-12-01-0000abcd".into();
    h.ps = "true".into();
    h.closing = "- avec un tiret devant".into();
    h.signature = "Camille Exemple\nTrésorière".into();
    h.place = "Saint-Rémy-de-Provence".into();
    h.from = Sender { name: "Camille: \"Exemple\"".into(), address: "1 rue A\n# pas un commentaire\n69001 Lyon".into(), ..Sender::default() };
    h.to = vec![Recipient { name: "Mairie de Lyon".into(), address: "  espace devant\n69001 Lyon".into(), ..Recipient::default() }];
    h.margins = Some([20.0, 25.0, 20.0, 25.0]);
    h.font_size = Some(10.5);
    h.fold_marks = Some(false);
    let written = header::write(&h, "Corps.");
    let (again, body) = header::parse(&written).unwrap().unwrap();
    assert_eq!(again, h, "{written}");
    assert_eq!(body, "Corps.\n");
}

#[test]
fn a_reference_written_by_hand_stays_text() {
    let source = "---\nletter: 1\nour_ref: 00123\nyour_ref: 4.50\nsubject: 12\n---\nHello";
    let (h, _) = header::parse(source).unwrap().unwrap();
    assert_eq!((h.our_ref.as_str(), h.your_ref.as_str(), h.subject.as_str()), ("00123", "4.50", "12"));
}

#[test]
fn the_short_forms_written_by_hand_are_read() {
    let source = "---\nletter: 1\nfrom: me/work\nto:\n  - Caisse des eaux du Val <sioul:contact/3f2a>\n  - Léa Exemple <sioul:person/lea>\nmargins: 20\n---\n";
    let (h, _) = header::parse(source).unwrap().unwrap();
    assert_eq!((h.from.person.as_str(), h.from.place.as_str()), ("me", "work"));
    assert_eq!((h.to[0].name.as_str(), h.to[0].contact.as_str()), ("Caisse des eaux du Val", "sioul:contact/3f2a"));
    assert_eq!(h.to[1].person, "sioul:person/lea");
    assert_eq!(h.margins, Some([20.0; 4]));
}

#[test]
fn a_broken_header_names_its_line_and_no_letter_is_none() {
    let broken = "---\nletter: 1\nsubject: [unclosed\nto: x\n---\nBody";
    let error = header::parse(broken).unwrap_err();
    assert!(error.line >= 3, "{error}");
    assert_eq!(header::parse("# A note\n\nNo header.").unwrap(), None);
    assert_eq!(header::parse("---\ntitle: a note\n---\nText").unwrap(), None, "a header without letter: is no letter");
    assert!(header::is_letter(EXAMPLE));
    assert!(matches!(render(broken, &context(&NoProfile)), Err(Unread::Header(_))));
}

#[test]
fn placeholders_are_filled_and_unknown_ones_kept() {
    let values: Values = vec![("to.name", "Caisse des eaux du Val".into()), ("date", "12 décembre 2026".into()), ("subject", "Résiliation *urgente*".into())];
    let mut unknown = Vec::new();
    assert_eq!(address::fill("À {to.name}, le {date}.", &values, false, &mut unknown), "À Caisse des eaux du Val, le 12 décembre 2026.");
    assert_eq!(address::fill("{to.nickname} et \\{date}", &values, false, &mut unknown), "{to.nickname} et {date}");
    assert_eq!(unknown, vec!["to.nickname".to_string()]);
    // In Markdown, a value prints as it is, and \{ is left for Markdown.
    let mut none = Vec::new();
    assert_eq!(address::fill("Objet : {subject} \\{x}", &values, true, &mut none), "Objet : Résiliation \\*urgente\\* \\{x}");
    assert!(none.is_empty());
    // "{ not a placeholder }" stays as typed, unnoticed.
    assert_eq!(address::fill("{ x }", &values, false, &mut none), "{ x }");
}

#[test]
fn placeholders_print_in_every_part_and_unknown_ones_are_said() {
    let mut h = Header { format: "fr".into(), date: "2026-12-12".into(), subject: "Votre courrier du {date}".into(), opening: "Madame {to.name},".into(), closing: "Bien à vous, {from.name}.".into(), ps: "Réf. {our_ref}".into(), our_ref: "A-12".into(), ..Header::default() };
    h.to = vec![Recipient { name: "Lucie Exemple".into(), address: "3 rue B\n75001 Paris".into(), ..Recipient::default() }];
    let source = header::write(&h, "Bonjour {to.name}, {unknown.thing}.");
    let laid = lay_out(&source, &context(&Invented)).unwrap();
    let text: String = laid.pages.iter().flatten().filter_map(|m| if let layout::Mark::Text { text, .. } = m { Some(text.clone()) } else { None }).collect::<Vec<_>>().join(" ");
    for wanted in ["12 décembre 2026", "Madame Lucie Exemple,", "Camille Exemple.", "A-12", "Bonjour", "{unknown.thing}"] {
        assert!(text.contains(wanted), "{wanted} in {text}");
    }
    assert!(laid.remarks.contains(&Remark::UnknownPlaceholder { name: "unknown.thing".into() }), "{:?}", laid.remarks);
}

#[test]
fn address_lines_follow_the_country_rules() {
    let fr = format::get("fr").unwrap();
    let us = format::get("us").unwrap();
    let r = Recipient { name: "Mairie".into(), attention: "".into(), address: "  2 place de l'Hôtel-de-Ville \n\n42000 Saint-Étienne CEDEX 1".into(), ..Recipient::default() };
    assert_eq!(address::recipient_lines(&r, &fr), vec!["Mairie", "2 place de l'Hôtel-de-Ville", "42000 SAINT ETIENNE CEDEX 1"], "typed lines kept, empty dropped, the last plain capitals");
    assert_eq!(address::from_fields(&["742 Evergreen Terrace".into()], "62704", "Springfield", "IL", "US", "US", "en", &us), vec!["742 Evergreen Terrace", "SPRINGFIELD IL 62704"]);
    let abroad = address::from_fields(&["1 Main Street".into()], "10001", "New York", "NY", "US", "FR", "fr", &fr);
    assert_eq!(abroad.len(), 3, "{abroad:?}");
    assert!(abroad[2].chars().all(|c| !c.is_lowercase()), "the country last, in capitals: {abroad:?}");
    let (too_many, long) = address::rule_remarks(&(1..=7).map(|n| format!("Ligne {n}")).collect::<Vec<_>>(), &fr);
    assert_eq!((too_many, long.len()), (Some(7), 0));
    let (_, long) = address::rule_remarks(&["X".repeat(39)], &fr);
    assert_eq!(long, vec![(1, 39)]);
    assert_eq!(address::city_of(&["8 impasse des Glycines".into(), "69007 LYON".into()]), "Lyon");
    assert_eq!(address::city_of(&["42000 SAINT-ETIENNE CEDEX 1".into()]), "Saint-Etienne");
}

/// For each format and envelope, blocks of three, four and six lines at
/// every body size: every line inside the safe rectangle, or a remark. No
/// case overflows in silence.
#[test]
fn the_address_lies_in_the_window_or_is_said() {
    let blocks: [&[&str]; 4] = [
        &["Lucie Exemple", "3 rue B", "75001 Paris"],
        &["Caisse des eaux du Val", "Service clients", "12 rue des Tilleuls", "69003 Lyon"],
        &["Association des amis du Val", "Bâtiment C, escalier 2", "Résidence les Tilleuls", "12 rue des Tilleuls", "BP 12", "69003 Lyon"],
        &["WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "1 rue A", "69001 Lyon"],
    ];
    for (format_id, envelopes) in [("fr", vec!["dl", "c5"]), ("us", vec!["us10"]), ("us-modified", vec!["us10"])] {
        let format = format::get(format_id).unwrap();
        for envelope_id in envelopes {
            let envelope = format.envelope(envelope_id).unwrap().clone();
            for block in blocks {
                for size in [8.0f32, 9.0, 10.0, 10.5, 11.0, 12.0] {
                    let mut h = Header { format: format_id.into(), envelope: envelope_id.into(), font_size: Some(size), ..Header::default() };
                    h.to = vec![Recipient { name: block[0].into(), address: block[1..].join("\n"), ..Recipient::default() }];
                    let laid = lay_out(&header::write(&h, "Corps."), &context(&Invented)).unwrap();
                    let recipient = placed(&laid, Part::Recipient);
                    assert_eq!(recipient.len(), 1, "{format_id} {envelope_id}");
                    let inside = recipient[0].inside(envelope.safe);
                    let said = laid.remarks.iter().any(|r| matches!(r, Remark::TooWide { .. } | Remark::TooTall { .. }));
                    assert!(inside || said, "{format_id} {envelope_id} {size} {block:?}: {:?} outside {:?} in silence", recipient[0], envelope.safe);
                    assert!(laid.address_size >= 9.0 && laid.address_size <= 11.0);
                }
            }
        }
    }
}

#[test]
fn a_line_of_38_capitals_shrinks_then_is_said() {
    let mut h = Header { format: "fr".into(), envelope: "dl".into(), ..Header::default() };
    h.to = vec![Recipient { name: "W".repeat(38), address: "1 rue A\n69001 Lyon".into(), ..Recipient::default() }];
    let laid = lay_out(&header::write(&h, ""), &context(&Invented)).unwrap();
    assert_eq!(laid.address_size, 9.0);
    assert!(laid.remarks.iter().any(|r| matches!(r, Remark::TooWide { line: 1, .. })), "{:?}", laid.remarks);
    let fits = laid.remarks.iter().find(|r| matches!(r, Remark::Fits { .. })).unwrap();
    let Remark::Fits { fits, misses } = fits else { unreachable!() };
    assert!(fits.is_empty() && misses.len() == 2, "{fits:?} {misses:?}");
    // A short block fits both French envelopes, and says so.
    let laid = lay_out(&letter("fr", "dl", &["Lucie Exemple", "3 rue B", "75001 Paris"], "Corps."), &context(&Invented)).unwrap();
    assert!(laid.remarks.contains(&Remark::Fits { fits: vec!["DL".into(), "C5".into()], misses: vec![] }), "{:?}", laid.remarks);
    let tr = crate::i18n::Translator::new("en");
    let said: Vec<String> = laid.remarks.iter().map(|r| r.say(&tr)).collect();
    assert!(said.iter().all(|s| !s.starts_with("letter-")), "{said:?}");
}

/// With the longest sender block a format allows and the longest date line,
/// nothing but the address touches the window's zone; with a longer one,
/// it is said.
#[test]
fn nothing_else_lies_in_the_window_s_zone() {
    for (format_id, envelope_id, lines) in [("fr", "dl", 8), ("fr", "c5", 8), ("us", "us10", 4), ("us-modified", "us10", 4)] {
        let mut h = Header { format: format_id.into(), envelope: envelope_id.into(), place: "Saint-Rémy-de-Provence-sur-le-Rhône".into(), date: "2026-09-30".into(), ..Header::default() };
        h.from = Sender { name: "Camille-Alexandrine Exemple de la Grande Maison".into(), address: (1..lines).map(|n| format!("Ligne {n} d'une adresse un peu longue")).collect::<Vec<_>>().join("\n"), ..Sender::default() };
        h.from_shows = Some(vec![]);
        h.to = vec![Recipient { name: "Lucie Exemple".into(), address: "3 rue B\n75001 Paris".into(), ..Recipient::default() }];
        let laid = lay_out(&header::write(&h, "Corps."), &context(&NoProfile)).unwrap();
        let zone = laid.envelope.as_ref().unwrap().zone;
        for p in laid.placed.iter().filter(|p| p.page == 0 && !matches!(p.part, Part::Recipient | Part::FoldMark | Part::PunchMark)) {
            assert!(!p.touches(zone), "{format_id} {envelope_id}: {p:?} in {zone:?}");
        }
        assert!(!laid.remarks.iter().any(|r| matches!(r, Remark::IntoWindow { .. })), "{:?}", laid.remarks);
    }
    // The United States: a sender's block of seven lines pushes the date into the window: said.
    let mut h = Header { format: "us".into(), ..Header::default() };
    h.from = Sender { address: (1..=7).map(|n| format!("Line {n}")).collect::<Vec<_>>().join("\n"), ..Sender::default() };
    h.to = vec![Recipient { name: "Pat Example".into(), address: "1 Main St\nSpringfield IL 62704".into(), ..Recipient::default() }];
    let laid = lay_out(&header::write(&h, "Body."), &context(&NoProfile)).unwrap();
    assert!(laid.remarks.iter().any(|r| matches!(r, Remark::IntoWindow { .. })), "{:?}", laid.remarks);
}

/// The modified block: the date, the closing and the signature from the sheet's centre, the rest as the block.
#[test]
fn the_modified_block_starts_from_the_centre() {
    let of = |format: &str| lay_out(&letter(format, "us10", &["Pat Example", "1 Main St", "Springfield IL 62704"], "Body."), &context(&Invented)).unwrap();
    let (block, modified) = (of("us"), of("us-modified"));
    assert_eq!(modified.format, "us-modified");
    let left = |laid: &Laid, part| placed(laid, part).first().map(|p| p.left).unwrap_or_else(|| panic!("{part:?} placed"));
    for part in [Part::Date, Part::Closing, Part::Signature] {
        assert!((left(&block, part) - 25.4).abs() < 0.01 && (left(&modified, part) - 107.95).abs() < 0.01, "{part:?}: {}", left(&modified, part));
    }
    for part in [Part::Sender, Part::Recipient, Part::Subject, Part::Opening, Part::Body] {
        assert_eq!(placed(&block, part), placed(&modified, part), "{part:?}");
    }
}

#[test]
fn the_blocks_go_where_each_format_puts_them() {
    let laid = lay_out(EXAMPLE, &context(&Invented)).unwrap();
    assert_eq!(laid.pages.len(), 1);
    let one = |part| placed(&laid, part).first().copied().unwrap_or_else(|| panic!("{part:?} placed"));
    let sender = one(Part::Sender);
    assert!((sender.left - 25.0).abs() < 0.01 && (sender.top - 25.0).abs() < 0.01 && sender.right <= 88.01, "{sender:?}");
    let date = one(Part::Date);
    assert!((date.left - 112.0).abs() < 0.01 && date.bottom < 34.0, "{date:?}");
    let to = one(Part::Recipient);
    assert!((to.left - 112.0).abs() < 0.01 && (to.top - 47.0).abs() < 0.01, "{to:?}");
    let registered = one(Part::Registered);
    assert!((registered.top - 105.0).abs() < 0.01, "{registered:?}");
    for part in [Part::Subject, Part::References, Part::Opening, Part::Body, Part::Closing, Part::Signature, Part::Enclosures] {
        let p = one(part);
        assert!(p.top >= 105.0 && p.bottom <= 297.0 - 25.0 + 0.01 && p.left >= 25.0 - 0.01 && p.right <= 185.01, "{part:?}: {p:?}");
    }
    assert!(one(Part::Subject).top > one(Part::References).top && one(Part::Opening).top > one(Part::Subject).top && one(Part::Body).top > one(Part::Opening).top);
    assert!((one(Part::Signature).left - 112.0).abs() < 0.01);
    // DL's two fold marks; no page number on a single page.
    let folds = placed(&laid, Part::FoldMark);
    assert_eq!(folds.iter().map(|f| f.top).collect::<Vec<_>>(), vec![99.0, 198.0]);
    assert!(placed(&laid, Part::PageNumber).is_empty());
    // The United States: block format, everything at one inch.
    let us = lay_out(&letter("us", "us10", &["Pat Example", "1 Main St", "Springfield IL 62704"], "Body."), &context(&NoProfile)).unwrap();
    for part in [Part::Date, Part::Recipient, Part::Subject, Part::Body, Part::Closing] {
        let p = placed(&us, part)[0];
        assert!((p.left - 25.4).abs() < 0.01, "{part:?}: {p:?}");
    }
    assert!((placed(&us, Part::Recipient)[0].top - 66.675).abs() < 0.01);
    assert_eq!(us.paper, (215.9 * layout::PT_PER_MM, 279.4 * layout::PT_PER_MM));
}

#[test]
fn a_long_letter_flows_over_pages_and_keeps_its_closing_with_the_body() {
    let paragraph = "Je vous écris au sujet du contrat cité en référence, dont les conditions ont changé sans que nous en ayons été informés, alors que nos échanges précédents laissaient entendre le contraire. ".repeat(3);
    let body = (0..14).map(|_| paragraph.clone()).collect::<Vec<_>>().join("\n\n");
    let laid = lay_out(&letter("fr", "dl", &["Lucie Exemple", "3 rue B", "75001 Paris"], &body), &context(&Invented)).unwrap();
    let pages = laid.pages.len();
    assert!(pages >= 2, "{pages}");
    let numbers = placed(&laid, Part::PageNumber);
    assert_eq!(numbers.len(), pages);
    let closing = placed(&laid, Part::Closing);
    let signature = placed(&laid, Part::Signature);
    assert_eq!(closing.len(), 1);
    assert!(signature.iter().all(|s| s.page == closing[0].page), "{signature:?} {closing:?}");
    // At least two lines of the body on the closing's page.
    let body_there = placed(&laid, Part::Body).into_iter().find(|b| b.page == closing[0].page).expect("body with the closing");
    assert!(body_there.bottom - body_there.top >= 2.0 * 11.0 * layout::LEADING / layout::PT_PER_MM - 0.01, "{body_there:?}");
    // Nothing under the bottom margin.
    for p in laid.placed.iter().filter(|p| p.part != Part::PageNumber) {
        assert!(p.bottom <= 297.0 - 25.0 + 0.01, "{p:?}");
    }
}

#[test]
fn words_break_only_where_their_language_allows() {
    for word in ["69003", "48-2231", "https://exemple.fr/contrat", "camille@example.org", "A-12", "UNESCO", "court"] {
        assert!(typeset::break_points(word, Hyphenation::French).is_empty(), "{word}");
    }
    let points = typeset::break_points("anticonstitutionnellement", Hyphenation::French);
    assert!(points.len() >= 4, "{points:?}");
    for (at, hyphen) in &points {
        assert!(*hyphen && *at >= 2 && "anticonstitutionnellement".len() - at >= 3, "{at}");
    }
    assert_eq!(typeset::break_points("peut-être", Hyphenation::None), vec![("peut-".len(), false)], "after its own hyphen, none added");
    assert!(!typeset::break_points("extensive", Hyphenation::English).is_empty());
    assert!(typeset::break_points("extensive", Hyphenation::None).is_empty());
}

#[test]
fn a_french_paragraph_is_broken_together_justified_and_hyphenated() {
    let fonts = Fonts::load().unwrap();
    let text = "Conformément aux dispositions contractuelles applicables, je vous informe de la résiliation de l'abonnement souscrit auprès de votre établissement, référence 48-2231, consultable sur https://exemple.fr/contrat, avec effet au trente et un janvier deux mille vingt-sept.";
    let setting = Setting { width: 160.0, size: 11.0, justify: true, hyphenation: Hyphenation::French };
    let lines = typeset::set(&fonts, &[Run::new(text, Face::REGULAR)], &setting);
    assert!(lines.len() >= 6, "{}", lines.len());
    for (i, line) in lines.iter().enumerate() {
        assert!(line.width <= setting.width + 0.01, "line {i} too wide: {}", line.text());
        if i + 1 < lines.len() && line.spaced.iter().any(|s| *s) {
            assert!((line.width - setting.width).abs() < 0.05, "line {i} not justified: {} ({})", line.text(), line.width);
        }
    }
    let joined: String = lines.iter().map(|l| l.text()).collect::<Vec<_>>().join(" ");
    for whole in ["48-2231,", "https://exemple.fr/contrat,"] {
        assert!(joined.split(' ').any(|w| w == whole) || whole.len() > 25, "{whole} kept whole: {joined}");
    }
    assert!(lines.iter().any(|l| l.text().ends_with('-') && !l.text().ends_with("48-")), "a hyphen in a narrow column: {joined}");
    // Ragged, nothing stretched.
    let ragged = typeset::set(&fonts, &[Run::new(text, Face::REGULAR)], &Setting { justify: false, hyphenation: Hyphenation::None, ..setting });
    assert!(ragged.iter().all(|l| !l.text().ends_with('-') || l.text().ends_with("48-")));
}

#[test]
fn emphasis_prints_in_italic_and_tables_are_said() {
    let laid = lay_out(&letter("fr", "dl", &["Lucie Exemple", "3 rue B", "75001 Paris"], "Un mot *penché*, un **gras**.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"), &context(&Invented)).unwrap();
    let faces: Vec<Face> = laid.pages[0].iter().filter_map(|m| if let layout::Mark::Text { face, text, .. } = m { (text.contains("penché") || text.contains("gras")).then_some(*face) } else { None }).collect();
    assert!(faces.contains(&Face { bold: false, italic: true }) && faces.contains(&Face { bold: true, italic: false }), "{faces:?}");
    assert!(laid.remarks.contains(&Remark::NotPrinted { what: "table".into() }), "{:?}", laid.remarks);
}

#[test]
fn one_source_gives_one_pdf() {
    let a = render(EXAMPLE, &context(&Invented)).unwrap();
    let b = render(EXAMPLE, &context(&Invented)).unwrap();
    assert!(a.pdf.starts_with(b"%PDF-"));
    assert_eq!(a.pdf, b.pdf, "no clock, no randomness");
    assert_eq!(a.pages, 1);
    assert_eq!(a.address, vec!["Caisse des eaux du Val", "Service clients", "12 rue des Tilleuls", "69003 LYON"]);
    // A letter without a date takes the day given, never a clock.
    let undated = EXAMPLE.replace("date: 2026-12-12\n", "");
    let c = render(&undated, &Context::new(date(2027, 1, 5), &Invented)).unwrap();
    let d = render(&undated, &Context::new(date(2027, 1, 5), &Invented)).unwrap();
    assert_eq!(c.pdf, d.pdf);
    assert_ne!(c.pdf, a.pdf);
}

#[test]
fn the_sender_comes_from_the_profile_and_is_written_out_when_sent() {
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let laid = layout::lay_out(&h, &body, &context(&Invented), &Fonts::load().unwrap());
    let text: Vec<String> = laid.pages[0].iter().filter_map(|m| if let layout::Mark::Text { text, .. } = m { Some(text.clone()) } else { None }).collect();
    assert!(text.iter().any(|t| t == "Camille") && text.iter().any(|t| t.contains("Lyon, le 12")), "{text:?}");
    assert!(text.iter().any(|t| t.contains("camille@example.org")) && !text.iter().any(|t| t == "04"), "e-mail shown, phone not, by default: {text:?}");
    let sent = written_out(&h, &context(&Invented), date(2026, 12, 14), "registered", "1A 234 567 8901 2");
    assert_eq!((sent.from.name.as_str(), sent.from.address.as_str(), sent.place.as_str()), ("Camille Exemple", "8 impasse des Glycines\n69007 Lyon", "Lyon"));
    assert_eq!((sent.sent.as_str(), sent.how.as_str(), sent.date.as_str()), ("2026-12-14", "registered", "2026-12-12"));
    // Written out, it no longer needs the profile.
    let alone = layout::lay_out(&sent, &body, &context(&NoProfile), &Fonts::load().unwrap());
    assert!(!alone.remarks.contains(&Remark::NoSender));
    // Without profile and nothing written: said.
    let bare = layout::lay_out(&h, &body, &context(&NoProfile), &Fonts::load().unwrap());
    assert!(bare.remarks.contains(&Remark::NoSender));
}

#[test]
fn every_format_reads_and_names_its_envelopes() {
    for id in format::ids() {
        let f = format::get(id).unwrap_or_else(|| panic!("{id}"));
        assert!(f.envelope(&f.default_envelope).is_some(), "{id}");
        assert!(f.words.contains_key(&f.language), "{id}");
        for e in &f.envelopes {
            let s = e.safe;
            let z = e.zone;
            assert!(s[0] >= z[0] && s[1] >= z[1] && s[2] <= z[2] && s[3] <= z[3], "{id} {}: the safe rectangle inside the zone", e.id);
        }
    }
    assert!(format::get("xx").is_none());
    let laid = lay_out(&letter("xx", "", &["A", "1 rue A", "69001 Lyon"], ""), &context(&NoProfile)).unwrap();
    assert!(laid.remarks.contains(&Remark::UnknownFormat { id: "xx".into() }));
    assert_eq!(layout::day_words(&format::get("fr").unwrap().words("fr"), date(2027, 5, 1)), "1er mai 2027");
    assert_eq!(layout::day_words(&format::get("us").unwrap().words("en"), date(2026, 12, 12)), "December 12, 2026");
}

#[test]
fn file_names_and_ids_are_made_from_the_day_and_the_recipient() {
    let (h, _) = header::parse(EXAMPLE).unwrap().unwrap();
    assert_eq!(file_stem(&h, date(2026, 12, 12)), "2026-12-12 caisse-des-eaux-du-val");
    assert_eq!(file_stem(&Header::default(), date(2026, 12, 12)), "2026-12-12 letter");
    let id = new_id(date(2026, 12, 12), "seed");
    assert!(id.starts_with("2026-12-12-") && id.len() == "2026-12-12-".len() + 8, "{id}");
}

/// A letters' folder of its own for one test.
fn letters_in(name: &str) -> (std::path::PathBuf, crate::letters::Letters) {
    let root = std::env::temp_dir().join(format!("sioul-letter-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let letters = crate::letters::Letters::load(&root).unwrap();
    (root, letters)
}

/// A draft is created with its source and its PDF side by side, listed
/// with `markdown`; a change renders it again; marked as sent, the header
/// is written out, the three files move to `sent/` and the PDF is frozen;
/// back to draft removes the signature.
#[test]
fn a_written_letter_lives_as_a_letter_of_the_list() {
    use crate::letters::State;
    let (root, mut letters) = letters_in("object");
    let ctx = context(&Invented);
    let (h, body) = header::parse(&EXAMPLE.replace("id: 2026-12-12-5e1c09a7\n", "")).unwrap().unwrap();
    let (letter, rendered) = written::create(&mut letters, h.clone(), &body, "Eau", &ctx).unwrap();
    assert_eq!(letter.state, State::Draft);
    assert!(letter.file.starts_with("letters/draft/Eau/2026/2026-12-12 caisse-des-eaux-du-val") && letter.file.ends_with(".pdf"), "{}", letter.file);
    assert_eq!(letter.markdown.replace(".md", ".pdf"), letter.file);
    assert!(root.join(&letter.markdown).is_file() && root.join(&letter.file).is_file());
    assert_eq!(std::fs::read(root.join(&letter.file)).unwrap(), rendered.pdf);
    assert_eq!((letter.reading.sender.as_str(), letter.reading.why.as_str()), ("Caisse des eaux du Val", "Résiliation du contrat 48-2231"));
    assert!(letter.id.starts_with("2026-12-12-"), "{}", letter.id);
    let (written_back, _) = written::read(&letters, &letter).unwrap();
    assert_eq!(written_back.id, letter.id, "the header carries the letter's id");
    // A second draft to the same recipient gets " 2".
    let (second, _) = written::create(&mut letters, h.clone(), &body, "Eau", &ctx).unwrap();
    assert!(second.file.contains("caisse-des-eaux-du-val 2.pdf"), "{}", second.file);
    // A change renders again.
    let mut changed = written_back.clone();
    changed.subject = "Résiliation".into();
    let (after, _) = written::save(&mut letters, &letter.id, &changed, "Nouveau corps.", &ctx).unwrap();
    assert_eq!(after.reading.why, "Résiliation");
    letters.save().unwrap();
    // A signature beside the PDF, then sent.
    std::fs::write(root.join(format!("{}.sig", after.file)), b"sig").unwrap();
    let before_send = std::fs::read(root.join(&after.file)).unwrap();
    let sent = written::mark_sent(&mut letters, &letter.id, &ctx, date(2026, 12, 14), "registered", "1A234").unwrap();
    assert_eq!(sent.state, State::Sent);
    assert!(sent.file.starts_with("letters/sent/Eau/2026/") && sent.markdown.starts_with("letters/sent/Eau/2026/"), "{} {}", sent.file, sent.markdown);
    assert!(root.join(format!("{}.sig", sent.file)).is_file(), "the signature moved with it");
    assert!(!root.join(&after.file).exists() && !root.join(&after.markdown).exists(), "nothing left in draft/");
    let (out, _) = written::read(&letters, &sent).unwrap();
    assert_eq!((out.sent.as_str(), out.how.as_str(), out.from.name.as_str()), ("2026-12-14", "registered", "Camille Exemple"));
    let frozen = std::fs::read(root.join(&sent.file)).unwrap();
    assert!(frozen.starts_with(b"%PDF-") && !before_send.is_empty());
    // Frozen: a change of the source renders nothing; a change through save is refused.
    std::fs::write(root.join(&sent.markdown), header::write(&out, "Autre chose.")).unwrap();
    let (_, again) = written::rerender(&mut letters, &sent.id, &ctx).unwrap();
    assert_eq!(again.pdf, frozen);
    assert_eq!(std::fs::read(root.join(&sent.file)).unwrap(), frozen);
    assert!(written::save(&mut letters, &sent.id, &out, "x", &ctx).is_err());
    // Back to draft: its signature goes.
    let back = written::back_to_draft(&mut letters, &sent.id).unwrap();
    assert_eq!(back.state, State::Draft);
    assert!(back.file.starts_with("letters/draft/Eau/2026/"));
    assert!(!root.join(format!("{}.sig", back.file)).exists(), "the signature removed");
    letters.save().unwrap();
    let listed = crate::letters::Letters::load(&root).unwrap();
    assert_eq!(listed.get(&letter.id).map(|l| l.markdown.clone()), Some(back.markdown.clone()), "markdown kept in letters.toml");
    let _ = std::fs::remove_dir_all(&root);
}

/// A draft first written while its recipient was being typed: its files named after it once asked,
/// its attachments with them, once; another draft's name is never taken.
#[test]
fn a_draft_is_named_after_its_recipient() {
    let (root, mut letters) = letters_in("named");
    let ctx = context(&Invented);
    let (h, body) = header::parse(&EXAMPLE.replace("id: 2026-12-12-5e1c09a7\n", "")).unwrap().unwrap();
    let (whole, _) = written::create(&mut letters, h.clone(), &body, "", &ctx).unwrap();
    let mut half = h.clone();
    half.to[0].name = "Ca".into();
    let (letter, _) = written::create(&mut letters, half, &body, "", &ctx).unwrap();
    let before = letter.file.clone();
    let beside = |file: &str| root.join(file.replace(".pdf", ".attached.form.pdf"));
    std::fs::write(beside(&before), b"form").unwrap();
    let mut given = h.clone();
    given.id = letter.id.clone();
    written::save(&mut letters, &letter.id, &given, &body, &ctx).unwrap();
    let (named, changed) = written::name_after(&mut letters, &letter.id, &ctx).unwrap();
    assert!(changed && named.file == whole.file.replace(".pdf", " 2.pdf"), "{} {}", named.file, whole.file);
    assert!(root.join(&named.file).is_file() && root.join(&named.markdown).is_file() && beside(&named.file).is_file());
    assert!(!root.join(&before).exists() && !beside(&before).exists());
    let listed = crate::letters::Letters::load(&root).unwrap();
    assert_eq!(listed.get(&letter.id).map(|l| (l.file.clone(), l.markdown.clone())), Some((named.file.clone(), named.markdown.clone())));
    assert!(!written::name_after(&mut letters, &letter.id, &ctx).unwrap().1, "once");
    assert!(!written::name_after(&mut letters, &whole.id, &ctx).unwrap().1);
    let _ = std::fs::remove_dir_all(&root);
}

/// A draft that can't be written leaves nothing behind: tried again every half minute, its files
/// would pile up.
#[test]
fn a_draft_not_written_leaves_no_file() {
    let (root, mut letters) = letters_in("unwritten");
    let ctx = context(&Invented);
    let (h, body) = header::parse(&EXAMPLE.replace("id: 2026-12-12-5e1c09a7\n", "")).unwrap().unwrap();
    // The words kept for the search can't be written: a folder stands in their file's place.
    std::fs::create_dir_all(root.join("letters/2026-12-12-0a0a0a0a.txt/kept")).unwrap();
    let h = crate::letter::Header { id: "2026-12-12-0a0a0a0a".into(), ..h };
    assert!(written::create(&mut letters, h, &body, "", &ctx).is_err());
    let year = root.join("letters/draft/2026");
    assert_eq!(std::fs::read_dir(&year).unwrap().count(), 0, "{}", year.display());
    assert!(letters.list.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// What is done to a letter's files when the letters' list can't be written is taken back: the list
/// still names them, the source and the PDF are the draft's, a signature removed is there again.
#[test]
fn files_go_back_when_the_list_cannot_be_written() {
    use crate::letters::{Letters, State};
    let (root, _) = letters_in("taken-back");
    let places = crate::storage::Places::under(&root);
    let ctx = context(&Invented);
    let (h, body) = header::parse(&EXAMPLE.replace("id: 2026-12-12-5e1c09a7\n", "")).unwrap().unwrap();
    let (letter, _) = Letters::try_change_at(&places, |all| written::create(all, h.clone(), &body, "Eau", &ctx)).unwrap();
    let read = |file: &str| std::fs::read(root.join(file)).ok();
    let blocked = root.join("letters/letters.toml.new");
    // A folder stands where the list is written first.
    std::fs::create_dir(&blocked).unwrap();
    let draft = (read(&letter.markdown), read(&letter.file));
    let sent = |all: &mut Letters| written::mark_sent(all, &letter.id, &ctx, date(2026, 12, 14), "post", "");
    assert!(Letters::try_change_at(&places, sent).is_err());
    assert_eq!((read(&letter.markdown), read(&letter.file)), draft, "a draft still, as it was");
    let moved = |all: &mut Letters| all.move_folder(State::Draft, "Eau", "Maison");
    assert!(Letters::try_change_at(&places, moved).is_err());
    assert_eq!((read(&letter.markdown), read(&letter.file)), draft, "its folder back");
    let filed = |all: &mut Letters| {
        let mut one = all.get(&letter.id).cloned().unwrap();
        all.file_into(&mut one, State::Draft, "Autre")?;
        all.put(one);
        Ok(())
    };
    assert!(Letters::try_change_at(&places, filed).is_err());
    assert_eq!((read(&letter.markdown), read(&letter.file)), draft, "its files back");
    // Sent for good, signed, then back to draft.
    std::fs::remove_dir(&blocked).unwrap();
    let gone = Letters::try_change_at(&places, sent).unwrap();
    std::fs::write(root.join(format!("{}.sig", gone.file)), b"sig").unwrap();
    std::fs::create_dir(&blocked).unwrap();
    assert!(Letters::try_change_at(&places, |all| written::back_to_draft(all, &letter.id)).is_err());
    assert_eq!(read(&format!("{}.sig", gone.file)).as_deref(), Some(&b"sig"[..]), "the signature is there");
    assert!(read(&gone.markdown).is_some() && read(&gone.file).is_some());
    let _ = std::fs::remove_dir_all(&root);
}

/// A draft's source and PDF are written whole beside, then put in their place: what was there is
/// never cut, and a file's permissions stay.
#[cfg(unix)]
#[test]
fn a_draft_is_never_written_over_in_place() {
    use std::os::unix::fs::PermissionsExt as _;
    let (root, mut letters) = letters_in("whole");
    let ctx = context(&Invented);
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let (letter, _) = written::create(&mut letters, h.clone(), &body, "", &ctx).unwrap();
    let (md, pdf) = (root.join(&letter.markdown), root.join(&letter.file));
    std::fs::set_permissions(&md, std::fs::Permissions::from_mode(0o640)).unwrap();
    let before = (std::fs::read(&md).unwrap(), std::fs::read(&pdf).unwrap());
    std::fs::hard_link(&md, root.join("md")).unwrap();
    std::fs::hard_link(&pdf, root.join("pdf")).unwrap();
    written::save(&mut letters, &letter.id, &h, "Un autre corps.", &ctx).unwrap();
    assert_eq!((std::fs::read(root.join("md")).unwrap(), std::fs::read(root.join("pdf")).unwrap()), before);
    assert!(std::fs::read_to_string(&md).unwrap().contains("Un autre corps.") && std::fs::read(&pdf).unwrap() != before.1);
    assert_eq!(std::fs::metadata(&md).unwrap().permissions().mode() & 0o777, 0o640);
    assert_eq!(std::fs::read_dir(md.parent().unwrap()).unwrap().count(), 2, "nothing left beside");
    let _ = std::fs::remove_dir_all(&root);
}

/// A text kept beside the draft another writer changed: the two are there, with the attachments,
/// the folder and the project; its files are taken out whole when the list can't be written.
#[test]
fn a_text_is_kept_beside_the_draft_changed_elsewhere() {
    use crate::letters::Letters;
    let (root, _) = letters_in("beside");
    let places = crate::storage::Places::under(&root);
    let ctx = context(&Invented);
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let (letter, h) = Letters::try_change_at(&places, |all| {
        let (mut letter, _) = written::create(all, h.clone(), &body, "Eau", &ctx)?;
        let mut h = h.clone();
        written::attach(&all.docs.path_of(&letter.markdown), &mut h, &super::attach_tests::png(4, 4, None), "photo.png", Default::default())?;
        (letter, _) = written::save(all, &letter.id, &h, &body, &ctx)?;
        letter.project = "flat".into();
        all.put(letter.clone());
        Ok((letter, h))
    })
    .unwrap();
    let before = std::fs::read(root.join(&letter.markdown)).unwrap();
    let mut made = None;
    let (kept, _) = Letters::try_change_at(&places, |all| written::keep_beside(all, &letter.id, &h, "Le mien.", &ctx, &mut made)).unwrap();
    assert!(kept.id != letter.id && kept.file != letter.file && kept.project == "flat" && made.is_some());
    assert_eq!(std::fs::read(root.join(&letter.markdown)).unwrap(), before, "the other one as it was");
    let all = Letters::load_at(&places).unwrap();
    let (mine, text) = written::read(&all, &kept).unwrap();
    assert!(text.contains("Le mien.") && mine.attachments.len() == 1 && all.folder_of(&kept) == "Eau");
    assert!(written::Beside::source(&root.join(&kept.markdown)).path("photo.png").is_file());
    let count = || std::fs::read_dir(root.join(&letter.file).parent().unwrap()).unwrap().count();
    let (there, mut made) = (count(), None);
    std::fs::create_dir(root.join("letters/letters.toml.new")).unwrap();
    assert!(Letters::try_change_at(&places, |all| written::keep_beside(all, &letter.id, &h, "Le mien.", &ctx, &mut made)).is_err());
    written::unmake(&places, made.as_ref().unwrap());
    assert_eq!(count(), there, "nothing piles up");
    let _ = std::fs::remove_dir_all(&root);
}

/// An editor's text is written over the source it read, rendered again or not; over nobody else's:
/// changed, sent or removed by another writer, both stay. A source that can't be read is no empty one.
#[test]
fn an_editor_never_writes_over_another_writer_s_change() {
    use crate::letters::State;
    let (root, mut letters) = letters_in("read");
    let ctx = context(&Invented);
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let (letter, _) = written::create(&mut letters, h.clone(), &body, "Eau", &ctx).unwrap();
    let md = root.join(&letter.markdown);
    let now = |md: &std::path::Path| std::fs::read_to_string(md).unwrap();
    let id = letter.id.as_str();
    let read = written::stamp(id, &now(&md));
    assert_eq!(written::stamp(id, EXAMPLE), read, "the same letter, however it is set");
    written::rerender(&mut letters, id, &ctx).unwrap();
    let save = |letters: &mut crate::letters::Letters, text: &str, read: &str| written::save_read(letters, id, &h, text, read, &ctx, &mut None);
    let first = save(&mut letters, "Premier.", &read).unwrap();
    assert!(!first.kept_beside && first.answered.is_some() && now(&md).contains("Premier."));
    // Its own text written, its answer lost: no other writer's.
    assert!(!save(&mut letters, "Premier.", &read).unwrap().kept_beside);
    // Another writer's since.
    std::fs::write(&md, header::write(&h, "Le leur.")).unwrap();
    let beside = save(&mut letters, "Le mien.", &written::stamp(id, &header::write(&h, "Premier."))).unwrap();
    assert!(beside.kept_beside && beside.letter.id != id && letters.folder_of(&beside.letter) == "Eau");
    assert!(now(&md).contains("Le leur.") && now(&root.join(&beside.letter.markdown)).contains("Le mien."));
    // Not read: refused, and as it was.
    std::fs::write(&md, b"\xff\xfe").unwrap();
    assert!(save(&mut letters, "Le mien.", &read).is_err());
    assert_eq!(std::fs::read(&md).unwrap(), b"\xff\xfe");
    // Sent, then removed elsewhere.
    std::fs::write(&md, header::write(&h, "Le leur.")).unwrap();
    written::mark_sent(&mut letters, id, &ctx, date(2026, 12, 14), "post", "").unwrap();
    let after = save(&mut letters, "Encore.", &written::stamp(id, &header::write(&h, "Le leur."))).unwrap();
    assert!(after.kept_beside && after.letter.state == State::Draft && letters.get(id).unwrap().state == State::Sent);
    letters.list.retain(|l| l.id != id);
    assert!(now(&root.join(&save(&mut letters, "Gardé.", &read).unwrap().letter.markdown)).contains("Gardé."));
    let _ = std::fs::remove_dir_all(&root);
}

/// A source changed by hand is read again: its list fields made anew.
#[test]
fn a_source_changed_by_hand_is_read_again() {
    let (root, mut letters) = letters_in("refresh");
    let ctx = context(&Invented);
    let (h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let (letter, _) = written::create(&mut letters, h.clone(), &body, "", &ctx).unwrap();
    assert!(!written::refresh(&mut letters, &letter.id, date(2026, 12, 12)), "unchanged: not read");
    let mut by_hand = h.clone();
    by_hand.subject = "Écrit à la main".into();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    std::fs::write(root.join(&letter.markdown), header::write(&by_hand, "Texte changé à la main, plus long que le premier.")).unwrap();
    assert!(written::refresh(&mut letters, &letter.id, date(2026, 12, 12)));
    assert_eq!(letters.get(&letter.id).unwrap().reading.why, "Écrit à la main");
    assert!(letters.text(letters.get(&letter.id).unwrap()).contains("changé à la main"));
    let _ = std::fs::remove_dir_all(&root);
}

/// A profile that holds its place in fields: set by the letter's format
/// (the US town line, the state, the ZIP), the country named only abroad.
struct InFields;

impl Profile for InFields {
    fn sender(&self, _: &str, _: &str) -> Option<ProfileSender> {
        Some(ProfileSender { name: "Pat Example".into(), place_name: "Example Studio".into(), street: vec!["742 Evergreen Terrace".into()], postcode: "62704".into(), city: "Springfield".into(), state: "IL".into(), country: "US".into(), ..ProfileSender::default() })
    }
}

#[test]
fn a_place_in_fields_is_set_by_the_format() {
    let us = format::get("us").unwrap();
    let fr = format::get("fr").unwrap();
    let found = InFields.sender("me", "work").unwrap();
    assert_eq!(found.lines_in(&us, "en"), vec!["Example Studio", "742 Evergreen Terrace", "SPRINGFIELD IL 62704"]);
    let abroad = found.lines_in(&fr, "fr");
    assert_eq!(abroad.len(), 4, "{abroad:?}");
    assert!(abroad[2].starts_with("62704 "), "the French order for a French letter: {abroad:?}");
    // Written out when sent, with the format's lines.
    let mut h = Header { format: "us".into(), ..Header::default() };
    h.from = Sender { person: "me".into(), place: "work".into(), ..Sender::default() };
    let sent = written_out(&h, &context(&InFields), date(2026, 12, 14), "post", "");
    assert_eq!(sent.from.address, "Example Studio\n742 Evergreen Terrace\nSPRINGFIELD IL 62704");
}

/// Sample with a signature kept, 300 × 60 pixels.
struct Signed;

impl Profile for Signed {
    fn sender(&self, person: &str, place: &str) -> Option<ProfileSender> {
        Invented.sender(person, place)
    }

    fn signature(&self, person: &str) -> Option<crate::signature::Signature> {
        let mut ink = crate::signature::Rgba::blank(300, 60);
        for x in 0..300 {
            for y in [0, 30, 59] {
                ink.pixels[(y * 300 + x) * 4..][..4].copy_from_slice(&[10, 20, 90, 255]);
            }
        }
        (person == "me").then(|| crate::signature::Signature::from_rgba(ink).unwrap())
    }
}

/// The signature's picture takes the pen's place above the printed name, at
/// most 60 × 20 mm with its proportions, only on a letter that asks for it;
/// asked for and not kept, it is said and the pen's place stays.
#[test]
fn the_signatures_picture_stands_above_the_name_when_asked() {
    let fonts = Fonts::load().unwrap();
    let (mut h, body) = header::parse(EXAMPLE).unwrap().unwrap();
    let place = |laid: &layout::Laid| laid.pages.iter().flatten().find_map(|m| if let layout::Mark::Signature { x, y, width, height } = m { Some((*x, *y, *width, *height)) } else { None });
    let plain = layout::lay_out(&h, &body, &context(&Signed), &fonts);
    assert!(place(&plain).is_none() && plain.signature.is_none());
    h.signature_picture = true;
    let laid = layout::lay_out(&h, &body, &context(&Signed), &fonts);
    let (_, y, width, height) = place(&laid).unwrap();
    let mm = 72.0 / 25.4;
    let kept = Signed.signature("me").unwrap();
    assert!(width <= 60.01 * mm && height <= 20.01 * mm, "{width} × {height}");
    assert!((width / height - kept.width as f32 / kept.height as f32).abs() < 0.01, "{width} × {height}");
    let name = laid.pages[0].iter().rev().find_map(|m| if let layout::Mark::Text { baseline, text, .. } = m { (text == "Camille" || text.starts_with("Camille Ex")).then_some(*baseline) } else { None }).unwrap();
    assert!(name > y + height, "the name under the picture");
    let source = header::write(&h, &body);
    let with = render(&source, &context(&Signed)).unwrap();
    assert!(with.pdf.windows(6).any(|w| w == b"/Image") && with.pdf.windows(9).any(|w| w == b"/OutputIn"), "drawn, and still archival");
    assert_eq!(with.pdf, render(&source, &context(&Signed)).unwrap().pdf);
    let none = render(&source, &context(&Invented)).unwrap();
    assert!(none.remarks.contains(&Remark::NoSignature) && !with.remarks.contains(&Remark::NoSignature));
}
