// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A small form made up for tests (this module's, the agents' and the
//! window's): one A4 page holding each kind of field a French form uses,
//! named in invented words. Built in this crate's tests and, through the
//! feature `test-hooks`, in the tests of the crates built on it; never in
//! Sioul's programs.
//!
//! | Field | Kind | |
//! |---|---|---|
//! | `identity.name` | text, size fitted | its label "Nom de naissance" |
//! | `identity.birth` | date, "dd/mm/yyyy" | |
//! | `address` | text on several lines | |
//! | `ssn` | 13 boxes of one letter | |
//! | `agree` | a box, its state "Oui" | |
//! | `civility` | two buttons, "Madame" and "Monsieur" | |
//! | `country` | a drop-down, FR "France", BE "Belgique" | |
//! | `colours` | a list, several chosen | |
//! | `locked` | read-only, "fixed" | |
//! | `signature` | a signature field | |

use lopdf::xref::XrefType;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// How the made-up form is made.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    /// An XFA part beside the fields.
    pub xfa: bool,
    /// An XFA form alone: no fields, and only Acrobat draws it.
    pub xfa_only: bool,
    /// Encrypted (RC4 of 128 bits) with no password to open, filling allowed.
    pub encrypted: bool,
    /// The page turned (`/Rotate`).
    pub rotate: i64,
    /// A cross-reference table, not a stream.
    pub table: bool,
}

/// The form with each kind of field.
pub fn form() -> Vec<u8> {
    Sample::default().bytes()
}

fn string(text: &str) -> Object {
    Object::string_literal(text.as_bytes().to_vec())
}

fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Object {
    Object::Array(vec![x0.into(), y0.into(), x1.into(), y1.into()])
}

impl Sample {
    pub fn bytes(&self) -> Vec<u8> {
        let mut doc = Document::with_version("1.7");
        doc.trailer.set("ID", Object::Array(vec![string("0123456789abcdef"), string("fedcba9876543210")]));
        if self.table {
            doc.reference_table.cross_reference_type = XrefType::CrossReferenceTable;
        }
        let pages = doc.new_object_id();
        let page = doc.new_object_id();
        let helv = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
        let content = doc.add_object(Stream::new(Dictionary::new(), b"BT /Helv 12 Tf 72 800 Td (Formulaire d'essai) Tj ET\n".to_vec()));
        let mut annots: Vec<Object> = Vec::new();
        let mut fields: Vec<Object> = Vec::new();
        let widget = |doc: &mut Document, annots: &mut Vec<Object>, mut dict: Dictionary| -> ObjectId {
            dict.set("Type", "Annot");
            dict.set("Subtype", "Widget");
            dict.set("P", page);
            dict.set("F", 4);
            let id = doc.add_object(dict);
            annots.push(id.into());
            id
        };
        let box_states = |doc: &mut Document, on: &str| -> Dictionary {
            let bbox = rect(0, 0, 14, 14);
            let on_id = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => bbox.clone() }, b"q 0 g 2 2 10 10 re f Q\n".to_vec()));
            let off_id = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => bbox }, Vec::new()));
            let mut states = Dictionary::new();
            states.set(on.as_bytes().to_vec(), on_id);
            states.set("Off", off_id);
            dictionary! { "N" => states }
        };
        if !self.xfa_only {
            // identity: a parent of two fields.
            let identity = doc.new_object_id();
            let name = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => string("name"), "TU" => string("Nom de naissance"), "Parent" => identity, "Rect" => rect(72, 760, 300, 780), "DA" => string("/Helv 0 Tf 0 g") });
            let js = doc.add_object(Stream::new(Dictionary::new(), b"AFDate_FormatEx(\"dd/mm/yyyy\");".to_vec()));
            let birth = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => string("birth"), "Parent" => identity, "Rect" => rect(320, 760, 450, 780), "AA" => dictionary! { "F" => dictionary! { "S" => "JavaScript", "JS" => js } } });
            doc.objects.insert(identity, Object::Dictionary(dictionary! { "T" => string("identity"), "Kids" => vec![Object::Reference(name), Object::Reference(birth)] }));
            fields.push(identity.into());
            let address = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => string("address"), "Ff" => 4096, "Rect" => rect(72, 680, 400, 740), "DA" => string("/Helv 10 Tf 0 0 0.5 rg") });
            fields.push(address.into());
            let ssn = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => string("ssn"), "Ff" => (1i64 << 24) | (1 << 23), "MaxLen" => 13, "Rect" => rect(72, 640, 332, 660), "Q" => 1 });
            fields.push(ssn.into());
            let states = box_states(&mut doc, "Oui");
            let agree = widget(&mut doc, &mut annots, dictionary! { "FT" => "Btn", "T" => string("agree"), "V" => "Off", "AS" => "Off", "AP" => states, "Rect" => rect(72, 600, 86, 614) });
            fields.push(agree.into());
            let civility = doc.new_object_id();
            let mut kids = Vec::new();
            for (state, x) in [("Madame", 72), ("Monsieur", 160)] {
                let states = box_states(&mut doc, state);
                let kid = widget(&mut doc, &mut annots, dictionary! { "Parent" => civility, "AS" => "Off", "AP" => states, "Rect" => rect(x, 560, x + 14, 574) });
                kids.push(Object::Reference(kid));
            }
            doc.objects.insert(civility, Object::Dictionary(dictionary! { "FT" => "Btn", "T" => string("civility"), "Ff" => (1i64 << 15) | (1 << 14), "V" => "Off", "Kids" => kids }));
            fields.push(civility.into());
            let country = widget(&mut doc, &mut annots, dictionary! { "FT" => "Ch", "T" => string("country"), "Ff" => 1i64 << 17, "Opt" => vec![Object::Array(vec![string("FR"), string("France")]), Object::Array(vec![string("BE"), string("Belgique")])], "Rect" => rect(72, 520, 200, 540) });
            fields.push(country.into());
            let colours = widget(&mut doc, &mut annots, dictionary! { "FT" => "Ch", "T" => string("colours"), "Ff" => 1i64 << 21, "Opt" => vec![string("Rouge"), string("Vert"), string("Bleu")], "Rect" => rect(72, 440, 200, 500) });
            fields.push(colours.into());
            let locked = widget(&mut doc, &mut annots, dictionary! { "FT" => "Tx", "T" => string("locked"), "Ff" => 1, "V" => string("fixed"), "Rect" => rect(72, 400, 200, 420) });
            fields.push(locked.into());
            let signature = widget(&mut doc, &mut annots, dictionary! { "FT" => "Sig", "T" => string("signature"), "Rect" => rect(350, 80, 550, 140) });
            fields.push(signature.into());
        }
        let mut form = dictionary! { "Fields" => fields, "DA" => string("/Helv 0 Tf 0 g"), "DR" => dictionary! { "Font" => dictionary! { "Helv" => helv } } };
        if self.xfa || self.xfa_only {
            let xfa = doc.add_object(Stream::new(Dictionary::new(), b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"></xdp:xdp>".to_vec()));
            form.set("XFA", xfa);
        }
        let form = doc.add_object(form);
        let mut page_dict = dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "MediaBox" => vec![Object::Integer(0), Object::Integer(0), Object::Real(595.28), Object::Real(841.89)],
            "Resources" => dictionary! { "Font" => dictionary! { "Helv" => helv } },
            "Contents" => content,
        };
        if !annots.is_empty() {
            page_dict.set("Annots", annots);
        }
        if self.rotate != 0 {
            page_dict.set("Rotate", self.rotate);
        }
        doc.objects.insert(page, Object::Dictionary(page_dict));
        doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1 }));
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages, "AcroForm" => form };
        if self.xfa_only {
            catalog.set("NeedsRendering", true);
        }
        let catalog = doc.add_object(catalog);
        doc.trailer.set("Root", catalog);
        if self.encrypted {
            let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V2 {
                document: &doc,
                owner_password: "owner of the form",
                user_password: "",
                key_length: 128,
                permissions: lopdf::Permissions::PRINTABLE | lopdf::Permissions::FILLABLE | lopdf::Permissions::ANNOTABLE,
            })
            .expect("an encryption of the tests");
            doc.encrypt(&state).expect("the form encrypted");
        }
        let mut out = Vec::new();
        doc.save_to(&mut out).expect("the form written");
        out
    }
}
