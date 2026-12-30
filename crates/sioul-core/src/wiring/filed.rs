// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Papers, letters, sites and contracts in the rules (docs/rules.md,
//! "Papers, letters and sites"), phase 4: each type's reader, what happened
//! to its objects, and its actions' callbacks with their Undo, as every type
//! gives them (`declare`, `objects`).
//!
//! - **A paper** of the wallet (`papers::Paper`): kept (the day it entered
//!   the wallet), its renewal nears (when renewing starts, by its kind, and
//!   no renewal planned yet: what the reminders said until phase 4, preset
//!   G.2), it ends, it changes, it is removed. Whom it is for is set by a
//!   rule only when it says nobody yet.
//! - **A letter** (`letters::Letter`): its scan arrives, it is read (the OCR,
//!   preset G.1's own module), its date asked nears (`DATE_NEARS_DAYS`
//!   before), it changes, it is removed. A rule ties it to a project, keeps
//!   its scan as a paper, and a task made from it carries its date asked
//!   (`engine::make_task`).
//! - **A site** (`sites::Site`): it notifies (its news, kept for the Porch in
//!   this device's `site-notices.toml`), it offers a file (a download on the
//!   Sites page, raised by the window: `Engine::on_site_file`). Its file is
//!   kept as a paper after the antivirus, as `keep-attachments` keeps a
//!   message's (preset G.3, off until you turn it on).
//! - **A contract** (`contracts::Contract`): its notice day nears, two weeks
//!   before the last day a notice can leave (preset F.6, the reminders' until
//!   phase 4).
//!
//! A paper kept from a letter or a file is named from the rule, the object
//! and the file's digest (`engine::paper_id`): two devices that keep the
//! same file keep one paper, and a paper of the same bytes already in the
//! wallet is tied, never kept twice. Its Undo is `keep-attachments`'
//! (`dispatch::back_paper`): taken out with its file while it is as the rule
//! left it, never once you filled it in.

use crate::i18n::Translator;
use crate::links::{self, Edge};
use crate::papers::{Paper, Wallet};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Pass, Signal, Subject, Undoing};
use crate::wiring::engine::{self, Engine, Outcome, Scanned, digest};
use crate::wiring::objects::{Happening, Item, Mark, Moment, moment_object};
use crate::wiring::store::Rule;
use jiff::civil::Date;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How many days before a letter's date asked "it nears": a week.
pub const DATE_NEARS_DAYS: i64 = 7;

/// How many days before the last day a contract's notice can leave "it
/// nears": two weeks, as the reminders said it until phase 4.
pub const NOTICE_DAYS: i64 = 14;

fn flag(on: bool) -> Vec<String> {
    if on { vec!["yes".to_string()] } else { Vec::new() }
}

fn one(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() { Vec::new() } else { vec![text.to_string()] }
}

/// The start of a day in a time zone, Unix seconds.
fn start_of(day: Date, zone: &jiff::tz::TimeZone) -> i64 {
    day.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second())
}

/// When a moment that lasts begins (`declare::LASTING`: a paper's renewal,
/// a contract's notice), Unix seconds: the start of its first day in UTC,
/// whatever the device's zone, so that the engine and the reminders put a
/// renewal that begins on the day the presets moved on the same side of
/// that moment, a time-zone change between them or not (`reminders`).
pub fn lasting_from(day: Date) -> i64 {
    start_of(day, &jiff::tz::TimeZone::UTC)
}

fn days_before(day: Date, days: i64) -> Option<Date> {
    day.checked_sub(jiff::Span::new().days(days)).ok()
}

fn config_here() -> Option<crate::config::Config> {
    crate::config::Config::load(&crate::config::default_path()).ok()
}

fn memo_of<'m>(before: Option<&'m Mark>, key: &str) -> Option<&'m str> {
    before.and_then(|b| b.memo.get(key)).map(String::as_str)
}

// ---------------------------------------------------------------- papers

/// A paper as a rule reads it: its type and family, whom it is for (persons'
/// ids, "me" when it names nobody), its title, whether it has a file and an
/// end; its renewal and its end as moments (`memo`).
pub fn of_paper(paper: &Paper, holders: &[String], zone: &jiff::tz::TimeZone) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("type", vec![paper.kind.id().to_string()]);
    fields.insert("family", vec![paper.kind.family().to_string()]);
    fields.insert("for", if holders.is_empty() { vec![crate::persons::ME.to_string()] } else { holders.to_vec() });
    fields.insert("title", one(&paper.title));
    fields.insert("file", flag(!paper.file.trim().is_empty()));
    fields.insert("date", flag(paper.until.is_some()));
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("until", paper.until.map(|d| d.to_string()).unwrap_or_default());
    memo.insert("renew-from", paper.renew_from().map(|d| d.to_string()).unwrap_or_default());
    memo.insert("planned", if paper.renewal.trim().is_empty() { "no" } else { "yes" }.to_string());
    memo.insert("added", paper.added.map(|d| d.to_string()).unwrap_or_default());
    memo.insert("holder", paper.holder.clone());
    Item { kind: "paper", address: links::paper_uri(&paper.id), title: paper.title.clone(), created: paper.added.map_or(0, |d| start_of(d, zone)), fields, memo, ..Item::default() }
}

/// Every paper of the wallet this device has, whom each is for read as the
/// Papers page reads it (its ties to persons, else its holder's text).
pub fn papers_here() -> Vec<Item> {
    let Some(places) = config_here().and_then(|c| c.places()) else { return Vec::new() };
    let Ok(wallet) = Wallet::load_at(&places) else { return Vec::new() };
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    let local = crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path());
    let zone = crate::zone::current();
    wallet.papers.iter().map(|p| of_paper(p, &persons.holders_of(p, &local, &[]).persons, &zone)).collect()
}

/// A paper: kept, its renewal nears (when renewing starts by its kind, until
/// it ends; not once a renewal is planned, nor when it came into the wallet
/// after renewing began: you just saw it), it ends, it changes.
pub fn paper_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = lifecycle(item, before, moment);
    let day = |key: &str| item.memo.get(key).and_then(|d| d.parse::<Date>().ok());
    let (from, until, added) = (day("renew-from"), day("until"), day("added"));
    if let (Some(from), Some(until)) = (from, until)
        && from <= moment.today
        && moment.today <= until
        && item.memo.get("planned").is_some_and(|p| p == "no")
        && added.is_none_or(|a| a <= from)
    {
        out.push(Happening { event: "renewal-nears", at: lasting_from(from), object: moment_object(&item.address, "renewal-nears", &until.to_string()) });
    }
    if let Some(until) = until.filter(|u| *u < moment.today)
        && let Ok(next) = until.tomorrow()
    {
        out.push(Happening { event: "ends", at: start_of(next, &moment.zone), object: moment_object(&item.address, "ends", &until.to_string()) });
    }
    out
}

/// What every type has: made, changed (`objects`' own, for the new types).
fn lifecycle(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    if item.created > 0 {
        out.push(Happening { event: "is-made", at: item.created, object: item.address.clone() });
    }
    let digest = item.digest();
    if before.is_some_and(|b| b.digest != digest) {
        out.push(Happening { event: "changes", at: moment.now, object: moment_object(&item.address, "changes", &digest) });
    }
    out
}

// ---------------------------------------------------------------- letters

/// A letter as a rule reads it: who sent it, what it is, its amount,
/// whether it asks something by a date, came registered, gives your number
/// with them, whom it is for (persons' ids), its project; its date asked and
/// whether it was read as moments (`memo`). Its title: who sent it, else its
/// scan's name.
pub fn of_letter(letter: &crate::letters::Letter, persons: &[String], zone: &jiff::tz::TimeZone) -> Item {
    let r = &letter.reading;
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("sender", one(&r.sender));
    fields.insert("type", vec![r.kind.id().to_string()]);
    fields.insert("amount", r.amount.map(|m| format!("{:.2}", m.cents() as f64 / 100.0)).into_iter().collect());
    fields.insert("date", flag(r.deadline.is_some()));
    fields.insert("registered", flag(r.registered));
    fields.insert("reference", one(&r.reference));
    fields.insert("for", persons.to_vec());
    fields.insert("project", one(&letter.project));
    fields.insert("handed-over", flag(crate::dossier::is_page(letter)));
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("asked", r.deadline.map(|d| d.to_string()).unwrap_or_default());
    memo.insert("status", letter.status.clone());
    memo.insert("read", if !letter.source.is_empty() && letter.problem.is_empty() { "yes" } else { "no" }.to_string());
    // A written letter, a draft then sent, and its day (phase 36).
    if !letter.markdown.is_empty() {
        memo.insert(crate::wiring::objects::LETTER_STATE, letter.state.id().to_string());
        memo.insert(crate::wiring::objects::LETTER_DAY, r.dated.map(|d| d.to_string()).unwrap_or_default());
    }
    let title = if r.sender.trim().is_empty() { Path::new(&letter.file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() } else { r.sender.trim().to_string() };
    Item {
        kind: "letter",
        address: links::letter_uri(&letter.id),
        title,
        projects: if letter.project.is_empty() { Vec::new() } else { vec![letter.project.clone()] },
        created: letter.received.map_or(0, |d| start_of(d, zone)),
        fields,
        memo,
        ..Item::default()
    }
}

/// Every letter this device has, whom each is for read as the Letters page
/// reads it (its ties to persons, else its address block).
pub fn letters_here() -> Vec<Item> {
    let Some(places) = config_here().and_then(|c| c.places()) else { return Vec::new() };
    let Ok(letters) = crate::letters::Letters::load_at(&places) else { return Vec::new() };
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    let local = crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path());
    let zone = crate::zone::current();
    letters.list.iter().filter(|l| !l.id.is_empty()).map(|l| of_letter(l, &persons.letter_for(&l.id, &l.reading.addressee, &local, &[]), &zone)).collect()
}

/// A letter: its scan arrives (the day it was received), it is read (as
/// soon as its reading is there: at its arrival when it came read, else the
/// pass that sees it read), its date asked nears (a week before, while it is
/// not done), it changes. One you wrote goes from draft to sent
/// (`is-sent`, phase 36), by the day it says it left.
pub fn letter_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out: Vec<Happening> = lifecycle(item, before, moment).into_iter().map(|h| if h.event == "is-made" { Happening { event: "scan-arrives", ..h } } else { h }).collect();
    let read = item.memo.get("read").is_some_and(|r| r == "yes");
    if read && (before.is_none() || memo_of(before, "read") == Some("no")) {
        let at = if before.is_none() && item.created > 0 { item.created } else { moment.now };
        out.push(Happening { event: "is-read", at, object: moment_object(&item.address, "is-read", "1") });
    }
    if memo_of(before, crate::wiring::objects::LETTER_STATE) == Some("draft") && item.memo.get(crate::wiring::objects::LETTER_STATE).is_some_and(|w| w == "sent") {
        out.push(Happening { event: "is-sent", at: moment.now, object: moment_object(&item.address, "is-sent", item.memo.get(crate::wiring::objects::LETTER_DAY).map_or("", String::as_str)) });
    }
    if let Some(asked) = item.memo.get("asked").and_then(|d| d.parse::<Date>().ok())
        && item.memo.get("status").is_none_or(|s| s != "done")
        && let Some(from) = days_before(asked, DATE_NEARS_DAYS)
        && from <= moment.today
        && moment.today <= asked
    {
        out.push(Happening { event: "date-nears", at: start_of(from, &moment.zone), object: moment_object(&item.address, "date-nears", &asked.to_string()) });
    }
    out
}

// ---------------------------------------------------------------- contracts

/// A contract as a rule reads it: its title, whom it is with; for one open
/// that renews each year, its next renewal and the last day a notice can
/// leave (`memo`).
pub fn of_contract(contract: &crate::contracts::Contract, today: Date) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("title", one(&contract.title));
    fields.insert("party", one(&contract.party));
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    if contract.is_open() && contract.every == "year"
        && let (Some(renewal), Some(by)) = (contract.next_renewal(today), contract.cancel_by(today))
    {
        memo.insert("renewal", renewal.to_string());
        memo.insert("by", by.to_string());
    }
    // Its latest renewal in the week (a week back: a device off that day still meets it), its next, its end.
    if contract.is_open()
        && let Some(renewed) = days_before(today, 7).and_then(|from| contract.next_renewal(from)).filter(|d| *d <= today)
    {
        memo.insert("renewed", renewed.to_string());
    }
    if contract.is_open()
        && let Some(next) = contract.next_renewal(today)
    {
        memo.insert("next", next.to_string());
    }
    if let Some(ended) = contract.ended {
        memo.insert("end", ended.to_string());
    }
    Item { kind: "contract", address: links::contract_uri(&contract.id), title: contract.title.clone(), fields, memo, ..Item::default() }
}

/// Every contract this device has.
pub fn contracts_here() -> Vec<Item> {
    let Some(root) = config_here().and_then(|c| c.records_root()) else { return Vec::new() };
    let today = crate::zone::now().date();
    crate::contracts::Contracts::load(&root).map(|c| c.list.iter().map(|k| of_contract(k, today)).collect()).unwrap_or_default()
}

/// A contract: its notice nears, two weeks before the last day a notice can
/// leave until that day, once for each renewal; it renews (its day); it
/// ended (the day after its end, once it is said).
pub fn contract_happened(item: &Item, _: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let day = |key: &str| item.memo.get(key).and_then(|d| d.parse::<Date>().ok());
    let mut out = Vec::new();
    if let Some(renewed) = day("renewed") {
        out.push(Happening { event: "renews", at: start_of(renewed, &moment.zone), object: moment_object(&item.address, "renews", &renewed.to_string()) });
    }
    if let Some(end) = day("end").filter(|d| *d < moment.today)
        && let Ok(next) = end.tomorrow()
    {
        out.push(Happening { event: "ended", at: start_of(next, &moment.zone), object: moment_object(&item.address, "ended", &end.to_string()) });
    }
    if let (Some(renewal), Some(by)) = (day("renewal"), day("by"))
        && let Some(from) = days_before(by, NOTICE_DAYS)
        && from <= moment.today
        && moment.today <= by
    {
        out.push(Happening { event: "notice-nears", at: lasting_from(from), object: moment_object(&item.address, "notice-nears", &renewal.to_string()) });
    }
    out
}

// ---------------------------------------------------------------- sites

/// What a site is for, as the rules' areas say it.
fn areas_of(site: &crate::sites::Site) -> Vec<String> {
    let area = &site.area;
    let mut out: Vec<String> = [(area.work, "work"), (area.admin, "admin"), (area.household, "household"), (area.leisure, "leisure"), (site.personal, "personal")].into_iter().filter(|(on, _)| *on).map(|(_, id)| id.to_string()).collect();
    out.dedup();
    out
}

/// A site as a rule reads it: its name and id, its type, what it is for.
pub fn of_site(site: &crate::sites::Site) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("site", [site.name.trim(), site.id.trim()].into_iter().filter(|t| !t.is_empty()).map(str::to_string).collect());
    fields.insert("type", vec![crate::sites::type_of(&site.kind).to_string()]);
    fields.insert("area", areas_of(site));
    fields.retain(|_, v| !v.is_empty());
    Item { kind: "site", address: links::site_uri(&site.id), title: site.name.clone(), fields, ..Item::default() }
}

/// One of a site's news, as a rule reads it: the site, the news' title and
/// words; when it came and which it is (`memo`).
pub fn of_site_notice(site: &crate::sites::Site, notice: &crate::sites::Notice) -> Item {
    let mut item = of_site(site);
    item.title = format!("{} · {}", site.name.trim(), notice.title.trim());
    item.fields.insert("title", one(&notice.title));
    item.fields.insert("text", one(&notice.text));
    item.fields.retain(|_, v| !v.is_empty());
    let key = format!("{}\n{}\n{}", notice.title, notice.text, notice.at);
    let news = digest(key.as_bytes())[..16].to_string();
    // One object for each news, of its site: a pass tells them apart, a tie goes to the site.
    item.address = moment_object(&item.address, "notifies", &news);
    item.memo.insert("news", news);
    item.memo.insert("at", notice.at.to_string());
    item
}

/// A file a site offers, as a rule reads it: the site, the file's name and
/// type; where it waits, its name and its digest (`memo`).
pub fn of_site_file(site: &crate::sites::Site, file: &Path, name: &str, mime: &str, sum: &str) -> Item {
    let mut item = of_site(site);
    item.fields.insert("file", one(name));
    item.fields.insert("file-type", vec![crate::rules::attachment_kind(name, mime).to_string()]);
    item.fields.retain(|_, v| !v.is_empty());
    item.memo.insert("path", file.display().to_string());
    item.memo.insert("name", name.to_string());
    item.memo.insert("sum", sum.to_string());
    item
}

/// The news of the sites this device kept for the Porch, each as one object
/// of its site (`of_site_notice`).
pub fn site_notices_here() -> Vec<Item> {
    let Some(config) = config_here() else { return Vec::new() };
    site_notices_of(&crate::sites::sites(&config), &crate::sites::Notices::load(&crate::sites::Notices::default_path()))
}

/// The news of `notices` of these sites, each as one object of its site,
/// those seen lately included (`sites::Notices::gone`).
pub fn site_notices_of(sites: &[crate::sites::Site], notices: &crate::sites::Notices) -> Vec<Item> {
    // The news seen lately too: a site opened before the pass leaves its news for the rules an hour.
    let mut out: Vec<Item> = Vec::new();
    for n in notices.notices.iter().chain(&notices.gone) {
        if let Some(item) = sites.iter().find(|s| s.id == n.site).map(|s| of_site_notice(s, n))
            && !out.iter().any(|i| i.address == item.address)
        {
            out.push(item);
        }
    }
    out
}

/// A site's news: it notifies, when it came, one object for each news.
/// The file it offers is raised by the window (`Engine::on_site_file`).
pub fn site_happened(item: &Item, _: Option<&Mark>, _: &Moment) -> Vec<Happening> {
    match (item.memo.get("news"), item.memo.get("at").and_then(|a| a.parse::<i64>().ok())) {
        (Some(_), Some(at)) => vec![Happening { event: "notifies", at, object: item.address.clone() }],
        _ => Vec::new(),
    }
}

/// A file's digest for the rules, its bytes read only when it is no larger
/// than a rule keeps (`engine::LARGEST_FILE`); a larger one is named by its
/// size and time, so that a notice or a task may still follow it once, and
/// keeping it is refused without reading it. Empty when it is not there.
pub fn file_sum(file: &Path) -> String {
    let Ok(meta) = crate::files::metadata(file) else { return String::new() };
    if meta.len() > engine::LARGEST_FILE as u64 {
        let time = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        return digest(format!("large\n{}\n{time}", meta.len()).as_bytes());
    }
    crate::files::read(file).map(|bytes| digest(&bytes)).unwrap_or_default()
}

/// The object a file a site offers is: the site's, with the file's digest.
pub fn site_file_object(item: &Item) -> String {
    moment_object(&item.address, "offers-file", item.memo.get("sum").map_or("", |s| s.get(..16).unwrap_or(s)))
}

impl Engine<'_> {
    /// A file a site offers, come whole into `file` (its held folder on the
    /// Sites page): the rules hooked on "a site offers a file" whose
    /// conditions hold act on it, once (its object names the file's digest).
    /// What they did, as any pass says it.
    pub fn on_site_file(&self, site: &crate::sites::Site, file: &Path, name: &str, mime: &str, tr: &Translator) -> Outcome {
        let empty = Outcome { problems: self.problems.clone(), ..Outcome::default() };
        if self.rules.read_only() {
            return empty;
        }
        // The rules first: a file no rule wants is never read (a site's download may be a gigabyte, on a phone too).
        let presets = self.presets();
        let rules: Vec<(&Rule, String)> = self.rules.running().chain(&presets).filter(|r| r.when.kind == "site" && r.when.event == "offers-file").map(|r| (r, engine::same(r))).collect();
        if rules.is_empty() {
            return empty;
        }
        let sum = file_sum(file);
        if sum.is_empty() {
            return empty;
        }
        let item = of_site_file(site, file, name, mime, &sum);
        let signal = Signal { kind: "site", event: "offers-file", object: site_file_object(&item), at: Some(self.now.timestamp().as_second()), only: None };
        let mut pass = Pass::new(&self.place);
        let hooked = self.hooked(&signal, &rules, Mode::Arrival, &pass.work);
        if !hooked.is_empty() {
            self.dispatch(&signal, &Subject::Item(&item), &hooked, Mode::Arrival, &mut pass, tr);
        }
        let (mut out, _) = self.finish(pass, Mode::Arrival, tr);
        out.problems.splice(0..0, empty.problems);
        out
    }
}

// ---------------------------------------------------------------- keep as a paper

/// The file an object holds for a paper: a letter's scan, a site's file;
/// its path and its name.
fn file_of(e: &Engine, item: &Item) -> Result<(PathBuf, String), &'static str> {
    match item.kind {
        "site" => {
            let path = item.memo.get("path").filter(|p| !p.is_empty()).map(PathBuf::from).ok_or("rules-refused-no-file")?;
            let name = item.memo.get("name").cloned().unwrap_or_else(|| path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            Ok((path, name))
        }
        "letter" => {
            let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
            let letters = crate::letters::Letters::load_at(places).map_err(|_| "rules-refused-letter-gone")?;
            let letter = letters.get(&links::id_of(&item.address)).ok_or("rules-refused-letter-gone")?;
            if letter.file.trim().is_empty() {
                return Err("rules-refused-no-file");
            }
            let path = letters.file_path(letter);
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            Ok((path, name))
        }
        _ => Err("rules-problem-pair"),
    }
}

/// The paper's type a letter's kind gives, when its file's name and its
/// title say none.
fn kind_of_letter(item: &Item) -> Option<crate::papers::Kind> {
    match item.field("type").first().map(String::as_str) {
        Some("tax-notice") => Some(crate::papers::Kind::TaxNotice),
        Some("attestation") => Some(crate::papers::Kind::Certificate),
        _ => None,
    }
}

/// Keep a letter's scan or a site's file as a paper (`paper/keep`): read by
/// the antivirus first where one can be asked (refused: never kept, and the
/// rule never keeps that object's file); where none can, kept with the mark
/// "not checked", which a device with an antivirus reads later. Its type and
/// title as the rule says, else guessed from the file's name and the
/// object; whom it is for as the rule says, else, for a letter, whom it is
/// addressed to. Found kept already (the same bytes, by a rule or by you):
/// tied to the object, never kept twice. Tied to its object as made.
pub fn run_keep(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().ok_or("rules-problem-pair")?;
    let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
    let (path, name) = file_of(e, item)?;
    // Its size first: a file larger than a rule keeps is never read whole.
    let size = crate::files::metadata(&path).map_err(|_| "rules-refused-no-file")?.len();
    if size > engine::LARGEST_FILE as u64 {
        return Err("rules-refused-too-large");
    }
    let bytes = crate::files::read(&path).map_err(|_| "rules-refused-no-file")?;
    if bytes.len() > engine::LARGEST_FILE {
        return Err("rules-refused-too-large");
    }
    let sum = digest(&bytes);
    let object = crate::wiring::objects::base_of(&c.base.object).to_string();
    let id = engine::paper_id(&c.rule.id, &object, &sum);
    let wallet = Wallet::load_at(places).map_err(|problem| {
        c.work.problems.push(problem);
        "rules-refused-no-papers"
    })?;
    let made = |paper: &str| Edge { from: links::paper_uri(paper), to: object.clone(), how: engine::MADE.into() };
    let kept = wallet.get(&id).map(|p| p.id.clone()).or_else(|| e.paper_with(&wallet, &sum, bytes.len() as u64, c.work));
    if let Some(kept) = kept {
        let tie = made(&kept);
        let there = c.work.ties.links.contains(&tie) || c.work.new_ties.contains(&tie);
        return Ok(vec![Doing { act: Act { act: "paper-kept".into(), result: links::paper_uri(&kept), wrote: false, digest: sum, ..c.base.clone() }, ties: if there { Vec::new() } else { vec![tie] }, ..Doing::default() }]);
    }
    if c.mode == Mode::Preview {
        return Ok(vec![Doing { act: Act { act: "paper-kept".into(), result: links::paper_uri(&id), wrote: true, digest: sum, ..c.base.clone() }, ..Doing::default() }]);
    }
    let unchecked = if e.can_scan {
        match (e.scan)(&path) {
            Scanned::Clean => false,
            Scanned::NoAntivirus | Scanned::Unanswered(_) => true,
            Scanned::Infected(_) => {
                // Never kept, and never tried again for this object.
                c.work.records.push(Act { act: "paper-kept".into(), undone: true, ..c.base.clone() });
                return Err("rules-refused-infected-file");
            }
        }
    } else {
        true
    };
    let param = |key: &str| crate::wiring::kept::param(c, key);
    let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().replace(['_', '-'], " ")).unwrap_or_default();
    let title = param("title").or_else(|| (item.kind == "letter").then(|| item.title.clone())).filter(|t| !t.trim().is_empty()).unwrap_or(stem);
    let title = crate::masking::text(title.trim());
    let kind = param("kind")
        .map(|k| crate::papers::Kind::of(&k))
        .or_else(|| crate::papers::Kind::guess(&e.words, &name))
        .or_else(|| crate::papers::Kind::guess(&e.words, &title))
        .or_else(|| kind_of_letter(item))
        .unwrap_or_default();
    let persons: Vec<String> = match param("for") {
        Some(p) => vec![p],
        None if item.kind == "letter" => item.field("for").to_vec(),
        None => Vec::new(),
    };
    let persons: Vec<String> = persons.into_iter().filter(|p| p != crate::persons::ME).collect();
    let holder = (!persons.is_empty()).then(|| crate::persons::holder_text(&crate::persons::Persons::load(&crate::persons::Persons::default_path()), &persons, &[], "")).unwrap_or_default();
    let file = engine::keep_named(&wallet, &path, &name, &sum).map_err(|problem| {
        c.work.problems.push(problem);
        "rules-refused-write"
    })?;
    let paper = Paper { id: id.clone(), kind, title, file: file.clone(), holder, added: Some(e.stamp(c.at).date()), unchecked, ..Paper::default() };
    let written = put_once(places, paper).map_err(|problem| {
        c.work.problems.push(problem);
        "rules-refused-write"
    })?;
    c.work.papers = None;
    if let Err(there) = written {
        // The copy this act made, when it is not the file that paper names, goes again.
        if there != file
            && let Ok(wallet) = Wallet::load_at(places)
            && let Some(copy) = wallet.file_path(&Paper { file: file.clone(), ..Paper::default() })
            && !wallet.papers.iter().any(|p| p.file == file)
        {
            let _ = crate::files::remove_file(&copy);
        }
        let tie = made(&id);
        let tied = c.work.ties.links.contains(&tie) || c.work.new_ties.contains(&tie);
        return Ok(vec![Doing { act: Act { act: "paper-kept".into(), result: links::paper_uri(&id), wrote: false, digest: sum, ..c.base.clone() }, ties: if tied { Vec::new() } else { vec![tie] }, ..Doing::default() }]);
    }
    if !persons.is_empty() {
        let _ = crate::links::LocalLinks::change(&e.place.ties, |local| crate::persons::tie_paper(local, &id, &persons));
    }
    Ok(vec![Doing { act: Act { act: "paper-kept".into(), result: links::paper_uri(&id), wrote: true, digest: sum, unchecked, ..c.base.clone() }, ties: vec![made(&id)], ..Doing::default() }])
}

/// A paper put in the wallet unless one of its id is there: looked for again
/// under the wallet's lock, so that a paper of this id written meanwhile
/// (another device, the scan taking seconds) is kept as it is, never
/// replaced (review of 0.3.0, M2). `Err` with the file that paper names.
pub fn put_once(places: &crate::storage::Places, paper: Paper) -> Result<Result<(), String>, String> {
    Wallet::change_at(places, |w| match w.get(&paper.id) {
        Some(there) => Err(there.file.clone()),
        None => {
            w.put(paper);
            Ok(())
        }
    })
}

// ---------------------------------------------------------------- whom a paper is for

/// Say whom a paper is for (`paper/set-for`), when it names nobody yet (no
/// holder written, no person tied): its holder's text, as the Papers page
/// writes it; never over what you wrote. "You" is what a paper naming
/// nobody says already.
pub fn run_set_for(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "paper").ok_or("rules-problem-pair")?;
    let person = crate::wiring::kept::param(c, "for").ok_or("rules-problem-param")?;
    let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
    let id = links::id_of(&item.address);
    let result = item.address.clone();
    let untouched = Doing { act: Act { act: "paper-for".into(), result: result.clone(), ..c.base.clone() }, ..Doing::default() };
    if person == crate::persons::ME {
        return Ok(vec![untouched]);
    }
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    if persons.get(&person).is_none() {
        return Err("rules-problem-value");
    }
    let holder = crate::persons::holder_text(&persons, std::slice::from_ref(&person), &[], "");
    let local = crate::links::LocalLinks::load(&e.place.ties);
    let named = |paper: &Paper| !paper.holder.trim().is_empty() || !persons.holders_of(paper, &local, &[]).persons.is_empty();
    let wallet = Wallet::load_at(places).map_err(|_| "rules-refused-no-papers")?;
    let paper = wallet.get(&id).ok_or("rules-refused-paper-gone")?;
    if named(paper) {
        return Ok(vec![untouched]);
    }
    if c.mode != Mode::Preview {
        let wrote = Wallet::change_at(places, |w| match w.get(&id).cloned() {
            Some(mut paper) if !named(&paper) => {
                paper.holder = holder.clone();
                w.put(paper);
                true
            }
            _ => false,
        })
        .map_err(|_| "rules-refused-write")?;
        if !wrote {
            return Ok(vec![untouched]);
        }
    }
    Ok(vec![Doing { act: Act { act: "paper-for".into(), result, wrote: true, digest: digest(holder.as_bytes()), ..c.base.clone() }, ..Doing::default() }])
}

/// Whom a paper is for, said by a rule: said nobody again while its holder
/// is still the one the rule wrote.
pub fn back_set_for(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(places) = u.places else { return Ok(false) };
    let id = links::id_of(&act.result);
    Wallet::change_at(places, |w| match w.get(&id).cloned() {
        None => true,
        Some(mut paper) if digest(paper.holder.as_bytes()) == act.digest => {
            paper.holder = String::new();
            w.put(paper);
            true
        }
        Some(_) => false,
    })
}

// ---------------------------------------------------------------- a letter's project

/// Tie a letter to a project (`letter/tie-to-project`): its project, as the
/// Letters page writes it. Over one already there only when the letter just
/// came or was just read and that one is Sioul's guess from its words
/// (`letters::project_of`), which your rule says better; a project you chose
/// (on a linked scan, before or while it was read) is never replaced.
pub fn run_letter_project(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "letter").ok_or("rules-problem-pair")?;
    let project = crate::wiring::kept::param(c, "project").ok_or("rules-problem-param")?;
    let project = e.store.as_ref().and_then(|s| s.get(&project)).map(|p| p.id.clone()).ok_or("rules-refused-no-project")?;
    let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
    let id = links::id_of(&item.address);
    // Tried again later (a project missing then: a pending line waits), the letter's project may be one you
    // chose meanwhile: set only when it has none (review of 0.3.0, M1).
    let fresh = matches!(c.event, "scan-arrives" | "is-read") && c.mode != Mode::Retry && !e.acts.is_pending(&c.rule.id, &c.base.object);
    let result = item.address.clone();
    let preview = c.mode == Mode::Preview;
    let projects = e.store.as_ref().map(|s| s.projects.as_slice()).unwrap_or_default();
    // Sioul's guess from the letter's words: what the reading put there when you chose none (review of rules-3-4, A1).
    let guessed = |letters: &crate::letters::Letters, letter: &crate::letters::Letter| crate::letters::project_of(&letters.text(letter), &letter.reading.sender, projects).unwrap_or_default() == letter.project;
    let decide = |letter: &crate::letters::Letter, guess: bool| -> Option<String> { (letter.project != project && (letter.project.is_empty() || (fresh && guess))).then(|| letter.project.clone()) };
    let changed: Option<String> = if preview {
        let letters = crate::letters::Letters::load_at(places).map_err(|_| "rules-refused-letter-gone")?;
        let letter = letters.get(&id).ok_or("rules-refused-letter-gone")?;
        decide(letter, guessed(&letters, letter))
    } else {
        crate::letters::Letters::try_change_at(places, |letters| {
            let guess = letters.get(&id).is_some_and(|letter| guessed(letters, letter));
            let letter = letters.list.iter_mut().find(|l| l.id == id).ok_or_else(|| "gone".to_string())?;
            let was = decide(letter, guess);
            if was.is_some() {
                letter.project = project.clone();
            }
            Ok(was)
        })
        .map_err(|_| "rules-refused-letter-gone")?
    };
    let act = match changed {
        Some(was) => Act { act: "letter-project".into(), result, wrote: true, list: project, was, ..c.base.clone() },
        None => Act { act: "letter-project".into(), result, list: project, ..c.base.clone() },
    };
    Ok(vec![Doing { act, ..Doing::default() }])
}

/// A letter's project a rule set, put back while it is still that project.
pub fn back_letter_project(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(places) = u.places else { return Ok(false) };
    let id = links::id_of(&act.result);
    crate::letters::Letters::try_change_at(places, |letters| {
        Ok(match letters.list.iter_mut().find(|l| l.id == id) {
            None => true,
            Some(letter) if letter.project == act.list => {
                letter.project = act.was.clone();
                true
            }
            Some(_) => false,
        })
    })
}

// ---------------------------------------------------------------- a letter dealt with

/// The UIDs of the tasks made for a letter among `letters` (`Letter::task`,
/// and the id a list without UIDs gave it): what the task's field "letter"
/// says (`objects::made_for_letters`).
pub fn tasks_of_letters(letters: &[crate::letters::Letter]) -> std::collections::BTreeSet<String> {
    letters.iter().flat_map(|l| [l.task.clone(), l.task_elsewhere.clone()]).filter(|uid| !uid.is_empty()).collect()
}

/// The tasks made for a letter on this device (`tasks_of_letters` of its letters' list).
pub fn letters_tasks() -> std::collections::BTreeSet<String> {
    let Some(places) = config_here().and_then(|c| c.places()) else { return Default::default() };
    crate::letters::Letters::load_at(&places).map(|l| tasks_of_letters(&l.list)).unwrap_or_default()
}

/// A letter dealt with (`letter/mark-done`, preset G.4 "letter-task-done"):
/// after a task done, each letter it was made for (`Letter::made_for`) or
/// is tied to (`links.toml`), its status "done" as "Done, filed" writes it,
/// its scan left where it is (filing it stays the person's act). Only a
/// letter that came to you, received: a draft or a letter sent is left as
/// it is; one done already is said so. A task opened again before the act
/// acts on nothing; none tied: refused, once.
pub fn run_letter_done(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    use crate::letters::{Letters, State};
    let places = e.places.as_ref().ok_or("rules-refused-no-papers")?;
    let object = crate::wiring::objects::base_of(&c.base.object).to_string();
    let untouched = Doing { act: Act { act: "letter-done".into(), result: object.clone(), ..c.base.clone() }, ..Doing::default() };
    if c.subject.item().is_some_and(|i| i.kind == "task" && i.done.is_none()) {
        return Ok(vec![untouched]);
    }
    let letters = Letters::load_at(places).map_err(|_| "rules-refused-letter-gone")?;
    let uid = links::id_of(&object);
    let mut ids: Vec<String> = if links::kind_of(&object) == links::Kind::Task { letters.list.iter().filter(|l| l.made_for(&uid)).map(|l| l.id.clone()).collect() } else { Vec::new() };
    for tied in c.work.tied_of(&object, links::Kind::Letter) {
        let id = links::id_of(&tied);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.retain(|id| letters.get(id).is_some());
    if ids.is_empty() {
        return Err("rules-refused-no-letter");
    }
    // Those that came to you: a draft or a letter sent is the person's own, left as it is.
    ids.retain(|id| letters.get(id).is_some_and(|l| l.state == State::Received));
    if ids.is_empty() {
        return Ok(vec![untouched]);
    }
    // Each letter: whether it is written done now, what its status was, its scan's place then.
    let decide = |letter: &crate::letters::Letter| (letter.status != "done", letter.status.clone(), letter.file.clone());
    let changed: Vec<(String, bool, String, String)> = if c.mode == Mode::Preview {
        ids.iter().filter_map(|id| letters.get(id).map(|l| (id.clone(), decide(l)))).map(|(id, (wrote, was, file))| (id, wrote, was, file)).collect()
    } else {
        Letters::try_change_at(places, |letters| {
            let mut out = Vec::new();
            for id in &ids {
                let Some(letter) = letters.list.iter_mut().find(|l| &l.id == id && l.state == State::Received) else { continue };
                let (wrote, was, file) = decide(&*letter);
                if wrote {
                    letter.status = "done".into();
                }
                out.push((id.clone(), wrote, was, file));
            }
            Ok(out)
        })
        .map_err(|_| "rules-refused-write")?
    };
    Ok(changed
        .into_iter()
        .map(|(id, wrote, was, file)| {
            let act = if wrote { Act { act: "letter-done".into(), result: links::letter_uri(&id), wrote: true, was, digest: digest(file.as_bytes()), ..c.base.clone() } } else { Act { act: "letter-done".into(), result: links::letter_uri(&id), ..c.base.clone() } };
            Doing { act, ..Doing::default() }
        })
        .collect())
}

/// A letter a rule said dealt with, waiting again (its status as it was)
/// while it is still as the rule left it: done, its scan where it was. One
/// filed since ("Done, filed" moved its scan) or opened again by hand is
/// left as it is.
pub fn back_letter_done(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(places) = u.places else { return Ok(false) };
    let id = links::id_of(&act.result);
    crate::letters::Letters::try_change_at(places, |letters| {
        Ok(match letters.list.iter_mut().find(|l| l.id == id) {
            None => true,
            Some(letter) if letter.status == "done" && digest(letter.file.as_bytes()) == act.digest => {
                letter.status = if act.was.trim().is_empty() || act.was == "done" { "new".into() } else { act.was.clone() };
                true
            }
            Some(_) => false,
        })
    })
}

#[cfg(test)]
#[path = "filed_tests.rs"]
mod tests;
