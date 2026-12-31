// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The letters' country formats (docs/letters.md, "Country formats"): one
//! file per country, built in (`data/letter-formats/<cc>.toml`), read as the
//! invoices' presets are. No country has a code path of its own: the paper,
//! the margins, the blocks' places, the words in each language, the address
//! rules and the envelopes with their window are data.

use serde::Deserialize;
use std::collections::BTreeMap;

/// The built-in formats, by id.
const FILES: &[(&str, &str)] = &[("fr", include_str!("../../data/letter-formats/fr.toml")), ("us", include_str!("../../data/letter-formats/us.toml"))];

/// Those that are a file's variant (`[variant.<name>]`): their id, the file's, the variant's.
const VARIANTS: &[(&str, &str, &str)] = &[("us-modified", "us", "modified")];

/// Narrower than this beside the axis, an address starts at the window's own edge (mm).
const NARROW: f32 = 60.0;

/// A place on the sheet, in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct Spot {
    pub x: f32,
    pub top: f32,
    #[serde(default)]
    pub width: f32,
}

/// How a format writes an address block.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct AddressRules {
    pub max_lines: usize,
    pub max_chars: usize,
    /// "plain-capitals" (capitals, no accents, no punctuation), "capitals", or "" (as typed).
    #[serde(default)]
    pub last_line: String,
    /// The town's line from fields: "{postcode} {city}", "{city} {state} {postcode}".
    pub city_line: String,
}

/// A format's printed words in one language.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Words {
    pub subject: String,
    pub our_ref: String,
    pub your_ref: String,
    pub enclosures: String,
    pub cc: String,
    pub ps: String,
    pub registered: String,
    /// The date line with a place: "{place}, le {date}".
    pub date_line: String,
    /// The date line without one: "Le {date}".
    pub date_alone: String,
    /// The date: "{day} {month} {year}".
    pub day: String,
    /// How the first day of a month is written ("1er"); empty: as a number.
    #[serde(default)]
    pub first_day: String,
    pub months: Vec<String>,
    #[serde(default)]
    pub openings: Vec<String>,
    #[serde(default)]
    pub closings: Vec<String>,
}

/// A window envelope: where the sheet is folded, and two rectangles on the
/// unfolded sheet (left, top, right, bottom, in millimetres): `safe`, what
/// always shows through the window with its clearance kept, where the
/// address goes; `zone`, what may show, where nothing else goes.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Envelope {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub fold: Vec<f32>,
    pub safe: [f32; 4],
    pub zone: [f32; 4],
}

/// What another arrangement of a country's letter changes of its format.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Variant {
    pub name: String,
    pub date: Spot,
    pub closing_x: f32,
    pub signature_x: f32,
}

/// One country's format.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Format {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// The country it is for (ISO 3166-1): an address in another one is named last.
    pub country: String,
    /// "a4" or "letter".
    pub paper: String,
    pub language: String,
    /// Top, right, bottom, left.
    pub margins: [f32; 4],
    pub justify: bool,
    pub hyphenate: bool,
    pub sender: Spot,
    /// Whether the sender's block starts with the name (France), or with the address alone (the United States).
    pub sender_name: bool,
    pub date: Spot,
    /// The left edge of the recipient's block, when the window leaves room.
    pub recipient_x: f32,
    pub body_from: f32,
    /// The left edge of the closing; the left margin when the file names none.
    #[serde(default)]
    pub closing_x: Option<f32>,
    pub signature_x: f32,
    /// Empty lines left for the pen between the closing and the printed name.
    pub signature_lines: usize,
    /// The space between paragraphs, in lines.
    pub paragraph_gap: f32,
    /// The envelope used when the letter names none.
    pub default_envelope: String,
    pub address: AddressRules,
    pub words: BTreeMap<String, Words>,
    /// Its other arrangements (`VARIANTS`).
    #[serde(default)]
    pub variant: BTreeMap<String, Variant>,
    /// Its window envelopes (`[[envelope]]` in the file).
    #[serde(default, rename = "envelope")]
    pub envelopes: Vec<Envelope>,
}

/// The ids of the built-in formats.
pub fn ids() -> Vec<&'static str> {
    FILES.iter().map(|(id, _)| *id).chain(VARIANTS.iter().map(|(id, _, _)| *id)).collect()
}

/// The format of this id ("fr", "us", "us-modified"), read from its file; None for an id Sioul has no file for.
pub fn get(id: &str) -> Option<Format> {
    let id = id.trim().to_lowercase();
    if let Some((id, file, name)) = VARIANTS.iter().find(|(v, _, _)| *v == id) {
        let mut format = get(file)?;
        let variant = format.variant.remove(*name)?;
        (format.name, format.date, format.closing_x, format.signature_x) = (variant.name, variant.date, Some(variant.closing_x), variant.signature_x);
        format.id = id.to_string();
        return Some(format);
    }
    let (id, text) = FILES.iter().find(|(f, _)| *f == id)?;
    parse(id, text).ok()
}

fn parse(id: &str, text: &str) -> Result<Format, String> {
    let mut format: Format = toml::from_str(text).map_err(|e| format!("{id}.toml: {e}"))?;
    format.id = id.to_string();
    Ok(format)
}

impl Format {
    /// Its paper's width and height, in millimetres.
    pub fn paper_size(paper: &str) -> (f32, f32) {
        match paper {
            "letter" => (215.9, 279.4),
            _ => (210.0, 297.0),
        }
    }

    /// Its words in `language`, else in its own language.
    pub fn words(&self, language: &str) -> Words {
        self.words.get(language).or_else(|| self.words.get(&self.language)).cloned().unwrap_or_default()
    }

    /// The envelope of this id among its own.
    pub fn envelope(&self, id: &str) -> Option<&Envelope> {
        self.envelopes.iter().find(|e| e.id == id)
    }

    /// The left edge of the address block for an envelope: the format's
    /// axis, unless the window's safe rectangle starts further right, or
    /// leaves no room for an address there (a window on the other side).
    pub fn address_left(&self, envelope: &Envelope) -> f32 {
        let axis = self.recipient_x.max(envelope.safe[0]);
        if envelope.safe[2] - axis < NARROW { envelope.safe[0] } else { axis }
    }
}
