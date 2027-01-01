// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A project handed to someone who helps (docs/projects.md, "Handing a project
//! over"): one page made from what the project holds when it is asked for, what
//! is asked of them first, then where it stands, the dates, the steps, the
//! people and references, the papers. The page is a written letter of the
//! shape `page` (docs/letters.md, "A page"): nothing else is stored but, on
//! the project, who helps and which parts were left out. Nothing is sent here.
//!
//! Calm words: a date asked that has passed is said as its date, nothing is
//! counted, and a part with nothing in it is not printed.

use crate::contacts::{self, Contact};
use crate::contracts::Contract;
use crate::i18n::Translator;
use crate::letter::{self, Rendered, Unread, header::{Header, Recipient}};
use crate::letters::Letter;
use crate::links::{self, Kind, Loaded};
use crate::plan::Plan;
use crate::projects::Project;
use crate::projectview::{self, Named};
use crate::tasks::{Status, Task};
use jiff::Timestamp;
use jiff::civil::Date;
use serde::Serialize;
use std::collections::BTreeSet;

/// The page's parts, in the order they print; the ask comes before them, always.
pub const PARTS: &[&str] = &["outcome", "stands", "dates", "steps", "people", "papers"];
/// Said beside the parts (`Project::dossier_parts`): account, card and social security numbers hidden.
pub const HIDE_NUMBERS: &str = "hide-numbers";
/// The key of a page's header, and of its line among the letters: the project it was made from.
pub const KEY: &str = "dossier";

const MOST_DATES: usize = 4;
const MOST_STEPS: usize = 7;
const MOST_DONE: usize = 2;
const MOST_PEOPLE: usize = 3;
const MOST_REFERENCES: usize = 4;
const MOST_PAPERS: usize = 4;

/// One line of a part, and the thing it says, by its address ("" for none).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Line {
    pub words: String,
    pub uri: String,
}

/// A part's lines, cut at what a page holds; `more` when some are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Lines {
    pub lines: Vec<Line>,
    pub more: bool,
}

impl Lines {
    fn cut(mut lines: Vec<Line>, most: usize) -> Lines {
        let more = lines.len() > most;
        lines.truncate(most);
        Lines { lines, more }
    }
}

/// What a project's page can say, each part made from what is there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Dossier {
    pub project: String,
    pub title: String,
    pub outcome: String,
    pub stands: Lines,
    pub dates: Lines,
    /// Its open tasks, in the plan's order.
    pub steps: Lines,
    /// The last ones done.
    pub done: Lines,
    pub people: Lines,
    pub references: Lines,
    pub papers: Lines,
}

/// What the person asks with the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// What is asked of whom helps, in one sentence.
    pub ask: String,
    /// The parts printed and `HIDE_NUMBERS`, joined by "+"; "" for every part, numbers shown.
    pub parts: String,
    /// The steps handed over, by their UID.
    pub handed: Vec<String>,
    /// The papers that go with it, by their address.
    pub going: Vec<String>,
}

impl Asked {
    fn prints(&self, part: &str) -> bool {
        let words: Vec<&str> = self.parts.split('+').map(str::trim).filter(|w| PARTS.contains(w)).collect();
        words.is_empty() || words.contains(&part)
    }

    fn hides(&self) -> bool {
        self.parts.split('+').any(|w| w.trim() == HIDE_NUMBERS)
    }
}

/// The parts as a project keeps them: known words alone, in the page's order; "" when it is every part.
pub fn parts_kept(parts: &str) -> String {
    let said: BTreeSet<&str> = parts.split('+').map(str::trim).collect();
    let known: Vec<&str> = PARTS.iter().copied().filter(|p| said.contains(p)).collect();
    let mut out: Vec<&str> = if known.len() == PARTS.len() { Vec::new() } else { known };
    if said.contains(HIDE_NUMBERS) {
        out.push(HIDE_NUMBERS);
    }
    out.join("+")
}

/// What the page is made from.
pub struct Sources<'a> {
    pub loaded: &'a Loaded,
    /// Every tie Sioul knows (`ties::Built::world`).
    pub world: &'a links::World<'a>,
    pub letters: &'a [Letter],
    pub contracts: &'a [Contract],
    pub plan: Option<&'a Plan>,
    /// Unix seconds.
    pub now: i64,
    /// Whether who asks may see a thing, by its address: an agent is not told what is kept from it.
    pub allowed: &'a dyn Fn(&str) -> bool,
}

/// The page's parts for `project`. `helper`, the card it is for ("" for none): not listed among the people.
pub fn gather(project: &Project, helper: &str, from: &Sources, tr: &Translator) -> Dossier {
    let Sources { loaded, now, allowed, .. } = *from;
    let zone = crate::zone::current();
    let day_of = |when: i64| Timestamp::from_second(when).map_or_else(|_| crate::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let today = day_of(now);
    let tied: Vec<links::Related> = from.world.related(&links::project_uri(&project.id)).into_iter().filter(|r| allowed(&r.uri)).collect();
    let is_tied = |uri: &str| tied.iter().any(|r| r.uri == uri);
    let tasks: Vec<&Task> = loaded.tasks.iter().filter(|t| (t.projects.iter().any(|p| p == &project.id) || is_tied(&links::task_uri(&t.uid))) && allowed(&links::task_uri(&t.uid))).collect();
    let letters: Vec<&Letter> = from.letters.iter().filter(|l| (l.project.trim() == project.id || is_tied(&links::letter_uri(&l.id)) || tasks.iter().any(|t| l.task == t.uid)) && allowed(&links::letter_uri(&l.id)) && !is_page(l)).collect();
    let contracts: Vec<&Contract> = from.contracts.iter().filter(|c| is_tied(&links::contract_uri(&c.id)) && allowed(&links::contract_uri(&c.id))).collect();
    let steps = steps(&tasks, from.plan, &loaded.contacts, allowed, tr);
    Dossier {
        project: project.id.clone(),
        title: project.title.trim().to_string(),
        outcome: project.outcome.clone().unwrap_or_default(),
        stands: stands(&projectview::standing(loaded, project, &tied, from.plan, now, tr), allowed, tr),
        dates: dates(project, &tasks, &letters, loaded, &is_tied, (now, today), &day_of, allowed, tr),
        steps: Lines::cut(steps, MOST_STEPS),
        done: {
            let mut done: Vec<&&Task> = tasks.iter().filter(|t| t.status == Status::Completed).collect();
            done.sort_by_key(|t| std::cmp::Reverse(t.completed));
            Lines { lines: done.into_iter().take(MOST_DONE).map(|t| Line { words: t.title.clone(), uri: links::task_uri(&t.uid) }).collect(), more: false }
        },
        people: people(project, &tasks, helper, loaded, allowed, tr),
        references: references(&letters, &contracts, tr),
        papers: Lines::cut(projectview::papers_of(&tied, tr).into_iter().filter(|p| !from.letters.iter().any(|l| links::letter_uri(&l.id) == p.uri && is_page(l))).map(|p| Line { words: joined([p.title, p.detail, p.date]), uri: p.uri }).collect(), MOST_PAPERS),
    }
}

/// Whether a letter is itself such a page.
pub fn is_page(letter: &Letter) -> bool {
    letter.extra.iter().any(|(key, _)| key == KEY)
}

/// Words side by side, the empty ones left out.
fn joined<const N: usize>(words: [String; N]) -> String {
    words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn said(tr: &Translator, id: &str, what: &str) -> String {
    let mut args = crate::i18n::args();
    args.set("what", what);
    tr.text(id, Some(&args))
}

/// The next step, what it waits for, the next date.
fn stands(standing: &projectview::Standing, allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Lines {
    let shown = |named: &Named| (named.uri.is_empty() || allowed(&named.uri)) && (named.about.is_empty() || allowed(&named.about));
    let line = |id: &str, named: &Option<Named>, words: fn(&Named) -> String| named.as_ref().filter(|n| shown(n)).map(|n| Line { words: said(tr, id, &words(n)), uri: n.uri.clone() });
    let lines = [
        line("dossier-next", &standing.next, |n| n.title.clone()),
        line("dossier-waits", &standing.blocker, |n| joined([n.title.clone(), n.detail.clone()])),
        line("dossier-date", &standing.next_date, |n| joined([n.date.clone(), n.title.clone()])),
    ];
    Lines { lines: lines.into_iter().flatten().collect(), more: false }
}

/// The dates asked of its open tasks, a passed one as its date alone; its events to come; the dates its letters ask.
#[allow(clippy::too_many_arguments)]
fn dates(project: &Project, tasks: &[&Task], letters: &[&Letter], loaded: &Loaded, is_tied: &dyn Fn(&str) -> bool, (now, today): (i64, Date), day_of: &dyn Fn(i64) -> Date, allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Lines {
    let mut out: Vec<(Date, Line)> = Vec::new();
    let mut asked: BTreeSet<&str> = BTreeSet::new();
    for task in tasks.iter().filter(|t| t.status.is_open()) {
        if let Some(due) = task.due_date() {
            asked.insert(&task.uid);
            out.push((due, Line { words: joined([task.title.clone(), said(tr, "dossier-asked-for", &tr.day_in(due, today))]), uri: links::task_uri(&task.uid) }));
        }
    }
    for event in loaded.events.iter().filter(|e| !e.cancelled && e.start > now && (e.projects.iter().any(|p| p == &project.id) || is_tied(&links::event_uri(&e.uid))) && allowed(&links::event_uri(&e.uid))) {
        let day = day_of(event.start);
        let hour = if event.all_day { String::new() } else { Timestamp::from_second(event.start).map(|t| t.to_zoned(crate::zone::current()).strftime("%H:%M").to_string()).unwrap_or_default() };
        // A place whose card is kept from who asks: its words name that card.
        let place = if card_allowed(&loaded.contacts, &event.place_card, allowed) { event.location.as_str() } else { "" };
        out.push((day, Line { words: joined([event.summary.clone(), tr.day_in(day, today), hour, place.lines().collect::<Vec<_>>().join(", ")]), uri: links::event_uri(&event.uid) }));
    }
    // What a letter asks, unless its own task says the date already.
    for letter in letters.iter().filter(|l| !asked.contains(l.task.as_str())) {
        if let Some(day) = letter.reading.deadline.filter(|d| *d >= today) {
            out.push((day, Line { words: joined([letter.reading.sender.clone(), letter.reading.why.clone(), said(tr, "dossier-asked-for", &tr.day_in(day, today))]), uri: links::letter_uri(&letter.id) }));
        }
    }
    out.sort_by_key(|(day, _)| *day);
    Lines::cut(out.into_iter().map(|(_, line)| line).collect(), MOST_DATES)
}

/// Its open tasks in the plan's order, each with its kind and who takes it, but one whose card is kept from who asks.
fn steps(tasks: &[&Task], plan: Option<&Plan>, cards: &[Contact], allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Vec<Line> {
    let place = |uid: &str| plan.and_then(|p| p.order.iter().position(|o| o == uid)).unwrap_or(usize::MAX);
    let mut open: Vec<&&Task> = tasks.iter().filter(|t| t.status.is_open()).collect();
    open.sort_by_key(|t| place(&t.uid));
    let line = |t: &&Task| {
        let kind = if t.kind.is_empty() || !crate::tasks::KINDS.contains(&t.kind.as_str()) { String::new() } else { tr.text(&format!("task-kind-{}", t.kind), None) };
        let who = t.assigned_to.iter().filter(|a| card_allowed(cards, &a.contact, allowed)).map(|a| if a.name.trim().is_empty() { a.address.trim() } else { a.name.trim() }).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
        Line { words: joined([t.title.clone(), kind, who]), uri: links::task_uri(&t.uid) }
    };
    open.into_iter().map(line).collect()
}

/// Whether who asks may see the card an address names, here or not; an address that names none hides nothing.
fn card_allowed(cards: &[Contact], uri: &str, allowed: &dyn Fn(&str) -> bool) -> bool {
    let address = contacts::card_named(cards, uri).map(|c| links::contact_uri(&c.uid)).or_else(|| crate::clients::ties::card_of_address(uri).map(|uid| links::contact_uri(&uid)));
    address.is_none_or(|address| allowed(&address))
}

/// The cards its tasks and its client name, each on one line: how to reach them.
fn people(project: &Project, tasks: &[&Task], helper: &str, loaded: &Loaded, allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Lines {
    let mut out: Vec<Line> = Vec::new();
    let mut seen: BTreeSet<String> = contacts::card_key(helper).into_iter().map(|k| k.to_string()).collect();
    let named = tasks.iter().filter(|t| t.status.is_open()).flat_map(|t| &t.contacts).map(|c| (c.name.as_str(), c.uri.as_str())).chain(project.client.iter().map(|c| if c.starts_with("sioul:") { ("", c.as_str()) } else { (c.as_str(), "") }));
    for (name, uri) in named {
        let card = contacts::card_named(&loaded.contacts, uri);
        // One whose card is kept from who asks is left out whole, the name beside its address too.
        if !card_allowed(&loaded.contacts, uri, allowed) {
            continue;
        }
        let key = contacts::card_key(uri).map_or_else(|| name.trim().to_lowercase(), |k| k.to_string());
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        let words = card.map_or_else(|| name.trim().to_string(), |card| reach(card, tr));
        if !words.is_empty() {
            out.push(Line { words, uri: card.map(|c| links::contact_uri(&c.uid)).unwrap_or_default() });
        }
    }
    Lines::cut(out, MOST_PEOPLE)
}

/// A card on one line: its name, its organisation, its phone, its address by mail and by post, its hours.
fn reach(card: &Contact, tr: &Translator) -> String {
    let first = |list: &[contacts::Labeled]| list.iter().map(|l| l.value.trim()).find(|v| !v.is_empty()).unwrap_or_default().to_string();
    let org = if card.org.trim() == card.name.trim() { String::new() } else { card.org.clone() };
    let hours = card.hours.followed(false).map(|(hours, _)| crate::opening::short_form(&hours.read().windows, tr)).unwrap_or_default();
    joined([card.name.clone(), org, first(&card.phones), first(&card.emails), first(&card.addresses).lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", "), hours])
}

/// The references its contracts and its letters keep, each once, the newest letter first.
fn references(letters: &[&Letter], contracts: &[&Contract], tr: &Translator) -> Lines {
    let mut letters = letters.to_vec();
    letters.sort_by_key(|l| std::cmp::Reverse(l.received));
    let of_contracts = contracts.iter().map(|c| (if c.party.trim().is_empty() { c.title.trim() } else { c.party.trim() }, c.reference.trim(), links::contract_uri(&c.id)));
    let of_letters = letters.iter().map(|l| (l.reading.sender.trim(), l.reading.reference.trim(), links::letter_uri(&l.id)));
    let mut seen = BTreeSet::new();
    let lines = of_contracts.chain(of_letters).filter(|(_, reference, _)| !reference.is_empty() && seen.insert(reference.to_lowercase())).map(|(who, reference, uri)| Line { words: joined([who.to_string(), said(tr, "dossier-reference", reference)]), uri });
    Lines::cut(lines.collect(), MOST_REFERENCES)
}

/// The page's body. `marks`: Markdown, for the letter; without, the same words
/// as plain text, for a message. `to`, the helper's name.
pub fn body(dossier: &Dossier, asked: &Asked, to: &str, foot: &str, marks: bool, tr: &Translator) -> String {
    let typed = |words: &str| {
        let words = if asked.hides() { crate::masking::text(words) } else { words.to_string() };
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if marks { escaped(&words) } else { words }
    };
    let mut out: Vec<String> = Vec::new();
    let mut part = |heading: &str, lines: Vec<String>| {
        if lines.is_empty() {
            return;
        }
        let heading = tr.text(heading, None);
        out.push(if marks { format!("## {heading}\n\n{}", lines.join("\n")) } else { format!("{heading}\n{}", lines.join("\n")) });
    };
    let item = |words: String| if marks { format!("- {words}") } else { format!("• {words}") };
    let listed = |lines: &Lines, tail: &dyn Fn(&Line) -> String| {
        let mut out: Vec<String> = lines.lines.iter().map(|l| item(typed(&joined([l.words.clone(), tail(l)])))).collect();
        if lines.more {
            out.push(item(tr.text("dossier-others", None)));
        }
        out
    };
    let none = |_: &Line| String::new();
    if !asked.ask.trim().is_empty() {
        part("dossier-ask", vec![typed(&asked.ask)]);
    }
    if asked.prints("outcome") && !dossier.outcome.trim().is_empty() {
        part("dossier-outcome", vec![typed(&dossier.outcome)]);
    }
    if asked.prints("stands") {
        part("dossier-stands", listed(&dossier.stands, &none));
    }
    if asked.prints("dates") {
        part("dossier-dates", listed(&dossier.dates, &none));
    }
    if asked.prints("steps") {
        // One handed over names whom it goes to, unless the task says so already.
        let taken = |l: &Line| if !to.trim().is_empty() && asked.handed.iter().any(|uid| links::task_uri(uid) == l.uri) && !l.words.ends_with(to.trim()) { to.trim().to_string() } else { String::new() };
        part("dossier-steps", listed(&dossier.steps, &taken));
        part("dossier-done", listed(&dossier.done, &none));
    }
    if asked.prints("people") {
        part("dossier-people", listed(&dossier.people, &none).into_iter().chain(listed(&dossier.references, &none)).collect());
    }
    if asked.prints("papers") {
        let going = |l: &Line| if asked.going.contains(&l.uri) { tr.text("dossier-enclosed", None) } else { String::new() };
        part("dossier-papers", listed(&dossier.papers, &going));
    }
    if !foot.trim().is_empty() {
        out.push(typed(foot));
    }
    if !to.trim().is_empty() {
        out.insert(0, typed(&said(tr, "dossier-for", to.trim())));
    }
    out.join("\n\n")
}

/// Words typed in a letter's Markdown: printed as they are, no mark nor place to fill read in them.
fn escaped(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for (i, c) in words.char_indices() {
        // A line that would open a list, a heading or a quotation.
        let opens = i == 0 && matches!(c, '-' | '+' | '#' | '>');
        if opens || matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '{' | '|' | '~' | '&') {
            out.push('\\');
        }
        // "1. " at the head of the line.
        if matches!(c, '.' | ')') && i > 0 && words[..i].chars().all(|d| d.is_ascii_digit()) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The page's header: a written letter of the shape `page`, for `to`, saying the project it was made from.
pub fn header(dossier: &Dossier, to: Recipient, language: &str) -> Header {
    let mut header = Header { shape: letter::PAGE.into(), language: language.to_string(), subject: dossier.title.replace('{', "\\{"), to: vec![to], font_size: Some(10.0), ..Header::default() };
    header.from.person = "me".into();
    header.from.place = "home".into();
    header.extra.push((KEY.into(), format!("{KEY}: {}", serde_json::to_string(&dossier.project).unwrap_or_default())));
    header
}

/// The header with the size that keeps it on one page: ten points, else nine.
pub fn fitted(mut header: Header, body: &str, context: &letter::Context) -> Result<(Header, Rendered), Unread> {
    let made = letter::render(&letter::header::write(&header, body), context)?;
    if made.pages < 2 {
        return Ok((header, made));
    }
    header.font_size = Some(9.0);
    let smaller = letter::render(&letter::header::write(&header, body), context)?;
    Ok((header, smaller))
}

/// The page kept among the letters, a draft of the project, made for `helper`'s card: its letter, its
/// PDF and its words as plain text. `files`: what goes after its pages, each (name, bytes).
pub fn make(all: &mut crate::letters::Letters, dossier: &Dossier, asked: &Asked, helper: &Contact, files: &[(String, Vec<u8>)], context: &letter::Context, tr: &Translator) -> Result<(Letter, Rendered, String), String> {
    let name = first_name(helper);
    let foot = said(tr, "dossier-foot", &tr.day_in(context.today, crate::zone::now().date()));
    let words = body(dossier, asked, &name, &foot, true, tr);
    let to = Recipient { contact: links::contact_uri(&helper.uid), name: helper.name.trim().to_string(), ..Recipient::default() };
    let (head, _) = fitted(header(dossier, to, tr.language()), &words, context).map_err(|e| e.to_string())?;
    let (mut letter, mut made) = letter::written::create(all, head.clone(), &words, "", context)?;
    letter.project = dossier.project.clone();
    letter.extra.push((KEY.into(), serde_json::to_string(&dossier.project).unwrap_or_default()));
    all.put(letter.clone());
    if !files.is_empty() {
        let source = letter::written::source_path(all, &letter).ok_or("no source")?;
        let mut head = Header { id: letter.id.clone(), ..head };
        for (name, bytes) in files {
            letter::written::attach(&source, &mut head, bytes, name, Default::default())?;
        }
        (letter, made) = letter::written::save(all, &letter.id, &head, &words, context)?;
    }
    Ok((letter, made, body(dossier, asked, &name, &foot, false, tr)))
}

/// The helper as the page names them: the first name a card gives, else its whole name.
pub fn first_name(card: &Contact) -> String {
    let given = card.given.trim();
    if given.is_empty() { card.name.trim().to_string() } else { given.to_string() }
}

/// The kinds of thing that can go with the page: those with a file.
pub fn can_go(uri: &str) -> bool {
    matches!(links::kind_of(uri), Kind::Letter | Kind::Paper)
}

#[cfg(test)]
#[path = "dossier_tests.rs"]
mod tests;
