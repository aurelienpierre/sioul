// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Settings ▸ AI agents (docs/mcp.md, "What reaches agents"): the one page
//! where the person says what an AI agent connected with `sioul mcp`
//! reaches. Every layer reads it from here: the window's rows
//! (`settings::for_view`, its section "ai"), the agents' server (the tools it
//! offers, what it masks, what it tells an agent at the handshake), and the
//! consent (`consent::Consent::follow`).
//!
//! The page says every permission in words (`settings::agents_rows`,
//! `AgentsTab.qml`), in its order:
//! 1. the general switch, AI agents on or off (`general_switch`: the optional
//!    features' `Feature::Ai`, its row here and nowhere else);
//! 2. each type of thing (`TYPES`), under the reach it has (`Reach`): read and
//!    changed, read only, or kept from agents; the calls and the person's own
//!    health among them;
//! 3. whose things: the projects, the people of the household and the clients,
//!    each open or kept from agents, with the things in no project;
//! 4. the special permissions, where the person is among them, and the
//!    protections (`Protection`), each a switch said in calm words.
//!
//! **The owner's five rules of 15 December 2026** (docs/mcp.md, "The five
//! rules"): (1) agents read and write every field of every type, health and
//! money included, once the person opened it; (2) agents may configure all of
//! Sioul, and on a populated profile a setting of a type needs that type's
//! row (`type_of_setting`); (3) what agents reach is said here and set by the
//! person alone, a project's switch AND a type's row (a type off is off in
//! every project); (4) turning rules on, automatic replies and unsubscribing
//! are special permissions, each closed until opened; (5) **default access
//! is conservative**: on a new profile every type, things in no project and
//! each new project are kept until the person opens them
//! (`McpSettings::open_unsaid`, false unsaid; a profile from before that day
//! has it true, so that nothing it reached was closed by the update).
//!
//! The protections, each closed until opened: one-time codes and passwords
//! masked; account, card and social security numbers and sign-in links
//! masked; a message in the trash never deleted for good; the calls apart
//! from the texts; the person's own health; turning rules on; automatic
//! replies; unsubscribing from lists.
//!
//! **Fixed**, whatever the page says, since both reach other people: nothing
//! sends mail but what the person opened as a special permission (an
//! automatic reply, an unsubscription), and nothing writes a meeting with
//! others. **Agents never change their own access**: no tool writes
//! `[mcp]`, a project's or a person's switch, nor a client's mark
//! (`edit_config` refuses `mcp.*`; the field tables read those switches
//! only), and a project an agent makes takes the profile's default.
//!
//! **Stored** in `[mcp]` of config.toml, shared with the settings: `reach`
//! (a table, one key per type set), `show_codes`, `show_numbers`,
//! `purge_trash`, `calls`; the projects' switches in the projects' file, the
//! persons' in theirs, a client's mark in its record, as before. An older
//! Sioul passes these keys over and keeps to its own: its fixed masks, its
//! texts' and spam filter's switches (`[mcp] texts`, `[mcp] spam`), which the
//! page writes beside the texts' and the spam filter's rows so that an older
//! Sioul is never looser than the page (`legacy_key`), and its calls, which
//! follow its texts' switch.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::config::{Config, McpSettings};
use crate::links::Kind;
use crate::mask::Mask;
use std::path::{Path, PathBuf};

/// How far agents reach a type of thing: a row of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reach {
    /// Kept from agents: neither listed, nor read, nor written.
    Off,
    /// Read: listed, searched, read whole.
    Read,
    /// Read and written, through Sioul's own paths, each change said in the window with Undo.
    Write,
}

impl Reach {
    /// The three, in the page's order.
    pub const ALL: [Reach; 3] = [Reach::Off, Reach::Read, Reach::Write];

    /// Its word in `[mcp.reach]` and in the page's grid: "off", "read", "write".
    pub fn id(self) -> &'static str {
        match self {
            Reach::Off => "off",
            Reach::Read => "read",
            Reach::Write => "write",
        }
    }

    /// The reach of this word; none for another.
    pub fn parse(word: &str) -> Option<Reach> {
        Reach::ALL.into_iter().find(|r| r.id() == word.trim())
    }

    pub fn reads(self) -> bool {
        self != Reach::Off
    }

    pub fn writes(self) -> bool {
        self == Reach::Write
    }
}

/// A type of thing, as the page has a row for it.
#[derive(Debug)]
pub struct Type {
    /// Its id, which never changes: its key in `[mcp.reach]`, its words
    /// (`set-ai-type-<id>`), its name for the agents' tools (`mcp::reach` of sioul-cli).
    pub id: &'static str,
    /// The kinds of thing it holds, by their addresses (`links::kind_of`):
    /// what the consent keeps while it is off (`Access::kept_kinds`). None
    /// where no address names it alone (time, rules, settings…): its tools alone are closed.
    pub kinds: &'static [Kind],
    /// Whether an agent can write anything of it (every type now: the phone's
    /// messages by the Porch's marks on them, their words never).
    pub writable: bool,
}

/// Every type of thing, in the page's order: mail and what the day holds
/// first, then money and papers, then the phone, then Sioul's own workings.
pub const TYPES: [Type; 22] = [
    Type { id: "mail", kinds: &[Kind::Mail, Kind::Draft], writable: true },
    Type { id: "tasks", kinds: &[Kind::Task], writable: true },
    Type { id: "agenda", kinds: &[Kind::Event], writable: true },
    Type { id: "contacts", kinds: &[Kind::Contact], writable: true },
    Type { id: "people", kinds: &[Kind::Person], writable: true },
    Type { id: "projects", kinds: &[Kind::Project], writable: true },
    Type { id: "notes", kinds: &[Kind::Note], writable: true },
    Type { id: "bookmarks", kinds: &[Kind::Bookmark], writable: true },
    Type { id: "sites", kinds: &[Kind::Site], writable: true },
    Type { id: "time", kinds: &[], writable: true },
    Type { id: "money", kinds: &[Kind::Budget, Kind::Movement], writable: true },
    Type { id: "invoices", kinds: &[Kind::Invoice], writable: true },
    Type { id: "clients", kinds: &[Kind::Client], writable: true },
    Type { id: "papers", kinds: &[Kind::Paper], writable: true },
    Type { id: "letters", kinds: &[Kind::Letter], writable: true },
    Type { id: "contracts", kinds: &[Kind::Contract], writable: true },
    Type { id: "supplies", kinds: &[Kind::Supply], writable: true },
    Type { id: "texts", kinds: &[Kind::Text], writable: true },
    Type { id: "phone", kinds: &[], writable: true },
    Type { id: "rules", kinds: &[], writable: true },
    Type { id: "settings", kinds: &[], writable: true },
    Type { id: "spam", kinds: &[], writable: true },
];

/// The type of this id.
pub fn type_of(id: &str) -> Option<&'static Type> {
    TYPES.iter().find(|t| t.id == id)
}

/// The type a kind of thing belongs to, if one holds it alone.
pub fn type_of_kind(kind: Kind) -> Option<&'static Type> {
    TYPES.iter().find(|t| t.kinds.contains(&kind))
}

/// The type a setting of config.toml belongs to, by its section (the first
/// part of its key, as `edit_config` names it: `account[].host`,
/// `invoice.rate`): the row an agent's change of it needs read and written on
/// a populated profile (rule 2 of 15 December 2026, `config::populated`).
/// None for Sioul's own workings (looks, hours, notices, the sharing but for
/// what it carries…),
/// which the settings row alone opens.
pub fn type_of_setting(key: &str) -> Option<&'static str> {
    let section = key.trim().split(['.', '[']).next().unwrap_or_default();
    let id = match section {
        "account" | "accounts" | "accounts_off" | "mail" | "known_senders" | "blocked_senders" | "porch" | "filed_words" => "mail",
        "spam" => "spam",
        "tasks" | "planning" | "routines" | "travel" => "tasks",
        "agenda" | "office_hours" | "time_off" | "vacations" => "agenda",
        "contacts" => "contacts",
        // The notes folder's place, written `case_store` in the file (`Config::notes_root`): what
        // the notes' tools, a draft's files and the sharing reach (a hardening of 27 December 2026).
        // « In writing »: which note and which folder of them it uses (docs/written-kit.md).
        "notes_root" | "notes_folder" | "case_store" | "written" => "notes",
        // Which folders of the notes never travel, and the projects' older switch of the sharing.
        "share_never" => "notes",
        "share_projects" => "projects",
        "invoice" => "invoices",
        "clients" => "clients",
        "letters" => "letters",
        "papers" => "papers",
        "supplies" => "supplies",
        "site" | "sites" | "site_order" => "sites",
        "presets" => "rules",
        "calls" => "phone",
        _ => return None,
    };
    Some(id)
}

/// The older switch an older Sioul reads for a type (`[mcp] texts`, `[mcp]
/// spam`): on only while the type is read and written, so that an older
/// Sioul, which knows on or off alone, is never looser than the page.
pub fn legacy_key(id: &str) -> Option<&'static str> {
    match id {
        "texts" => Some("mcp.texts"),
        "spam" => Some("mcp.spam"),
        _ => None,
    }
}

fn legacy(mcp: &McpSettings, id: &str) -> Option<bool> {
    match id {
        "texts" => Some(mcp.texts),
        "spam" => mcp.spam,
        _ => None,
    }
}

/// Whether what the person has not set opens to agents (`[mcp]
/// open_unsaid`): false on a new profile (rule 5 of 15 December 2026), true
/// on one from before. The one default every unsaid switch follows: a type's
/// row, things in no project, a new project, and the person's own health's
/// switch once Sioul has it (branch health-open: unsaid, it reads this).
pub fn opens_unsaid(mcp: &McpSettings) -> bool {
    mcp.open_unsaid
}

/// Whether the person is still to be told, once, that this profile keeps the
/// access agents had before 15 December 2026 (`opens_unsaid`, written by
/// `config::migrate_agents_defaults`): open, never answered (`[mcp]
/// earlier_said`), AI agents on. The Porch's card says it (`AgentsKept.qml`).
pub fn earlier_to_say(config: &Config) -> bool {
    opens_unsaid(&config.mcp) && !config.mcp.earlier_said && general_switch(config) != Some(false)
}

/// How far agents reach type `id`, as `[mcp]` says it: the person's word in
/// `[mcp.reach]`, else what is unsaid says (`opens_unsaid`: kept on a new
/// profile, read and written on one from before). The texts and the spam
/// filter keep their older switch too (`legacy_key`), which the page writes
/// beside its row: when the two disagree, an older Sioul (or a hand) changed
/// the switch since, and the switch wins, on read and written, off kept. A
/// type with nothing to write is read at most.
pub fn reach_in(mcp: &McpSettings, id: &str) -> Reach {
    let as_switch = |on: bool| if on { Reach::Write } else { Reach::Off };
    let reach = match (mcp.reach.get(id).copied(), legacy(mcp, id)) {
        (Some(set), Some(on)) if set.writes() != on => as_switch(on),
        (Some(set), _) => set,
        (None, Some(on)) => as_switch(on),
        (None, None) => as_switch(opens_unsaid(mcp)),
    };
    match type_of(id) {
        Some(t) if !t.writable && reach == Reach::Write => Reach::Read,
        _ => reach,
    }
}

/// A protection of the page: a switch of its own, said in calm words, each
/// one in the person's own list (the owner's plan of 14 December 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Protection {
    /// One-time codes and passwords: masked unless opened (`[mcp] show_codes`).
    Codes,
    /// Account, card and social security numbers and sign-in links: masked unless opened (`[mcp] show_numbers`).
    Numbers,
    /// Deleting for good a message already in the trash: closed unless opened (`[mcp] purge_trash`).
    /// The gate the mail's actions ask before a deletion for good (`Access::opens`).
    PurgeTrash,
    /// The calls of the person's phones, apart from the texts (`[mcp] calls`; unsaid, as the texts).
    /// The gate the calls' tools ask (`Access::opens`, `consent::Consent::calls`).
    Calls,
    /// The person's own health. Its switch is the persons' store's (`[me]
    /// health_to_agents`, branch health-open), which this Sioul does not
    /// have yet: here it stays kept from agents
    /// (`consent::Consent::keep_errands`), as before. Unsaid, it follows
    /// `opens_unsaid`: closed on a new profile (the owner's answer of 15
    /// December 2026), open on a profile from before.
    OwnHealth,
    /// Turning a rule on, Sioul's own or the agent's, when the person asks
    /// (`[mcp] rules_on`, rule 4 of 15 December 2026): closed unless opened.
    RulesOn,
    /// Turning on a rule that answers mail by itself, an automatic reply,
    /// with `RulesOn` (`[mcp] autoreplies`): closed unless opened.
    Autoreplies,
    /// Unsubscribing the person from a mailing list, when the person asks
    /// (`[mcp] unsubscribe`): closed unless opened. Sending the unsubscription
    /// is the window's act, as a message's other changes are.
    Unsubscribe,
    /// Setting a reminder that rings (« Sonner ») on an event or a task, when
    /// the person asks (`[mcp] ring`; the reminders model, question 5):
    /// closed unless opened. A reminder that only tells needs none.
    Ring,
    /// Changing who sees an availability and the calendars kept for it (its
    /// shares and mirrors), when the person asks (`[mcp]
    /// share_availability`, the owner's decision of 23 December 2026):
    /// closed unless opened. Reading them needs nothing.
    ShareAvailability,
}

impl Protection {
    /// The ten, in the page's order: the protections, then the special permissions.
    pub const ALL: [Protection; 10] = [Protection::Codes, Protection::Numbers, Protection::PurgeTrash, Protection::Calls, Protection::OwnHealth, Protection::RulesOn, Protection::Autoreplies, Protection::Unsubscribe, Protection::Ring, Protection::ShareAvailability];

    /// Its id, for its words (`set-ai-<id>`, `set-ai-<id>-help`).
    pub fn id(self) -> &'static str {
        match self {
            Protection::Codes => "codes",
            Protection::Numbers => "numbers",
            Protection::PurgeTrash => "purge-trash",
            Protection::Calls => "calls",
            Protection::OwnHealth => "own-health",
            Protection::RulesOn => "rules-on",
            Protection::Autoreplies => "autoreplies",
            Protection::Unsubscribe => "unsubscribe",
            Protection::Ring => "ring",
            Protection::ShareAvailability => "share-availability",
        }
    }

    /// Its key, as the page's row saves it (`settings::apply`).
    pub fn key(self) -> &'static str {
        match self {
            Protection::Codes => "mcp.show_codes",
            Protection::Numbers => "mcp.show_numbers",
            Protection::PurgeTrash => "mcp.purge_trash",
            Protection::Calls => "mcp.calls",
            Protection::OwnHealth => OWN_HEALTH_KEY,
            Protection::RulesOn => "mcp.rules_on",
            Protection::Autoreplies => "mcp.autoreplies",
            Protection::Unsubscribe => "mcp.unsubscribe",
            Protection::Ring => "mcp.ring",
            Protection::ShareAvailability => "mcp.share_availability",
        }
    }
}

/// The general switch's key (`features.ai`, the optional features' own,
/// written by `features::set` alone).
pub const GENERAL_KEY: &str = "features.ai";

/// Where the person is now, its switch's key on the page (`Access::whereabouts`).
pub const WHEREABOUTS_KEY: &str = "mcp.whereabouts";

/// Your own health's switch's key on the page, written into the persons'
/// store (`[me] health_to_agents`, `persons::set_own_health_by_hand`), never
/// into config.toml: no agent's tool reaches it (`fields::ACCESS_SWITCHES`).
pub const OWN_HEALTH_KEY: &str = "agents.own_health";

/// The general switch, AI agents on or off, as the page shows it: the
/// optional features' `Feature::Ai` (docs/features.md), on until the person
/// turns it off (the owner's decision 3 of 22 December 2026: agents on for a new
/// person, turning them off an explained option). Its row is the first of
/// Settings ▸ AI agents, never one of Settings ▸ Features. Reads the keys alone.
pub fn general_switch(config: &Config) -> Option<bool> {
    Some(crate::features::on(config, crate::features::Feature::Ai))
}

/// Where each MCP client's given name is kept with when it last connected
/// (the owner's decision B9b of 22 December 2026): `state/mcp/clients.json`,
/// this computer's alone, never shared. A name is what the client says of
/// itself (`clientInfo.name`): any program may give any name, so it is said,
/// never trusted, and no switch hangs on it.
pub fn clients_path(state: &Path) -> PathBuf {
    state.join("mcp").join("clients.json")
}

/// The clients that connected here, each with its last connection (Unix
/// seconds), the latest first; none read: none.
pub fn clients_seen(path: &Path) -> Vec<(String, i64)> {
    let map: std::collections::BTreeMap<String, i64> = crate::files::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let mut seen: Vec<(String, i64)> = map.into_iter().collect();
    seen.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    seen
}

/// Notes that the client `name` connected at `at` (`sioul mcp`'s handshake):
/// written beside and renamed, never torn; at most `CLIENTS_KEPT` names, the
/// oldest forgotten. A name not given is kept as "".
pub fn note_client(path: &Path, name: &str, at: i64) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    // Under the file's lock: two `sioul mcp` started at once (a desktop client starts its
    // servers together) never lose one name (review 17 R17-8).
    crate::filelock::with_lock(path, || note_client_locked(path, name, at))
}

fn note_client_locked(path: &Path, name: &str, at: i64) -> Result<(), String> {
    let mut seen = clients_seen(path);
    seen.retain(|(n, _)| n != name);
    seen.insert(0, (name.to_string(), at));
    seen.truncate(CLIENTS_KEPT);
    let map: std::collections::BTreeMap<String, i64> = seen.into_iter().collect();
    let text = serde_json::to_vec(&map).map_err(|e| e.to_string())?;
    let fresh = path.with_extension(format!("json.{}", std::process::id()));
    crate::files::write(&fresh, text).and_then(|()| crate::files::rename(&fresh, path)).map_err(|e| {
        let _ = crate::files::remove_file(&fresh);
        format!("{}: {e}", path.display())
    })
}

/// How many clients' names are kept and said.
pub const CLIENTS_KEPT: usize = 6;

/// The clients that connected, in words for Settings ▸ AI agents' first row:
/// "Claude Code, 2026-12-23 10:42 · Claude Desktop, 2026-12-20 08:15"; "" for none.
pub fn clients_said(tr: &crate::i18n::Translator, seen: &[(String, i64)], zone: &jiff::tz::TimeZone) -> String {
    if seen.is_empty() {
        return String::new();
    }
    let list: Vec<String> = seen
        .iter()
        .map(|(name, at)| {
            let name = if name.trim().is_empty() { tr.text("set-ai-client-unnamed", None) } else { name.clone() };
            let when = jiff::Timestamp::from_second(*at).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            format!("{name}, {when}")
        })
        .collect();
    let mut args = crate::i18n::args();
    args.set("clients", list.join(" · "));
    tr.text("set-ai-general-clients", Some(&args))
}

/// What a program starts to reach this Sioul: `sioul mcp`, where this
/// computer has it, from the environment `env` gives and this program's own
/// path (`exe`): the Flatpak through `flatpak run`, an AppImage itself (it
/// hands `mcp` over to the `sioul` inside it: `sioul-app`'s
/// `remind_handover`), else the `sioul` beside this program, by its name
/// alone when that is the one the PATH finds, or when none is beside.
pub fn connection(env: &dyn Fn(&str) -> Option<std::ffi::OsString>, exe: Option<&Path>) -> Vec<String> {
    let given = |name: &str| env(name).and_then(|v| v.into_string().ok()).filter(|v| !v.trim().is_empty());
    let mcp = "mcp".to_string();
    // An application id is letters, digits, dots, `-` and `_`, as Flatpak has them.
    if let Some(id) = given("FLATPAK_ID").filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))) {
        return vec!["flatpak".into(), "run".into(), "--command=sioul".into(), id, mcp];
    }
    if let Some(image) = given("APPIMAGE") {
        return vec![image, mcp];
    }
    let name = format!("sioul{}", std::env::consts::EXE_SUFFIX);
    let there = |path: PathBuf| crate::files::metadata(&path).is_ok_and(|m| m.present_file()).then_some(path);
    let found = env("PATH").and_then(|paths| std::env::split_paths(&paths).find_map(|dir| there(dir.join(&name))));
    let same = |a: &Path, b: &Path| a == b || crate::files::canonicalize(a).ok().zip(crate::files::canonicalize(b).ok()).is_some_and(|(a, b)| a == b);
    let beside = exe.and_then(Path::parent).and_then(|dir| there(dir.join(&name))).filter(|beside| !found.is_some_and(|found| same(beside, &found)));
    vec![beside.map_or_else(|| "sioul".to_string(), |beside| beside.to_string_lossy().into_owned()), mcp]
}

/// The command that connects Claude Code to it, for every folder, to be
/// pasted in a terminal: a word that holds more than plain characters quoted
/// as the system's shells read it.
pub fn claude_code_command(connection: &[String]) -> String {
    let plain = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | '=' | ':') || (cfg!(windows) && c == '\\'));
    let quoted = |word: &String| match plain(word) {
        true => word.clone(),
        false if cfg!(windows) => format!("\"{word}\""),
        false => format!("'{}'", word.replace('\'', "'\\''")),
    };
    format!("claude mcp add --scope user sioul -- {}", connection.iter().map(quoted).collect::<Vec<_>>().join(" "))
}

/// The entry of a program that keeps its servers in a JSON file (Claude
/// Desktop's `claude_desktop_config.json`, and others in its form): a whole
/// file for one that holds none.
pub fn json_entry(connection: &[String]) -> String {
    let (command, args) = connection.split_first().map_or(("sioul", &[][..]), |(command, args)| (command.as_str(), args));
    let text = |value: &str| serde_json::to_string(value).unwrap_or_default();
    format!("{{\n  \"mcpServers\": {{\n    \"sioul\": {{ \"command\": {}, \"args\": [{}] }}\n  }}\n}}", text(command), args.iter().map(|arg| text(arg)).collect::<Vec<_>>().join(", "))
}

/// Your own health's switch, as the page shows it (the owner's decision of
/// 12 December 2026): as set in the persons' store (`[me]
/// health_to_agents`), else as "What you have not set yet" says
/// (`opens_unsaid`: open on a profile from before 15 December 2026, closed
/// on a new one); a store that does not read, or was lost, reads closed
/// (`persons::own_health_open_in`). Reads the persons' store: never on the
/// window's thread.
pub fn own_health_switch(config: &Config) -> Option<bool> {
    Some(crate::persons::own_health_open_in(&crate::persons::Persons::default_path(), opens_unsaid(&config.mcp)))
}

/// What reaches agents now, as the page says it: every layer asks here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// The general switch: off, nothing reaches agents.
    pub on: bool,
    /// Each type's reach, in `TYPES`' order.
    reach: Vec<(&'static str, Reach)>,
    /// One-time codes and passwords given.
    pub codes: bool,
    /// Numbers and sign-in links given whole.
    pub numbers: bool,
    /// A message in the trash may be deleted for good.
    pub purge_trash: bool,
    /// The calls of the person's phones.
    pub calls: bool,
    /// The person's own health.
    pub own_health: bool,
    /// Rules may be turned on.
    pub rules_on: bool,
    /// Automatic replies may be turned on (with `rules_on`).
    pub autoreplies: bool,
    /// The person may be unsubscribed from a list.
    pub unsubscribe: bool,
    /// A reminder that rings may be set.
    pub ring: bool,
    /// An availability's shares and mirrors may be changed.
    pub share_availability: bool,
    /// Where the person is now, and what recognises their places (`[mcp]
    /// whereabouts`): closed until the person opens it.
    pub whereabouts: bool,
}

impl Access {
    /// The page as the configuration says it now, with the switches other
    /// stores keep (`general_switch`, `own_health_switch`).
    pub fn of(config: &Config) -> Access {
        Access::in_settings(&config.mcp, general_switch(config), own_health_switch(config))
    }

    /// The page from `[mcp]`, the general switch (none: on) and your own
    /// health's (none: kept).
    pub fn in_settings(mcp: &McpSettings, general: Option<bool>, own_health: Option<bool>) -> Access {
        let reach = TYPES.iter().map(|t| (t.id, reach_in(mcp, t.id))).collect();
        Access {
            on: general.unwrap_or(true),
            reach,
            codes: mcp.show_codes,
            numbers: mcp.show_numbers,
            purge_trash: mcp.purge_trash,
            calls: mcp.calls.unwrap_or_else(|| reach_in(mcp, "texts").reads()),
            own_health: own_health.unwrap_or(false),
            rules_on: mcp.rules_on,
            autoreplies: mcp.autoreplies,
            unsubscribe: mcp.unsubscribe,
            ring: mcp.ring,
            share_availability: mcp.share_availability,
            whereabouts: general.unwrap_or(true) && mcp.whereabouts.unwrap_or(false),
        }
    }

    /// How far agents reach type `id` now: off while AI agents are off, and
    /// for a type this Sioul does not know (the agents' tools name known
    /// ones only, which their own test holds).
    pub fn reach(&self, id: &str) -> Reach {
        if !self.on {
            return Reach::Off;
        }
        self.reach.iter().find(|(t, _)| *t == id).map_or(Reach::Off, |(_, r)| *r)
    }

    /// How far agents reach a thing of this kind, by its address's kind: its
    /// type's reach; a kind no type holds alone (a web page, a file), as AI
    /// agents are, on or off.
    pub fn reach_of_kind(&self, kind: Kind) -> Reach {
        match type_of_kind(kind) {
            Some(t) => self.reach(t.id),
            None if self.on => Reach::Write,
            None => Reach::Off,
        }
    }

    /// Whether a protection is open now: the gate each tool asks before it
    /// gives or does what the protection keeps (codes, numbers, a deletion
    /// for good from the trash, calls, your own health).
    pub fn opens(&self, protection: Protection) -> bool {
        self.on
            && match protection {
                Protection::Codes => self.codes,
                Protection::Numbers => self.numbers,
                Protection::PurgeTrash => self.purge_trash,
                Protection::Calls => self.calls,
                Protection::OwnHealth => self.own_health,
                Protection::RulesOn => self.rules_on,
                // An automatic reply is a rule turned on: both switches.
                Protection::Autoreplies => self.rules_on && self.autoreplies,
                Protection::Unsubscribe => self.unsubscribe,
                Protection::Ring => self.ring,
                Protection::ShareAvailability => self.share_availability,
            }
    }

    /// What is masked in every answer to an agent now (`mask::message_as`).
    pub fn mask(&self) -> Mask {
        Mask { codes: !self.opens(Protection::Codes), numbers: !self.opens(Protection::Numbers) }
    }

    /// The kinds of thing kept from agents now by their type's row
    /// (`consent::Consent::follow`): every kind of each type that is off.
    pub fn kept_kinds(&self) -> Vec<Kind> {
        TYPES.iter().filter(|t| !self.reach(t.id).reads()).flat_map(|t| t.kinds.iter().copied()).collect()
    }

    /// The types read but not written now, and those kept, by id, in the
    /// page's order: what the agents' server tells an agent at the handshake.
    pub fn read_only_and_off(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let read = TYPES.iter().filter(|t| t.writable && self.reach(t.id) == Reach::Read).map(|t| t.id).collect();
        let off = TYPES.iter().filter(|t| self.reach(t.id) == Reach::Off).map(|t| t.id).collect();
        (read, off)
    }
}

/// What `[mcp]` masks for agents, the general switch aside (`Access::mask`).
pub fn mask_of(mcp: &McpSettings) -> Mask {
    Mask { codes: !mcp.show_codes, numbers: !mcp.show_numbers }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a program starts to reach Sioul, as each package has it, and the
    /// two forms the page gives of it.
    #[test]
    fn a_program_is_told_the_command_this_computer_has() {
        let dir = std::env::temp_dir().join(format!("sioul-agents-connection-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (bin, other) = (dir.join("my bin"), dir.join("other"));
        for at in [&bin, &other] {
            std::fs::create_dir_all(at).unwrap();
        }
        let name = format!("sioul{}", std::env::consts::EXE_SUFFIX);
        let asked = |vars: &[(&str, &Path)], exe: Option<&Path>| connection(&|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_os_str().to_owned()), exe);
        let exe = bin.join("sioul-app");
        assert_eq!(asked(&[], Some(&exe)), ["sioul", "mcp"], "none beside: by its name");
        std::fs::write(bin.join(&name), "").unwrap();
        let beside = bin.join(&name).to_str().unwrap().to_string();
        assert_eq!(asked(&[("PATH", &other)], Some(&exe)), [beside.clone(), "mcp".into()], "beside, not on the PATH: its whole path");
        assert_eq!(asked(&[("PATH", &bin)], Some(&exe)), ["sioul", "mcp"]);
        std::fs::write(other.join(&name), "").unwrap();
        assert_eq!(asked(&[("PATH", &other)], Some(&exe))[0], beside, "another Sioul on the PATH is not this one");
        let flatpak = asked(&[("FLATPAK_ID", Path::new("org.example.Sioul"))], Some(&exe));
        assert_eq!(claude_code_command(&flatpak), "claude mcp add --scope user sioul -- flatpak run --command=sioul org.example.Sioul mcp");
        assert_eq!(asked(&[("FLATPAK_ID", Path::new("x; rm")), ("PATH", &bin)], Some(&exe))[0], "sioul", "an id Flatpak would refuse is none");
        assert_eq!(asked(&[("APPIMAGE", Path::new("/home/u/Sioul.AppImage"))], None), ["/home/u/Sioul.AppImage", "mcp"]);
        let command = claude_code_command(&["/o'pt/my bin/sioul".to_string(), "mcp".to_string()]);
        if cfg!(windows) {
            assert_eq!(command, "claude mcp add --scope user sioul -- \"/o'pt/my bin/sioul\" mcp");
        } else {
            assert_eq!(command, "claude mcp add --scope user sioul -- '/o'\\''pt/my bin/sioul' mcp");
        }
        let entry: serde_json::Value = serde_json::from_str(&json_entry(&["C:\\Programs\\sioul.exe".to_string(), "mcp".to_string()])).unwrap();
        assert_eq!((entry["mcpServers"]["sioul"]["command"].as_str(), entry["mcpServers"]["sioul"]["args"][0].as_str()), (Some("C:\\Programs\\sioul.exe"), Some("mcp")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// B9b: each client's given name kept with its last connection, the latest first, at most
    /// `CLIENTS_KEPT`; said in words for Settings ▸ AI agents, a name not given said as such.
    #[test]
    fn each_client_s_name_is_noted_with_its_last_connection() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-clients-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = clients_path(&dir);
        assert!(clients_seen(&path).is_empty(), "none yet");
        note_client(&path, "Claude Code", 1_000).unwrap();
        note_client(&path, "Claude Desktop", 2_000).unwrap();
        note_client(&path, "Claude Code", 3_000).unwrap();
        assert_eq!(clients_seen(&path), [("Claude Code".to_string(), 3_000), ("Claude Desktop".to_string(), 2_000)]);
        for n in 0..10 {
            note_client(&path, &format!("other {n}"), 4_000 + n).unwrap();
        }
        assert_eq!(clients_seen(&path).len(), CLIENTS_KEPT, "the oldest forgotten");
        let tr = crate::i18n::Translator::new("en");
        let said = clients_said(&tr, &[("Claude Code".to_string(), 1_797_000_000), (String::new(), 1_796_000_000)], &jiff::tz::TimeZone::UTC);
        assert!(said.contains("Claude Code, 2026-") && said.contains("a program without a name") && !said.contains("set-ai-"), "{said}");
        assert_eq!(clients_said(&tr, &[], &jiff::tz::TimeZone::UTC), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 17 R17-8: clients noting their names at the same moment (a desktop
    /// client starts its servers together) each keep theirs: the note is taken
    /// under the file's lock.
    #[test]
    fn clients_noted_at_once_each_keep_their_name() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-clients-at-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = clients_path(&dir);
        let threads: Vec<_> = (0..4).map(|n| {
            let path = path.clone();
            std::thread::spawn(move || note_client(&path, &format!("client {n}"), 1_000 + n).unwrap())
        }).collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let mut names: Vec<String> = clients_seen(&path).into_iter().map(|(name, _)| name).collect();
        names.sort();
        assert_eq!(names, ["client 0", "client 1", "client 2", "client 3"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn mcp(toml_text: &str) -> McpSettings {
        toml::from_str::<Config>(toml_text).unwrap().mcp
    }

    /// Conservative (rule 5 of 15 December 2026): on a new profile every
    /// type kept, the texts and the spam filter with them, every protection
    /// closed; on a profile from before (`open_unsaid`), every type read and
    /// written but the texts, as before, the spam filter on, every
    /// protection still closed.
    #[test]
    fn the_page_s_defaults_are_conservative() {
        let new = Access::of(&Config::default());
        for t in &TYPES {
            assert_eq!(new.reach(t.id), Reach::Off, "{} kept on a new profile", t.id);
        }
        for p in Protection::ALL {
            assert!(!new.opens(p), "{p:?} closed by default");
        }
        assert_eq!(new.mask(), Mask::ALL);
        assert!(new.kept_kinds().contains(&Kind::Mail) && new.kept_kinds().contains(&Kind::Draft) && new.kept_kinds().contains(&Kind::Text));
        assert_eq!(new.reach_of_kind(Kind::Web), Reach::Write, "a web page is no one's type: as agents are, on");
        // Said once, on a profile from before alone, never with agents off.
        let to_say = |text: &str| earlier_to_say(&toml::from_str::<Config>(text).unwrap());
        assert!(to_say("[mcp]\nopen_unsaid = true\n") && !to_say("") && !to_say("[mcp]\nopen_unsaid = false\n"));
        assert!(!to_say("[mcp]\nopen_unsaid = true\nearlier_said = true\n") && !to_say("[features]\nai = false\n[mcp]\nopen_unsaid = true\n"));
        let before = Access::in_settings(&mcp("[mcp]\nopen_unsaid = true\n"), None, None);
        for t in &TYPES {
            let expected = if t.id == "texts" { Reach::Off } else { Reach::Write };
            assert_eq!(before.reach(t.id), expected, "{} as before on a profile from before", t.id);
        }
        for p in Protection::ALL {
            assert!(!before.opens(p), "{p:?} closed whatever is unsaid");
        }
        assert_eq!(before.kept_kinds(), vec![Kind::Text]);
        assert_eq!(before.reach("no-such-type"), Reach::Off);
        let ids: Vec<&str> = TYPES.iter().map(|t| t.id).collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "one row per type");
        for kind in TYPES.iter().flat_map(|t| t.kinds) {
            assert_eq!(TYPES.iter().filter(|t| t.kinds.contains(kind)).count(), 1, "{kind:?} in one type alone");
        }
        assert!(TYPES.iter().all(|t| t.writable), "every type written once opened (rule 1)");
    }

    /// A setting belongs to the type of its section; Sioul's own workings to none.
    #[test]
    fn a_setting_belongs_to_its_type() {
        for (key, id) in [("account[].host", Some("mail")), ("invoice.rate", Some("invoices")), ("agenda.week_starts", Some("agenda")), ("site[].url", Some("sites")), ("presets.letter-done.on", Some("rules")), ("looks.size", None), ("language", None), ("case_store", Some("notes")), ("notes_root", Some("notes")), ("share_never", Some("notes")), ("share_projects", Some("projects"))] {
            assert_eq!(type_of_setting(key), id, "{key}");
        }
        for id in TYPES.iter().filter_map(|t| type_of_setting(t.id)) {
            assert!(type_of(id).is_some(), "{id}");
        }
    }

    /// Each row as the person sets it; the texts' and the spam filter's
    /// older switches agree with it, or win when they changed since (an
    /// older Sioul); the phone's messages written by their marks.
    #[test]
    fn a_row_says_how_far_agents_reach_a_type() {
        let set = mcp("[mcp]\ntexts = false\n[mcp.reach]\nmail = \"read\"\nnotes = \"off\"\ntexts = \"read\"\nphone = \"write\"\n");
        assert_eq!((reach_in(&set, "mail"), reach_in(&set, "notes"), reach_in(&set, "tasks")), (Reach::Read, Reach::Off, Reach::Off), "a type never set: kept on a new profile");
        let before = mcp("[mcp]\nopen_unsaid = true\ntexts = false\n[mcp.reach]\nmail = \"read\"\nnotes = \"off\"\ntexts = \"read\"\n");
        assert_eq!(reach_in(&before, "tasks"), Reach::Write, "never set, on a profile from before: as before");
        assert_eq!(reach_in(&set, "texts"), Reach::Read, "read, its switch off as the page writes it");
        assert_eq!(reach_in(&set, "phone"), Reach::Write, "the Porch's marks on them");
        // An older Sioul turned the texts on since: its switch wins.
        assert_eq!(reach_in(&mcp("[mcp]\ntexts = true\n[mcp.reach]\ntexts = \"read\"\n"), "texts"), Reach::Write);
        // … or off.
        assert_eq!(reach_in(&mcp("[mcp]\ntexts = false\n[mcp.reach]\ntexts = \"write\"\n"), "texts"), Reach::Off);
        assert_eq!(reach_in(&mcp("[mcp]\nspam = false\n"), "spam"), Reach::Off);
        assert_eq!(reach_in(&mcp("[mcp]\nspam = true\n"), "spam"), Reach::Write, "said: as said, whatever is unsaid");
        assert_eq!(reach_in(&mcp("[mcp]\nopen_unsaid = true\n"), "spam"), Reach::Write, "unsaid on a profile from before: on, as before");
        assert_eq!(reach_in(&mcp("[mcp]\ntexts = true\n"), "texts"), Reach::Write);
        let access = Access::in_settings(&before, None, None);
        assert_eq!(access.read_only_and_off(), (vec!["mail", "texts"], vec!["notes"]));
        assert_eq!(access.kept_kinds(), vec![Kind::Note]);
        assert_eq!(access.reach_of_kind(Kind::Mail), Reach::Read);
    }

    /// Each protection is opened by its own switch alone; the calls follow
    /// the texts until said; the general switch off closes everything.
    #[test]
    fn each_protection_has_its_own_switch() {
        let open = Access::in_settings(&mcp("[mcp]\nshow_codes = true\nshow_numbers = true\npurge_trash = true\ncalls = true\nrules_on = true\nautoreplies = true\nunsubscribe = true\nring = true\nshare_availability = true\n"), None, Some(true));
        for p in Protection::ALL {
            assert!(open.opens(p), "{p:?}");
        }
        assert_eq!(open.mask(), Mask::NONE);
        let codes = Access::in_settings(&mcp("[mcp]\nshow_codes = true\n"), None, None);
        assert_eq!(codes.mask(), Mask { codes: false, numbers: true });
        assert!(!codes.opens(Protection::Numbers) && !codes.opens(Protection::PurgeTrash));
        // The special permissions (rule 4): each its own; an automatic reply needs rules turned on too.
        let replies = Access::in_settings(&mcp("[mcp]\nautoreplies = true\n"), None, None);
        assert!(!replies.opens(Protection::Autoreplies) && !replies.opens(Protection::RulesOn), "an automatic reply is a rule turned on");
        let rules = Access::in_settings(&mcp("[mcp]\nrules_on = true\n"), None, None);
        assert!(rules.opens(Protection::RulesOn) && !rules.opens(Protection::Autoreplies) && !rules.opens(Protection::Unsubscribe));
        assert!(Access::in_settings(&mcp("[mcp]\nunsubscribe = true\n"), None, None).opens(Protection::Unsubscribe));
        let ring = Access::in_settings(&mcp("[mcp]\nring = true\n"), None, None);
        assert!(ring.opens(Protection::Ring) && !ring.opens(Protection::Unsubscribe) && !rules.opens(Protection::Ring), "a reminder that rings: its own switch");
        let share = Access::in_settings(&mcp("[mcp]\nshare_availability = true\n"), None, None);
        assert!(share.opens(Protection::ShareAvailability) && !ring.opens(Protection::ShareAvailability) && !share.opens(Protection::Ring), "an availability's shares: its own switch");
        // The calls: with the texts while unsaid, as before; their own once said.
        assert!(Access::in_settings(&mcp("[mcp]\ntexts = true\n"), None, None).opens(Protection::Calls));
        assert!(!Access::in_settings(&mcp("[mcp]\ntexts = true\ncalls = false\n"), None, None).opens(Protection::Calls));
        assert!(Access::in_settings(&mcp("[mcp]\ncalls = true\n"), None, None).opens(Protection::Calls));
        // AI agents off: nothing reaches them, whatever each row says.
        let off = Access::in_settings(&mcp("[mcp]\nshow_codes = true\ncalls = true\n"), Some(false), Some(true));
        assert!(TYPES.iter().all(|t| off.reach(t.id) == Reach::Off) && Protection::ALL.iter().all(|p| !off.opens(*p)));
        assert_eq!(off.mask(), Mask::ALL);
        assert_eq!(off.reach_of_kind(Kind::Web), Reach::Off);
        // The keys the page saves, one each.
        let mut keys: Vec<&str> = Protection::ALL.iter().map(|p| p.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Protection::ALL.len());
        assert_eq!((legacy_key("texts"), legacy_key("spam"), legacy_key("mail")), (Some("mcp.texts"), Some("mcp.spam"), None));
    }
}
