// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Mail filters in the window (docs/client.md, "Filters"; the rules are
//! `sioul_core::rules`, what reaches the server `sioul_sync::filters`).
//!
//! In Mail ▸ ⚙, under "Filters" (`MailFilters.qml`): the one list, each
//! filter in words, narrowed to an address when you choose one; edited in
//! place and saved at once into the configuration, as every setting is;
//! "Try it", which counts what a filter takes in your inboxes now; and
//! running them all on the inboxes, read mail included: said first, done
//! after ten seconds to undo (`mail::schedule_filters`).
//!
//! After each fetch, on the watcher's own thread (never the window's), the
//! arrivals still unread are filtered on the server (`after_fetch`); what a
//! filter moves out of the inbox or marks read is never told as new mail
//! (`untold`, for `mailnote`), whichever device acts on it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, config_path, load_config, say, tr};
use cxx_qt_lib::QString;
use serde::{Deserialize, Serialize};
use sioul_core::config::{Account, Config};
use sioul_core::folders::Role;
use sioul_core::porch::{Senders, Triaged};
use sioul_core::rules::{self, Act, Condition, Field, Filter, Join, Test};
use sioul_sync::filters::{Done, Job};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// "Try it" reads the newest messages of the inboxes, this many at most: enough to see what a filter takes.
const TRIED: usize = 2000;
/// Messages named under "Try it": a few, to see that they are the right ones.
const NAMED: usize = 3;

/// A filter as the editor has it: each part plain, its sentence, what keeps
/// it from running, and to which addresses alone it applies (said, never read back).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Edited {
    #[serde(default)]
    name: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    accounts: Vec<String>,
    /// One condition is enough.
    #[serde(default)]
    any: bool,
    #[serde(default)]
    conditions: Vec<EditedCondition>,
    #[serde(default)]
    actions: Vec<EditedAct>,
    #[serde(default)]
    stop: bool,
    /// Kept a filter by the Undo of its move into rules (`Filter::stays`).
    #[serde(default)]
    stays: bool,
    #[serde(default, skip_deserializing)]
    said: String,
    #[serde(default, skip_deserializing)]
    problem: String,
    #[serde(default, skip_deserializing)]
    only: String,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EditedCondition {
    #[serde(default)]
    field: String,
    #[serde(default)]
    test: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    until: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EditedAct {
    #[serde(default, rename = "do")]
    id: String,
    /// Its folder, its keyword.
    #[serde(default)]
    name: String,
}

impl Edited {
    fn of(filter: &Filter, config: &Config) -> Edited {
        let only = if filter.accounts.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = filter.accounts.iter().map(|id| config.account(id).and_then(|a| a.address.clone()).unwrap_or_else(|| id.clone())).collect();
            say("filter-only", &[("accounts", names.join(", "))])
        };
        Edited {
            name: filter.name.clone(),
            enabled: filter.enabled,
            accounts: filter.accounts.clone(),
            any: filter.join == Join::Any,
            conditions: filter.conditions.iter().map(|c| EditedCondition { field: c.field.id().into(), test: c.test.id().into(), value: c.value.clone(), until: c.until.clone() }).collect(),
            actions: filter.actions.iter().map(|a| EditedAct { id: a.id().into(), name: a.name().to_string() }).collect(),
            stop: filter.stop,
            stays: filter.stays,
            said: filter.said(tr()),
            problem: filter.problem().map(|id| tr().text(id, None)).unwrap_or_default(),
            only,
        }
    }

    fn filter(&self) -> Filter {
        Filter {
            name: self.name.trim().to_string(),
            enabled: self.enabled,
            accounts: self.accounts.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect(),
            join: if self.any { Join::Any } else { Join::All },
            conditions: self
                .conditions
                .iter()
                .map(|c| Condition {
                    field: Field::parse(&c.field).unwrap_or(Field::Unknown),
                    test: Test::parse(&c.test).unwrap_or(Test::Unknown),
                    value: c.value.trim().to_string(),
                    until: c.until.trim().to_string(),
                })
                .collect(),
            actions: self.actions.iter().map(|a| Act::of(&a.id, &a.name)).collect(),
            stop: self.stop,
            stays: self.stays,
        }
    }
}

/// An address, for the narrowing and the editor's "On which addresses".
#[derive(Debug, Serialize)]
struct Address {
    id: String,
    label: String,
}

/// A folder a filter may move mail into, by the name you read, with the addresses that have it.
#[derive(Debug, Serialize)]
struct FolderChoice {
    name: String,
    accounts: Vec<String>,
}

#[derive(Debug, Serialize)]
struct View {
    filters: Vec<Edited>,
    accounts: Vec<Address>,
    folders: Vec<FolderChoice>,
    form: rules::Form,
    /// The filter to open in the editor, by its place: one just made from a search; -1 for none.
    open: i64,
    /// What that search held that a filter does not read, said; "" else.
    note: String,
    /// The filters are rules now (`migrate::fold_here`): the page is a link to the rules.
    folded: bool,
}

/// A filter just made from a search (`new_from`): its place in the list, and
/// what of the search was left out, said; taken by the next `view`, which opens it.
static OPENED: Mutex<Option<(usize, String)>> = Mutex::new(None);

/// The filters as the editor shows them, with the addresses, their folders and the editor's words, as JSON.
pub(crate) fn view() -> String {
    let config = load_config();
    let (open, note) = OPENED.lock().ok().and_then(|mut opened| opened.take()).filter(|(at, _)| *at < config.mail.filters.len()).map_or((-1, String::new()), |(at, note)| (at as i64, note));
    let accounts: Vec<&Account> = config.accounts.iter().filter(|a| a.syncs()).collect();
    let mut folders: Vec<FolderChoice> = Vec::new();
    for account in &accounts {
        for folder in sioul_sync::mailbox::folders(&account.id).into_iter().filter(|f| matches!(f.role, Role::Other | Role::Archive)) {
            match folders.iter_mut().find(|c| c.name.to_lowercase() == folder.display.to_lowercase()) {
                Some(choice) => choice.accounts.push(account.id.clone()),
                None => folders.push(FolderChoice { name: folder.display.clone(), accounts: vec![account.id.clone()] }),
            }
        }
    }
    folders.sort_by_key(|f| f.name.to_lowercase());
    let view = View {
        filters: config.mail.filters.iter().map(|f| Edited::of(f, &config)).collect(),
        accounts: accounts.iter().map(|a| Address { id: a.id.clone(), label: a.address.clone().unwrap_or_else(|| a.id.clone()) }).collect(),
        folders,
        form: rules::form(tr()),
        open,
        note,
        folded: folded(&config, &sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).unwrap_or_default()),
    };
    serde_json::to_string(&view).unwrap_or_default()
}

/// What "Make it a filter…" gives (MailSearch.qml): the search's conditions,
/// as `rules::Condition` writes them, all of them or any; a name and actions
/// when a whole filter is given (the window's pictures), as the editor has them.
#[derive(Debug, Default, Deserialize)]
struct Given {
    #[serde(default)]
    conditions: Vec<Condition>,
    #[serde(default, rename = "match")]
    join: Join,
    #[serde(default)]
    name: String,
    #[serde(default)]
    actions: Vec<EditedAct>,
}

/// A new filter, last in the list, from a search (`Given`, as JSON), saved
/// and opened in the editor the next time the list is shown; what went wrong, else "".
pub(crate) fn new_from(given: &str) -> String {
    let given: Given = match serde_json::from_str(given) {
        Ok(given) => given,
        Err(e) => return e.to_string(),
    };
    // Added last to the list as the configuration holds it now, under its lock, which the sharing takes too.
    let path = config_path();
    let added = sioul_core::filelock::with_lock(&path, || {
        let config = if path.present() { Config::load(&path)? } else { load_config() };
        let ids: Vec<String> = config.accounts.iter().filter(|a| a.syncs()).map(|a| a.id.clone()).collect();
        let (filter, left_out) = from_search(given, &ids);
        let mut filters = config.mail.filters.clone();
        filters.push(filter);
        sioul_core::config::set_filters(&path, &filters).map(|()| (filters, left_out))
    });
    let (filters, left_out) = match added {
        Ok(added) => added,
        Err(e) => return e,
    };
    let note = if left_out { tr().text("filter-from-search-left", None) } else { String::new() };
    if let Ok(mut opened) = OPENED.lock() {
        *opened = Some((filters.len() - 1, note));
    }
    String::new()
}

/// Whether mail's filters are rules now (`migrate::fold_here`): none left
/// in the configuration, and folded ones in the rules' list.
fn folded(config: &Config, rules: &sioul_core::wiring::store::Rules) -> bool {
    config.mail.filters.is_empty() && rules.rules.iter().any(|r| r.origin.starts_with("mail-filter/"))
}

/// "Make it a filter…" once the filters are rules: the search's conditions
/// as a new rule's draft, for the rule's editor (JSON {rule, note}), which
/// saves it last in the list, after the folded filters, as a new filter came
/// last before. "" before the fold: a filter is made as before (`new_from`),
/// which the fold takes in its place.
pub(crate) fn rule_from_search(given: &str) -> String {
    let config = load_config();
    if !folded(&config, &sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).unwrap_or_default()) {
        return String::new();
    }
    let given: Given = match serde_json::from_str(given) {
        Ok(given) => given,
        Err(e) => return serde_json::json!({ "error": e.to_string() }).to_string(),
    };
    let ids: Vec<String> = config.accounts.iter().filter(|a| a.syncs()).map(|a| a.id.clone()).collect();
    let (rule, left_out) = rule_of_search(given, &ids);
    let note = if left_out { tr().text("filter-from-search-left", None) } else { String::new() };
    serde_json::json!({ "rule": rule, "note": note }).to_string()
}

/// A new rule's draft from a search (`from_search`, then as a filter folds,
/// `migrate::folded`): "a message arrives" with its conditions, its addresses
/// a condition; on once saved; its action the search's first, else one to
/// choose. A search asking one condition of several on some addresses alone
/// cannot be one rule: its addresses are left out (said). And whether some
/// of the search was left out.
fn rule_of_search(given: Given, ids: &[String]) -> (sioul_core::wiring::store::Rule, bool) {
    let acted = !given.actions.is_empty();
    let (mut filter, mut left_out) = from_search(given, ids);
    if !filter.accounts.is_empty() && filter.join == Join::Any && filter.conditions.len() > 1 {
        filter.accounts.clear();
        left_out = true;
    }
    filter.enabled = true;
    filter.stop = false;
    let mut rule = sioul_core::wiring::migrate::folded(&[filter], 0).into_iter().next().unwrap_or_default();
    rule.id = String::new();
    rule.origin = String::new();
    rule.on = true;
    if !acted {
        rule.then = sioul_core::wiring::store::Then::default();
    }
    (rule, left_out)
}

/// A filter from a search's conditions, and whether some were left out. A
/// filter reads what arrives in an inbox: the search's address conditions
/// become the addresses it runs on; a folder condition other than the inbox,
/// and a mark other than "not read", are left out. Without a condition left,
/// one to fill; without an action given, one folder to choose.
fn from_search(given: Given, ids: &[String]) -> (Filter, bool) {
    let mut left_out = false;
    let mut only: Option<Vec<String>> = None;
    let mut conditions = Vec::new();
    for condition in given.conditions {
        let value = condition.value.trim().to_string();
        match condition.field {
            Field::Account => {
                let kept = only.take().unwrap_or_else(|| ids.to_vec());
                only = Some(kept.into_iter().filter(|id| (*id == value) == (condition.test == Test::Is)).collect());
            }
            Field::Folder if condition.test == Test::Is && rules::folder_named(&value, Role::Inbox, "") => {}
            Field::Mark if condition.test == Test::IsNot && value == "read" => {}
            Field::Folder | Field::Mark => left_out = true,
            _ => conditions.push(condition),
        }
    }
    let accounts = match only {
        // Every address, or none (conditions at odds): the filter runs on every one.
        Some(list) if list.is_empty() || list.len() == ids.len() => {
            left_out |= list.is_empty();
            Vec::new()
        }
        Some(list) => list,
        None => Vec::new(),
    };
    if conditions.is_empty() {
        conditions.push(Condition::new(Field::From, Test::Contains, ""));
    }
    let mut actions: Vec<Act> = given.actions.iter().map(|a| Act::of(&a.id, &a.name)).collect();
    if actions.is_empty() {
        actions.push(Act::Move { folder: String::new() });
    }
    let filter = Filter { name: given.name.trim().to_string(), accounts, join: given.join, conditions, actions, ..Filter::default() };
    (filter, left_out)
}

/// The list written, in its order, as the editor has it (JSON), from the list
/// it showed (`shown`, JSON; "" for none): the editor's change set over the
/// filters as the configuration holds them now, under its lock, which the
/// sharing takes too (`settings::rebased`): a filter another device added
/// meanwhile stays. What went wrong, else "".
pub(crate) fn save(list: &str, shown: &str) -> String {
    let edited: Vec<Edited> = match serde_json::from_str(list) {
        Ok(edited) => edited,
        Err(e) => return e.to_string(),
    };
    let filters: Vec<Filter> = edited.iter().map(Edited::filter).collect();
    let shown: Option<Vec<Filter>> = serde_json::from_str::<Vec<Edited>>(shown).ok().map(|shown| shown.iter().map(Edited::filter).collect());
    let path = config_path();
    sioul_core::filelock::with_lock(&path, || {
        let filters = match &shown {
            Some(shown) if path.present() => {
                let config = Config::load(&path)?;
                // As the editor would show them: what a newer Sioul wrote in them aside (`set_filters` keeps it).
                let current: Vec<Filter> = config.mail.filters.iter().map(|f| Edited::of(f, &config).filter()).collect();
                sioul_core::settings::rebased(shown, &filters, &current)
            }
            _ => filters,
        };
        sioul_core::config::set_filters(&path, &filters)
    })
    .err()
    .unwrap_or_default()
}

/// One filter being edited, as the list would show it: {said, problem, only}, as JSON.
pub(crate) fn said(one: &str) -> String {
    let config = load_config();
    let edited: Edited = serde_json::from_str(one).unwrap_or_default();
    let shown = Edited::of(&edited.filter(), &config);
    serde_json::json!({ "said": shown.said, "problem": shown.problem, "only": shown.only }).to_string()
}

/// What "Try it" and "Run them on the inboxes" found, for the window.
#[derive(Debug, Default, Serialize)]
struct Found {
    /// "try" for one filter, "preview" for all of them.
    kind: String,
    /// The count, in a sentence.
    text: String,
    /// "Paul, Déjeuner": a few of the messages one filter takes; each filter's count and sentence for all of them.
    lines: Vec<String>,
    /// Messages that would change.
    count: usize,
}

/// What all the filters would do, kept from the preview for the run, so that it does what was said.
static PREVIEWED: Mutex<Vec<(Account, Vec<Job>)>> = Mutex::new(Vec::new());

/// The inboxes' messages kept here, the newest first, at most `limit`, by account.
fn inboxes(config: &Config, limit: Option<usize>) -> (Vec<(Account, Vec<PathBuf>)>, usize, bool) {
    let mut all: Vec<(i64, usize, PathBuf)> = Vec::new();
    let accounts: Vec<Account> = config.accounts.iter().filter(|a| a.syncs()).cloned().collect();
    for (at, account) in accounts.iter().enumerate() {
        for file in sioul_sync::filters::inbox_files(account) {
            // Stored when: the start of its name (`maildir::store`).
            let stored = file.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('.').next()).and_then(|s| s.parse().ok()).unwrap_or(0);
            all.push((stored, at, file));
        }
    }
    let total = all.len();
    all.sort_by_key(|(stored, _, _)| std::cmp::Reverse(*stored));
    let cut = limit.is_some_and(|limit| total > limit);
    if let Some(limit) = limit {
        all.truncate(limit);
    }
    let mut by: Vec<(Account, Vec<PathBuf>)> = accounts.into_iter().map(|a| (a, Vec::new())).collect();
    for (_, at, file) in all {
        by[at].1.push(file);
    }
    (by, total.min(limit.unwrap_or(total)), cut)
}

/// "Try it": what one filter, as it is being edited (JSON), takes in the
/// inboxes now, the newest messages first; `mail_filters_found` brings it.
pub(crate) fn try_one(qt: QtThread, one: String) {
    crate::spawn_named("filters", move || {
        let edited: Edited = serde_json::from_str(&one).unwrap_or_default();
        let mut filter = edited.filter();
        filter.enabled = true;
        let found = match filter.problem() {
            Some(id) => Found { kind: "try".into(), text: tr().text(id, None), ..Found::default() },
            None => {
                let mut config = load_config();
                config.mail.filters = vec![filter];
                let (inboxes, total, cut) = inboxes(&config, Some(TRIED));
                let jobs: Vec<Job> = inboxes.iter().flat_map(|(account, files)| sioul_sync::filters::jobs(&config, account, files)).collect();
                let mut args = tr().counted(jobs.len());
                args.set("total", total);
                let text = tr().text(if cut { "filter-tried-newest" } else { "filter-tried" }, Some(&args));
                let config_words = sioul_core::words::Words::of(&config);
                let lines = jobs.iter().filter_map(|job| sioul_core::maildir::read_one(&job.file)).take(NAMED).map(|card| say("filter-tried-one", &[("who", card.sender().to_string()), ("subject", sioul_core::subject::shown(&config_words, &card.subject).to_string())])).collect();
                Found { kind: "try".into(), text, lines, count: jobs.len() }
            }
        };
        let json = serde_json::to_string(&found).unwrap_or_default();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().mail_filters_found(QString::from(&json)));
    });
}

/// "Run them on the inboxes": what every filter would do to every message
/// of the inboxes, read ones included, said first; kept for the run.
pub(crate) fn preview(qt: QtThread) {
    crate::spawn_named("filters", move || {
        let config = load_config();
        let (inboxes, _, _) = inboxes(&config, None);
        let planned: Vec<(Account, Vec<Job>)> = inboxes.iter().map(|(account, files)| (account.clone(), sioul_sync::filters::jobs(&config, account, files))).filter(|(_, jobs)| !jobs.is_empty()).collect();
        let count: usize = planned.iter().map(|(_, jobs)| jobs.len()).sum();
        let mut lines = Vec::new();
        for (at, filter) in config.mail.filters.iter().enumerate() {
            let took = planned.iter().flat_map(|(_, jobs)| jobs).filter(|job| job.plan.by.contains(&at)).count();
            if took > 0 {
                let mut args = tr().counted(took);
                args.set("filter", if filter.name.is_empty() { filter.said(tr()) } else { format!("{} ({})", filter.name, filter.said(tr())) });
                lines.push(tr().text("filter-preview-line", Some(&args)));
            }
        }
        let text = tr().text(if count == 0 { "filter-preview-none" } else { "filter-preview" }, Some(&tr().counted(count)));
        if let Ok(mut kept) = PREVIEWED.lock() {
            *kept = planned;
        }
        let json = serde_json::to_string(&Found { kind: "preview".into(), text, lines, count }).unwrap_or_default();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().mail_filters_found(QString::from(&json)));
    });
}

/// "Run them": what the preview said, after ten seconds to undo. What went wrong, else "".
pub(crate) fn run(qt: &QtThread, shared: &Arc<Shared>) -> String {
    let planned = PREVIEWED.lock().map(|mut kept| std::mem::take(&mut *kept)).unwrap_or_default();
    let count: usize = planned.iter().map(|(_, jobs)| jobs.len()).sum();
    if count == 0 {
        return tr().text("filter-preview-none", None);
    }
    let line = tr().text("filter-running", Some(&tr().counted(count)));
    crate::mail::schedule_filters(qt, shared, planned, line);
    String::new()
}

/// The run, once its ten seconds are over: each account in one connection;
/// what the status line says.
pub(crate) fn perform(planned: &[(Account, Vec<Job>)]) -> Option<String> {
    let mut done = Done::default();
    // An account that could not be reached: the others are still done, the first such said.
    let mut unreached: Option<String> = None;
    for (account, jobs) in planned {
        let result = sioul_sync::secret::password(account).and_then(|password| sioul_sync::filters::run(account, &password, jobs, false));
        match result {
            Ok(one) => {
                done.acted.extend(one.acted);
                done.failed.extend(one.failed);
            }
            Err(e) => {
                unreached.get_or_insert_with(|| e.sentence(tr(), &account.id));
            }
        }
    }
    let mut line = tr().text("filter-ran", Some(&tr().counted(done.acted.len())));
    for why in [failures(&done), unreached].into_iter().flatten() {
        line = format!("{line} {why}");
    }
    Some(line)
}

/// What could not be done, in a sentence, for the account of its first
/// failure (`Done::said`); none when everything was.
fn failures(done: &Done) -> Option<String> {
    let (job, _) = done.failed.first()?;
    let account = load_config().account_of(&job.file).map(|a| a.address.clone().unwrap_or_else(|| a.id.clone())).unwrap_or_default();
    done.said(tr(), &account)
}

/// What a filters' run after a fetch did: how many messages it took, what
/// could not be done, said ("" when all was), and the messages to tell as
/// new mail all the same (`mailnote::unfiltered`); what the rules did there,
/// said (the filters folded into them, mail put in the trash, automatic
/// replies sent), and what they put in the trash, for its Undo; the fold of
/// the budgets' mail rules that this fetch made, for its Undo.
#[derive(Debug, Default)]
pub(crate) struct Filtered {
    pub(crate) acted: usize,
    pub(crate) problem: String,
    pub(crate) tell: Vec<PathBuf>,
    pub(crate) said: String,
    pub(crate) trashed: Vec<(String, sioul_core::card::ImapOrigin)>,
    /// This device's page of the logbook of claims was written: a phone sends it at once.
    pub(crate) claims_written: bool,
    /// Automatic replies that could not be sent from here: this device lists
    /// the account no more for the sorting a while (`sorting::SEND_FAILED_FOR`).
    pub(crate) replies_failed: usize,
    pub(crate) budget_fold: Option<sioul_core::wiring::migrate::FoldedMail>,
    /// What that fold says, on a line of its own ("" with no fold).
    pub(crate) budget_said: String,
    /// Mail's filters made rules at this fetch (`fold_when_ready`), for the Undo of its own line.
    pub(crate) filter_fold: Option<sioul_core::wiring::migrate::Folded>,
    /// What that fold says ("" with no fold).
    pub(crate) filter_said: String,
    /// Projects' routes made rules at this fetch (`fold_routes_when_ready`), for the Undo of its own line.
    pub(crate) route_fold: Option<sioul_core::wiring::migrate::Applied>,
    /// What that fold says ("" with no fold).
    pub(crate) route_said: String,
}

/// One line of the status line after a fetch's filters and rules (`told`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Told {
    /// Said, with nothing to undo.
    Say(String),
    /// Mail a rule put in the trash: its Undo brings that mail back.
    UndoTrash(String),
    /// The budgets' mail rules made rules: its Undo puts them back in the budgets' file.
    UndoFold(String),
    /// Mail's filters made rules: its Undo puts them back as filters, kept so.
    UndoFilters(String),
    /// Projects' routes made rules: its Undo takes the rules out and keeps them routes.
    UndoRoutes(String),
}

/// What a fetch's filters and rules say, each act with its own line and its
/// own Undo (review of rules-leftovers, 2): what could not be done, or the
/// mail put in the trash with its Undo, or what else they did; then the fold
/// of the budgets' mail rules, apart, so that an Undo meant for the mail
/// never moves the rules, nor the reverse.
pub(crate) fn told(filtered: &Filtered) -> Vec<Told> {
    let mut out = Vec::new();
    if !filtered.problem.is_empty() {
        out.push(Told::Say(filtered.problem.clone()));
    } else if !filtered.trashed.is_empty() {
        out.push(Told::UndoTrash(filtered.said.clone()));
    } else if !filtered.said.is_empty() {
        out.push(Told::Say(filtered.said.clone()));
    }
    // A fold that added no rule here (another device's, whose rules came first) is said without Undo.
    match &filtered.filter_fold {
        Some(fold) if fold.undoable() => out.push(Told::UndoFilters(filtered.filter_said.clone())),
        Some(_) => out.push(Told::Say(filtered.filter_said.clone())),
        None => {}
    }
    if filtered.route_fold.is_some() {
        out.push(Told::UndoRoutes(filtered.route_said.clone()));
    }
    if filtered.budget_fold.is_some() {
        out.push(Told::UndoFold(filtered.budget_said.clone()));
    }
    out
}

/// Mail's filters folded into the rules' list, once every device that
/// shares your rules runs the rules' phase 7 (`share::filters_as_rules`; no
/// sharing, at once): in one change, then `[[mail.filter]]` emptied, but the
/// filters your word keeps (`Filter::stays`). Said once, the time it is
/// done, with what its Undo needs; none else.
pub(crate) fn fold_when_ready(config: &Config) -> Option<(String, sioul_core::wiring::migrate::Folded)> {
    if config.mail.filters.iter().all(|f| f.unknown() || f.stays) || !crate::share::filters_as_rules() {
        return None;
    }
    match sioul_core::wiring::migrate::fold_here(config, &config_path(), true, jiff::Timestamp::now().as_second()) {
        Ok(Some(folded)) => Some((tr().text("mail-filters-folded", None), folded)),
        Ok(None) => None,
        Err(e) => {
            eprintln!("sioul: filters into rules: {e}");
            None
        }
    }
}

/// Whether projects' routes fold into rules by themselves at a fetch
/// (`fold_routes_when_ready`): not yet. A folded route must first keep
/// holding, for reading (its project's page, the agents' access to a
/// project), the older mail it matched without tying it.
const ROUTES_FOLD_BY_THEMSELVES: bool = false;

/// Projects' routes and their tasks folded into the rules' list, once every
/// device that shares your rules runs the rules' phase 2, which retires a
/// converted route (`share::routes_as_rules`; no sharing, at once), as the
/// filters fold: in one change, said once, the time it is done, with what
/// its Undo needs; none else. A route kept a route by the Undo
/// (`Route::stays`) is not folded. Only what the fold would take asks the
/// sharing (`migrate::fold_routes_here` reads the projects first).
///
/// Held back for now (`ROUTES_FOLD_BY_THEMSELVES`): no route is folded by
/// itself, and this answers None. A route made a rule is retired, and a
/// retired route no longer holds, for its project's page and for the AI
/// agents' access to a project, the older mail it matched without tying it;
/// the fold waits until a folded route still holds that mail for reading.
/// The fold's code and its Undo stay, unused.
pub(crate) fn fold_routes_when_ready(config: &Config) -> Option<(String, sioul_core::wiring::migrate::Applied)> {
    if !ROUTES_FOLD_BY_THEMSELVES {
        return None;
    }
    // The projects read first: the sharing is asked only when a route is left to fold.
    if !sioul_core::wiring::migrate::routes_left_here(config) || !crate::share::routes_as_rules() {
        return None;
    }
    match sioul_core::wiring::migrate::fold_routes_here(config, tr(), true, jiff::Timestamp::now().as_second()) {
        Ok(Some(applied)) => Some((tr().text("rules-routes-folded", None), applied)),
        Ok(None) => None,
        Err(e) => {
            eprintln!("sioul: routes into rules: {e}");
            None
        }
    }
}

/// The Undo of the routes' fold (its own line): the routes marked to stay
/// routes, then the rules it made taken out (`migrate::unfold_routes_here`;
/// a rule changed since: nothing changes, said). What went wrong, in words;
/// "" when it was done.
pub(crate) fn unfold_routes(applied: &sioul_core::wiring::migrate::Applied) -> String {
    match sioul_core::wiring::migrate::unfold_routes_here(&load_config(), applied) {
        Ok(()) => String::new(),
        Err(e) if e.starts_with("undo-") || e.starts_with("rules-") => tr().text(&e, None),
        Err(e) => {
            eprintln!("sioul: routes back from the rules: {e}");
            e
        }
    }
}

/// The Undo of the filters' fold (its own line): the filters put back,
/// kept filters, then the rules it made taken out (`migrate::unfold_here`:
/// stopped between the two, both stay and it says so, never neither). What
/// went wrong, in words; "" when it was done.
pub(crate) fn unfold(folded: &sioul_core::wiring::migrate::Folded) -> String {
    match sioul_core::wiring::migrate::unfold_here(&config_path(), folded) {
        Ok(()) => String::new(),
        Err(e) if e.starts_with("undo-") => tr().text(&e, None),
        Err(e) => {
            eprintln!("sioul: filters back from the rules: {e}");
            e
        }
    }
}

/// After a fetch of `account` (its inbox's arrivals, `new`; none when only
/// something waits for another look): the filters not folded yet and the
/// rules that act on the server, on a thread that may wait for it. What
/// they could not act on is to be told as any new mail, the notifications
/// having held it back for them (`untold`).
pub(crate) fn after_fetch(account: &Account, new: &[PathBuf], first: bool) -> Filtered {
    let mut config = load_config();
    // Mail's filters made rules: said on a line of its own, with its own Undo (`told`).
    let (filter_said, filter_fold) = match fold_when_ready(&config) {
        Some((said, folded)) => (said, Some(folded)),
        None => (String::new(), None),
    };
    if filter_fold.is_some() {
        config = load_config();
    }
    // Projects' routes made rules, the same way once every device runs phase 2: a line of its own, with its own Undo.
    let (route_said, route_fold) = match fold_routes_when_ready(&config) {
        Some((said, applied)) => (said, Some(applied)),
        None => (String::new(), None),
    };
    // The budgets' mail rules, folded the same way once every device runs phase 10: a fold
    // is said on a line of its own, with its own Undo (`told`); anything else it says joins the rest.
    let budgets = crate::ledger::fold_mail_rules_when_ready(&config);
    let (budget_fold, budget_said, other) = match budgets.folded {
        Some(fold) => (Some(fold), budgets.said.unwrap_or_default(), None),
        None => (None, String::new(), budgets.said),
    };
    let said = other.unwrap_or_default();
    // An automatic reply still owed is looked at once no rule acts on this account any more: given up, said.
    if first || !(sioul_sync::filters::acts_on(&config, account) || sioul_sync::filters::due(&config, account, keyed)) {
        return Filtered { said, budget_fold, budget_said, filter_fold, filter_said, route_fold, route_said, ..Filtered::default() };
    }
    let Ok(password) = sioul_sync::secret::password(account) else {
        // Nothing could be done: what a filter would have taken quietly is told.
        let unread: Vec<PathBuf> = new.iter().filter(|f| !sioul_core::maildir::flags_of(f).contains('S')).cloned().collect();
        let tell = sioul_sync::filters::jobs_at_fetch(&config, account, &unread).into_iter().filter(|job| job.plan.quiet()).map(|job| job.file).collect();
        return Filtered { tell, said, budget_fold, budget_said, filter_fold, filter_said, route_fold, route_said, ..Filtered::default() };
    };
    let done = sioul_sync::filters::after_fetch(&config, account, &password, new, first, &sharing(&config, account));
    if !done.failed.is_empty() {
        eprintln!("sioul: filters: {}: {:?}", account.id, done.failed.iter().map(|(_, f)| f).collect::<Vec<_>>());
    }
    let trashed = sioul_sync::filters::trashed_by_rules(&done);
    let mut lines: Vec<String> = Vec::new();
    lines.extend((!said.is_empty()).then_some(said));
    if !trashed.is_empty() {
        lines.push(tr().text("rules-trash-done", Some(&tr().counted(trashed.len()))));
    }
    if done.replies > 0 {
        lines.push(tr().text("rules-replies-sent", Some(&tr().counted(done.replies))));
    }
    let address = account.address.clone().unwrap_or_else(|| account.id.clone());
    // A reply that could not go is said, with why: else the rule seems to answer while it answers nobody.
    if done.replies_failed > 0 {
        lines.push(tr().text("rules-replies-failed", Some(&tr().counted(done.replies_failed))));
        lines.extend(done.reply_error.as_ref().map(|e| e.sentence(tr(), &address)));
    }
    // A reply no device could send within a day, or whose address is gone: said, never silently lost.
    if done.replies_lost > 0 {
        lines.push(tr().text("rules-replies-lost", Some(&tr().counted(done.replies_lost))));
    }
    if done.replies_unmarked > 0 {
        let mut args = sioul_core::i18n::args();
        args.set("account", address);
        lines.push(tr().text("rules-replies-no-keywords", Some(&args)));
    }
    Filtered { acted: done.acted.len(), problem: failures(&done).unwrap_or_default(), tell: done.to_tell(), said: lines.join(" "), trashed, claims_written: done.claims_written, replies_failed: done.replies_failed, budget_fold, budget_said, filter_fold, filter_said, route_fold, route_said }
}

/// Whether `account`'s filters are due for another pass at its watcher's
/// report, new mail or not (`sioul_sync::filters::due`): something waits,
/// or this device's word in the logbook of claims is.
pub(crate) fn due(account: &Account) -> bool {
    sioul_sync::filters::due(&load_config(), account, keyed)
}

/// Whether the sharing's key is read here: the logbook of claims opens.
fn keyed() -> bool {
    matches!(crate::share::vault(), Some((_, Some(_))))
}

/// This device's sharing for what must be done once across your devices
/// (`sioul_sync::filters::Sharing`): its logbook of claims in the sharing
/// folder (`sioul_sync::claims`), with its name and how often it looks again
/// (a phone fetches every `steps::MAIL_EVERY`; a computer's watcher reports
/// at the account's pace, every five minutes at the least: `every_on_a_computer`);
/// sharing set up but its key not read now, `Unread`.
fn sharing(config: &sioul_core::config::Config, account: &Account) -> sioul_sync::filters::Sharing {
    let every = if cfg!(target_os = "android") { crate::steps::MAIL_EVERY } else { every_on_a_computer(config, account) };
    let key = match crate::share::vault() {
        Some((_, Some((_, key)))) => Some(key),
        _ => None,
    };
    sioul_sync::filters::Sharing::of(&sioul_core::config::state_dir(), key, &crate::devices::name(), every)
}

/// How often a computer's mail watcher passes over `account`: at its pace
/// (its own, else everyone's), five minutes at the least (the watcher
/// reports every five, new mail or not).
pub(crate) fn every_on_a_computer(config: &sioul_core::config::Config, account: &Account) -> i64 {
    let minutes = account.fetch_minutes.or(config.fetch_minutes).unwrap_or(sioul_core::config::DEFAULT_FETCH_MINUTES);
    (i64::from(minutes) * 60).max(sioul_sync::claims::COMPUTER_EVERY)
}

/// Mail a rule put in the trash put back into the inbox (the status line's
/// Undo, `untrash`): what to say, "" when all went back.
pub(crate) fn untrash(account: &Account, trashed: &[(String, sioul_core::card::ImapOrigin)]) -> String {
    match sioul_sync::secret::password(account).and_then(|password| sioul_sync::filters::untrash(account, &password, trashed)) {
        Ok(_) => String::new(),
        Err(e) => e.sentence(tr(), &account.id),
    }
}

/// New mail as the notifications first see it: without what a filter would
/// move out of the inbox, put in the junk or the trash, or mark read, held
/// back until this device's filters have run (docs/porch.md, "Notifications").
/// Then what they did is never told, nor what another device marked first and
/// does; what they could not act on is told as any new mail (`after_fetch`'s
/// `tell`, `mailnote::unfiltered`).
pub(crate) fn untold(config: &Config, arrivals: Vec<Triaged>, senders: &Senders) -> Vec<Triaged> {
    use sioul_core::wiring::{acts, fetch};
    let server_rules = fetch::server_rules_here(config);
    if config.mail.filters.is_empty() && server_rules.is_empty() {
        return arrivals;
    }
    let record = if server_rules.is_empty() { acts::Acts::default() } else { acts::Acts::read(&acts::folder()) };
    let here = fetch::Here::new(config, &config.mail.filters, server_rules, record, senders, None, sioul_core::zone::now());
    let quiet: Vec<PathBuf> = fetch::plans(&here, &arrivals).into_iter().filter(|(_, plan)| plan.quiet()).map(|(path, _)| path).collect();
    arrivals.into_iter().filter(|t| t.card.path.as_ref().is_none_or(|p| !quiet.contains(p))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fetch that puts mail in the trash and folds the budgets' mail
    /// rules says each on its own line with its own Undo: the mail's Undo
    /// never moves the rules, nor the reverse (review of rules-leftovers,
    /// 2); a problem is said, and the fold keeps its Undo; with no fold,
    /// as before. The filters' fold has an Undo only when it added a rule
    /// on this device.
    #[test]
    fn a_fold_has_its_own_line_and_undo_beside_the_trash() {
        let fold = || Some(sioul_core::wiring::migrate::FoldedMail { added: 1, ..Default::default() });
        let trashed = vec![("INBOX".to_string(), sioul_core::card::ImapOrigin { validity: 1, uid: 7 })];
        let both = Filtered { trashed: trashed.clone(), said: "1 message put in the trash.".into(), budget_fold: fold(), budget_said: "Your budgets' mail rules are rules now.".into(), ..Filtered::default() };
        assert_eq!(told(&both), [Told::UndoTrash("1 message put in the trash.".into()), Told::UndoFold("Your budgets' mail rules are rules now.".into())]);
        let problem = Filtered { problem: "The server did not answer.".into(), budget_fold: fold(), budget_said: "Your budgets' mail rules are rules now.".into(), ..Filtered::default() };
        assert_eq!(told(&problem), [Told::Say("The server did not answer.".into()), Told::UndoFold("Your budgets' mail rules are rules now.".into())]);
        let alone = Filtered { budget_fold: fold(), budget_said: "Your budgets' mail rules are rules now.".into(), ..Filtered::default() };
        assert_eq!(told(&alone), [Told::UndoFold("Your budgets' mail rules are rules now.".into())]);
        let trash = Filtered { trashed, said: "1 message put in the trash.".into(), ..Filtered::default() };
        assert_eq!(told(&trash), [Told::UndoTrash("1 message put in the trash.".into())]);
        assert_eq!(told(&Filtered { said: "Filters ran.".into(), ..Filtered::default() }), [Told::Say("Filters ran.".into())]);
        assert!(told(&Filtered::default()).is_empty());
        // Mail's filters made rules: a line of its own with its own Undo, before the budgets'.
        let added = sioul_core::wiring::migrate::Folded { added: vec![sioul_core::wiring::store::Rule::default()], ..Default::default() };
        let filters = Filtered { filter_fold: Some(added), filter_said: "Your mail filters are rules now.".into(), budget_fold: fold(), budget_said: "Your budgets' mail rules are rules now.".into(), said: "Filters ran.".into(), ..Filtered::default() };
        assert_eq!(told(&filters), [Told::Say("Filters ran.".into()), Told::UndoFilters("Your mail filters are rules now.".into()), Told::UndoFold("Your budgets' mail rules are rules now.".into())]);
        // Another device's fold, its rules here first: this device added none, said without Undo.
        let elsewhere = Filtered { filter_fold: Some(sioul_core::wiring::migrate::Folded::default()), filter_said: "Your mail filters are rules now.".into(), ..Filtered::default() };
        assert_eq!(told(&elsewhere), [Told::Say("Your mail filters are rules now.".into())]);
        // Projects' routes made rules: a line of its own with its own Undo, after the filters', before the budgets'.
        let routes = Filtered { route_fold: Some(sioul_core::wiring::migrate::Applied::default()), route_said: "Routes are rules now.".into(), filter_fold: Some(sioul_core::wiring::migrate::Folded { added: vec![sioul_core::wiring::store::Rule::default()], ..Default::default() }), filter_said: "Your mail filters are rules now.".into(), budget_fold: fold(), budget_said: "Your budgets' mail rules are rules now.".into(), ..Filtered::default() };
        assert_eq!(told(&routes), [Told::UndoFilters("Your mail filters are rules now.".into()), Told::UndoRoutes("Routes are rules now.".into()), Told::UndoFold("Your budgets' mail rules are rules now.".into())]);
    }

    /// Projects' routes are not folded into rules by themselves for now: a
    /// fetch's fold answers nothing before it reads a project or asks the
    /// sharing, so that a route keeps holding the older mail it matched on
    /// its project's page and for the agents' access to a closed project.
    #[test]
    fn routes_are_not_folded_by_themselves_for_now() {
        assert!(!ROUTES_FOLD_BY_THEMSELVES);
        assert!(fold_routes_when_ready(&Config::default()).is_none());
        let source = include_str!("filters.rs");
        let body = source.split("pub(crate) fn fold_routes_when_ready(config: &Config) -> Option<(String, sioul_core::wiring::migrate::Applied)> {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let held = body.find("if !ROUTES_FOLD_BY_THEMSELVES {\n        return None;\n    }").expect("held back first");
        assert!(held < body.find("routes_left_here(config)").unwrap() && held < body.find("fold_routes_here(").unwrap(), "before anything is read or written");
        assert!(source.contains("let (route_said, route_fold) = match fold_routes_when_ready(&config) {"), "a fetch asks it, and gets nothing");
    }

    /// A filter the fold's Undo kept stays kept through the editor: read
    /// and written back by the Filters page, it keeps its mark.
    #[test]
    fn a_kept_filter_stays_kept_through_the_editor() {
        let config = Config::default();
        let kept = Filter { name: "Bank".into(), conditions: vec![Condition { field: Field::From, test: Test::Contains, value: "bank.example".into(), until: String::new() }], actions: vec![Act::Read], stays: true, ..Filter::default() };
        let edited = Edited::of(&kept, &config);
        let json = serde_json::to_string(&edited).unwrap();
        assert!(json.contains("\"stays\":true"), "{json}");
        let back: Edited = serde_json::from_str(&json).unwrap();
        assert_eq!(back.filter(), kept);
        let made: Edited = serde_json::from_str("{\"name\":\"New\"}").unwrap();
        assert!(!made.filter().stays, "a new filter is no kept one");
    }

    /// Once the filters are rules, "Make it a filter…" drafts a rule from the
    /// search: its conditions, its address a condition, an action to choose;
    /// before, none (a filter is made as before).
    #[test]
    fn a_search_becomes_a_rule_once_filters_are_rules() {
        let given = |json: &str| serde_json::from_str::<Given>(json).unwrap();
        let ids = ["home".to_string(), "work".to_string()];
        let (rule, left_out) = rule_of_search(given(r#"{"conditions":[{"field":"from","test":"contains","value":"shop.example.org"},{"field":"account","test":"is","value":"work"}],"match":"all"}"#), &ids);
        assert!(!left_out && rule.on && rule.id.is_empty() && rule.origin.is_empty());
        assert_eq!((rule.when.kind.as_str(), rule.when.event.as_str()), ("message", "arrives"));
        let fields: Vec<(&str, Vec<String>)> = rule.when.conditions.iter().map(|c| (c.field.as_str(), c.value.clone())).collect();
        assert_eq!(fields, [("from", vec!["shop.example.org".to_string()]), ("account", vec!["work".to_string()])]);
        assert!(rule.then.action.is_empty(), "its action to choose");
        // One of several on one address alone: the address left out, said.
        let (rule, left_out) = rule_of_search(given(r#"{"conditions":[{"field":"from","test":"contains","value":"a.example"},{"field":"subject","test":"contains","value":"b"},{"field":"account","test":"is","value":"work"}],"match":"any"}"#), &ids);
        assert!(left_out && rule.when.join == sioul_core::wiring::store::Join::Any && rule.when.conditions.iter().all(|c| c.field != "account"));
        // Before the fold: no draft, a filter as before.
        let mut config = Config::default();
        let mut rules = sioul_core::wiring::store::Rules::default();
        assert!(!folded(&config, &rules));
        rules.rules.push(sioul_core::wiring::store::Rule { origin: "mail-filter/0/0".into(), ..Default::default() });
        assert!(folded(&config, &rules));
        config.mail.filters.push(Filter::default());
        assert!(!folded(&config, &rules), "filters still waiting to fold");
    }

    #[test]
    fn the_editor_and_the_configuration_say_the_same() {
        let filter = Filter {
            name: "Bank".into(),
            accounts: vec!["home".into()],
            join: Join::Any,
            conditions: vec![Condition::new(Field::From, Test::Contains, "@bank.example"), Condition { field: Field::Hour, test: Test::Between, value: "22:00".into(), until: "06:00".into() }],
            actions: vec![Act::Move { folder: "Banque".into() }, Act::Read, Act::Keyword { name: "$label1".into() }],
            stop: true,
            ..Filter::default()
        };
        let edited = Edited::of(&filter, &Config::default());
        let json = serde_json::to_string(&edited).unwrap();
        let back: Edited = serde_json::from_str(&json).unwrap();
        assert_eq!(back.filter(), filter);
        assert!(back.said.is_empty() && !edited.said.is_empty(), "said, never read back");
        // What the editor does not fill reads as a new filter's.
        let fresh: Edited = serde_json::from_str("{}").unwrap();
        assert_eq!(fresh.filter(), Filter::default());
        let odd: Edited = serde_json::from_str(r#"{"conditions": [{"field": "frobnicate", "test": "contains", "value": "x"}], "actions": [{"do": "explode"}]}"#).unwrap();
        assert_eq!(odd.filter().problem(), Some("filter-problem-unknown"));
    }

    #[test]
    fn a_search_becomes_a_filter() {
        let ids = vec!["home".to_string(), "work".to_string()];
        // As MailSearch.qml gives it: the inbox and unread mail are what a filter reads anyway.
        let given: Given = serde_json::from_str(
            r#"{"conditions": [
                {"field": "anywhere", "test": "contains", "value": "facture", "until": ""},
                {"field": "account", "test": "is", "value": "home", "until": ""},
                {"field": "folder", "test": "is", "value": "inbox", "until": ""},
                {"field": "mark", "test": "is-not", "value": "read", "until": ""}
            ], "match": "all"}"#,
        )
        .unwrap();
        let (filter, left_out) = from_search(given, &ids);
        assert!(!left_out);
        assert_eq!(filter.accounts, vec!["home".to_string()]);
        assert_eq!(filter.conditions, vec![Condition::new(Field::Anywhere, Test::Contains, "facture")]);
        assert_eq!(filter.actions, vec![Act::Move { folder: String::new() }]);
        assert_eq!(filter.problem(), Some("filter-problem-folder"), "it waits for its folder");
        // Another folder and flagged mail are left out, and said; "is not" an address: the others.
        let given: Given = serde_json::from_str(
            r#"{"conditions": [
                {"field": "folder", "test": "is", "value": "archive"},
                {"field": "mark", "test": "is", "value": "flagged"},
                {"field": "account", "test": "is-not", "value": "home"}
            ], "match": "any"}"#,
        )
        .unwrap();
        let (filter, left_out) = from_search(given, &ids);
        assert!(left_out);
        assert_eq!((filter.accounts.clone(), filter.join), (vec!["work".to_string()], Join::Any));
        assert_eq!(filter.conditions, vec![Condition::new(Field::From, Test::Contains, "")], "one condition to fill");
        // Two addresses at odds: every address, said.
        let given: Given = serde_json::from_str(r#"{"conditions": [{"field": "account", "test": "is", "value": "home"}, {"field": "account", "test": "is", "value": "work"}, {"field": "from", "test": "contains", "value": "@bank.example"}]}"#).unwrap();
        let (filter, left_out) = from_search(given, &ids);
        assert!(left_out && filter.accounts.is_empty());
        // A whole filter given keeps its name and actions.
        let given: Given = serde_json::from_str(r#"{"name": "Bank", "conditions": [{"field": "from", "test": "contains", "value": "@bank.example"}], "actions": [{"do": "move", "name": "Banque"}, {"do": "read"}]}"#).unwrap();
        let (filter, _) = from_search(given, &ids);
        assert_eq!((filter.name.as_str(), filter.actions.clone()), ("Bank", vec![Act::Move { folder: "Banque".into() }, Act::Read]));
        assert_eq!(filter.problem(), None);
    }
}
