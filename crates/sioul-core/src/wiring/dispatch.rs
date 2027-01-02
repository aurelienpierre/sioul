// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The rules manager (docs/rules.md, "One interface for every type"): it
//! receives a signal (an event of one object: a message arrived, a task
//! done, a note changed), finds the rules hooked on that type and event whose
//! conditions hold, and calls their actions' callbacks, each as its
//! declaration says (`declare::ActionDecl::run`), once across every device,
//! under the engine's guards, each result recorded for Undo
//! (`declare::ActionDecl::back`). A rule never acts on its own results, and
//! a chain stops at `declare::CHAIN` steps. There is no type's special case
//! here: a type brings its declaration, its reader and its callbacks.
//!
//! Who raises the signals: mail at its fetch (`arrival`, `Engine::on_arrival`),
//! what you keep at each pass after its writers or the sync raised its type
//! (`signals`, `Engine::on_items`); calls on the phone that had them
//! (`wiring::call`).

use crate::agentwrites::{FileChange, Said};
use crate::i18n::Translator;
use crate::links::{self, Edge, LocalLinks};
use crate::notice::Notice;
use crate::storage::Places;
use crate::topics::labels;
use crate::vdir::Collection;
use crate::wiring::acts::{self, Act};
use crate::wiring::declare;
use crate::wiring::engine::{self, Engine, Outcome, Place, Refused, Would};
use crate::wiring::message::{self, Seen};
use crate::wiring::objects::{self, Item};
use crate::wiring::store::{Param, Rule, When};
use crate::wiring::words;

#[allow(unused_imports)]
use crate::files::Probe as _;

/// How a pass runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// What just happened (mail just fetched, what you keep as it is now):
    /// what came before a rule, or more than a week ago, is left alone.
    Arrival,
    /// A pending act tried again: as on arrival, its object found again.
    Retry,
    /// "Also for the messages already here", asked for one rule.
    Asked,
    /// What a rule would do: nothing written.
    Preview,
}

/// The object an event happened to, as its type reads it.
pub enum Subject<'s> {
    /// A message, as the Porch judged it (`message::Seen`).
    Message(Seen<'s>),
    /// A task, an appointment, a note, a card (`objects::Item`).
    Item(&'s Item),
}

impl Subject<'_> {
    /// Its type's id.
    pub fn kind(&self) -> &'static str {
        match self {
            Subject::Message(_) => "message",
            Subject::Item(item) => item.kind,
        }
    }

    /// The message, when it is one.
    pub fn seen(&self) -> Option<&Seen<'_>> {
        match self {
            Subject::Message(seen) => Some(seen),
            Subject::Item(_) => None,
        }
    }

    /// The object of another type, when it is one.
    pub fn item(&self) -> Option<&Item> {
        match self {
            Subject::Message(_) => None,
            Subject::Item(item) => Some(item),
        }
    }

    /// Its projects.
    pub fn projects(&self) -> &[String] {
        match self {
            Subject::Message(seen) => &seen.projects,
            Subject::Item(item) => &item.projects,
        }
    }

    /// Whether it shows a rule's conditions, read as its type reads them.
    pub fn holds(&self, when: &When) -> bool {
        match self {
            Subject::Message(seen) => message::holds(when, seen),
            Subject::Item(item) => objects::holds(when, item),
        }
    }

    /// Its title as a rule may copy it into what it makes or tells: the
    /// numbers a mask hides hidden; none for a message holding a code (a
    /// sign-in link, a reset…).
    pub fn shown_title(&self) -> Option<String> {
        match self {
            Subject::Message(seen) => {
                let coded = seen.kinds.iter().any(|k| matches!(*k, "code" | "password" | "password-reset" | "sign-in-link" | "confirmation"));
                (!coded).then(|| crate::masking::text(seen.card().subject.trim()))
            }
            Subject::Item(item) => Some(crate::masking::text(item.title.trim())),
        }
    }

    /// A field's words, for a parameter taken from it ("its title", "its project").
    pub fn field(&self, id: &str) -> Vec<String> {
        match (self, id) {
            (Subject::Message(_), "subject") => self.shown_title().into_iter().collect(),
            (Subject::Message(seen), "project") => seen.projects.clone(),
            (Subject::Message(seen), "card") => seen.cards.clone(),
            (Subject::Message(seen), "amount") => seen.amount.clone().into_iter().collect(),
            (Subject::Message(_), _) => Vec::new(),
            (Subject::Item(_), "title" | "name") => self.shown_title().into_iter().collect(),
            (Subject::Item(item), "project") => item.projects.clone(),
            (Subject::Item(item), "contact") => item.contacts.clone(),
            (Subject::Item(item), _) => item.field(id).to_vec(),
        }
    }
}

/// An event of one object, as the rules manager receives it.
#[derive(Debug, Clone)]
pub struct Signal {
    /// Its type's id.
    pub kind: &'static str,
    /// Its event's id.
    pub event: &'static str,
    /// The object it is, by address (a moment's own: `objects::moment_object`).
    pub object: String,
    /// When it happened, Unix seconds (a message's arrival, a task's completion…).
    pub at: Option<i64>,
    /// Only this action may follow it (a delivery report the Porch holds: said on the message you sent alone).
    pub only: Option<(&'static str, &'static str)>,
}

/// One callback's call: the rule, the object, what it is to record.
pub struct Call<'c, 's> {
    pub rule: &'c Rule,
    pub subject: &'c Subject<'s>,
    /// Its event's id.
    pub event: &'c str,
    /// The act it records, filled by the callback (its name, its result).
    pub base: Act,
    /// When the event happened, Unix seconds: what the callback stamps what it makes with, the same on every device.
    pub at: Option<i64>,
    pub mode: Mode,
    pub work: &'c mut Work,
    pub tr: &'c Translator,
}

/// What one act would write.
#[derive(Debug, Clone, Default)]
pub struct Doing {
    pub act: Act,
    pub files: Vec<FileChange>,
    pub notice: Option<Notice>,
    pub ties: Vec<Edge>,
    pub topic: Option<labels::Act>,
    /// The titles of what it acted on, by address, for its line's words
    /// (`words::act_line`'s `Result`): a task a turn skipped reached.
    pub named: Vec<(String, String)>,
}

/// What a pass gathers before writing.
pub struct Work {
    pub ties: LocalLinks,
    pub new_ties: Vec<Edge>,
    pub topics: Option<labels::Said>,
    pub topic_lines: Vec<labels::Act>,
    pub records: Vec<Act>,
    pub problems: Vec<String>,
    /// Digests of the papers' files kept here, by paper id, read when first asked.
    pub papers: Option<Vec<(String, u64, std::path::PathBuf)>>,
    pub taken_out: Vec<String>,
    /// A timer stopped with the task a rule closed (`Outcome::timer_stopped`).
    pub timer_stopped: bool,
    /// What a task closed by a rule could not do after it (`Outcome::unfinished`).
    pub unfinished: Vec<String>,
    /// The mail index of each account, built when an action first needs it there (a code to join, a message sent).
    pub index: std::collections::BTreeMap<String, crate::mailindex::MailIndex>,
    /// What the external invoices are tied in (clients, cards, projects, appointments), read when a preset first needs it.
    pub external: Option<crate::invoice::external::ties::World>,
}

impl Work {
    /// Nothing gathered yet, the ties as `place` has them.
    pub fn new(place: &Place) -> Work {
        Work { ties: LocalLinks::load(&place.ties), new_ties: Vec::new(), topics: None, topic_lines: Vec::new(), records: Vec::new(), problems: Vec::new(), papers: None, taken_out: Vec::new(), timer_stopped: false, unfinished: Vec::new(), index: Default::default(), external: None }
    }

    /// Whether `object` and `other` are tied, either way, with `how` when said.
    pub fn tied(&self, object: &str, other: &str, how: Option<&str>) -> bool {
        self.ties.links.iter().chain(&self.new_ties).any(|e| how.is_none_or(|h| e.how == h) && ((e.from == object && e.to == other) || (e.to == object && e.from == other)))
    }

    /// What `object` is tied to, of `kind`, either way.
    pub fn tied_of(&self, object: &str, kind: links::Kind) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in self.ties.links.iter().chain(&self.new_ties) {
            let other = if e.from == object {
                &e.to
            } else if e.to == object {
                &e.from
            } else {
                continue;
            };
            if links::kind_of(other) == kind && !out.contains(other) {
                out.push(other.clone());
            }
        }
        out
    }
}

/// A preview's line before its words.
type WouldRow = (String, String, String, String, i64, Act, bool, Option<&'static str>);

/// One pass: what it gathers, what it did, what it would do.
pub struct Pass {
    pub work: Work,
    pub out: Outcome,
    pub done: Vec<(Act, Vec<FileChange>)>,
    pub would: Vec<WouldRow>,
    /// The objects' titles the acts' words name them by.
    pub subjects: Vec<(String, String)>,
}

impl Pass {
    pub fn new(place: &Place) -> Pass {
        Pass { work: Work::new(place), out: Outcome::default(), done: Vec::new(), would: Vec::new(), subjects: Vec::new() }
    }
}

/// The object a rule's act on a signal is recorded under (`Acts::touched`,
/// its pending line): the signal's own, once per object; for a rule that
/// acts each time its event happens again (`declare::each_time`), the
/// moment's own with when it happened, `<object>-at-<at>` (a move keeps its
/// new start: `sioul:event/<uid>#moved-<start>-at-<at>`), or
/// `<object>#<event>-at-<at>` for an object named by its address alone (a
/// task done), so that a second real change is acted on too and every device
/// names it alike (review of bindings-1, H2). A pending line tried again
/// carries that name already (`objects::at_of`).
pub fn once_object(rule: &Rule, event: &str, object: &str, at: Option<i64>) -> String {
    if !declare::each_time(&rule.when.kind, &rule.when.event, &rule.then.kind, &rule.then.action, rule.then.with.contains_key("day")) || objects::at_of(object).is_some() {
        return object.to_string();
    }
    let at = at.unwrap_or(0);
    if objects::base_of(object) == object { format!("{object}#{event}-at-{at}") } else { format!("{object}-at-{at}") }
}

/// The refusals that pass by themselves or by a setting changed: tried again
/// for a week. The others are final: your own word, a message without an
/// identifier, what the rule made itself, a chain at its end, a file refused.
pub fn retried(why: &str) -> bool {
    !matches!(
        why,
        "rules-refused-your-word"
            | "rules-refused-no-id"
            | "rules-refused-own"
            | "rules-refused-chain"
            | "rules-refused-infected"
            | "rules-refused-infected-file"
            | "rules-refused-no-file"
            | "rules-refused-code-told"
            | "rules-refused-no-attachment"
            | "rules-refused-too-large"
            | "rules-refused-no-letter"
            | "rules-refused-hours-none"
            | "rules-refused-hours-several"
            | "rules-refused-no-commune"
            | "rules-refused-has-card"
            | "rules-refused-not-office"
    )
}

/// The refusals the status line never says (phase 16, decided 15 December
/// 2026: a lookup's failure is quiet): a question waiting for the State's
/// directory, nothing found, several found (the card offers the choice
/// quietly), no commune to ask for, a card there already. The rule's
/// history still holds them.
pub fn quiet(why: &str) -> bool {
    matches!(why, "rules-refused-hours-asking" | "rules-refused-hours-none" | "rules-refused-hours-several" | "rules-refused-no-commune" | "rules-refused-has-card" | "rules-refused-not-office" | "rules-refused-nothing-points")
}

impl Engine<'_> {
    /// Whether an AI agent's rule may act on this subject (review of the
    /// branch mcp-fix, 8 December 2026). Its own scope (`Rule::agent_scope`)
    /// is not enough: "project is X" holds for a thing in X and in a project
    /// closed to agents too. As agents' consent reads a thing
    /// (`consent::Consent::allows`): every project it is in open to agents,
    /// never the mail of an account kept from agents, a health errand Sioul
    /// made (`Item::errand`, its own mark) only while the person's own health
    /// is open to agents (`Rules::own_health_to_agents`): a task's categories
    /// and title never make it one (12 December 2026).
    pub fn agent_reaches(&self, subject: &Subject) -> bool {
        let projects = subject.projects();
        if projects.is_empty() || projects.iter().any(|p| !self.rules.open_to_agents.contains(p.trim())) {
            return false;
        }
        match subject {
            Subject::Message(seen) => {
                let card = seen.card();
                !crate::consent::kept_accounts(&self.config).iter().any(|(id, folder)| card.account.as_deref() == Some(id.as_str()) || card.path.as_ref().is_some_and(|p| p.starts_with(folder)))
            }
            Subject::Item(item) => !item.errand || self.rules.own_health_to_agents,
        }
    }

    /// The rules hooked on a signal, before its object is read: those about
    /// its type and event (and the one action it lets follow), its moment
    /// after the rule's `since` and within the week on arrival (any time
    /// while it lasts, `declare::LASTING`), not done
    /// already on that object; each with what it does in short (`engine::same`)
    /// and whether it acted on it before (a preview says so).
    pub fn hooked<'r>(&self, signal: &Signal, rules: &[(&'r Rule, String)], mode: Mode, work: &Work) -> Vec<(&'r Rule, String, bool)> {
        let now = self.now.timestamp().as_second();
        let mut out = Vec::new();
        for (rule, same) in rules {
            if rule.when.kind != signal.kind || rule.when.event != signal.event {
                continue;
            }
            if signal.only.is_some_and(|(kind, action)| rule.then.kind != kind || rule.then.action != action) {
                continue;
            }
            // A moment that lasts (`declare::LASTING`) is raised only while its window is open: no week's bound.
            let lasts = declare::lasting(signal.kind, signal.event);
            if mode == Mode::Arrival && signal.at.is_none_or(|at| at < rule.since || (!lasts && at < now - engine::NEWEST)) {
                continue;
            }
            let object = once_object(rule, signal.event, &signal.object, signal.at);
            let before = self.acts.touched(&rule.id, &object) || work.records.iter().any(|a| a.rule == rule.id && a.object == object && a.pending.is_empty());
            if before && mode != Mode::Preview {
                continue;
            }
            if mode == Mode::Asked && self.acts.same_done(&object, same) {
                continue;
            }
            out.push((*rule, same.clone(), before));
        }
        out
    }

    /// The rules hooked on a signal (`hooked`), on its object: each whose
    /// conditions hold calls its action's callback, under the guards (never
    /// on what the rule made itself, a chain stopping at `declare::CHAIN`,
    /// never what sends, deletes, pays, or writes a setting or health), its
    /// result gathered in `pass`, written by `finish`.
    pub fn dispatch(&self, signal: &Signal, subject: &Subject, hooked: &[(&Rule, String, bool)], mode: Mode, pass: &mut Pass, tr: &Translator) {
        let base_object = objects::base_of(&signal.object).to_string();
        for (rule, same, before) in hooked {
            // A rule that only tells of a letter, a text or a site may have no condition (decision 6).
            let alone = rule.when.conditions.is_empty() && declare::tells_alone(&rule.when.kind, &rule.then.kind, &rule.then.action);
            if !alone && !subject.holds(&rule.when) {
                continue;
            }
            // Its act's own object: the signal's, or the moment's for a rule that acts each time (`once_object`).
            let object = once_object(rule, signal.event, &signal.object, signal.at);
            // An agent's rule acts only on what agents may see, whatever its conditions say; one a
            // form of Sioul's made acts on its own agenda alone.
            // What says an appointment is a client's is never for an agent's rule.
            if rule.by_agent() && !rule.formed() && (signal.event == objects::SESSION || !self.agent_reaches(subject)) {
                continue;
            }
            if self.acts.made_by(&base_object, &rule.id) {
                // A pass over what you keep meets its own results each minute: nothing to say.
                if subject.item().is_none() {
                    pass.out.refused.push(Refused { rule: rule.id.clone(), object: object.clone(), why: "rules-refused-own", waits: false });
                }
                continue;
            }
            let depth = self.acts.depth_of(&base_object);
            if depth >= declare::CHAIN {
                pass.out.refused.push(Refused { rule: rule.id.clone(), object: object.clone(), why: "rules-refused-chain", waits: false });
                continue;
            }
            if pass.subjects.iter().all(|(a, _)| *a != object) {
                pass.subjects.push((object.clone(), subject.shown_title().unwrap_or_default()));
            }
            let base = Act { at: self.now.timestamp().as_millisecond(), rule: rule.id.clone(), object: object.clone(), depth: depth + 1, same: same.clone(), ..Act::default() };
            let mut call = Call { rule, subject, event: signal.event, base: base.clone(), at: signal.at, mode, work: &mut pass.work, tr };
            let (said_subject, said_from) = match subject {
                Subject::Message(seen) => (seen.card().subject.clone(), seen.card().from_name.clone().or_else(|| seen.card().from_address.clone()).unwrap_or_default()),
                Subject::Item(item) => (item.title.clone(), String::new()),
            };
            match self.call(&mut call) {
                Ok(doings) => {
                    for doing in doings {
                        for (address, title) in &doing.named {
                            if pass.subjects.iter().all(|(a, _)| a != address) {
                                pass.subjects.push((address.clone(), title.clone()));
                            }
                        }
                        if mode == Mode::Preview {
                            pass.would.push((rule.id.clone(), object.clone(), said_subject.clone(), said_from.clone(), signal.at.unwrap_or(0), doing.act, *before, None));
                            continue;
                        }
                        let fresh: Vec<Edge> = doing.ties.iter().filter(|e| !pass.work.ties.links.contains(e) && !pass.work.new_ties.contains(e)).cloned().collect();
                        pass.work.new_ties.extend(fresh);
                        if let Some(line) = doing.topic {
                            pass.work.topic_lines.push(line);
                        }
                        if let Some(notice) = doing.notice {
                            pass.out.notices.push(notice);
                        }
                        pass.work.records.push(doing.act.clone());
                        pass.done.push((doing.act, doing.files));
                    }
                }
                Err(why) if mode == Mode::Preview => {
                    let act = Act { act: rule.then.action.clone(), ..base };
                    pass.would.push((rule.id.clone(), object.clone(), said_subject, said_from, signal.at.unwrap_or(0), act, *before, Some(why)));
                }
                Err(why) => {
                    let waits = retried(why);
                    // Said once: a pending line waits for the pair, tried again at each pass for a week.
                    if waits && !self.acts.is_pending(&rule.id, &object) && !pass.work.records.iter().any(|a| a.rule == rule.id && a.object == object) {
                        pass.work.records.push(Act { act: rule.then.action.clone(), pending: why.to_string(), ..base });
                    }
                    pass.out.refused.push(Refused { rule: rule.id.clone(), object: object.clone(), why, waits });
                }
            }
        }
    }

    /// One action's callback, as its declaration says: refused when it writes
    /// what no rule may, comes in a later phase, or has no callback.
    fn call(&self, call: &mut Call) -> Result<Vec<Doing>, &'static str> {
        let kind = declare::of(&call.rule.then.kind).ok_or("rules-problem-no-action")?;
        let action = kind.action(&call.rule.then.action).ok_or("rules-problem-no-action")?;
        if let Some(why) = declare::forbidden(action.writes) {
            return Err(why);
        }
        if !declare::available(action.phase) || !declare::by_engine(kind.id, action.id) {
            return Err("rules-problem-coming");
        }
        // Done on the server as mail arrives (`fetch`): a preview says what it would do, nothing else runs it here.
        if declare::at_fetch(kind.id, action.id) {
            return self.at_fetch_preview(call);
        }
        let run = action.run.ok_or("rules-problem-coming")?;
        run(self, call)
    }

    /// What a rule that acts on the server would do to a message, for a
    /// preview: the trash and a reply refused as the fetch refuses them
    /// (`fetch::reply_refused`). Anything but a preview is refused: the fetch
    /// alone does it, on mail as it arrives ("also for the last 30 days" too).
    fn at_fetch_preview(&self, call: &mut Call) -> Result<Vec<Doing>, &'static str> {
        if call.mode != Mode::Preview {
            return Err("rules-refused-at-fetch");
        }
        let seen = call.subject.seen().ok_or("rules-problem-pair")?;
        let action = call.rule.then.action.as_str();
        let result = match action {
            "trash" if engine::held(seen.judged) => return Err("rules-refused-held"),
            "auto-reply" => {
                let now_ms = self.now.timestamp().as_millisecond();
                let written_to = seen.judged.card.account.as_deref().and_then(|a| self.config.account(a)).and_then(|a| a.address.clone()).unwrap_or_default();
                let to = crate::wiring::fetch::reply_refused(seen.judged, seen, &self.own, &written_to, &self.acts, crate::wiring::fetch::days_of(call.rule), now_ms)?;
                crate::wiring::fetch::sender_key(&to)
            }
            "move-to-folder" => format!("folder:{}", call.rule.then.with.get("folder").and_then(Param::text).unwrap_or_default()),
            "trash" => "trash".to_string(),
            _ => String::new(),
        };
        Ok(vec![Doing { act: Act { act: crate::wiring::fetch::act_name(action), result, wrote: true, ..call.base.clone() }, ..Doing::default() }])
    }

    /// What a pass gathered, written once: the ties and the topics' words
    /// (the acts whose writing failed are not recorded, and will be done
    /// again), the record of acts; each act done said in words, with its
    /// Undo; a preview's lines in words.
    pub fn finish(&self, mut pass: Pass, mode: Mode, tr: &Translator) -> (Outcome, Vec<Would>) {
        let names = self.names(&pass.subjects);
        if mode == Mode::Preview {
            let would = pass
                .would
                .into_iter()
                .map(|(rule, object, subject, from, arrived, act, done_already, refused)| Would { line: words::act_line(&act, &names, tr), rule, object, subject, from, arrived, act, done_already, refused })
                .collect();
            return (pass.out, would);
        }
        let work = &mut pass.work;
        if !work.new_ties.is_empty()
            && let Err(e) = LocalLinks::add_all(&self.place.ties, &work.new_ties)
        {
            work.problems.push(e);
            let tie_acts = |a: &Act| declare::recording(&a.act).is_some_and(|d| d.writes == declare::Writes::Tie);
            work.records.retain(|a| !tie_acts(a) || !a.pending.is_empty());
            pass.done.retain(|(a, _)| !tie_acts(a));
        }
        if !work.topic_lines.is_empty()
            && let Err(e) = labels::append(&labels::own_log(&self.place.topics, &self.place.device), &work.topic_lines)
        {
            work.problems.push(e);
            work.records.retain(|a| a.act != "topic" || !a.pending.is_empty());
            pass.done.retain(|(a, _)| a.act != "topic");
        }
        if let Err(e) = acts::append(&self.place.log(), &work.records) {
            work.problems.push(e);
        }
        let at = self.now.timestamp().as_millisecond();
        pass.out.done = pass
            .done
            .into_iter()
            .filter(|(act, _)| !act.undone && act.pending.is_empty())
            .map(|(act, files)| {
                let line = words::act_line(&act, &names, tr);
                engine::Done { said: Said { at, line: line.clone(), files }, line, act }
            })
            .collect();
        pass.out.taken_out.extend(std::mem::take(&mut work.taken_out));
        pass.out.timer_stopped |= work.timer_stopped;
        pass.out.unfinished.extend(std::mem::take(&mut work.unfinished));
        pass.out.problems.extend(std::mem::take(&mut work.problems));
        (pass.out, Vec::new())
    }
}

// ---------------------------------------------------------------- callbacks of the first actions

/// The message a message's action needs: none for any other object.
fn message_of<'c>(call: &'c Call) -> Result<&'c Seen<'c>, &'static str> {
    call.subject.seen().ok_or("rules-problem-pair")
}

pub fn run_tie_to_project(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = message_of(c)?;
    e.tie(c.rule, seen, c.base.clone(), c.work)
}

pub fn run_give_topic(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = c.subject.seen().ok_or("rules-problem-pair")?;
    e.topic(c.rule, seen, c.base.clone(), c.at, c.work)
}

pub fn run_keep_attachments(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = c.subject.seen().ok_or("rules-problem-pair")?;
    e.papers(c.rule, seen, c.base.clone(), c.at, c.mode, c.work, c.tr)
}

pub fn run_tie_to_site(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = message_of(c)?;
    e.tie_to_site(seen, c.base.clone(), c.work)
}

pub fn run_join_code(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = c.subject.seen().ok_or("rules-problem-pair")?;
    e.join_code(seen, c.base.clone(), c.at, c.work)
}

pub fn run_tie_to_sent(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let seen = c.subject.seen().ok_or("rules-problem-pair")?;
    e.tie_to_sent(seen, c.base.clone(), c.work)
}

/// What a message asks of you (`asks`): its mark is the act, by what Sioul recognises in it.
pub fn run_mark_asks(_: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let what = super::asks::what(&message_of(c)?.kinds);
    Ok(vec![Doing { act: Act { act: super::asks::ACT.into(), result: what.into(), wrote: true, ..c.base.clone() }, ..Doing::default() }])
}

pub fn run_make_task(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    e.make_task(c)
}

pub fn run_tell(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    e.tell(c)
}

pub fn run_propose_times(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    e.propose_times(c)
}

pub fn run_mark_done(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    e.mark_done(c)
}

// ---------------------------------------------------------------- Undo

/// What an Undo needs on this device.
pub struct Undoing<'u> {
    pub place: &'u Place,
    pub places: Option<&'u Places>,
    /// A task list by "account/id"; every task list, to find a task moved.
    pub find_list: &'u dyn Fn(&str) -> Option<Collection>,
    pub all_lists: &'u dyn Fn() -> Vec<Collection>,
    pub now_ms: i64,
}

/// What one act wrote, put back while it is as the rule left it, by the
/// Undo its action declares (`declare::recording`). Whether it was put back,
/// or is gone already. An act no Undo is declared for (a rule's act on a
/// message's server, a sent reply, an act this Sioul does not know) is
/// refused (`rules-act-no-undo`): nothing is written, nothing said undone.
pub fn put_back(act: &Act, undoing: &Undoing) -> Result<bool, String> {
    // What a rule did on the server at a fetch (a reply sent, a message
    // moved) is not put back from here: nothing would happen on the server.
    if declare::at_fetch_act(&act.act) {
        return Err("rules-act-no-undo".into());
    }
    if act.act.is_empty() || (!act.wrote && !matches!(act.act.as_str(), "paper" | "paper-kept" | "joined")) {
        return Ok(true);
    }
    match declare::recording(&act.act) {
        Some(declared) => match declared.back {
            Some(back) => back(act, undoing),
            // Declared with nothing to put back (a notice told): nothing written to take back.
            None => Ok(true),
        },
        None => Err("rules-act-no-undo".into()),
    }
}

/// The object an act names, for its ties: a moment's object.
pub fn object_of(act: &Act) -> String {
    objects::base_of(&act.object).to_string()
}

/// A tie taken out of `links.toml`, both ways.
pub fn untie(place: &Place, keep: impl Fn(&Edge) -> bool) -> Result<bool, String> {
    LocalLinks::change(&place.ties, |local| {
        let before = local.links.len();
        local.links.retain(|e| keep(e));
        before != local.links.len()
    })
}

/// A task a rule made (from a model, a step): its file taken out while it is
/// as the rule left it (wherever it moved), with its tie "made from".
pub fn back_made_task(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let object = object_of(act);
    match engine::task_file(&uid, &act.list, u.find_list, u.all_lists) {
        None => Ok(true),
        Some(path) => {
            let as_left = crate::files::read(&path).is_ok_and(|bytes| engine::digest(&bytes) == act.digest);
            if as_left {
                crate::vdir::remove_item(&path)?;
                untie(u.place, |e| !(e.how == engine::MADE && e.from == act.result && e.to == object))?;
            }
            Ok(as_left)
        }
    }
}

/// A task a rule closed (after a call, a message sent, anything tied to it):
/// open again while it is as the rule left it. A call's `X-SIOUL-CALLED`
/// line stays: no call closes it again (`callback`). One that comes back had
/// its turn ended, not itself closed: its turn is open again as it was
/// (`kept::turn_back`), out of the record, and its steps are done again. An act
/// written by an older Sioul does not say what it was: not put back.
pub fn back_closed(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    match engine::task_file(&uid, &act.list, u.find_list, u.all_lists) {
        None => Ok(true),
        Some(path) => {
            let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let as_left = engine::digest(text.as_bytes()) == act.digest;
            if as_left {
                let zone = crate::zone::current();
                let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
                if crate::tasks::task_of_text(&text, &zone).is_some_and(|t| t.comes_back()) {
                    return super::kept::back_turn_ended(&uid, &path, &text, act, u, &now);
                }
                let open = crate::tasks::set_status(&text, crate::tasks::Status::NeedsAction, &zone, &now)?;
                crate::vdir::write_item(&path, &open)?;
            }
            Ok(as_left)
        }
    }
}

/// A message's mark (`asks`): nothing was written but the act, whose undone line takes it away.
pub fn back_mark(_: &Act, _: &Undoing) -> Result<bool, String> {
    Ok(true)
}

/// A call's time added to its person's task: no way back of its own (the task is yours to edit).
pub fn back_joined(_: &Act, _: &Undoing) -> Result<bool, String> {
    Ok(false)
}

/// A message tied to a project (the routes' tie, `how = "project"`), taken apart.
pub fn back_project_tie(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = object_of(act);
    untie(u.place, |e| !(e.how == "project" && ((e.from == object && e.to == act.result) || (e.to == object && e.from == act.result))))?;
    Ok(true)
}

/// A tie a rule made between a message and another thing (its site, its code, the message sent), taken apart.
pub fn back_message_tie(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = object_of(act);
    let how = match act.act.as_str() {
        "site" => engine::SITE_TIE,
        "code" => engine::CODE_TIE,
        _ => engine::BOUNCE_TIE,
    };
    untie(u.place, |e| !(e.how == how && e.from == object && e.to == act.result))?;
    Ok(true)
}

/// A topic's word on a message, taken back while it is still the rule's.
pub fn back_topic(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = object_of(act);
    let said = labels::Said::of(&labels::read_all_in(&u.place.topics));
    let id = crate::mailindex::bare_id(&crate::notes::decode(object.strip_prefix("mid:").unwrap_or(&object)));
    Ok(match said.message(&id) {
        Some(Some(topic)) if topic == act.result => {
            labels::append(&labels::own_log(&u.place.topics, &u.place.device), &[labels::Act::Message { at: u.now_ms / 1000, message_id: id, topic: None, forget: true }])?;
            true
        }
        // Taken back already, here or by another device.
        None => true,
        _ => false,
    })
}

/// A paper kept from a message: taken out with its file (neither when the
/// paper was filled in since, nor its file changed; the file kept when
/// another paper names it); found kept already, its tie alone.
pub fn back_paper(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = object_of(act);
    let id = links::id_of(&act.result);
    let tie = Edge { from: act.result.clone(), to: object.clone(), how: engine::MADE.into() };
    match u.places {
        Some(places) if act.wrote => {
            let wallet = crate::papers::Wallet::load_at(places)?;
            match wallet.get(&id).cloned() {
                None => Ok(true),
                Some(paper) => {
                    let file = wallet.file_path(&paper);
                    // Filled in since (its dates, a note, a renewal planned): yours now, it stays.
                    let filled = paper.issued.is_some() || paper.until.is_some() || !paper.notes.trim().is_empty() || !paper.renewal.is_empty();
                    let as_left = !filled && file.as_ref().is_none_or(|f| !f.present() || crate::files::read(f).is_ok_and(|bytes| engine::digest(&bytes) == act.digest));
                    if as_left {
                        let shared = wallet.papers.iter().any(|p| p.id != id && p.file == paper.file);
                        crate::papers::Wallet::change_at(places, |w| w.remove(&id))?;
                        if let Some(file) = file.filter(|f| f.present() && !shared) {
                            crate::files::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                        }
                        untie(u.place, |e| !(e.from == act.result || e.to == act.result))?;
                    }
                    Ok(as_left)
                }
            }
        }
        _ => {
            untie(u.place, |e| *e != tie)?;
            Ok(true)
        }
    }
}
