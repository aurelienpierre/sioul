// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Optional features (docs/features.md): the one list, which every layer
//! reads, so that nothing is declared twice.
//!
//! Mail, the Agenda, Tasks, Projects and Contacts are the backbone of Sioul,
//! needed by everything: they are no feature, have no key, no offer and no
//! switch anywhere. Notes, Sites and Bookmarks are always on too. The rest is
//! optional: each has its switch in Settings ▸ Features (AI agents' is the
//! first row of Settings ▸ AI agents, `agents::GENERAL_KEY`).
//!
//! **Stored**: `[features]` in `config.toml`, one key per optional feature,
//! only what was set (`set`); each offer made once in `[offers]`, with its
//! day (`offer`), beside how much data a feature held when it was switched
//! off (`<id>-held`, `held_at_off`). Both travel with the settings, one
//! entry per key, and are read leniently: a value of another shape is no
//! key. A feature never set reads as on (`Features::read`): nothing is
//! hidden at the update, nothing is hidden that the person did not turn off.
//! Nothing writes a key at a start (review 16 R16-4: `keep_seen`, gone, could
//! undo another device's switch before they exchanged).
//!
//! **Off** is hidden and quiet, never unplugged: its places, rows, dates,
//! reminders, jobs, rules and tools leave; every file stays as it is, still
//! shared; the guards (the agents' consent, the plan's areas, the sharing's,
//! the invoices' series) keep running whatever its state.
//!
//! **Cost**: `Features::read` reads the configuration's keys alone, no file:
//! every job and every agent's call may ask it. Only `set` (on a switch off)
//! and `offer_due` read a feature's files, off the window's thread.

use crate::config::Config;
use crate::files::Probe as _;
use crate::i18n::Translator;
use std::path::{Path, PathBuf};
use toml_edit::{Item, Table, value};

/// An optional feature, in the order of the places' column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    /// Clients and their files.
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
    /// Letters: paper letters read from their scans, and those written.
    Letters,
    /// Medicines, prescriptions, today's doses. The Health page stays: its
    /// meals, naps and nights are the frame's.
    Health,
    /// AI agents connected with `sioul mcp`: the general switch, whose row is
    /// Settings ▸ AI agents' first (`agents::general_switch`), never a row of
    /// Settings ▸ Features (one place for each setting).
    Ai,
}

/// The ids of what is always on: no feature, no key, no offer, no switch.
/// Listed only so that a caller asking about one of them hears "on"
/// (`shows`); `Feature::parse` knows none of them.
pub const ALWAYS_ON: [&str; 8] = ["mail", "agenda", "tasks", "projects", "contacts", "notes", "sites", "bookmarks"];

/// What a feature is, as data: what every layer reads of it.
#[derive(Debug)]
pub struct Entry {
    pub feature: Feature,
    /// Its id, which never changes: its key in `[features]`, its words
    /// (`feature-<id>`, `feature-<id>-about`), its name for the window.
    pub id: &'static str,
    /// The features it cannot work without: on with it.
    pub needs: &'static [Feature],
    /// Its places in the column, by the names `PlaceOrder.qml` gives them.
    pub places: &'static [&'static str],
    /// Its kinds of New ▾ (`NewMenu.qml`'s).
    pub kinds: &'static [&'static str],
    /// The ⚙ views of `settings::for_view` it owns whole.
    pub views: &'static [&'static str],
    /// The Settings tabs it owns whole (`ParametersPage.qml`'s sections).
    pub sections: &'static [&'static str],
    /// Its parts of a page that always shows (Health's medicines on the
    /// Health page, whose meals and nights are the frame's).
    pub parts: &'static [&'static str],
    /// Its tools for AI agents (`sioul mcp`), left out while it is off.
    pub tools: &'static [&'static str],
    /// The rules' types it owns (`wiring::declare`'s `TypeDecl::feature`).
    pub types: &'static [&'static str],
    /// The lines of Settings ▸ Words it alone uses (`settings::WORD_LINES`).
    pub words: &'static [&'static str],
    /// Whether an offer may be made of it from the person's data: never for
    /// Health (it would read health to offer), Supplies or Letters.
    pub offered: bool,
    /// Whether its switch is a row of Settings ▸ Features (AI agents' is in
    /// Settings ▸ AI agents).
    pub row: bool,
}

/// Every optional feature, in the column's order (`Feature`'s).
pub const LIST: [Entry; 9] = [
    Entry {
        feature: Feature::Clients,
        id: "clients",
        needs: &[],
        places: &["ui-clients"],
        kinds: &["client"],
        views: &["clients"],
        sections: &[],
        parts: &["clients"],
        tools: &["clients", "client_template", "add_client", "update_client"],
        types: &["client"],
        words: &[],
        offered: true,
        row: true,
    },
    Entry {
        feature: Feature::Supplies,
        id: "supplies",
        needs: &[],
        places: &["ui-supplies"],
        kinds: &["supply"],
        views: &["supplies"],
        sections: &[],
        parts: &[],
        tools: &["supplies", "get_supply", "add_supply", "update_supply", "supply_stock"],
        types: &["supply"],
        words: &[],
        offered: false,
        row: true,
    },
    Entry {
        feature: Feature::Time,
        id: "time",
        needs: &[],
        places: &["ui-time"],
        kinds: &["time"],
        views: &[],
        sections: &[],
        parts: &[],
        tools: &["time", "add_time", "update_time", "delete_time"],
        types: &[],
        words: &[],
        offered: true,
        row: true,
    },
    Entry {
        feature: Feature::Invoices,
        id: "invoices",
        needs: &[Feature::Clients],
        places: &[],
        kinds: &["invoice"],
        views: &[],
        sections: &["invoices"],
        parts: &["invoices"],
        tools: &["invoices", "get_invoice", "draft_invoice", "update_invoice", "invoice_paid", "books"],
        types: &["invoice"],
        words: &[],
        offered: true,
        row: true,
    },
    Entry {
        feature: Feature::Budgets,
        id: "budgets",
        needs: &[],
        places: &["ui-budgets"],
        kinds: &["movement", "budget"],
        views: &["money"],
        sections: &[],
        parts: &[],
        tools: &["budgets", "movements", "get_movement", "money_mail", "add_movement", "update_movement", "delete_movement", "same_movement", "contracts", "get_contract", "add_contract", "update_contract", "external_invoices", "update_external_invoice", "filed_invoices", "file_invoice", "update_filed_invoice", "delete_filed_invoice", "money_records", "add_money_record", "update_money_record"],
        types: &["movement", "contract", "external-invoice"],
        words: &["bank", "contracts"],
        offered: true,
        row: true,
    },
    Entry {
        feature: Feature::Papers,
        id: "papers",
        needs: &[],
        places: &["ui-papers"],
        kinds: &["paper"],
        views: &["papers"],
        sections: &[],
        parts: &[],
        tools: &["papers", "get_paper", "add_paper", "update_paper"],
        types: &["paper"],
        words: &["papers"],
        offered: true,
        row: true,
    },
    Entry {
        feature: Feature::Letters,
        id: "letters",
        needs: &[],
        places: &["ui-letters"],
        kinds: &["letter"],
        views: &["letters"],
        sections: &[],
        parts: &[],
        tools: &["letters", "get_letter", "add_letter", "update_letter", "draft_letter", "draft_dossier", "update_letter_draft", "render_letter"],
        types: &["letter"],
        words: &["letters"],
        offered: false,
        row: true,
    },
    Entry {
        feature: Feature::Health,
        id: "health",
        needs: &[],
        // The page stays: its meals, naps and nights are the frame's (the owner's decision 2 of 22 December 2026).
        places: &[],
        kinds: &[],
        views: &[],
        sections: &[],
        parts: &["medicines"],
        // The `health` tool is not closed: it keeps the frame (meals, naps, nights) and leaves the
        // medicines and prescriptions out while Health is off (review 16 R16-5, decision 2).
        // `update_medicine` writes medicines' settings alone: closed with them.
        tools: &["update_medicine"],
        types: &["medicine"],
        words: &[],
        offered: false,
        row: true,
    },
    Entry {
        feature: Feature::Ai,
        id: "ai",
        needs: &[],
        places: &[],
        kinds: &[],
        views: &[],
        // Never hidden: its tab holds its own switch.
        sections: &[],
        parts: &[],
        // Every tool: off, `sioul mcp` answers every call with one sentence (`agents::Access::on`).
        tools: &[],
        types: &[],
        words: &[],
        // Never offered: reopening agents is the person's act alone (review 16 R16-3).
        offered: false,
        row: false,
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

    /// The feature owning a type of the rules, if one does.
    pub fn of_type(kind: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.entry().types.contains(&kind))
    }
}

/// The feature an MCP tool belongs to, if it belongs to one: its tools are
/// listed and answered only while it is on. Every tool needs AI agents on
/// besides (`agents::Access::on`).
pub fn of_tool(tool: &str) -> Option<Feature> {
    Feature::ALL.into_iter().find(|f| f.entry().tools.contains(&tool))
}

/// The feature an address of Sioul's (`sioul:<kind>/…`) belongs to, if one
/// does: what `find` and `links` leave out while it is off.
pub fn of_address(address: &str) -> Option<Feature> {
    let kind = address.strip_prefix("sioul:")?.split('/').next()?;
    match kind {
        "client" => Some(Feature::Clients),
        "supply" => Some(Feature::Supplies),
        "time" | "session" => Some(Feature::Time),
        "invoice" => Some(Feature::Invoices),
        "movement" | "budget" | "contract" | "external-invoice" | "filed-invoice" => Some(Feature::Budgets),
        "paper" => Some(Feature::Papers),
        "letter" => Some(Feature::Letters),
        "medicine" | "prescription" | "dose" => Some(Feature::Health),
        _ => None,
    }
}

// ---------------------------------------------------------------- where the profile is

/// Where a profile keeps what "holds data" reads: the data folder (invoices,
/// time, health, persons), the state folder (the agents' log) and Sioul's
/// lists (`Config::places`; none while they are nowhere).
#[derive(Debug, Clone)]
pub struct Profile {
    pub data: PathBuf,
    pub state: PathBuf,
    pub places: Option<crate::storage::Places>,
    /// Where the lists are is not known now (`storage::Storage::lost`): every
    /// feature whose data is there reads as held, never taken for unused.
    pub lost: bool,
}

impl Profile {
    /// The profile this process runs on. Reads nothing.
    pub fn of(config: &Config) -> Profile {
        Profile { data: crate::config::data_dir(), state: crate::config::state_dir(), places: config.places(), lost: config.storage.lost.is_some() }
    }

    fn records(&self) -> Option<&Path> {
        self.places.as_ref().map(|p| p.records.as_path())
    }
}

// ---------------------------------------------------------------- the person's keys

/// The key for `feature`: `Some(on)` once set, none before. A value that is
/// no yes or no is no key.
pub fn key(config: &Config, feature: Feature) -> Option<bool> {
    config.features.get(feature.id()).and_then(toml::Value::as_bool)
}

/// The offers already made, on any device, each with its day (`[offers]
/// <id> = <day>`, one entry each between devices), oldest first: a feature
/// that may be offered, its day read; anything else passed over.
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

/// Whether the profile holds `feature`'s data (docs/features.md, "Holds
/// data"): what the person made with it, or set for it. A file there that
/// does not read counts as data: a broken file never hides what it is a
/// feature of. Reads files: never on the window's thread.
pub fn held(feature: Feature, config: &Config, profile: &Profile) -> bool {
    // A feature's own setting, written by the person: used, even with nothing made yet.
    let set = match feature {
        // An issuer named, or the books' regime chosen.
        Feature::Invoices => !config.invoice.name.trim().is_empty() || !config.invoice.regime.trim().is_empty(),
        // A setting of the agents' own, away from its default.
        Feature::Ai => config.mcp != crate::config::McpSettings::default(),
        Feature::Letters => config.letters.inbox.as_deref().is_some_and(|inbox| !inbox.trim().is_empty()),
        // The clients' templates or their protections set (`[clients]`, the owner's review 9 of 22 December 2026).
        Feature::Clients => config.clients != crate::clients::template::Settings::default(),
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
    holds(feature, profile)
}

/// Whether a log of `sioul mcp` holds a call answered: a line naming its
/// tool, with no error.
fn logged_a_call(path: &Path) -> bool {
    crate::files::read_to_string(path).is_ok_and(|text| text.lines().filter(|line| line.contains("\"tool\":")).any(|line| serde_json::from_str::<serde_json::Value>(line).is_ok_and(|v| v["tool"].is_string() && v["error"].is_null())))
}

/// Whether a `.toml` file is in `dir`.
fn any_toml(dir: &Path) -> bool {
    crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).any(|p| p.extension().is_some_and(|x| x == "toml") && crate::files::is_file(&p))
}

/// `held`'s reading, its files read now.
fn holds(feature: Feature, profile: &Profile) -> bool {
    let records = profile.records();
    match feature {
        Feature::Clients => records.is_some_and(|r| crate::clients::Clients::load(r).map_or(true, |c| !c.list.is_empty())),
        Feature::Supplies => records.is_some_and(|r| crate::supplies::List::load(r).map_or(true, |l| !l.supplies.is_empty() || l.skipped > 0)),
        // A session typed by hand, given to a project or billed is the Time page's; one the
        // timer measured on a task alone is the base's.
        Feature::Time => crate::timelog::sessions_in(&profile.data.join("time")).iter().any(|s| s.kind == Some(crate::timelog::Kind::Typed) || !s.project.is_empty() || !s.invoice.is_empty()),
        Feature::Invoices => {
            let folder = profile.data.join("invoices");
            any_toml(&folder) || any_toml(&folder.join(crate::invoice::DRAFTS))
        }
        // Each file read only while the ones before held nothing.
        Feature::Budgets => any_toml(&profile.data.join("invoices").join(crate::invoice::filed::FOLDER)) || records.is_some_and(|r| {
            let ledger = || {
                let path = r.join(crate::budget::LEDGER);
                path.present() && crate::budget::Ledger::load_file(&path).map_or(true, |l| !(l.budgets.is_empty() && l.lines.is_empty() && l.reserves.is_empty() && l.bank_accounts.is_empty() && l.presets.is_empty() && l.covers.is_empty() && l.splits.is_empty() && l.assignments.is_empty()))
            };
            let bank = || crate::bank::Bank::load(r).map_or(true, |b| !(b.accounts.is_empty() && b.movements.is_empty()));
            let contracts = || crate::contracts::Contracts::load(r).map_or(true, |c| !c.list.is_empty());
            let own = || {
                crate::movements::Store::load(r).map_or(true, |s| {
                    !(s.links.is_empty() && s.apart.is_empty() && s.moves.is_empty() && s.holds.is_empty() && s.names.is_empty() && s.decided.is_empty() && s.fees.is_empty() && s.carried.is_empty() && s.edits.is_empty() && s.gone.is_empty() && s.imports.is_empty())
                })
            };
            ledger() || bank() || contracts() || own()
        }),
        Feature::Papers => profile.places.as_ref().is_some_and(|places| crate::papers::Wallet::load_at(places).map_or(true, |w| !w.papers.is_empty())),
        Feature::Letters => profile.places.as_ref().is_some_and(|places| crate::letters::Letters::load_at(places).map_or(true, |l| !l.list.is_empty())),
        // Its medicines and prescriptions; the nights are the frame's. A file that does not
        // read counts: a dose is never taken for absent on a guess.
        Feature::Health => {
            let path = profile.data.join("health.toml");
            path.present() && crate::health::Health::read(&path).map_or(true, |health| !health.medicines.is_empty() || !health.prescriptions.is_empty())
        }
        Feature::Ai => {
            let projects = records.is_some_and(|r| crate::projects::file_in(r).present() && crate::projects::ProjectStore::load(r).is_ok_and(|s| s.projects.iter().any(|p| p.ai)));
            let persons = crate::persons::Persons::load(&profile.data.join(crate::persons::FILE)).persons.iter().any(|p| p.agents);
            let answered = crate::files::read_dir(profile.state.join("mcp")).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).any(|p| logged_a_call(&p));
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
    /// Set on (by the person's switch).
    Set,
    /// Never set, and the profile holds its data (`Features::at` alone).
    Held,
    /// A feature on needs it.
    Needed(Feature),
    /// Never set: on, as Sioul always was (`Features::read`).
    Unset,
    /// Switched off; or, for `Features::at`, never set and unused.
    Off,
}

impl Why {
    /// As the window reads it.
    pub fn id(self) -> &'static str {
        match self {
            Why::Set => "set",
            Why::Held => "held",
            Why::Needed(_) => "needed",
            Why::Unset => "unset",
            Why::Off => "off",
        }
    }
}

/// Every optional feature's state at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Features {
    why: [Why; 9],
}

impl Features {
    /// The features as Sioul reads them: each by its key, one never set on
    /// (`Why::Unset`), then whatever a feature on needs. Reads no file: the
    /// keys alone, so that every job, view and agent's call may ask.
    pub fn read(config: &Config) -> Features {
        let mut why = [Why::Off; 9];
        for feature in Feature::ALL {
            why[feature.index()] = match key(config, feature) {
                Some(true) => Why::Set,
                Some(false) => Why::Off,
                None => Why::Unset,
            };
        }
        Features { why: with_needs(why) }
    }

    /// The features of `config` on `profile` as its data says: the key,
    /// else whether the profile holds the feature's data; reads files.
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
        Features { why: with_needs(why) }
    }

    /// Everything on, as if switched: for what must show everything.
    pub fn all_on() -> Features {
        Features { why: [Why::Set; 9] }
    }

    /// Exactly these on, as if switched, with what they need: a gate's test.
    pub fn only(on: &[Feature]) -> Features {
        let mut why = [Why::Off; 9];
        for feature in on {
            why[feature.index()] = Why::Set;
        }
        Features { why: with_needs(why) }
    }

    pub fn on(&self, feature: Feature) -> bool {
        self.why(feature) != Why::Off
    }

    pub fn why(&self, feature: Feature) -> Why {
        self.why[feature.index()]
    }

    /// Whether an id names something shown: an always-on part, a feature on,
    /// or a word no feature owns (shown as before).
    pub fn shows(&self, id: &str) -> bool {
        Feature::parse(id).is_none_or(|f| self.on(f))
    }

    /// Whether a tool of `sioul mcp` is answered: one of no feature, or of a feature on.
    pub fn answers(&self, tool: &str) -> bool {
        of_tool(tool).is_none_or(|f| self.on(f))
    }

    /// Whether an address is given to `find` and `links`: one of no feature, or of a feature on.
    pub fn gives(&self, address: &str) -> bool {
        of_address(address).is_none_or(|f| self.on(f))
    }

    /// Whether a rule about the type `kind` acts: one of no feature, or of a feature on.
    pub fn runs_type(&self, kind: &str) -> bool {
        Feature::of_type(kind).is_none_or(|f| self.on(f))
    }

    /// What the window reads (`sioul.features`, docs/features.md). It
    /// fails open: `hidden` lists what to hide (the places, New ▾ kinds, ⚙
    /// views, Settings tabs and parts of pages of each feature off), and
    /// the window hides only what is listed. Then each feature of Settings
    /// ▸ Features: its id, name, sentence, state, why, what it needs and
    /// what needs it.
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
                    "row": e.row,
                })
            })
            .collect();
        serde_json::json!({
            "hidden": { "places": hidden(|e| e.places), "kinds": hidden(|e| e.kinds), "views": hidden(|e| e.views), "sections": hidden(|e| e.sections), "parts": hidden(|e| e.parts) },
            "features": features,
        })
    }
}

/// Whether `feature` is on: one question, the keys alone.
pub fn on(config: &Config, feature: Feature) -> bool {
    Features::read(config).on(feature)
}

// ---------------------------------------------------------------- writing

/// Turns `feature` on or off, as the person's switch does (Settings ▸
/// Features, Settings ▸ AI agents' general switch, an accepted offer): its
/// key written, and the dependency's: Invoices on turns Clients on (one key
/// more, nothing else: Clients come lean), Clients off takes Invoices with
/// it when it was on. Written in place under the file's lock, its comments
/// kept. Returns every key it wrote, with its value, for the status line
/// and Undo (`said`, `restore`).
///
/// Health off is never refused, even while a medicine reminds (the owner's decision
/// 1 of 22 December 2026: the person's word wins; `said` tells that its
/// doses will no longer be reminded). No file of the feature is touched,
/// moved or unshared.
pub fn set(config_path: &Path, feature: Feature, on: bool) -> Result<Vec<(Feature, bool)>, String> {
    let config = if config_path.present() { Config::load(config_path)? } else { Config::default() };
    set_with(config_path, feature, on, &Profile::of(&config))
}

/// `set`, the profile's data read from `profile`: each feature that may be
/// offered and goes off has how much data it holds then noted
/// (`[offers] <id>-held`, `held_at_off`), so that it is offered only once
/// more comes while it is off, never for what was there when the person
/// switched it off (review 16 R16-3).
pub fn set_with(config_path: &Path, feature: Feature, on: bool, profile: &Profile) -> Result<Vec<(Feature, bool)>, String> {
    crate::filelock::with_lock(config_path, || {
        let mut keys = vec![(feature, on)];
        if on {
            keys.extend(feature.entry().needs.iter().map(|need| (*need, true)));
        } else {
            let config = if config_path.present() { Config::load(config_path)? } else { Config::default() };
            let now = Features::read(&config);
            keys.extend(feature.needed_by().into_iter().filter(|by| now.on(*by)).map(|by| (by, false)));
        }
        let written: Vec<(Feature, Option<bool>)> = keys.iter().map(|(f, on)| (*f, Some(*on))).collect();
        restore(config_path, &written)?;
        let held: Vec<(Feature, usize)> = keys.iter().filter(|(f, on)| !on && f.entry().offered).filter_map(|(f, _)| Some((*f, amount(*f, profile)?))).collect();
        if !held.is_empty() {
            let mut doc = crate::config::read_document(config_path)?;
            if !doc.get("offers").is_some_and(Item::is_table_like) {
                doc["offers"] = Item::Table(Table::new());
            }
            let table = doc["offers"].as_table_like_mut().ok_or_else(|| format!("{}: offers is not a table", config_path.display()))?;
            for (f, n) in held {
                table.insert(&held_key(f), value(i64::try_from(n).unwrap_or(i64::MAX)));
            }
            crate::config::write_document(config_path, &doc)?;
        }
        Ok(keys)
    })
}

/// The `[offers]` key that keeps how much data `feature` held when it went off.
fn held_key(feature: Feature) -> String {
    format!("{}-held", feature.id())
}

/// How much data `feature` held when it was last switched off (`set_with`); none noted: none.
pub fn held_at_off(config: &Config, feature: Feature) -> Option<usize> {
    config.offers.get(&held_key(feature)).and_then(toml::Value::as_integer).and_then(|n| usize::try_from(n).ok())
}

/// How much data of `feature` the profile holds now, counted as `holds`
/// reads it; none when a file does not read (then nothing is offered on it).
/// Only the features that may be offered are counted.
pub fn amount(feature: Feature, profile: &Profile) -> Option<usize> {
    let records = profile.records();
    match feature {
        Feature::Clients => records.map_or(Some(0), |r| crate::clients::Clients::load(r).ok().map(|c| c.list.len())),
        Feature::Time => Some(crate::timelog::sessions_in(&profile.data.join("time")).iter().filter(|s| s.kind == Some(crate::timelog::Kind::Typed) || !s.project.is_empty() || !s.invoice.is_empty()).count()),
        Feature::Invoices => {
            let folder = profile.data.join("invoices");
            let count = |dir: &Path| crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml") && crate::files::is_file(p)).count();
            Some(count(&folder) + count(&folder.join(crate::invoice::DRAFTS)))
        }
        Feature::Budgets => records.map_or(Some(0), |r| {
            let path = r.join(crate::budget::LEDGER);
            let ledger = if path.present() { crate::budget::Ledger::load_file(&path).ok().map(|l| l.budgets.len() + l.lines.len() + l.reserves.len() + l.bank_accounts.len() + l.presets.len() + l.covers.len() + l.splits.len() + l.assignments.len())? } else { 0 };
            let bank = crate::bank::Bank::load(r).ok().map(|b| b.accounts.len() + b.movements.len())?;
            let contracts = crate::contracts::Contracts::load(r).ok().map(|c| c.list.len())?;
            let own = crate::movements::Store::load(r).ok().map(|s| s.links.len() + s.apart.len() + s.moves.len() + s.holds.len() + s.names.len() + s.decided.len() + s.fees.len() + s.carried.len() + s.edits.len() + s.gone.len() + s.imports.len())?;
            Some(ledger + bank + contracts + own)
        }),
        Feature::Papers => profile.places.as_ref().map_or(Some(0), |places| crate::papers::Wallet::load_at(places).ok().map(|w| w.papers.len())),
        Feature::Supplies | Feature::Letters | Feature::Health | Feature::Ai => None,
    }
}

/// The keys as they are before `set` writes `keys`, for its Undo: each key's
/// value, none where there was none.
pub fn before(config: &Config, keys: &[(Feature, bool)]) -> Vec<(Feature, Option<bool>)> {
    keys.iter().map(|(f, _)| (*f, key(config, *f))).collect()
}

/// Undo of `set`: each key put back as it was (`Some`), or taken out when
/// there was none (`None`). Under the file's lock, its comments kept; the
/// table stays, even empty.
pub fn restore(config_path: &Path, keys: &[(Feature, Option<bool>)]) -> Result<(), String> {
    crate::filelock::with_lock(config_path, || {
        let mut doc = crate::config::read_document(config_path)?;
        if !doc.get("features").is_some_and(Item::is_table_like) {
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

/// How long after an offer the next may come: a week (the owner's decision 8 of 22
/// December 2026: at most one a week).
pub const OFFER_GAP_DAYS: i32 = 7;

/// The offer to show now, if one is due (the owner's decision 8 of 22 December
/// 2026: a calm card, once per feature, at most one a week, passed over
/// without consequence; never a task nor a count): a feature that may be
/// offered, switched off, whose data the profile holds again (a movement an
/// agent or another device added while Budgets was off), never offered
/// before on any device, the last offer of any feature a week old at least.
/// Reads the files of the features switched off alone: off the window's thread.
pub fn offer_due(config: &Config, profile: &Profile, today: jiff::civil::Date) -> Option<Feature> {
    let made = offers_made(config);
    if made.last().is_some_and(|(_, day)| (today - *day).get_days() < OFFER_GAP_DAYS && *day <= today) {
        return None;
    }
    // Only when more data came while it was off than it held when switched off (`held_at_off`):
    // never for what was there at the switch, nor in the run of the switch (review 16 R16-3).
    Feature::ALL.into_iter().find(|f| {
        f.entry().offered && key(config, *f) == Some(false) && !made.iter().any(|(m, _)| m == f) && held_at_off(config, *f).is_some_and(|before| amount(*f, profile).is_some_and(|now| now > before))
    })
}

/// Records that `feature` was offered on `day`, so that no device offers it
/// again: `[offers] <id> = <day>`, one entry each between devices. Only a
/// feature that may be offered; one offered already keeps its first day.
pub fn offer(config_path: &Path, feature: Feature, day: jiff::civil::Date) -> Result<(), String> {
    if !feature.entry().offered {
        return Err(format!("{}: never offered", feature.id()));
    }
    crate::filelock::with_lock(config_path, || {
        let mut doc = crate::config::read_document(config_path)?;
        if !doc.get("offers").is_some_and(Item::is_table_like) {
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
    if feature == Feature::Health && !on {
        return tr.text("feature-health-off", None);
    }
    let mut args = crate::i18n::args();
    args.set("name", feature.name(tr));
    tr.text(if on { "feature-on" } else { "feature-off" }, Some(&args))
}

/// What switching `feature` to `on` says, with the features it brings or
/// takes along as `config` (as written) holds them: the one sentence the
/// window and an agent's answer both say, Health's included (review 16 R16-1:
/// an agent's switch said only the key).
pub fn said_switched(tr: &Translator, config: &Config, feature: Feature, on: bool) -> String {
    let mut keys = vec![(feature, on)];
    keys.extend(feature.entry().needs.iter().filter(|_| on).map(|n| (*n, true)));
    keys.extend(feature.needed_by().into_iter().filter(|by| !on && key(config, *by) == Some(false)).map(|by| (by, false)));
    said(tr, &keys)
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
