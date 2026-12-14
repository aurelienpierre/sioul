// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::sample::{self, Sample};
use super::*;
use crate::signature::{Rgba, Signature};
use lopdf::dictionary;

/// The field of that name.
fn field<'a>(form: &'a Form, name: &str) -> &'a Field {
    form.fields.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field {name}: {:?}", form.fields.iter().map(|f| &f.name).collect::<Vec<_>>()))
}

/// A picture three times as wide as it is high, all ink but one pixel (so that it reads as drawn, not scanned).
fn wide_signature() -> Signature {
    let mut ink = Rgba::blank(300, 100);
    for p in ink.pixels.chunks_exact_mut(4) {
        p.copy_from_slice(&[10, 20, 90, 255]);
    }
    ink.set(0, 0, [10, 20, 90, 254]);
    Signature::from_rgba(ink).unwrap()
}

/// The document, as lopdf reads it.
fn doc(bytes: &[u8]) -> lopdf::Document {
    lopdf::Document::load_mem(bytes).unwrap()
}

/// The page's content, every stream in its order, decoded.
fn page_content(doc: &lopdf::Document) -> String {
    let page = *doc.get_pages().get(&1).unwrap();
    String::from_utf8_lossy(&doc.get_page_content(page)).into_owned()
}

/// The six numbers before each `cm` of a content.
fn matrices(content: &str) -> Vec<Vec<f32>> {
    content.lines().filter(|l| l.ends_with(" cm")).map(|l| l.split_whitespace().take(6).map(|n| n.parse().unwrap()).collect()).collect()
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

/// Each kind of field read with its name, label, kind, value, choices,
/// marks and place, in the order of the page (top to bottom, then left to right).
#[test]
fn a_form_s_fields_are_read() {
    let form = read(&sample::form()).unwrap();
    assert_eq!(form.xfa, Xfa::None);
    assert!(!form.encrypted && !form.signed);
    assert_eq!(form.pages.len(), 1);
    assert!((form.pages[0].width - 210.0).abs() < 0.1 && (form.pages[0].height - 297.0).abs() < 0.1, "{:?}", form.pages[0]);
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["identity.name", "identity.birth", "address", "ssn", "agree", "civility", "country", "colours", "locked", "signature"]);
    let name = field(&form, "identity.name");
    assert_eq!((name.kind, name.label.as_str(), name.value.as_str()), (Kind::Text, "Nom de naissance", ""));
    let place = name.places[0];
    assert_eq!((place.page, place.x, place.width), (1, 25.4, 80.4));
    assert!((place.y - 21.8).abs() < 0.1 && (place.height - 7.1).abs() < 0.1, "{place:?}");
    let birth = field(&form, "identity.birth");
    assert_eq!((birth.kind, birth.date_format.as_str()), (Kind::Date, "dd/mm/yyyy"));
    assert!(field(&form, "address").multiline);
    let ssn = field(&form, "ssn");
    assert!(ssn.comb && ssn.max_len == 13 && !ssn.multiline);
    let agree = field(&form, "agree");
    assert_eq!((agree.kind, agree.value.as_str()), (Kind::Check, ""));
    assert_eq!(agree.options, [Choice { value: "Oui".into(), label: "Oui".into() }]);
    let civility = field(&form, "civility");
    assert_eq!(civility.kind, Kind::Radio);
    assert_eq!(civility.options.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), ["Madame", "Monsieur"]);
    assert_eq!(civility.places.len(), 2);
    let country = field(&form, "country");
    assert_eq!(country.kind, Kind::Choice);
    assert_eq!(country.options[1], Choice { value: "BE".into(), label: "Belgique".into() });
    let colours = field(&form, "colours");
    assert!(colours.kind == Kind::List && colours.multiple && colours.options.len() == 3);
    let locked = field(&form, "locked");
    assert!(locked.read_only && locked.value == "fixed");
    assert_eq!(field(&form, "signature").kind, Kind::Signature);
}

/// Every kind filled, read back from the copy: a text with French letters,
/// a date given as 2026-12-14 written as the field writes dates, lines, a
/// comb, a box ticked, a button chosen, a drop-down by its label, a list of
/// two. The copy is the original's bytes then the update; readers are
/// asked to draw the fields again; each text's appearance draws it in WinAnsi.
#[test]
fn a_form_is_filled_and_reads_back() {
    let original = sample::form();
    let request = Fill {
        values: vec![
            ("identity.name".into(), Given::Text("Émeraude Exemple".into())),
            ("identity.birth".into(), Given::Text("2026-12-14".into())),
            ("address".into(), Given::Text("1 rue de l'Exemple\n75011 Paris".into())),
            ("ssn".into(), Given::Text("1234567890123".into())),
            ("agree".into(), Given::Check(true)),
            ("civility".into(), Given::Text("madame".into())),
            ("country".into(), Given::Text("Belgique".into())),
            ("colours".into(), Given::Many(vec!["Rouge".into(), "bleu".into()])),
        ],
        ..Fill::default()
    };
    let out = fill(&original, &request).unwrap();
    assert!(out.starts_with(&original), "the original's bytes come first, untouched");
    let form = read(&out).unwrap();
    assert_eq!(field(&form, "identity.name").value, "Émeraude Exemple");
    assert_eq!(field(&form, "identity.birth").value, "14/12/2026");
    assert_eq!(field(&form, "address").value, "1 rue de l'Exemple\n75011 Paris");
    assert_eq!(field(&form, "ssn").value, "1234567890123");
    assert_eq!(field(&form, "agree").value, "Oui");
    assert_eq!(field(&form, "civility").value, "Madame");
    assert_eq!(field(&form, "country").value, "BE");
    assert_eq!(field(&form, "colours").values, ["Rouge", "Bleu"]);
    assert_eq!(field(&form, "locked").value, "fixed", "untouched");
    let doc = doc(&out);
    let catalog = doc.catalog().unwrap();
    let acro = dict_of(&doc, catalog.get(b"AcroForm").unwrap()).unwrap();
    assert_eq!(acro.get(b"NeedAppearances").unwrap().as_bool().unwrap(), true);
    // The name's appearance draws it in Helvetica, É as WinAnsi's 0xC9.
    let annots = doc.get_dictionary(*doc.get_pages().get(&1).unwrap()).unwrap().get(b"Annots").unwrap().as_array().unwrap().clone();
    let drawn: Vec<Vec<u8>> = annots
        .iter()
        .filter_map(|a| doc.get_dictionary(a.as_reference().ok()?).ok())
        .filter_map(|w| w.get(b"AP").ok().and_then(|ap| dict_of(&doc, ap)).and_then(|ap| ap.get(b"N").ok()).and_then(|n| n.as_reference().ok()))
        .filter_map(|n| doc.get_object(n).ok()?.as_stream().ok()?.decompressed_content().ok())
        .collect();
    let needle: &[u8] = b"(\xc9meraude Exemple) Tj";
    assert!(drawn.iter().any(|d| d.windows(needle.len()).any(|w| w == needle)), "the name drawn");
    // The box ticked and the button chosen show their state.
    let shown: Vec<String> = annots.iter().filter_map(|a| doc.get_dictionary(a.as_reference().ok()?).ok()).filter_map(|w| w.get(b"AS").ok().and_then(|s| name_of(s))).collect();
    assert_eq!(shown.iter().filter(|s| *s == "Oui" || *s == "Madame").count(), 2, "{shown:?}");
    assert!(shown.contains(&"Off".to_string()), "Monsieur stays off: {shown:?}");
    // Filled again from the copy: an update after the update, the box unticked.
    let again = fill(&out, &Fill { values: vec![("agree".into(), Given::Text("non".into()))], ..Fill::default() }).unwrap();
    assert!(again.starts_with(&out));
    assert_eq!(field(&read(&again).unwrap(), "agree").value, "");
    assert_eq!(field(&read(&again).unwrap(), "identity.name").value, "Émeraude Exemple");
}

/// A value that does not fit says which field and why, and nothing is made.
#[test]
fn a_value_that_does_not_fit_writes_nothing() {
    let form = sample::form();
    let one = |name: &str, given: Given| fill(&form, &Fill { values: vec![(name.into(), given)], ..Fill::default() }).unwrap_err();
    assert_eq!(one("nobody", Given::Text("x".into())), Problem::NoField("nobody".into()));
    assert_eq!(one("locked", Given::Text("x".into())), Problem::ReadOnly("locked".into()));
    assert_eq!(one("ssn", Given::Text("12345678901234".into())), Problem::TooLong { field: "ssn".into(), most: 13 });
    assert_eq!(one("country", Given::Text("Spain".into())), Problem::NotAChoice { field: "country".into(), given: "Spain".into(), choices: vec!["France".into(), "Belgique".into()] });
    assert_eq!(one("civility", Given::Check(true)), Problem::WrongValue { field: "civility".into() });
    assert_eq!(one("agree", Given::Many(vec!["Oui".into()])), Problem::WrongValue { field: "agree".into() });
    assert_eq!(one("signature", Given::Text("me".into())), Problem::WrongValue { field: "signature".into() });
    assert_eq!(one("identity.name", Given::Check(true)), Problem::WrongValue { field: "identity.name".into() });
    assert_eq!(fill(&form, &Fill::default()).unwrap_err(), Problem::Nothing);
    // A sentence an agent can act on.
    assert!(Problem::NoField("nobody".into()).to_string().contains("pdf_form lists its fields"));
}

/// The signature in its field, fitted and centred, its proportions kept;
/// on a turned page, turned with it so that it shows upright; at a place of
/// a page in millimetres; a page or a place that is not there refused. The
/// picture is an image with its alpha as a soft mask.
#[test]
fn a_signature_is_placed_in_its_field_and_at_a_place() {
    let picture = wide_signature();
    assert_eq!((picture.width, picture.height), (300, 100));
    let signed = |sample: Sample, at: SignAt| fill(&sample.bytes(), &Fill { signature: Some(Signing { picture: picture.clone(), at }), ..Fill::default() });
    let out = signed(Sample::default(), SignAt::Field("signature".into())).unwrap();
    let d = doc(&out);
    let content = page_content(&d);
    assert!(close(&matrices(&content)[0], &[180.0, 0.0, 0.0, 60.0, 360.0, 80.0]), "{content}");
    assert!(content.starts_with("q\n"), "the page's own content kept inside q … Q: {content}");
    let page = d.get_dictionary(*d.get_pages().get(&1).unwrap()).unwrap();
    let resources = dict_of(&d, page.get(b"Resources").unwrap()).unwrap();
    let objects = dict_of(&d, resources.get(b"XObject").unwrap()).unwrap();
    let image = objects.iter().find_map(|(_, o)| d.get_object(o.as_reference().ok()?).ok()?.as_stream().ok().cloned()).unwrap();
    assert_eq!(image.dict.get(b"Subtype").unwrap().as_name().unwrap(), b"Image");
    assert_eq!((image.dict.get(b"Width").unwrap().as_i64().unwrap(), image.dict.get(b"Height").unwrap().as_i64().unwrap()), (300, 100));
    assert!(image.dict.get(b"SMask").unwrap().as_reference().is_ok(), "its alpha as a soft mask");
    assert!(dict_of(&d, page.get(b"Resources").unwrap()).unwrap().get(b"Font").is_ok(), "the page's own resources kept");
    // A page turned a quarter: the picture turned with it, upright as it shows.
    let turned = signed(Sample { rotate: 90, ..Sample::default() }, SignAt::Field("signature".into())).unwrap();
    assert!(close(&matrices(&page_content(&doc(&turned)))[0], &[0.0, 60.0, -20.0, 0.0, 460.0, 80.0]), "{}", page_content(&doc(&turned)));
    // At a place: 20 mm from the left, 250 mm from the top, 42 mm wide (14 high).
    let placed = signed(Sample::default(), SignAt::Place { page: 1, x: 20.0, y: 250.0, width: 42.0, height: 0.0 }).unwrap();
    let k = POINTS_PER_MM;
    let expected = [42.0 * k, 0.0, 0.0, 14.0 * k, 20.0 * k, 841.89 - 264.0 * k];
    assert!(close(&matrices(&page_content(&doc(&placed)))[0], &expected), "{}", page_content(&doc(&placed)));
    assert_eq!(signed(Sample::default(), SignAt::Place { page: 2, x: 10.0, y: 10.0, width: 40.0, height: 0.0 }).unwrap_err(), Problem::NoPage(2));
    assert_eq!(signed(Sample::default(), SignAt::Place { page: 1, x: 400.0, y: 10.0, width: 40.0, height: 0.0 }).unwrap_err(), Problem::BadPlace);
    assert_eq!(signed(Sample::default(), SignAt::Field("nobody".into())).unwrap_err(), Problem::NoField("nobody".into()));
    // Signed and filled at once, then read: the values there, the form still a form.
    let both = fill(&sample::form(), &Fill { values: vec![("identity.name".into(), Given::Text("Alix".into()))], signature: Some(Signing { picture, at: SignAt::Field("signature".into()) }), flatten: false }).unwrap();
    assert_eq!(field(&read(&both).unwrap(), "identity.name").value, "Alix");
}

/// Flattened: each field drawn into the page as it shows (a text filled, a
/// box ticked), the fields taken out of the page and the form, nothing
/// left to change; the signature drawn too.
#[test]
fn a_form_is_flattened() {
    let request = Fill {
        values: vec![("identity.name".into(), Given::Text("Émeraude".into())), ("agree".into(), Given::Check(true))],
        signature: Some(Signing { picture: wide_signature(), at: SignAt::Field("signature".into()) }),
        flatten: true,
    };
    let out = fill(&sample::form(), &request).unwrap();
    let form = read(&out).unwrap();
    assert!(form.fields.is_empty(), "{:?}", form.fields);
    let d = doc(&out);
    assert!(d.catalog().unwrap().get(b"AcroForm").is_err(), "no form left");
    let page = d.get_dictionary(*d.get_pages().get(&1).unwrap()).unwrap();
    assert!(page.get(b"Annots").is_err(), "no widget left on the page");
    let content = page_content(&d);
    // The name, the box (its state's appearance), the two buttons (off), and the signature.
    assert_eq!(content.matches(" Do").count(), 5, "{content}");
    let objects = dict_of(&d, dict_of(&d, page.get(b"Resources").unwrap()).unwrap().get(b"XObject").unwrap()).unwrap();
    let texts: Vec<Vec<u8>> = objects.iter().filter_map(|(_, o)| d.get_object(o.as_reference().ok()?).ok()?.as_stream().ok()?.decompressed_content().ok()).collect();
    assert!(texts.iter().any(|t| t.windows(10).any(|w| w == b"(\xc9meraude)")), "the name drawn into the page");
    assert!(texts.iter().any(|t| t.windows(10).any(|w| w == b"10 10 re f")), "the box's tick drawn into the page");
}

/// A form encrypted with no password to open (filling allowed, changes
/// not): read, filled, and its copy still encrypted, nothing of the value
/// in clear in the update.
#[test]
fn an_encrypted_form_is_filled_and_stays_encrypted() {
    let original = Sample { encrypted: true, ..Sample::default() }.bytes();
    let form = read(&original).unwrap();
    assert!(form.encrypted);
    assert_eq!(field(&form, "identity.birth").date_format, "dd/mm/yyyy", "its scripts decrypted");
    assert_eq!(field(&form, "locked").value, "fixed");
    let out = fill(&original, &Fill { values: vec![("identity.name".into(), Given::Text("Quillmere".into()))], ..Fill::default() }).unwrap();
    assert!(out.starts_with(&original));
    assert!(!out[original.len()..].windows(9).any(|w| w == b"Quillmere"), "nothing in clear");
    assert!(doc(&out).encryption_state.is_some(), "still encrypted");
    let again = read(&out).unwrap();
    assert!(again.encrypted);
    assert_eq!(field(&again, "identity.name").value, "Quillmere");
}

/// A PDF that needs a password to open is said, not read.
#[test]
fn a_form_that_needs_a_password_is_said() {
    let mut d = lopdf::Document::with_version("1.7");
    d.trailer.set("ID", lopdf::Object::Array(vec![lopdf::Object::string_literal("0123456789abcdef"), lopdf::Object::string_literal("fedcba9876543210")]));
    let pages = d.new_object_id();
    let page = d.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()] });
    d.objects.insert(pages, lopdf::Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![lopdf::Object::Reference(page)], "Count" => 1 }));
    let catalog = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    d.trailer.set("Root", catalog);
    let mut plain = Vec::new();
    d.clone().save_to(&mut plain).unwrap();
    assert!(!has_form(&plain), "a PDF with no form offers none");
    assert!(read(&plain).unwrap().fields.is_empty());
    let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V2 { document: &d, owner_password: "owner", user_password: "secret", key_length: 128, permissions: lopdf::Permissions::all() }).unwrap();
    d.encrypt(&state).unwrap();
    let mut locked = Vec::new();
    d.save_to(&mut locked).unwrap();
    assert_eq!(read(&locked).unwrap_err(), Problem::Password);
    assert!(matches!(read(b"hello"), Err(Problem::NotPdf(_))));
    assert!(has_form(&sample::form()));
}

/// XFA: alone, said and never filled; beside fields, filled through them,
/// the copy without its XFA part.
#[test]
fn xfa_forms_are_said_and_filled_through_their_fields() {
    let only = Sample { xfa_only: true, ..Sample::default() }.bytes();
    let form = read(&only).unwrap();
    assert_eq!((form.xfa, form.fields.len()), (Xfa::Only, 0));
    assert!(has_form(&only), "offered, so that the window says why it cannot be filled");
    assert_eq!(fill(&only, &Fill { flatten: true, ..Fill::default() }).unwrap_err(), Problem::XfaOnly);
    assert!(Problem::XfaOnly.to_string().contains("XFA"));
    let both = Sample { xfa: true, ..Sample::default() }.bytes();
    assert_eq!(read(&both).unwrap().xfa, Xfa::Both);
    let out = fill(&both, &Fill { values: vec![("identity.name".into(), Given::Text("Alix".into()))], ..Fill::default() }).unwrap();
    let again = read(&out).unwrap();
    assert_eq!((again.xfa, field(&again, "identity.name").value.as_str()), (Xfa::None, "Alix"));
}

/// The files others write: a cross-reference table rather than a stream,
/// bytes before the header, a `startxref` that points nowhere (the table
/// rebuilt, the file written anew first); each filled and read back.
#[test]
fn tables_and_damaged_files_are_filled() {
    let values = Fill { values: vec![("identity.name".into(), Given::Text("Alix".into()))], ..Fill::default() };
    let table = Sample { table: true, ..Sample::default() }.bytes();
    let out = fill(&table, &values).unwrap();
    assert!(out[table.len()..].windows(6).any(|w| w == b"\nxref\n"), "the update's own table");
    assert_eq!(field(&read(&out).unwrap(), "identity.name").value, "Alix");
    let mut junk = b"junk before the header\n".to_vec();
    junk.extend_from_slice(&sample::form());
    assert_eq!(field(&read(&fill(&junk, &values).unwrap()).unwrap(), "identity.name").value, "Alix");
    let mut damaged = table.clone();
    let at = damaged.windows(9).rposition(|w| w == b"startxref").unwrap() + 10;
    let end = at + damaged[at..].iter().position(|b| !b.is_ascii_digit()).unwrap();
    damaged.splice(at..end, b"999999".iter().copied());
    let out = fill(&damaged, &values).unwrap();
    assert_eq!(field(&read(&out).unwrap(), "identity.name").value, "Alix");
}

/// Dates written in a field's own format; the format read from a script.
#[test]
fn dates_are_written_in_the_field_s_format() {
    let day = jiff::civil::date(2026, 12, 4);
    assert_eq!(write_date(day, "dd/mm/yyyy"), "04/12/2026");
    assert_eq!(write_date(day, "d mmmm yyyy"), "4 December 2026");
    assert_eq!(write_date(day, "yy-mm-dd"), "26-12-04");
    assert_eq!(write_date(day, "mmm d, yyyy"), "Dec 4, 2026");
    assert_eq!(date_format_in("AFDate_FormatEx(\"dd/mm/yyyy\");"), Some("dd/mm/yyyy".into()));
    assert_eq!(date_format_in("AFDate_FormatEx('yyyy-mm-dd')"), Some("yyyy-mm-dd".into()));
    assert_eq!(date_format_in("AFDate_Format(1);"), Some("m/d/yy".into()));
    assert_eq!(date_format_in("AFNumber_Format(2, 0, 0, 0, \"€\", false);"), None);
}

/// How a field is drawn: its default appearance read, letters in WinAnsi,
/// Helvetica's widths, lines cut between words.
#[test]
fn a_field_is_drawn_as_its_form_asks() {
    assert_eq!(draw::look_of("/Helv 0 Tf 0 g", 0), draw::Look { size: 0.0, colour: "0 g".into(), quadding: 0 });
    assert_eq!(draw::look_of("/F1 9 Tf 0 0 1 rg", 1), draw::Look { size: 9.0, colour: "0 0 1 rg".into(), quadding: 1 });
    assert_eq!((draw::win_ansi('é'), draw::win_ansi('€'), draw::win_ansi('œ'), draw::win_ansi('ж')), (0xe9, 0x80, 0x9c, b'?'));
    assert_eq!((draw::width(b'A'), draw::width(b'i'), draw::width(0xe9), draw::width(0xc9)), (667, 222, 556, 667));
    // At size 10, "one two" is 31.14 points wide: two lines in 30 points, one in 40.
    assert_eq!(draw::wrap(b"one two", 30.0, 10.0), vec![b"one".to_vec(), b"two".to_vec()]);
    assert_eq!(draw::wrap(b"one two", 40.0, 10.0), vec![b"one two".to_vec()]);
    assert_eq!(draw::wrap(b"abc\n\nd", 100.0, 10.0).len(), 3, "its own lines kept, an empty one too");
}

/// A path an agent gives stays in its folder on every system: rooted, with
/// a drive or a prefix, or climbing out with `..`, by either separator, it
/// leaves it; a path inside does not.
#[test]
fn a_path_that_leaves_its_folder_is_told_on_every_system() {
    for out in ["/etc/hosts", "\\etc\\hosts", "C:\\Windows\\win.ini", "c:/Windows/win.ini", "C:notes.pdf", "\\\\server\\share\\x.pdf", "\\\\?\\C:\\x.pdf", "//server/share/x.pdf", "..\\x.pdf", "../x.pdf", "Forms/../../x.pdf", "Forms\\..\\..\\x.pdf", " .. /x.pdf"] {
        assert!(leaves_its_folder(out), "{out}");
    }
    for inside in ["Forms/cerfa.pdf", "Forms\\cerfa.pdf", "cerfa.pdf", "./Forms/x.pdf", "a..b.pdf"] {
        assert!(!leaves_its_folder(inside), "{inside}");
    }
}
