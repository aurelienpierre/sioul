// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Optional features (docs/features.md): the one list, which every layer
//! reads, so that nothing is declared twice.
//!
//! Mail, the Agenda, Tasks, Projects and Contacts are the backbone of Sioul,
//! needed by everything: they are no feature, have no key, no offer and no
//! switch anywhere. Notes and Sites are always on too. The rest is optional,
//! off for a new person, each turned on by the person's own switch (Settings
//! ▸ Features), a use's "Turn these on", or an offer they accepted.
//!
//! **Stored**: `[features]` in `config.toml`, one key per optional feature,
//! only what the person set (`set`); the offers made once in `[offers]
//! features` (`offer`). Both travel with the settings, one entry per key. A
//! feature never switched reads as on when the profile holds its data
//! (`held`), else off: nothing visible changes for anyone who updates, no
//! migration, no guess written, no race between devices.
//!
//! **Off** is hidden and quiet, never unplugged: its places, rows, cards,
//! notices, jobs and tools leave; every file stays as it is, still shared;
//! the guards (the agents' consent, the plan's areas, the sharing's, the
//! invoices' series) keep running whatever its state.

use crate::config::Config;
use crate::i18n::Translator;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use toml_edit::{Item, Table, value};

/// An optional feature, in the order of the places' column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    /// Clients and their files (`clients-design.md`).
    Clients,
    /// Supplies and their stock, used by tasks.
    Supplies,
    /// Time spent: the Time page, New ▾ Time spent. The timer is Tasks'.
    Time,
    /// Invoices: drafts, issued invoices, credit notes, deposits, the books.
    Invoices,
    /// Budgets, movements, bank accounts, contracts, the mail about money.
    Budgets,
    /// The papers' wallet.
    Papers,
    /// Paper letters read from their scans.
    Letters,
    /// Medicines, prescriptions, today's doses.
    Health,
    /// AI agents connected with `sioul mcp`.
    Ai,
}

/// The ids of what is always on: no feature, no key, no offer, no switch.
/// Listed only so that a caller asking about one of them hears "on"
/// (`shown`); `Feature::parse` knows none of them.
pub const ALWAYS_ON: [&str; 7] = ["mail", "agenda", "tasks", "projects", "contacts", "notes", "sites"];

/// What a feature is, as data: what every layer reads of it.
#[derive(Debug)]
pub struct Entry {
    pub feature: Feature,
    /// Its id, which never changes: its key in `[features]`, its words
    /// (`feature-<id>`, `feature-<id>-about`), its name for the window.
    pub id: &'static str,
    /// The features it cannot work without: on with it.
    pub needs: &'static [Feature],
    /// Its places in the column, by the names `Places.qml` gives them.
    pub places: &'static [&'static str],
    /// Its kinds of New ▾ (`NewMenu.qml`'s).
    pub kinds: &'static [&'static str],
    /// The ⚙ views of `settings::for_view` it owns whole.
    pub views: &'static [&'static str],
    /// The Settings tabs it owns whole (`ParametersPage.qml`'s sections).
    pub sections: &'static [&'static str],
    /// Its actions on other things' cards and menus.
    pub actions: &'static [&'static str],
    /// Its Porch sections and cards.
    pub porch: &'static [&'static str],
    /// The kinds of the Porch's notices it owns (`notices::Kind`).
    pub notices: &'static [&'static str],
    /// Its background jobs, which do nothing of their own while it is off.
    pub jobs: &'static [&'static str],
    /// Its tools for AI agents (`sioul mcp`), left out while it is off.
    pub tools: &'static [&'static str],
    /// The wiring's types it owns (the rules' declarations).
    pub types: &'static [&'static str],
    /// The lines of Settings ▸ Words it alone uses (`settings::WORD_LINES`).
    pub words: &'static [&'static str],
    /// Whether an offer may be made of it from the person's data: never for
    /// Health (it would read health from mail), Supplies or Letters.
    pub offered: bool,
}

/// Every optional feature, in the column's order (`Feature`'s).
pub const LIST: [Entry; 9] = [
    Entry {
        feature: Feature::Clients,
        id: "clients",
        needs: &[],
        places: &["clients"],
        kinds: &[],
        views: &[],
        sections: &[],
        actions: &["client-file"],
        porch: &[],
        notices: &[],
        jobs: &[],
        tools: &[],
        types: &["client"],
        words: &[],
        offered: true,
    },
    Entry {
        feature: Feature::Supplies,
        id: "supplies",
        needs: &[],
        places: &["supplies"],
        kinds: &[],
        views: &["supplies"],
        sections: &[],
        actions: &["task-supplies"],
        porch: &[],
        notices: &[],
        jobs: &["supplies-upkeep"],
        tools: &[],
        types: &["supply"],
        words: &[],
        offered: false,
    },
    Entry {
        feature: Feature::Time,
        id: "time",
        needs: &[],
        places: &["time"],
        kinds: &["time"],
        views: &[],
        sections: &[],
        actions: &[],
        porch: &[],
        notices: &[],
        jobs: &[],
        tools: &["time"],
        types: &[],
        words: &[],
        offered: true,
    },
    Entry {
        feature: Feature::Invoices,
        id: "invoices",
        needs: &[Feature::Clients],
        places: &["invoices"],
        kinds: &["invoice"],
        views: &[],
        sections: &["invoices"],
        actions: &["make-invoice", "task-billed", "time-to-bill"],
        porch: &["invoices-twice", "books"],
        notices: &[],
        jobs: &["keep-invoices", "books"],
        tools: &["invoices", "draft_invoice", "books"],
        types: &["invoice"],
        words: &[],
        offered: true,
    },
    Entry {
        feature: Feature::Budgets,
        id: "budgets",
        needs: &[],
        places: &["budgets"],
        kinds: &["movement"],
        views: &["money"],
        sections: &[],
        actions: &["payment-from", "contracts-keep"],
        porch: &["money"],
        notices: &["money"],
        jobs: &["money-reader", "payments"],
        tools: &["budgets", "movements", "get_movement", "money_mail", "add_movement", "update_movement", "delete_movement", "same_movement", "contracts"],
        types: &["movement", "contract"],
        words: &["bank", "contracts"],
        offered: true,
    },
    Entry {
        feature: Feature::Papers,
        id: "papers",
        needs: &[],
        places: &["papers"],
        kinds: &["paper"],
        views: &["papers"],
        sections: &[],
        actions: &["papers-keep", "download-papers"],
        porch: &[],
        notices: &[],
        jobs: &[],
        tools: &["papers"],
        types: &["paper"],
        words: &["papers"],
        offered: true,
    },
    Entry {
        feature: Feature::Letters,
        id: "letters",
        needs: &[],
        places: &["letters"],
        kinds: &["letter"],
        views: &["letters"],
        sections: &[],
        actions: &["download-letters"],
        porch: &["letters"],
        notices: &["letter"],
        jobs: &["letters"],
        tools: &["letters"],
        types: &["letter"],
        words: &["letters"],
        offered: false,
    },
    Entry {
        feature: Feature::Health,
        id: "health",
        needs: &[],
        places: &["health"],
        kinds: &[],
        views: &[],
        sections: &[],
        actions: &[],
        porch: &["doses"],
        notices: &["doses"],
        jobs: &["health", "dose-alarms", "doses-close"],
        tools: &[],
        types: &["medicine"],
        words: &[],
        offered: false,
    },
    Entry {
        feature: Feature::Ai,
        id: "ai",
        needs: &[],
        places: &[],
        kinds: &[],
        views: &[],
        sections: &["ai"],
        actions: &[],
        porch: &[],
        notices: &[],
        jobs: &[],
        // Every tool: off, `sioul mcp` answers every call with one sentence.
        tools: &[],
        types: &[],
        words: &[],
        offered: true,
    },
];

impl Feature {
    /// Every optional feature, in the column's order.
    pub const ALL: [Feature; 9] = [Feature::Clients, Feature::Supplies, Feature::Time, Feature::Invoices, Feature::Budgets, Feature::Papers, Feature::Letters, Feature::Health, Feature::Ai];

    fn index(self) -> usize {
        self as usize
    }

    /// Its entry in the one list.
    pub fn entry(self) -> &'static Entry {
        &LIST[self.index()]
    }

    pub fn id(self) -> &'static str {
        self.entry().id
    }

    /// The optional feature of this id; none for anything else, the
    /// always-on ones included (they have no key).
    pub fn parse(id: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.id() == id.trim())
    }

    /// Its name, in the person's language.
    pub fn name(self, tr: &Translator) -> String {
        tr.text(&format!("feature-{}", self.id()), None)
    }

    /// Its one sentence: what it brings.
    pub fn about(self, tr: &Translator) -> String {
        tr.text(&format!("feature-{}-about", self.id()), None)
    }

    /// The features that need this one.
    pub fn needed_by(self) -> Vec<Feature> {
        Feature::ALL.into_iter().filter(|f| f.entry().needs.contains(&self)).collect()
    }

    /// The feature owning a ⚙ view of `settings::for_view`, if one does.
    pub fn of_view(view: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.entry().views.contains(&view))
    }

    /// The feature owning a tab of Settings, if one does.
    pub fn of_section(section: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.entry().sections.contains(&section))
    }

    /// The feature alone using a line of Settings ▸ Words, if one does.
    pub fn of_words(line: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.entry().words.contains(&line))
    }
}

/// The feature an MCP tool belongs to, if it belongs to one: its tools are
/// listed and answered only while it is on. Every tool needs `Feature::Ai`
/// besides.
pub fn of_tool(tool: &str) -> Option<Feature> {
    Feature::ALL.into_iter().find(|f| f.entry().tools.contains(&tool))
}

// ---------------------------------------------------------------- where the profile is

/// Where a profile keeps what "holds data" reads: the data folder (invoices,
/// time, health, persons), the state folder (the agents' log) and Sioul's
/// lists (`Config::places`; none while they are nowhere).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub data: PathBuf,
    pub state: PathBuf,
    pub records: Option<PathBuf>,
    /// Where the lists are is not known now (`storage::Storage::lost`): every
    /// feature whose data is there reads as held, never hidden on a guess.
    pub lost: bool,
}

impl Profile {
    /// The profile this process runs on.
    pub fn of(config: &Config) -> Profile {
        Profile { data: crate::config::data_dir(), state: crate::config::state_dir(), records: config.records_root(), lost: config.storage.lost.is_some() }
    }
}

/// Before this day (Unix seconds, the same on every device), a session the
/// timer measured counts as Time spent's data: until then the Time page was
/// everyone's, and someone who timed tasks and read them there keeps it.
/// After it, only a session typed by hand, given to a project or billed
/// does. `features-view` sets it to the day of its release, with `UNUSED_OFF`.
pub const TIMER_COUNTED_UNTIL: i64 = 1_798_761_600; // 2027-01-01T00:00:00Z

// ---------------------------------------------------------------- the person's keys

/// The person's own key for `feature`: `Some(on)` once they switched it,
/// none before. A value that is no yes or no is no key.
pub fn key(config: &Config, feature: Feature) -> Option<bool> {
    config.features.get(feature.id()).and_then(toml::Value::as_bool)
}

/// The offers already made, on any device, each with its day (`[offers]
/// <id> = <day>`, one entry each between devices), oldest first: a feature
/// that may be offered, its day read; anything else passed over. The last
/// day says when the next offer may come ("one a week").
pub fn offers_made(config: &Config) -> Vec<(Feature, jiff::civil::Date)> {
    let mut out: Vec<(Feature, jiff::civil::Date)> = config
        .offers
        .iter()
        .filter_map(|(id, day)| {
            let feature = Feature::parse(id).filter(|f| f.entry().offered)?;
            let day = day.as_datetime().map(ToString::to_string).or_else(|| day.as_str().map(str::to_string))?;
            Some((feature, day.get(..10)?.parse().ok()?))
        })
        .collect();
    out.sort_by_key(|(f, day)| (*day, *f));
    out
}

// ---------------------------------------------------------------- holds data

/// What a file or folder looked like: its size and its time, a folder's
/// entries each the same; none when it is not there.
type Look = Vec<(PathBuf, u64, Option<SystemTime>)>;

/// The last answer of each test, by feature and profile, with what its files looked like then.
static HELD: Mutex<BTreeMap<(Feature, String), (Look, bool)>> = Mutex::new(BTreeMap::new());

/// The files and folders `feature`'s test reads, in `profile`.
fn files_of(feature: Feature, profile: &Profile) -> Vec<PathBuf> {
    let records = |names: &[&str]| -> Vec<PathBuf> { profile.records.as_ref().map(|r| names.iter().map(|n| r.join(n)).collect()).unwrap_or_default() };
    match feature {
        Feature::Clients => records(&[crate::clients::FILE]),
        Feature::Supplies => profile.records.as_deref().map(|r| vec![crate::supplies::file_in(r)]).unwrap_or_default(),
        Feature::Time => vec![profile.data.join("time")],
        Feature::Invoices => vec![profile.data.join("invoices"), profile.data.join("invoices").join(crate::invoice::DRAFTS)],
        Feature::Budgets => records(&[crate::budget::LEDGER, crate::bank::MANIFEST, crate::contracts::MANIFEST, crate::movements::STORE]),
        Feature::Papers => records(&[crate::papers::MANIFEST]),
        Feature::Letters => profile.records.as_deref().map(|r| vec![crate::letters::Letters::folder(r).join(crate::letters::MANIFEST)]).unwrap_or_default(),
        Feature::Health => vec![profile.data.join("health.toml")],
        Feature::Ai => {
            let mut files = vec![profile.data.join(crate::persons::FILE), profile.state.join("mcp")];
            if let Some(r) = profile.records.as_deref() {
                files.push(crate::projects::file_in(r));
            }
            files
        }
    }
}

/// What `paths` look like now: each file's size and time; a folder's own,
/// then each of its entries'.
fn look(paths: &[PathBuf]) -> Look {
    let mut out = Look::new();
    for path in paths {
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_dir() => {
                out.push((path.clone(), 0, meta.modified().ok()));
                let mut entries: Vec<(PathBuf, u64, Option<SystemTime>)> = std::fs::read_dir(path)
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                    .filter_map(|e| e.metadata().ok().filter(std::fs::Metadata::is_file).map(|m| (e.path(), m.len(), m.modified().ok())))
                    .collect();
                entries.sort();
                out.extend(entries);
            }
            Ok(meta) => out.push((path.clone(), meta.len(), meta.modified().ok())),
            Err(_) => out.push((path.clone(), u64::MAX, None)),
        }
    }
    out
}

/// Whether the profile holds `feature`'s data, so that a feature never
/// switched reads as on (docs/features.md, "Holds data"): what the person
/// made with it, or set for it. A file there that does not read counts as
/// data: a broken file never hides what it is a feature of.
pub fn held(feature: Feature, config: &Config, profile: &Profile) -> bool {
    // A feature's own setting, written by the person: used, even with nothing made yet.
    let set = match feature {
        // An issuer named, or the books' regime chosen: one who declares turnover from a
        // budget without issuing invoices here keeps the books (their declarations, the thresholds).
        Feature::Invoices => !config.invoice.name.trim().is_empty() || !config.invoice.regime.trim().is_empty(),
        // A setting of the agents' own, away from its default: someone who set agents up.
        Feature::Ai => config.mcp != crate::config::McpSettings::default(),
        Feature::Letters => config.letters.inbox.as_deref().is_some_and(|inbox| !inbox.trim().is_empty()),
        _ => false,
    };
    if set {
        return true;
    }
    // The lists' place unknown now: what lives there is not taken for absent.
    let in_records = !matches!(feature, Feature::Time | Feature::Invoices | Feature::Health);
    if profile.lost && in_records {
        return true;
    }
    cached(feature, "held", profile, &files_of(feature, profile), || holds(feature, profile))
}

/// `answer`'s last answer for `feature` on `profile`, while `files` look
/// as they did then (`question` names what is asked: "held", "reminds" and
/// its day); else asked again and kept.
fn cached(feature: Feature, question: &str, profile: &Profile, files: &[PathBuf], answer: impl FnOnce() -> bool) -> bool {
    let now = look(files);
    let cache = (feature, format!("{question}\u{1f}{}\u{1f}{}\u{1f}{}", profile.data.display(), profile.state.display(), profile.records.as_deref().map(|r| r.display().to_string()).unwrap_or_default()));
    if let Ok(held) = HELD.lock()
        && let Some((seen, said)) = held.get(&cache)
        && *seen == now
    {
        return *said;
    }
    let said = answer();
    if let Ok(mut held) = HELD.lock() {
        held.insert(cache, (now, said));
    }
    said
}

/// Whether a log of `sioul mcp` holds a call answered: a line naming its
/// tool, with no error; not the server's own lines, nor a call that failed
/// (a configuration that did not read, a refusal).
fn logged_a_call(path: &Path) -> bool {
    use std::io::BufRead;
    std::fs::File::open(path).is_ok_and(|file| {
        std::io::BufReader::new(file).lines().map_while(Result::ok).filter(|line| line.contains("\"tool\":")).any(|line| serde_json::from_str::<serde_json::Value>(&line).is_ok_and(|v| v["tool"].is_string() && v["error"].is_null()))
    })
}

/// Whether a `.toml` file is in `dir`.
fn any_toml(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).any(|e| e.path().extension().is_some_and(|x| x == "toml") && e.path().is_file())
}

/// `held`'s reading, its files read now.
fn holds(feature: Feature, profile: &Profile) -> bool {
    let records = profile.records.as_deref();
    match feature {
        Feature::Clients => records.is_some_and(|r| crate::clients::Clients::load(r).map_or(true, |c| !c.list.is_empty())),
        Feature::Supplies => records.is_some_and(|r| crate::supplies::List::load(r).map_or(true, |l| !l.supplies.is_empty() || l.skipped > 0)),
        // A session typed by hand, given to a project or billed is the Time page's; one the
        // timer measured counts only when begun before the switches came (`TIMER_COUNTED_UNTIL`).
        Feature::Time => crate::timelog::sessions_in(&profile.data.join("time")).iter().any(|s| s.kind == Some(crate::timelog::Kind::Typed) || !s.project.is_empty() || !s.invoice.is_empty() || s.start < TIMER_COUNTED_UNTIL),
        Feature::Invoices => {
            let folder = profile.data.join("invoices");
            any_toml(&folder) || any_toml(&folder.join(crate::invoice::DRAFTS))
        }
        Feature::Budgets => records.is_some_and(|r| {
            let ledger = r.join(crate::budget::LEDGER);
            let ledger = ledger.exists() && crate::budget::Ledger::load_file(&ledger).map_or(true, |l| !(l.budgets.is_empty() && l.lines.is_empty() && l.reserves.is_empty() && l.bank_accounts.is_empty() && l.presets.is_empty()));
            let bank = crate::bank::Bank::load(r).map_or(true, |b| !(b.accounts.is_empty() && b.movements.is_empty()));
            let contracts = crate::contracts::Contracts::load(r).map_or(true, |c| !c.list.is_empty());
            let own = crate::movements::Store::load(r).map_or(true, |s| !(s.links.is_empty() && s.apart.is_empty() && s.moves.is_empty() && s.holds.is_empty() && s.names.is_empty() && s.decided.is_empty() && s.edits.is_empty() && s.gone.is_empty() && s.imports.is_empty()));
            ledger || bank || contracts || own
        }),
        Feature::Papers => records.is_some_and(|r| crate::papers::Wallet::load(r).map_or(true, |w| !w.papers.is_empty())),
        Feature::Letters => records.is_some_and(|r| crate::letters::Letters::load(r).map_or(true, |l| !l.list.is_empty())),
        // Its medicines and prescriptions; the nights in `[needs]` are the
        // frame's. A file lost or that does not read keeps Health shown, where
        // its page says so: a dose is never hidden on a guess.
        Feature::Health => crate::health::Health::read(&profile.data.join("health.toml")).map_or(true, |health| !health.medicines.is_empty() || !health.prescriptions.is_empty()),
        Feature::Ai => {
            let projects = records.is_some_and(|r| crate::projects::file_in(r).exists() && crate::projects::ProjectStore::load(r).is_ok_and(|s| s.projects.iter().any(|p| p.ai)));
            let persons = crate::persons::Persons::load(&profile.data.join(crate::persons::FILE)).persons.iter().any(|p| p.agents);
            // An agent answered on this device before: a call in the log of `sioul mcp`, which
            // logs no call while off; the server's own lines (a program that took over) do not count.
            let answered = std::fs::read_dir(profile.state.join("mcp")).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).any(|p| logged_a_call(&p));
            projects || persons || answered
        }
    }
}

// ---------------------------------------------------------------- what is on

/// Each feature that a feature on needs, on with it, whichever way that one came on.
fn with_needs(mut why: [Why; 9]) -> [Why; 9] {
    loop {
        let mut changed = false;
        for feature in Feature::ALL {
            if why[feature.index()] == Why::Off {
                continue;
            }
            for need in feature.entry().needs {
                if why[need.index()] == Why::Off {
                    why[need.index()] = Why::Needed(feature);
                    changed = true;
                }
            }
        }
        if !changed {
            return why;
        }
    }
}

/// Why a feature is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The person switched it on.
    Set,
    /// Never switched, and the profile holds its data.
    Held,
    /// A feature on needs it.
    Needed(Feature),
    /// Health, while a medicine still reminds, whatever its key.
    Reminds,
    /// Never switched and unused, on all the same while `UNUSED_OFF` is
    /// false (`Features::until_switches`).
    Unswitched,
    /// Switched off, or never switched and unused.
    Off,
}

/// Whether a feature never switched and unused reads as off. False until the
/// window has its switches (Settings ▸ Features, branch `features-view`):
/// meanwhile such a feature reads as on, as before this list existed, so that
/// nothing is hidden that the person could not turn on again (a new profile
/// keeps AI agents, Letters' folder for scans, Settings ▸ Invoices). Only a
/// key `false`, written by hand, hides a feature then. `features-view` sets
/// it to true with its switches.
pub const UNUSED_OFF: bool = false;

impl Why {
    /// As the window reads it: "set", "held", "needed", "off".
    pub fn id(self) -> &'static str {
        match self {
            Why::Set => "set",
            Why::Held => "held",
            Why::Needed(_) => "needed",
            Why::Reminds => "reminds",
            Why::Unswitched => "unswitched",
            Why::Off => "off",
        }
    }
}

/// Every optional feature's state at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Features {
    why: [Why; 9],
    /// A medicine still reminds: Health's switch says so in its place, whatever its state.
    reminds: bool,
}

impl Features {
    /// The features of the profile this process runs on, with the rule of
    /// the time before the window's switches (`until_switches`).
    pub fn read(config: &Config) -> Features {
        Features::at(config, &Profile::of(config)).until_switches(config)
    }

    /// While `UNUSED_OFF` is false: every feature never switched reads as
    /// on (`Why::Unswitched`); one switched off stays off. Once it is true,
    /// the features as they are.
    pub fn until_switches(self, config: &Config) -> Features {
        if UNUSED_OFF {
            return self;
        }
        let mut why = self.why;
        for feature in Feature::ALL {
            if why[feature.index()] == Why::Off && key(config, feature).is_none() {
                why[feature.index()] = Why::Unswitched;
            }
        }
        Features { why: with_needs(why), reminds: self.reminds }
    }

    /// The features of `config` on `profile`: the person's key, else whether
    /// the profile holds the feature's data; then whatever a feature on
    /// needs, on with it.
    pub fn at(config: &Config, profile: &Profile) -> Features {
        let mut why = [Why::Off; 9];
        for feature in Feature::ALL {
            why[feature.index()] = match key(config, feature) {
                Some(true) => Why::Set,
                Some(false) => Why::Off,
                None if held(feature, config, profile) => Why::Held,
                None => Why::Off,
            };
        }
        let reminds = medicine_reminds(profile, crate::zone::now().date());
        if why[Feature::Health.index()] == Why::Off && reminds {
            why[Feature::Health.index()] = Why::Reminds;
        }
        Features { why: with_needs(why), reminds }
    }

    /// Everything on, as if switched: for what must show everything
    /// (a test of another part, a tool that cannot know).
    pub fn all_on() -> Features {
        Features { why: [Why::Set; 9], reminds: false }
    }

    /// Exactly these on, as if switched, with what they need: a gate's
    /// test, or a preview of a use's "Turn these on".
    pub fn only(on: &[Feature]) -> Features {
        let mut why = [Why::Off; 9];
        for feature in on {
            why[feature.index()] = Why::Set;
        }
        Features { why: with_needs(why), reminds: false }
    }

    /// Whether a medicine still reminds (Health's switch then says so in its place).
    pub fn reminds(&self) -> bool {
        self.reminds
    }

    pub fn on(&self, feature: Feature) -> bool {
        self.why(feature) != Why::Off
    }

    pub fn why(&self, feature: Feature) -> Why {
        self.why[feature.index()]
    }

    /// The ids shown: the always-on ones, then each feature on.
    pub fn shown(&self) -> Vec<&'static str> {
        ALWAYS_ON.iter().copied().chain(Feature::ALL.into_iter().filter(|f| self.on(*f)).map(Feature::id)).collect()
    }

    /// Whether an id names something shown: an always-on part, a feature on,
    /// or a word no feature owns (shown as before).
    pub fn shows(&self, id: &str) -> bool {
        Feature::parse(id).is_none_or(|f| self.on(f))
    }

    /// What the window reads (`sioul.features`, docs/features.md). It
    /// fails open: `hidden` lists what to hide (the places, New ▾ kinds, ⚙
    /// views and Settings tabs of each feature off), and the window hides
    /// only what is listed, so that nothing else (the backbone, the frame, a
    /// name misspelt) can ever read as off. Then each feature, for Settings ▸
    /// Features: its id, name, sentence, state, why, what it needs and what
    /// needs it, and for Health whether a medicine still reminds.
    pub fn json(&self, tr: &Translator) -> serde_json::Value {
        let off: Vec<&Entry> = Feature::ALL.into_iter().filter(|f| !self.on(*f)).map(Feature::entry).collect();
        let hidden = |part: fn(&Entry) -> &'static [&'static str]| -> Vec<&'static str> { off.iter().flat_map(|e| part(e).iter().copied()).collect() };
        let features: Vec<serde_json::Value> = Feature::ALL
            .into_iter()
            .map(|f| {
                let e = f.entry();
                serde_json::json!({
                    "id": e.id,
                    "name": f.name(tr),
                    "about": f.about(tr),
                    "on": self.on(f),
                    "why": self.why(f).id(),
                    "needs": e.needs.iter().map(|n| n.id()).collect::<Vec<_>>(),
                    "needed_by": f.needed_by().into_iter().map(Feature::id).collect::<Vec<_>>(),
                    "reminds": f == Feature::Health && self.reminds,
                })
            })
            .collect();
        serde_json::json!({
            "hidden": { "places": hidden(|e| e.places), "kinds": hidden(|e| e.kinds), "views": hidden(|e| e.views), "sections": hidden(|e| e.sections) },
            "features": features,
        })
    }
}

/// Whether `feature` is on in the profile this process runs on: one question.
pub fn on(config: &Config, feature: Feature) -> bool {
    Features::read(config).on(feature)
}

// ---------------------------------------------------------------- writing

/// Whether a medicine still reminds on `today`: one not paused, not ended.
/// A health file lost or that does not read is taken as reminding: nothing
/// is silenced on a guess. Health reads on while one does, whatever its key
/// says (a medicine taken up again on a device that never heard the switch):
/// never a dose silenced without the person's choice.
pub fn medicine_reminds(profile: &Profile, today: jiff::civil::Date) -> bool {
    let path = profile.data.join("health.toml");
    cached(Feature::Health, &format!("reminds {today}"), profile, std::slice::from_ref(&path), || {
        crate::health::Health::read(&path).map_or(true, |health| health.medicines.iter().any(|m| !m.paused && m.until.is_none_or(|until| until >= today)))
    })
}

/// Why `set` refused: Health while a medicine still reminds.
pub const HEALTH_REMINDS: &str = "feature-health-reminds";

/// Turns `feature` on or off, as the person's switch does (Settings ▸
/// Features, a use's "Turn these on", an accepted offer): its key written,
/// and the dependency's: Invoices on turns Clients on (one key more, nothing
/// else: Clients come lean), Clients off takes Invoices with it. Written in
/// place under the file's lock, its comments kept. Returns every key it
/// wrote, with its value, for the status line and Undo (`said`).
///
/// Refused: Health off while a medicine still reminds (`HEALTH_REMINDS`, a
/// word id: the person pauses them on the Health page first; never a dose
/// silenced without that choice). Nothing else is ever written here: no
/// file of the feature is touched, moved or unshared.
pub fn set(config_path: &Path, profile: &Profile, feature: Feature, on: bool) -> Result<Vec<(Feature, bool)>, String> {
    if feature == Feature::Health && !on && medicine_reminds(profile, crate::zone::now().date()) {
        return Err(HEALTH_REMINDS.to_string());
    }
    let mut keys = vec![(feature, on)];
    if on {
        keys.extend(feature.entry().needs.iter().map(|need| (*need, true)));
    } else {
        // What needs it goes with it, only when it was on (and so said).
        let config = if config_path.exists() { Config::load(config_path)? } else { Config::default() };
        let now = Features::at(&config, profile).until_switches(&config);
        keys.extend(feature.needed_by().into_iter().filter(|by| now.on(*by)).map(|by| (by, false)));
    }
    write_keys(config_path, &keys)?;
    Ok(keys)
}

/// The keys written at once, under the file's lock.
fn write_keys(config_path: &Path, keys: &[(Feature, bool)]) -> Result<(), String> {
    let keys: Vec<(Feature, Option<bool>)> = keys.iter().map(|(f, on)| (*f, Some(*on))).collect();
    restore(config_path, &keys)
}

/// Undo of `set`: each key put back as it was before (`Some`), or taken
/// out when there was none (`None`: the feature reads by its data again).
/// Under the file's lock, its comments kept; the table stays, even empty.
pub fn restore(config_path: &Path, keys: &[(Feature, Option<bool>)]) -> Result<(), String> {
    crate::filelock::with_lock(config_path, || {
        let mut doc = crate::config::read_document(config_path)?;
        if !doc.contains_key("features") {
            doc["features"] = Item::Table(Table::new());
        }
        let table = doc["features"].as_table_like_mut().ok_or_else(|| format!("{}: features is not a table", config_path.display()))?;
        for (feature, on) in keys {
            match (on, table.get_mut(feature.id())) {
                (Some(on), Some(slot)) => *slot = value(*on),
                (Some(on), None) => {
                    table.insert(feature.id(), value(*on));
                }
                (None, _) => {
                    table.remove(feature.id());
                }
            }
        }
        crate::config::write_document(config_path, &doc)
    })
}

/// Records that `feature` was offered on `day`, so that no device offers
/// it again: `[offers] <id> = <day>`, one entry each between devices, so
/// that two devices recording two offers keep both, and the last day says
/// when the next may come. Only a feature that may be offered
/// (`Entry::offered`); one offered already keeps its first day.
pub fn offer(config_path: &Path, feature: Feature, day: jiff::civil::Date) -> Result<(), String> {
    if !feature.entry().offered {
        return Err(format!("{}: never offered", feature.id()));
    }
    crate::filelock::with_lock(config_path, || {
        let mut doc = crate::config::read_document(config_path)?;
        if !doc.contains_key("offers") {
            doc["offers"] = Item::Table(Table::new());
        }
        let table = doc["offers"].as_table_like_mut().ok_or_else(|| format!("{}: offers is not a table", config_path.display()))?;
        if table.contains_key(feature.id()) {
            return Ok(());
        }
        let date = toml_edit::Datetime { date: Some(toml_edit::Date { year: day.year() as u16, month: day.month() as u8, day: day.day() as u8 }), time: None, offset: None };
        table.insert(feature.id(), value(date));
        crate::config::write_document(config_path, &doc)
    })
}

/// The status line's sentence for what `set` wrote, said once with Undo.
pub fn said(tr: &Translator, keys: &[(Feature, bool)]) -> String {
    let Some((feature, on)) = keys.first().copied() else { return String::new() };
    let with: Vec<Feature> = keys[1..].iter().map(|(f, _)| *f).collect();
    if feature == Feature::Invoices && on && with == [Feature::Clients] {
        return tr.text("feature-invoices-on-with-clients", None);
    }
    if feature == Feature::Clients && !on && with == [Feature::Invoices] {
        return tr.text("feature-clients-off-with-invoices", None);
    }
    let mut args = crate::i18n::args();
    args.set("name", feature.name(tr));
    tr.text(if on { "feature-on" } else { "feature-off" }, Some(&args))
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
