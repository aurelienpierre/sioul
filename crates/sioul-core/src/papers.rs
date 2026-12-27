// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The papers wallet (docs/papers.md): the papers asked again and again (an
//! identity card, the last tax notice, bank details, rent receipts, an
//! attestation), each with its file and how long it holds; a reminder before
//! one ends, early enough to renew it (a passport takes weeks, the
//! complémentaire santé solidaire does not renew by itself).
//!
//! `sioul-papers.toml` among Sioul's lists (the notes folder's root until
//! this device's lists moved, then the data folder's `records/`), the files
//! in the papers' folder (the notes folder's `papers/` until then): a
//! paper's `file` is named from that folder (`storage::Docs`).

use jiff::civil::Date;
use jiff::{Span, ToSpan};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "sioul-papers.toml";
pub const FOLDER: &str = "papers";

/// What a paper is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Identity,
    Passport,
    Residence,
    Driving,
    HealthCard,
    HealthCover,
    Insurance,
    TaxNotice,
    RentReceipt,
    BankDetails,
    Payslip,
    Certificate,
    Warranty,
    /// A procuration: someone you act for gave you a mandate (a bank's
    /// procuration, a civil-law mandate), revocable at any time.
    Procuration,
    /// A legal protection measure (a mandat de protection future, an
    /// habilitation familiale, a curatelle, a tutelle: one kind, its words
    /// in the title), a judge's or a notary's paper with its end: never a
    /// mark on the person it concerns (docs/persons.md).
    Protection,
    #[default]
    Other,
}

impl Kind {
    pub const ALL: [Kind; 16] = [
        Kind::Identity,
        Kind::Passport,
        Kind::Residence,
        Kind::Driving,
        Kind::HealthCard,
        Kind::HealthCover,
        Kind::Insurance,
        Kind::TaxNotice,
        Kind::RentReceipt,
        Kind::BankDetails,
        Kind::Payslip,
        Kind::Certificate,
        Kind::Warranty,
        Kind::Procuration,
        Kind::Protection,
        Kind::Other,
    ];

    /// The kinds an older Sioul (705576a) does not know: written `kind =
    /// "other"` with `measure` naming them, so that it still reads the
    /// wallet (an unknown kind would stop it reading every paper).
    pub fn newer(self) -> bool {
        matches!(self, Kind::Procuration | Kind::Protection)
    }

    /// "identity", "health-cover": its name in the file and in the strings (`paper-kind-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Kind::Identity => "identity",
            Kind::Passport => "passport",
            Kind::Residence => "residence",
            Kind::Driving => "driving",
            Kind::HealthCard => "health-card",
            Kind::HealthCover => "health-cover",
            Kind::Insurance => "insurance",
            Kind::TaxNotice => "tax-notice",
            Kind::RentReceipt => "rent-receipt",
            Kind::BankDetails => "bank-details",
            Kind::Payslip => "payslip",
            Kind::Certificate => "certificate",
            Kind::Warranty => "warranty",
            Kind::Procuration => "procuration",
            Kind::Protection => "protection",
            Kind::Other => "other",
        }
    }

    pub fn of(id: &str) -> Kind {
        Kind::ALL.into_iter().find(|k| k.id() == id).unwrap_or_default()
    }

    /// Where it is shown: identity, health, home, money, procurations and measures, warranties, others (`paper-family-<id>`).
    pub fn family(self) -> &'static str {
        match self {
            Kind::Procuration | Kind::Protection => "legal",
            Kind::Identity | Kind::Passport | Kind::Residence | Kind::Driving => "identity",
            Kind::HealthCard | Kind::HealthCover => "health",
            Kind::Insurance | Kind::RentReceipt => "home",
            Kind::TaxNotice | Kind::BankDetails | Kind::Payslip => "money",
            Kind::Warranty => "warranty",
            Kind::Certificate | Kind::Other => "other",
        }
    }

    /// How many days before it ends renewing starts: weeks of waiting for an
    /// appointment and the making of a passport or a card; a residence permit
    /// asked from four months before; the complémentaire santé solidaire two to
    /// four months before, as it does not renew by itself. None: a newer one comes on its own.
    pub fn lead_days(self) -> Option<i64> {
        match self {
            Kind::Identity | Kind::Passport | Kind::HealthCover => Some(90),
            // A residence permit is asked from four months before; a protection measure's
            // review must be asked of the judge before its end, or it lapses (service-public.gouv.fr F2120).
            Kind::Residence | Kind::Procuration | Kind::Protection => Some(120),
            Kind::Driving => Some(60),
            Kind::Insurance | Kind::Warranty => Some(30),
            _ => None,
        }
    }

    /// Asked "less than three months old" when sent (rent receipts, payslips,
    /// attestations); a tax notice is the last one, about a year.
    pub fn fresh_days(self) -> Option<i64> {
        match self {
            Kind::RentReceipt | Kind::Payslip | Kind::Certificate => Some(92),
            Kind::TaxNotice => Some(400),
            _ => None,
        }
    }

    /// How long it usually holds from its issue, in years, to propose an end:
    /// a French passport or identity card for an adult, ten years (cards made
    /// from 2021); the legal guarantee of conformity, two years from delivery.
    pub fn years(self) -> Option<i16> {
        match self {
            Kind::Identity | Kind::Passport => Some(10),
            Kind::Warranty => Some(2),
            _ => None,
        }
    }

    /// The kind a file's name or a mail's subject suggests: "avis_impot_2026.pdf"
    /// → a tax notice, by the words of each kind (`words::PaperKinds`), the
    /// kinds tried in this order.
    pub fn guess(words: &crate::words::Words, text: &str) -> Option<Kind> {
        // Folded, punctuation as spaces: "Avis_d'impôt-2026.pdf" → "avis d impot 2026 pdf".
        let plain = |text: &str| crate::text::fold(text).into_iter().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let padded = format!(" {} ", plain(text));
        let has = |list: &[String]| list.iter().map(|w| plain(w)).any(|w| !w.is_empty() && padded.contains(&format!(" {w} ")));
        let k = &words.papers.kinds;
        let kind = if has(&k.passport) {
            Kind::Passport
        } else if has(&k.identity) {
            Kind::Identity
        } else if has(&k.residence) {
            Kind::Residence
        } else if has(&k.driving) {
            Kind::Driving
        } else if has(&k.health_cover) {
            Kind::HealthCover
        } else if has(&k.health_card) {
            Kind::HealthCard
        } else if has(&k.tax_notice) {
            Kind::TaxNotice
        } else if has(&k.rent_receipt) {
            Kind::RentReceipt
        } else if has(&k.bank_details) {
            Kind::BankDetails
        } else if has(&k.payslip) {
            Kind::Payslip
        } else if has(&k.warranty) {
            Kind::Warranty
        } else if has(&k.insurance) {
            Kind::Insurance
        } else if has(&k.certificate) {
            Kind::Certificate
        } else {
            return None;
        };
        Some(kind)
    }
}

/// One paper.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paper {
    /// Its id, made once from its title when it enters the wallet: its address is `sioul:paper/<id>`.
    pub id: String,
    /// What it is: an identity card, a passport, a tax notice, a certificate… (`Kind`).
    #[serde(default)]
    pub kind: Kind,
    /// Its title, as the Papers page shows it.
    pub title: String,
    /// Its file: in the notes folder (`papers/…`), or anywhere.
    #[serde(default)]
    pub file: String,
    /// The day it was issued.
    #[serde(default, deserialize_with = "crate::budget::dates::optional")]
    pub issued: Option<Date>,
    /// The last day it holds.
    #[serde(default, deserialize_with = "crate::budget::dates::optional")]
    pub until: Option<Date>,
    /// Whose, in a household.
    #[serde(default)]
    pub holder: String,
    /// The person's own notes about it.
    #[serde(default)]
    pub notes: String,
    /// The task made to renew it, by UID.
    #[serde(default)]
    pub renewal: String,
    /// When it entered the wallet: one added after its renewal began is not reminded, you just saw it.
    #[serde(default, deserialize_with = "crate::budget::dates::optional")]
    pub added: Option<Date>,
    /// A kind an older Sioul does not know (`Kind::newer`), as the file
    /// writes it beside `kind = "other"`: read back into `kind`. An older
    /// Sioul rewriting the wallet drops it, the paper then "other".
    #[serde(default)]
    pub measure: String,
    /// Its file was kept by a rule where no antivirus could check it (a
    /// phone): shown "Not checked by an antivirus" until a device with one
    /// reads it, which takes the mark off, or takes the paper out on every
    /// device when it refuses the file (docs/rules.md, "Attachments kept as
    /// papers"). An older Sioul rewriting the wallet drops the mark; a
    /// newer device puts it back from the rules' record while the file is
    /// the one kept (`wiring::engine::Engine::restore_marks`).
    #[serde(default)]
    pub unchecked: bool,
    /// Its tags, the person's own words, each with its look (docs/looks.md):
    /// papers keep their own set. Written only when given; an older Sioul
    /// rewriting the wallet drops them.
    #[serde(default, deserialize_with = "crate::looks::tags_lenient")]
    pub tags: Vec<String>,
    /// What a later version writes in a paper, kept as it is and written back
    /// (`later::Later`): an older device rewriting the wallet no longer strips
    /// a newer one's keys, which the sharing would carry everywhere
    /// (security audit, second pass, B-5).
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// Where a paper stands, today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase", tag = "is", content = "date")]
pub enum Standing {
    /// Holds until then.
    Valid(Date),
    /// Holds until then, and renewing starts now.
    Renew(Date),
    /// Ended then.
    Ended(Date),
    /// Recent enough to send: issued then.
    Fresh(Date),
    /// Older than what is usually asked: issued then.
    Old(Date),
    /// Without a date that matters.
    Undated,
}

impl Paper {
    pub fn standing(&self, today: Date) -> Standing {
        if let Some(until) = self.until {
            if until < today {
                return Standing::Ended(until);
            }
            let starts = self.kind.lead_days().and_then(|d| until.checked_sub(d.days()).ok());
            return if starts.is_some_and(|s| s <= today) { Standing::Renew(until) } else { Standing::Valid(until) };
        }
        match (self.issued, self.kind.fresh_days()) {
            (Some(issued), Some(days)) if issued.checked_add(days.days()).is_ok_and(|limit| limit < today) => Standing::Old(issued),
            (Some(issued), Some(_)) => Standing::Fresh(issued),
            _ => Standing::Undated,
        }
    }

    /// When renewing starts, if it is renewed.
    pub fn renew_from(&self) -> Option<Date> {
        let until = self.until?;
        until.checked_sub(Span::new().days(self.kind.lead_days()?)).ok()
    }
}

/// A file name from elsewhere (an attachment's), as every system takes it:
/// the folder travels to Windows and macOS too. Its last part only, back
/// slashes included; what Windows refuses (":" would even write into a
/// hidden stream) as "-"; no final dot or space; a device name ("CON",
/// "NUL"…) with a "_" before it; "paper" when nothing is left.
fn portable_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = last.chars().map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']).to_string();
    if clean.is_empty() {
        return "paper".into();
    }
    let stem = clean.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if device { format!("_{clean}") } else { clean }
}

/// A name made a file's or a folder's name every system takes (`portable_name`):
/// a person's, for what Sioul keeps about them.
pub fn portable_name_of(name: &str) -> String {
    portable_name(name)
}

/// An end proposed from the issue, when the kind's usual length is known.
pub fn usual_end(kind: Kind, issued: Date) -> Option<Date> {
    issued.checked_add(Span::new().years(kind.years()?)).ok()?.yesterday().ok()
}

/// The papers' list and where their files are.
#[derive(Debug, Clone)]
pub struct Wallet {
    /// Where the list is (`MANIFEST`): Sioul's lists' folder.
    pub root: PathBuf,
    /// Where the papers' files are, and Sioul copies new ones.
    pub docs: crate::storage::Docs,
    pub papers: Vec<Paper>,
}

impl Default for Wallet {
    fn default() -> Wallet {
        Wallet { root: PathBuf::new(), docs: crate::storage::Places::under(Path::new("")).papers, papers: Vec::new() }
    }
}

#[derive(Deserialize, Default)]
struct File {
    #[serde(default, rename = "paper")]
    papers: Vec<Paper>,
}

impl Wallet {
    /// Read, changed by `change` and written back, all under the file's lock,
    /// which the sharing takes too: a change is set over the file as it is
    /// then, never over a copy read earlier. Returns what `change` returns.
    pub fn change_at<R>(places: &crate::storage::Places, change: impl FnOnce(&mut Wallet) -> R) -> Result<R, String> {
        crate::filelock::with_lock(&places.records.join(MANIFEST), || {
            let mut wallet = Wallet::load_at(places)?;
            let out = change(&mut wallet);
            wallet.save()?;
            Ok(out)
        })
    }

    /// `change_at`, everything under one notes folder as before the move.
    pub fn change<R>(root: &Path, change: impl FnOnce(&mut Wallet) -> R) -> Result<R, String> {
        Wallet::change_at(&crate::storage::Places::under(root), change)
    }

    /// The wallet at the root of a notes folder, its files in `papers/`, as
    /// before the move; empty when there is none yet.
    pub fn load(root: &Path) -> Result<Wallet, String> {
        Wallet::load_at(&crate::storage::Places::under(root))
    }

    /// The wallet where this device keeps it (`Config::places`); empty when there is none yet.
    pub fn load_at(places: &crate::storage::Places) -> Result<Wallet, String> {
        let root = places.records.as_path();
        let path = root.join(MANIFEST);
        let papers = match crate::files::read_list(&path) {
            Ok(Some(text)) => {
                let mut papers = toml::from_str::<File>(&text).map_err(|e| format!("{}: {e}", path.display()))?.papers;
                for paper in papers.iter_mut().filter(|p| p.kind == Kind::Other) {
                    let measure = Kind::of(&paper.measure);
                    if measure.newer() {
                        paper.kind = measure;
                    }
                }
                papers
            }
            Ok(None) => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        Ok(Wallet { root: root.to_path_buf(), docs: places.papers.clone(), papers })
    }

    pub fn get(&self, id: &str) -> Option<&Paper> {
        self.papers.iter().find(|p| p.id == id)
    }

    /// A paper's file, where it is on this computer.
    pub fn file_path(&self, paper: &Paper) -> Option<PathBuf> {
        if paper.file.is_empty() {
            return None;
        }
        Some(self.docs.path_of(&paper.file))
    }

    /// A paper added or changed (by id; a new one gets an id from its title); returns its id.
    pub fn put(&mut self, mut paper: Paper) -> String {
        if paper.id.is_empty() {
            let taken: Vec<String> = self.papers.iter().map(|p| p.id.clone()).collect();
            paper.id = crate::projects::new_id(&paper.title, &taken);
        }
        let id = paper.id.clone();
        match self.papers.iter_mut().find(|p| p.id == id) {
            Some(place) => *place = paper,
            None => self.papers.push(paper),
        }
        id
    }

    /// A paper taken out of the wallet; its file stays where it is.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.papers.len();
        self.papers.retain(|p| p.id != id);
        self.papers.len() != before
    }

    /// A file copied into the papers' folder, under a free name; its path
    /// as the list names it (`storage::Docs::named`: `papers/<name>` in the
    /// notes folder's layout, `<name>` in a folder of its own).
    pub fn keep_file(&self, source: &Path, name: &str) -> Result<String, String> {
        let folder = self.docs.folder.clone();
        crate::files::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        if source.starts_with(&folder) {
            return Ok(self.docs.named(source));
        }
        self.copy_file(source, name)
    }

    /// A file copied into the papers' folder under a free name, even when it
    /// lies in that folder already: what a rule keeps is always its own copy,
    /// so that its Undo never takes away a file it did not write (a letter's
    /// scan, a download placed there by hand). Its path as the list names it.
    pub fn copy_file(&self, source: &Path, name: &str) -> Result<String, String> {
        let folder = self.docs.folder.clone();
        crate::files::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let name = portable_name(name);
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, extension)) => (stem.to_string(), format!(".{extension}")),
            None => (name.clone(), String::new()),
        };
        // Whole, under a free name, never over a file: a copy cut short leaves nothing in the folder.
        let names = |n: u32| if n <= 1 { name.clone() } else { format!("{stem}-{n}{extension}") };
        let target = crate::filelock::place_new(source, &folder, &names, false).map_err(|e| format!("{}: {e}", folder.join(&name).display()))?;
        Ok(self.docs.named(&target))
    }

    /// Written whole, next to its place then moved: never half a file. Under the file's lock.
    pub fn save(&self) -> Result<(), String> {
        crate::filelock::with_lock(&self.root.join(MANIFEST), || self.write())?;
        // Every view of a paper reads it again (the Papers page, a person's page, the dates asked).
        crate::changes::said(crate::changes::Kind::Papers);
        // The rules read papers again at their next pass.
        crate::wiring::signals::raise("paper");
        Ok(())
    }

    fn write(&self) -> Result<(), String> {
        let mut doc = toml_edit::DocumentMut::new();
        doc.decor_mut().set_prefix("# Your papers: what each is, its file, how long it holds (docs/papers.md).\n\n");
        let mut list = toml_edit::ArrayOfTables::new();
        let date = |d: Date| toml_edit::value(toml_edit::Datetime { date: Some(toml_edit::Date { year: d.year() as u16, month: d.month() as u8, day: d.day() as u8 }), time: None, offset: None });
        for paper in &self.papers {
            let mut table = toml_edit::Table::new();
            table["id"] = toml_edit::value(&paper.id);
            // A kind an older Sioul does not know: "other" for it, the kind itself beside.
            table["kind"] = toml_edit::value(if paper.kind.newer() { Kind::Other.id() } else { paper.kind.id() });
            if paper.kind.newer() {
                table["measure"] = toml_edit::value(paper.kind.id());
            }
            table["title"] = toml_edit::value(&paper.title);
            for (name, text) in [("file", &paper.file), ("holder", &paper.holder), ("notes", &paper.notes), ("renewal", &paper.renewal)] {
                if !text.is_empty() {
                    table[name] = toml_edit::value(text);
                }
            }
            if let Some(d) = paper.issued {
                table["issued"] = date(d);
            }
            if let Some(d) = paper.until {
                table["until"] = date(d);
            }
            if let Some(d) = paper.added {
                table["added"] = date(d);
            }
            if paper.unchecked {
                table["unchecked"] = toml_edit::value(true);
            }
            if let Some(tags) = crate::looks::tags_array(&paper.tags) {
                table["tags"] = toml_edit::value(tags);
            }
            paper.other.write_into(&mut table);
            list.push(table);
        }
        doc.insert("paper", toml_edit::Item::ArrayOfTables(list));
        let path = self.root.join(MANIFEST);
        let temporary = self.root.join(format!("{MANIFEST}.new"));
        crate::files::write_whole(&path, &temporary, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn where_each_stands() {
        let today = day("2026-10-03");
        let passport = Paper { kind: Kind::Passport, until: Some(day("2026-12-20")), ..Paper::default() };
        assert_eq!(passport.standing(today), Standing::Renew(day("2026-12-20")), "within its three months");
        assert_eq!(passport.renew_from(), Some(day("2026-09-21")));
        let later = Paper { until: Some(day("2027-06-01")), ..passport.clone() };
        assert_eq!(later.standing(today), Standing::Valid(day("2027-06-01")));
        let ended = Paper { until: Some(day("2026-09-30")), ..passport };
        assert_eq!(ended.standing(today), Standing::Ended(day("2026-09-30")));
        let receipt = Paper { kind: Kind::RentReceipt, issued: Some(day("2026-06-01")), ..Paper::default() };
        assert_eq!(receipt.standing(today), Standing::Old(day("2026-06-01")));
        let fresh = Paper { issued: Some(day("2026-09-01")), ..receipt };
        assert_eq!(fresh.standing(today), Standing::Fresh(day("2026-09-01")));
        assert_eq!(Paper { kind: Kind::BankDetails, ..Paper::default() }.standing(today), Standing::Undated);
        assert_eq!(usual_end(Kind::Passport, day("2017-03-12")), Some(day("2027-03-11")));
        assert_eq!(usual_end(Kind::Warranty, day("2026-10-03")), Some(day("2028-10-02")));
    }

    #[test]
    fn a_measure_is_written_so_that_an_older_sioul_still_reads_the_wallet() {
        let root = std::env::temp_dir().join(format!("sioul-papers-measure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut wallet = Wallet::load(&root).unwrap();
        wallet.put(Paper { id: "tutelle".into(), kind: Kind::Protection, title: "Tutelle".into(), until: Some(day("2027-03-01")), ..Paper::default() });
        wallet.save().unwrap();
        let text = std::fs::read_to_string(root.join(MANIFEST)).unwrap();
        assert!(text.contains("kind = \"other\"") && text.contains("measure = \"protection\""), "{text}");
        // As 705576a reads it: kinds it knows only, unknown fields passed over.
        #[derive(Deserialize)]
        #[serde(rename_all = "kebab-case")]
        #[allow(dead_code)]
        enum Older {
            Identity, Passport, Residence, Driving, HealthCard, HealthCover, Insurance, TaxNotice, RentReceipt, BankDetails, Payslip, Certificate, Warranty, Other,
        }
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct OlderPaper {
            kind: Older,
        }
        #[derive(Deserialize)]
        struct OlderFile {
            paper: Vec<OlderPaper>,
        }
        assert!(toml::from_str::<OlderFile>(&text).is_ok_and(|f| f.paper.len() == 1));
        let again = Wallet::load(&root).unwrap();
        let paper = again.get("tutelle").unwrap();
        assert_eq!(paper.kind, Kind::Protection);
        assert_eq!((paper.kind.family(), paper.renew_from()), ("legal", Some(day("2026-11-01"))), "renewing from four months before its end");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn guessed_from_names() {
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "avis_impot_2026.pdf"), Some(Kind::TaxNotice));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "Votre quittance de loyer — septembre"), Some(Kind::RentReceipt));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "RIB Ma Banque.pdf"), Some(Kind::BankDetails));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "Attestation de droits à l'Assurance Maladie"), Some(Kind::HealthCard));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "Passeport.jpg"), Some(Kind::Passport));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "holiday.jpg"), None);
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "Carte d'identité recto.jpg"), Some(Kind::Identity));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "Votre avis d’impôt 2026 est disponible"), Some(Kind::TaxNotice));
        assert_eq!(Kind::guess(&crate::words::Words::builtin(), "cassis.pdf"), None, "a word inside another is not it: css");
    }

    #[test]
    fn kept_and_read_again() {
        let root = std::env::temp_dir().join(format!("sioul-papers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let scan = root.join("scan.pdf");
        std::fs::write(&scan, b"%PDF-1.4").unwrap();
        let mut wallet = Wallet::load(&root).unwrap();
        assert!(wallet.papers.is_empty());
        let file = wallet.keep_file(&scan, "Passeport.pdf").unwrap();
        assert_eq!(file, "papers/Passeport.pdf");
        assert_eq!(wallet.keep_file(&scan, "Passeport.pdf").unwrap(), "papers/Passeport-2.pdf", "a free name");
        // An attachment's name from elsewhere: its last part, as every system takes it.
        assert_eq!(wallet.keep_file(&scan, "..\\..\\avis:2026?.pdf").unwrap(), "papers/avis-2026-.pdf");
        assert_eq!(wallet.keep_file(&scan, "CON.pdf").unwrap(), "papers/_CON.pdf");
        assert_eq!(wallet.keep_file(&scan, "..").unwrap(), "papers/paper");
        let id = wallet.put(Paper { kind: Kind::Passport, title: "Passeport".into(), file, until: Some(day("2027-03-11")), ..Paper::default() });
        assert_eq!(id, "passeport");
        wallet.save().unwrap();
        let again = Wallet::load(&root).unwrap();
        assert_eq!(again.papers, wallet.papers);
        assert!(std::fs::read_to_string(root.join(MANIFEST)).unwrap().contains("until = 2027-03-11"));
        assert!(again.file_path(&again.papers[0]).unwrap().is_file());
        let mut again = again;
        assert!(again.remove("passeport") && again.papers.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A paper's tags (docs/looks.md): written as a list only when given, read
    /// back; a line of words a hand wrote reads as its tags; a value of
    /// another shape reads as none, never a wallet that fails to read.
    #[test]
    fn a_paper_s_tags_are_kept() {
        let root = std::env::temp_dir().join(format!("sioul-papers-tags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut wallet = Wallet::load(&root).unwrap();
        wallet.put(Paper { id: "car".into(), title: "Car insurance".into(), tags: vec!["Car".into(), "home".into(), "car".into()], ..Paper::default() });
        wallet.put(Paper { id: "bare".into(), title: "Bare".into(), ..Paper::default() });
        wallet.save().unwrap();
        let text = std::fs::read_to_string(root.join(MANIFEST)).unwrap();
        assert!(text.contains("tags = [\"Car\", \"home\"]"), "{text}");
        assert_eq!(text.matches("tags").count(), 1, "none written for a paper without: {text}");
        let again = Wallet::load(&root).unwrap();
        assert_eq!(again.get("car").unwrap().tags, ["Car", "home"]);
        assert!(again.get("bare").unwrap().tags.is_empty());
        std::fs::write(root.join(MANIFEST), "[[paper]]\nid = \"a\"\ntitle = \"A\"\ntags = \"car, Home \"\n\n[[paper]]\nid = \"b\"\ntitle = \"B\"\ntags = 3\n").unwrap();
        let hand = Wallet::load(&root).unwrap();
        assert_eq!(hand.get("a").unwrap().tags, ["car", "Home"]);
        assert!(hand.get("b").unwrap().tags.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Security audit, second pass, B-5: what a later version writes in a paper
    /// (a key, a date, a table) is kept when this version writes the wallet,
    /// whichever paper it changed, and when it changes that very paper.
    #[test]
    fn a_newer_key_survives_this_version_s_writes() {
        let root = std::env::temp_dir().join(format!("sioul-papers-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut wallet = Wallet::load(&root).unwrap();
        wallet.put(Paper { id: "a".into(), title: "A".into(), ..Paper::default() });
        wallet.put(Paper { id: "b".into(), title: "B".into(), ..Paper::default() });
        wallet.save().unwrap();
        let path = root.join(MANIFEST);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("id = \"a\"\n"), "{text}");
        std::fs::write(&path, text.replacen("id = \"a\"\n", "id = \"a\"\nlater_key = \"kept\"\nsince = 2026-12-01\nshape = { side = 1 }\n", 1)).unwrap();
        let kept = |wallet: &Wallet| {
            let a = wallet.get("a").unwrap();
            let mut keys: Vec<String> = a.other.keys().cloned().collect();
            keys.sort();
            keys
        };
        assert_eq!(kept(&Wallet::load(&root).unwrap()), ["later_key", "shape", "since"], "read into its catch-all");
        // Another paper changed: every paper keeps what it held.
        Wallet::change(&root, |w| {
            let mut b = w.get("b").cloned().unwrap();
            b.title = "B2".into();
            w.put(b);
        })
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("later_key = \"kept\"") && text.contains("since = 2026-12-01") && text.contains("side = 1"), "{text}");
        // That very paper changed, as the window and agents change it (`other` carried): kept too.
        Wallet::change(&root, |w| {
            let old = w.get("a").cloned().unwrap();
            w.put(Paper { title: "A2".into(), ..old });
        })
        .unwrap();
        let again = Wallet::load(&root).unwrap();
        assert_eq!((again.get("a").unwrap().title.as_str(), kept(&again)), ("A2", vec!["later_key".to_string(), "shape".into(), "since".into()]));
        assert!(again.get("b").unwrap().other.is_empty(), "nothing added where nothing was");
        let _ = std::fs::remove_dir_all(&root);
    }
}
