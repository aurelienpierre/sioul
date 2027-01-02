// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul invoices`: the invoices you issued and your drafts, from the
//! terminal (docs/projects.md, "Invoices"): listed with where each stands,
//! shown, exported as a spreadsheet, a page to print or the PDF kept when
//! it was issued; a draft made from a project's unbilled time, issued by you
//! at the keyboard; a credit note; a payment received. Issuing follows the
//! window's rules: one device numbers at a time (`sioul_sync::lease`), and a
//! device whose sharing leaves invoices out never numbers. An invoice received
//! or issued elsewhere is filed from its file (`invoice::filed`). With sharing on,
//! the command line numbers only while this computer's window holds the
//! invoices' claim, which it renews with the new number at once.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::{Session, one_line};
use jiff::civil::Date;
use sioul_core::invoice::all::{self, Any, Origin, Standing, Word};
use sioul_core::invoice::elsewhere;
use sioul_core::invoice::filed::{self, Filed, Outcome};
use sioul_core::invoice::lives::Way;
use sioul_core::invoice::{self, Invoice, Kind, Payment, Status, life};
use sioul_core::money::Money;

#[derive(clap::Subcommand)]
pub(crate) enum InvoicesCommand {
    /// Every invoice and draft, newest first, with where each stands.
    List(ListArgs),
    /// One invoice or draft, by its number or its draft's id: its lines, its totals, what it still lacks.
    Show { number: String },
    /// Every invoice as a spreadsheet (CSV), one as its page to print, or its PDF.
    Export {
        /// The page to print of this invoice (HTML), as a draft's preview shows it.
        #[arg(long, conflicts_with = "pdf")]
        html: Option<String>,
        /// This invoice's PDF as it was issued, copied where your invoices go; its path.
        #[arg(long)]
        pdf: Option<String>,
        /// Only this year's.
        #[arg(long)]
        year: Option<i16>,
    },
    /// A draft of a project's billable time not billed yet; nothing is numbered.
    Draft {
        /// The project, by its id.
        project: String,
    },
    /// Issues a draft: numbers it, keeps its PDF and its record, marks its time; you at the keyboard.
    Issue {
        /// The draft's id (`sioul invoices list` gives it).
        draft: String,
    },
    /// A credit note for an invoice, as a draft: all its lines, or those given.
    Credit {
        number: String,
        /// A line to credit, counted from 1; again for more. None: all of them.
        #[arg(long)]
        line: Vec<usize>,
    },
    /// Discards a draft: nothing was numbered.
    Discard {
        /// The draft's id (`sioul invoices list` gives it).
        draft: String,
    },
    /// A payment received for an invoice, or paid back on a credit note.
    Pay {
        number: String,
        /// The day it came, as 2026-11-16; today when unsaid.
        #[arg(long)]
        day: Option<String>,
        /// What came, as 120.50; what is left to pay when unsaid.
        #[arg(long)]
        amount: Option<String>,
        /// transfer, card, cash, cheque, direct-debit, other.
        #[arg(long, default_value = "transfer")]
        means: String,
        /// For an invoice in another currency: what reached you in the books' (euros), as 92.50.
        #[arg(long)]
        received: Option<String>,
    },
    /// What a payment in another currency came to in the books' (euros): the books count it so.
    Received {
        number: String,
        /// What reached you, as 92.50.
        amount: String,
        /// The payment of that day; else its last one with nothing said yet.
        #[arg(long)]
        day: Option<String>,
    },
    /// Files invoices received or issued elsewhere: PDF, electronic invoices (XML), pictures; each file is copied, never moved.
    File {
        /// The files.
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<std::path::PathBuf>,
        /// Where they came from: a site, a mail's address.
        #[arg(long)]
        source: Option<String>,
    },
    /// Says that two are the same invoice, which came by two ways; or that they are not.
    Same {
        /// Its number or its address, as the list gives them.
        one: String,
        other: String,
        /// They are two invoices.
        #[arg(long)]
        not: bool,
        /// Neither: takes back what you said of them.
        #[arg(long, conflicts_with = "not")]
        unsay: bool,
    },
    /// Says whether you gave the number a filed invoice shows: Sioul never gives one of yours by itself.
    Number {
        /// Its address, as the list gives it.
        invoice: String,
        /// You gave it (what is said without another option).
        #[arg(long)]
        mine: bool,
        /// It is not yours, or it was misread.
        #[arg(long, conflicts_with = "mine")]
        not_mine: bool,
        /// Neither: takes back what you said of it.
        #[arg(long, conflicts_with_all = ["mine", "not_mine"])]
        unsay: bool,
    },
}

#[derive(clap::Args, Default)]
pub(crate) struct ListArgs {
    /// Only this client's, by a part of its name.
    #[arg(long)]
    client: Option<String>,
    /// Only this year's.
    #[arg(long)]
    year: Option<i16>,
    /// draft, not-sent, sent, partly-paid, paid, credited, cancelled, credit-note, to-pay-back, to-pay, disputed, unknown.
    #[arg(long)]
    status: Option<String>,
}

pub(crate) fn run(s: &Session, command: Option<InvoicesCommand>) -> Result<(), String> {
    match command.unwrap_or(InvoicesCommand::List(ListArgs::default())) {
        InvoicesCommand::List(args) => list(s, &args),
        InvoicesCommand::Show { number } => show(s, &number),
        InvoicesCommand::Export { pdf: Some(number), .. } => {
            let found = invoice::find_in(&invoice::folder(), &number).ok_or_else(|| s.tr.text("invoice-gone", None))?;
            if found.file.is_empty() {
                // Before November 2026 the window printed it; it is where it went, or not there.
                let path = copy_path(s, &found)?;
                println!("{}", path.display());
                if !path.present_file() {
                    println!("{}", s.tr.text("invoice-cli-no-pdf", None));
                }
                return Ok(());
            }
            println!("{}", copied(s, &found).map_err(|why| not_given(s, why))?.display());
            Ok(())
        }
        InvoicesCommand::Export { html: Some(number), .. } => {
            let found = invoice::find_in(&invoice::folder(), &number).or_else(|| invoice::draft_in(&invoice::folder(), &number)).ok_or_else(|| s.tr.text("invoice-gone", None))?;
            println!("{}", invoice::page(&found, &s.tr));
            Ok(())
        }
        InvoicesCommand::Export { html: None, pdf: None, year } => {
            print!("{}", csv(s, year));
            Ok(())
        }
        InvoicesCommand::Draft { project } => draft(s, &project),
        InvoicesCommand::Issue { draft } => issue(s, &draft),
        InvoicesCommand::Credit { number, line } => credit(s, &number, &line),
        InvoicesCommand::Discard { draft } => {
            // A newer Sioul's draft is never taken out here: the removal would travel, and nothing here could write it back (the second review of phase 3, R13).
            if invoice::draft_in(&invoice::folder(), &draft).is_some_and(|d| d.newer) {
                return Err(s.tr.text("invoice-draft-newer", None));
            }
            if invoice::remove_draft(&invoice::folder(), &draft)? {
                println!("{}", s.say("invoice-cli-discarded", &[("id", draft)]));
                Ok(())
            } else {
                Err(s.tr.text("invoice-draft-gone", None))
            }
        }
        InvoicesCommand::Pay { number, day, amount, means, received } => pay(s, &number, day.as_deref(), amount.as_deref(), &means, received.as_deref()),
        InvoicesCommand::Received { number, amount, day } => received(s, &number, &amount, day.as_deref()),
        InvoicesCommand::Same { one, other, not, unsay } => same(s, &one, &other, if unsay { Word::Unsaid } else if not { Word::NotTheSame } else { Word::TheSame }),
        InvoicesCommand::Number { invoice: address, not_mine, unsay, mine: _ } => {
            let (word, text) = if unsay { (elsewhere::Word::Unsaid, "unsaid") } else if not_mine { (elsewhere::Word::NotMine, "not") } else { (elsewhere::Word::Mine, "mine") };
            elsewhere::say(&invoice::folder(), &device(), &address, word, jiff::Timestamp::now().as_millisecond())?;
            println!("{}", s.tr.text(&format!("invoice-number-{text}"), None));
            Ok(())
        }
        InvoicesCommand::File { paths, source } => file(s, &paths, source.as_deref().unwrap_or("")),
    }
}

/// The invoices' settings with what they leave unsaid taken from your own
/// page (`life::with_household`, docs/persons.md, "Defaults").
fn settings(s: &Session) -> sioul_core::config::InvoiceSettings {
    life::with_household(&s.config.invoice, &sioul_core::persons::here().me())
}

fn today() -> Date {
    sioul_core::zone::now().date()
}

/// The file issued of `found` (`invoice::kept`: made again from its record
/// when gone or changed and this Sioul makes the same bytes), copied where
/// your invoices go (`copy_path`); its path, or why not.
fn copied(s: &Session, found: &Invoice) -> Result<std::path::PathBuf, invoice::kept::NotGiven> {
    let path = copy_path(s, found).map_err(invoice::kept::NotGiven::Kept)?;
    invoice::kept::copy_to(&invoice::folder(), found, &path, &s.tr)?;
    Ok(path)
}

/// Where an invoice's copy goes (`invoice::pdf_path`). One marked for health
/// names the person: it goes only where the person said such invoices go
/// (`invoice.care_folder`), and is refused, naming that setting, while it
/// is not said, or says nowhere outside Sioul (the window alone shows it then).
fn copy_path(s: &Session, found: &Invoice) -> Result<std::path::PathBuf, String> {
    let care = &s.config.invoice.care_folder;
    invoice::pdf_path(found, &s.config.invoice.folder, care, &s.tr.text("invoice-folder-name", None)).ok_or_else(|| {
        let word = if invoice::CareFolder::of(care) == invoice::CareFolder::Unset { "invoice-cli-care-unset" } else { "invoice-cli-care-none" };
        s.say(word, &[("number", found.number.clone()), ("key", invoice::CARE_KEY.to_string())])
    })
}

/// Why a file was not handed out, in words.
fn not_given(s: &Session, why: invoice::kept::NotGiven) -> String {
    match why {
        invoice::kept::NotGiven::Kept(why) => why,
        invoice::kept::NotGiven::Copy(path, e) => format!("{} ({e})", s.say("invoice-not-written", &[("path", path.display().to_string())])),
    }
}

/// An amount as typed ("120.50", "120,50") in cents.
fn cents(text: &str) -> Result<i64, String> {
    let units: f64 = text.trim().replace(',', ".").parse().map_err(|_| format!("{}: an amount, as 120.50.", one_line(text)))?;
    Ok(Money::from_units(units).cents())
}

/// Where an invoice stands, in words; a credit note says what it credits,
/// and what it has to pay back. The spreadsheet keeps its own words, which
/// what reads it may know.
fn status_words(s: &Session, i: &Invoice, status: Status, all: &[Invoice], spreadsheet: bool) -> String {
    match (&i.corrects, status) {
        (Some(cited), Status::CreditNote) => s.say("invoice-credits", &[("number", cited.number.clone())]),
        (Some(cited), Status::ToPayBack) => format!("{} · {}", s.say("invoice-credits", &[("number", cited.number.clone())]), s.say("invoice-to-pay-back", &[("amount", s.tr.money_in(Money(i.to_pay_back(all)), &i.currency))])),
        _ if spreadsheet => s.tr.text(&format!("invoice-status-{}", status.id()), None),
        _ => s.tr.text(&format!("invoice-standing-{}", Standing::of(status).id()), None),
    }
}

/// This device's name, for its own life and journal of the invoices.
pub(crate) fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// Sioul's own invoice in one line, before what `show` and `pay` say of it: its number (or its draft's id), its day,
/// its kind when not an invoice, its client, its amount, where it stands.
fn row(s: &Session, i: &Invoice, all: &[Invoice]) -> String {
    let status = i.status(all);
    let name = if i.number.is_empty() { s.say("invoice-cli-draft", &[("id", i.draft.clone())]) } else { i.number.clone() };
    let name = if i.copy_of.is_empty() { name } else { format!("{name} ({})", s.say("invoice-cli-draft-copy", &[("id", i.copy_of.clone())])) };
    let kind = if i.kind == Kind::Invoice { String::new() } else { format!(" · {}", s.tr.text(&format!("invoice-kind-{}", i.kind.id()), None)) };
    let left = i.left(all);
    let due = if matches!(status, Status::Issued | Status::Sent | Status::PartlyPaid) && !i.due.is_empty() { format!(" · {}", s.say("invoice-cli-due", &[("date", i.due.clone())])) } else { String::new() };
    let rest = if status == Status::PartlyPaid { format!(" · {}", s.say("invoice-cli-left", &[("amount", s.tr.money_in(Money(left), &i.currency))])) } else { String::new() };
    format!("{name} · {}{kind} · {} · {} · {}{rest}{due}", if i.date.is_empty() { "—".into() } else { i.date.clone() }, one_line(i.client.first_line()), s.tr.money_in(i.total(), &i.currency), status_words(s, i, status, all, false))
}

/// An amount in its currency; one nobody said keeps the sign of none.
fn money(s: &Session, cents: i64, currency: &str) -> String {
    s.tr.money_in(Money(cents), if currency.is_empty() { "¤" } else { currency })
}

/// An invoice's line in the list, whatever store it is in: what names it, its
/// day, its kind when not an invoice, who it is with, its amount, where it
/// stands, and how else it came.
fn line(s: &Session, i: &Any) -> String {
    let first = &i.carriers[0];
    let source = if i.origin == Origin::External { format!("{} ", first.source) } else { String::new() };
    let name = match (i.number.as_str(), i.origin) {
        ("", Origin::Own) => s.say("invoice-cli-draft", &[("id", i.address.rsplit('/').next().unwrap_or("").to_string())]),
        ("", _) if i.file_name.is_empty() => i.address.clone(),
        ("", _) => one_line(&i.file_name),
        (number, _) => format!("{source}{}", one_line(number)),
    };
    let name = if i.copy_of.is_empty() { name } else { format!("{name} ({})", s.say("invoice-cli-draft-copy", &[("id", i.copy_of.clone())])) };
    let mut parts = vec![name, i.day.map_or("—".into(), |d| d.to_string())];
    if matches!(i.kind.as_str(), "credit-note" | "deposit" | "corrected") {
        parts.push(s.tr.text(&format!("invoice-kind-{}", i.kind), None));
    }
    parts.push(if i.who.is_empty() { "—".into() } else { one_line(&i.who) });
    parts.push(i.total.map_or("—".into(), |c| money(s, c, &i.currency)));
    if i.origin == Origin::Filed {
        parts.push(s.tr.text(&format!("invoice-filed-{}", i.direction.id()), None));
    }
    let credits = (!i.credits.is_empty()).then(|| s.say("invoice-credits", &[("number", i.credits.clone())]));
    match (i.standing, i.left) {
        (Standing::CreditNote, _) if credits.is_some() => parts.extend(credits),
        // Its kind says it already.
        (Standing::CreditNote, _) if i.kind == "credit-note" => {}
        (Standing::ToPayBack, Some(left)) => {
            parts.extend(credits);
            parts.push(s.say("invoice-to-pay-back", &[("amount", money(s, left, &i.currency))]));
        }
        (Standing::PartlyPaid, Some(left)) => parts.extend([s.tr.text("invoice-standing-partly-paid", None), s.say("invoice-cli-left", &[("amount", money(s, left, &i.currency))])]),
        (standing, _) => parts.push(s.tr.text(&format!("invoice-standing-{}", standing.id()), None)),
    }
    parts.extend(i.remarks.iter().map(|r| s.tr.text(&format!("invoice-remark-{}", r.id()), None)));
    if let (Some(due), Standing::NotSent | Standing::Sent | Standing::PartlyPaid | Standing::ToPay | Standing::Disputed) = (i.due, i.standing) {
        parts.push(s.say("invoice-cli-due", &[("date", due.to_string())]));
    }
    if !i.missing.is_empty() {
        let missing: Vec<String> = i.missing.iter().map(|f| s.tr.text(&format!("invoice-filed-field-{f}"), None)).collect();
        parts.push(s.say("invoice-filed-to-complete", &[("fields", missing.join(", "))]));
    }
    parts.extend(i.also().iter().map(|c| if c.source.is_empty() { s.tr.text("invoice-also-filed", None) } else { s.say("invoice-also-from", &[("source", one_line(&c.source))]) }));
    for other in &i.differs {
        let amount = money(s, other.total, &other.currency);
        parts.push(if other.source.is_empty() { s.say("invoice-differs-file", &[("amount", amount)]) } else { s.say("invoice-differs", &[("source", one_line(&other.source)), ("amount", amount)]) });
    }
    let named = |source: &str| if source.is_empty() { s.tr.text("invoice-says-copy", None) } else { one_line(source) };
    parts.extend(i.says.iter().map(|o| s.say(&format!("invoice-says-{}", o.standing.id()), &[("source", named(&o.source))])));
    parts.extend(i.replaces.iter().map(|other| s.say("invoice-replaces", &[("other", other.clone())])));
    parts.extend(i.replaced.iter().map(|other| s.say("invoice-replaced", &[("other", other.clone())])));
    if !i.confirm.is_empty() {
        parts.push(s.say("invoice-number-confirm", &[("address", i.confirm.clone())]));
    }
    // Its file, when it is known not to be here whole.
    if let Some(state @ (filed::State::Missing | filed::State::Damaged | filed::State::Waiting)) = i.carriers.iter().find(|c| c.address == i.original).and_then(|c| c.state) {
        parts.push(s.tr.text(&format!("invoice-filed-original-{}", state.word()), None));
    }
    parts.extend(i.maybe.iter().map(|other| s.say("invoice-maybe-same", &[("one", i.address.clone()), ("other", other.clone())])));
    // What tells two alike apart, and what the other commands take.
    parts.extend(i.addresses().into_iter().filter(|a| parts[0] != *a).collect::<Vec<_>>());
    parts.join(" · ")
}

/// Whether the list's options keep an invoice: a part of a party's name, its year, where it stands.
fn kept(i: &Any, args: &ListArgs, wanted: Option<Standing>) -> bool {
    let draft = i.standing == Standing::Draft && i.origin == Origin::Own;
    args.client.as_deref().is_none_or(|c| i.names.iter().any(|n| n.to_lowercase().contains(&c.to_lowercase()))) && args.year.is_none_or(|y| i.day.map_or(draft, |d| d.year() == y)) && wanted.is_none_or(|w| i.standing == w)
}

fn list(s: &Session, args: &ListArgs) -> Result<(), String> {
    let folder = invoice::folder();
    let wanted = args.status.as_deref().map(|w| Standing::named(w).ok_or_else(|| format!("{}: draft, not-sent, sent, partly-paid, paid, credited, cancelled, credit-note, to-pay-back, to-pay, disputed or unknown.", one_line(w)))).transpose()?;
    let every = all::every(&folder, &settings(s), None);
    let shown: Vec<&Any> = every.lines.iter().filter(|i| kept(i, args, wanted)).collect();
    for i in &shown {
        println!("{}", line(s, i));
    }
    let all = &every.issued;
    // What does not read: said, never shown as none.
    for unread in &every.unread {
        match unread.store {
            "own" if all.iter().any(|i| i.unreadable && i.number == unread.what) => println!("{}", s.say("invoice-cli-unreadable", &[("number", unread.what.clone())])),
            "filed" => println!("{}", s.say("invoice-filed-wait", &[("why", unread.what.clone())])),
            _ => println!("{}", s.say("invoice-list-unread", &[("what", unread.what.clone())])),
        }
    }
    // A number given twice (G9), and files a newer Sioul wrote (G13): said, never hidden.
    for twice in every.twice {
        let file = twice.copy.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        println!("{}", s.say("invoice-cli-twice", &[("number", twice.number), ("first", one_line(&twice.clients.0)), ("second", one_line(&twice.clients.1)), ("file", file)]));
    }
    let journals = invoice::series::Journal::newer(&folder);
    let newer = all.iter().filter(|i| i.newer).map(|i| invoice::file_name(&i.number)).chain(every.newer.iter().chain(journals.iter()).map(|p| p.display().to_string()));
    for file in newer {
        println!("{}", s.say("invoice-cli-newer", &[("file", file)]));
    }
    match every.missing {
        Ok(missing) => missing.iter().for_each(|gone| println!("{}", missing_words(s, gone))),
        // Said above already when the folder is closed.
        Err(elsewhere::Unknown::Closed(_)) => {}
        Err(why) => println!("{}", why.text(&s.tr)),
    }
    if shown.is_empty() && every.unread.is_empty() {
        println!("{}", s.tr.text("invoice-cli-none", None));
    }
    Ok(())
}

/// Numbers with no record here, those that follow one another in one line.
fn missing_words(s: &Session, gone: &invoice::series::Missing) -> String {
    match (&gone.number, &gone.last_number) {
        (Some(number), _) if gone.counter == gone.last => s.say("invoice-cli-missing", &[("number", number.clone())]),
        (Some(first), Some(last)) => s.say("invoices-missing-run", &[("first", first.clone()), ("last", last.clone())]),
        _ if gone.counter == gone.last => s.say("invoice-cli-missing-in", &[("sequence", gone.sequence.clone()), ("n", gone.counter.to_string())]),
        _ => s.say("invoices-missing-run-in", &[("sequence", gone.sequence.clone()), ("first", gone.counter.to_string()), ("last", gone.last.to_string())]),
    }
}

/// `sioul invoices same`: the person's word on two invoices, each by its
/// address or its number. The address of one record of a line, said not the
/// same as another of it, takes it out of the line.
fn same(s: &Session, one: &str, other: &str, word: Word) -> Result<(), String> {
    let folder = invoice::folder();
    let mut sources = all::Sources::read(&folder, &settings(s), None);
    let lines = all::lines(&sources);
    let found = |name: &str| -> Result<(usize, Option<String>), String> {
        if let Some(n) = lines.iter().position(|l| l.carriers.iter().any(|c| c.address == name)) {
            return Ok((n, Some(name.to_string())));
        }
        let mut named = lines.iter().enumerate().filter(|(_, l)| !l.number.is_empty() && l.number == name).map(|(n, _)| n);
        named.next().filter(|_| named.next().is_none()).map(|n| (n, None)).ok_or_else(|| s.say("invoice-same-gone", &[("name", one_line(name))]))
    };
    let ((a, a_record), (b, b_record)) = (found(one)?, found(other)?);
    let (these, those) = if a == b {
        // Two records of one line: the second one named, else the first, apart from all the others.
        let out = b_record.or(a_record).filter(|r| lines[a].address != *r).or_else(|| lines[a].also().first().map(|c| c.address.clone())).ok_or_else(|| s.tr.text("invoice-same-nothing", None))?;
        (lines[a].addresses().into_iter().filter(|r| *r != out).collect(), vec![out])
    } else {
        (lines[a].addresses(), lines[b].addresses())
    };
    let said = all::say(&folder, &device(), &these, &those, word, jiff::Timestamp::now().as_millisecond())?;
    sources.lives = invoice::lives::Lives::load_whole(&folder)?;
    let joined = all::lines(&sources).iter().any(|l| l.addresses().contains(&these[0]) && l.addresses().contains(&those[0]));
    let text = match word {
        // It would say nothing: not kept.
        Word::TheSame if !joined => {
            filed::take_back(&folder, &device(), &said)?;
            return Err(s.tr.text("invoice-same-never", None));
        }
        _ if said.is_empty() => "nothing",
        Word::TheSame => "done",
        Word::NotTheSame => "not",
        Word::Unsaid => "unsaid",
    };
    println!("{}", s.tr.text(&format!("invoice-same-{text}"), None));
    Ok(())
}

/// A filed invoice in one line, once filed and for agents: what names it, its day, its amount,
/// that it was filed and which way it goes, what it lacks, and its original
/// when it is not here whole.
pub(crate) fn filed_row(s: &Session, filed: &Filed) -> String {
    let title = one_line(&filed.title());
    let amount = filed.total_cents().map_or("—".into(), |c| s.tr.money_in(Money(c), if filed.get("currency").is_empty() { "EUR" } else { filed.get("currency") }));
    let way = match filed.get("direction") {
        "received" => "received",
        "issued" => "issued",
        _ => "unsaid",
    };
    let missing: Vec<String> = filed.missing().into_iter().map(|f| s.tr.text(&format!("invoice-filed-field-{f}"), None)).collect();
    let lacks = if missing.is_empty() { String::new() } else { format!(" · {}", s.say("invoice-filed-to-complete", &[("fields", missing.join(", "))])) };
    let state = if filed.state == filed::State::Kept { String::new() } else { format!(" · {}", s.tr.text(&format!("invoice-filed-original-{}", filed.state.word()), None)) };
    format!("{} · {} · {amount} · {}{lacks}{state}", if title.is_empty() { filed.address() } else { title }, if filed.get("day").is_empty() { "—" } else { filed.get("day") }, s.tr.text(&format!("invoice-filed-{way}"), None))
}

/// One file filed: read only when it is no larger than what is kept, its text
/// read (its own, else its pages' pictures) when it carries no data. Its
/// name alone is kept, never its path.
pub(crate) fn file_one(s: &Session, path: &std::path::Path, source: &str) -> Result<Outcome, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    if crate::files::metadata(path).map_err(failed)?.len() > filed::LARGEST as u64 {
        return Ok(Outcome::NotOne(filed::Why::TooLarge));
    }
    let bytes = crate::files::read(path).map_err(failed)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let words = sioul_core::words::Words::of(&s.config);
    let mut offer = filed::Offer { bytes: &bytes, name: &name, source, ..filed::Offer::default() };
    let text = filed::wants_text(&offer).then(|| text_of(path, &words)).flatten();
    offer.text = text.as_ref().map(|(way, text)| (*way, text.as_str()));
    filed::file(&invoice::folder(), &device(), &offer, &settings(s), &words, today(), jiff::Timestamp::now().as_millisecond())
}

/// A file's text and how it was read; none when nothing here reads it.
fn text_of(path: &std::path::Path, words: &sioul_core::words::Words) -> Option<(Way, String)> {
    let own = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")).then(|| sioul_sync::ocr::own_text(path)).flatten();
    if let Some(text) = own.filter(|t| t.chars().filter(|c| c.is_alphanumeric()).count() > 80) {
        return Some((Way::Text, text));
    }
    let work = sioul_core::config::cache_dir().join("ocr").join(format!("filed-{}", std::process::id()));
    sioul_sync::ocr::text_of(path, &work, &words.ocr.tesseract).ok().map(|text| (Way::Picture, text))
}

/// Why a file is not kept, in words.
pub(crate) fn not_filed(s: &Session, name: &str, why: filed::Why) -> String {
    s.say(&format!("invoice-filed-not-{}", why.word()), &[("file", one_line(name)), ("most", (filed::LARGEST >> 20).to_string())])
}

/// `sioul invoices file`: each file, one line each; one not kept stops none of the others.
fn file(s: &Session, paths: &[std::path::PathBuf], source: &str) -> Result<(), String> {
    let folder = invoice::folder();
    if let Err(e) = filed::tidy(&folder, &device(), jiff::Timestamp::now().as_millisecond()) {
        return Err(s.say("invoice-filed-wait", &[("why", e)]));
    }
    let mut refused = Vec::new();
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (word, address) = match file_one(s, path, source) {
            Ok(Outcome::Filed(address)) => ("done", address),
            Ok(Outcome::Known { address, repaired }) => (if repaired { "repaired" } else { "known" }, address),
            Ok(Outcome::NotOne(why)) => {
                refused.push(not_filed(s, &name, why));
                continue;
            }
            Err(e) => {
                refused.push(e);
                continue;
            }
        };
        let row = filed::find(&folder, &address)?.map(|f| filed_row(s, &f)).unwrap_or_default();
        println!("{}", s.say(&format!("invoice-filed-{word}"), &[("file", one_line(&name)), ("invoice", row)]));
    }
    if refused.is_empty() { Ok(()) } else { Err(refused.join("\n")) }
}

fn show(s: &Session, number: &str) -> Result<(), String> {
    let folder = invoice::folder();
    let all = invoice::all_in(&folder);
    let found = all.iter().find(|i| i.number == number && !i.unreadable).cloned().or_else(|| invoice::draft_in(&folder, number)).ok_or_else(|| s.tr.text("invoice-gone", None))?;
    println!("{}", row(s, &found, &all));
    // The client, and whether it is billed as a business or a person; a
    // draft's client as its profile says it now (G12), a business when none says (G8).
    let mut found = found;
    let root = s.config.records_root();
    let clients = root.as_ref().and_then(|r| sioul_core::clients::Clients::load(r).ok()).unwrap_or_default();
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let profiled = sioul_core::clients::resolve(&found.client_ref, &clients, &loaded.contacts).1.is_some();
    if found.number.is_empty() {
        life::refresh_client(&mut found, &clients, &loaded.contacts);
        life::refresh(&mut found, &settings(s), today());
    }
    let kind = if found.client.kind == "business" && !profiled && found.kind != Kind::CreditNote { s.tr.text("invoice-client-kind-unsaid", None) } else { s.tr.text(&format!("invoice-client-kind-{}", found.client.kind), None) };
    println!("  {} ({kind})", one_line(&found.client.name.replace('\n', ", ")));
    match (found.period_from.as_str(), found.period_to.as_str()) {
        ("", _) => {}
        (from, to) if to.is_empty() || from == to => println!("  {}", s.say("invoice-period-day", &[("date", from.to_string())])),
        (from, to) => println!("  {}", s.say("invoice-period", &[("from", from.to_string()), ("to", to.to_string())])),
    }
    for (n, line) in found.lines.iter().enumerate() {
        let quantity = line.minutes().map_or_else(|| s.tr.thousandths(line.quantity), sioul_core::timereport::duration);
        println!("  {}. {} · {quantity} · {}", n + 1, one_line(&line.description), s.tr.money_in(Money(line.amount), &found.currency));
    }
    let t = &found.totals;
    if t.tax != 0 {
        println!("  {} {} · {} {}", s.tr.text("invoice-total-without-tax", None), s.tr.money_in(Money(t.without_tax), &found.currency), s.tr.text("invoice-vat-rate", None), s.tr.money_in(Money(t.tax), &found.currency));
    }
    println!("  {} {}", s.tr.text("invoice-amount-due", None), s.tr.money_in(Money(t.due), &found.currency));
    for p in &found.payments {
        println!("  {}", s.say("invoice-cli-payment", &[("date", p.date.clone()), ("amount", s.tr.money_in(Money(p.amount), &found.currency)), ("means", p.means.clone())]));
    }
    if found.number.is_empty() {
        for check in life::checks(&found, &settings(s), today(), &all) {
            println!("  {} {}", if check.required { "✗" } else { "·" }, check.text);
        }
    }
    // Its issued file, when it is not as it was kept (export --pdf makes it again when it can).
    match invoice::kept::state(&folder, &found) {
        invoice::kept::State::Changed(_) => println!("  · {}", s.say("invoice-kept-changed", &[("number", found.number.clone())])),
        invoice::kept::State::Missing(_) => println!("  · {}", s.say("invoice-kept-missing", &[("number", found.number.clone())])),
        invoice::kept::State::Misnamed(file) => println!("  · {}", s.say("invoice-kept-misnamed", &[("number", found.number.clone()), ("file", file), ("record", folder.join(invoice::file_name(&found.number)).display().to_string())])),
        _ => {}
    }
    Ok(())
}

/// Every invoice as rows of a spreadsheet: in French with ";" and decimal commas, as `timereport::billable_csv` writes them.
fn csv(s: &Session, year: Option<i16>) -> String {
    let all = invoice::all_in(&invoice::folder());
    let french = s.tr.language() == "fr";
    let sep = if french { ';' } else { ',' };
    let amount = |cents: i64| {
        let text = format!("{}.{:02}", cents / 100, (cents % 100).abs());
        let text = if cents < 0 && cents > -100 { format!("-{text}") } else { text };
        if french { text.replace('.', ",") } else { text }
    };
    // Text cells never run as formulas (a client named "=HYPERLINK(…)"), as the time's spreadsheet.
    let quote = |text: &str| sioul_core::timereport::csv_cell(text, sep);
    let head = ["invoice-csv-number", "invoice-csv-kind", "invoice-csv-date", "invoice-csv-client", "invoice-csv-currency", "invoice-csv-without-tax", "invoice-csv-tax", "invoice-csv-due", "invoice-csv-paid", "invoice-csv-status"].map(|id| s.tr.text(id, None));
    let mut out = head.join(&sep.to_string()) + "\n";
    for i in all.iter().filter(|i| !i.unreadable && year.is_none_or(|y| i.date.get(..4).and_then(|d| d.parse::<i16>().ok()) == Some(y))) {
        let text = [i.number.clone(), s.tr.text(&format!("invoice-kind-{}", i.kind.id()), None), i.date.clone(), i.client.first_line().to_string(), i.currency.clone()].map(|c| quote(&c));
        let numbers = [amount(i.totals.without_tax), amount(i.totals.tax), amount(i.totals.due), amount(i.paid())];
        let row: Vec<String> = text.into_iter().chain(numbers).chain(std::iter::once(quote(&status_words(s, i, i.status(&all), &all, true)))).collect();
        out += &row.join(&sep.to_string());
        out.push('\n');
    }
    out
}

fn draft(s: &Session, id: &str) -> Result<(), String> {
    let root = s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let store = sioul_core::projects::ProjectStore::load(&root)?;
    let project = store.get(id).ok_or_else(|| s.tr.text("project-gone", None))?.clone();
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let entries = sioul_core::timereport::entries(&sioul_core::timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
    let clients = sioul_core::clients::Clients::load(&root).unwrap_or_default();
    let blank = life::for_client(&settings(s), project.client.as_deref().unwrap_or(""), &clients, &loaded.contacts, s.tr.language(), today());
    let records = invoice::all_in(&invoice::folder());
    // Never time a draft holds already, nor time taken out of one of the project's drafts (the second review of phase 3, R15).
    let entries = life::untaken(entries, &invoice::drafts_in(&invoice::folder()), &project.id);
    let made = life::from_time(&entries, &project, blank, &records, &settings(s), today()).ok_or_else(|| s.tr.text("invoice-nothing", None))?;
    let saved = invoice::save_draft(&invoice::folder(), &made)?;
    println!("{}", s.say("invoice-cli-drafted", &[("id", saved.draft.clone())]));
    show(s, &saved.draft)
}

/// What issuing needs of this computer's sharing, and whether it may number
/// now: sharing off, always; on, only as the window itself would, its claim
/// on invoices read as the window reads it (`lease::may_number`): alive,
/// renewed within two renewals (a window runs), never closed, kept long
/// enough for the others to know it, no other computer having closed with
/// records not read here, the others heard from lately. The command line
/// never claims by itself: a claim it took would lapse unseen as soon as it
/// ends, and another computer could number meanwhile.
fn numbering(s: &Session) -> Result<(life::Numbering, Option<(std::path::PathBuf, [u8; 32])>), String> {
    use sioul_sync::lease;
    use sioul_sync::share;
    let state = sioul_core::config::state_dir();
    let here = share::Here::load(&state);
    let Some(folder) = here.folder_path() else { return Ok((life::Numbering { device: here.id, ..life::Numbering::default() }, None)) };
    let drafts_shared = here.shares("drafts", &s.config);
    let key = sioul_sync::secret::named(share::KEY_NAME).ok().flatten().and_then(|k| unhex(&k)).ok_or_else(|| s.tr.text("invoice-unchecked", None))?;
    let claims = lease::claims(&folder, &key, "invoices");
    let now = jiff::Timestamp::now().as_second();
    let heard = share::heard(&state.join("share").join("memory.json"), &here.id);
    // Sioul keeping the folder itself, its last look through the server not
    // lately (a computer at rest looks every ten minutes): the window looks
    // within a minute with you at it; not before.
    let others = claims.iter().any(|c| c.computer != here.id);
    let fresh = !others || sioul_sync::remote::State::load(&state.join("share").join("memory.json")).news_fresh(now);
    match lease::may_number(&claims, &here.id, now, |computer, wrote| heard.complete(computer, wrote)) {
        lease::Numbering::Yes if !fresh => Err(s.tr.text("invoice-news", None)),
        lease::Numbering::Yes => Ok((life::Numbering { device: here.id, sharing: true, drafts_shared, claimed: lease::claimed_series(&claims) }, Some((folder, key)))),
        lease::Numbering::NotRunning => Err(s.tr.text("invoice-cli-open-sioul", None)),
        lease::Numbering::Elsewhere(name) => Err(s.say("invoice-elsewhere", &[("computer", name)])),
        lease::Numbering::Settling => Err(s.tr.text("invoice-settling", None)),
        lease::Numbering::OthersSilent => Err(s.tr.text("invoice-others-silent", None)),
    }
}

/// This computer's claim says the new number at once (a raised number is
/// always written, `lease::renew_with`): renewed with the journal's last
/// numbers, everything else as the window wrote it; a claim the window
/// closed meanwhile stays closed, its numbers raised (`lease::close_with`).
fn claim_numbers(sharing: Option<(std::path::PathBuf, [u8; 32])>, device: &str) {
    use sioul_sync::lease;
    let Some((folder, key)) = sharing else { return };
    let now = jiff::Timestamp::now().as_second();
    let Some(own) = lease::claims(&folder, &key, "invoices").into_iter().find(|c| c.computer == device) else { return };
    let series = invoice::series::Journal::load(&invoice::folder()).lasts();
    if own.closed || own.until <= now {
        let _ = lease::close_with(&folder, &key, "invoices", device, now, own.wrote, Some(series));
        return;
    }
    let renewal = lease::Renewal { now, active: own.active, take: false, rule: lease::Rule::StaysPut, wrote: own.wrote, series: Some(series), ..lease::Renewal::default() };
    let _ = lease::renew_with(&folder, &key, "invoices", device, renewal);
}

pub(crate) fn unhex(text: &str) -> Option<[u8; 32]> {
    let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(|i| text.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
    <[u8; 32]>::try_from(bytes?).ok()
}

fn issue(s: &Session, id: &str) -> Result<(), String> {
    let folder = invoice::folder();
    let draft = invoice::draft_in(&folder, id).ok_or_else(|| s.tr.text("invoice-draft-gone", None))?;
    let (numbering, sharing) = numbering(s)?;
    // Its client as its profile says it now (a credit note's, the credited invoice's as it was); its project's budget expects it.
    let root = s.config.records_root();
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let project = loaded.projects.iter().find(|p| p.id == draft.project);
    let ledger = root.as_ref().map(|r| r.join(sioul_core::budget::LEDGER)).filter(|l| l.present_file());
    let budget = project.and_then(|p| p.budget.clone()).unwrap_or_default();
    let clients = root.as_ref().and_then(|r| sioul_core::clients::Clients::load(r).ok()).unwrap_or_default();
    let steps = life::Steps { time: None, ledger: ledger.as_deref().map(|l| (l, budget.as_str())), clients: Some((&clients, &loaded.contacts)) };
    // Read and issued in one step: the revision is the one just read (R6).
    let revision = invoice::draft_revision(&folder, id);
    let issued = life::issue_as_read(&folder, id, &revision, &settings(s), today(), &numbering, &steps, &s.tr).map_err(|e| match e {
        life::NotIssued::Moved(why) | life::NotIssued::Refused(why) => why,
        life::NotIssued::Held { words, draft, held } => format!("{words}\n{}", s.say("invoice-cli-number-elsewhere", &[("draft", draft), ("address", held.address)])),
    })?;
    claim_numbers(sharing, &numbering.device);
    println!("{}", s.say("invoice-cli-issued", &[("number", issued.number.clone()), ("amount", s.tr.money_in(issued.total(), &issued.currency))]));
    // What the issue found to say (a file set aside), and the checks' notes (no Factur-X data, an IBAN whose key fails…).
    let records = invoice::all_in(&folder);
    for note in issued.said.iter().cloned().chain(life::checks(&issued, &settings(s), today(), &records).into_iter().filter(|c| !c.required).map(|c| c.text)) {
        println!("  · {note}");
    }
    // Issued all the same when its copy cannot be written: said, and Print again later.
    match copied(s, &issued) {
        Ok(path) => println!("{}", s.say("invoice-cli-pdf", &[("path", path.display().to_string())])),
        Err(invoice::kept::NotGiven::Copy(path, e)) => eprintln!("{} ({e})", s.say("invoice-issued-not-copied", &[("number", issued.number.clone()), ("path", path.display().to_string())])),
        Err(why) => eprintln!("{}", not_given(s, why)),
    }
    Ok(())
}

fn credit(s: &Session, number: &str, lines: &[usize]) -> Result<(), String> {
    let folder = invoice::folder();
    let found = invoice::find_in(&folder, number).ok_or_else(|| s.tr.text("invoice-gone", None))?;
    if found.kind == Kind::CreditNote {
        return Err(s.tr.text("invoice-cli-credit-of-credit", None));
    }
    let chosen: Vec<usize> = lines.iter().filter(|n| **n >= 1 && **n <= found.lines.len()).map(|n| n - 1).collect();
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let entries = sioul_core::timereport::entries(&sioul_core::timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
    let made = life::credit(&found, if lines.is_empty() { None } else { Some(&chosen) }, &entries, &settings(s), today());
    let saved = invoice::save_draft(&folder, &made)?;
    println!("{}", s.say("invoice-cli-drafted", &[("id", saved.draft.clone())]));
    show(s, &saved.draft)
}

fn pay(s: &Session, number: &str, day: Option<&str>, amount: Option<&str>, means: &str, received: Option<&str>) -> Result<(), String> {
    let folder = invoice::folder();
    let booked = received.map(cents).transpose()?.map(i64::abs);
    if booked.is_some() {
        same_currency(s, number)?;
    }
    let day = match day {
        Some(text) => text.trim().parse::<Date>().map_err(|_| format!("{}: a day, as 2026-11-16.", one_line(text)))?,
        None => today(),
    };
    if !matches!(means, "transfer" | "card" | "cash" | "cheque" | "direct-debit" | "other") {
        return Err(format!("{}: transfer, card, cash, cheque, direct-debit or other.", one_line(means)));
    }
    let written = match amount {
        Some(text) => Some(life::add_payment(&folder, &device(), number, Payment { id: String::new(), date: day.to_string(), amount: cents(text)?, means: means.to_string(), ..Payment::default() }, &s.tr)?),
        None => life::pay_rest(&folder, &device(), number, day, means, &s.tr)?,
    };
    if let (Some(payment), Some(booked)) = (&written, booked) {
        sioul_core::books::book_payment(&folder, &device(), &payment.id, booked, jiff::Timestamp::now().as_millisecond())?;
    }
    let all = invoice::all_in(&folder);
    let found = all.iter().find(|i| i.number == number).ok_or_else(|| s.tr.text("invoice-gone", None))?;
    if written.is_none() {
        println!("{}", s.tr.text("invoice-cli-nothing-left", None));
    }
    println!("{}", row(s, found, &all));
    Ok(())
}

/// Refused for an invoice in the books' own currency: what it received counts as it is.
fn same_currency(s: &Session, number: &str) -> Result<(), String> {
    let found = invoice::find_in(&invoice::folder(), number).ok_or_else(|| s.tr.text("invoice-gone", None))?;
    let books = sioul_core::books::Settings::of(&s.config.invoice, None).currency;
    if found.currency.trim().is_empty() || found.currency.eq_ignore_ascii_case(&books) {
        return Err(s.tr.text("books-cli-same-currency", None));
    }
    Ok(())
}

/// What a payment of `number`, in another currency, came to in the books'
/// (`books::book_payment`): the payment of `day`, else its last one with
/// nothing said yet, else its last one.
fn received(s: &Session, number: &str, amount: &str, day: Option<&str>) -> Result<(), String> {
    let folder = invoice::folder();
    same_currency(s, number)?;
    let found = invoice::find_in(&folder, number).ok_or_else(|| s.tr.text("invoice-gone", None))?;
    let day = day.map(|text| text.trim().parse::<Date>().map_err(|_| format!("{}: a day, as 2026-11-16.", one_line(text)))).transpose()?;
    let booked = sioul_core::invoice::lives::Lives::load(&folder).booked;
    let payments = sioul_core::books::received_of(&found);
    let chosen = match day {
        Some(day) => payments.iter().rev().find(|p| p.day == day),
        None => payments.iter().rev().find(|p| !booked.contains_key(&p.id)).or(payments.last()),
    };
    let payment = chosen.ok_or_else(|| s.tr.text("books-cli-no-payment", None))?;
    sioul_core::books::book_payment(&folder, &device(), &payment.id, cents(amount)?.abs(), jiff::Timestamp::now().as_millisecond())?;
    println!("{}", s.say("books-cli-received", &[("number", number.to_string()), ("day", payment.day.to_string()), ("amount", s.tr.money(Money(cents(amount)?.abs())))]));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The command line never copies an invoice marked for health into a plain folder but where
    /// the person said such invoices go: refused while `invoice.care_folder` is not said, the
    /// setting named, and while it says nowhere; "same", where invoices go, by its number alone.
    #[test]
    fn a_care_invoice_is_refused_while_its_folder_is_not_said() {
        let folder = std::env::temp_dir().join("invoices-stand-in");
        let mut s = Session { config: sioul_core::config::Config::default(), config_path: std::path::PathBuf::new(), tr: sioul_core::i18n::Translator::new("en") };
        s.config.invoice.folder = folder.display().to_string();
        let care = Invoice { number: "2026-007".into(), health: true, ..Invoice::default() };
        let unset = copy_path(&s, &care).unwrap_err();
        assert!(unset.contains(invoice::CARE_KEY) && unset.contains("2026-007"), "{unset}");
        s.config.invoice.care_folder = invoice::CARE_NONE.into();
        let none = copy_path(&s, &care).unwrap_err();
        assert!(none.contains(invoice::CARE_KEY) && none != unset, "{none}");
        s.config.invoice.care_folder = invoice::CARE_SAME.into();
        assert_eq!(copy_path(&s, &care), Ok(folder.join("2026-007.pdf")));
        let other = Invoice { number: "2026-008".into(), ..Invoice::default() };
        assert!(copy_path(&Session { config: sioul_core::config::Config::default(), ..s }, &other).is_ok(), "another invoice: where invoices go");
    }

    /// One list over the three stores: each line in the same words, what came
    /// twice said once, an amount nobody said never a zero.
    #[test]
    fn the_list_says_each_invoice_in_the_same_words() {
        use sioul_core::invoice::external::Record;
        let s = Session { config: sioul_core::config::Config::default(), config_path: std::path::PathBuf::new(), tr: sioul_core::i18n::Translator::new("en") };
        let own = |number: &str, due: i64, client: &str| Invoice { number: number.into(), date: "2026-11-20".into(), due: "2026-12-20".into(), currency: "EUR".into(), client: invoice::Client { name: client.into(), ..Default::default() }, totals: invoice::Totals { due, with_tax: due, ..Default::default() }, ..Invoice::default() };
        let service = |number: &str, total: &str, state: &str| Record { extension: "ledger".into(), key: format!("{:0>32}", total.len() + state.len()), number: number.into(), kind: "invoice".into(), date: "2026-11-20".into(), currency: "EUR".into(), external_reference: number.into(), total: total.into(), state: state.into(), customer_name: "North Studio".into(), ..Record::default() };
        let sources = all::Sources { own: vec![own("2026-001", 12_000, "Marie Exemple")], external: vec![service("2026-001", "150.00", "paid"), service("L-7", "", "uncollectible")], mine: [("siren".to_string(), "732829320".to_string())].into(), ..Default::default() };
        let lines = all::lines(&sources);
        let said: Vec<String> = lines.iter().map(|l| line(&s, l)).collect();
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0], format!("Ledger L-7 · 2026-11-20 · North Studio · — · sent, payment pending · the service no longer expects it · {}", lines[0].address));
        assert!(said[1].starts_with("2026-001 · 2026-11-20 · Marie Exemple · ") && said[1].contains(" · not sent · due 2026-12-20 · also from Ledger · Ledger says ") && said[1].ends_with(&format!(" · Ledger says it is paid · sioul:invoice/2026-001 · {}", lines[1].also()[0].address)), "{}", said[1]);
        let only = |args: ListArgs, wanted: &str| lines.iter().filter(|l| kept(l, &args, Standing::named(wanted))).count();
        assert_eq!((only(ListArgs::default(), ""), only(ListArgs::default(), "issued"), only(ListArgs { client: Some("north".into()), ..ListArgs::default() }, ""), only(ListArgs { year: Some(2025), ..ListArgs::default() }, "")), (2, 1, 2, 0));
        // Two alike are told apart by their addresses; each asks about the other.
        let twins = all::lines(&all::Sources { own: vec![own("2026-001", 12_000, "Marie Exemple")], external: vec![Record { external_reference: String::new(), ..service("2026-001", "120.00", "") }], ..Default::default() });
        assert!(twins.len() == 2 && twins.iter().all(|l| line(&s, l).contains("maybe the same as") && line(&s, l).ends_with(&l.address)));
    }

    /// A credit note no one named as such, or with nothing credited to name, still says what it is.
    #[test]
    fn a_credit_note_says_it_is_one() {
        use sioul_core::invoice::external::Record;
        let s = Session { config: sioul_core::config::Config::default(), config_path: std::path::PathBuf::new(), tr: sioul_core::i18n::Translator::new("en") };
        let mut credit = all::lines(&all::Sources { external: vec![Record { extension: "ledger".into(), key: "1".repeat(32), number: "L-8".into(), kind: "credit-note".into(), total: "-5.00".into(), ..Record::default() }], ..Default::default() }).remove(0);
        for kind in ["credit-note", ""] {
            credit.kind = kind.into();
            assert_eq!(line(&s, &credit).matches("credit note").count(), 1, "{kind}");
        }
        credit.kind = "corrected".into();
        credit.replaces = vec!["sioul:filed-invoice/x".into()];
        assert!(line(&s, &credit).contains("corrected invoice") && line(&s, &credit).contains("replaces sioul:filed-invoice/x"));
    }

    /// Numbers that follow one another are one line, however many.
    #[test]
    fn missing_numbers_are_said_in_runs() {
        let s = Session { config: sioul_core::config::Config::default(), config_path: std::path::PathBuf::new(), tr: sioul_core::i18n::Translator::new("en") };
        let gone = |counter: u64, last: u64, named: bool| invoice::series::Missing { sequence: "2026-{N:3}".into(), counter, last, number: named.then(|| format!("2026-{counter:03}")), last_number: named.then(|| format!("2026-{last:03}")) };
        let said: Vec<String> = [gone(4, 4, true), gone(2, 900_000_000, true), gone(4, 4, false), gone(2, 3, false)].iter().map(|g| missing_words(&s, g)).collect();
        assert!(said[0].starts_with("2026-004 has") && said[1].starts_with("2026-002 to 2026-900000000 have") && said[2].contains("number 4") && said[3].contains("numbers 2 to 3"), "{said:?}");
    }
}
