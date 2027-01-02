// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Invoices you issue: invoices, credit notes, deposit invoices
//! (docs/projects.md, "Invoices").
//!
//! An invoice is one record in EN 16931's vocabulary (`record`): a draft
//! until it is issued, kept in `$XDG_DATA_HOME/sioul/invoices/drafts/`; then
//! numbered (`series`), its issuer and client frozen as they were, kept as
//! `invoices/<number>.toml` and never written again. Its life (its
//! payments, the day it was sent) is kept apart, each device in its own file
//! (`lives`). A wrong invoice is answered by a credit note citing it. The rules of a country (its mentions, identifiers, rates, thresholds)
//! are data (`presets`); the life of an invoice is `life`; its page to print
//! is `html`, for drafts and records from before November 2026. Issued, an
//! invoice is a PDF/A-3 (`pdf`) carrying its Factur-X XML (`cii`) and, in
//! euros, the EPC payment QR code (`epc`), kept beside its record with its
//! SHA-256 (`kept`) and given back as it is when printed again. The date or
//! period of the service is said on it, as French law asks
//! (service-public.gouv.fr, sheet F31808). Clients ask invoices through
//! `for_clients` alone, and invoices ask clients through
//! `clients::for_invoices` (docs/clients.md, "The door with invoices").
//! Sioul's own, a service's (`external`) and those filed from a file
//! (`filed`) are three stores; `all` reads them as one list.

pub mod all;
pub mod cii;
pub mod edit;
pub mod elsewhere;
pub mod epc;
pub mod external;
pub mod filed;
pub mod for_clients;
pub mod html;
pub mod ids;
pub mod kept;
pub mod life;
pub mod lives;
pub mod pdf;
mod pdfa;
pub mod presets;
pub mod record;
#[cfg(test)]
pub(crate) mod samples;
pub mod series;
pub mod totals;
pub mod units;

pub use html::{html, page};
pub use record::{Address, Bank, Cited, Client, Identifier, Invoice, Issuer, Kind, Line, Nature, Note, Payment, Status, TaxBreak, Terms, Totals};

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::data_dir;
use std::path::{Path, PathBuf};

/// Where invoices are kept.
pub fn folder() -> PathBuf {
    data_dir().join("invoices")
}

/// Where the PDFs of invoices marked as care go (`invoice.care_folder`):
/// such a PDF names the patient, so none is copied into a plain folder by
/// itself. The person says it once (docs/clients.md, "What protects").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CareFolder {
    /// Not said yet: Sioul asks at the first one and copies nothing meanwhile.
    Unset,
    /// The invoices' folder, as the others (`CARE_SAME`).
    Same,
    /// Nowhere: shown from Sioul alone, through a temporary copy (`CARE_NONE`).
    Nowhere,
    /// A folder of the person's.
    Folder(String),
}

/// `invoice.care_folder`'s word for the invoices' folder, as the others.
pub const CARE_SAME: &str = "same";
/// `invoice.care_folder`'s word for nowhere: shown from Sioul alone.
pub const CARE_NONE: &str = "none";
/// The setting's key, as the window, the command line and agents name it.
pub const CARE_KEY: &str = "invoice.care_folder";

impl CareFolder {
    /// The setting as written.
    pub fn of(setting: &str) -> CareFolder {
        match setting.trim() {
            "" => CareFolder::Unset,
            CARE_SAME => CareFolder::Same,
            CARE_NONE => CareFolder::Nowhere,
            folder => CareFolder::Folder(folder.to_string()),
        }
    }
}

/// Where the window writes an invoice's PDF: the folder of the settings,
/// else `<default_folder>` ("Invoices", "Factures") in the documents folder
/// as the system names it (`storage::documents`: on Windows, where OneDrive
/// may have moved it; on a phone `Documents` in Sioul's own storage, as before);
/// the file named by its number and its client, with nothing a system
/// refuses in a name (a prefix such as "F/2026-" makes no folder). An
/// invoice marked as care (`Invoice::health`) goes only where the person
/// said such invoices go (`care_setting`, `CareFolder`), named by its number
/// alone: none while it is not said, or said nowhere.
pub fn pdf_path(invoice: &Invoice, folder_setting: &str, care_setting: &str, default_folder: &str) -> Option<PathBuf> {
    let documents = || if cfg!(target_os = "android") { crate::config::expand_home("~").join("Documents") } else { crate::storage::documents(None) };
    let invoices = || if folder_setting.trim().is_empty() { documents().join(default_folder) } else { crate::config::expand_home(folder_setting.trim()) };
    let folder = if invoice.health {
        match CareFolder::of(care_setting) {
            CareFolder::Unset | CareFolder::Nowhere => return None,
            CareFolder::Same => invoices(),
            CareFolder::Folder(folder) => crate::config::expand_home(&folder),
        }
    } else {
        invoices()
    };
    Some(folder.join(pdf_name(invoice)))
}

/// An invoice's PDF's name: its number and its client, with nothing a system
/// refuses in a name; an invoice that reveals care by its number alone
/// (docs/clients.md, "What protects"), as one with no client's name:
/// `<number>.pdf`, never a space before ".pdf" (`<number> .pdf` before 0.7.0).
pub fn pdf_name(invoice: &Invoice) -> String {
    let client: String = if invoice.health { String::new() } else { invoice.client.first_line().chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect() };
    let number: String = invoice.number.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '-' }).collect();
    let (number, client) = (number.trim_matches('.'), client.trim());
    if client.is_empty() {
        return format!("{}.pdf", number.trim_matches(['.', ' ']));
    }
    format!("{number} {client}.pdf").trim().to_string()
}

/// Drafts, in the invoices' folder: they travel with them.
pub const DRAFTS: &str = "drafts";

/// A number's file name: what Windows refuses in a name (":" would even
/// write into a hidden stream) becomes "-".
pub fn file_name(number: &str) -> String {
    let name: String = number.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    format!("{}.toml", name.trim_end_matches(['.', ' ']))
}

/// A record's text read, or what holds its number when it no longer reads
/// (edited by hand, written by a newer Sioul): the number is never given
/// again, nor its file written over.
fn read_file(path: &Path) -> Option<Invoice> {
    let text = crate::files::read_to_string(path).ok();
    if let Some(invoice) = text.as_deref().and_then(record::read) {
        return Some(invoice);
    }
    let number = text.and_then(|t| t.parse::<toml::Table>().ok()).and_then(|t| t.get("number")?.as_str().map(str::to_string));
    let number = number.or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))?;
    Some(Invoice { number, unreadable: true, ..Invoice::default() })
}

/// A number two files hold: a sync app's conflicted copy of a record, which
/// only two devices giving the same number make now (records are never
/// written again). Said in `sioul invoices` and on the Porch, until one of
/// them is answered by a credit note and invoiced again.
#[derive(Debug, Clone, PartialEq)]
pub struct Twice {
    pub number: String,
    /// The file its number names, which Sioul reads, and the other.
    pub kept: PathBuf,
    pub copy: PathBuf,
    /// Whom each bills, as their first lines say.
    pub clients: (String, String),
}

/// The issued records of `dir`, one per number, their life not read, and
/// the numbers two files hold (`Twice`): the record kept is the file its
/// number names; a copy that is the same invoice (an older Sioul's Paid
/// aside, which counts if either says it) is no second one.
fn records_and_twice(dir: &Path) -> (Vec<Invoice>, Vec<Twice>) {
    let Ok(entries) = crate::files::read_dir(dir) else { return (Vec::new(), Vec::new()) };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.present_file() && p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != series::OLD_JOURNAL)).collect();
    paths.sort();
    let mut by: std::collections::BTreeMap<String, (PathBuf, Invoice)> = std::collections::BTreeMap::new();
    let mut twice = Vec::new();
    let own = |p: &Path, number: &str| p.file_name().is_some_and(|n| n.to_string_lossy() == file_name(number));
    for path in paths {
        let Some(invoice) = read_file(&path) else { continue };
        if !by.contains_key(&invoice.number) {
            by.insert(invoice.number.clone(), (path, invoice));
            continue;
        }
        let Some((kept_path, kept)) = by.get_mut(&invoice.number) else { continue };
        let unpaid = |i: &Invoice| Invoice { older: i.older.clone().map(|o| record::Older { paid: false, ..o }), ..i.clone() };
        if unpaid(kept) == unpaid(&invoice) {
            if let (Some(a), Some(b)) = (kept.older.as_mut(), invoice.older.as_ref()) {
                a.paid |= b.paid;
            }
            continue;
        }
        let (kept_one, copy) = if own(kept_path, &invoice.number) || !own(&path, &invoice.number) { ((kept_path.clone(), kept.clone()), (path, invoice)) } else { ((path, invoice), (kept_path.clone(), kept.clone())) };
        eprintln!("Sioul: {} holds an invoice again, as {} does: two invoices under one number", crate::logline::file(&copy.0), crate::logline::file(&kept_one.0));
        twice.push(Twice { number: copy.1.number.clone(), kept: kept_one.0.clone(), copy: copy.0.clone(), clients: (kept_one.1.client.first_line().to_string(), copy.1.client.first_line().to_string()) });
        by.insert(kept_one.1.number.clone(), kept_one);
    }
    (by.into_values().map(|(_, invoice)| invoice).collect(), twice)
}

/// The issued records of `dir`, one per number, their life not read
/// (`records_and_twice`). The series journal of before (`series.toml`) is
/// no invoice.
pub fn records_in(dir: &Path) -> Vec<Invoice> {
    records_and_twice(dir).0
}

/// The numbers Sioul's numbering goes on from (`series::next`): its own
/// records' and those external invoices hold (`external::taken_numbers`).
/// Those of filed invoices never move it: `elsewhere::held`.
pub fn numbers_taken(dir: &Path) -> Vec<Invoice> {
    let mut out = records_in(dir);
    out.extend(external::taken_numbers(dir));
    out
}

/// The identifiers of the person's business, as two parties compare them:
/// the settings' and those of the invoices Sioul issued.
pub(crate) fn mine<'a>(settings: &crate::config::InvoiceSettings, issued: impl IntoIterator<Item = &'a Invoice>) -> std::collections::BTreeSet<(String, String)> {
    let of = |ids: &[Identifier]| ids.iter().filter_map(|i| filed::identity(&i.kind, &i.value)).collect::<Vec<_>>();
    let mut out: std::collections::BTreeSet<_> = of(&life::issuer_ids(settings)).into_iter().collect();
    out.extend(issued.into_iter().flat_map(|i| of(&i.issuer.ids)));
    out
}

/// The numbers the journals of `dir` gave that no invoice known here holds,
/// Sioul's own (`issued`), a service's or a filed one; an error while the
/// filed ones cannot be read.
pub fn missing_in(dir: &Path, settings: &crate::config::InvoiceSettings, issued: &[Invoice]) -> Result<Vec<series::Missing>, elsewhere::Unknown> {
    let journal = series::Journal::load(dir);
    if series::missing(&journal, issued).is_empty() {
        return Ok(Vec::new());
    }
    let mut known = external::taken_numbers(dir);
    known.extend(elsewhere::held(dir, settings, issued)?.into_iter().map(|h| Invoice { number: h.number, ..Invoice::default() }));
    known.extend(issued.iter().map(|i| Invoice { number: i.number.clone(), ..Invoice::default() }));
    Ok(series::missing(&journal, &known))
}

/// The numbers two different records of `dir` hold (`Twice`).
pub fn twice_in(dir: &Path) -> Vec<Twice> {
    records_and_twice(dir).1
}

/// Every invoice issued and kept in `dir`, with its life (`lives`), by
/// number (2026-999 before 2026-1000). The series journal and the drafts
/// are not invoices.
pub fn all_in(dir: &Path) -> Vec<Invoice> {
    let mut out = records_in(dir);
    lives::Lives::load(dir).apply(&mut out);
    out.sort_by(|a, b| natural(&a.number, &b.number));
    out
}

/// One issued invoice of `dir`, by number.
pub fn find_in(dir: &Path, number: &str) -> Option<Invoice> {
    all_in(dir).into_iter().find(|i| i.number == number && !i.unreadable)
}

/// What changed outside Sioul in an issued invoice (`outside`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outside {
    /// Its record's bytes are not those written at issue.
    pub record: bool,
    /// Its kept file is not the file issued, or the record names another file.
    pub file: bool,
}

impl Outside {
    pub fn any(self) -> bool {
        self.record || self.file
    }
}

/// Whether an issued record of `dir`, or its kept file, was changed
/// outside Sioul since it was issued: the record's bytes against the
/// SHA-256 its journal's entry keeps (`series::Journal::records`, written
/// from phase 3 on: a record issued before has none and is not judged), the
/// kept file against the record's `file_sha256` (`kept::state`; a file not
/// on this device yet is not "changed"). A record from before November 2026
/// (format 1) has neither, and is never judged.
pub fn outside(dir: &Path, invoice: &Invoice, journal: &series::Journal) -> Outside {
    if invoice.number.is_empty() || invoice.unreadable || invoice.older.is_some() {
        return Outside::default();
    }
    let record = journal.records.get(&invoice.number).is_some_and(|kept| kept::sha256_of(&dir.join(file_name(&invoice.number))).is_some_and(|sha| !sha.eq_ignore_ascii_case(kept.trim())));
    let file = matches!(kept::state(dir, invoice), kept::State::Changed(_) | kept::State::Misnamed(_));
    Outside { record, file }
}

/// Whether a draft's id is one: letters, digits and dashes, as Sioul gives
/// them, never a path.
pub fn draft_id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A draft's file name made its id: as it is when it is one; a sync app's
/// conflicted copy of a draft (`<id> (conflicted copy …)`,
/// `<id>.sync-conflict-…`) given one of its own, letters, digits and dashes, with the
/// id it is a copy of.
fn draft_file_id(stem: &str) -> Option<(String, String)> {
    if draft_id_ok(stem) {
        return Some((stem.to_string(), String::new()));
    }
    let made: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let made: String = made.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(64).collect();
    let made = made.trim_end_matches('-').to_string();
    let original: String = stem.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    draft_id_ok(&made).then(|| (made, if draft_id_ok(&original) { original } else { stem.to_string() }))
}

/// The drafts kept in `dir`, the newest first: each one's id is its file's
/// name (never what the file says). A sync app's conflicted copy of a draft
/// is listed too, never hidden, as a draft of its own that says what it is
/// a copy of (`Invoice::copy_of`).
pub fn drafts_in(dir: &Path) -> Vec<Invoice> {
    let Ok(entries) = crate::files::read_dir(dir.join(DRAFTS)) else { return Vec::new() };
    newest_drafts(entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).filter_map(|p| read_draft(&p)).collect())
}

fn newest_drafts(mut out: Vec<Invoice>) -> Vec<Invoice> {
    out.sort_by(|a, b| b.draft.cmp(&a.draft).then_with(|| a.copy_of.cmp(&b.copy_of)));
    out.dedup_by(|a, b| a.draft == b.draft);
    out
}

/// The invoices of `dir` this device cannot read, so cannot say whom they
/// bill, each by what names it for the person: issued records that do not
/// read (`Invoice::unreadable`, their client unknown) by their number, draft
/// files `drafts_in` passes over (written by a newer Sioul, cut by a sync
/// app, edited by hand) by their path in `dir` (`drafts/<file>`), and a
/// folder there that does not open by its own path. A folder not there is
/// none: no invoice. For a client's Delete, which never takes out a client
/// such an invoice may bill, and says which (review 61 R61-8).
pub fn unread_in(dir: &Path) -> Vec<String> {
    read_own(dir).unread
}

/// Sioul's own invoices of a folder, read once.
#[derive(Debug, Default)]
pub(crate) struct OwnRead {
    /// As `records_in`, `twice_in`, `drafts_in` and `unread_in` give them.
    pub issued: Vec<Invoice>,
    pub twice: Vec<Twice>,
    pub drafts: Vec<Invoice>,
    pub unread: Vec<String>,
}

pub(crate) fn read_own(dir: &Path) -> OwnRead {
    let folder = |path: &Path| match crate::files::read_dir(path) {
        Ok(entries) => Ok(entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect::<Vec<PathBuf>>()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(()),
    };
    let named = |path: &Path| path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (issued, twice) = records_and_twice(dir);
    let mut unread: Vec<String> = match folder(dir) {
        Ok(_) => issued.iter().filter(|i| i.unreadable).map(|i| i.number.clone()).collect(),
        Err(()) => vec![named(dir)],
    };
    let mut drafts = Vec::new();
    match folder(&dir.join(DRAFTS)) {
        Ok(paths) => {
            for path in &paths {
                match read_draft(path) {
                    Some(draft) => drafts.push(draft),
                    None => unread.push(format!("{DRAFTS}/{}", named(path))),
                }
            }
        }
        Err(()) => unread.push(DRAFTS.to_string()),
    }
    OwnRead { issued, twice, drafts: newest_drafts(drafts), unread }
}

/// One draft of `dir`, by its id: its one file read (its own, else the
/// conflicted copy whose id it is), never the folder (the second review of
/// phase 3, R4).
pub fn draft_in(dir: &Path, id: &str) -> Option<Invoice> {
    if !draft_id_ok(id) {
        return None;
    }
    read_draft(&draft_file(dir, id)?)
}

/// A draft read from its file: its id is its file's name; lines without an
/// id (a draft from before lines had one) are named in memory, alike on
/// every device, from the draft's id and the line's place: reading never
/// writes, and the names are kept with the first real change (R3).
fn read_draft(path: &Path) -> Option<Invoice> {
    let (id, copy_of) = draft_file_id(&path.file_stem()?.to_string_lossy())?;
    let mut draft = crate::files::read_to_string(path).ok().and_then(|t| record::read(&t))?;
    draft.draft = id;
    draft.copy_of = copy_of;
    draft.number.clear();
    for place in 0..draft.lines.len() {
        if draft.lines[place].id.is_empty() {
            draft.lines[place].id = kept::sha256(format!("{}/{place}", draft.draft).as_bytes()).chars().take(10).collect();
        }
    }
    Some(draft)
}

/// The draft `id`'s file as it is, byte for byte (Discard's Undo writes it back so: R13).
pub fn draft_bytes(dir: &Path, id: &str) -> Option<Vec<u8>> {
    crate::files::read(draft_file(dir, id)?).ok()
}

/// A draft's file written back byte for byte (Discard's Undo), whatever
/// Sioul wrote it: nothing of it is read nor made again.
pub fn restore_draft(dir: &Path, id: &str, bytes: &[u8]) -> Result<(), String> {
    if !draft_id_ok(id) {
        return Err(format!("“{id}” is no draft's id"));
    }
    let path = dir.join(DRAFTS).join(format!("{id}.toml"));
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    crate::filelock::replace(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::changes::said(crate::changes::Kind::Invoices);
    Ok(())
}

/// `f` with the lock on the draft `id`'s file held, the one the sharing
/// takes to write it: a draft's read, change and write are one step (R4).
pub fn with_draft_lock<T: crate::filelock::Refusable>(dir: &Path, id: &str, f: impl FnOnce() -> T) -> T {
    crate::filelock::with_lock(&dir.join(DRAFTS).join(format!("{id}.toml")), f)
}

/// The file holding the draft `id` of `dir`: its own, else the conflicted copy whose id it is.
fn draft_file(dir: &Path, id: &str) -> Option<PathBuf> {
    let own = dir.join(DRAFTS).join(format!("{id}.toml"));
    if own.present_file() {
        return Some(own);
    }
    crate::files::read_dir(dir.join(DRAFTS)).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "toml") && p.file_stem().and_then(|s| draft_file_id(&s.to_string_lossy())).is_some_and(|(made, _)| made == id))
}

/// Numbers in their natural order: digits as numbers, the rest as text.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((d, text)) if *d == digit => text.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let order = match (p.0, q.0) {
            (true, true) => {
                let (m, n) = (p.1.trim_start_matches('0'), q.1.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            _ => p.1.cmp(&q.1),
        };
        if order.is_ne() {
            return order;
        }
    }
    x.len().cmp(&y.len())
}

/// Writes a file whole, through a hidden file beside it renamed over it,
/// tried again on Windows while another program holds it open a moment
/// (`filelock::replace`, Sioul's shared writer).
pub(crate) fn write_whole(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    crate::filelock::replace(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// A draft's revision: the SHA-256 of its file's bytes as they are now, cut
/// to 16 digits; "" when it is not there. The editor sends back the one it
/// read with each change (`edit::save`), so that a change made elsewhere
/// meanwhile is kept and said.
pub fn draft_revision(dir: &Path, id: &str) -> String {
    draft_file(dir, id).and_then(|path| crate::files::read(path).ok()).map(|bytes| kept::sha256(&bytes)[..16].to_string()).unwrap_or_default()
}

/// The records and drafts of `dir` a newer Sioul wrote (a later `format`):
/// read where they can be, never written here; said in the window's list.
pub fn newer_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for folder in [dir.to_path_buf(), dir.join(DRAFTS)] {
        let Ok(entries) = crate::files::read_dir(&folder) else { continue };
        for path in entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.present_file() && p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != series::OLD_JOURNAL)) {
            if crate::files::read_to_string(&path).is_ok_and(|t| lives::format_of(&t) > record::FORMAT) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Keeps a draft in `dir` (its id given when it has none); returns it.
pub fn save_draft(dir: &Path, draft: &Invoice) -> Result<Invoice, String> {
    if !draft.number.is_empty() {
        return Err(format!("{}: an issued invoice is no draft", draft.number));
    }
    let mut draft = draft.clone();
    if draft.draft.is_empty() {
        draft.draft = new_draft_id();
    }
    if !draft_id_ok(&draft.draft) {
        return Err(format!("“{}” is no draft's id", draft.draft));
    }
    // A newer Sioul's draft is never written over with what this one does not know (the review of phase 3, F13).
    if draft.newer || draft_file(dir, &draft.draft).and_then(|p| crate::files::read_to_string(p).ok()).is_some_and(|t| lives::format_of(&t) > record::FORMAT) {
        return Err(format!("{}: written by a newer Sioul; update Sioul on this device to change it.", draft.draft));
    }
    draft.format = record::FORMAT;
    let text = toml::to_string(&draft).map_err(|e| e.to_string())?;
    let copy = draft_file(dir, &draft.draft).filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() != draft.draft));
    write_whole(&dir.join(DRAFTS).join(format!("{}.toml", draft.draft)), &text)?;
    crate::changes::said(crate::changes::Kind::Invoices);
    // A conflicted copy kept under its own id from now on: its file of before goes.
    if let Some(copy) = copy {
        let _ = crate::files::remove_file(copy);
    }
    Ok(draft)
}

/// A draft taken out of `dir`; Ok(false) when it was not there.
pub fn remove_draft(dir: &Path, id: &str) -> Result<bool, String> {
    if !draft_id_ok(id) {
        return Err(format!("“{id}” is no draft's id"));
    }
    let Some(path) = draft_file(dir, id) else { return Ok(false) };
    match crate::files::remove_file(&path) {
        Ok(()) => {
            crate::changes::said(crate::changes::Kind::Invoices);
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// A draft's own id: when it was made, and a few letters; never a number.
fn new_draft_id() -> String {
    let now = jiff::Zoned::now();
    let tail: String = crate::ids::new().chars().filter(char::is_ascii_alphanumeric).take(6).collect();
    format!("{}-{tail}", now.strftime("%Y%m%d-%H%M%S"))
}

/// An issued record kept as it is, under its number: for tests and imports;
/// issuing is `life::issue`. Refused over another record (`write_new`).
pub fn keep_issued(dir: &Path, invoice: &Invoice) -> Result<PathBuf, String> {
    write_new(dir, invoice)
}

/// Keeps a newly issued record under its number. Refused when its file is
/// there already: another number that makes the same file name ("F:1" and
/// "F/1"), or a record not to be written over.
pub(crate) fn write_new(dir: &Path, invoice: &Invoice) -> Result<PathBuf, String> {
    if invoice.number.is_empty() {
        return Err("an invoice is kept under its number".into());
    }
    let path = dir.join(file_name(&invoice.number));
    if path.present() {
        let there = read_file(&path).map(|i| i.number).unwrap_or_default();
        return Err(format!("{}: {}", path.display(), if there == invoice.number { "kept already".to_string() } else { format!("holds {there}, whose file name is the same") }));
    }
    let mut invoice = invoice.clone();
    invoice.format = record::FORMAT;
    let text = toml::to_string(&invoice).map_err(|e| e.to_string())?;
    write_whole(&path, &text)?;
    crate::changes::said(crate::changes::Kind::Issued);
    Ok(path)
}

/// An issued record taken out: only to undo an issue that failed halfway.
pub(crate) fn remove_issued(dir: &Path, number: &str) -> Result<(), String> {
    let path = dir.join(file_name(number));
    crate::files::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::changes::said(crate::changes::Kind::Issued);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-invoices-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Review 61 R61-9: a folder of the invoices that does not open is named by its own name,
    /// never read as « no invoice »: the drafts' folder, or the invoices' folder itself; one not
    /// there is none.
    #[test]
    fn an_invoices_folder_that_does_not_open_is_named() {
        let here = dir("unread-folders");
        assert!(unread_in(&here).is_empty(), "both there and empty, or the drafts' not there: none");
        // The drafts' folder a file: it does not open as a folder.
        std::fs::write(here.join(DRAFTS), "not a folder").unwrap();
        assert_eq!(unread_in(&here), [DRAFTS.to_string()]);
        // The invoices' folder itself a file: named by its name first (the drafts' below it as
        // each system says it: not there on Windows, not a folder elsewhere).
        let file = here.join("invoices-file");
        std::fs::write(&file, "not a folder").unwrap();
        assert_eq!(unread_in(&file).first().map(String::as_str), Some("invoices-file"));
        let _ = std::fs::remove_dir_all(&here);
    }

    /// Where a copy goes with no folder chosen: the invoices' folder in the
    /// documents folder as the system names it (`storage::documents`), never
    /// a path made of "~/Documents" as text (on Windows OneDrive may have
    /// moved Documents); a folder chosen: there.
    #[test]
    fn an_invoice_s_copy_goes_into_the_system_s_documents_folder() {
        let invoice = Invoice { number: "2026-001".into(), currency: "EUR".into(), ..Invoice::default() };
        let path = pdf_path(&invoice, "", "", "Invoices").unwrap();
        assert_eq!(path.parent(), Some(crate::storage::documents(None).join("Invoices").as_path()), "{}", path.display());
        let chosen = std::env::temp_dir().join("chosen");
        assert_eq!(pdf_path(&invoice, &chosen.display().to_string(), "", "Invoices").unwrap().parent(), Some(chosen.as_path()));
    }

    /// An invoice marked as care names the patient inside: it is copied only
    /// where the person said care invoices go (`invoice.care_folder`). Not
    /// said yet: nowhere (Sioul asks); "none": nowhere; "same": the invoices'
    /// folder; a folder: there; each named by its number alone. Another
    /// invoice goes where invoices go, whatever the care folder says.
    #[test]
    fn a_care_invoice_is_copied_only_where_the_person_said() {
        let mut care = Invoice { number: "2026-007".into(), currency: "EUR".into(), health: true, ..Invoice::default() };
        care.client.name = "Ann Example".into();
        let invoices = std::env::temp_dir().join("invoices-chosen");
        let kept = std::env::temp_dir().join("care-chosen");
        let folder = invoices.display().to_string();
        assert_eq!(pdf_path(&care, &folder, "", "Invoices"), None, "not said yet: no copy");
        assert_eq!(pdf_path(&care, &folder, CARE_NONE, "Invoices"), None, "nowhere");
        assert_eq!(pdf_path(&care, &folder, CARE_SAME, "Invoices"), Some(invoices.join("2026-007.pdf")), "the invoices' folder, by its number alone");
        let kept_text = kept.display().to_string();
        assert_eq!(pdf_path(&care, &folder, &kept_text, "Invoices"), Some(kept.join("2026-007.pdf")));
        let mut other = Invoice { health: false, ..care.clone() };
        other.number = "2026-008".into();
        for setting in ["", CARE_NONE, kept_text.as_str()] {
            assert_eq!(pdf_path(&other, &folder, setting, "Invoices"), Some(invoices.join("2026-008 Ann Example.pdf")), "{setting}");
        }
        assert_eq!((CareFolder::of(" "), CareFolder::of("same"), CareFolder::of("none"), CareFolder::of("~/Care")), (CareFolder::Unset, CareFolder::Same, CareFolder::Nowhere, CareFolder::Folder("~/Care".into())));
    }

    /// A name with no client's name ends in `<number>.pdf`, never with a
    /// space before ".pdf": an invoice marked as care, one with no client.
    #[test]
    fn a_pdf_named_by_its_number_alone_has_no_space_before_its_extension() {
        let mut care = Invoice { number: "2026-007".into(), health: true, ..Invoice::default() };
        care.client.name = "Ann Example".into();
        assert_eq!(pdf_name(&care), "2026-007.pdf");
        assert_eq!(pdf_name(&Invoice { number: " 2026-009. ".into(), ..Invoice::default() }), "2026-009.pdf");
        let mut other = Invoice { number: "F/2026-010".into(), ..Invoice::default() };
        other.client.name = "Ann Example".into();
        assert_eq!(pdf_name(&other), "F-2026-010 Ann Example.pdf");
    }

    /// A record that no longer reads still holds its number, and is never
    /// written over; two numbers making one file name: the second refused; a
    /// sync app's conflicted copy of a record is no second invoice (F12).
    #[test]
    fn a_number_is_never_given_twice() {
        let dir = dir("kept");
        std::fs::write(dir.join("2026-003.toml"), "number = \"2026-003\"\ndate = oops\n").unwrap();
        std::fs::write(dir.join("2026-004.toml"), "not toml at all [").unwrap();
        let kept = all_in(&dir);
        assert_eq!(kept.iter().map(|i| (i.number.as_str(), i.unreadable)).collect::<Vec<_>>(), [("2026-003", true), ("2026-004", true)]);
        let pattern = series::Pattern::of_prefix("");
        assert_eq!(series::next(&pattern, "2026-11-16".parse().unwrap(), &series::Journal::default(), &kept, &Default::default()).0, "2026-005");
        // A number with what Windows refuses in a file name is kept under a name it takes.
        let path = write_new(&dir, &Invoice { number: "F:2026/001".into(), currency: "EUR".into(), ..Invoice::default() }).unwrap();
        assert_eq!(path.file_name().unwrap(), "F-2026-001.toml");
        let again = write_new(&dir, &Invoice { number: "F/2026:001".into(), currency: "EUR".into(), ..Invoice::default() });
        assert!(again.is_err_and(|e| e.contains("F:2026/001")), "the second refused, the first kept");
        assert_eq!(find_in(&dir, "F:2026/001").map(|i| i.format), Some(2));
        // The journal of before is no invoice; 2026-1000 comes after 2026-999.
        std::fs::write(dir.join(series::OLD_JOURNAL), "format = 1\n").unwrap();
        write_new(&dir, &Invoice { number: "2026-1000".into(), currency: "EUR".into(), ..Invoice::default() }).unwrap();
        write_new(&dir, &Invoice { number: "2026-999".into(), currency: "EUR".into(), ..Invoice::default() }).unwrap();
        // A conflicted copy of 2026-999, as a sync app makes it: the same invoice, one.
        std::fs::copy(dir.join("2026-999.toml"), dir.join("2026-999 (conflict 2026-11-16 10.30).toml")).unwrap();
        let numbers: Vec<String> = all_in(&dir).into_iter().map(|i| i.number).collect();
        assert_eq!(numbers, ["2026-003", "2026-004", "2026-999", "2026-1000", "F:2026/001"]);
        assert!(twice_in(&dir).is_empty());
        // Two devices gave 2026-1000 at once, to two clients (G9): one record read, both said.
        let other = Invoice { number: "2026-1000".into(), currency: "EUR".into(), client: Client { name: "Studio Exemple".into(), ..Client::default() }, format: record::FORMAT, ..Invoice::default() };
        std::fs::write(dir.join("2026-1000 (conflicted copy 2026-11-20 103000).toml"), toml::to_string(&other).unwrap()).unwrap();
        let twice = twice_in(&dir);
        assert_eq!((twice.len(), twice[0].number.as_str(), twice[0].clients.1.as_str()), (1, "2026-1000", "Studio Exemple"));
        assert!(twice[0].kept.ends_with("2026-1000.toml"));
        assert_eq!(all_in(&dir).iter().filter(|i| i.number == "2026-1000").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two older Sioul ticking Paid on one format-1 record make a conflicted
    /// copy of it that is the same invoice: one, paid if either says so (G9).
    #[test]
    fn an_older_copy_of_the_same_record_is_one() {
        let dir = dir("older-copy");
        let older = "number = \"2026-002\"\ndate = \"2026-09-01\"\ndue = \"2026-10-01\"\nproject = \"lumen\"\nproject_title = \"Studio Lumen\"\nclient = \"Studio Lumen\"\nsessions = []\ntotal_cents = 6000\ncurrency = \"EUR\"\nlines = []\n\n[issuer]\nname = \"Camille Exemple EI\"\naddress = \"Lyon\"\nsiret = \"\"\nvat = \"\"\npayment = \"\"\n";
        std::fs::write(dir.join("2026-002.toml"), older).unwrap();
        std::fs::write(dir.join("2026-002 (conflicted copy).toml"), older.replace("currency = \"EUR\"\n", "currency = \"EUR\"\npaid = true\n")).unwrap();
        assert!(twice_in(&dir).is_empty());
        let all = all_in(&dir);
        assert_eq!((all.len(), all[0].status(&all)), (1, Status::Paid));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A format-1 record (before November 2026) reads as an issued invoice
    /// of kind 380 with time lines, and is never written: Paid goes into this
    /// device's life file; its own `paid`, an older Sioul's word, reads as a
    /// payment from before, which an Undo here takes back (F18).
    #[test]
    fn a_format_1_record_reads_and_stays_as_it_is() {
        let dir = dir("older");
        let tr = crate::i18n::Translator::new("en");
        let older = "number = \"2026-001\"\ndate = \"2026-09-01\"\ndue = \"2026-10-01\"\nproject = \"lumen\"\nproject_title = \"Studio Lumen\"\nclient = \"Studio Lumen\\nAnna Exemple\"\nclient_address = \"1 rue de l’Exemple\\n75002 Paris\"\nsessions = [\"10:t:90\", \"20:t:30\"]\ntotal_cents = 12000\ncurrency = \"EUR\"\n\n[[lines]]\nlabel = \"Build the site\"\nminutes = 120\nrate = 60.0\ncents = 12000\n\n[issuer]\nname = \"Camille Exemple EI\"\naddress = \"2 place de l’Exemple\\n69001 Lyon\"\nsiret = \"732 829 320 00017\"\nvat = \"TVA non applicable, art. 293 B du CGI\"\npayment = \"IBAN FR76 0000\"\n";
        std::fs::write(dir.join("2026-001.toml"), older).unwrap();
        let read = find_in(&dir, "2026-001").unwrap();
        assert_eq!((read.format, read.kind, read.totals.due, read.client.first_line()), (1, Kind::Invoice, 12000, "Studio Lumen"));
        assert_eq!((read.lines[0].minutes(), read.lines[0].price, read.lines[0].amount), (Some(120), 6000, 12000));
        assert_eq!(read.sessions(), ["10:t:90", "20:t:30"]);
        assert_eq!(read.status(&[]), Status::Issued);
        let paid = life::pay_rest(&dir, "desk", "2026-001", "2026-10-02".parse().unwrap(), "transfer", &tr).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("2026-001.toml")).unwrap(), older, "never written");
        let again = find_in(&dir, "2026-001").unwrap();
        assert_eq!((again.format, again.status(&[]), again.paid()), (1, Status::Paid, 12000));
        life::take_back(&dir, "desk", std::slice::from_ref(&paid.id)).unwrap();
        assert_eq!(find_in(&dir, "2026-001").unwrap().status(&[]), Status::Issued);
        // Said paid by an older Sioul: a payment from before, taken back by "Not paid".
        std::fs::write(dir.join("2026-001.toml"), older.replace("total_cents = 12000\n", "total_cents = 12000\npaid = true\n")).unwrap();
        let said = find_in(&dir, "2026-001").unwrap();
        assert_eq!((said.status(&[]), said.payments[0].id.as_str()), (Status::Paid, "older:2026-001"));
        life::unpay(&dir, "desk", "2026-001", &tr).unwrap();
        assert_eq!(find_in(&dir, "2026-001").unwrap().status(&[]), Status::Issued);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
