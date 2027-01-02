// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Settings, shown where they apply. Each page has its own few, behind one
//! small button, each with a sentence saying what it changes; there is no long
//! preferences window (docs/client.md, "Calm first"). What is set here is
//! written to the configuration file in place, its comments kept
//! (`config::set_value`), or to the senders' lists.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::{Config, SettingValue, WindowValue, set_value};
use crate::i18n::Translator;
use crate::porch::SenderList;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// How a setting is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// On or off.
    Bool,
    /// A whole number, between `min` and `max`.
    Int,
    /// A number with decimals, between `min` and `max` by `step`.
    Float,
    /// One of `choices`.
    Choice,
    /// Some of `choices`, each ticked or not: `value` lists those ticked.
    Picks,
    Text,
    /// Several lines.
    Long,
    /// A folder on disk.
    Folder,
    /// A font family.
    Font,
    /// A time zone, found by typing part of its name: `value` the one chosen,
    /// "" for this device's own, which the one line of `choices` names.
    Zone,
    /// Minutes for each weekday, Monday first.
    Week,
    /// Hours for each day of the week: on or off, from a start to an end.
    Windows,
    /// Days off: from a day to another.
    #[serde(rename = "timeoff")]
    TimeOff,
    /// Times for you (`for_you::ForYou`): each from an hour to an hour on
    /// the days ticked, with the person's words if they want, its notice
    /// before and at its opening, and what its words open.
    #[serde(rename = "foryou")]
    ForYou,
    /// Addresses and @domains, one per row.
    Senders,
    /// Words, one per row.
    Words,
    /// What a source is for: work, your admin, leisure, any of them together ("admin+leisure").
    Areas,
    /// A project's routes: domains, addresses, words in the subject or the text.
    Routes,
    /// Kinds of task: each renamed in place or taken away; new ones added.
    Kinds,
    /// Categories in use: each renamed or taken off every task that has it.
    Categories,
    /// The lists that hold only tasks, the window's own block in Tasks ⚙
    /// (`TaskListsSetup.qml`): each one's row and card, as Agenda ⚙'s
    /// agendas have them. Nothing in `value`.
    #[serde(rename = "tasklists")]
    TaskLists,
    /// Nothing to change: what a lane holds (`label`) and how mail lands there (`help`, a line each).
    Note,
    /// A secret kept in the system keyring, typed and never shown: `value` says whether one is kept.
    Secret,
    /// Nothing to change: a sentence (`help`) and a button (`label`) that
    /// does one thing when pressed, never by itself; pressing it saves `true`
    /// under its key (the projects' file renamed: `projects::rename_file`).
    Action,
    /// Nothing to change: words to take elsewhere (`value`: a command, the
    /// lines of a file), shown whole, with **Copy**. Nothing saved.
    Copy,
    /// Nothing to change here: a door to a setting that lives in its one
    /// place elsewhere (`value`, its key), named as it is there; pressing it
    /// opens that place (the reminders' rows in Settings ▸ Reminders, from a
    /// page's ⚙: SettingRow.qml asks the window, as a notice's
    /// `sioul:settings/<key>` does).
    Door,
    /// A few choices as buttons side by side, the one `value` names lit,
    /// none when it names none (a preset that set several settings at once,
    /// one of them changed since: « Sobre », « Détaillé »).
    Segments,
    /// Round buttons in a grid: `rows` down, `choices` across, one per row;
    /// `value` lists each row's as "row:column"; saved a row at a time
    /// (`<key>.<row>`): what Sioul's own spam filter does with each verdict.
    Radios,
    /// Sioul's own spam filter, the window's own block (`SpamFilter.qml`): on
    /// a computer, "Train now" and what the last training found; on a phone,
    /// where its table comes from. Nothing in `value`.
    Spam,
    /// The mail filters, the window's own block (`MailFilters.qml`): the
    /// list, each in words, its editor, "Try it" and running them on the
    /// inboxes; read and written whole (`config::set_filters`). Nothing in `value`.
    Filters,
    /// The Bitwarden vault on this device as it is now, open or locked, with
    /// **Unlock** while it is locked (the card that shows it opens its dialog)
    /// and **Lock** while it is open (the window asks `bitwarden_state`, and
    /// locks with `bitwarden_lock`). Nothing in `value`, nothing saved.
    Vault,
    /// The agendas, the window's own block (`AgendasSetup.qml`): each one's
    /// whose, what it is for, when it reaches you, what you may do with it
    /// (`agendas`). The window reads and writes them itself (`agendas_setup`,
    /// `set_agenda_field`). Nothing in `value`.
    Agendas,
    /// Your availabilities, the window's own block (`AvailabilitySetup.qml`):
    /// what you give of your time, and to whom (`availability`). The window
    /// reads and writes them itself (`availability`, `share_availability`).
    /// Nothing in `value`.
    Availability,
    /// The address books, the window's own block (`AddressBooksSetup.qml`,
    /// wave D): each book's line, whose it is, shared with whom, written or
    /// read only; made, renamed, merged, removed, shared, imported into and
    /// exported (`addressbooks`). The window reads and writes them itself
    /// (`address_books_setup`…). Nothing in `value`.
    AddressBooks,
    /// The map's search service (`mapsearch`), Contacts ⚙'s own block under
    /// its heading: what it does first, then its address in a field with
    /// two buttons, its `choices` (OpenStreetMap's, None). `value`: the
    /// address asked, "none" when it is off.
    MapSearch,
    /// The changes to many contacts of the last thirty days, each undone as a
    /// whole, the window's own block (`ContactBatches.qml`, review F2), under
    /// its own heading. Nothing in `value`.
    ContactBatches,
    /// Children's events, the window's own block (`ChildrenEvents.qml`):
    /// where your stand-ins go and the follow-up tasks, shown once an agenda
    /// is a child's, under its own heading. Nothing in `value`.
    #[serde(rename = "childrenevents")]
    ChildrenEvents,
    /// The copies of removed agendas, the window's own block
    /// (`RemovedCopies.qml`), shown while one is kept, under its own heading.
    /// Nothing in `value`.
    #[serde(rename = "removedcopies")]
    RemovedCopies,
    /// The matrix of conflicts, the window's own block (`ConflictMatrix.qml`):
    /// a box per pair of agendas, the exceptions to the rule its sentence
    /// says (`agendas::Matrix`). Nothing in `value`.
    Conflicts,
    /// Mail's topics, the window's own block (`TopicsSettings.qml`): the
    /// list, each topic's seeds and senders' rules, Rename and Remove, the
    /// groups Sioul noticed with "Name it" (docs/topics.md). Nothing in `value`.
    Topics,
    /// Your own window envelopes, the window's own block (`EnvelopesSettings.qml`,
    /// docs/letters.md, "An envelope of your own").
    Envelopes,
    /// The looks of a type's tags, the window's own block (`TagLooksSettings.qml`,
    /// docs/looks.md): each tag of the type in `value` ("category") with its
    /// icon and colour, and "Icon and colour…", which opens the one editing
    /// block. The window reads and writes them itself (`tag_looks`, `set_tag_look`).
    #[serde(rename = "taglooks")]
    TagLooks,
    /// Invoices, the window's own block (`InvoiceSettings.qml`): the country's
    /// preset first, then what it asks, the rest under "More"; the books'
    /// settings; the e-invoicing platform. The window reads and writes them
    /// itself (`invoice_settings`, `set_invoice_setting`). Nothing in `value`.
    Invoicing,
    /// The usual meals, naps and night, the window's own block
    /// (`NeedsSection.qml`) in Settings ▸ Hours: every page reads the time
    /// now. Kept in the health file (`needs::Needs`, part "health"
    /// of the sharing), read and written by the window itself (`needs`,
    /// `save_needs`). Nothing in `value`.
    Needs,
    /// The multimedia messages sent from this device, the window's own block
    /// (`TextsSending.qml`) behind the Texts page's ⚙, where a device
    /// without telephony shows your phone's texts: how much one may weigh,
    /// kept in this device's `texts.toml`, and what your phone said its
    /// carrier takes. Nothing in `value`.
    #[serde(rename = "textssending")]
    TextsSending,
    /// Leaving the lists of the mail you called spam, the window's own block
    /// (`LeaveSpam.qml`): a row when there are some, found off the window's
    /// thread (`leave_spam_look`), and its sheet (docs/client.md,
    /// "Unsubscribing"). Nothing in `value`, nothing saved.
    LeaveSpam,
}

/// One of a setting's choices.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub value: SettingValue,
    pub label: String,
}

/// One setting, as its page shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Setting {
    /// Where it is written: `history_weeks`, `reading.size`, `account.<id>.shield`, `window`, `known`, `blocked`.
    pub key: String,
    pub kind: Kind,
    pub label: String,
    /// What it changes, in a sentence.
    pub help: String,
    /// The one line printed under its control (docs/manual.md): how things
    /// stand (what the desktop says of the screen, agents last seen), or what
    /// must be read before it is changed (what leaves the device, what cannot
    /// be undone). Empty: the window prints `help` when it is short, else its
    /// « ? » says it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    pub value: SettingValue,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// Where each choice is kept, choice by choice, when the choices are
    /// calendars, lists or address books (28 November 2026): on this device
    /// only or on a server, the icon beside it (`vdir::Kept`); none for a
    /// choice that is no collection ("The first calendar that takes events").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Option<crate::vdir::Kept>>,
    /// A grid's rows (`Kind::Radios`); its columns are the choices. A switch of
    /// Settings ▸ AI agents: its words off and on (`worded`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Choice>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// "min", "px": said after the number.
    pub unit: String,
    /// A heading over a group of settings: an account's address.
    pub group: String,
    /// The tab it is in, on a page with tabs (Settings): "look", "hours", "reminders", "files", "invoices".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub section: String,
    /// It changes nothing as things stand, and its row is greyed, with no
    /// sentence added: the hours of « Ménage » while no work or admin hours
    /// are set (review 23; every time is then open to everything).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub idle: bool,
}

/// Where each of `choices` is kept, a collection of `kind` named by its
/// place ("account/id"), for the icon beside it (`Setting::places`).
fn places_of(choices: &[Choice], kind: crate::vdir::Kind, config: &Config, tr: &Translator) -> Vec<Option<crate::vdir::Kept>> {
    let collections = crate::vdir::collections(kind);
    choices
        .iter()
        .map(|choice| match &choice.value {
            SettingValue::Text(place) if !place.is_empty() => collections.iter().find(|c| format!("{}/{}", c.account, c.id) == *place).map(|c| c.kept(config, tr)),
            _ => None,
        })
        .collect()
}

struct Builder<'a> {
    tr: &'a Translator,
    out: Vec<Setting>,
    group: String,
    section: String,
}

impl Builder<'_> {
    /// `id` names the label (`set-<id>`), the sentence (`set-<id>-help`) and,
    /// where one must be read before it is changed, the line (`set-<id>-printed`).
    fn push(&mut self, key: &str, id: &str, kind: Kind, value: SettingValue) -> &mut Setting {
        let label = self.tr.text(&format!("set-{id}"), None);
        let help = self.tr.text(&format!("set-{id}-help"), None);
        let line = self.tr.own(&format!("set-{id}-printed")).unwrap_or_default();
        self.out.push(Setting { key: key.to_string(), kind, label, help, line, value, choices: Vec::new(), places: Vec::new(), rows: Vec::new(), min: 0.0, max: 0.0, step: 1.0, unit: String::new(), group: self.group.clone(), section: self.section.clone(), idle: false });
        let last = self.out.len() - 1;
        &mut self.out[last]
    }

    /// The key for the AI, when an address allows it; whether one is kept is the window's to say.
    fn ai_key(&mut self, config: &Config) {
        if config.accounts.iter().any(|a| a.ai_reads()) {
            self.push("ai_key", "ai-key", Kind::Secret, SettingValue::Bool(false));
        }
    }

    /// A row whose words are given rather than found by an id (the words tab's).
    fn said(&mut self, key: &str, kind: Kind, label: String, help: String, value: SettingValue) -> &mut Setting {
        self.out.push(Setting { key: key.to_string(), kind, label, help, line: String::new(), value, choices: Vec::new(), places: Vec::new(), rows: Vec::new(), min: 0.0, max: 0.0, step: 1.0, unit: String::new(), group: self.group.clone(), section: self.section.clone(), idle: false });
        let last = self.out.len() - 1;
        &mut self.out[last]
    }

    /// A door to the setting `target`, named as its row is (`set-<id>`):
    /// its key `door.<target>`, its value the target's key.
    fn door(&mut self, target: &str, id: &str) {
        let label = self.tr.text(&format!("set-{id}"), None);
        self.said(&format!("door.{target}"), Kind::Door, label, String::new(), SettingValue::Text(target.to_string()));
    }

    /// A sentence to read, nothing to change.
    fn note(&mut self, about: String, lines: Vec<String>) {
        let key = format!("note.{}", self.out.len());
        self.out.push(Setting { key, kind: Kind::Note, label: about, help: lines.join("\n"), line: String::new(), value: SettingValue::Text(String::new()), choices: Vec::new(), places: Vec::new(), rows: Vec::new(), min: 0.0, max: 0.0, step: 1.0, unit: String::new(), group: self.group.clone(), section: self.section.clone(), idle: false });
    }

    /// A note that says how things stand: read where it is, whatever its length.
    fn state(&mut self, about: String) {
        self.note(about.clone(), Vec::new());
        self.out.last_mut().expect("just added").line = about;
    }

    fn range(setting: &mut Setting, min: f64, max: f64, step: f64, unit: &str) {
        setting.min = min;
        setting.max = max;
        setting.step = step;
        setting.unit = unit.to_string();
    }
}

/// The reminder before an event (`reminders.before_event`), the Agenda's ⚙'s:
/// none, or a lead among the usual ones, the one set kept when it is not.
fn before_event(b: &mut Builder<'_>, config: &Config) {
    let tr = b.tr;
    let lead = config.reminders.before_event;
    let mut leads = crate::reminders::LEADS.to_vec();
    if !leads.contains(&lead) {
        leads.push(lead);
        leads.sort_unstable();
    }
    let s = b.push("reminders.before_event", "reminders-before", Kind::Choice, SettingValue::Int(i64::from(lead)));
    s.choices = leads.iter().map(|m| Choice { value: SettingValue::Int(i64::from(*m)), label: if *m == 0 { tr.text("set-reminders-before-none", None) } else { crate::reminders::lead_text(tr, *m) } }).collect();
}

/// Settings ▸ AI agents (`agents`, docs/mcp.md "What reaches agents"): every
/// permission as the one page draws it in words (`AgentsTab.qml`): the
/// general switch; what agents reach, the types of thing as a grid
/// (`mcp.reach`) with the calls and the person's own health, each word under
/// Read and change, Read only or Kept from agents; whose things (each
/// project, person and client, things in no project, what is not set yet);
/// the special permissions; the protections; then what never changes. A
/// switch gives the page its words off and on (`rows`) and the two choices
/// offered where it is pressed (`choices`, `worded`). Each switch has this
/// page as its one place. A permission without its row fails
/// `every_permission_of_agents_has_its_row`.
fn agents_rows(b: &mut Builder<'_>, config: &Config) {
    use crate::agents::{self, Protection, Reach};
    let tr = b.tr;
    let choices = |words: &[(&str, &str)]| -> Vec<Choice> { words.iter().map(|(value, id)| Choice { value: SettingValue::Text((*value).to_string()), label: tr.text(id, None) }).collect() };
    b.group = tr.text("set-ai-agents-group", None);
    b.note(tr.text("set-ai-agents-note", None), Vec::new());
    b.out.last_mut().expect("just added").line = tr.text("set-ai-agents-printed", None);
    if let Some(on) = agents::general_switch(config) {
        let s = b.push(agents::GENERAL_KEY, "ai-general", Kind::Bool, SettingValue::Bool(on));
        worded(s, tr, ["set-ai-off", "set-ai-on"], ["set-ai-off", "set-ai-on"]);
        // Each client's given name and its last connection, said in the row's own help, never a
        // row of its own (the owner's decision B9b of 22 December 2026: no switch per client).
        let seen = agents::clients_said(tr, &agents::clients_seen(&agents::clients_path(&crate::config::state_dir())), &crate::zone::now().time_zone().clone());
        if !seen.is_empty() {
            s.help = format!("{} {seen}", s.help);
            s.line = seen;
        }
        // How a program connects, as this computer has Sioul: nothing on a phone, which serves none.
        if on && !cfg!(target_os = "android") {
            let sioul = agents::connection(&|name| std::env::var_os(name), std::env::current_exe().ok().as_deref());
            b.push("connect.claude-code", "ai-connect-code", Kind::Copy, SettingValue::Text(agents::claude_code_command(&sioul)));
            b.push("connect.program", "ai-connect-program", Kind::Copy, SettingValue::Text(agents::json_entry(&sioul)));
        }
    }
    // Each type of thing: as the person set it, the general switch aside; its word the short one
    // where its name is long (`set-ai-word-<id>`).
    b.group = tr.text("set-ai-reach-group", None);
    let word = |id: &str| tr.own(&format!("set-ai-word-{id}")).unwrap_or_else(|| tr.text(&format!("set-ai-type-{id}"), None));
    let cells = agents::TYPES.iter().map(|t| format!("{}:{}", t.id, agents::reach_in(&config.mcp, t.id).id())).collect();
    let s = b.push("mcp.reach", "ai-reach", Kind::Radios, SettingValue::Texts(cells));
    s.rows = agents::TYPES.iter().map(|t| Choice { value: SettingValue::Text(t.id.to_string()), label: word(t.id) }).collect();
    s.choices = Reach::ALL.iter().map(|r| Choice { value: SettingValue::Text(r.id().to_string()), label: tr.text(&format!("set-ai-reach-{}", r.id()), None) }).collect();
    // The calls and the person's own health: open, read and changed as a type is; each its own switch.
    let s = b.push(Protection::Calls.key(), "ai-calls", Kind::Bool, SettingValue::Bool(config.mcp.calls.unwrap_or_else(|| agents::reach_in(&config.mcp, "texts").reads())));
    worded(s, tr, ["set-ai-calls", "set-ai-calls"], ["set-ai-reach-off", "set-ai-reach-write"]);
    // Not chosen yet, they follow the texts: said where the texts are chosen.
    if config.mcp.calls.is_none() {
        s.line = tr.text("set-ai-calls-follow", None);
    }
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    if let Some(open) = agents::own_health_switch(config) {
        let s = b.push(Protection::OwnHealth.key(), "ai-own-health", Kind::Bool, SettingValue::Bool(open));
        worded(s, tr, ["set-ai-word-own-health", "set-ai-word-own-health"], ["set-ai-reach-off", "set-ai-reach-write"]);
        // The list of people lost or unreadable here: said in the row's own help, never a row of its own.
        if persons.lost {
            s.help = tr.text("set-ai-own-health-lost", None);
            s.line = s.help.clone();
        }
    }
    // Whose things: each project, person and client, open or kept; then things in no project.
    b.group = tr.text("set-ai-where-group", None);
    // Each project: its switch, `project.<id>.ai`, a row of the grid "project". One put away is there
    // only while it is open: nothing agents reach goes unsaid.
    let projects: Vec<crate::projects::Project> = config.records_root().and_then(|root| crate::projects::ProjectStore::load(&root).ok()).map(|store| store.projects).unwrap_or_default();
    let projects: Vec<&crate::projects::Project> = projects.iter().filter(|p| p.ai || p.state() != crate::projects::State::Archived).collect();
    if !projects.is_empty() {
        let cells = projects.iter().map(|p| format!("{}.ai:{}", p.id, if p.ai { "open" } else { "closed" })).collect();
        let s = b.push("project", "ai-projects", Kind::Radios, SettingValue::Texts(cells));
        s.rows = projects.iter().map(|p| Choice { value: SettingValue::Text(format!("{}.ai", p.id)), label: if p.title.trim().is_empty() { p.id.clone() } else { p.title.clone() } }).collect();
        s.choices = choices(&[("closed", "set-ai-kept"), ("open", "set-ai-open")]);
    }
    // Each person of the household (you are always open): kept, open, or open with their health. Someone
    // removed is there only while what is tied to them is still open.
    person_rows(b, &persons);
    // Each client, once there are some on this device (their store open): kept or open; then what holds for them all.
    let clients = crate::clients::door::opening().door().ok().and_then(|door| crate::clients::record::list(door.as_ref()).ok()).map(|read| read.items).unwrap_or_default();
    client_rows(b, config, &clients);
    let s = b.push("mcp.outside_projects", "mcp-outside-projects", Kind::Bool, SettingValue::Bool(config.mcp.outside_projects()));
    worded(s, tr, ["set-ai-word-outside-off", "set-ai-word-outside-on"], ["set-ai-reach-off", "set-ai-open"]);
    // Shown when there is one: the mail of work and school Microsoft accounts, closed unless opened.
    if config.every_account().any(|a| a.is_microsoft_work()) {
        let s = b.push("mcp.work_accounts", "mcp-work-accounts", Kind::Bool, SettingValue::Bool(config.mcp.work_accounts));
        worded(s, tr, ["set-ai-word-work-off", "set-ai-word-work-on"], ["set-ai-reach-off", "set-ai-open"]);
    }
    // What the person has not set: kept on a new profile, open on one from before (rule 5 of 15 December 2026).
    let s = b.push("mcp.open_unsaid", "ai-open-unsaid", Kind::Bool, SettingValue::Bool(agents::opens_unsaid(&config.mcp)));
    worded(s, tr, ["set-ai-word-unsaid-off", "set-ai-word-unsaid-on"], ["set-ai-reach-off", "set-ai-open"]);
    // The special permissions (rule 4 of 15 December 2026), each closed until opened.
    b.group = tr.text("set-ai-special-group", None);
    for (key, id, on) in [
        (Protection::RulesOn.key(), "ai-rules-on", config.mcp.rules_on),
        (Protection::Autoreplies.key(), "ai-autoreplies", config.mcp.autoreplies),
        (Protection::Unsubscribe.key(), "ai-unsubscribe", config.mcp.unsubscribe),
        (Protection::Ring.key(), "ai-ring", config.mcp.ring),
        (Protection::ShareAvailability.key(), "ai-share-availability", config.mcp.share_availability),
        (Protection::PurgeTrash.key(), "ai-purge-trash", config.mcp.purge_trash),
        (agents::WHEREABOUTS_KEY, "ai-whereabouts", config.mcp.whereabouts.unwrap_or(false)),
    ] {
        let s = b.push(key, id, Kind::Bool, SettingValue::Bool(on));
        let word = format!("set-{id}");
        // An automatic reply is a rule turned on: set alone, it opens nothing yet (`Access::opens`).
        let alone = key == Protection::Autoreplies.key() && !config.mcp.rules_on;
        worded(s, tr, [&word, if alone { "set-ai-word-autoreplies-alone" } else { &word }], ["set-ai-off", "set-ai-on"]);
    }
    // The protections: what is masked in every answer until the person shows it.
    b.group = tr.text("set-ai-protect-group", None);
    let s = b.push(Protection::Codes.key(), "ai-codes", Kind::Bool, SettingValue::Bool(config.mcp.show_codes));
    worded(s, tr, ["set-ai-word-codes-off", "set-ai-word-codes-on"], ["set-ai-hidden", "set-ai-shown"]);
    let s = b.push(Protection::Numbers.key(), "ai-numbers", Kind::Bool, SettingValue::Bool(config.mcp.show_numbers));
    worded(s, tr, ["set-ai-word-numbers-off", "set-ai-word-numbers-on"], ["set-ai-hidden", "set-ai-shown"]);
    b.group = tr.text("set-ai-limits-group", None);
    b.note(tr.text("set-ai-limits", None), Vec::new());
    b.out.last_mut().expect("just added").line = tr.text("set-ai-limits-printed", None);
}

/// The household's row of Settings ▸ AI agents: each person here, and each
/// one removed whose papers and letters are still open to agents (`Gone`),
/// so that they can be closed.
fn person_rows(b: &mut Builder<'_>, persons: &crate::persons::Persons) {
    let tr = b.tr;
    let state = |open: bool, health: bool| if !open { "closed" } else if health { "health" } else { "open" };
    let named = |id: &str, name: &str| if name.trim().is_empty() { id.to_string() } else { name.to_string() };
    let here = persons.persons.iter().map(|p| (p.id.clone(), state(p.agents, p.agents_health), named(&p.id, &p.name)));
    let gone = persons.gone_records.iter().filter(|(id, g)| g.agents && persons.get(id).is_none()).map(|(id, g)| {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("name", named(id, if g.name.trim().is_empty() { &g.full_name } else { &g.name }));
        (id.clone(), state(true, g.agents_health), tr.text("set-ai-person-gone", Some(&args)))
    });
    let all: Vec<(String, &str, String)> = here.chain(gone).collect();
    if all.is_empty() {
        return;
    }
    let s = b.push("person", "ai-people", Kind::Radios, SettingValue::Texts(all.iter().map(|(id, state, _)| format!("{id}:{state}")).collect()));
    s.rows = all.into_iter().map(|(id, _, name)| Choice { value: SettingValue::Text(id), label: name }).collect();
    s.choices = [("closed", "set-ai-kept"), ("open", "set-ai-open"), ("health", "set-ai-open-health")].map(|(value, id)| Choice { value: SettingValue::Text(value.to_string()), label: tr.text(id, None) }).to_vec();
}

/// The clients' rows of Settings ▸ AI agents: each kept or open, and what
/// holds for them all, once there are some on this device; their files' row
/// without any too, while it is open: it opens the invoices marked for health.
fn client_rows(b: &mut Builder<'_>, config: &Config, clients: &[crate::clients::record::Client]) {
    let tr = b.tr;
    let files = |b: &mut Builder<'_>| {
        let s = b.push("clients.protect.agents_files", "ai-clients-files", Kind::Bool, SettingValue::Bool(config.clients.protect.agents_files));
        worded(s, tr, ["set-ai-word-files-off", "set-ai-word-files-on"], ["set-ai-reach-off", "set-ai-reach-write"]);
    };
    if clients.is_empty() {
        if config.clients.protect.agents_files {
            files(b);
        }
        return;
    }
    let cells = clients.iter().map(|c| format!("{}:{}", c.id, if c.kept_from_agents { "closed" } else { "open" })).collect();
    let s = b.push("client", "ai-clients", Kind::Radios, SettingValue::Texts(cells));
    s.rows = clients.iter().map(|c| Choice { value: SettingValue::Text(c.id.clone()), label: [c.name.trim(), c.billing.name.trim(), c.id.as_str()].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_string() }).collect();
    s.choices = [("closed", "set-ai-kept"), ("open", "set-ai-open")].map(|(value, id)| Choice { value: SettingValue::Text(value.to_string()), label: tr.text(id, None) }).to_vec();
    b.push("clients.protect.keep_tied", "ai-clients-tied", Kind::Bool, SettingValue::Bool(config.clients.protect.keep_tied));
    files(b);
}

/// A switch said in words on Settings ▸ AI agents: what the page reads while
/// it is off and on (`rows`), and its two choices where it is pressed
/// (`choices`), each by its message.
fn worded(setting: &mut Setting, tr: &Translator, words: [&str; 2], choices: [&str; 2]) {
    let said = |ids: [&str; 2]| [false, true].into_iter().zip(ids).map(|(on, id)| Choice { value: SettingValue::Bool(on), label: tr.text(id, None) }).collect();
    setting.rows = said(words);
    setting.choices = said(choices);
}

/// A person's row of Settings ▸ AI agents, written into the persons' store
/// at `path`: "closed" (kept from agents), "open", or "health" (open, their
/// health too); someone removed, in what is kept of them (`Gone`). You are
/// always open: your row is no switch.
fn person_to_agents(path: &Path, id: &str, value: &SettingValue) -> Result<(), String> {
    let (open, health) = match value {
        SettingValue::Text(word) if word == "closed" => (false, false),
        SettingValue::Text(word) if word == "open" => (true, false),
        SettingValue::Text(word) if word == "health" => (true, true),
        _ => return Err(format!("person.{id}: closed, open or health expected")),
    };
    if id == crate::persons::ME {
        return Err(format!("person.{id}: you are always open to agents"));
    }
    crate::persons::change(path, |store| match store.get_mut(id) {
        Some(person) => {
            person.agents = open;
            person.agents_health = health;
            Ok(())
        }
        None => match store.gone_records.get_mut(id) {
            Some(gone) => {
                gone.agents = open;
                gone.agents_health = health;
                Ok(())
            }
            None => Err(format!("person.{id}: no such person")),
        },
    })?
}

/// A client's row of Settings ▸ AI agents, written through the clients'
/// `door`: "closed" (its mark "Kept from AI agents"), or "open".
pub(crate) fn client_to_agents(door: &dyn crate::clients::door::Door, id: &str, value: &SettingValue) -> Result<(), String> {
    let kept = match value {
        SettingValue::Text(word) if word == "closed" => true,
        SettingValue::Text(word) if word == "open" => false,
        _ => return Err(format!("client.{id}: closed or open expected")),
    };
    // Those joined into it are the same person: closed or opened with it, should one stand by itself again.
    for joined in crate::clients::record::joined_into(door, id).map_err(|e| e.to_string())?.iter().filter(|c| c.kept_from_agents != kept) {
        crate::clients::record::change(door, &joined.id, &crate::clients::record::Change { kept_from_agents: Some(kept), ..Default::default() }).map_err(|e| e.to_string())?;
    }
    crate::clients::record::change(door, id, &crate::clients::record::Change { kept_from_agents: Some(kept), ..Default::default() }).map(|_| ()).map_err(|e| e.to_string())
}

/// The weeks of history a setting offers, and how each reads.
fn history_choices(tr: &Translator, with_default: bool) -> Vec<Choice> {
    let mut out = Vec::new();
    if with_default {
        out.push(Choice { value: SettingValue::Int(-1), label: tr.text("set-like-others", None) });
    }
    for weeks in [1, 2, 4, 13, 26, 52, 0] {
        out.push(Choice { value: SettingValue::Int(weeks), label: tr.text(&format!("history-{weeks}"), None) });
    }
    out
}

/// A type's tags with their icons and colours (docs/looks.md), last in its
/// page's ⚙ under their own heading: `looks.<type>`, each type its own set
/// (the categories tasks and events share are Tasks ⚙'s and Agenda ⚙'s).
fn tag_looks(b: &mut Builder<'_>, kind: &str, tr: &Translator) {
    let id = format!("{kind}-looks");
    b.group = tr.text(&format!("set-{id}"), None);
    b.push(&format!("looks.{kind}"), &id, Kind::TagLooks, SettingValue::Text(kind.to_string()));
}

/// The pages whose ⚙ holds settings that only they read, and that a link
/// by key opens there rather than in Settings (the settings rework of 18
/// November 2026: a setting one page reads lives behind that page's ⚙).
pub const PAGES: &[&str] = &["notes", "sites", "bitwarden", "agenda", "tasks", "money", "texts", "porch"];

/// Where a setting lives, by its key or by its page's own name: the page of
/// `PAGES` whose ⚙ holds it, or None for Settings. The window opens a link
/// to a setting (`settings:<key>`, `sioul:settings/<key>`) there
/// (`SettingDoor.qml`); its place is `for_view`'s, nothing else to keep.
pub fn page_of(key: &str, config: &Config, tr: &Translator) -> Option<&'static str> {
    PAGES.iter().copied().find(|view| *view == key || for_view(view, config, tr, &[], None).iter().any(|s| s.kind != Kind::Note && s.key == key))
}

/// The other pages with a ⚙: what the palette finds there opens there too
/// (`index`), though no link by key leads to them (`page_of`).
pub const MORE_PAGES: &[&str] = &["mail", "contacts", "letters", "papers", "supplies", "clients", "bookmarks", "accounts"];

/// "Archive a client by itself" (Clients ▸ ⚙): `[clients.protect]`'s switch, whose years are beside it.
pub const ARCHIVE_CLIENTS: &str = "clients.protect.archive_by_itself";

/// For how long the person keeps a client's file after the last contact, in years (0: not set).
pub const KEEP_CLIENTS: &str = "clients.protect.kept_years";

/// Whether theirs is a health profession bound by secrecy: asked once a keeping time is set or a
/// health mark exists (`clients::protect::asks_health_profession`); a yes refuses an erase before the keeping time is over.
pub const HEALTH_PROFESSION: &str = "clients.protect.health_profession";

/// The tabs of Settings, in the order the page shows them (ParametersPage.qml's
/// `sections`): some hold no setting of `for_view` (the devices, the extensions).
pub const SECTIONS: &[&str] = &["look", "hours", "attention", "words", "reminders", "pauses", "files", "store", "calls", "devices", "invoices", "extensions", "ai", "keys", "issues", "features"];

/// A setting as the palette finds it by its words (CommandPalette.qml): where it
/// lives, and nothing of its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
    pub key: String,
    pub label: String,
    pub help: String,
    /// The heading it stands under ("" none).
    pub group: String,
    /// The page whose ⚙ holds it (`PAGES`, `MORE_PAGES`), or "settings".
    pub view: &'static str,
}

/// Every setting that can be opened, by its names, each once, in its one
/// place; and Settings' own tabs. What belongs to a feature that is off is
/// left out, as `for_view_with` leaves it out of its page.
pub fn index(config: &Config, tr: &Translator, features: &crate::features::Features) -> Vec<Named> {
    use crate::features::Feature;
    let mut seen = HashSet::new();
    let mut out: Vec<Named> = SECTIONS
        .iter()
        .filter(|section| Feature::of_section(section).is_none_or(|f| features.on(f)))
        .map(|section| Named { key: section.to_string(), label: tr.text(&format!("settings-tab-{section}"), None), help: tr.text(&format!("settings-about-{section}"), None), group: String::new(), view: "settings" })
        .collect();
    for (view, shown) in PAGES.iter().map(|p| (*p, *p)).chain([("general", "settings")]).chain(MORE_PAGES.iter().map(|p| (*p, *p))) {
        for row in for_view_with(view, config, tr, &[], None, features) {
            // A sentence to read and a door to another setting are no place of a setting.
            if matches!(row.kind, Kind::Note | Kind::Door) || row.label.trim().is_empty() || !seen.insert(row.key.clone()) {
                continue;
            }
            out.push(Named { key: row.key, label: row.label, help: row.help, group: row.group, view: shown });
        }
    }
    out
}

/// `for_view` as the window shows it: without what belongs to an optional
/// feature that is off (docs/features.md). A ⚙ view a feature owns is
/// empty, a tab of Settings it owns has no rows, and the lines of Settings ▸
/// Words it alone uses are left out; nothing is written, and each row comes
/// back as it was once the feature is on. `for_view` alone shows everything.
pub fn for_view_with(view: &str, config: &Config, tr: &Translator, lists: &[(String, String)], store: Option<&crate::projects::ProjectStore>, features: &crate::features::Features) -> Vec<Setting> {
    use crate::features::Feature;
    if Feature::of_view(view).is_some_and(|f| !features.on(f)) {
        return Vec::new();
    }
    let words_off: Vec<String> = WORD_LINES
        .iter()
        .filter(|(_, line, _)| Feature::of_words(line).is_some_and(|f| !features.on(f)))
        .flat_map(|(_, line, lists)| std::iter::once(format!("words.about.{line}")).chain(lists.iter().map(|list| format!("words.{list}"))))
        .collect();
    let mut rows = for_view(view, config, tr, lists, store);
    rows.retain(|s| Feature::of_section(&s.section).is_none_or(|f| features.on(f)) && !words_off.contains(&s.key));
    rows
}

/// The settings of one page: "porch", "mail", "agenda", "tasks", "notes",
/// "contacts", "sites", "bitwarden", "money", "texts", "general". `lists` names the task lists
/// a new task can go into, as ("account/id", name).
pub fn for_view(view: &str, config: &Config, tr: &Translator, lists: &[(String, String)], store: Option<&crate::projects::ProjectStore>) -> Vec<Setting> {
    let mut b = Builder { tr, out: Vec::new(), group: String::new(), section: String::new() };
    let int = |n: Option<u32>, default: u32| SettingValue::Int(i64::from(n.unwrap_or(default)));
    let known = || SettingValue::Texts(SenderList::load(&config.known_senders_path()).entries());
    // A project's routes: the mail that belongs to it, on its page in Projects.
    if let Some(id) = view.strip_prefix("project:") {
        if let Some(project) = store.and_then(|s| s.get(id)) {
            let routes = project.routes.iter().map(crate::projects::RouteValue::from).collect();
            b.push(&format!("project.{}.routes", project.id), "routes", Kind::Routes, SettingValue::Routes(routes));
        }
        return b.out;
    }
    // One address's own settings, on its card in Accounts (its rank, name and
    // signature are on the card itself): what it is for, how much of it, how
    // often its folders are fetched, its shield.
    if let Some(id) = view.strip_prefix("account:") {
        if let Some(account) = config.account(id).filter(|a| a.kind == crate::config::AccountKind::Imap) {
            let key = |field: &str| format!("account.{}.{field}", account.id);
            // Unsaid: work's, so that it never reaches your evenings.
            let area = account.area.as_deref().and_then(crate::areas::Area::parse).unwrap_or(crate::areas::Area::WORK);
            b.push(&key("area"), "account-area", Kind::Areas, SettingValue::Text(area.id()));
            let own = raw_account_history(config, &account.id);
            let s = b.push(&key("history_weeks"), "account-history", Kind::Choice, SettingValue::Int(own.map_or(-1, i64::from)));
            s.choices = history_choices(tr, true);
            let s = b.push(&key("fetch_minutes"), "account-fetch", Kind::Int, SettingValue::Int(account.fetch_minutes.map_or(0, i64::from)));
            Builder::range(s, 0.0, 1440.0, 5.0, "min");
            b.push(&key("shield"), "account-shield", Kind::Bool, SettingValue::Bool(account.shield));
            // The AI's reading sends a message's text to Anthropic: not offered for a work or
            // school Microsoft account, whose mail its organisation must allow to go there.
            if account.shield && account.is_microsoft_work() {
                b.state(tr.text("set-account-shield-ai-work", None));
            } else if account.shield {
                b.push(&key("shield_ai"), "account-shield-ai", Kind::Bool, SettingValue::Bool(account.shield_ai));
            }
            // Forged mail, once a folder for it is chosen (docs/porch.md, "Forged mail"): moving it
            // by itself, and marking what you say is forged, each its own switch, both off unless said.
            if account.forged_folder.as_deref().is_some_and(|f| !f.trim().is_empty()) {
                b.push(&key("forged_move"), "account-forged-move", Kind::Bool, SettingValue::Bool(account.forged_move));
                b.push(&key("mark_phishing"), "account-mark-phishing", Kind::Bool, SettingValue::Bool(account.mark_phishing));
            }
        }
        return b.out;
    }
    match view {
        // The Letters page's own: where scans arrive (on the Porch's settings
        // before, `[letters] inbox` as it was: the old setting is the one read).
        "letters" => {
            b.group = tr.text("set-letters-group", None);
            // The letters' folder, this device's own: read once Sioul's lists left the notes
            // folder (docs/notes-folder.md, "What lives where"); chosen again, its scans follow.
            b.push("letters.folder", "letters-folder", Kind::Folder, SettingValue::Text(config.letters_folder().display().to_string()));
            let inbox = config.letters.inbox.clone().unwrap_or_else(|| config.letters_inbox().map(|inbox| inbox.display().to_string()).unwrap_or_default());
            b.push("letters.inbox", "letters-inbox", Kind::Folder, SettingValue::Text(inbox));
            // The written letters' defaults (docs/letters.md): their country format, their envelope, what follows the sender's address.
            let format = config.letters.format.clone().unwrap_or_default();
            let s = b.push("letters.format", "letters-format", Kind::Choice, SettingValue::Text(format.clone()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-letters-format-usual", None) })
                .chain(crate::letter::format::ids().into_iter().filter_map(crate::letter::format::get).map(|f| Choice { value: SettingValue::Text(f.id.clone()), label: f.name.clone() }))
                .collect();
            let shown = crate::letter::own::with_own(crate::letter::format::get(if format.is_empty() { "fr" } else { &format }).unwrap_or_default(), &config.letters.envelopes);
            let s = b.push("letters.envelope", "letters-envelope", Kind::Choice, SettingValue::Text(config.letters.envelope.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-letters-envelope-usual", None) })
                .chain(shown.envelopes.iter().map(|e| Choice { value: SettingValue::Text(e.id.clone()), label: e.name.clone() }))
                .chain(std::iter::once(Choice { value: SettingValue::Text("none".into()), label: tr.text("set-letters-envelope-none", None) }))
                .collect();
            // Your own envelopes, measured (`letter::own`).
            b.push("letters.envelopes", "letters-envelopes", Kind::Envelopes, SettingValue::Text(String::new()));
            let s = b.push("letters.from_shows", "letters-from-shows", Kind::Picks, SettingValue::Texts(config.letters.from_shows.clone().unwrap_or_else(|| vec!["email".into()])));
            s.choices = ["phone", "email"].into_iter().map(|k| Choice { value: SettingValue::Text(k.into()), label: tr.text(&format!("set-letters-from-shows-{k}"), None) }).collect();
            tag_looks(&mut b, crate::looks::LETTER, tr);
        }
        // The Papers page's own: the papers' folder, this device's own, read once
        // Sioul's lists left the notes folder; chosen again, the files follow.
        "papers" => {
            b.group = tr.text("set-papers-group", None);
            b.push("papers.folder", "papers-folder", Kind::Folder, SettingValue::Text(config.papers_folder().display().to_string()));
            tag_looks(&mut b, crate::looks::PAPER, tr);
        }
        // The Supplies page's own (docs/supplies.md): where its tasks to resupply go; unsaid,
        // as Health's errands choose theirs.
        "supplies" => {
            let s = b.push("supplies.list", "supplies-list", Kind::Choice, SettingValue::Text(config.supplies.list.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-supplies-list-usual", None) })
                .chain(lists.iter().map(|(id, name)| Choice { value: SettingValue::Text(id.clone()), label: name.clone() }))
                .collect();
            s.places = places_of(&s.choices, crate::vdir::Kind::Calendars, config, tr);
            // "Compare prices": the address opened for a product's EAN, `{ean}` standing for it.
            b.push("supplies.compare", "supplies-compare", Kind::Text, SettingValue::Text(config.supplies.compare.clone().unwrap_or_else(|| crate::config::SupplySettings::COMPARE.to_string())));
            tag_looks(&mut b, crate::looks::SUPPLY, tr);
        }
        // The Clients page's own: what the person calls them, which names their place.
        "clients" => {
            b.push("clients.word", "clients-word", Kind::Text, SettingValue::Text(config.clients.word.clone()));
            // One question for two keys: whether, and after how many years. A file's own number is offered too.
            let protect = &config.clients.protect;
            let now = if protect.archive_by_itself { protect.active_years } else { 0 };
            let mut years: Vec<u32> = [0].into_iter().chain(crate::clients::keep::YEARS).chain([now]).collect();
            years.sort_unstable();
            years.dedup();
            let s = b.push(ARCHIVE_CLIENTS, "clients-archive", Kind::Choice, SettingValue::Int(i64::from(now)));
            s.choices = years.into_iter().map(|n| Choice { value: SettingValue::Int(i64::from(n)), label: if n == 0 { tr.text("set-clients-archive-never", None) } else { tr.text("set-clients-archive-years", Some(&{
                let mut args = crate::i18n::args();
                args.set("count", i64::from(n));
                args
            })) } }).collect();
            // How long a file is kept: said on the page once over, never acted on. A health
            // professional's file cannot be erased before (`clients::keep::erase`).
            let kept = protect.kept_years;
            let mut times: Vec<u32> = [0].into_iter().chain(crate::clients::keep::KEPT_YEARS).chain([kept]).collect();
            times.sort_unstable();
            times.dedup();
            let s = b.push(KEEP_CLIENTS, "clients-kept", Kind::Choice, SettingValue::Int(i64::from(kept)));
            s.choices = times.into_iter().map(|n| Choice { value: SettingValue::Int(i64::from(n)), label: if n == 0 { tr.text("set-clients-kept-none", None) } else { tr.text("set-clients-kept-years", Some(&{
                let mut args = crate::i18n::args();
                args.set("count", i64::from(n));
                args
            })) } }).collect();
            // Three answers, so that one not given is never taken for a no.
            if crate::clients::protect::asks_health_profession(&config.clients) {
                let s = b.push(HEALTH_PROFESSION, "clients-health", Kind::Choice, SettingValue::Text(protect.health_profession.clone()));
                s.choices = [("", "set-clients-health-none"), ("yes", "clients-yes"), ("no", "clients-no")].into_iter().map(|(id, word)| Choice { value: SettingValue::Text(id.into()), label: tr.text(word, None) }).collect();
            }
        }
        // The Bookmarks page's own: its categories' looks.
        "bookmarks" => {
            tag_looks(&mut b, crate::looks::BOOKMARK, tr);
        }
        "porch" => {
            // Which projects have their lane here; each is made, renamed and routed in Projects.
            if let Some(store) = store.filter(|s| !s.projects.is_empty()) {
                b.group = tr.text("set-projects-group", None);
                // An archived project is put away: no choice of its own here (`projects::State::Archived`).
                let offered = || store.projects.iter().filter(|c| c.state() != crate::projects::State::Archived);
                let shown = offered().filter(|c| !config.porch.hidden_projects.contains(&c.id)).map(|c| c.id.clone()).collect();
                let s = b.push("porch.projects", "porch-projects", Kind::Picks, SettingValue::Texts(shown));
                s.choices = offered().map(|c| Choice { value: SettingValue::Text(c.id.clone()), label: c.title.clone() }).collect();
            }
            // The paper letters' settings are on the Letters page, with the letters (docs/porch.md, "Paper letters").
            // The calls your phones declined, on the Porch of every device (docs/porch.md, "Calls declined").
            b.group = tr.text("set-calls-group", None);
            b.push("porch.calls", "porch-calls", Kind::Bool, SettingValue::Bool(config.porch.calls));
            // The voicemail threshold: which calls of yours reached them, for the Porch's list and the
            // rules about calls (the tasks a call makes are the presets', the Rules page).
            let seconds = crate::calls::threshold(config);
            let mut offered = crate::calls::VOICEMAIL_SECONDS.to_vec();
            if !offered.contains(&seconds) {
                offered.push(seconds);
                offered.sort_unstable();
            }
            let s = b.push("porch.voicemail_seconds", "porch-voicemail-seconds", Kind::Choice, SettingValue::Int(i64::from(seconds)));
            s.choices = offered
                .iter()
                .map(|n| Choice {
                    value: SettingValue::Int(i64::from(*n)),
                    label: {
                        let mut args = crate::i18n::args();
                        args.set("seconds", *n);
                        tr.text("set-voicemail-seconds", Some(&args))
                    },
                })
                .collect();
            // How text reads is Settings ▸ Display's (every page with long text follows it).
            // Every lane, empty or not, in the order mail is sorted, each with how
            // mail lands there and what the Porch itself decides of it; a
            // project's lane is in its page. The senders you know decide the people's
            // lane (and let mail past the screener): set here alone, under it.
            // The rest belongs to its owner, said in the lane's help: an address's rank
            // and shield in Accounts, a project's routes in Projects, who is blocked in
            // What reaches you, the automatic senders' words in Settings ▸ Words.
            b.group = tr.text("set-sorting", None);
            b.note(tr.text("rule-order", None), Vec::new());
            // Each lane's rules but those that say where another page's setting is (an address's
            // shield and rank, who is blocked, the spam filter's verdicts): the lane's help says
            // them, by its mail; a settings panel holds only what it sets (24 November 2026).
            let elsewhere: Vec<String> = crate::view::RULES_ELSEWHERE.iter().map(|id| tr.text(id, None)).collect();
            for lane in crate::view::lanes(config, store, tr).into_iter().filter(|l| !l.key.starts_with("project:")) {
                b.group = lane.title.clone();
                b.note(lane.about, lane.rules.into_iter().filter(|rule| !elsewhere.contains(rule)).collect());
                if lane.key == "people" {
                    b.push("known", "known", Kind::Senders, known());
                }
            }
        }
        "mail" => {
            // "By conversation" is each list's own, in its title's menu (MailPage.qml, 9 December 2026).
            // The people's pictures (`faces`): Gravatar, and the networks the web's pictures come over.
            b.group = tr.text("set-pictures-group", None);
            // The pictures of the network inside a message (docs/client.md, "Pictures"): ask, always or never,
            // each said in the help; the senders said "always" for are kept with it (`mail.images_from`).
            let s = b.push("mail.images", "mail-images", Kind::Choice, SettingValue::Text(config.mail.images().to_string()));
            s.choices = ["ask", "always", "never"].iter().map(|v| Choice { value: SettingValue::Text((*v).to_string()), label: tr.text(&format!("set-mail-images-{v}"), None) }).collect();
            // The senders said "always" for, each taken back by its ×; its row also lets a
            // change set over the list as it is now keep another device's additions (review S8).
            b.push("mail.images_from", "mail-images-from", Kind::Senders, SettingValue::Texts(config.mail.images_from.clone()));
            b.push("mail.gravatar", "mail-gravatar", Kind::Bool, SettingValue::Bool(config.mail.gravatar()));
            let s = b.push("mail.pictures_network", "mail-pictures-network", Kind::Choice, SettingValue::Text(if config.mail.pictures_on(true) { "any" } else { "unmetered" }.to_string()));
            s.choices = ["unmetered", "any"].iter().map(|v| Choice { value: SettingValue::Text((*v).to_string()), label: tr.text(&format!("set-mail-pictures-network-{v}"), None) }).collect();
            // How often mail is fetched is Accounts' (each address's own beside the default).
            // The mail filters: one list for every address, their own block.
            b.group = tr.text("set-filters-group", None);
            b.push("mail.filter", "filters", Kind::Filters, SettingValue::Text(String::new()));
            // Sioul's own spam filter: what it does with each verdict (the
            // matrix), how sure it must be.
            b.group = tr.text("set-spam-group", None);
            let actions = config.spam.actions();
            let cells = crate::spam::Class::ALL.iter().map(|c| format!("{}:{}", c.as_str(), actions.of(*c).as_str())).collect();
            let s = b.push("spam.actions", "spam-actions", Kind::Radios, SettingValue::Texts(cells));
            s.rows = crate::spam::Class::ALL.iter().map(|c| Choice { value: SettingValue::Text(c.as_str().into()), label: tr.text(&format!("set-spam-class-{}", c.as_str()), None) }).collect();
            s.choices = crate::spam::Action::ALL.iter().map(|a| Choice { value: SettingValue::Text(a.as_str().into()), label: tr.text(&format!("set-spam-action-{}", a.as_str()), None) }).collect();
            // Its fourth row: proven mail your provider called spam (`spam::vouched`), its own choices.
            let s = b.push("spam.proven", "spam-proven", Kind::Radios, SettingValue::Texts(vec![format!("proven:{}", config.spam.proven().as_str())]));
            s.rows = vec![Choice { value: SettingValue::Text("proven".into()), label: tr.text("set-spam-proven-row", None) }];
            s.choices = crate::spam::vouched::Proven::ALL.iter().map(|p| Choice { value: SettingValue::Text(p.as_str().into()), label: tr.text(&format!("set-spam-proven-{}", p.as_str()), None) }).collect();
            // Saying Spam also leaves its list, when it offers one click (docs/client.md, "Unsubscribing").
            b.push("mail.leave_on_spam", "mail-leave-on-spam", Kind::Bool, SettingValue::Bool(config.mail.leave_on_spam()));
            let (spam, unsure) = config.spam.thresholds();
            let hundredths = |t: f32| (f64::from(t) * 100.0).round() / 100.0;
            // Shown as percentages ("%"); each stops a point short of the other: unsure stays below spam.
            let s = b.push("spam.threshold_spam", "spam-threshold", Kind::Float, SettingValue::Float(hundredths(spam)));
            Builder::range(s, (hundredths(unsure) + 0.01).max(0.5), 0.99, 0.01, "%");
            let s = b.push("spam.threshold_unsure", "spam-unsure", Kind::Float, SettingValue::Float(hundredths(unsure)));
            Builder::range(s, 0.05, (hundredths(spam) - 0.01).min(0.95), 0.01, "%");
            // Its training, on every device (docs/spam-filter.md, "Every device trains its own").
            b.push("spam.filter", "spam-filter", Kind::Spam, SettingValue::Text(String::new()));
            // Mail's topics: the list, their seeds and rules, the groups Sioul noticed (docs/topics.md).
            b.group = tr.text("topics-settings", None);
            b.push("topics.list", "topics", Kind::Topics, SettingValue::Text(String::new()));
            // How a message reads is Settings ▸ Display's.
            // The lists you left from a message, newest first: kept on this device (`unsubscribe::Record`).
            let mut left = crate::unsubscribe::Record::load(&crate::unsubscribe::Record::default_path()).lists;
            // The lists of the mail you called spam, above them: with no list left yet the
            // block names the section itself, and shows nothing while it has nothing to offer.
            b.group = if left.is_empty() { String::new() } else { tr.text("unsubscribed-group", None) };
            b.push("mail.leave_spam", "leave-spam", Kind::LeaveSpam, SettingValue::Text(String::new()));
            if !left.is_empty() {
                left.sort_by_key(|l| std::cmp::Reverse(l.at));
                let zone = crate::zone::current();
                let today = jiff::Timestamp::now().to_zoned(zone.clone()).date();
                let lines = left
                    .iter()
                    .map(|l| {
                        let mut args = crate::i18n::args();
                        args.set("list", l.name.clone());
                        args.set("date", jiff::Timestamp::from_second(l.at).map(|t| tr.day_in(t.to_zoned(zone.clone()).date(), today)).unwrap_or_default());
                        args.set("way", tr.text(&format!("unsubscribe-way-{}", l.way), None));
                        tr.text("unsubscribed-line", Some(&args))
                    })
                    .collect();
                b.note(tr.text("unsubscribed-note", None), lines);
            }
        }
        // Who is in which circle, a fold of Settings ▸ What reaches you:
        // three lists (Safe, Restricted, Blocked); the people placed on them; the
        // groups of your contacts (their cards' categories), each on a list or none.
        // Your contacts are everyone in your address books, with nothing to set:
        // the list of them and the choice of them leave the page. The lines
        // `neutral-senders.txt` holds keep being read (`porch::Senders`), so that
        // nothing changes for someone set so, and stay in view (review C1): the
        // addresses, numbers and domains named there in one line, shown only
        // when there are some, to read and remove; a card or a group on it shows
        // as what it is, "Your contacts", never "No list". A sheet and unblocking
        // may still write there (`reaches::person_change`, `porch::unblock`):
        // what they write appears in that line.
        "senders" => {
            for (key, id, path) in [("safe", "safe", config.safe_senders_path()), ("restricted", "restricted", config.restricted_senders_path()), ("blocked", "blocked-all", config.blocked_senders_path())] {
                // Addresses and patterns, then numbers as written.
                let list = SenderList::load(&path);
                b.push(key, id, Kind::Senders, SettingValue::Texts(list.entries().into_iter().chain(list.numbers().iter().cloned()).collect()));
            }
            let named = SenderList::load(&config.neutral_senders_path());
            let named: Vec<String> = named.entries().into_iter().chain(named.numbers().iter().cloned()).collect();
            if !named.is_empty() {
                let mut args = crate::i18n::args();
                args.set("n", named.len());
                let s = b.push("neutral", "sender-named-contacts", Kind::Senders, SettingValue::Texts(named));
                s.label = tr.text("set-sender-named-contacts", Some(&args));
            }
            let senders = crate::porch::Senders::load(config);
            // No list, Safe, Restricted, Blocked: your contacts are no choice. A group or a card
            // on the list of your contacts (an older page, a sheet) shows so, with that choice
            // too, so that No list takes it off.
            let choices = |none: &str, named: bool| -> Vec<Choice> {
                std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text(none, None) })
                    .chain(crate::porch::Standing::ALL.iter().filter(|l| named || **l != crate::porch::Standing::Neutral).map(|l| Choice { value: SettingValue::Text(l.as_str().into()), label: tr.text(&format!("sender-one-{}", l.as_str()), None) }))
                    .collect()
            };
            let shown = |standing: Option<crate::porch::Standing>| standing.map_or("", |s| s.as_str());
            // The people placed on a list themselves (their card): changed here or on their card.
            let mut cards: Vec<String> = Vec::new();
            for list in [&senders.safe, &senders.neutral, &senders.restricted, &senders.blocked] {
                for uid in list.cards() {
                    if !cards.contains(uid) {
                        cards.push(uid.clone());
                    }
                }
            }
            if !cards.is_empty() {
                b.group = tr.text("set-sender-people-group", None);
                b.note(tr.text("set-sender-people-note", None), Vec::new());
                let mut named: Vec<(String, String)> = cards
                    .into_iter()
                    .map(|uid| {
                        let name = senders.contacts.find(&uid).and_then(|i| senders.contacts.card(i)).map(|c| c.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| tr.text("sender-card-elsewhere", None));
                        (name, uid)
                    })
                    .collect();
                named.sort_by_key(|(name, _)| crate::text::fold(name).into_iter().collect::<String>().to_lowercase());
                for (name, uid) in named {
                    let standing = shown(senders.card_standing(&uid));
                    let s = b.push(&format!("{}{uid}", crate::porch::CONTACT), "sender-person", Kind::Choice, SettingValue::Text(standing.into()));
                    s.label = name;
                    s.help = String::new();
                    s.choices = choices("sender-no-choice", standing == crate::porch::Standing::Neutral.as_str());
                }
            }
            // The groups of your contacts, those in use and those on a list.
            let mut names = senders.contacts.names();
            for list in [&senders.safe, &senders.neutral, &senders.restricted, &senders.blocked] {
                for name in list.categories() {
                    if !names.iter().any(|n| crate::porch::category_key(n) == crate::porch::category_key(name)) {
                        names.push(name.clone());
                    }
                }
            }
            if !names.is_empty() {
                b.group = tr.text("set-sender-categories-group", None);
                b.note(tr.text("set-sender-categories-note", None), Vec::new());
                for name in names {
                    let standing = shown(senders.category_standing(&name));
                    let s = b.push(&format!("{}{name}", crate::porch::CATEGORY), "sender-category", Kind::Choice, SettingValue::Text(standing.into()));
                    s.label = name;
                    s.help = String::new();
                    s.choices = choices("sender-no-list", standing == crate::porch::Standing::Neutral.as_str());
                }
            }
        }
        // What all addresses share, in Accounts ▸ Your accounts: how often their mail is
        // fetched, beside how far back it reaches (each address's card may say its own:
        // `account.<id>.fetch_minutes`), then, under them, the key for the AI that reads
        // hostile mail. The key `fetch_minutes` is the one Mail ⚙ wrote before 24 November
        // 2026: nothing moves in the file.
        "accounts" => {
            let s = b.push("fetch_minutes", "fetch-minutes", Kind::Int, int(config.fetch_minutes, crate::config::DEFAULT_FETCH_MINUTES));
            Builder::range(s, 1.0, 240.0, 1.0, "min");
            b.group = tr.text("set-ai-group", None);
            b.ai_key(config);
        }
        "agenda" => {
            // What each agenda is, then which of them are compared for conflicts (several agendas, 4 November 2026).
            // Your agendas even while there is none: the first is made there, or subscribed to.
            b.push("agendas", "agendas", Kind::Agendas, SettingValue::Text(String::new()));
            if !crate::vdir::collections(crate::vdir::Kind::Calendars).is_empty() {
                // Below your agendas, what you give of your time and to whom (design-availability-sharing §4).
                if config.accounts.iter().any(crate::config::Account::is_dav) {
                    b.push("availability", "availability", Kind::Availability, SettingValue::Text(String::new()));
                }
                b.push("children_events", "children-events", Kind::ChildrenEvents, SettingValue::Text(String::new()));
                b.push("conflicts", "conflicts", Kind::Conflicts, SettingValue::Text(String::new()));
            }
            // Calendars are renamed and removed on their line in Your agendas, alone.
            // Where a new event goes, chosen here (until then the first that takes events).
            let writable: Vec<Choice> = crate::vdir::collections(crate::vdir::Kind::Calendars)
                .into_iter()
                .filter(|c| !c.read_only && c.takes("VEVENT") && !crate::agendas::is_mirror(config, &c.account, &c.id))
                .map(|c| Choice { value: SettingValue::Text(format!("{}/{}", c.account, c.id)), label: c.label(config, tr) })
                .collect();
            let s = b.push("agenda.calendar", "agenda-calendar", Kind::Choice, SettingValue::Text(config.agenda.calendar.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-agenda-calendar-first", None) }).chain(writable).collect();
            s.places = places_of(&s.choices, crate::vdir::Kind::Calendars, config, tr);
            let s = b.push("agenda.day_start", "day-start", Kind::Int, int(config.agenda.day_start, 7));
            Builder::range(s, 0.0, 12.0, 1.0, "h");
            // The only time ever kept between two events besides each event's own Before and After (22 October 2026).
            let s = b.push("agenda.between", "agenda-between", Kind::Int, int(config.agenda.between, 0));
            Builder::range(s, 0.0, 120.0, 5.0, "min");
            // How long a new event lasts, made from the timeline's "+" or the form (5 November 2026).
            let s = b.push("agenda.new_event", "agenda-new-event", Kind::Int, int(config.agenda.new_event, 30));
            Builder::range(s, 5.0, 240.0, 5.0, "min");
            // An event's reminder before it, counted before its margin; each event may say its
            // own (docs/reminders.md). Its one place is Settings ▸ Reminders (the owner's answer of
            // 16 December 2026 on the reminders model, 2A): its door here.
            b.door("reminders.before_event", "reminders-before");
            // What is typed in a place sent to suggest addresses (5 November 2026): on unless said off.
            b.push("agenda.suggest_addresses", "agenda-suggest-addresses", Kind::Bool, SettingValue::Bool(config.agenda.suggests_addresses()));
            // Even once the last agenda is removed: its copy is the way back.
            b.push("removed_copies", "removed-copies", Kind::RemovedCopies, SettingValue::Text(String::new()));
            // The time zone is Settings ▸ Hours' (it decides today and every time said, on every page).
            b.group = tr.text("set-category-looks", None);
            // Events' and tasks' categories, their icons and colours (docs/looks.md): one set for
            // both, Tasks ⚙'s too (its key there "looks.category").
            b.push("looks.category.events", "category-looks", Kind::TagLooks, SettingValue::Text(crate::looks::CATEGORY.to_string()));
        }
        "tasks" => {
            let office = config.office_hours().iter().map(|w| WindowValue { day: w.day.clone(), start: w.start.clone(), end: w.end_text(), minutes: 0, place: None }).collect();
            b.push("office_hours", "office-hours", Kind::Windows, SettingValue::Windows(office));
            let kinds = config.task_kinds(tr).into_iter().map(|(id, label)| crate::config::NamedValue { id, label, ..Default::default() }).collect();
            b.push("tasks.kind", "task-kinds", Kind::Kinds, SettingValue::Named(kinds));
            // The lists that hold only tasks: renamed and removed here, their one place (24 November
            // 2026), as Your agendas did it (a dated copy first); a calendar that takes events too is
            // Your agendas'. None on this device, no row.
            if crate::vdir::collections(crate::vdir::Kind::Calendars).iter().any(|c| c.takes("VTODO") && !c.takes("VEVENT")) {
                b.push("task_lists", "task-lists", Kind::TaskLists, SettingValue::Text(String::new()));
            }
            let s = b.push("tasks.estimate", "task-estimate", Kind::Int, int(config.tasks.estimate, crate::plan::Settings::default().default_estimate));
            Builder::range(s, 5.0, 240.0, 5.0, "min");
            let s = b.push("tasks.list", "task-list", Kind::Choice, SettingValue::Text(config.tasks.list.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-task-list-first", None) })
                .chain(lists.iter().map(|(id, name)| Choice { value: SettingValue::Text(id.clone()), label: name.clone() }))
                .collect();
            s.places = places_of(&s.choices, crate::vdir::Kind::Calendars, config, tr);
            // A new task's domain in its form: the hours within its list, or its list's whole (areas.rs, `NewTaskArea`).
            let s = b.push("tasks.new_area", "task-new-area", Kind::Choice, SettingValue::Text(config.tasks.new_area().id().to_string()));
            s.choices = [crate::areas::NewTaskArea::Hours, crate::areas::NewTaskArea::List].iter().map(|a| Choice { value: SettingValue::Text(a.id().to_string()), label: tr.text(&format!("set-task-new-area-{}", a.id()), None) }).collect();
            // Where a task pinned to a time goes, as an event (docs/tasks.md, "Pinned to a time").
            let calendars: Vec<Choice> = crate::vdir::collections(crate::vdir::Kind::Calendars)
                .into_iter()
                .filter(|c| !c.read_only && c.takes("VEVENT") && !crate::agendas::is_mirror(config, &c.account, &c.id))
                .map(|c| Choice { value: SettingValue::Text(format!("{}/{}", c.account, c.id)), label: c.label(config, tr) })
                .collect();
            let s = b.push("tasks.blocks", "task-blocks", Kind::Choice, SettingValue::Text(config.tasks.blocks.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-task-blocks-own", None) }).chain(calendars).collect();
            s.places = places_of(&s.choices, crate::vdir::Kind::Calendars, config, tr);
            b.push("tasks.block_alarms", "task-block-alarms", Kind::Bool, SettingValue::Bool(config.tasks.block_alarms));
            // « La journée » (bullet journal 15o): where its pages go in the notes, and what Enter does there.
            b.push("days_folder", "days-folder", Kind::Text, SettingValue::Text(config.days_folder.clone().unwrap_or_else(|| crate::days::FOLDER.to_string())));
            let s = b.push("days_enter", "days-enter", Kind::Choice, SettingValue::Text(config.days_enter.clone().unwrap_or_else(|| "line".into())));
            s.choices = [("line", "set-days-enter-line"), ("task", "set-days-enter-task")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            // A wait after a step done told once it is over (docs/reminders.md): its door, the row in Settings ▸ Reminders.
            b.door("reminders.waits", "reminders-waits");
            // What « Par temps sec » means (conditions §1.2): set once, each unsaid its default.
            b.group = tr.text("set-dry-group", None);
            let usual = crate::conditions::DryLimits::default();
            let dry = &config.tasks.dry;
            let s = b.push("tasks.dry.rain_chance", "dry-rain-chance", Kind::Int, SettingValue::Int(i64::from(dry.rain_chance.unwrap_or(usual.rain_chance))));
            Builder::range(s, 0.0, 100.0, 5.0, "%");
            let s = b.push("tasks.dry.rain_mm", "dry-rain-mm", Kind::Int, SettingValue::Int(i64::from(dry.rain_mm.unwrap_or(usual.rain_mm as u32))));
            Builder::range(s, 0.0, 50.0, 1.0, "mm");
            // Its unit says it all: no sentence under it (review 20, R20-9.6).
            s.help.clear();
            let s = b.push("tasks.dry.min_temperature", "dry-min-temperature", Kind::Int, SettingValue::Int(i64::from(dry.min_temperature.unwrap_or(usual.min_temperature as i32))));
            Builder::range(s, -30.0, 40.0, 1.0, "°C");
            s.help.clear();
            let s = b.push("tasks.dry.gusts", "dry-gusts", Kind::Int, SettingValue::Int(i64::from(dry.gusts.unwrap_or(usual.gusts as u32))));
            Builder::range(s, 0.0, 200.0, 5.0, "km/h");
            s.help.clear();
            // How the person goes, and how fast (docs/tasks.md, "Trips"): none said, no way is worked
            // out. The speed is asked only for the way said.
            b.group = tr.text("set-travel-group", None);
            let travel = &config.travel;
            let way = travel.way.as_deref().and_then(crate::anchors::Way::parse);
            let s = b.push("travel.way", "travel-way", Kind::Choice, SettingValue::Text(way.map(|w| w.id().to_string()).unwrap_or_default()));
            let ways = crate::anchors::Way::ALL.into_iter().map(|w| Choice { value: SettingValue::Text(w.id().into()), label: tr.text(&format!("journey-way-{}", w.id()), None) });
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-travel-way-unsaid", None) }).chain(ways).collect();
            if let Some(way) = way.filter(|w| w.when_wanted()) {
                let ways = crate::ways::Ways::load_here();
                let paced = ways.paced(travel);
                let s = b.push(&format!("travel.speed.{}", way.id()), "travel-speed", Kind::Int, SettingValue::Int(i64::from(paced.speed.of(way))));
                Builder::range(s, 1.0, 130.0, 1.0, "km/h");
                // The speed the person's own ways say (`ways::Ways::speed`): used until they say one.
                if let Some(speed) = ways.speed(way, travel.detour()) {
                    let mut args = crate::i18n::args();
                    args.set("speed", speed);
                    s.help = format!("{} {}", s.help, tr.text("set-travel-speed-own", Some(&args)));
                }
                // Under the open sky alone: a car minds neither the rain nor the dark.
                if matches!(way, crate::anchors::Way::Walk | crate::anchors::Way::Bike) {
                    b.push("travel.dry", "travel-dry", Kind::Bool, SettingValue::Bool(travel.dry));
                    b.push("travel.daylight", "travel-daylight", Kind::Bool, SettingValue::Bool(travel.daylight));
                }
            }
            // What a day holds, as the plan learns it from your days (docs/capacity.md).
            b.group = tr.text("set-planning-group", None);
            let s = b.push("planning.start", "planning-start", Kind::Choice, SettingValue::Text(config.planning.start.clone().unwrap_or_default()));
            s.choices = [("", "set-planning-start-as-now"), ("lighter", "set-planning-start-lighter"), ("much-lighter", "set-planning-start-much-lighter")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            let s = b.push("planning.window_days", "planning-window", Kind::Int, SettingValue::Int(i64::from(config.planning.window())));
            Builder::range(s, f64::from(crate::capacity::WINDOW_LEAST), f64::from(crate::capacity::WINDOW_MOST), 1.0, "");
            s.unit = tr.text("set-planning-window-unit", None);
            b.push("planning.even_days", "planning-even", Kind::Bool, SettingValue::Bool(config.planning.even_days));
            b.push("planning.gain_slots", "planning-gain-slots", Kind::Bool, SettingValue::Bool(config.planning.gain_slots()));
            // How the plan follows changes: adaptive (unsaid) or steady, today's order kept (docs/tasks.md).
            let pace = if config.planning.steady() { "steady" } else { "" };
            let s = b.push("planning.pace", "planning-pace", Kind::Choice, SettingValue::Text(pace.to_string()));
            s.choices = [("", "set-planning-pace-adaptive"), ("steady", "set-planning-pace-steady")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            // What a task is for, by its categories (docs/areas.md): the hours it comes in.
            b.group = tr.text("set-task-areas-group", None);
            // Your lists, else those of the languages in use (`words.tasks`).
            let tasks = &crate::words::Words::of(config).tasks;
            b.push("quiet.work", "quiet-work", Kind::Words, SettingValue::Texts(tasks.work.clone()));
            b.push("quiet.personal", "quiet-personal", Kind::Words, SettingValue::Texts(tasks.personal.clone()));
            // Tasks' and events' categories, their icons and colours (docs/looks.md): one set for both.
            b.group = tr.text("set-category-looks", None);
            b.push("looks.category", "category-looks", Kind::TagLooks, SettingValue::Text(crate::looks::CATEGORY.to_string()));
            // GitHub's issues come through its extension now (Settings ▸ Extensions):
            // where Sioul's own connector was on, one line that invites, with Enable,
            // which moves its list, its switches and its token there (docs/github.md).
            if config.github.enabled {
                b.group = tr.text("set-code-group", None);
                b.push("github.move", "github-move", Kind::Action, SettingValue::Bool(false));
            }
        }
        // The Notes page's own: the notes folder first (this device's own, `case_store`),
        // your Markdown notes, which stay yours; then where new notes go.
        "notes" => {
            b.group = tr.text("set-files-group", None);
            b.push("case_store", "notes-root", Kind::Folder, SettingValue::Text(config.notes_root.clone().unwrap_or_default()));
            // On a phone: the notes in the shared Documents folder, which other apps read, once
            // Android gives its access (the window asks it first); nothing moves either way
            // (docs/notes-folder.md, "On a phone").
            if let Some(phone) = crate::config::Phone::here() {
                let there = config.notes_root_path().is_some_and(|notes| notes == phone.documents_notes());
                b.push("notes_documents", "notes-documents", Kind::Bool, SettingValue::Bool(there));
            }
            // The projects' file under its first name: renamed only when you say
            // so (`projects::rename_file`); with both names there, which one is read,
            // where Sioul's lists are (the notes folder until they moved: `Config::records_root`).
            if let Some(root) = config.records_root() {
                if crate::projects::only_old_in(&root) {
                    b.push("projects.rename", "projects-rename", Kind::Action, SettingValue::Bool(false));
                } else if crate::projects::both_in(&root) {
                    b.state(tr.text("set-projects-both", None));
                }
            }
            b.push("notes_folder", "notes-folder", Kind::Text, SettingValue::Text(config.notes_folder.clone().unwrap_or_else(|| "notes".into())));
            tag_looks(&mut b, crate::looks::NOTE, tr);
        }
        "sites" => {
            // colour: the sites in the screen's own colours, and calmer colours (docs/colour.md);
            // the window says which profile, and leaves both out on a phone (backend.rs), whose
            // sites open in the browser. Kept in the configuration, shared with the settings.
            b.group = tr.text("set-sites-colours-group", None);
            b.push("screen_colours", "screen-colours", Kind::Bool, SettingValue::Bool(config.screen_colours.unwrap_or(true)));
            let s = b.push("calmer_colours", "calmer-colours", Kind::Choice, SettingValue::Text(config.calmer_colours.clone().unwrap_or_default()));
            s.choices = [("", "set-calmer-colours-off"), ("little", "set-calmer-colours-little"), ("more", "set-calmer-colours-more"), ("grey", "set-calmer-colours-grey")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            // Bitwarden is Accounts' alone (the password manager's card): no line here about it
            // (one canonical place per setting, 24 November 2026); a fill without an account
            // says so, with a button to the card (SitesPage.qml).
        }
        // Bitwarden, one vault for the whole app: the password manager's card at the
        // top of Accounts ▸ Your accounts (`VaultCard.qml`). Sites fills logins from
        // it, the account forms take passwords from it. Kept in `[bitwarden]` of the
        // configuration, shared with the other settings; the vault itself never.
        "bitwarden" => {
            b.push("bitwarden.email", "bitwarden-email", Kind::Text, SettingValue::Text(config.bitwarden.email.clone().unwrap_or_default()));
            b.push("bitwarden.server", "bitwarden-server", Kind::Text, SettingValue::Text(config.bitwarden.server.clone().unwrap_or_default()));
            // The vault as it is now, with Unlock and Lock, and a lock after a time without
            // use, as Bitwarden's own apps offer (decided 3 November 2026): never by default.
            if config.bitwarden.email.as_deref().is_some_and(|e| !e.trim().is_empty()) {
                b.push("bitwarden_vault", "bitwarden-vault", Kind::Vault, SettingValue::Bool(false));
            }
            let lock = config.bitwarden.lock_after.unwrap_or(0);
            let mut times = crate::config::BITWARDEN_LOCK_AFTER.to_vec();
            if !times.contains(&lock) {
                times.push(lock);
                times.sort_unstable();
            }
            let s = b.push("bitwarden.lock_after", "bitwarden-lock-after", Kind::Choice, SettingValue::Int(i64::from(lock)));
            s.choices = times.iter().map(|m| Choice { value: SettingValue::Int(i64::from(*m)), label: {
                let mut args = crate::i18n::args();
                args.set("minutes", *m);
                tr.text("set-bitwarden-lock-time", Some(&args))
            } }).collect();
        }
        // The Texts page's own, on a device without telephony (docs/texts.md): the
        // multimedia messages sent from here, this device's own (`texts.toml`).
        "texts" => {
            b.said("texts.sending", Kind::TextsSending, tr.text("texts-sending-title", None), String::new(), SettingValue::Text(String::new()));
        }
        // The Money page's: the door to the reminder before a planned payment (docs/reminders.md).
        "money" => {
            b.door("reminders.payment_days", "reminders-payment");
        }
        "contacts" => {
            // The address books' own block (wave D), under its heading: their lines, made, renamed, merged, removed, shared.
            b.group = tr.text("set-address-books", None);
            b.push("addressbooks", "address-books", Kind::AddressBooks, SettingValue::Text(String::new()));
            // Where a new contact goes (28 November 2026): as events' and tasks' (Agenda ⚙, Tasks ⚙).
            let s = b.push("contacts.book", "contacts-book", Kind::Choice, SettingValue::Text(config.contacts.book.clone().unwrap_or_default()));
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-contacts-book-usual", None) })
                .chain(crate::contacts::writable_books().into_iter().map(|c| Choice { value: SettingValue::Text(format!("{}/{}", c.account, c.id)), label: c.label(config, tr) }))
                .collect();
            s.places = places_of(&s.choices, crate::vdir::Kind::Contacts, config, tr);
            // The changes to many contacts of the last thirty days, each undone (review F2), under its own heading.
            b.group = tr.text("books-batches", None);
            b.push("contacts.batches", "contacts-batches", Kind::ContactBatches, SettingValue::Text(String::new()));
            // The map's search service, for the map and the lookups alike, under its heading
            // (review of 20 November 2026, 10): what it does said first, then its field.
            b.group = tr.text("set-map-search-group", None);
            // Its value the address asked ("none" when it is off), its two buttons OpenStreetMap's and None.
            let shown = match crate::mapsearch::service(&config.map) {
                crate::mapsearch::Service::At(address) => address,
                crate::mapsearch::Service::Off => crate::mapsearch::NONE.to_string(),
            };
            let s = b.push(crate::mapsearch::KEY, "map-search", Kind::MapSearch, SettingValue::Text(shown));
            s.choices = [(crate::mapsearch::DEFAULT, "map-search-default"), (crate::mapsearch::NONE, "map-search-none")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            if let crate::mapsearch::Service::At(address) = crate::mapsearch::service(&config.map)
                && crate::mapsearch::waiting(&crate::config::state_dir(), crate::zone::now().date(), &address)
            {
                b.state(tr.text("map-search-waiting", None));
            }
            // Public services' hours (France, decided 15 December 2026): the one switch of the rules' presets
            // H.1 to H.4, under its heading, its sentence saying what is sent and where.
            b.group = tr.text("set-public-hours-group", None);
            b.push(crate::wiring::declare::PUBLIC_HOURS_SWITCH, "contacts-public-hours", Kind::Bool, SettingValue::Bool(config.contacts.public_hours()));
            b.group = tr.text("set-contacts-more-group", None);
            b.push("map.geocode", "map-geocode", Kind::Bool, SettingValue::Bool(config.map.geocode));
            b.push("map.tiles", "map-tiles", Kind::Text, SettingValue::Text(config.map.tiles.clone().unwrap_or_default()));
            // The country of numbers written without one: "04 65…" found as "+33 4 65…" (phones.rs).
            let s = b.push("contacts.region", "phone-region", Kind::Choice, SettingValue::Text(config.contacts.region.clone().unwrap_or_default()));
            s.choices = phone_regions(tr);
            tag_looks(&mut b, crate::looks::GROUP, tr);
        }
        // Sioul as a whole: what belongs to no single page.
        "parameters" | "general" => {
            b.section = "look".into();
            b.group = tr.text("set-look-group", None);
            let s = b.push("language", "language", Kind::Choice, SettingValue::Text(config.language.clone().unwrap_or_default()));
            s.choices = [("", "set-language-system"), ("fr", "set-language-fr"), ("en", "set-language-en")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            let s = b.push("theme", "theme", Kind::Choice, SettingValue::Text(config.theme.clone().unwrap_or_default()));
            s.choices = [("", "set-theme-system"), ("light", "set-theme-light"), ("dark", "set-theme-dark")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            // The whole window's font: the system's, or one of the two Sioul carries for
            // whoever reads more easily with them (17 December 2026; the app's `faces`).
            let s = b.push("reading.face", "face", Kind::Choice, SettingValue::Text(config.reading.face().into()));
            s.choices = crate::config::Reading::FACES.iter().map(|v| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(&format!("set-face-{v}"), None) }).collect();
            // The places' names beside their icons, for whoever reads words more easily (main.qml).
            b.push("places_named", "places-named", Kind::Bool, SettingValue::Bool(config.places_named));
            // Passwords shown as they are typed, for whoever needs to see them (the window keeps it, per computer).
            b.push("passwords_shown", "passwords-shown", Kind::Bool, SettingValue::Bool(false));
            // How long text reads (notes, mail, a task's notes, the Porch's reader): every page
            // with long text follows it, so it is here alone (24 November 2026; the Porch's,
            // Mail's and the Notes page's "Aa" copies gone, its keys as they were).
            b.group = tr.text("ui-reading", None);
            reading(&mut b, config);
            // How the lists' rows look, this device's own (the mail rows' design, 16 December 2026).
            b.group = tr.text("set-rows-group", None);
            rows(&mut b, config, tr);
            // The air beside the weather of the status line, on every page: its one place
            // (docs/weather.md); the place itself is chosen at the weather.
            b.group = tr.text("set-weather-group", None);
            b.push("weather.air_quality", "weather-air", Kind::Bool, SettingValue::Bool(config.weather.air()));
            // The sites' colours are the Sites page's own, behind its ⚙ (only it reads them).
            // What this device is for what follows you (`device_kind`, docs/android.md,
            // "Tablets"), this device's own: its one place is this device's card in Settings ▸
            // Devices, which reads the row by its key (DevicesTab.qml's `kindRow`); its section
            // "device" is no tab's, so that no tab draws it a second time. "" as the system
            // says, which the window names (backend.rs: Android's width is the app's to read).
            b.section = "device".into();
            b.group = String::new();
            let s = b.push("device_kind", "device-kind", Kind::Choice, SettingValue::Text(config.device_kind.clone().unwrap_or_default()));
            let found = crate::device_kind::DeviceKind::guessed(cfg!(target_os = "android"), None);
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: device_kind_found(tr, found) })
                .chain(crate::device_kind::DeviceKind::ALL.iter().map(|kind| Choice { value: SettingValue::Text(kind.word().to_string()), label: tr.text(&format!("set-device-kind-{}", kind.word()), None) }))
                .collect();
            // The notes folder is the Notes page's (its ⚙), the sharing Settings' own
            // tab ("files", its id kept for older links: SharePanel.qml).
            // Notes, papers and letters on your server, as plain files or sealed in the
            // sharing (docs/database.md, "Plain files on your server"): that tab's, above
            // the sharing between devices, since they go one way or the other.
            b.section = "files".into();
            b.group = tr.text("set-plain-group", None);
            let carry = if config.plain.plain() { "plain" } else { "sealed" };
            let s = b.push("plain.carry", "plain-carry", Kind::Choice, SettingValue::Text(carry.into()));
            s.choices = [("plain", "set-plain-carry-plain"), ("sealed", "set-plain-carry-sealed")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            if config.plain.plain() {
                // A Nextcloud's account (its contacts and calendars), whose files the server keeps Nextcloud's way.
                let accounts: Vec<Choice> = config
                    .accounts
                    .iter()
                    .filter(|a| a.is_dav() && a.auth.as_deref() != Some("google") && a.url.as_deref().is_some_and(|u| u.contains("/remote.php/")))
                    .map(|a| Choice { value: SettingValue::Text(a.id.clone()), label: a.address.clone().unwrap_or_else(|| a.id.clone()) })
                    .collect();
                let s = b.push("plain.account", "plain-account", Kind::Choice, SettingValue::Text(config.plain.account.clone().unwrap_or_default()));
                s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-plain-account-none", None) }).chain(accounts).collect();
                if config.plain.account.as_deref().is_some_and(|a| !a.is_empty()) {
                    // Before the lists left the notes folder, nothing goes plain (the letters' list
                    // and texts sit in it then): said, the sharing carrying them sealed meanwhile.
                    if !config.storage.is_moved() {
                        b.state(tr.text("set-plain-not-moved", None));
                    }
                    for kind in ["notes", "papers", "letters"] {
                        b.push(&format!("plain.{kind}"), &format!("plain-{kind}"), Kind::Text, SettingValue::Text(config.plain.place(kind).unwrap_or_default()));
                    }
                    // Two folders there that overlap: the later does not go (the window's `plainsync::folders`).
                    let places: Vec<String> = ["notes", "papers", "letters"].iter().filter_map(|k| config.plain.place(k)).collect();
                    for (i, one) in places.iter().enumerate() {
                        for other in places.iter().skip(i + 1) {
                            let (a, c) = (one.to_lowercase(), other.to_lowercase());
                            if a == c || a.starts_with(&format!("{c}/")) || c.starts_with(&format!("{a}/")) {
                                let mut args = crate::i18n::args();
                                args.set("one", one.clone());
                                args.set("other", other.clone());
                                b.state(tr.text("set-plain-overlap", Some(&args)));
                            }
                        }
                    }
                }
                // Most files gone from one side at once: one card, and the person's word on it (`plain::decide`).
                let held: std::collections::BTreeMap<String, serde_json::Value> = crate::files::read(crate::config::state_dir().join("share").join("plain").join("held.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
                for (name, waiting) in held {
                    let side = if waiting["side"].as_str() == Some("here") { "here" } else { "there" };
                    let mut args = crate::i18n::args();
                    args.set("count", waiting["count"].as_u64().unwrap_or(0) as i64);
                    args.set("place", waiting["place"].as_str().unwrap_or_default().to_string());
                    b.state(tr.text(&format!("set-plain-held-{side}"), Some(&args)));
                    if waiting["decided"].as_str().is_none_or(str::is_empty) {
                        for word in ["remove", "restore"] {
                            b.push(&format!("plain.held.{name}.{word}"), &format!("plain-held-{side}-{word}"), Kind::Action, SettingValue::Bool(false));
                        }
                    }
                }
            }
            b.section = "hours".into();
            // The time zone this device shows (`zone::current`): its own, followed, or one chosen.
            // It decides today and every time said, on every page: Settings ▸ Hours' first row,
            // under no heading (it was Agenda ⚙'s before 24 November 2026: same key).
            b.group = String::new();
            let s = b.push("agenda.time_zone", "agenda-time-zone", Kind::Zone, SettingValue::Text(config.agenda.time_zone.clone().unwrap_or_default()));
            let device = crate::zone::device();
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("zone", crate::zone::name_of(&device, jiff::Timestamp::now()));
            s.choices = vec![Choice { value: SettingValue::Text(String::new()), label: tr.text("set-agenda-time-zone-device", Some(&args)) }];
            b.group = tr.text("set-hours-group", None);
            // The person's own places, by id, for where each range is usually spent and every other time.
            let book = crate::whereabouts::Book::of(&crate::persons::Persons::load(&crate::persons::Persons::default_path()).me);
            let by_id = |place: &str| book.resolve_or_away(place).unwrap_or(place).to_string();
            let places: Vec<Choice> = if book.is_empty() {
                Vec::new()
            } else {
                let each = book.places().iter().map(|p| p.id.as_str()).chain([crate::whereabouts::AWAY]).map(|id| Choice { value: SettingValue::Text(id.to_string()), label: book.said(id, tr) });
                std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-usual-place-unsaid", None) }).chain(each).collect()
            };
            let week = |windows: &[crate::window::AdminWindow]| SettingValue::Windows(windows.iter().map(|w| WindowValue { day: w.day.clone(), start: w.start.clone(), end: w.end_text(), minutes: 0, place: w.usual_place().map(&by_id) }).collect());
            // Working hours and hours for your own admin, each its own week; leisure
            // is every other time (docs/areas.md).
            let of = |kind: &str| config.windows.iter().filter(|w| w.kind() == kind).cloned().collect::<Vec<_>>();
            b.push("window", "windows", Kind::Windows, week(&of("work"))).choices = places.clone();
            b.push("window.admin", "windows-admin", Kind::Windows, week(&of("admin"))).choices = places.clone();
            // « Ménage »'s own week, in a list of its own (`[[household_window]]`, M2).
            // Greyed while no work or admin hours are set: alone, they change nothing (review 23).
            let household = b.push("window.household", "windows-household", Kind::Windows, week(&config.household_windows));
            (household.idle, household.choices) = (config.week_hours().is_empty(), places.clone());
            // Every other time's place (`whereabouts::Hours`): once the person has declared one.
            if !places.is_empty() {
                let outside = config.planning.outside_place.as_deref().unwrap_or_default();
                b.push("planning.outside_place", "outside-place", Kind::Choice, SettingValue::Text(by_id(outside))).choices = places;
            }
            // Time for you (docs/areas.md, "Time for you"): a third part under the two weeks,
            // what is kept for you; leisure stays every other time.
            b.group = tr.text("capacity-gain-slot", None);
            b.push("for_you", "for-you", Kind::ForYou, SettingValue::ForYou(config.for_you.clone()));
            // The usual meals, naps and night, under their own heading: every page reads
            // the time now (docs/health.md). Kept in the health file, never in this one.
            b.group = tr.text("needs-title", None);
            b.said("needs", Kind::Needs, tr.text("needs-title", None), tr.text("needs-help", None), SettingValue::Text(String::new()));
            b.group = tr.text("set-time-off-group", None);
            let off = config.time_off.iter().map(|t| crate::config::TimeOffValue { id: t.id.clone(), from: t.from.to_string(), until: t.until.to_string(), label: t.label.clone(), kind: t.kind.clone() }).collect();
            b.push("time_off", "time-off", Kind::TimeOff, SettingValue::TimeOff(off));
            // What reaches you, and when (docs/attention.md): the matrix is the tab's own
            // (`attention::grid`, the window's `reachesView`); these are the switches beside it.
            b.section = "attention".into();
            b.group = String::new();
            // New mail told at the times its row says, once per batch (docs/porch.md, "Notifications").
            b.push("reminders.mail", "reminders-mail", Kind::Bool, SettingValue::Bool(config.reminders.mail));
            b.push("reminders.mail_newsletters", "reminders-mail-newsletters", Kind::Bool, SettingValue::Bool(config.reminders.mail_newsletters));
            // What sites notified, gathered at the gathered times; the Sites row's switch.
            b.push("reminders.gather", "reminders-gather", Kind::Bool, SettingValue::Bool(config.reminders.gather));
            // How long informative notices last, one length for all (docs/notifications.md).
            let s = b.push("notices.informative_minutes", "notices-informative", Kind::Int, SettingValue::Int(i64::from(config.notices.minutes())));
            Builder::range(s, f64::from(crate::notice::SHORTEST), f64::from(crate::notice::LONGEST), 1.0, "min");
            // The times sites and other apps' automatons are gathered at (their cells say "gathered"):
            // under Sioul's own notices ▸ Sites and apps, on the page.
            b.push("reminders.gathered", "reminders-gathered", Kind::Words, SettingValue::Texts(config.reminders.gathered_times()));
            // Free time's "Nothing at all": its card's switch.
            b.push("free_time.nothing", "free-nothing", Kind::Bool, SettingValue::Bool(config.free_time.nothing));
            // What turns do-not-disturb on, on every device (docs/do-not-disturb.md).
            b.push("dnd.focus", "dnd-focus", Kind::Bool, SettingValue::Bool(config.dnd.focus));
            b.push("dnd.pauses", "dnd-pauses", Kind::Bool, SettingValue::Bool(config.dnd.pauses));
            b.push("dnd.sleep", "dnd-sleep", Kind::Bool, SettingValue::Bool(config.dnd.sleep));
            // The words Sioul looks for (docs/words.md): a tab of their own (`WordsTab.qml`).
            b.section = "words".into();
            words_rows(&mut b, config);
            // Reminders before dates; with the window closed, the window says (an entry started with the session).
            // Those of one page's things are behind that page's ⚙, each its own alone.
            b.section = "reminders".into();
            b.group = tr.text("set-reminders-group", None);
            // Sioul's automatic reminders, one list (docs/reminders.md, "Automatic reminders"; the
            // owner's answer 2A of 16 December 2026): each its switch and lead, in the order of
            // their declaration (`remindpresets::PRESETS`); the pages' ⚙ hold doors to them.
            for preset in crate::remindpresets::PRESETS {
                match preset.old {
                    Some("reminders.before_event") => before_event(&mut b, config),
                    Some("reminders.asked_days") => {
                        let s = b.push("reminders.asked_days", "reminders-asked", Kind::Int, SettingValue::Int(i64::from(config.reminders.asked_days)));
                        Builder::range(s, 0.0, 10.0, 1.0, "");
                    }
                    Some("reminders.waits") => {
                        b.push("reminders.waits", "reminders-waits", Kind::Bool, SettingValue::Bool(config.reminders.waits));
                    }
                    Some("reminders.payment_days") => {
                        let s = b.push("reminders.payment_days", "reminders-payment", Kind::Int, SettingValue::Int(i64::from(config.reminders.payment_days)));
                        Builder::range(s, 0.0, 10.0, 1.0, "");
                    }
                    // The three dates the rules' engine told until step 5 of the model: the preset's own
                    // switch, `[presets.<id>] on`, which an older device's engine reads too.
                    Some(key) if key.starts_with("presets.") => {
                        b.push(&format!("{key}.on"), &format!("reminders-{}", preset.id), Kind::Bool, SettingValue::Bool(crate::wiring::call::preset_on(config, &key["presets.".len()..])));
                    }
                    // Fixed (another program's alarm), or switched where it lives until it moves here.
                    _ => {}
                }
            }
            b.push("reminders_closed", "reminders-closed", Kind::Bool, SettingValue::Bool(false));
            // The two pauses, set up on a calm day (docs/pauses.md): free time, then the pause.
            b.section = "pauses".into();
            b.group = tr.text("set-free-time-group", None);
            b.push("free_time.moves", "free-moves", Kind::Bool, SettingValue::Bool(config.free_time.moves));
            let s = b.push("free_time.latest_after", "free-latest", Kind::Int, SettingValue::Int(i64::from(config.free_time.latest_after)));
            Builder::range(s, 30.0, 360.0, 15.0, "min");
            let s = b.push("free_time.movement", "free-movement", Kind::Bool, SettingValue::Bool(config.free_time.movement(&config.planning)));
            // The words that make a task movement, said where movement is switched off.
            let movement = crate::words::Words::of(config).tasks.movement.join(", ");
            if !movement.is_empty() {
                let mut args = crate::i18n::args();
                args.set("words", movement);
                s.help = format!("{} {}", s.help, tr.text("set-free-movement-words", Some(&args)));
            }
            b.group = tr.text("set-pause-group", None);
            // Said once, where the pause is set up (P5).
            b.state(tr.text("set-pause-about", None));
            // What comes during a pause, doses included, is What reaches you's alone (the pause's card).
            b.push("pause.helps", "pause-helps", Kind::Words, SettingValue::Texts(config.pause.helps.clone()));
            b.push("pause.grounding", "pause-grounding", Kind::Text, SettingValue::Text(config.pause.grounding.clone()));
            // The folder of the notes whose recordings it offers; "" a folder named as the words say.
            b.push("pause.sounds", "pause-sounds", Kind::Text, SettingValue::Text(config.pause.sounds_folder().unwrap_or_default().to_string()));
            b.push("pause.breathing", "pause-breathing", Kind::Bool, SettingValue::Bool(config.pause.breathing));
            let s = b.push("pause.pace", "pause-pace", Kind::Int, SettingValue::Int(i64::from(config.pause.pace())));
            Builder::range(s, 3.0, 10.0, 1.0, "");
            let s = b.push("pause.after", "pause-after", Kind::Choice, SettingValue::Text(config.pause.after().id().to_string()));
            s.choices = [("lighter", "set-pause-after-lighter"), ("rest", "set-pause-after-rest"), ("as-is", "set-pause-after-as-is")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
            // The emergency number and the crisis line of a country (P13): the phone numbers' country unless chosen.
            let s = b.push("pause.country", "pause-country", Kind::Choice, SettingValue::Text(config.pause.country.clone().unwrap_or_default()));
            let mut countries: Vec<Choice> = crate::pause::CrisisLines::built_in()
                .country
                .iter()
                .map(|c| Choice { value: SettingValue::Text(c.code.clone()), label: tr.text(&format!("set-pause-country-{}", c.code.to_ascii_lowercase()), None) })
                .collect();
            countries.sort_by_cached_key(|c| crate::text::fold(&c.label).into_iter().collect::<String>());
            s.choices = std::iter::once(Choice { value: SettingValue::Text(String::new()), label: tr.text("set-pause-country-usual", None) }).chain(countries).collect();
            // Invoices, made from Time and from Projects: who sends them, how they are numbered, where they go.
            b.section = "invoices".into();
            b.group = tr.text("set-invoice-group", None);
            let invoice = &config.invoice;
            // The issuer, the numbering, the lines, the books and the platform:
            // the window's own block, the preset first (an older table's
            // legal form asked there once, `invoice::life::checks`).
            b.push("invoice", "invoice-block", Kind::Invoicing, SettingValue::Text(String::new()));
            b.push("invoice.folder", "invoice-folder", Kind::Folder, SettingValue::Text(invoice.folder.clone()));
            // Where invoices marked for health go (`invoice::CareFolder`): not said yet (asked at the
            // first one), the invoices' folder, nowhere outside Sioul, or a folder of yours.
            let s = b.push(crate::invoice::CARE_KEY, "invoice-care-folder", Kind::Folder, SettingValue::Text(invoice.care_folder.clone()));
            s.choices = [("", "set-invoice-care-folder-ask"), (crate::invoice::CARE_SAME, "set-invoice-care-folder-same"), (crate::invoice::CARE_NONE, "set-invoice-care-folder-none")]
                .iter()
                .map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) })
                .collect();
            let s = b.push("invoice.rate", "invoice-rate", Kind::Float, SettingValue::Float(invoice.rate));
            Builder::range(s, 0.0, 2000.0, 5.0, "/h");
            // AI agents connected with `sioul mcp` (docs/ai.md, docs/mcp.md): Settings ▸ AI agents,
            // the one page of what reaches them (`agents`, `agents_rows`).
            b.section = "ai".into();
            agents_rows(&mut b, config);
            // The optional features (docs/features.md): a switch each, its name and its one
            // sentence; AI agents' is the first row of the tab above, never here.
            b.section = "features".into();
            b.group = tr.text("set-features-group", None);
            let features = crate::features::Features::read(config);
            for feature in crate::features::Feature::ALL.into_iter().filter(|f| f.entry().row) {
                b.said(&format!("features.{}", feature.id()), Kind::Bool, feature.name(tr), feature.about(tr), SettingValue::Bool(features.on(feature)));
            }
        }
        _ => {}
    }
    b.out
}

/// The words tab's lines (docs/words.md, Settings ▸ Words, `WordsTab.qml`):
/// each in a family of lines (`words-family-<family>`), named by its id
/// (`words-line-<id>`, and `words-line-<id>-help`: what its words do), with
/// the lists it shows (`words-list-<list>`, dots and underscores as dashes).
/// Only the words that say what a thing is: the grammar around them (months,
/// "your … code", stop words) stays in the packs.
pub const WORD_LINES: &[(&str, &str, &[&str])] = &[
    ("mail", "codes", &["codes.code", "codes.password", "codes.reset", "codes.link", "codes.confirm", "codes.not_yours", "codes.promo"]),
    ("mail", "senders", &["senders.automatic"]),
    ("mail", "replies", &["replies.reply", "replies.forward", "quotes.openings", "quotes.wrote"]),
    ("mail", "subjects", &["subjects.tags"]),
    ("mail", "folders", &["folders.sent", "folders.drafts", "folders.junk", "folders.trash", "folders.archive"]),
    ("mail", "brands", &["brands.brands", "brands.everyday", "brands.first_names", "brands.marks_only", "brands.genuine", "brands.shared"]),
    ("mail", "kinds", &["kinds.payment_refused", "kinds.sign_in_notice", "kinds.site_waits", "kinds.parcel", "kinds.bounce", "kinds.renewal"]),
    ("money", "payments", &["payments.bill", "payments.paid", "payments.received", "payments.order", "payments.refund", "payments.not_payments"]),
    ("money", "bank", &["bank.filler", "accounts.between"]),
    (
        "money",
        "letters",
        &[
            "letters.senders",
            "letters.kinds.formal_notice",
            "letters.kinds.tax_notice",
            "letters.kinds.decision",
            "letters.kinds.reminder",
            "letters.kinds.appointment",
            "letters.kinds.bill",
            "letters.kinds.acknowledgment",
            "letters.kinds.attestation",
            "letters.kinds.contract",
        ],
    ),
    (
        "money",
        "papers",
        &[
            "papers.kinds.passport",
            "papers.kinds.identity",
            "papers.kinds.residence",
            "papers.kinds.driving",
            "papers.kinds.health_cover",
            "papers.kinds.health_card",
            "papers.kinds.tax_notice",
            "papers.kinds.rent_receipt",
            "papers.kinds.bank_details",
            "papers.kinds.payslip",
            "papers.kinds.warranty",
            "papers.kinds.insurance",
            "papers.kinds.certificate",
        ],
    ),
    (
        "money",
        "contracts",
        &[
            "contracts.kinds.rent",
            "contracts.kinds.energy",
            "contracts.kinds.health",
            "contracts.kinds.insurance",
            "contracts.kinds.telecom",
            "contracts.kinds.hosting",
            "contracts.kinds.subscription",
            "contracts.kinds.bank",
        ],
    ),
    ("phone", "approvals", &["approvals.phrases", "approvals.asks", "approvals.asked_about", "approvals.channels"]),
    ("phone", "calls", &["calls.ringing", "calls.missed"]),
    ("phone", "voicemail", &["voicemail.operators"]),
    (
        "tasks",
        "tasks",
        &[
            "tasks.optional",
            "tasks.joy",
            "tasks.movement",
            "capture.kind_verbs.call",
            "capture.kind_verbs.write",
            "capture.kind_verbs.online",
            "capture.kind_verbs.out",
            "capture.kind_verbs.read",
            "capture.kind_verbs.think",
            "capture.kind_verbs.make",
            "capture.kind_words.call",
            "capture.kind_words.write",
            "capture.kind_words.online",
            "capture.kind_words.out",
            "capture.kind_words.read",
            "capture.kind_words.think",
            "capture.kind_words.make",
            "capture.place_words.home",
            "capture.place_words.work",
            "capture.place_words.computer",
        ],
    ),
    ("tasks", "spam", &["spam.provider_tags"]),
    ("tasks", "offices", &["offices.kinds", "offices.streets", "offices.not_the_office"]),
    ("tasks", "shield", &["shield.threats", "shield.insults", "shield.rude", "shield.topics.work", "shield.topics.support", "shield.topics.press", "shield.topics.thanks", "shield.topics.donation"]),
];

/// Whether a list is one of the words tab's.
fn word_list(path: &str) -> bool {
    WORD_LINES.iter().any(|(_, _, lists)| lists.contains(&path))
}

/// A named list's entries as the tab shows them, one per chip: "Name: word, word".
fn named_chips(entries: &[(String, Vec<String>)]) -> Vec<String> {
    entries.iter().map(|(name, words)| if words.is_empty() { name.clone() } else { format!("{name}: {}", words.join(", ")) }).collect()
}

/// The chips of a named list read back: the name, then its words after a
/// colon, separated by commas. A body named alone ("CAF") is looked for by
/// its name; a brand needs its domains, or every sender naming it would be
/// set aside.
fn named_entries(path: &str, chips: &[String]) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut out = Vec::new();
    for chip in chips {
        let (name, words) = match chip.split_once(':') {
            Some((name, words)) => (name.trim().to_string(), words.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>()),
            None => (chip.trim().to_string(), Vec::new()),
        };
        if name.is_empty() {
            continue;
        }
        let words = match (words.is_empty(), path) {
            (true, "brands.brands" | "brands.genuine") => return Err(format!("{name}: write its domains after a colon (\"{name}: example.org\")")),
            (true, _) => vec![crate::words::folded(&name)],
            (false, _) => words,
        };
        out.push((name, words));
    }
    Ok(out)
}

/// A named list of a tree of lists (the packs alone, or with your changes).
pub fn names_at(tree: &crate::words::Node, path: &str) -> Vec<(String, Vec<String>)> {
    match tree.get(path) {
        Some(crate::words::Node::Table(entries)) => entries
            .iter()
            .filter_map(|(name, node)| match node {
                crate::words::Node::List(words) => Some((name.clone(), words.clone())),
                crate::words::Node::Table(_) => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Names joined as a sentence says them: "French and English", "French, English and German".
fn and_list(tr: &Translator, names: &[String]) -> String {
    let and = tr.text("word-and", None);
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} {and} {last}", first.join(", ")),
    }
}

/// The words tab (docs/words.md): the languages and countries read, ticked;
/// then each line (`WORD_LINES`) as a group of its own: a note (`words.about.<line>`,
/// its family's name in `unit`) saying what its words do, how many there are
/// and how many you changed, then its lists as Sioul uses them (the packs, your
/// changes, and an older whole list that still wins: `filed_words`), each a
/// row of words (`words.<list>`; a named list's entries as "Name: word, word"),
/// your own words first.
fn words_rows(b: &mut Builder, config: &Config) {
    let tr = b.tr;
    let words = crate::words::Words::of(config);
    let compared = crate::words::compared(config);
    b.group = String::new();
    let s = b.push("words.languages", "words-languages", Kind::Picks, SettingValue::Texts(words.languages.clone()));
    s.choices = crate::words::available_languages().iter().map(|code| Choice { value: SettingValue::Text(code.to_string()), label: tr.text(&format!("words-language-{code}"), None) }).collect();
    let s = b.push("words.countries", "words-countries", Kind::Picks, SettingValue::Texts(words.countries.clone()));
    s.choices = crate::words::available_countries()
        .iter()
        .map(|code| Choice { value: SettingValue::Text(code.to_string()), label: tr.text(&format!("country-{}", code.to_ascii_lowercase()), None) })
        .collect();
    let languages: Vec<String> = words.languages.iter().map(|code| tr.text(&format!("words-language-{code}-in"), None)).collect();
    let languages = and_list(tr, &languages);
    // Each list's words folded once, then looked up: every word against every other took
    // seconds on the shared mailboxes' list alone (18 December 2026).
    use crate::words::folded;
    let set = |list: &[String]| -> HashSet<String> { list.iter().map(|w| folded(w)).collect() };
    let named = |list: &[(String, Vec<String>)]| -> HashMap<String, HashSet<String>> {
        let mut out = HashMap::with_capacity(list.len());
        for (name, words) in list {
            out.entry(folded(name)).or_insert_with(|| set(words));
        }
        out
    };
    for (family, line, lists) in WORD_LINES {
        b.group = tr.text(&format!("words-line-{line}"), None);
        let (mut count, mut added, mut removed) = (0usize, 0usize, 0usize);
        let mut rows: Vec<(&str, Vec<String>, bool)> = Vec::new();
        for path in lists.iter().copied() {
            if crate::words::MAPS.contains(&path) {
                let now = names_at(&compared.yours, path);
                let before = names_at(&compared.shipped, path);
                count += now.len();
                let (held, shipped_names) = (named(&now), named(&before));
                for (name, words) in &now {
                    match shipped_names.get(&folded(name)) {
                        None => added += 1,
                        Some(shipped) => {
                            let words = set(words);
                            added += usize::from(!words.is_subset(shipped));
                            removed += usize::from(!shipped.is_subset(&words));
                        }
                    }
                }
                removed += before.iter().filter(|(n, _)| !held.contains_key(&folded(n))).count();
                // Your own names first, then the packs'.
                let (yours, shipped): (Vec<(String, Vec<String>)>, Vec<(String, Vec<String>)>) = now.into_iter().partition(|(name, _)| !shipped_names.contains_key(&folded(name)));
                rows.push((path, named_chips(&yours.into_iter().chain(shipped).collect::<Vec<_>>()), true));
            } else {
                // The automatic senders' older whole list still wins while written (`words::older_settings`).
                let now = if path == "senders.automatic" { words.senders.automatic.clone() } else { compared.yours.list(path).to_vec() };
                let before = compared.shipped.list(path);
                count += now.len();
                let (held, known) = (set(&now), set(before));
                added += now.iter().filter(|w| !known.contains(&folded(w))).count();
                removed += before.iter().filter(|s| !held.contains(&folded(s))).count();
                // Your own words first, then the packs'.
                let (yours, shipped): (Vec<String>, Vec<String>) = now.into_iter().partition(|w| !known.contains(&folded(w)));
                rows.push((path, yours.into_iter().chain(shipped).collect(), false));
            }
        }
        let mut args = tr.counted(count);
        args.set("languages", languages.clone());
        let mut said = vec![tr.text("words-line-count", Some(&args))];
        if added > 0 {
            said.push(tr.text("words-line-added", Some(&tr.counted(added))));
        }
        if removed > 0 {
            said.push(tr.text("words-line-removed", Some(&tr.counted(removed))));
        }
        let about = format!("words.about.{line}");
        let help = tr.text(&format!("words-line-{line}-help"), None);
        let family = tr.text(&format!("words-family-{family}"), None);
        let s = b.said(&about, Kind::Note, help, said.join(" · "), SettingValue::Text(String::new()));
        s.unit = family;
        for (path, now, named) in rows {
            let label = tr.text(&format!("words-list-{}", path.replace(['.', '_'], "-")), None);
            let help = if named { tr.text(&format!("words-named-{}", path.replace(['.', '_'], "-")), None) } else { String::new() };
            b.said(&format!("words.{path}"), Kind::Words, label, help, SettingValue::Texts(now));
        }
    }
}

/// The countries numbers written without one can be read as: as the system
/// says first (its locale's, else the language's), then each one by name.
/// The device kind's first choice, the system's guess named: "Found by itself (a tablet)".
pub fn device_kind_found(tr: &Translator, found: crate::device_kind::DeviceKind) -> String {
    let mut args = crate::i18n::args();
    args.set("kind", tr.text(&format!("device-kind-{}", found.word()), None));
    tr.text("set-device-kind-found", Some(&args))
}

fn phone_regions(tr: &Translator) -> Vec<Choice> {
    let name = |code: &str| tr.text(&format!("country-{}", code.to_ascii_lowercase()), None);
    let usual = match crate::phones::usual_region(&tr.text("qt-locale", None)) {
        Some(region) => {
            let mut args = crate::i18n::args();
            args.set("country", name(region.code));
            tr.text("set-phone-region-usual", Some(&args))
        }
        None => tr.text("set-phone-region-none", None),
    };
    let mut countries: Vec<Choice> = crate::phones::REGIONS.iter().map(|r| Choice { value: SettingValue::Text(r.code.to_string()), label: name(r.code) }).collect();
    countries.sort_by_cached_key(|c| crate::text::fold(&c.label).into_iter().collect::<String>());
    std::iter::once(Choice { value: SettingValue::Text(String::new()), label: usual }).chain(countries).collect()
}

fn reading(b: &mut Builder, config: &Config) {
    b.push("reading.family", "reading-family", Kind::Font, SettingValue::Text(config.reading.family.clone()));
    let s = b.push("reading.size", "reading-size", Kind::Int, SettingValue::Int(i64::from(config.reading.size)));
    Builder::range(s, 10.0, 30.0, 1.0, "px");
    let s = b.push("reading.spacing", "reading-spacing", Kind::Float, SettingValue::Float(config.reading.spacing));
    Builder::range(s, 1.0, 2.4, 0.1, "×");
}

/// The lists' rows (`config::Rows`): two presets as buttons, then the five
/// settings they set; the opacity only while the pictures show.
fn rows(b: &mut Builder, config: &Config, tr: &Translator) {
    let rows = &config.rows;
    let s = b.push("rows.preset", "rows-preset", Kind::Segments, SettingValue::Text(rows.preset().into()));
    s.choices = [("sober", "set-rows-sober"), ("detailed", "set-rows-detailed")].iter().map(|(v, l)| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(l, None) }).collect();
    let s = b.push("rows.pictures", "rows-pictures", Kind::Choice, SettingValue::Text(rows.pictures().into()));
    s.choices = crate::config::Rows::PICTURES.iter().map(|v| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(&format!("set-rows-pictures-{v}"), None) }).collect();
    if rows.pictures() != "hidden" {
        let s = b.push("rows.opacity", "rows-opacity", Kind::Float, SettingValue::Float(rows.opacity()));
        Builder::range(s, 0.6, 1.0, 0.1, "%");
    }
    // Emoji in the whole window, in colour or black and white, and out of the mail rows (17 December 2026).
    let s = b.push("reading.emoji", "emoji", Kind::Choice, SettingValue::Text(config.reading.emoji().into()));
    s.choices = crate::config::Reading::EMOJI.iter().map(|v| Choice { value: SettingValue::Text(v.to_string()), label: tr.text(&format!("set-emoji-{v}"), None) }).collect();
    b.push("rows.no_emoji", "rows-no-emoji", Kind::Bool, SettingValue::Bool(rows.no_emoji));
    b.push("rows.colour_coding", "rows-colour-coding", Kind::Bool, SettingValue::Bool(rows.colour_coding));
    b.push("rows.marks", "rows-marks", Kind::Bool, SettingValue::Bool(rows.marks));
    b.push("rows.category_icon", "rows-category-icon", Kind::Bool, SettingValue::Bool(rows.category_icon));
}

/// An account's own history setting, before the global one fills it in (`Config::load`).
fn raw_account_history(config: &Config, id: &str) -> Option<u32> {
    let account = config.accounts.iter().find(|a| a.id == id)?;
    account.history_weeks.filter(|w| Some(*w) != config.history_weeks)
}

/// Changes one setting: in the configuration file, or in a senders' list.
/// The categories tasks have, the most used first, to rename or take off; the
/// window reads the tasks, the core does not.
pub fn categories(tr: &Translator, names: Vec<String>) -> Setting {
    let mut b = Builder { tr, out: Vec::new(), group: String::new(), section: String::new() };
    b.push("task_categories", "task-categories", Kind::Categories, SettingValue::Named(names.into_iter().map(|n| crate::config::NamedValue { id: n.clone(), label: n, ..Default::default() }).collect()));
    b.out.remove(0)
}

/// A list's change, from what an editor showed (`shown`) to what it sends
/// (`value`), set over the list as the file holds it now (`current`): what
/// it took out taken out, what it added added, the rest as `current` holds
/// it; the editor's order for what it holds, then what it never showed.
/// Nothing changed meanwhile: `value` itself.
pub fn rebased<T: PartialEq + Clone>(shown: &[T], value: &[T], current: &[T]) -> Vec<T> {
    rebased_as(shown, value, current, &|a: &T, b: &T| a == b)
}

/// `rebased`, elements compared by `same`.
fn rebased_as<T: Clone>(shown: &[T], value: &[T], current: &[T], same: &dyn Fn(&T, &T) -> bool) -> Vec<T> {
    let has = |list: &[T], x: &T| list.iter().any(|y| same(y, x));
    if shown.len() == current.len() && shown.iter().zip(current).all(|(a, b)| same(a, b)) {
        return value.to_vec();
    }
    let added: Vec<&T> = value.iter().filter(|v| !has(shown, v)).collect();
    let removed: Vec<&T> = shown.iter().filter(|s| !has(value, s)).collect();
    let mut out: Vec<T> = value.iter().filter(|v| added.iter().any(|a| same(a, v)) || has(current, v)).cloned().collect();
    for there in current {
        if !has(&out, there) && !removed.iter().any(|r| same(r, there)) {
            out.push(there.clone());
        }
    }
    out
}

/// `rebased`, for a list of structured elements (days off, hours, routes):
/// an element the editor changed is its new version in place of the one the
/// list holds now. Found by its id (`ids`, `real`: a day off's, a route's
/// since 10 November 2026), whatever it holds now: two devices changing it
/// keep one, the later change; where the list now holds it without an id (an
/// older Sioul wrote it back), by what it held. By a key
/// (`ids`, not `real`: a day's window by its rank, which a window added
/// elsewhere shifts) only while the element there is the one shown, else by
/// what it held wherever it is now; not there, nothing is replaced and the
/// other device's elements stay. Without an id (a route written before
/// ids): at its place while it holds what was shown, else by what it held
/// wherever it is, else at its place while the list holds as many as shown
/// (the same element, changed elsewhere: the later change).
pub fn rebased_by<T: PartialEq + Clone>(shown: &[T], value: &[T], current: &[T], ids: impl Fn(&[T]) -> Vec<Option<String>>, real: bool) -> Vec<T> {
    rebased_by_as(shown, value, current, ids, real, &|a: &T, b: &T| a == b)
}

/// `rebased_by`, elements compared by `same`.
fn rebased_by_as<T: Clone>(shown: &[T], value: &[T], current: &[T], ids: impl Fn(&[T]) -> Vec<Option<String>>, real: bool, same: &dyn Fn(&T, &T) -> bool) -> Vec<T> {
    let has = |list: &[T], x: &T| list.iter().any(|y| same(y, x));
    if shown.len() == current.len() && shown.iter().zip(current).all(|(a, b)| same(a, b)) {
        return value.to_vec();
    }
    let (shown_ids, value_ids, current_ids) = (ids(shown), ids(value), ids(current));
    let mut current = current.to_vec();
    for (at_shown, old) in shown.iter().enumerate() {
        if has(value, old) {
            continue;
        }
        let identity = shown_ids.get(at_shown).cloned().flatten();
        // Its new version among what the editor sends: by its identity, else at its place.
        let edit = match &identity {
            Some(key) => value.iter().zip(&value_ids).find(|(v, k)| !has(shown, v) && k.as_ref() == Some(key)).map(|(v, _)| v),
            None => value.get(at_shown).filter(|v| shown.len() == value.len() && !has(shown, v) && value_ids.get(at_shown).is_some_and(Option::is_none)),
        };
        let Some(edit) = edit else { continue };
        // Where it is now.
        let by_value = || current.iter().position(|c| same(c, old));
        let at = match &identity {
            Some(key) if real => current_ids.iter().position(|k| k.as_ref() == Some(key)).or_else(by_value),
            Some(key) => current_ids.iter().position(|k| k.as_ref() == Some(key)).filter(|at| current.get(*at).is_some_and(|c| same(c, old))).or_else(by_value),
            None => (current.get(at_shown).is_some_and(|c| same(c, old))).then_some(at_shown).or_else(by_value).or_else(|| (current.len() == shown.len()).then_some(at_shown)),
        };
        if let Some(at) = at {
            current[at] = edit.clone();
        }
    }
    rebased_as(shown, value, &current, same)
}

/// Two routes the same one: by their ids when both have one, else by what
/// they hold, whatever id one of them has (review of wt/sync, R1: a list
/// with ids met one without, written by an older Sioul or shown before the
/// ids came, and a delete or an edit there came out wrong).
fn same_route(a: &crate::projects::RouteValue, b: &crate::projects::RouteValue) -> bool {
    if !a.id.is_empty() && !b.id.is_empty() {
        return a == b;
    }
    crate::projects::RouteValue { id: String::new(), ..a.clone() } == crate::projects::RouteValue { id: String::new(), ..b.clone() }
}

/// A day's windows named by their day and their rank in it ("mon#0"): a
/// day's hours changed are that window changed.
fn window_ids(windows: &[crate::config::WindowValue]) -> Vec<Option<String>> {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    windows
        .iter()
        .map(|w| {
            let rank = seen.entry(w.day.clone()).or_default();
            *rank += 1;
            Some(format!("{}#{}", w.day, *rank - 1))
        })
        .collect()
}

/// The views whose rows `current_value` looks through for a key.
const VIEWS: &[&str] = &["parameters", "porch", "mail", "senders", "accounts", "agenda", "tasks", "notes", "sites", "bitwarden", "money", "texts", "contacts"];

/// A setting changed from the window: `value` as the window sends it, from
/// `shown`, the value its row showed. A list (words, days off, hours, senders,
/// routes…) is the window's change applied to the list as the files hold it
/// now (`rebase`): what the window took out taken out, what it added added,
/// the rest as it is, so that an element another device's change brought in
/// meanwhile is never taken out. Read, rebased and written under the lock of
/// the file the setting is kept in, which the sharing takes too. Without
/// `shown` (a caller that just read the files), `value` as it is.
pub fn change(config_path: &Path, key: &str, shown: Option<&SettingValue>, value: &SettingValue) -> Result<(), String> {
    // The notes', papers' or letters' folder inside Sioul's own folders is the person's choice,
    // made in the window after the trade-off it shows (the person's rule of 26 November 2026);
    // an agent's edit_config of it is refused before it reaches here (`own_folder_refused`).
    // A row of attention: only the cells the window changed (`attention::apply_change`).
    if key.starts_with("attention.") || key.starts_with("notify.") {
        return crate::attention::apply_change(config_path, key, shown, value);
    }
    let config = || if config_path.present() { Config::load(config_path) } else { Ok(Config::default()) };
    let kept_in = match key {
        "known" | "safe" | "neutral" | "restricted" | "blocked" => {
            let config = config()?;
            match key {
                "known" => config.known_senders_path(),
                "safe" => config.safe_senders_path(),
                "neutral" => config.neutral_senders_path(),
                "restricted" => config.restricted_senders_path(),
                _ => config.blocked_senders_path(),
            }
        }
        _ if key.starts_with("project.") => config()?.records_root().map_or_else(|| config_path.to_path_buf(), |root| crate::projects::file_in(&root)),
        _ => config_path.to_path_buf(),
    };
    crate::filelock::with_lock(&kept_in, || {
        let fresh = config()?;
        let value = match shown {
            Some(shown) => current_value(&fresh, key).map_or_else(|| value.clone(), |current| rebase(shown, value, &current)),
            None => value.clone(),
        };
        apply(config_path, &fresh, key, &value)
    })
}

/// The settings that place the person's own folders: the notes', the papers', the letters', and
/// where scans arrive (every PDF and picture there is read as a letter, whose text agents get).
pub const OWN_FOLDER_KEYS: [&str; 4] = ["case_store", "papers.folder", "letters.folder", "letters.inbox"];

/// Why an agent may not set `key`, one of the person's own folders
/// (`OWN_FOLDER_KEYS`), to `text`: a place inside one of Sioul's own four
/// folders (settings, data, state, cache; a mounted store's too,
/// `sealed::files::inside_sioul`), or one that holds one of them reached
/// through no hidden name (`~/.local/share` holds Sioul's data folder; on
/// Windows and macOS the home holds them all), symbolic links followed, a
/// place not made yet by its nearest folder that is. Sioul's own records lie
/// there, the record of where secrets go among them, and the notes' tools
/// would hand them to agents (a hardening of 27 December 2026). The person's
/// own choice in the window is allowed, after the trade-off it shows. None
/// for any other key or place, blank included (Sioul's default).
pub fn own_folder_refused(key: &str, text: &str) -> Option<String> {
    if !OWN_FOLDER_KEYS.contains(&key) || text.trim().is_empty() {
        return None;
    }
    let typed = crate::config::expand_home(text.trim());
    // Links followed; a place not made yet by its nearest folder that is, the rest as typed.
    let resolved = |p: &std::path::Path| {
        let (mut at, mut rest) = (p.to_path_buf(), Vec::new());
        loop {
            if let Ok(real) = crate::files::canonicalize(&at) {
                return rest.iter().rev().fold(real, |path: std::path::PathBuf, part: &std::ffi::OsString| path.join(part));
            }
            match (at.file_name().map(std::ffi::OsStr::to_os_string), at.parent().map(std::path::Path::to_path_buf)) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    at = parent;
                }
                _ => return p.to_path_buf(),
            }
        }
    };
    let folder = resolved(&typed);
    let own = [crate::config::config_dir(), crate::config::data_dir(), crate::config::state_dir(), crate::config::cache_dir()];
    let tops: Vec<std::path::PathBuf> = own.iter().flat_map(|d| [resolved(d), d.clone()]).chain(crate::sealed::files::sioul_folders()).collect();
    let among = tops.iter().any(|d| typed.starts_with(d) || folder.starts_with(d));
    // Holding one of them through names the notes' walk goes into (no hidden name on the way).
    let reached = |top: &std::path::Path| [&typed, &folder].iter().any(|place| top.strip_prefix(place).is_ok_and(|below| below.components().all(|part| !crate::notes::skipped_name(&part.as_os_str().to_string_lossy()))));
    let around = tops.iter().any(|top| reached(top));
    (among || around || crate::sealed::files::inside_sioul(&typed) || crate::sealed::files::inside_sioul(&folder)).then(|| {
        format!("“{key}”: {} lies inside, or holds, Sioul's own folders (settings, data, state or cache), where Sioul keeps its own records: agents never place the person's notes, papers or letters there, since the notes' tools would then hand those records to agents. The person may choose it in Settings, after reading what it means.", folder.display())
    })
}

/// A setting's value as the files hold it now: its row's, in whichever view shows it.
fn current_value(config: &Config, key: &str) -> Option<SettingValue> {
    let tr = crate::i18n::Translator::new("en");
    let store = config.records_root().and_then(|root| crate::projects::ProjectStore::load(&root).ok());
    let own = key.strip_prefix("project.").and_then(|k| k.strip_suffix(".routes")).map(|id| format!("project:{id}")).or_else(|| key.strip_prefix("account.").and_then(|k| k.split('.').next()).map(|id| format!("account:{id}")));
    let views: Vec<String> = own.into_iter().chain(VIEWS.iter().map(|v| (*v).to_string())).collect();
    views.iter().find_map(|view| for_view(view, config, &tr, &[], store.as_ref()).into_iter().find(|row| row.key == key).map(|row| row.value))
}

/// The window's change of a list, from what it showed (`shown`) to what it
/// sends (`value`), set over the list as it is now (`current`): what it took
/// out taken out, what it added added, the rest as `current` holds it; the
/// window's order for what it holds. Nothing changed meanwhile: `value`
/// itself. A value that is no list: `value`.
pub fn rebase(shown: &SettingValue, value: &SettingValue, current: &SettingValue) -> SettingValue {
    use SettingValue as V;
    // The window's JSON `[]` reads as numbers: an empty list of the kind the other values are.
    let like = |v: &SettingValue, other: &SettingValue| match (v, other) {
        (V::Ints(none), V::Texts(_)) if none.is_empty() => V::Texts(Vec::new()),
        (V::Ints(none), V::Windows(_)) if none.is_empty() => V::Windows(Vec::new()),
        (V::Ints(none), V::TimeOff(_)) if none.is_empty() => V::TimeOff(Vec::new()),
        (V::Ints(none), V::ForYou(_)) if none.is_empty() => V::ForYou(Vec::new()),
        (V::Ints(none), V::Routes(_)) if none.is_empty() => V::Routes(Vec::new()),
        _ => v.clone(),
    };
    let (shown, value) = (like(shown, current), like(value, current));
    match (&shown, &value, current) {
        (V::Texts(s), V::Texts(v), V::Texts(c)) => V::Texts(rebased(s, v, c)),
        (V::Ints(s), V::Ints(v), V::Ints(c)) => V::Ints(rebased(s, v, c)),
        (V::Windows(s), V::Windows(v), V::Windows(c)) => V::Windows(rebased_by(s, v, c, window_ids, false)),
        (V::TimeOff(s), V::TimeOff(v), V::TimeOff(c)) => V::TimeOff(rebased_by(s, v, c, |days| days.iter().map(|d| Some(d.id.clone()).filter(|id| !id.is_empty())).collect(), true)),
        (V::ForYou(s), V::ForYou(v), V::ForYou(c)) => V::ForYou(rebased_by(s, v, c, |list| list.iter().map(|f| Some(f.id.clone()).filter(|id| !id.is_empty())).collect(), true)),
        (V::Routes(s), V::Routes(v), V::Routes(c)) => V::Routes(rebased_by_as(s, v, c, |routes| routes.iter().map(|r| Some(r.id.clone()).filter(|id| !id.is_empty())).collect(), true, &same_route)),
        _ => value,
    }
}

pub fn apply(config_path: &Path, config: &Config, key: &str, value: &SettingValue) -> Result<(), String> {
    // The window's JSON `[]` reads as the first kind of list it fits, numbers:
    // the last entry of a list taken away is an empty list of any kind.
    let none = matches!(value, SettingValue::Ints(list) if list.is_empty());
    match key {
        // An optional feature's switch (docs/features.md), AI agents' general switch too: its
        // key and its dependency's, by `features::set` alone. The backbone has none; the
        // offers are written by their cards alone (`features::offer`).
        _ if key == "features" || key == "offers" || key.starts_with("features.") || key.starts_with("offers.") => {
            let feature = key.strip_prefix("features.").and_then(crate::features::Feature::parse).ok_or_else(|| format!("{key}: no feature has this switch"))?;
            let SettingValue::Bool(on) = value else { return Err(format!("{key}: on or off expected")) };
            crate::features::set(config_path, feature, *on).map(|_| ())
        }
        // The key of one of the window's commands (Settings ▸ Keys), checked as it is written.
        _ if key == "keys" || key.starts_with("keys.") => crate::shortcuts::set(config_path, key, value),
        // The words Sioul looks for (docs/words.md): the languages and countries read;
        // a line of the words tab back to the packs; one of its lists as you want it,
        // written as its difference from the packs (`words::write_list`, `write_names`).
        "words.languages" | "words.countries" => {
            let values: &[String] = match value {
                SettingValue::Texts(values) => values,
                _ if none => &[],
                _ => return Err(format!("{key}: a list expected")),
            };
            if key == "words.languages" && values.is_empty() {
                return Err(format!("{key}: Sioul reads at least one language"));
            }
            crate::words::write_setting(config_path, &key["words.".len()..], values)
        }
        _ if key.starts_with("words.reset.") => {
            let line = &key["words.reset.".len()..];
            let (_, _, lists) = WORD_LINES.iter().find(|(_, id, _)| *id == line).ok_or_else(|| format!("{key}: no such line"))?;
            if lists.contains(&"senders.automatic") && config.filed_words.is_some() {
                set_value(config_path, "filed_words", &SettingValue::Text(String::new()))?;
            }
            crate::words::reset_lists(config_path, lists)
        }
        // `filed_words`, the automatic senders' older whole list, as a window
        // before the words tab writes it: as the tab writes it now.
        _ if key == "filed_words" || key.strip_prefix("words.").is_some_and(word_list) => {
            let path = if key == "filed_words" { "senders.automatic" } else { &key["words.".len()..] };
            let wanted: &[String] = match value {
                SettingValue::Texts(values) => values,
                _ if none => &[],
                _ => return Err(format!("{key}: a list expected")),
            };
            let compared = crate::words::compared(config);
            let shipped = &compared.shipped;
            // Refused before anything is written: a single letter is in nearly every mail.
            if !crate::words::MAPS.contains(&path)
                && let Some(word) = crate::words::too_short(wanted, shipped.list(path), compared.yours.list(path))
            {
                let tr = crate::i18n::Translator::new(config.language.as_deref().unwrap_or("en"));
                let mut args = crate::i18n::args();
                args.set("word", word.to_string());
                return Err(tr.text("words-too-short", Some(&args)));
            }
            // The older whole list goes: the difference says it from now on.
            if path == "senders.automatic" && config.filed_words.is_some() {
                set_value(config_path, "filed_words", &SettingValue::Text(String::new()))?;
            }
            if crate::words::MAPS.contains(&path) {
                crate::words::write_names(config_path, path, &named_entries(path, wanted)?, &names_at(shipped, path))
            } else {
                crate::words::write_list(config_path, path, wanted, shipped.list(path))
            }
        }
        // The map's search service: "", "none", or an https address (`mapsearch::checked`).
        crate::mapsearch::KEY => {
            let SettingValue::Text(text) = value else { return Err(format!("{key}: an address expected")) };
            let tr = crate::i18n::Translator::new(config.language.as_deref().unwrap_or("en"));
            set_value(config_path, key, &SettingValue::Text(crate::mapsearch::checked(text, &tr)?))
        }
        // Where this device reads the extensions' list (Settings ▸ Extensions, `edit_config`): an
        // https address or a file on this device, kept; nothing or the repository's own takes the key
        // out, Sioul's list again; anything else refused (`origin::main_address`). Nothing is read
        // from a new address before the person trusts it on the page.
        "extensions.manifest" => {
            let SettingValue::Text(typed) = value else { return Err(format!("{key}: an address expected")) };
            let tr = crate::i18n::Translator::new(config.language.as_deref().unwrap_or("en"));
            set_value(config_path, key, &SettingValue::Text(crate::extensions::origin::main_address(typed, &tr)?))
        }
        // A preset of the lists' rows: its five settings at once, nothing stored for it (`config::Rows`).
        "rows.preset" => {
            let SettingValue::Text(name) = value else { return Err(format!("{key}: sober or detailed expected")) };
            let rows = match name.trim() {
                "sober" => crate::config::Rows::sober(),
                "detailed" => crate::config::Rows::detailed(),
                other => return Err(format!("{other}: sober or detailed expected")),
            };
            set_value(config_path, "rows.pictures", &SettingValue::Text(rows.pictures.clone()))?;
            set_value(config_path, "rows.opacity", &SettingValue::Float(rows.opacity))?;
            set_value(config_path, "rows.colour_coding", &SettingValue::Bool(rows.colour_coding))?;
            set_value(config_path, "rows.marks", &SettingValue::Bool(rows.marks))?;
            set_value(config_path, "rows.category_icon", &SettingValue::Bool(rows.category_icon))
        }
        "rows.pictures" => {
            let SettingValue::Text(way) = value else { return Err(format!("{key}: colour, grey or hidden expected")) };
            let way = way.trim();
            if !crate::config::Rows::PICTURES.contains(&way) {
                return Err(format!("{way}: colour, grey or hidden expected"));
            }
            set_value(config_path, key, &SettingValue::Text(way.to_string()))
        }
        "reading.face" => {
            let SettingValue::Text(face) = value else { return Err(format!("{key}: system, atkinson or opendyslexic expected")) };
            let face = face.trim();
            if !crate::config::Reading::FACES.contains(&face) {
                return Err(format!("{face}: system, atkinson or opendyslexic expected"));
            }
            set_value(config_path, key, &SettingValue::Text(face.to_string()))
        }
        "reading.emoji" => {
            let SettingValue::Text(way) = value else { return Err(format!("{key}: colour or mono expected")) };
            let way = way.trim();
            if !crate::config::Reading::EMOJI.contains(&way) {
                return Err(format!("{way}: colour or mono expected"));
            }
            set_value(config_path, key, &SettingValue::Text(way.to_string()))
        }
        // The pictures' opacity, brought into 0.6 to 1.0 by steps of 0.1 (a hand-written 0.45 is 0.6).
        "rows.opacity" => {
            let number = match value {
                SettingValue::Float(f) => *f,
                SettingValue::Int(i) => *i as f64,
                SettingValue::Text(t) => t.trim().trim_end_matches('%').trim().parse::<f64>().map_err(|_| format!("{key}: a number between 0.6 and 1 expected"))?,
                _ => return Err(format!("{key}: a number between 0.6 and 1 expected")),
            };
            let number = if number > 1.0 { number / 100.0 } else { number };
            let rows = crate::config::Rows { opacity: number, ..crate::config::Rows::default() };
            set_value(config_path, key, &SettingValue::Float(rows.opacity()))
        }
        // The time zone this device shows: a name of the time zone database, or "" for its own.
        "agenda.time_zone" => {
            let SettingValue::Text(name) = value else { return Err(format!("{key}: a time zone expected")) };
            let name = name.trim();
            if !name.is_empty() && jiff::tz::TimeZone::get(name).is_err() {
                return Err(format!("{name}: not a time zone"));
            }
            set_value(config_path, key, &SettingValue::Text(name.to_string()))?;
            // Shown at once by this thread's keeper of the zone (the window's), read again off it.
            crate::zone::written(name);
            Ok(())
        }
        // Secrets go to the keyring (the window's to do), never into the configuration.
        "ai_key" | "github_token" => Err(format!("{key}: kept in the system keyring, never in the configuration")),
        // A phone's notes in Documents: the window's, which asks Android's access first.
        "notes_documents" | "notes_documents.declined" => Err(format!("{key}: changed from a phone's window")),
        "tasks.kind" => {
            let SettingValue::Rename(change) = value else { return Err(format!("{key}: a change expected")) };
            crate::config::change_kind(config_path, &change.from, &change.to)
        }
        // "calendars/<account>/<id>" or "contacts/…": renamed, or deleted when empty. No row of
        // the window writes it since 24 November 2026 (Tasks ⚙'s lists go through the app's
        // `servers`, as Your agendas' do); the test build's step list "collections" still does.
        "collections" => {
            let SettingValue::Rename(change) = value else { return Err(format!("{key}: a change expected")) };
            let mut parts = change.from.splitn(3, '/');
            let (Some(kind), Some(account), Some(id)) = (parts.next(), parts.next(), parts.next()) else { return Err(format!("{}: unknown", change.from)) };
            let kind = if kind == "contacts" { crate::vdir::Kind::Contacts } else { crate::vdir::Kind::Calendars };
            let collection = crate::vdir::collections(kind).into_iter().find(|c| c.account == account && c.id == id).ok_or_else(|| format!("{}: unknown", change.from))?;
            if change.to.trim().is_empty() { crate::vdir::delete_collection(&collection) } else { crate::vdir::rename_collection(&collection, &change.to) }
        }
        // A category of your contacts on one list, or on none ("").
        _ if key.starts_with(crate::porch::CATEGORY) => {
            let name = crate::porch::category_of(key).ok_or_else(|| format!("{key}: no category"))?;
            let standing = match value {
                SettingValue::Text(text) if text.is_empty() => None,
                SettingValue::Text(text) => Some(crate::porch::Standing::read(text).ok_or_else(|| format!("{text}: safe, neutral, restricted or blocked"))?),
                _ => return Err(format!("{key}: a list expected")),
            };
            crate::porch::set_category(config, name, standing)
        }
        "known" | "safe" | "neutral" | "restricted" | "blocked" => {
            let path = match key {
                "known" => config.known_senders_path(),
                "safe" => config.safe_senders_path(),
                "neutral" => config.neutral_senders_path(),
                "restricted" => config.restricted_senders_path(),
                _ => config.blocked_senders_path(),
            };
            let wanted: &[String] = match value {
                SettingValue::Texts(wanted) => wanted,
                _ if none => &[],
                _ => return Err(format!("{key}: a list expected")),
            };
            // A category typed here ("category:Friends") goes on this list, out of the others.
            let standing = crate::porch::Standing::read(key);
            if let Some(standing) = standing {
                for name in wanted.iter().filter_map(|e| crate::porch::category_of(e)) {
                    crate::porch::set_category(config, name, Some(standing))?;
                }
            }
            // What the editor shows: addresses and patterns, and on the four
            // lists numbers too; cards and categories have rows of their own.
            use crate::porch::Entry;
            let region = crate::reach::region(config);
            let read = |e: &String| Entry::read(e, region).filter(|e| matches!(e, Entry::Address(_)) || (standing.is_some() && matches!(e, Entry::Number(_))));
            let wanted: Vec<Entry> = wanted.iter().filter_map(read).collect();
            let list = SenderList::load(&path);
            let current: Vec<Entry> = list.entries().iter().chain(list.numbers()).filter_map(read).collect();
            for gone in current.iter().filter(|e| !wanted.iter().any(|w| w.same(e))) {
                SenderList::remove_entry(&path, gone, region)?;
            }
            for new in wanted.iter().filter(|e| !current.iter().any(|c| c.same(e))) {
                // The four lists exclude each other: one list per entry.
                match standing {
                    Some(standing) => crate::porch::set_standing(config, &new.line(), standing)?,
                    None => SenderList::add_entry(&path, new, region)?,
                }
            }
            Ok(())
        }
        // A person placed on a list (their card): on another, or on none; their
        // addresses' and numbers' own entries go, the card deciding for them.
        _ if key.starts_with(crate::porch::CONTACT) => {
            let uid = crate::porch::card_of(key).ok_or_else(|| format!("{key}: no card"))?;
            let standing = match value {
                SettingValue::Text(text) if text.is_empty() => None,
                SettingValue::Text(text) => Some(crate::porch::Standing::read(text).ok_or_else(|| format!("{text}: safe, neutral, restricted or blocked"))?),
                _ => return Err(format!("{key}: a list expected")),
            };
            let card = crate::contacts::all().into_iter().find(|c| c.uid.trim() == uid);
            let addresses: Vec<String> = card.iter().flat_map(|c| c.emails.iter().map(|e| e.value.clone())).collect();
            let numbers: Vec<String> = card.iter().flat_map(|c| c.phones.iter().map(|p| p.value.clone())).collect();
            crate::porch::set_person(config, uid, &addresses, &numbers, standing)
        }
        // The projects ticked: those not ticked are written, so a new project shows.
        "porch.projects" => {
            let shown: &[String] = match value {
                SettingValue::Texts(shown) => shown,
                _ if none => &[],
                _ => return Err(format!("{key}: a list expected")),
            };
            let root = config.records_root().ok_or_else(|| format!("{key}: no notes folder"))?;
            let store = crate::projects::ProjectStore::load(&root).map_err(|e| e.to_string())?;
            // An archived project, not offered, keeps its lane as it was: shown again as it was once reopened.
            let archived = |c: &&crate::projects::Project| c.state() == crate::projects::State::Archived;
            let hidden: Vec<String> = store.projects.iter().filter(|c| if archived(c) { config.porch.hidden_projects.contains(&c.id) } else { !shown.contains(&c.id) }).map(|c| c.id.clone()).collect();
            set_value(config_path, "porch.hidden_projects", &SettingValue::Texts(hidden))
        }
        // The projects' file renamed, when its button is pressed (`projects::rename_file`).
        "projects.rename" => {
            let root = config.records_root().ok_or_else(|| format!("{key}: no notes folder"))?;
            crate::projects::rename_file(&root).map(|_| ())
        }
        // A project opened to AI agents, or closed: `ai` on its entry in the projects' file (docs/ai.md);
        // its switch, or its row of Settings ▸ AI agents ("open", "closed").
        _ if key.strip_prefix("project.").and_then(|rest| rest.strip_suffix(".ai")).is_some_and(|id| !id.is_empty()) => {
            let id = key.strip_prefix("project.").and_then(|rest| rest.strip_suffix(".ai")).unwrap_or_default();
            let open = match value {
                SettingValue::Bool(open) => *open,
                SettingValue::Text(word) if word == "open" || word == "closed" => word == "open",
                _ => return Err(format!("{key}: open or closed expected")),
            };
            let root = config.records_root().ok_or_else(|| format!("{key}: no notes folder"))?;
            crate::projects::set_ai(&crate::projects::file_in(&root), id, open)
        }
        // Settings ▸ AI agents (`agents`): a type's row, in `[mcp.reach]`; the texts' and the spam
        // filter's older switch beside it, on only while read and written, so that an older Sioul,
        // which knows on or off alone, is never looser than the page (`agents::legacy_key`).
        _ if key.starts_with("mcp.reach.") => {
            let id = &key["mcp.reach.".len()..];
            let kind = crate::agents::type_of(id).ok_or_else(|| format!("{key}: no such type of thing"))?;
            let reach = match value {
                SettingValue::Text(word) => crate::agents::Reach::parse(word),
                _ => None,
            }
            .ok_or_else(|| format!("{key}: off, read or write expected"))?;
            let reach = if !kind.writable && reach == crate::agents::Reach::Write { crate::agents::Reach::Read } else { reach };
            crate::config::set_toml_literal(config_path, key, &format!("\"{}\"", reach.id()))?;
            match crate::agents::legacy_key(id) {
                Some(older) => set_value(config_path, older, &SettingValue::Bool(reach.writes())),
                None => Ok(()),
            }
        }
        // What you have not set yet, chosen by hand: the Porch's card about it has nothing left to say
        // (`agents::earlier_to_say`).
        "mcp.open_unsaid" => {
            set_value(config_path, key, value)?;
            set_value(config_path, "mcp.earlier_said", &SettingValue::Bool(true))
        }
        // Your own health on Settings ▸ AI agents (`[me] health_to_agents` in the persons' store,
        // never config.toml): your own act, written as said. The window writes it on the settings'
        // writer with whether the sharing can bring a lost list back (`persons_rebuildable`);
        // here, a lost list waits for it (review F1 and F2 of 22 December 2026).
        crate::agents::OWN_HEALTH_KEY => {
            let SettingValue::Bool(open) = value else { return Err(format!("{key}: on or off expected")) };
            crate::persons::set_own_health_by_hand(&crate::persons::Persons::default_path(), *open, true).map(|_| ())
        }
        // A person of the household on Settings ▸ AI agents: kept, open, or open with their health
        // (`agents` and `agents_health` in the persons' store; you are always open).
        _ if key.strip_prefix("person.").is_some_and(|id| !id.is_empty() && !id.contains('.')) => person_to_agents(&crate::persons::Persons::default_path(), &key["person.".len()..], value),
        // A client on Settings ▸ AI agents: kept from agents, or open (its mark in its record).
        _ if key.strip_prefix("client.").is_some_and(|id| !id.is_empty() && !id.contains('.')) => {
            let door = crate::clients::door::opening().door().map_err(|e| e.to_string())?;
            client_to_agents(door.as_ref(), &key["client.".len()..], value)
        }
        // What holds for every client's things (`[clients.protect]`), on Settings ▸ AI agents.
        "clients.protect.agents_files" | "clients.protect.keep_tied" => {
            let SettingValue::Bool(on) = value else { return Err(format!("{key}: on or off expected")) };
            crate::config::set_toml_literal(config_path, key, if *on { "true" } else { "false" })
        }
        // After how many years without a contact a client leaves the lists: 0, never.
        ARCHIVE_CLIENTS => {
            let years = match value {
                SettingValue::Int(n) => u32::try_from(*n).ok().filter(|n| *n <= 100),
                SettingValue::Bool(false) => Some(0),
                _ => None,
            }
            .ok_or_else(|| format!("{key}: a number of years expected"))?;
            // Off first, on last: a write that stops between the two archives nobody too early.
            crate::config::set_toml_literal(config_path, ARCHIVE_CLIENTS, "false")?;
            if years > 0 {
                crate::config::set_toml_literal(config_path, "clients.protect.active_years", &years.to_string())?;
                crate::config::set_toml_literal(config_path, ARCHIVE_CLIENTS, "true")?;
            }
            Ok(())
        }
        KEEP_CLIENTS => match value {
            SettingValue::Int(n) if (0..=100).contains(n) => crate::config::set_toml_literal(config_path, KEEP_CLIENTS, &n.to_string()),
            _ => Err(format!("{key}: a number of years expected")),
        },
        HEALTH_PROFESSION => match value {
            SettingValue::Bool(on) => crate::config::set_toml_literal(config_path, HEALTH_PROFESSION, if *on { "\"yes\"" } else { "\"no\"" }),
            SettingValue::Text(said) if matches!(said.as_str(), "" | "yes" | "no") => crate::config::set_toml_literal(config_path, HEALTH_PROFESSION, &format!("\"{said}\"")),
            _ => Err(format!("{key}: yes, no or nothing expected")),
        },
        _ if key.starts_with("project.") && key.ends_with(".routes") => {
            let id = key.trim_start_matches("project.").trim_end_matches(".routes");
            let routes: &[crate::projects::RouteValue] = match value {
                SettingValue::Routes(routes) => routes,
                _ if none => &[],
                _ => return Err(format!("{key}: routes expected")),
            };
            let root = config.records_root().ok_or_else(|| format!("{key}: no notes folder"))?;
            crate::projects::set_routes(&crate::projects::file_in(&root), id, routes)
        }
        // A row of the matrix of what reaches you, its words: read, checked, written whole
        // (`attention::apply`); the older grids' rows ("notify.<kind>", "reach.<row>") land there too.
        _ if key.starts_with("attention.") || key.starts_with("notify.") || key.starts_with("reach.") => crate::attention::apply(config_path, config, key, value),
        // Sioul's own spam filter: one row of the matrix, an action it knows;
        // the three written (an older `mode` read no more, taken out), so that
        // each row keeps what it meant. Thresholds between 0 and 1, the doubt below the spam.
        _ if key.starts_with("spam.actions.") => {
            use crate::spam::{Action, Class};
            let class = Class::read(&key["spam.actions.".len()..]).ok_or_else(|| format!("{key}: spam, unsure or ham"))?;
            let action = match value {
                SettingValue::Text(action) => Action::read(action),
                _ => None,
            }
            .ok_or_else(|| format!("{key}: move, flag or nothing"))?;
            let actions = config.spam.actions().with(class, action);
            for class in Class::ALL {
                set_value(config_path, &format!("spam.action_{}", class.as_str()), &SettingValue::Text(actions.of(class).as_str().into()))?;
            }
            set_value(config_path, "spam.mode", &SettingValue::Text(String::new()))
        }
        // Proven mail your provider called spam: bring it back, mark it, or nothing.
        _ if key.starts_with("spam.proven") => {
            let proven = match value {
                SettingValue::Text(text) => crate::spam::vouched::Proven::read(text),
                _ => None,
            }
            .ok_or_else(|| format!("{key}: bring-back, mark or nothing"))?;
            set_value(config_path, "spam.proven", &SettingValue::Text(proven.as_str().into()))
        }
        "spam.threshold_spam" | "spam.threshold_unsure" => {
            let wanted = match value {
                SettingValue::Float(f) => *f,
                SettingValue::Int(n) => *n as f64,
                _ => return Err(format!("{key}: a number between 0 and 1 expected")),
            };
            if !(wanted.is_finite() && wanted > 0.0 && wanted <= 1.0) {
                return Err(format!("{key}: {wanted} is not between 0 and 1"));
            }
            let (spam, unsure) = config.spam.thresholds();
            let (spam, unsure) = if key == "spam.threshold_spam" { (wanted, f64::from(unsure)) } else { (f64::from(spam), wanted) };
            if unsure >= spam {
                return Err(format!("{key}: unsure ({unsure:.2}) must stay below spam ({spam:.2})"));
            }
            set_value(config_path, key, &SettingValue::Float(wanted))
        }
        // The call screening (Settings ▸ Devices ▸ this phone's card ▸ Call screening): a key at a time, its words checked.
        _ if key.starts_with("screening.") => crate::screening::set(config_path, key, value),
        // How long informative notices last: written within what is read (one to sixty minutes).
        "notices.informative_minutes" => {
            let SettingValue::Int(minutes) = value else { return Err(format!("{key}: minutes expected")) };
            let minutes = crate::notice::Settings { informative_minutes: Some(*minutes) }.minutes();
            set_value(config_path, key, &SettingValue::Int(i64::from(minutes)))
        }
        // "Like the others": the account's own value goes.
        _ if key.starts_with("account.") && key.ends_with(".history_weeks") && *value == SettingValue::Int(-1) => set_value(config_path, key, &SettingValue::Text(String::new())),
        _ if key.starts_with("account.") && key.ends_with(".fetch_minutes") && *value == SettingValue::Int(0) => set_value(config_path, key, &SettingValue::Text(String::new())),
        _ => set_value(config_path, key, value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings' rows, the words tab's among them, are made at once: every word was once
    /// compared with every other. The bound is wide, for a slow machine's debug build.
    #[test]
    fn the_rows_are_made_at_once() {
        let config = Config::default();
        crate::words::Words::of(&config);
        let started = std::time::Instant::now();
        let rows = for_view("parameters", &config, &Translator::new("en"), &[], None);
        println!("{} rows made in {:?}", rows.len(), started.elapsed());
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    }

    /// The Porch's lanes (Porch ⚙, "Projects shown here"): an archived
    /// project is put away, no choice of its own there; a save keeps its
    /// lane as it was, so that it comes back as it was once reopened.
    #[test]
    fn an_archived_project_is_no_choice_of_the_porch_lanes() {
        let dir = std::env::temp_dir().join(format!("sioul-porch-archived-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::projects::FILE), "[[project]]\nid = \"garden\"\ntitle = \"Garden\"\n\n[[project]]\nid = \"move\"\ntitle = \"Moving\"\nstatus = \"closed\"\n\n[[project]]\nid = \"thesis\"\ntitle = \"Thesis\"\nstatus = \"closed\"\narchived = true\n").unwrap();
        let mut config = Config { notes_root: Some(dir.display().to_string()), ..Config::default() };
        config.porch.hidden_projects = vec!["thesis".into()];
        let store = crate::projects::ProjectStore::load(&dir).unwrap();
        let rows = for_view("porch", &config, &Translator::new("en"), &[], Some(&store));
        let row = rows.iter().find(|s| s.key == "porch.projects").expect("Projects shown here");
        assert_eq!(row.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Garden", "Moving"], "a closed one stays a choice, an archived one does not");
        assert_eq!(row.value, SettingValue::Texts(vec!["garden".into(), "move".into()]));
        let file = dir.join("config.toml");
        apply(&file, &config, "porch.projects", &SettingValue::Texts(vec!["garden".into()])).unwrap();
        assert_eq!(Config::load(&file).unwrap().porch.hidden_projects, ["move", "thesis"], "the archived one's lane as it was");
        config.porch.hidden_projects.clear();
        apply(&file, &config, "porch.projects", &SettingValue::Texts(vec!["garden".into(), "move".into()])).unwrap();
        assert!(Config::load(&file).unwrap().porch.hidden_projects.is_empty(), "shown again once reopened, as it was");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The time kept between two events (22 October 2026): shown in
    /// Agenda ⚙, 0 until you set it, and only then counted.
    #[test]
    fn the_time_between_events_is_yours_and_shown() {
        let config = Config::default();
        assert_eq!(config.agenda.between(), 0, "none unless set");
        let rows = for_view("agenda", &config, &Translator::new("en"), &[], None);
        let row = rows.iter().find(|s| s.key == "agenda.between").expect("shown in Agenda ⚙");
        assert_eq!(row.value, SettingValue::Int(0));
        let file = std::env::temp_dir().join(format!("sioul-agenda-between-{}.toml", std::process::id()));
        apply(&file, &config, "agenda.between", &SettingValue::Int(30)).unwrap();
        assert_eq!(Config::load(&file).unwrap().agenda.between(), 30);
        let _ = std::fs::remove_file(&file);
    }

    /// The extensions' list read on this device (Settings ▸ Extensions:
    /// "Another list…", "Back to Sioul's list"; `edit_config`): a file on this
    /// device or an https address is written as typed, trimmed; nothing takes
    /// the key out and Sioul's list is read again; plain http or a relative
    /// path is refused in the window's words, the file as it was.
    #[test]
    fn the_extensions_list_is_set_from_the_window_and_taken_back() {
        let config = Config::default();
        let file = std::env::temp_dir().join(format!("sioul-extensions-list-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let read = || Config::load(&file).unwrap().extensions;
        let trial = if cfg!(windows) { r"C:\trial\manifest.toml" } else { "/srv/trial/manifest.toml" };
        change(&file, "extensions.manifest", None, &SettingValue::Text(format!(" {trial} "))).unwrap();
        assert_eq!(read().manifest.as_deref(), Some(trial));
        assert_eq!(read().manifest_address(), trial);
        let refused = change(&file, "extensions.manifest", None, &SettingValue::Text("http://lists.example.org/manifest.toml".into())).unwrap_err();
        assert_eq!(refused, Translator::new("en").text("extensions-list-refused-address", None));
        assert_eq!(read().manifest.as_deref(), Some(trial), "refused: the file as it was");
        change(&file, "extensions.manifest", None, &SettingValue::Text(String::new())).unwrap();
        assert_eq!(read().manifest, None, "taken out");
        assert_eq!(read().manifest_address(), crate::config::EXTENSIONS_MANIFEST, "Sioul's list again");
        assert!(!std::fs::read_to_string(&file).unwrap().contains("manifest"));
        apply(&file, &config, "extensions.manifest", &SettingValue::Text("https://lists.example.org/manifest.toml".into())).unwrap();
        apply(&file, &config, "extensions.manifest", &SettingValue::Text(crate::config::EXTENSIONS_MANIFEST.into())).unwrap();
        assert_eq!(read().manifest, None, "the repository's own address is Sioul's list: the key taken out");
        let _ = std::fs::remove_file(&file);
    }

    /// How long a new event lasts (5 November 2026): 30 minutes until you
    /// say, shown in Agenda ⚙, written as you set it.
    #[test]
    fn a_new_event_s_length_is_yours_and_shown() {
        let config = Config::default();
        assert_eq!(config.agenda.new_event_minutes(), 30);
        let rows = for_view("agenda", &config, &Translator::new("en"), &[], None);
        let row = rows.iter().find(|s| s.key == "agenda.new_event").expect("shown in Agenda ⚙");
        assert_eq!(row.value, SettingValue::Int(30));
        let file = std::env::temp_dir().join(format!("sioul-agenda-new-event-{}.toml", std::process::id()));
        apply(&file, &config, "agenda.new_event", &SettingValue::Int(45)).unwrap();
        assert_eq!(Config::load(&file).unwrap().agenda.new_event_minutes(), 45);
        // Addresses suggested as you type: on until said off.
        assert!(config.agenda.suggests_addresses());
        assert!(rows.iter().any(|s| s.key == "agenda.suggest_addresses" && s.value == SettingValue::Bool(true)));
        apply(&file, &config, "agenda.suggest_addresses", &SettingValue::Bool(false)).unwrap();
        assert!(!Config::load(&file).unwrap().agenda.suggests_addresses());
        let _ = std::fs::remove_file(&file);
    }

    /// The time zone shown, in Settings ▸ Hours (Agenda ⚙'s before 24 November
    /// 2026, same key): this device's own, named on its one line; a zone of the
    /// database written; a name that is none refused; "" back to this device's.
    #[test]
    fn the_time_zone_is_chosen_or_this_device_s() {
        let config = Config::default();
        let tr = Translator::new("en");
        let rows = for_view("parameters", &config, &tr, &[], None);
        let row = rows.iter().find(|s| s.key == "agenda.time_zone").expect("shown in Settings ▸ Hours");
        assert_eq!(row.section, "hours");
        assert!(!for_view("agenda", &config, &tr, &[], None).iter().any(|s| s.key == "agenda.time_zone"), "not in Agenda ⚙ too");
        assert_eq!(page_of("agenda.time_zone", &config, &tr), None, "a link to it opens Settings");
        assert_eq!((row.kind, &row.value), (Kind::Zone, &SettingValue::Text(String::new())));
        assert!(row.choices[0].label.starts_with("Follow this device ("), "{}", row.choices[0].label);
        let file = std::env::temp_dir().join(format!("sioul-agenda-zone-{}.toml", std::process::id()));
        apply(&file, &config, "agenda.time_zone", &SettingValue::Text("America/New_York".into())).unwrap();
        assert_eq!(Config::load(&file).unwrap().agenda.time_zone.as_deref(), Some("America/New_York"));
        assert!(apply(&file, &config, "agenda.time_zone", &SettingValue::Text("Nowhere/Atlantis".into())).is_err());
        apply(&file, &config, "agenda.time_zone", &SettingValue::Text(String::new())).unwrap();
        assert_eq!(Config::load(&file).unwrap().agenda.time_zone, None, "back to this device's");
        let _ = std::fs::remove_file(&file);
    }

    /// « New agenda… » is in Your agendas, which Agenda ⚙ holds from the first start, before any
    /// account, agenda or task list; what compares or shares agendas waits for one.
    #[test]
    fn your_agendas_are_there_before_any_agenda() {
        let rows = for_view("agenda", &Config::default(), &Translator::new("en"), &[], None);
        assert_eq!(rows.first().map(|s| (s.key.as_str(), s.kind)), Some(("agendas", Kind::Agendas)));
        let none = crate::vdir::collections(crate::vdir::Kind::Calendars).is_empty();
        assert_eq!(rows.iter().any(|s| s.key == "conflicts"), !none);
    }

    /// Where new events go, in Agenda ⚙ (21 October 2026): written
    /// there, read by `agenda::default_calendar_of`; a read-only calendar is
    /// never where they go.
    #[test]
    fn new_events_go_where_the_agenda_says() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let account = "agenda-default";
        crate::vdir::prepare(crate::vdir::Kind::Calendars, account, "personnel", "Personnel", None).unwrap();
        crate::vdir::prepare(crate::vdir::Kind::Calendars, account, "birthdays", "Birthdays", None).unwrap();
        let path = crate::vdir::state_path(account, crate::vdir::Kind::Calendars, "birthdays");
        let mut state = crate::vdir::State::load(&path);
        state.read_only = true;
        state.save(&path).unwrap();
        let config = Config::default();
        let tr = Translator::new("en");
        let rows = for_view("agenda", &config, &tr, &[], None);
        let choice = rows.iter().find(|s| s.key == "agenda.calendar").expect("the setting");
        assert!(choice.choices.iter().any(|c| c.value == SettingValue::Text(format!("{account}/personnel"))));
        assert!(!choice.choices.iter().any(|c| c.value == SettingValue::Text(format!("{account}/birthdays"))), "read only: not offered");
        let file = std::env::temp_dir().join(format!("sioul-agenda-default-{}.toml", std::process::id()));
        apply(&file, &config, "agenda.calendar", &SettingValue::Text(format!("{account}/personnel"))).unwrap();
        assert_eq!(Config::load(&file).unwrap().agenda.calendar.as_deref(), Some(format!("{account}/personnel").as_str()));
        assert_eq!(crate::agenda::default_calendar_of(Some(&format!("{account}/personnel"))).map(|c| c.id).as_deref(), Some("personnel"));
        assert!(crate::agenda::default_calendar_of(Some(&format!("{account}/birthdays"))).is_some_and(|c| c.id != "birthdays"));
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir_all(crate::vdir::Kind::Calendars.root().join(account));
    }

    /// A work or school Microsoft account's shield has no AI to allow, said
    /// in one sentence; a personal one's keeps its switch. Agents' switch for
    /// work accounts shows once there is one, closed.
    #[test]
    fn microsoft_work_accounts_keep_their_mail_from_ais() {
        let config: Config = toml::from_str(
            "[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"you@outlook.com\"\nauth = \"microsoft\"\nmicrosoft_kind = \"personal\"\nsmtp_host = \"smtp-mail.outlook.com\"\nshield = true\nshield_ai = true\n\
             [[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"you@contoso.example\"\nauth = \"microsoft\"\nmicrosoft_kind = \"work\"\nsmtp_host = \"smtp.office365.com\"\nshield = true\nshield_ai = true\n",
        )
        .unwrap();
        let tr = Translator::new("en");
        let rows = |view: &str| for_view(view, &config, &tr, &[], None);
        assert!(rows("account:home").iter().any(|s| s.key == "account.home.shield_ai"));
        let work = rows("account:work");
        assert!(!work.iter().any(|s| s.key == "account.work.shield_ai"), "no AI to allow on a work account");
        assert!(work.iter().any(|s| s.kind == Kind::Note && s.label == tr.text("set-account-shield-ai-work", None)));
        assert!(config.account("home").unwrap().ai_reads() && !config.account("work").unwrap().ai_reads(), "whatever the file says");
        let agents = rows("parameters");
        let switch = agents.iter().find(|s| s.key == "mcp.work_accounts").expect("shown once there is a work account");
        assert_eq!(switch.value, SettingValue::Bool(false), "closed unless opened");
        assert!(!switch.help.is_empty() && !switch.help.starts_with("set-"));
    }

    /// The plain files' rows: before the lists moved, a sentence says nothing
    /// goes yet; a hold waiting for the person's word shows one card and its
    /// two buttons, and none once the word is said.
    /// The plain files' hold is read from the state folder every test shares:
    /// the test that writes one and the test that lists every page's settings
    /// take this lock, so that one never sees the other's card.
    static PLAIN_HELD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_plain_files_hold_shows_one_card_and_two_buttons() {
        let _held = PLAIN_HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::config::stand_ins_only();
        let tr = Translator::new("en");
        let chosen: Config = toml::from_str("[plain]\naccount = \"cloud\"\n").unwrap();
        let notes = |config: &Config| for_view("parameters", config, &tr, &[], None).into_iter().filter(|s| s.section == "files" && s.key.starts_with("note.")).count();
        assert_eq!(notes(&chosen), 1, "the lists not moved: said");
        let held = crate::config::state_dir().join("share").join("plain").join("held.json");
        crate::files::create_dir_all(held.parent().unwrap()).unwrap();
        crate::files::write(&held, br#"{"notes":{"side":"there","count":15,"place":"Notes"}}"#).unwrap();
        let rows = for_view("parameters", &chosen, &tr, &[], None);
        let keys: Vec<&str> = rows.iter().filter(|s| s.key.starts_with("plain.held.")).map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["plain.held.notes.remove", "plain.held.notes.restore"]);
        assert!(rows.iter().any(|s| s.label.contains("15") && s.label.contains("notes are no longer on the server")), "{rows:?}");
        crate::files::write(&held, br#"{"notes":{"side":"here","count":12,"place":"Notes","decided":"remove"}}"#).unwrap();
        assert!(!for_view("parameters", &chosen, &tr, &[], None).iter().any(|s| s.key.starts_with("plain.held.")), "decided: no buttons");
        let _ = crate::files::remove_file(&held);
    }

    #[test]
    fn each_page_has_its_own() {
        let _held = PLAIN_HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let config: Config = toml::from_str("case_store = \"~/Notes\"\n[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nshield = true\nshield_ai = true\n").unwrap();
        let tr = Translator::new("en");
        // The lists that hold only tasks depend on what this computer holds: left out.
        // Your contacts' categories are this computer's: left out too.
        let keys = |view: &str| for_view(view, &config, &tr, &[("acct/plan".into(), "Plan".into())], None).into_iter().filter(|s| s.kind != Kind::Note && s.key != "task_lists" && !s.key.starts_with(crate::porch::CATEGORY) && !s.key.starts_with(crate::porch::CONTACT)).map(|s| s.key).collect::<Vec<_>>();
        // The notes folder first (the projects' file's renaming shows only for a folder holding its
        // first name: `the_projects_file_is_renamed_on_demand`), then where new notes go.
        assert_eq!(keys("notes"), vec!["case_store", "notes_folder", "looks.note"]);
        // Mail's own: how often mail is fetched is Accounts', how text reads Settings ▸ Display's.
        assert_eq!(keys("mail"), vec!["mail.images", "mail.images_from", "mail.gravatar", "mail.pictures_network", "mail.filter", "spam.actions", "spam.proven", "mail.leave_on_spam", "spam.threshold_spam", "spam.threshold_unsure", "spam.filter", "topics.list", "mail.leave_spam"]);
        // An address's own, on its card in Accounts; what all share, at the top (how often,
        // beside how far back) and under them (the AI's key).
        assert_eq!(keys("account:a"), vec!["account.a.area", "account.a.history_weeks", "account.a.fetch_minutes", "account.a.shield", "account.a.shield_ai"]);
        // A folder chosen for forged mail: its two switches, off until said, on the address's card alone.
        let forged: Config = toml::from_str("[[account]]\nid = \"f\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nforged_folder = \"Usurpations\"\n").unwrap();
        let rows = for_view("account:f", &forged, &tr, &[], None);
        let switch = |key: &str| rows.iter().find(|s| s.key == key).map(|s| s.value.clone());
        assert_eq!((switch("account.f.forged_move"), switch("account.f.mark_phishing")), (Some(SettingValue::Bool(false)), Some(SettingValue::Bool(false))));
        assert_eq!(keys("accounts"), vec!["fetch_minutes", "ai_key"]);
        assert_eq!(keys("tasks"), vec!["office_hours", "tasks.kind", "tasks.estimate", "tasks.list", "tasks.new_area", "tasks.blocks", "tasks.block_alarms", "days_folder", "days_enter", "door.reminders.waits", "tasks.dry.rain_chance", "tasks.dry.rain_mm", "tasks.dry.min_temperature", "tasks.dry.gusts", "travel.way", "planning.start", "planning.window_days", "planning.even_days", "planning.gain_slots", "planning.pace", "quiet.work", "quiet.personal", "looks.category"]);
        assert_eq!(for_view("tasks", &config, &tr, &[("acct/plan".into(), "Plan".into())], None).iter().find(|s| s.key == "tasks.list").unwrap().choices.len(), 2);
        // A lane's help holds no setting: the senders you know are Porch ⚙'s alone, the
        // automatic senders' words Settings ▸ Words'.
        for lane in ["lane:people", "lane:screener", "lane:filed"] {
            assert!(for_view(lane, &config, &tr, &[], None).is_empty(), "{lane}");
        }
        // The Porch: its letters and its own sorting; every lane said once, none with another page's settings.
        let porch = for_view("porch", &config, &tr, &[], None);
        let notes = porch.iter().filter(|s| s.kind == Kind::Note).count();
        // The order, then public, what you sent yourself, people, filed, screener, less important, spam (the review queue and set aside, one section), forged, hostile.
        assert_eq!(notes, 1 + 9, "{porch:?}");
        // The letters' folder is on the Letters page, with the letters.
        assert_eq!(keys("porch"), vec!["porch.calls", "porch.voicemail_seconds", "known"]);
        assert_eq!(porch.iter().find(|s| s.key == "known").map(|s| s.group.as_str()), Some(tr.text("lane-people", None).as_str()), "under the people's lane");
        assert_eq!(keys("letters"), vec!["letters.folder", "letters.inbox", "letters.format", "letters.envelope", "letters.envelopes", "letters.from_shows", "looks.letter"]);
        assert_eq!(keys("papers"), vec!["papers.folder", "looks.paper"]);
        assert_eq!(keys("supplies"), vec!["supplies.list", "supplies.compare", "looks.supply"]);
        assert_eq!(keys("clients"), vec!["clients.word", ARCHIVE_CLIENTS, KEEP_CLIENTS]);
        // Each type's tags with their looks, last in its own page's ⚙ (docs/looks.md).
        assert_eq!(keys("bookmarks"), vec!["looks.bookmark"]);
        // No line says where another page's setting is: the lanes' help says it, by their mail.
        assert!(porch.iter().all(|s| !s.help.contains("Accounts") && !s.label.contains("Accounts") && !s.help.contains("Settings") && !s.label.contains("Settings ▸")), "{porch:?}");
        assert!(crate::view::lanes(&config, None, &tr).iter().any(|l| l.rules.contains(&tr.text("rule-where-shield", None))), "the lane's help still says where the shield is");
        // Sioul as a whole: language and looks, your folder, hours, what reaches you, reminders, pauses, invoices;
        // the words tab apart (`the_words_tab`).
        // (The projects' file's renaming shows only for a notes folder holding its first name: `the_projects_file_is_renamed_on_demand`.)
        // (The rows of Settings ▸ AI agents for each project, person and client, and what holds for every client, show only
        // when there are some on this computer: `the_agents_page_in_its_order`.)
        let parameters: Vec<String> = keys("parameters").into_iter().filter(|k| !k.starts_with("words.") && k != "projects.rename" && !["project", "person", "client"].contains(&k.as_str()) && !k.starts_with("clients.protect.")).collect();
        assert_eq!(
            parameters,
            vec![
                // colour: "screen_colours" and "calmer_colours" are the Sites page's (below).
                "language", "theme", "reading.face", "places_named", "passwords_shown", "reading.family", "reading.size", "reading.spacing", "rows.preset", "rows.pictures", "rows.opacity", "reading.emoji", "rows.no_emoji", "rows.colour_coding", "rows.marks", "rows.category_icon",
                "weather.air_quality", "device_kind", "plain.carry", "plain.account", "agenda.time_zone", "window", "window.admin", "window.household", "for_you", "needs", "time_off", "reminders.mail", "reminders.mail_newsletters", "reminders.gather", "notices.informative_minutes", "reminders.gathered", "free_time.nothing",
                "dnd.focus", "dnd.pauses", "dnd.sleep", "reminders.before_event", "reminders.asked_days", "reminders.waits", "reminders.payment_days", "presets.paper-renewal-told.on", "presets.contract-notice-told.on", "presets.invoice-due-told.on", "reminders_closed",
                "free_time.moves", "free_time.latest_after", "free_time.movement", "pause.helps", "pause.grounding", "pause.sounds", "pause.breathing", "pause.pace", "pause.after", "pause.country", "invoice",
                "invoice.folder", "invoice.care_folder", "invoice.rate", "features.ai", "connect.claude-code", "connect.program", "mcp.reach", "mcp.calls", "agents.own_health", "mcp.outside_projects", "mcp.open_unsaid", "mcp.rules_on", "mcp.autoreplies", "mcp.unsubscribe", "mcp.ring", "mcp.share_availability", "mcp.purge_trash", "mcp.whereabouts", "mcp.show_codes", "mcp.show_numbers",
                "features.clients", "features.supplies", "features.time", "features.invoices", "features.budgets", "features.papers", "features.letters", "features.health"
            ]
        );
        // Notes, papers and letters on your server: the Sharing tab's, the folders there once an account is chosen.
        let chosen: Config = toml::from_str("[plain]\naccount = \"cloud\"\n").unwrap();
        let plain: Vec<String> = for_view("parameters", &chosen, &tr, &[], None).into_iter().filter(|s| s.key.starts_with("plain.")).map(|s| format!("{} {}", s.section, s.key)).collect();
        assert_eq!(plain, ["files plain.carry", "files plain.account", "files plain.notes", "files plain.papers", "files plain.letters"]);
        let sealed: Config = toml::from_str("[plain]\ncarry = \"sealed\"\naccount = \"cloud\"\n").unwrap();
        assert_eq!(for_view("parameters", &sealed, &tr, &[], None).iter().filter(|s| s.key.starts_with("plain.")).count(), 1, "sealed: the choice alone");
        assert_eq!(chosen.plain.place("notes").as_deref(), Some("Notes"));
        let named: Config = toml::from_str("[plain]\nnotes = \"/Documents//Mes notes/\"\npapers = \"  \"\nletters = \"../out\"\n").unwrap();
        assert_eq!((named.plain.place("notes").as_deref(), named.plain.place("papers").as_deref(), named.plain.place("letters")), (Some("Documents/Mes notes"), Some("Papers"), None));
        // The invoices' keys of before November 2026 keep their meaning: a
        // table written with them alone is read as it was (`invoice::life`:
        // France, an EI, the micro regime and the franchise for a VAT line
        // citing 293 B; "elsewhere" otherwise). Settings ▸ Invoices is the
        // window's own block (`Kind::Invoicing`), which asks such a table its
        // legal form once (the app's `invoices::settings_view`).
        let older: Config = toml::from_str("[invoice]\nname = \"Camille Exemple EI\"\naddress = \"2 place de l’Exemple\\n69001 Lyon\"\nsiret = \"732 829 320 00017\"\nvat = \"TVA non applicable, art. 293 B du CGI\"\nprefix = \"\"\ncurrency = \"EUR\"\npayment = \"IBAN FR76\"\nrate = 60.0\n").unwrap();
        let shown: Vec<Setting> = for_view("parameters", &older, &tr, &[], None).into_iter().filter(|s| s.section == "invoices").collect();
        assert_eq!(shown.iter().map(|s| (s.key.as_str(), s.kind)).collect::<Vec<_>>(), [("invoice", Kind::Invoicing), ("invoice.folder", Kind::Folder), ("invoice.care_folder", Kind::Folder), ("invoice.rate", Kind::Float)]);
        let care = shown.iter().find(|s| s.key == crate::invoice::CARE_KEY).unwrap();
        assert_eq!(care.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(), ["", "same", "none"].map(|v| SettingValue::Text(v.into())), "not said yet, as the others, nowhere; a folder of yours besides");
        assert_eq!(crate::invoice::life::legal_form_of(&older.invoice), "", "a table from before says none");
        let today: jiff::civil::Date = "2026-11-16".parse().unwrap();
        assert_eq!(crate::invoice::life::preset_of(&older.invoice).id, "fr");
        assert_eq!(crate::invoice::life::scheme_on(&older.invoice, today), ("franchise".to_string(), "TVA non applicable, art. 293 B du CGI".to_string()));
        assert_eq!(crate::invoice::life::issuer_on(&older.invoice, today).name, "Camille Exemple EI", "as typed: the form not said yet");
        // Settings ▸ Hours: the two weeks under their heading, then the usual meals, naps and night under
        // theirs (the window's own block, every page reading the time now), then the days off under theirs.
        let hours: Vec<(String, Kind, String)> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "hours").map(|s| (s.key, s.kind, s.group)).collect();
        assert_eq!(
            hours,
            [("agenda.time_zone", Kind::Zone, ""), ("window", Kind::Windows, "Working hours and quiet time"), ("window.admin", Kind::Windows, "Working hours and quiet time"), ("window.household", Kind::Windows, "Working hours and quiet time"), ("for_you", Kind::ForYou, "Time for you"), ("needs", Kind::Needs, "Meals, rest and sleep"), ("time_off", Kind::TimeOff, "Vacations and holidays")].map(|(k, kind, g)| (k.to_string(), kind, g.to_string()))
        );
        // Review 23: the hours of « Ménage » are greyed while no work or admin hours are set; not once there are.
        let household = |c: &Config| for_view("parameters", c, &tr, &[], None).into_iter().find(|s| s.key == "window.household").map(|s| s.idle);
        assert_eq!(household(&Config::default()), Some(true), "alone they change nothing");
        let worked: Config = toml::from_str("[[window]]\nday = \"mon\"\nstart = \"09:00\"\nend = \"17:00\"\n").unwrap();
        assert_eq!(household(&worked), Some(false));
        // What reaches you: its switches in their own tab; the matrix is the tab's (`attention::grid`), no setting of it here.
        let attention: Vec<Setting> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "attention").collect();
        assert_eq!(attention.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["reminders.mail", "reminders.mail_newsletters", "reminders.gather", "notices.informative_minutes", "reminders.gathered", "free_time.nothing", "dnd.focus", "dnd.pauses", "dnd.sleep"]);
        assert!(attention.iter().all(|s| !s.label.starts_with("set-") && !s.help.starts_with("set-")));
        // Nothing is set in two places: a setting has one owner (24 November 2026: how text
        // reads, once in Porch ⚙, Mail ⚙ and Notes' "Aa", is Settings ▸ Display's alone).
        let mut seen: std::collections::BTreeMap<String, &str> = std::collections::BTreeMap::new();
        let look: Vec<String> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "look").map(|s| s.key).collect();
        assert_eq!(look, ["language", "theme", "reading.face", "places_named", "passwords_shown", "reading.family", "reading.size", "reading.spacing", "rows.preset", "rows.pictures", "rows.opacity", "reading.emoji", "rows.no_emoji", "rows.colour_coding", "rows.marks", "rows.category_icon", "weather.air_quality"], "what this device is: its card in Devices alone");
        assert!(for_view("reading", &config, &tr, &[], None).is_empty(), "no reading panel of its own");
        // Who is on which list; when each list reaches you is the matrix's (What reaches you ▸ By person).
        assert_eq!(keys("senders"), vec!["safe", "restricted", "blocked"]);
        // The address books' own block first (wave D), whatever this computer holds.
        assert_eq!(keys("contacts"), vec!["addressbooks", "contacts.book", "contacts.batches", "map.search", "contacts.public_hours", "map.geocode", "map.tiles", "contacts.region", "looks.group"]);
        // The sites' colours, which only the Sites page reads; Bitwarden is Accounts' card alone.
        assert_eq!(keys("sites"), vec!["screen_colours", "calmer_colours"]);
        // 15cb: black and white, the fourth choice of calmer colours.
        let calmer = for_view("sites", &config, &tr, &[], None).into_iter().find(|s| s.key == "calmer_colours").unwrap();
        assert_eq!(calmer.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(), ["", "little", "more", "grey"].map(|v| SettingValue::Text(v.into())));
        // Bitwarden, Accounts' card: its account, its server, the lock after a time (the
        // vault's state once an e-mail is set: `the_vault_s_card_holds_its_account`).
        assert_eq!(keys("bitwarden"), vec!["bitwarden.email", "bitwarden.server", "bitwarden.lock_after"]);
        // Three reminders live in Settings ▸ Reminders (the owner's answer 2A of 16 December 2026),
        // each page's ⚙ keeping its door: before an event in the Agenda's (its calendars, which this
        // computer may hold, left out), a wait over in the Tasks' (above), a planned payment in Money's.
        let agenda = keys("agenda");
        assert_eq!(agenda[agenda.iter().position(|k| k == "agenda.new_event").unwrap() + 1], "door.reminders.before_event", "{agenda:?}");
        assert_eq!(keys("money"), vec!["door.reminders.payment_days"]);
        let door = for_view("money", &config, &tr, &[], None).remove(0);
        assert_eq!((door.kind, door.value, door.label), (Kind::Door, SettingValue::Text("reminders.payment_days".into()), tr.text("set-reminders-payment", None)));
        // The multimedia messages sent from here: the Texts page's own block.
        assert_eq!(for_view("texts", &config, &tr, &[], None).iter().map(|s| (s.key.as_str(), s.kind)).collect::<Vec<_>>(), [("texts.sending", Kind::TextsSending)]);
        let regions = for_view("contacts", &config, &tr, &[], None).into_iter().find(|s| s.key == "contacts.region").unwrap().choices;
        assert!(regions.len() > 30 && regions.iter().all(|c| !c.label.starts_with("country-")), "{regions:?}");
        for view in ["porch", "mail", "accounts", "account:a", "senders", "agenda", "tasks", "notes", "sites", "bitwarden", "money", "texts", "contacts", "letters", "papers", "supplies", "clients", "bookmarks", "parameters"] {
            for key in keys(view) {
                if let Some(other) = seen.insert(key.clone(), view) {
                    panic!("{key} is set in {other} and in {view}");
                }
            }
        }
        for view in ["notes", "mail", "account:a", "tasks", "porch", "parameters", "sites", "bitwarden", "money", "contacts", "agenda", "letters", "papers", "supplies", "clients", "bookmarks"] {
            assert!(for_view(view, &config, &tr, &[], None).iter().all(|s| !s.label.starts_with("set-") && !s.help.starts_with("set-")), "{view}: a sentence is missing");
        }
    }

    /// "Archive a client by itself" is one question for two keys: the years
    /// written with the switch, never the switch alone; a file's own number offered too.
    #[test]
    fn archiving_a_client_by_itself_is_one_question() {
        let folder = std::env::temp_dir().join(format!("sioul-settings-archive-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sioul.toml");
        std::fs::write(&path, "").unwrap();
        let row = |config: &Config| for_view("clients", config, &Translator::new("en"), &[], None).into_iter().find(|s| s.key == ARCHIVE_CLIENTS).unwrap();
        let read = || Config::load(&path).unwrap();
        assert_eq!(row(&read()).value, SettingValue::Int(0), "never, until it is asked");
        apply(&path, &read(), ARCHIVE_CLIENTS, &SettingValue::Int(5)).unwrap();
        let protect = read().clients.protect;
        assert_eq!((protect.archive_by_itself, protect.active_years), (true, 5));
        apply(&path, &read(), ARCHIVE_CLIENTS, &SettingValue::Int(7)).unwrap();
        let shown = row(&read());
        assert_eq!((shown.value, shown.choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" / ").replace(['\u{2068}', '\u{2069}'], "")), (SettingValue::Int(7), "Never / After a year / After 2 years / After 3 years / After 5 years / After 7 years / After 10 years".to_string()));
        assert!(apply(&path, &read(), ARCHIVE_CLIENTS, &SettingValue::Int(-1)).is_err() && read().clients.protect.active_years == 7);
        apply(&path, &read(), ARCHIVE_CLIENTS, &SettingValue::Int(0)).unwrap();
        assert!(!read().clients.protect.archive_by_itself);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The keeping time of a client's file: none until it is chosen; the question
    /// of the health profession comes with it, the one thing it changes.
    #[test]
    fn a_client_file_keeping_time_is_chosen_and_then_asks_for_health() {
        let folder = std::env::temp_dir().join(format!("sioul-settings-kept-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sioul.toml");
        std::fs::write(&path, "").unwrap();
        let row = |key: &str| for_view("clients", &Config::load(&path).unwrap(), &Translator::new("en"), &[], None).into_iter().find(|s| s.key == key);
        let set = |key: &str, value: SettingValue| apply(&path, &Config::load(&path).unwrap(), key, &value);
        assert_eq!((row(KEEP_CLIENTS).unwrap().value, row(HEALTH_PROFESSION).is_none()), (SettingValue::Int(0), true));
        set(KEEP_CLIENTS, SettingValue::Int(20)).unwrap();
        assert_eq!((row(KEEP_CLIENTS).unwrap().value, row(HEALTH_PROFESSION).unwrap().value), (SettingValue::Int(20), SettingValue::Text(String::new())), "not answered is no answer");
        set(HEALTH_PROFESSION, SettingValue::Text("yes".into())).unwrap();
        let protect = Config::load(&path).unwrap().clients.protect;
        assert!(protect.health_profession() && protect.kept_years == 20);
        assert!(set(KEEP_CLIENTS, SettingValue::Int(-1)).is_err() && set(HEALTH_PROFESSION, SettingValue::Int(1)).is_err() && set(HEALTH_PROFESSION, SettingValue::Text("perhaps".into())).is_err());
        // Without a keeping time: once a health mark exists, in the template or on a thing of a file, and while an answer stands.
        for (written, asks) in [("", false), ("[clients.folder.x]\nname = \"X\"\n", false), ("[clients.folder.x]\nname = \"X\"\nhealth = true\n", true), ("[clients.kind.k]\nname = \"K\"\nhealth = true\n", true), ("[clients.kind.k]\nname = \"K\"\n[clients.kind.k.field.f]\nname = \"F\"\ntype = \"line\"\nhealth = true\n", true), ("[clients.protect]\nhealth_profession = \"no\"\n", true)] {
            std::fs::write(&path, written).unwrap();
            assert_eq!(row(HEALTH_PROFESSION).is_some(), asks, "{written}");
        }
        std::fs::write(&path, "").unwrap();
        crate::clients::protect::health_first_used(&path, &Config::load(&path).unwrap().clients.protect).unwrap();
        assert_eq!(row(HEALTH_PROFESSION).unwrap().value, SettingValue::Text(String::new()), "asked, not answered");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The air beside the weather has its one place in Settings ▸ Display,
    /// under Weather: on unless set off, as the file says.
    #[test]
    fn the_air_quality_switch_is_in_settings_look() {
        let tr = Translator::new("en");
        for (file, on) in [("", true), ("[weather]\nair_quality = false\n", false), ("[weather]\nair_quality = true\n", true)] {
            let config: Config = toml::from_str(file).unwrap();
            let rows = for_view("parameters", &config, &tr, &[], None);
            let row = rows.iter().find(|s| s.key == "weather.air_quality").expect("in Settings");
            assert_eq!((row.kind, row.section.as_str(), row.group.as_str(), &row.value), (Kind::Bool, "look", "Weather", &SettingValue::Bool(on)), "{file}");
            assert_eq!(row.label, "Show the air quality, pollen and desert dust");
            assert_eq!(page_of("weather.air_quality", &config, &tr), None, "Settings, no page's ⚙");
        }
    }

    /// A link to a setting by its key opens the page whose ⚙ holds it: the
    /// sites' colours on the Sites page; what Settings holds, Settings
    /// (None); the page's own name, its ⚙.
    #[test]
    fn a_link_by_key_opens_the_page_that_holds_it() {
        let config: Config = toml::from_str("").unwrap();
        let tr = Translator::new("en");
        for (key, page) in [("screen_colours", Some("sites")), ("calmer_colours", Some("sites")), ("sites", Some("sites")), ("case_store", Some("notes")), ("notes_folder", Some("notes")), ("files", None), ("bitwarden", Some("bitwarden")), ("bitwarden.email", Some("bitwarden")), ("bitwarden.server", Some("bitwarden")), ("bitwarden.lock_after", Some("bitwarden")), ("reminders.before_event", None), ("reminders.waits", None), ("reminders.payment_days", None), ("door.reminders.waits", Some("tasks")), ("money", Some("money")), ("porch.voicemail_seconds", Some("porch")), ("porch.calls", Some("porch")), ("texts", Some("texts")), ("texts.sending", Some("texts")), ("reminders.asked_days", None), ("reminders_closed", None), ("reminders.gathered", None), ("theme", None), ("window", None), ("needs", None), ("time_off", None), ("words.languages", None), ("attention.pause", None)] {
            assert_eq!(page_of(key, &config, &tr), page, "{key}");
        }
        // Each page's settings are its own: none of them is in Settings too.
        let parameters: Vec<String> = for_view("parameters", &config, &tr, &[], None).into_iter().map(|s| s.key).collect();
        for page in PAGES {
            // The lists that hold only tasks show only when the folders hold some, which another
            // test's stand-ins may.
            for row in for_view(page, &config, &tr, &[], None).into_iter().filter(|s| s.kind != Kind::Note && s.key != "task_lists") {
                assert!(!parameters.contains(&row.key), "{} is in {page} and in Settings", row.key);
                assert_eq!(page_of(&row.key, &config, &tr), Some(*page), "{}", row.key);
            }
        }
    }

    /// The palette's settings: each once, in the page a link by its key opens
    /// too; words to find it by; no value; Settings' tabs, those of the page;
    /// nothing of a feature that is off.
    #[test]
    fn the_palette_finds_every_setting_in_its_one_place() {
        let config: Config = toml::from_str("").unwrap();
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let all = index(&config, &tr, &crate::features::Features::all_on());
            let mut keys = HashSet::new();
            for named in all.iter().skip(SECTIONS.len()) {
                assert!(keys.insert(&named.key), "{} is found twice", named.key);
                assert!(!named.label.starts_with("set-"), "{} has no words", named.key);
                let page = page_of(&named.key, &config, &tr);
                assert!(MORE_PAGES.contains(&named.view) || named.view == page.unwrap_or("settings"), "{}: {} and {page:?}", named.key, named.view);
            }
            for (key, view) in [("theme", "settings"), ("calmer_colours", "sites"), ("contacts.region", "contacts"), ("files", "settings"), ("extensions", "settings")] {
                assert!(all.iter().any(|n| n.key == key && n.view == view), "{key} in {view}");
            }
            assert!(all.iter().all(|n| !n.key.starts_with("door.") && !n.key.starts_with("note.")));
        }
        let page = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../sioul-app/qml/ParametersPage.qml")).unwrap();
        let tabs = SECTIONS.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join(", ");
        assert!(page.contains(&format!("sections: [{tabs}]")), "Settings shows other tabs");
    }

    /// Bitwarden's card in Accounts: its account and server, then the vault's
    /// state (open or locked, with Unlock and Lock) once an e-mail is set, then
    /// the lock after a time; its one place: the Sites page's ⚙ says nothing of it.
    #[test]
    fn the_vault_s_card_holds_its_account() {
        let tr = Translator::new("en");
        let set: Config = toml::from_str("[bitwarden]\nemail = \"jane@example.org\"\nlock_after = 15\n").unwrap();
        let rows = for_view("bitwarden", &set, &tr, &[], None);
        assert_eq!(rows.iter().map(|s| (s.key.as_str(), s.kind)).collect::<Vec<_>>(), [("bitwarden.email", Kind::Text), ("bitwarden.server", Kind::Text), ("bitwarden_vault", Kind::Vault), ("bitwarden.lock_after", Kind::Choice)]);
        assert_eq!(rows[0].value, SettingValue::Text("jane@example.org".into()));
        assert_eq!(rows[3].value, SettingValue::Int(15));
        assert_eq!(page_of("bitwarden_vault", &set, &tr), Some("bitwarden"));
        let sites = for_view("sites", &set, &tr, &[], None);
        assert!(sites.iter().all(|s| !s.key.contains("bitwarden") && !s.help.contains("Bitwarden")), "nothing of Bitwarden in Sites, not even where it is: {sites:?}");
    }

    /// The words tab: the languages and countries ticked, then each line's
    /// note and lists, every word said in both languages; the automatic
    /// senders' older whole list shown as it wins, then written as a
    /// difference; a named list's chips read back; a line taken back.
    #[test]
    fn the_words_tab() {
        let dir = std::env::temp_dir().join(format!("sioul-words-tab-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "filed_words = [\"noreply\", \"robot\"]\n\n[words]\nlanguages = [\"fr\", \"en\"]\ncountries = [\"FR\"]\n").unwrap();
        let config = Config::load(&path).unwrap();
        for language in ["en", "fr"] {
            let rows: Vec<Setting> = for_view("parameters", &config, &Translator::new(language), &[], None).into_iter().filter(|s| s.section == "words").collect();
            assert_eq!((rows[0].key.as_str(), rows[1].key.as_str()), ("words.languages", "words.countries"));
            assert!(rows[..2].iter().all(|s| !s.choices.is_empty() && s.choices.iter().all(|c| !c.label.starts_with("words-") && !c.label.starts_with("country-"))), "{language}");
            for (_, line, lists) in WORD_LINES {
                let note = rows.iter().find(|s| s.key == format!("words.about.{line}")).unwrap_or_else(|| panic!("{line}"));
                let said = [&note.label, &note.help, &note.unit, &note.group];
                assert!(said.iter().all(|w| !w.is_empty() && !w.starts_with("words-")), "{language}: {line}: {note:?}");
                for list in lists.iter() {
                    let row = rows.iter().find(|s| s.key == format!("words.{list}")).unwrap_or_else(|| panic!("{list}"));
                    assert!(row.kind == Kind::Words && !row.label.starts_with("words-") && !row.help.starts_with("words-"), "{language}: {list}: {row:?}");
                }
            }
        }
        let rows = for_view("parameters", &config, &Translator::new("en"), &[], None);
        let row = |key: &str| rows.iter().find(|s| s.key == key).cloned().unwrap();
        // The older whole list as it wins, your own words first.
        assert_eq!(row("words.senders.automatic").value, SettingValue::Texts(vec!["robot".into(), "noreply".into()]));
        assert!(row("words.about.senders").help.contains("added"), "{:?}", row("words.about.senders"));
        apply(&path, &config, "words.senders.automatic", &SettingValue::Texts(vec!["noreply".into(), "no-reply".into(), "robot".into()])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("filed_words") && text.contains("[words.senders.automatic]"), "{text}");
        let config = Config::load(&path).unwrap();
        let mut automatic = crate::words::Words::of(&config).senders.automatic.clone();
        automatic.sort();
        assert_eq!(automatic, ["no-reply", "noreply", "robot"]);
        // A brand of yours, with its domains; one without them refused.
        let SettingValue::Texts(mut chips) = row("words.brands.brands").value else { panic!("brands") };
        chips.push("Ma Banque: mabanque.example, mabanque.fr".into());
        apply(&path, &config, "words.brands.brands", &SettingValue::Texts(chips.clone())).unwrap();
        let config = Config::load(&path).unwrap();
        assert!(crate::words::Words::of(&config).brands.brands.iter().any(|(n, d)| n == "Ma Banque" && d.len() == 2));
        chips.push("Sans Domaine".into());
        assert!(apply(&path, &config, "words.brands.brands", &SettingValue::Texts(chips)).is_err());
        // A single letter refused, said in words, the file left as it was; a word of two kept, and a list
        // whose own words are that short takes one.
        let before = std::fs::read_to_string(&path).unwrap();
        let with = |list: &str, word: &str| {
            let mut words = crate::words::compared(&config).yours.list(list).to_vec();
            words.push(word.into());
            SettingValue::Texts(words)
        };
        let refused = apply(&path, &config, "words.codes.code", &with("codes.code", " É ")).unwrap_err();
        assert!(refused.contains('É') && !refused.contains("words-too-short"), "{refused}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        apply(&path, &config, "words.codes.code", &with("codes.code", "mdp")).unwrap();
        // One language at least; then lines taken back to the packs.
        assert!(apply(&path, &config, "words.languages", &serde_json::from_str("[]").unwrap()).is_err());
        apply(&path, &config, "words.languages", &SettingValue::Texts(vec!["en".into()])).unwrap();
        apply(&path, &config, "words.reset.senders", &SettingValue::Bool(true)).unwrap();
        apply(&path, &config, "words.reset.brands", &SettingValue::Bool(true)).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(crate::words::languages(&config), ["en"]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("senders") && !text.contains("brands"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A list's change from the window is set over the list as the files hold
    /// it now (`change`): an entry another device added since the row was
    /// shown stays; the one taken out goes; working hours and senders alike;
    /// nothing changed since: the window's list as it sent it, its order kept
    /// (third review, T1, T2 and the sweep of the window's editors).
    /// The person's own choice of a notes folder inside Sioul's own folders is
    /// written (the rule of 26 November 2026; the window shows the trade-off
    /// first); an agent's choice of the notes', papers' or letters' folder, or
    /// of where scans arrive, in (or holding) any of Sioul's four folders is refused (`own_folder_refused`, a
    /// hardening of 27 December 2026); anywhere else, and any other key, as before.
    #[test]
    fn the_notes_folder_never_lies_among_sioul_s_own_files() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-notes-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        let inside = crate::config::state_dir().join("notes");
        change(&path, "case_store", None, &SettingValue::Text(inside.display().to_string())).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("case_store"), "the person's own choice, written");
        for key in OWN_FOLDER_KEYS {
            for refused in [crate::config::config_dir().join("x"), crate::config::data_dir(), crate::config::state_dir().join("notes"), crate::config::cache_dir().join("a/b")] {
                let why = own_folder_refused(key, &refused.display().to_string());
                assert!(why.as_deref().is_some_and(|w| w.contains(key) && w.contains("Sioul's own folders")), "{key} at {}: {why:?}", refused.display());
            }
            assert_eq!(own_folder_refused(key, &dir.join("Notes").display().to_string()), None, "{key} elsewhere");
            // A folder that holds one of Sioul's own through no hidden name (the data folder's
            // parent), and a place not made yet under Sioul's own: refused too.
            let holder = crate::config::data_dir().parent().unwrap().to_path_buf();
            assert!(own_folder_refused(key, &holder.display().to_string()).is_some_and(|w| w.contains("Sioul's own folders")), "{key} around Sioul's data folder");
            assert!(own_folder_refused(key, &crate::config::state_dir().join("not/made/yet").display().to_string()).is_some(), "{key} not made yet");
            assert_eq!(own_folder_refused(key, "  "), None, "{key}: Sioul's default");
        }
        assert!(own_folder_refused("letters.inbox", &crate::config::state_dir().display().to_string()).is_some(), "where scans arrive: every PDF and picture there is read as a letter");
        assert_eq!(own_folder_refused("share.folder", &crate::config::state_dir().display().to_string()), None, "another key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_changed_from_the_window_keeps_what_arrived_meanwhile() {
        let dir = std::env::temp_dir().join(format!("sioul-change-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("known_senders = \"{}\"\n", dir.join("known.txt").display().to_string().replace('\\', "/"))).unwrap();
        let known = Config::load(&path).unwrap().known_senders_path();
        std::fs::write(&known, "jane@example.org\nbob@example.org\n").unwrap();
        let texts = |list: &[&str]| SettingValue::Texts(list.iter().map(|s| s.to_string()).collect());
        let shown = texts(&["bob@example.org", "jane@example.org"]);
        // Another device adds Ada meanwhile; the window takes Bob out and adds Zoé.
        std::fs::write(&known, "jane@example.org\nbob@example.org\nada@example.org\n").unwrap();
        change(&path, "known", Some(&shown), &texts(&["jane@example.org", "zoe@example.org"])).unwrap();
        let mut now = SenderList::load(&known).entries();
        now.sort();
        assert_eq!(now, ["ada@example.org", "jane@example.org", "zoe@example.org"]);
        // The lists of words: the pause's helps, reordered by the window with nothing new: its order.
        set_value(&path, "pause.helps", &texts(&["Tea", "A walk"])).unwrap();
        change(&path, "pause.helps", Some(&texts(&["Tea", "A walk"])), &texts(&["A walk", "Tea"])).unwrap();
        assert_eq!(Config::load(&path).unwrap().pause.helps, ["A walk", "Tea"]);
        // The senders whose pictures load (review S8): one added here over a list another
        // device added to since keeps both; one taken back by its × goes.
        set_value(&path, "mail.images_from", &texts(&["news@shop.example.org"])).unwrap();
        set_value(&path, "mail.images_from", &texts(&["news@shop.example.org", "team@club.example.org"])).unwrap();
        change(&path, "mail.images_from", Some(&texts(&["news@shop.example.org"])), &texts(&["news@shop.example.org", "info@bank.example.org"])).unwrap();
        assert_eq!(Config::load(&path).unwrap().mail.images_from, ["news@shop.example.org", "info@bank.example.org", "team@club.example.org"]);
        change(&path, "mail.images_from", Some(&texts(&["news@shop.example.org", "info@bank.example.org", "team@club.example.org"])), &texts(&["info@bank.example.org", "team@club.example.org"])).unwrap();
        assert_eq!(Config::load(&path).unwrap().mail.images_from, ["info@bank.example.org", "team@club.example.org"]);
        // Rebased by hand: the window's order for what it holds, what it never showed after.
        assert_eq!(rebased(&[1, 2, 3], &[3, 1, 4], &[1, 2, 3, 5]), [3, 1, 4, 5]);
        assert_eq!(rebase(&SettingValue::Ints(Vec::new()), &texts(&["a"]), &texts(&["b"])), texts(&["a", "b"]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One element of a structured list changed on two devices at once keeps
    /// one version, the later change, never both: a day off by its id (end to
    /// end, its table and id kept), a route at its place (fourth review, R4c).
    /// A day's window is named by its rank only while it is the one shown
    /// (fifth review).
    #[test]
    fn an_element_changed_on_two_devices_stays_one() {
        use crate::config::{TimeOffValue, WindowValue};
        let dir = std::env::temp_dir().join(format!("sioul-change-one-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let day = |id: &str, label: &str| TimeOffValue { id: id.into(), from: "2026-08-01".into(), until: "2026-08-15".into(), label: label.into(), kind: String::new() };
        std::fs::write(&path, "[[time_off]]\nid = \"a1\"\nfrom = 2026-08-01\nuntil = 2026-08-15\nlabel = \"Summer\"\n").unwrap();
        // Another device names it otherwise meanwhile; this one changes its label from what it showed.
        std::fs::write(&path, "[[time_off]]\nid = \"a1\"\nfrom = 2026-08-01\nuntil = 2026-08-15\nlabel = \"Summer holidays\"\n").unwrap();
        change(&path, "time_off", Some(&SettingValue::TimeOff(vec![day("a1", "Summer")])), &SettingValue::TimeOff(vec![day("a1", "Summer trip")])).unwrap();
        let off = Config::load(&path).unwrap().time_off;
        assert_eq!(off.iter().map(|t| (t.id.as_str(), t.label.as_str())).collect::<Vec<_>>(), [("a1", "Summer trip")]);
        // A Monday's hours: named by their rank, replaced only while the window
        // there is the one shown; changed elsewhere too, the other device's stays
        // beside this change (nothing of a day's hours is lost to a shifted rank).
        let window = |start: &str, end: &str| WindowValue { day: "mon".into(), start: start.into(), end: end.into(), minutes: 0, place: None };
        let windows = |list: Vec<WindowValue>| SettingValue::Windows(list);
        assert_eq!(rebase(&windows(vec![window("09:00", "17:00")]), &windows(vec![window("09:00", "18:00")]), &windows(vec![window("09:00", "17:00"), window("19:00", "20:00")])), windows(vec![window("09:00", "18:00"), window("19:00", "20:00")]));
        assert_eq!(rebase(&windows(vec![window("09:00", "17:00")]), &windows(vec![window("09:00", "18:00")]), &windows(vec![window("08:00", "17:00")])), windows(vec![window("09:00", "18:00"), window("08:00", "17:00")]));
        // A route changed at its place while another device added one before it: changed in place, the other kept.
        let route = |word: &str| crate::projects::RouteValue { subject_contains: vec![word.into()], ..Default::default() };
        let routes = |list: Vec<crate::projects::RouteValue>| SettingValue::Routes(list);
        assert_eq!(rebase(&routes(vec![route("a"), route("b")]), &routes(vec![route("a2"), route("b")]), &routes(vec![route("z"), route("a"), route("b")])), routes(vec![route("a2"), route("b"), route("z")]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A day's window changed here while another device added one earlier
    /// that day (its rank shifted): the window shown is the one changed, the
    /// others stay (fifth review).
    #[test]
    fn a_window_changed_here_while_another_was_added_that_day() {
        use crate::config::WindowValue;
        let w = |start: &str, end: &str| WindowValue { day: "mon".into(), start: start.into(), end: end.into(), minutes: 0, place: None };
        let shown = SettingValue::Windows(vec![w("09:00", "12:00"), w("14:00", "17:00")]);
        let value = SettingValue::Windows(vec![w("09:00", "12:00"), w("14:00", "18:00")]);
        let current = SettingValue::Windows(vec![w("07:00", "08:00"), w("09:00", "12:00"), w("14:00", "17:00")]);
        let SettingValue::Windows(mut got) = rebase(&shown, &value, &current) else { panic!() };
        got.sort_by(|a, b| a.start.cmp(&b.start));
        let got: Vec<(&str, &str)> = got.iter().map(|w| (w.start.as_str(), w.end.as_str())).collect();
        assert_eq!(got, [("07:00", "08:00"), ("09:00", "12:00"), ("14:00", "18:00")]);
    }

    /// One route changed on two devices at once, written before routes had
    /// ids: one route, the later change; the others stay (fifth review).
    #[test]
    fn one_route_changed_on_two_devices_stays_one() {
        let route = |word: &str| crate::projects::RouteValue { subject_contains: vec![word.into()], ..Default::default() };
        let routes = |list: Vec<crate::projects::RouteValue>| SettingValue::Routes(list);
        assert_eq!(rebase(&routes(vec![route("a"), route("b")]), &routes(vec![route("a2"), route("b")]), &routes(vec![route("a3"), route("b")])), routes(vec![route("a2"), route("b")]));
        // Moved by another device: found by what it held.
        assert_eq!(rebase(&routes(vec![route("a"), route("b")]), &routes(vec![route("a2"), route("b")]), &routes(vec![route("b"), route("c"), route("a")])), routes(vec![route("a2"), route("b"), route("c")]));
    }

    /// One route changed on two devices within one exchange while the other
    /// device also added or took out another (the list no longer as long as
    /// shown): by its id, one route, the later change, and the other
    /// device's change to the rest stays. Until 10 November 2026 routes had
    /// no id, and it came out twice (review of 13 October 2026, §4.8).
    #[test]
    fn a_route_changed_on_two_devices_stays_one_by_its_id() {
        let route = |id: &str, word: &str| crate::projects::RouteValue { id: id.into(), subject_contains: vec![word.into()], ..Default::default() };
        let routes = |list: Vec<crate::projects::RouteValue>| SettingValue::Routes(list);
        let shown = routes(vec![route("r1", "a"), route("r2", "b")]);
        let value = routes(vec![route("r1", "a2"), route("r2", "b")]);
        // Elsewhere: the same route changed, another added.
        assert_eq!(rebase(&shown, &value, &routes(vec![route("r1", "a3"), route("r2", "b"), route("r3", "c")])), routes(vec![route("r1", "a2"), route("r2", "b"), route("r3", "c")]));
        // Elsewhere: the same route changed, the other taken out.
        assert_eq!(rebase(&shown, &value, &routes(vec![route("r1", "a3")])), routes(vec![route("r1", "a2")]));
        // Elsewhere: the same route changed and moved after a new one.
        assert_eq!(rebase(&shown, &value, &routes(vec![route("r3", "c"), route("r2", "b"), route("r1", "a3")])), routes(vec![route("r1", "a2"), route("r2", "b"), route("r3", "c")]));
        // Taken out here, changed elsewhere meanwhile: the change kept, as for any list (nothing lost).
        assert_eq!(rebase(&shown, &routes(vec![route("r2", "b")]), &routes(vec![route("r1", "a3"), route("r2", "b")])), routes(vec![route("r2", "b"), route("r1", "a3")]));
    }

    /// Routes with ids meeting routes without (review of wt/sync, R1): a
    /// page shown before another device gave the routes ids, or a list an
    /// older Sioul wrote back without them. A route is the same by its id
    /// when both have one, else by what it holds: a delete stays a delete,
    /// an edit replaces its route, never twice.
    #[test]
    fn routes_with_and_without_ids_rebase_by_what_they_hold() {
        let route = |id: &str, word: &str| crate::projects::RouteValue { id: id.into(), subject_contains: vec![word.into()], ..Default::default() };
        let routes = |list: Vec<crate::projects::RouteValue>| SettingValue::Routes(list);
        // Shown without ids, the file given ids meanwhile: a delete here is a delete.
        assert_eq!(rebase(&routes(vec![route("", "a"), route("", "b")]), &routes(vec![route("", "a")]), &routes(vec![route("x1", "a"), route("x2", "b")])), routes(vec![route("", "a")]));
        // An edit there too, shown without ids: the edited route replaced, the other kept.
        assert_eq!(rebase(&routes(vec![route("", "a"), route("", "b")]), &routes(vec![route("", "a"), route("", "b2")]), &routes(vec![route("x1", "a"), route("x2", "b")])), routes(vec![route("", "a"), route("", "b2")]));
        // Shown with ids, an older Sioul's list without them (its own edit of a in it): b's edit replaces b, a's edit stays.
        let SettingValue::Routes(mut got) = rebase(&routes(vec![route("x1", "a"), route("x2", "b")]), &routes(vec![route("x1", "a"), route("x2", "b2")]), &routes(vec![route("", "a2"), route("", "b")])) else { panic!() };
        got.sort_by(|p, q| p.subject_contains.cmp(&q.subject_contains));
        assert_eq!(got, [route("", "a2"), route("x2", "b2")], "never twice");
        // A delete there: out, the older Sioul's edit kept.
        assert_eq!(rebase(&routes(vec![route("x1", "a"), route("x2", "b")]), &routes(vec![route("x1", "a")]), &routes(vec![route("", "a2"), route("", "b")])), routes(vec![route("", "a2")]));
    }

    /// Where scans arrive, moved from the Porch's settings to the Letters page:
    /// the same `[letters] inbox` read and written, the notes folder's
    /// `letters/inbox` when unset (part 3 of 4 November 2026).
    #[test]
    fn the_letters_folder_is_the_letters_pages() {
        let dir = std::env::temp_dir().join(format!("sioul-letters-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let tr = Translator::new("en");
        let inbox_of = |config: &Config| for_view("letters", config, &tr, &[], None).into_iter().find(|s| s.key == "letters.inbox").map(|s| (s.kind, s.value));
        // As an older Sioul wrote it, under the Porch.
        // A literal string: Windows' backslashes are no escapes.
        std::fs::write(&path, format!("case_store = '{}'\n\n[letters]\ninbox = \"/stand-in/Scans\"\n", dir.join("Notes").display())).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(inbox_of(&config), Some((Kind::Folder, SettingValue::Text("/stand-in/Scans".into()))));
        assert!(for_view("porch", &config, &tr, &[], None).iter().all(|s| s.key != "letters.inbox"), "no longer the Porch's");
        apply(&path, &config, "letters.inbox", &SettingValue::Text("/stand-in/Post".into())).unwrap();
        assert_eq!(Config::load(&path).unwrap().letters.inbox.as_deref(), Some("/stand-in/Post"));
        // Unset: the notes folder's own.
        std::fs::write(&path, format!("case_store = '{}'\n", dir.join("Notes").display())).unwrap();
        let unset = Config::load(&path).unwrap();
        assert_eq!(inbox_of(&unset).map(|(_, v)| v), Some(SettingValue::Text(dir.join("Notes").join("letters").join("inbox").display().to_string())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lists_emptied_and_secrets_kept_out() {
        let dir = std::env::temp_dir().join(format!("sioul-apply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("# Mine.\nknown_senders = \"{}\"\n", dir.join("known.txt").display().to_string().replace('\\', "/"))).unwrap();
        let config = Config::load(&path).unwrap();
        apply(&path, &config, "known", &SettingValue::Texts(vec!["jane@example.org".into()])).unwrap();
        assert_eq!(SenderList::load(&config.known_senders_path()).entries(), ["jane@example.org"]);
        // The last one taken away: the window sends `[]`.
        apply(&path, &config, "known", &serde_json::from_str("[]").unwrap()).unwrap();
        assert!(SenderList::load(&config.known_senders_path()).entries().is_empty());
        // The spam filter's thresholds: the doubt stays below the spam, each between 0 and 1.
        assert!(apply(&path, &config, "spam.threshold_unsure", &SettingValue::Float(0.97)).is_err());
        assert!(apply(&path, &config, "spam.threshold_spam", &SettingValue::Float(1.5)).is_err());
        assert!(apply(&path, &config, "spam.actions.spam", &SettingValue::Text("delete".into())).is_err());
        assert!(apply(&path, &config, "spam.actions.maybe", &SettingValue::Text("move".into())).is_err());
        apply(&path, &config, "spam.threshold_spam", &SettingValue::Float(0.9)).unwrap();
        // An older Sioul's mode, "act": spam moved, doubts flagged; a row changed keeps the others as they read.
        set_value(&path, "spam.mode", &SettingValue::Text("act".into())).unwrap();
        let config = Config::load(&path).unwrap();
        use crate::spam::{Action, Actions};
        assert_eq!(config.spam.actions(), Actions { spam: Action::Move, unsure: Action::Flag, ham: Action::Nothing });
        apply(&path, &config, "spam.actions.ham", &SettingValue::Text("flag".into())).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!((config.spam.actions(), config.spam.thresholds(), config.spam.mode.as_deref()), (Actions { spam: Action::Move, unsure: Action::Flag, ham: Action::Flag }, (0.9, 0.5), None));
        // Proven mail your provider called spam: its own row, bring back unless said.
        let proven = for_view("mail", &config, &Translator::new("en"), &[], None).into_iter().find(|s| s.key == "spam.proven").unwrap();
        assert_eq!((proven.kind, proven.rows.len(), proven.choices.len(), proven.value.clone()), (Kind::Radios, 1, 3, SettingValue::Texts(vec!["proven:bring-back".into()])));
        apply(&path, &config, "spam.proven.proven", &SettingValue::Text("mark".into())).unwrap();
        assert!(apply(&path, &config, "spam.proven.proven", &SettingValue::Text("move".into())).is_err());
        assert_eq!(Config::load(&path).unwrap().spam.proven(), crate::spam::vouched::Proven::Mark);
        // Saying Spam also leaves its list: on until you say otherwise, your word kept.
        let leaving = |config: &Config| for_view("mail", config, &Translator::new("en"), &[], None).into_iter().find(|s| s.key == "mail.leave_on_spam").unwrap();
        assert!(config.mail.leave_on_spam());
        assert_eq!((leaving(&config).kind, leaving(&config).value), (Kind::Bool, SettingValue::Bool(true)));
        assert_eq!(leaving(&config).label, "When you say Spam, also leave its list if it offers one click");
        apply(&path, &config, "mail.leave_on_spam", &SettingValue::Bool(false)).unwrap();
        let off = Config::load(&path).unwrap();
        assert!(!off.mail.leave_on_spam());
        assert_eq!(leaving(&off).value, SettingValue::Bool(false));
        let matrix = for_view("mail", &config, &Translator::new("en"), &[], None).into_iter().find(|s| s.key == "spam.actions").unwrap();
        assert_eq!((matrix.kind, matrix.rows.len(), matrix.choices.len()), (Kind::Radios, 3, 3));
        assert_eq!(matrix.value, SettingValue::Texts(vec!["spam:move".into(), "unsure:flag".into(), "ham:flag".into()]));
        assert!(apply(&path, &config, "spam.threshold_unsure", &SettingValue::Float(0.9)).is_err());
        // Shown as percentages, each slider stopping a point short of the other.
        let rows = for_view("mail", &config, &Translator::new("en"), &[], None);
        let range = |key: &str| rows.iter().find(|s| s.key == key).map(|s| ((s.min * 100.0).round(), (s.max * 100.0).round(), s.unit.clone())).unwrap();
        assert_eq!((range("spam.threshold_spam"), range("spam.threshold_unsure")), ((51.0, 99.0, "%".to_string()), (5.0, 89.0, "%".to_string())));
        assert!(rows.iter().any(|s| s.key == "spam.filter" && s.kind == Kind::Spam));
        // A secret is never written into the configuration.
        assert!(apply(&path, &config, "github_token", &SettingValue::Int(12345)).is_err());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("github_token"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No permission of agents is left off the page: every switch of
    /// `[mcp]`, every type, every protection and what holds for every client
    /// has its row, said in words. The settings are taken apart field by
    /// field: a new one does not build here until it says its row.
    #[test]
    fn every_permission_of_agents_has_its_row() {
        // A work account, so that the row it brings is there too.
        let config: Config = toml::from_str("[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"you@contoso.example\"\nauth = \"microsoft\"\nmicrosoft_kind = \"work\"\nsmtp_host = \"smtp.office365.com\"\n").unwrap();
        let tr = Translator::new("en");
        let mut rows: Vec<Setting> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "ai").collect();
        // The clients' rows, which show once there are some in their store.
        let door = crate::clients::door::Memory::new();
        let client = crate::clients::record::make(&door, "Noa", &[], crate::clients::record::Billing::default()).unwrap();
        let mut b = Builder { tr: &tr, out: Vec::new(), group: String::new(), section: "ai".into() };
        client_rows(&mut b, &config, &[client]);
        let household: crate::persons::Persons = toml_persons("[person.p1]\nname = \"Noa\"\nrelation = \"child\"\n");
        person_rows(&mut b, &household);
        rows.extend(b.out);
        // The clients' switches: what agents reach has its row, the rest says nothing of them.
        let crate::clients::protect::Protect { agents_files: _, keep_tied: _, rules_files: _, health_profession: _, health_marked: _, archive_by_itself: _, active_years: _, kept_years: _, .. } = &config.clients.protect;
        let crate::config::McpSettings {
            // Each with its row in `keys` below.
            open_unsaid: _, earlier_said: _, spam: _, outside: _, texts: _, work_accounts: _, reach: _, show_codes: _, show_numbers: _, purge_trash: _, calls: _, rules_on: _, autoreplies: _, unsubscribe: _, ring: _, share_availability: _, whereabouts: _,
        } = &config.mcp;
        // `earlier_said` opens nothing (the Porch's card answered); `texts` and `spam` are written by their type's row (`agents::legacy_key`).
        let mut keys = vec!["features.ai", "mcp.reach", "mcp.open_unsaid", "mcp.outside_projects", "mcp.show_codes", "mcp.show_numbers", "mcp.purge_trash", "mcp.calls", "mcp.rules_on", "mcp.autoreplies", "mcp.unsubscribe", "mcp.ring", "mcp.share_availability", "mcp.whereabouts", "mcp.work_accounts", "client", "clients.protect.keep_tied", "clients.protect.agents_files", "person"];
        keys.extend(crate::agents::Protection::ALL.iter().map(|p| p.key()));
        for key in keys {
            let row = rows.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("{key}: no row in Settings ▸ AI agents"));
            // Each switch said in words, off and on, but the one in the clients' own list.
            if row.kind == Kind::Bool && key != "clients.protect.keep_tied" {
                let values = |choices: &[Choice]| choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>();
                assert_eq!((values(&row.rows), values(&row.choices)), (vec![SettingValue::Bool(false), SettingValue::Bool(true)], vec![SettingValue::Bool(false), SettingValue::Bool(true)]), "{key}");
            }
            assert!(!row.label.starts_with("set-") && row.rows.iter().chain(&row.choices).all(|c| !c.label.is_empty() && !c.label.starts_with("set-")), "{row:?}");
        }
        let grid = rows.iter().find(|s| s.key == "mcp.reach").unwrap();
        for t in &crate::agents::TYPES {
            assert!(grid.rows.iter().any(|r| r.value == SettingValue::Text(t.id.into())), "{}: no word in Settings ▸ AI agents", t.id);
        }
    }

    fn toml_persons(text: &str) -> crate::persons::Persons {
        let dir = std::env::temp_dir().join(format!("sioul-agents-persons-{}-{:x}", std::process::id(), crate::ids::random_u64()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("persons.toml"), text).unwrap();
        let read = crate::persons::Persons::read(&dir.join("persons.toml")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        read
    }

    /// Each switch of the page says what the access code decides, open or closed.
    #[test]
    fn each_row_says_what_agents_reach() {
        let tr = Translator::new("en");
        for on in [false, true] {
            let config: Config = toml::from_str(&format!("[mcp]\nshow_codes = {on}\nshow_numbers = {on}\npurge_trash = {on}\ncalls = {on}\nrules_on = {on}\nautoreplies = {on}\nunsubscribe = {on}\nring = {on}\nshare_availability = {on}\nwhereabouts = {on}\n")).unwrap();
            let access = crate::agents::Access::in_settings(&config.mcp, None, None);
            let rows = for_view("parameters", &config, &tr, &[], None);
            for (key, open) in [("mcp.show_codes", access.codes), ("mcp.show_numbers", access.numbers), ("mcp.purge_trash", access.purge_trash), ("mcp.calls", access.calls), ("mcp.rules_on", access.rules_on), ("mcp.autoreplies", access.autoreplies), ("mcp.unsubscribe", access.unsubscribe), ("mcp.ring", access.ring), ("mcp.share_availability", access.share_availability), ("mcp.whereabouts", access.whereabouts)] {
                assert_eq!((rows.iter().find(|s| s.key == key).unwrap().value.clone(), open), (SettingValue::Bool(on), on), "{key}");
            }
        }
        // The calls not chosen yet say that they follow the texts.
        let calls = |text: &str| for_view("parameters", &toml::from_str(text).unwrap(), &tr, &[], None).into_iter().find(|s| s.key == "mcp.calls").unwrap().line;
        assert_eq!((calls(""), calls("[mcp]\ncalls = false\n")), (tr.text("set-ai-calls-follow", None), String::new()));
    }

    /// What is still open has its row though what it was given for is no longer listed: the clients'
    /// files with no client here, and someone removed from the household, who is closed there.
    #[test]
    fn what_stays_open_stays_on_the_page() {
        let tr = Translator::new("en");
        let clients = |text: &str| {
            let mut b = Builder { tr: &tr, out: Vec::new(), group: String::new(), section: "ai".into() };
            client_rows(&mut b, &toml::from_str(text).unwrap(), &[]);
            b.out.into_iter().map(|s| (s.key, s.value)).collect::<Vec<_>>()
        };
        assert_eq!(clients("[clients.protect]\nagents_files = true\n"), [("clients.protect.agents_files".to_string(), SettingValue::Bool(true))]);
        assert!(clients("").is_empty());
        let dir = std::env::temp_dir().join(format!("sioul-agents-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("persons.toml");
        std::fs::write(&path, "[person.p1]\nname = \"Noa\"\nrelation = \"child\"\n\n[gone.p2]\nname = \"Kim\"\nagents = true\nagents_health = true\n\n[gone.p3]\nname = \"Sam\"\nagents = false\n").unwrap();
        let people = || {
            let mut b = Builder { tr: &tr, out: Vec::new(), group: String::new(), section: "ai".into() };
            person_rows(&mut b, &crate::persons::Persons::read(&path).unwrap());
            let row = b.out.remove(0);
            (row.value, row.rows.into_iter().map(|r| r.label).collect::<Vec<_>>())
        };
        assert_eq!(people(), (SettingValue::Texts(vec!["p1:closed".into(), "p2:health".into()]), vec!["Noa".to_string(), "Kim (removed)".to_string()]));
        person_to_agents(&path, "p2", &SettingValue::Text("closed".into())).unwrap();
        assert_eq!(people().0, SettingValue::Texts(vec!["p1:closed".into()]));
        let gone = crate::persons::Persons::read(&path).unwrap().gone_records;
        assert!(!gone["p2"].agents && !gone["p2"].agents_health && gone["p2"].name == "Kim");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where the person is, on the page: closed unsaid, opened and closed by
    /// its row alone.
    #[test]
    fn where_you_are_is_opened_by_its_row() {
        let dir = std::env::temp_dir().join(format!("sioul-agents-where-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[mcp]\nopen_unsaid = true\n").unwrap();
        let now = || {
            let config = Config::load(&path).unwrap();
            let row = for_view("parameters", &config, &Translator::new("en"), &[], None).into_iter().find(|s| s.key == crate::agents::WHEREABOUTS_KEY).unwrap();
            (row.value, crate::agents::Access::in_settings(&config.mcp, None, None).whereabouts)
        };
        assert_eq!(now(), (SettingValue::Bool(false), false), "closed, whatever else is unsaid");
        change(&path, crate::agents::WHEREABOUTS_KEY, Some(&SettingValue::Bool(false)), &SettingValue::Bool(true)).unwrap();
        assert_eq!(now(), (SettingValue::Bool(true), true));
        change(&path, crate::agents::WHEREABOUTS_KEY, Some(&SettingValue::Bool(true)), &SettingValue::Bool(false)).unwrap();
        assert_eq!(now(), (SettingValue::Bool(false), false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Settings ▸ AI agents (`agents_rows`), in the page's order: what agents
    /// are, a grid of every type (kept, read, read and changed) with the calls
    /// and the person's own health, whose things (each project, those put
    /// away only while open; things in no project), the special permissions,
    /// the protections, all closed, and what never changes. Each row
    /// saves as the window saves it: a type in `[mcp.reach]` with the texts'
    /// and the spam filter's older switches beside it, never looser for an
    /// older Sioul; a project's switch; a protection; a person of the
    /// household and a client in their own stores. Refused: a type or a word
    /// Sioul does not know, your own row, a person or a client not there.
    #[test]
    fn the_agents_page_in_its_order() {
        use crate::agents::Reach;
        let dir = std::env::temp_dir().join(format!("sioul-agents-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let notes = dir.join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("case_store = \"{}\"\n", notes.display().to_string().replace('\\', "/"))).unwrap();
        std::fs::write(notes.join(crate::projects::FILE), "[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\nai = true\n\n[[project]]\nid = \"flat\"\ntitle = \"The flat\"\n\n[[project]]\nid = \"old\"\ntitle = \"Old\"\nstatus = \"closed\"\narchived = true\n\n[[project]]\nid = \"shelf\"\ntitle = \"The shelf\"\nstatus = \"closed\"\narchived = true\nai = true\n").unwrap();
        let config = Config::load(&path).unwrap();
        let tr = Translator::new("en");
        let rows: Vec<Setting> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "ai").collect();
        let mut groups: Vec<String> = Vec::new();
        for row in &rows {
            if groups.last() != Some(&row.group) {
                groups.push(row.group.clone());
            }
        }
        assert_eq!(groups, ["set-ai-agents-group", "set-ai-reach-group", "set-ai-where-group", "set-ai-special-group", "set-ai-protect-group", "set-ai-limits-group"].map(|id| tr.text(id, None)));
        let keys: Vec<&str> = rows.iter().filter(|s| s.kind != Kind::Note).map(|s| s.key.as_str()).filter(|k| *k != "person" && *k != "client" && !k.starts_with("clients.protect.")).collect();
        assert_eq!(keys, ["features.ai", "connect.claude-code", "connect.program", "mcp.reach", "mcp.calls", "agents.own_health", "project", "mcp.outside_projects", "mcp.open_unsaid", "mcp.rules_on", "mcp.autoreplies", "mcp.unsubscribe", "mcp.ring", "mcp.share_availability", "mcp.purge_trash", "mcp.whereabouts", "mcp.show_codes", "mcp.show_numbers"]);
        for row in &rows {
            assert!(!row.label.starts_with("set-") && !row.help.starts_with("set-") && row.rows.iter().chain(&row.choices).all(|c| !c.label.starts_with("set-")), "{row:?}");
        }
        let grid = rows.iter().find(|s| s.key == "mcp.reach").unwrap();
        assert_eq!(grid.rows.len(), crate::agents::TYPES.len());
        assert_eq!(grid.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(), ["off", "read", "write"].map(|w| SettingValue::Text(w.into())));
        let SettingValue::Texts(cells) = &grid.value else { panic!("{grid:?}") };
        // A new profile (rule 5 of 15 December 2026): every type kept until opened, what is unsaid kept too.
        assert!(cells.iter().all(|c| c.ends_with(":off")) && cells.contains(&"mail:off".to_string()) && cells.contains(&"spam:off".to_string()), "{cells:?}");
        assert_eq!(rows.iter().find(|s| s.key == "mcp.open_unsaid").unwrap().value, SettingValue::Bool(false));
        assert_eq!(rows.iter().find(|s| s.key == "mcp.outside_projects").unwrap().value, SettingValue::Bool(false));
        let projects = rows.iter().find(|s| s.key == "project").unwrap();
        assert_eq!(projects.rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["Taxes", "The flat", "The shelf"], "one put away is left out, unless agents still reach it");
        assert_eq!(projects.value, SettingValue::Texts(vec!["taxes.ai:open".into(), "flat.ai:closed".into(), "shelf.ai:open".into()]));
        for key in ["mcp.show_codes", "mcp.show_numbers", "mcp.purge_trash", "mcp.calls", "mcp.rules_on", "mcp.autoreplies", "mcp.unsubscribe", "mcp.ring", "mcp.share_availability", "mcp.whereabouts"] {
            assert_eq!(rows.iter().find(|s| s.key == key).unwrap().value, SettingValue::Bool(false), "{key} closed by default");
        }
        // Each row saved as the window saves it (`change`: the grid's row by `<key>.<row>`).
        for (key, word) in [("mcp.reach.mail", "read"), ("mcp.reach.texts", "read"), ("mcp.reach.phone", "write"), ("mcp.reach.spam", "read")] {
            change(&path, key, Some(&grid.value), &SettingValue::Text(word.into())).unwrap();
        }
        change(&path, "project.flat.ai", Some(&projects.value), &SettingValue::Text("open".into())).unwrap();
        change(&path, "mcp.show_codes", None, &SettingValue::Bool(true)).unwrap();
        // The card about an earlier profile's access, answered; the switch itself chosen says as much.
        let said = || crate::config::Config::load(&path).unwrap().mcp;
        apply(&path, &crate::config::Config::load(&path).unwrap(), "mcp.earlier_said", &SettingValue::Bool(true)).unwrap();
        assert!(said().earlier_said);
        apply(&path, &crate::config::Config::load(&path).unwrap(), "mcp.earlier_said", &SettingValue::Bool(false)).unwrap();
        apply(&path, &crate::config::Config::load(&path).unwrap(), "mcp.open_unsaid", &SettingValue::Bool(false)).unwrap();
        assert!(said().earlier_said && !said().open_unsaid);
        let written = Config::load(&path).unwrap();
        assert_eq!((written.mcp.reach.get("mail"), written.mcp.reach.get("phone")), (Some(&Reach::Read), Some(&Reach::Write)), "the phone's messages written by their marks");
        assert_eq!((crate::agents::reach_in(&written.mcp, "texts"), crate::agents::reach_in(&written.mcp, "spam")), (Reach::Read, Reach::Read));
        assert!(!written.mcp.texts && written.mcp.spam == Some(false), "an older Sioul, on or off alone: off, never looser than the page");
        change(&path, "mcp.reach.texts", None, &SettingValue::Text("write".into())).unwrap();
        assert!(Config::load(&path).unwrap().mcp.texts, "read and written: on for an older Sioul too");
        assert!(written.mcp.show_codes && crate::projects::ProjectStore::load(&notes).unwrap().get("flat").unwrap().ai);
        assert!(apply(&path, &written, "mcp.reach.nothing", &SettingValue::Text("read".into())).is_err());
        assert!(apply(&path, &written, "mcp.reach.mail", &SettingValue::Text("all".into())).is_err());
        assert!(apply(&path, &written, "project.flat.ai", &SettingValue::Text("maybe".into())).is_err());
        // A person of the household: kept, open, open with their health; you are always open.
        let persons = dir.join("persons.toml");
        std::fs::write(&persons, "[person.p1]\nname = \"Léa\"\nrelation = \"child\"\n").unwrap();
        let person = |p: &Path| crate::persons::Persons::read(p).unwrap().persons.into_iter().find(|p| p.id == "p1").map(|p| (p.agents, p.agents_health)).unwrap();
        person_to_agents(&persons, "p1", &SettingValue::Text("health".into())).unwrap();
        assert_eq!(person(&persons), (true, true));
        person_to_agents(&persons, "p1", &SettingValue::Text("open".into())).unwrap();
        assert_eq!(person(&persons), (true, false));
        person_to_agents(&persons, "p1", &SettingValue::Text("closed".into())).unwrap();
        assert_eq!(person(&persons), (false, false));
        for (id, word) in [(crate::persons::ME, "open"), ("p1", "yes"), ("nobody", "open")] {
            assert!(person_to_agents(&persons, id, &SettingValue::Text(word.into())).is_err(), "{id} {word}");
        }
        // A client: kept from agents, or open, in its record.
        let door = crate::clients::door::Memory::new();
        let made = crate::clients::record::make(&door, "Noa", &[], crate::clients::record::Billing::default()).unwrap();
        let kept = || crate::clients::record::list(&door).unwrap().items.into_iter().find(|c| c.id == made.id).unwrap().kept_from_agents;
        client_to_agents(&door, &made.id, &SettingValue::Text("closed".into())).unwrap();
        assert!(kept());
        client_to_agents(&door, &made.id, &SettingValue::Text("open".into())).unwrap();
        assert!(!kept());
        assert!(client_to_agents(&door, &made.id, &SettingValue::Bool(true)).is_err() && client_to_agents(&door, "nobody", &SettingValue::Text("open".into())).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_projects_file_is_renamed_on_demand() {
        let dir = std::env::temp_dir().join(format!("sioul-rename-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let notes = dir.join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, format!("case_store = \"{}\"\n", notes.display().to_string().replace('\\', "/"))).unwrap();
        let config = Config::load(&path).unwrap();
        let tr = Translator::new("en");
        let row = || for_view("notes", &config, &tr, &[], None).into_iter().find(|s| s.key == "projects.rename" || s.kind == Kind::Note);
        // No projects' file yet: nothing to say.
        assert!(row().is_none());
        // Its first name only: a button, never pressed by itself.
        std::fs::write(notes.join(crate::projects::OLD_FILE), "[[case]]\nid = \"taxes\"\ntitle = \"Taxes\"\nai = true\n").unwrap();
        let rename = row().unwrap();
        assert_eq!((rename.key.as_str(), rename.kind), ("projects.rename", Kind::Action));
        assert!(rename.label.contains("sioul-projects.toml") && !rename.help.starts_with("set-"), "{rename:?}");
        assert!(notes.join(crate::projects::OLD_FILE).exists() && !notes.join(crate::projects::FILE).exists());
        apply(&path, &config, "projects.rename", &SettingValue::Bool(true)).unwrap();
        assert!(row().is_none());
        assert!(crate::projects::ProjectStore::load(&notes).unwrap().get("taxes").unwrap().ai);
        assert!(notes.join(crate::projects::BEFORE_RENAME).exists());
        // Both names there (an older device wrote its file again): said, and the new one read.
        std::fs::write(notes.join(crate::projects::OLD_FILE), "[[case]]\nid = \"old\"\ntitle = \"Old\"\n").unwrap();
        let both = row().unwrap();
        assert!(both.kind == Kind::Note && both.label.contains("sioul-projects.toml"), "{both:?}");
        assert!(apply(&path, &config, "projects.rename", &SettingValue::Bool(true)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The lists' rows (the mail rows' design, 16 December 2026): « Sobre »
    /// by default, its button lit; « Détaillé » sets the five at once and
    /// lights its own; one setting changed by hand lights neither; the
    /// opacity holds 0.6 to 1.0 by 0.1 and brings a written value back into
    /// it; hidden pictures need no opacity; words in both languages.
    #[test]
    fn the_lists_rows_settings() {
        let dir = std::env::temp_dir().join(format!("sioul-rows-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"fr\"\n").unwrap();
        let read = || Config::load(&path).unwrap();
        let tr = Translator::new("fr");
        let shown = |config: &Config| for_view("parameters", config, &tr, &[], None).into_iter().filter(|s| s.key.starts_with("rows.") || s.key == "reading.emoji").collect::<Vec<_>>();
        let first = shown(&read());
        assert_eq!(first.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["rows.preset", "rows.pictures", "rows.opacity", "reading.emoji", "rows.no_emoji", "rows.colour_coding", "rows.marks", "rows.category_icon"]);
        assert!(first.iter().all(|s| !s.label.starts_with("set-") && !s.help.starts_with("set-") && s.group == tr.text("set-rows-group", None)), "{first:?}");
        assert_eq!(first[0].value, SettingValue::Text("sober".into()));
        assert_eq!(first.iter().find(|s| s.key == "rows.colour_coding").unwrap().label, "Codage couleur", "the owner's word of 16 December 2026");
        apply(&path, &read(), "rows.preset", &SettingValue::Text("detailed".into())).unwrap();
        let detailed = read().rows;
        assert_eq!((detailed.pictures(), detailed.opacity(), detailed.colour_coding, detailed.marks, detailed.category_icon, detailed.preset()), ("colour", 1.0, true, true, true, "detailed"));
        apply(&path, &read(), "rows.marks", &SettingValue::Bool(false)).unwrap();
        assert_eq!(read().rows.preset(), "", "set by hand: neither lit");
        apply(&path, &read(), "rows.opacity", &SettingValue::Float(0.45)).unwrap();
        assert_eq!(read().rows.opacity(), 0.6);
        apply(&path, &read(), "rows.opacity", &SettingValue::Text("70 %".into())).unwrap();
        assert_eq!(read().rows.opacity(), 0.7);
        assert!(apply(&path, &read(), "rows.pictures", &SettingValue::Text("sepia".into())).is_err());
        apply(&path, &read(), "rows.pictures", &SettingValue::Text("hidden".into())).unwrap();
        assert!(shown(&read()).iter().all(|s| s.key != "rows.opacity"), "hidden pictures: no opacity");
        // Emoji: in colour and kept by default; black and white and out of the rows on request,
        // outside the presets; a way of drawing them other than the two refused.
        assert_eq!((read().reading.emoji(), read().rows.no_emoji), ("colour", false));
        apply(&path, &read(), "reading.emoji", &SettingValue::Text(" mono ".into())).unwrap();
        apply(&path, &read(), "rows.no_emoji", &SettingValue::Bool(true)).unwrap();
        assert_eq!((read().reading.emoji(), read().rows.no_emoji), ("mono", true));
        assert_eq!(shown(&read()).iter().find(|s| s.key == "reading.emoji").unwrap().value, SettingValue::Text("mono".into()));
        assert!(apply(&path, &read(), "reading.emoji", &SettingValue::Text("sepia".into())).is_err());
        assert!(apply(&path, &read(), "reading.emoji", &SettingValue::Bool(true)).is_err());
        assert_eq!(read().reading.emoji(), "mono", "a refused value leaves the setting as it was");
        apply(&path, &read(), "rows.no_emoji", &SettingValue::Bool(false)).unwrap();
        apply(&path, &read(), "reading.emoji", &SettingValue::Text("colour".into())).unwrap();
        apply(&path, &read(), "rows.preset", &SettingValue::Text("sober".into())).unwrap();
        assert_eq!(read().rows, crate::config::Rows::sober());
        let en = for_view("parameters", &read(), &Translator::new("en"), &[], None);
        assert!(en.iter().filter(|s| s.key.starts_with("rows.")).all(|s| !s.label.starts_with("set-") && !s.help.starts_with("set-")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window's font (Settings ▸ Display ▸ « Police », 17 December 2026): the
    /// system's by default, in the look group after the colours, its three choices
    /// named in both languages; the two fonts Sioul carries kept as their words,
    /// anything else refused and the setting left as it was; a hand-written word
    /// it does not know reads as the system's.
    #[test]
    fn the_window_s_font() {
        let dir = std::env::temp_dir().join(format!("sioul-face-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"fr\"\n").unwrap();
        let read = || Config::load(&path).unwrap();
        let row = |config: &Config, lang: &str| for_view("parameters", config, &Translator::new(lang), &[], None).into_iter().find(|s| s.key == "reading.face").unwrap();
        assert_eq!(read().reading.face(), "system");
        let fr = row(&read(), "fr");
        assert_eq!((fr.kind, fr.value.clone(), fr.section.as_str(), fr.label.as_str()), (Kind::Choice, SettingValue::Text("system".into()), "look", "Police"));
        assert_eq!(fr.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(), ["system", "atkinson", "opendyslexic"].map(|v| SettingValue::Text(v.into())));
        for lang in ["fr", "en"] {
            let row = row(&read(), lang);
            assert!(!row.label.starts_with("set-") && !row.help.starts_with("set-") && row.choices.iter().all(|c| !c.label.starts_with("set-")), "{row:?}");
        }
        apply(&path, &read(), "reading.face", &SettingValue::Text(" opendyslexic ".into())).unwrap();
        assert_eq!(read().reading.face(), "opendyslexic");
        assert_eq!(row(&read(), "fr").value, SettingValue::Text("opendyslexic".into()));
        assert!(apply(&path, &read(), "reading.face", &SettingValue::Text("comic".into())).is_err());
        assert!(apply(&path, &read(), "reading.face", &SettingValue::Bool(true)).is_err());
        assert_eq!(read().reading.face(), "opendyslexic", "a refused value leaves the setting as it was");
        apply(&path, &read(), "reading.face", &SettingValue::Text("atkinson".into())).unwrap();
        assert_eq!((read().reading.face(), read().reading.emoji(), read().reading.size), ("atkinson", "colour", 16), "the other reading settings untouched");
        std::fs::write(&path, "language = \"fr\"\n[reading]\nface = \"comic\"\n").unwrap();
        assert_eq!(read().reading.face(), "system", "an unknown font reads as the system's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The optional features gate the window's settings (docs/features.md):
    /// a ⚙ view a feature owns is empty while it is off, a tab it owns has no
    /// rows, the Words lines it alone uses leave; all on, the window sees
    /// what `for_view` gives. Settings ▸ Features has a row per feature but
    /// AI agents, whose general switch is Settings ▸ AI agents' first row. A
    /// switch goes through `features::set`; the backbone has none, the offers
    /// are not written here, and Health off is never refused.
    #[test]
    fn the_settings_of_a_feature_off_are_hidden_never_written() {
        use crate::features::{Feature, Features};
        let (config, tr) = (Config::default(), Translator::new("en"));
        let none = Features::only(&[]);
        let all = Features::all_on();
        for (view, feature) in [("money", Feature::Budgets), ("papers", Feature::Papers), ("letters", Feature::Letters), ("supplies", Feature::Supplies), ("clients", Feature::Clients)] {
            assert!(!for_view(view, &config, &tr, &[], None).is_empty(), "{view} has rows");
            assert!(for_view_with(view, &config, &tr, &[], None, &none).is_empty(), "{view}: {feature:?} off");
            assert_eq!(for_view_with(view, &config, &tr, &[], None, &Features::only(&[feature])).len(), for_view(view, &config, &tr, &[], None).len(), "{view}: {feature:?} on");
        }
        let keys = |features: &Features| -> Vec<(String, String)> { for_view_with("parameters", &config, &tr, &[], None, features).into_iter().map(|s| (s.section, s.key)).collect() };
        let (shown, hidden) = (keys(&all), keys(&none));
        assert_eq!(shown, for_view("parameters", &config, &tr, &[], None).into_iter().map(|s| (s.section, s.key)).collect::<Vec<_>>());
        assert!(shown.iter().any(|(s, _)| s == "invoices") && !hidden.iter().any(|(s, _)| s == "invoices"), "Invoices' tab");
        assert!(hidden.iter().any(|(s, k)| s == "ai" && k == "features.ai"), "AI agents' tab and its switch stay, off too");
        for key in ["words.about.bank", "words.about.papers", "words.about.letters"] {
            assert!(!hidden.iter().any(|(_, k)| k == key), "{key}");
        }
        for key in ["words.about.payments", "words.languages", "agenda.time_zone"] {
            assert!(hidden.iter().any(|(_, k)| k == key), "{key} is no feature's");
        }
        // The tab of the features: a row each but AI agents', in the column's order, each named and said.
        let rows: Vec<Setting> = for_view("parameters", &config, &tr, &[], None).into_iter().filter(|s| s.section == "features").collect();
        assert_eq!(rows.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["features.clients", "features.supplies", "features.time", "features.invoices", "features.budgets", "features.papers", "features.letters", "features.health"]);
        assert!(rows.iter().all(|s| s.value == SettingValue::Bool(true) && !s.label.starts_with("feature-") && !s.help.starts_with("feature-")), "never set: on, with their words");
        assert!(hidden.iter().filter(|(s, _)| s == "features").count() == 8, "the switches stay, off");
        // Invoices on brings its tab back.
        assert!(keys(&Features::only(&[Feature::Invoices])).iter().any(|(s, _)| s == "invoices"));

        let dir = std::env::temp_dir().join(format!("sioul-settings-features-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n").unwrap();
        change(&path, "features.invoices", None, &SettingValue::Bool(true)).unwrap();
        let written = Config::load(&path).unwrap();
        assert_eq!((crate::features::key(&written, Feature::Invoices), crate::features::key(&written, Feature::Clients)), (Some(true), Some(true)), "the dependency too");
        change(&path, "features.health", None, &SettingValue::Bool(false)).unwrap();
        change(&path, "features.ai", None, &SettingValue::Bool(false)).unwrap();
        let written = Config::load(&path).unwrap();
        assert_eq!((crate::features::key(&written, Feature::Health), crate::agents::general_switch(&written)), (Some(false), Some(false)), "Health off never refused; AI agents' general switch");
        for refused in ["features.mail", "features.projects", "features.contacts", "features.agenda", "features.tasks", "features.notes", "features.sites", "features.bookmarks", "offers.budgets", "features"] {
            assert!(apply(&path, &written, refused, &SettingValue::Bool(false)).is_err(), "{refused}");
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine") && !text.contains("mail") && !text.contains("[offers]"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
