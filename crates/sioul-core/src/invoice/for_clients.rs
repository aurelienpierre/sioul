// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! All that clients may ask of invoices (docs/clients.md, "The door with
//! invoices"): which invoices there are and whom each one names (`Named`:
//! no amount, no line's words), and a draft's client said by its new
//! address (`readdress_draft`), never an issued record's. A file of
//! `clients` names nothing else of `invoice` (`tools/check-modules.py`);
//! the other way is `clients::for_invoices`.

use super::Invoice;
use jiff::civil::Date;
use std::path::{Path, PathBuf};

pub use super::folder;

/// One invoice, or one draft, as clients need it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    /// Its address: `sioul:invoice/<number>`, or the draft's own.
    pub address: String,
    /// The draft's id; an issued one keeps the id of the draft it was.
    pub draft: String,
    /// "" while it is a draft.
    pub number: String,
    /// Its date, when it holds one.
    pub day: Option<Date>,
    /// Whom it bills, as chosen: a client's address, a card's, a profile's id, a name.
    pub client_ref: String,
    /// The card beside it, by its UID.
    pub contact: String,
    /// The records of clients' files its lines bill, by address, in the lines' order.
    pub rows: Vec<String>,
    /// Marked health: named by its number alone, and kept from agents.
    pub health: bool,
    /// A sync app's conflicted copy of a draft: the id it is a copy of; "" otherwise.
    pub copy_of: String,
}

impl Named {
    fn of(invoice: &Invoice) -> Named {
        Named {
            address: if invoice.number.is_empty() { crate::links::draft_uri(&invoice.draft) } else { crate::links::invoice_uri(&invoice.number) },
            draft: invoice.draft.clone(),
            number: invoice.number.clone(),
            day: invoice.date.trim().get(..10).and_then(|d| d.parse().ok()),
            client_ref: invoice.client_ref.clone(),
            contact: invoice.contact.clone(),
            rows: invoice.lines.iter().filter(|l| !l.row.is_empty()).map(|l| l.row.clone()).collect(),
            health: invoice.health,
            copy_of: invoice.copy_of.clone(),
        }
    }
}

/// Invoices read already, as clients need them, in the same order.
pub fn named(invoices: &[Invoice]) -> Vec<Named> {
    invoices.iter().map(Named::of).collect()
}

/// Every invoice of this device: the issued ones, then the drafts.
pub fn all() -> Vec<Named> {
    let folder = folder();
    let mut out = issued_in(&folder);
    out.extend(drafts_in(&folder));
    out
}

/// The issued invoices of the invoices' folder `dir` (`invoice::all_in`).
pub fn issued_in(dir: &Path) -> Vec<Named> {
    named(&super::all_in(dir))
}

/// The drafts of the invoices' folder `dir`, conflicted copies among them (`invoice::drafts_in`).
pub fn drafts_in(dir: &Path) -> Vec<Named> {
    named(&super::drafts_in(dir))
}

/// The drafts of an invoices' folder as they are at one moment, listed once
/// for as many `readdress_draft` as follow.
pub struct Drafts {
    dir: PathBuf,
    list: Vec<Invoice>,
}

impl Drafts {
    pub fn listed(dir: &Path) -> Drafts {
        Drafts { dir: dir.to_path_buf(), list: super::drafts_in(dir) }
    }
}

/// What `readdress_draft` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readdressed {
    /// No draft of that id was listed: an issued invoice's, a conflicted copy's, or none. Nothing written.
    NotADraft,
    /// It named that client already: nothing written.
    Already,
    /// Written, its client and its card said anew, the rest as it was listed.
    Written,
}

/// The draft `draft` billing `client_ref` from now on, `contact` the card
/// beside it: what the clients' move writes once every device knows clients.
/// **Only a draft's own file**, never an issued record nor a conflicted copy.
pub fn readdress_draft(drafts: &Drafts, draft: &str, client_ref: &str, contact: &str) -> Result<Readdressed, String> {
    let Some(found) = drafts.list.iter().find(|d| d.draft == draft && d.copy_of.is_empty()) else { return Ok(Readdressed::NotADraft) };
    if found.client_ref == client_ref {
        return Ok(Readdressed::Already);
    }
    let changed = Invoice { client_ref: client_ref.to_string(), contact: contact.to_string(), ..found.clone() };
    super::save_draft(&drafts.dir, &changed)?;
    Ok(Readdressed::Written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invoice::Line;

    fn invoice(draft: &str, number: &str, client_ref: &str) -> Invoice {
        Invoice { format: crate::invoice::record::FORMAT, draft: draft.into(), number: number.into(), client_ref: client_ref.into(), currency: "EUR".into(), ..Invoice::default() }
    }

    fn line(row: &str) -> Line {
        Line { row: row.into(), ..Line::of_time("Work", 60, 6000, "S", 2000) }
    }

    /// A draft by its own address, an issued invoice by its number's; the rows
    /// in the lines' order, a line without one passed over; the health mark;
    /// a date that does not read is no day.
    #[test]
    fn an_invoice_is_named_by_its_address_its_rows_and_its_health() {
        let (a, b) = ("sioul:client/c-1/db/visit/r-1", "sioul:client/c-1/db/visit/r-2");
        let draft = Invoice { date: "someday".into(), lines: vec![line(b), line(""), line(a)], ..invoice("d-1", "", "sioul:client/c-1") };
        let issued = Invoice { date: " 2026-11-03 ".into(), health: true, contact: "card-1".into(), ..invoice("d-0", "2026-014", "sioul:contact/card-1") };
        let named = named(&[draft, issued]);
        assert_eq!((named[0].address.as_str(), named[0].day, named[0].health), (crate::links::draft_uri("d-1").as_str(), None, false));
        assert_eq!(named[0].rows, [b, a]);
        assert_eq!((named[1].address.as_str(), named[1].day, named[1].health), ("sioul:invoice/2026-014", Some("2026-11-03".parse().unwrap()), true));
        assert_eq!((named[1].draft.as_str(), named[1].number.as_str(), named[1].client_ref.as_str(), named[1].contact.as_str()), ("d-0", "2026-014", "sioul:contact/card-1", "card-1"));
        assert!(named[1].rows.is_empty());
    }

    /// A draft is written with its new client and nothing else changed; named
    /// so already, it is not written; an issued record and a conflicted copy
    /// are never touched, byte for byte; the drafts are those listed before.
    #[test]
    fn only_a_draft_is_readdressed() {
        let dir = std::env::temp_dir().join(format!("sioul-readdress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(super::super::DRAFTS)).unwrap();
        super::super::save_draft(&dir, &Invoice { lines: vec![line("")], ..invoice("d-1", "", "sioul:contact/card-1") }).unwrap();
        let before = super::super::draft_in(&dir, "d-1").unwrap();
        let issued = dir.join(super::super::file_name("2026-001"));
        std::fs::write(&issued, toml::to_string(&invoice("d-0", "2026-001", "sioul:contact/card-1")).unwrap()).unwrap();
        let copy = dir.join(super::super::DRAFTS).join("d-1 (conflicted copy 2026-11-20 103000).toml");
        std::fs::write(&copy, toml::to_string(&invoice("d-1", "", "sioul:contact/card-2")).unwrap()).unwrap();
        let kept = (std::fs::read(&issued).unwrap(), std::fs::read(&copy).unwrap());
        let copied = super::super::drafts_in(&dir).into_iter().find(|d| !d.copy_of.is_empty()).unwrap().draft;
        let now = Drafts::listed(&dir);
        let client = "sioul:client/c-1";
        assert_eq!(readdress_draft(&now, "d-1", client, "card-1"), Ok(Readdressed::Written));
        for not_one in ["d-0", "2026-001", copied.as_str(), "", "d-2"] {
            assert_eq!(readdress_draft(&now, not_one, client, "card-1"), Ok(Readdressed::NotADraft), "{not_one}");
        }
        assert_eq!((std::fs::read(&issued).unwrap(), std::fs::read(&copy).unwrap()), kept, "the record and the copy as they were");
        let after = super::super::draft_in(&dir, "d-1").unwrap();
        assert_eq!((after.client_ref.as_str(), after.contact.as_str()), (client, "card-1"));
        assert_eq!(toml::to_string(&Invoice { client_ref: before.client_ref.clone(), contact: before.contact.clone(), ..after }).unwrap(), toml::to_string(&before).unwrap(), "nothing else changed");
        // Named so already: its file is not written, whatever it holds.
        let file = dir.join(super::super::DRAFTS).join("d-1.toml");
        let now = Drafts::listed(&dir);
        std::fs::write(&file, "as it is").unwrap();
        assert_eq!(readdress_draft(&now, "d-1", client, "card-9"), Ok(Readdressed::Already));
        assert_eq!(std::fs::read(&file).unwrap(), b"as it is");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
