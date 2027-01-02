// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The configuration file: accounts, admin windows, the notes folder.
//!
//! Default location: `$XDG_CONFIG_HOME/sioul/config.toml`, else
//! `~/.config/sioul/config.toml`. Passwords never go in it: they belong in the
//! system keyring (docs/architecture.md). See examples/config.toml.
//!
//! Sioul writes to this file too, when you add or remove an account. It edits
//! it in place with `toml_edit`, so your comments and your order stay.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::window::AdminWindow;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

/// JSON catalogue of every setting accepted from `config.toml`. Generated
/// from the deserializable field declarations and their adjacent Rust docs.
pub const KEY_CATALOG_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/config-keys.json"));

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Config {
    /// Settings that are there and could not be read: everything below is unknown, not unsaid
    /// (`agendas::read_config`).
    #[serde(skip)]
    pub unread: bool,
    /// The language of what Sioul says ("fr", "en"); the session's language if unset.
    pub language: Option<String>,
    /// Mail's topics (`[[topic]]`, docs/topics.md): standing parts of life, a quiet word on a message.
    #[serde(default, rename = "topic")]
    pub topics: Vec<crate::topics::Topic>,
    /// When the topic presets matching your mail started (`topics::presets::day_one`): never again after.
    #[serde(default)]
    pub topics_day_one: Option<String>,
    /// Tags' looks (docs/looks.md), by type ("topic", "category", "note",
    /// "bookmark") and by tag (a topic's id, any other tag's name in lower
    /// case): `[looks.topic.<id>]`, `icon` and `colour`. None by default: a
    /// tag is its name alone, in the text's colour. An older Sioul passes over it.
    #[serde(default)]
    pub looks: std::collections::BTreeMap<String, std::collections::BTreeMap<String, crate::looks::TagLook>>,
    /// "light" or "dark"; the system's colours if unset.
    #[serde(default)]
    pub theme: Option<String>,
    /// The places, on the left of the window, with their names beside their
    /// icons: for whoever reads words more easily than icons. Their icons alone if unset.
    #[serde(default)]
    pub places_named: bool,
    /// colour: the sites shown in the screen's own colours, read from its
    /// colour profile (docs/colour.md); on unless set to false.
    #[serde(default)]
    pub screen_colours: Option<bool>,
    /// colour: loud colours on sites softened: "little", "more"; off if unset.
    #[serde(default)]
    pub calmer_colours: Option<String>,
    /// What this device is for what follows you: "phone", "tablet" or
    /// "computer"; as the system says when unset (`device_kind::DeviceKind::guessed`).
    /// This device's own, never shared (sioul-sync's `CONFIG_LOCAL`).
    #[serde(default)]
    pub device_kind: Option<String>,
    /// What you said of each of your devices, by its id in the sharing
    /// (`[device."<id>"]`, `device_said`): the name you give it, what it is
    /// for. Shared with the settings, one entry per field, so that any
    /// device may say it of the others; a Sioul before skips it. Read
    /// leniently (`device_said::lenient`): a field that does not read is
    /// passed over, never the whole configuration.
    #[serde(rename = "device", default, deserialize_with = "crate::device_said::lenient")]
    pub devices: std::collections::BTreeMap<String, crate::device_said::Said>,
    /// The notes folder: your Markdown files, with beside them your projects,
    /// budgets and papers. Its key in the file, `case_store`, is its first
    /// name, kept so that every configuration reads as before.
    #[serde(rename = "case_store")]
    pub notes_root: Option<String>,
    /// « La journée » (bullet journal 15o): the folder of the notes the
    /// days' pages go into, from the notes folder ("Journées"); asked once at
    /// the first line, `days::FOLDER` while unsaid (`days_folder`).
    #[serde(default)]
    pub days_folder: Option<String>,
    /// What Enter does on the day's page: "line" (the words kept as a line,
    /// unsaid) or "task" (a task made of them).
    #[serde(default)]
    pub days_enter: Option<String>,
    /// Projects, budgets and the bank's movements (`sioul-projects.toml`,
    /// `sioul-budgets.toml`, `sioul-bank.toml`) travel sealed with the sharing
    /// between your devices, for a notes folder no sync carries; else they
    /// travel with that folder (docs/database.md).
    #[serde(default)]
    pub share_projects: bool,
    /// Folders of the notes folder that never travel with the sharing, by
    /// their path from it ("archive/scans"): their files are never listed
    /// nor sealed, at any depth, on any device, and what was sealed of them
    /// before counts as unknown, never as deleted, until you say to take it
    /// out everywhere (docs/database.md, "Folders that never travel"). Kept
    /// with the settings that travel, so that every device leaves the same
    /// folders out; a Sioul before it passes it over and keeps sharing them.
    #[serde(default)]
    pub share_never: Vec<String>,
    /// A text file of senders you know: one address or `@domain` per line.
    pub known_senders: Option<String>,
    /// A text file of senders you blocked, in the same form.
    pub blocked_senders: Option<String>,
    /// How far back mail and the agenda reach, in weeks; 0 for everything.
    /// Raising it fetches the older mail the next sync does not have yet.
    #[serde(default)]
    pub history_weeks: Option<u32>,
    /// Minutes between two fetches of the folders a server does not push (IDLE keeps the inbox current).
    #[serde(default)]
    pub fetch_minutes: Option<u32>,
    /// Where new notes go in the notes folder.
    #[serde(default)]
    pub notes_folder: Option<String>,
    /// Words that make a sender automatic, its mail filed: "no-reply",
    /// "notification"… The whole list, as older settings wrote it; now
    /// `[words.senders.automatic]` (`words`), which wins once written.
    #[serde(default)]
    pub filed_words: Option<Vec<String>>,
    /// How long text reads: the family, size and line spacing of notes, mail and task notes.
    #[serde(default)]
    pub reading: Reading,
    /// How the lists' rows look (Courriels and the Porch's mail): five
    /// settings, this device's own (the mail rows' design, 16 December 2026).
    #[serde(default)]
    pub rows: Rows,
    /// Mail's display and filing choices: threads, account filters and what the spam verdict does.
    #[serde(default)]
    pub mail: MailSettings,
    /// Sioul's own spam filter: what it does with its verdicts, how sure it must be (`[spam]`).
    #[serde(default)]
    pub spam: SpamSettings,
    /// Task lists, estimates and alarms: how Sioul presents and schedules your tasks.
    #[serde(default)]
    pub tasks: TaskSettings,
    /// Getting to places Sioul compares and never locates (`[travel]`, docs/tasks.md, "Errands
    /// and places"). An older Sioul ignores the table.
    #[serde(default)]
    pub travel: TravelSettings,
    /// What a day holds, as the plan learns it (`[planning]`, docs/capacity.md).
    #[serde(default)]
    pub planning: PlanningSettings,
    /// Calendar sources, working hours, event defaults and availability shown in the agenda.
    #[serde(default)]
    pub agenda: AgendaSettings,
    /// Map tiles, place lookup and geocoding used when a place is shown.
    #[serde(default)]
    pub map: MapSettings,
    /// Contacts: the country of phone numbers written without one.
    #[serde(default)]
    pub contacts: ContactSettings,
    /// The words Sioul looks for (`[words]`, docs/words.md): the languages and
    /// countries whose packs are read, and your changes to each list
    /// (`words::Words::of`), kept as written.
    #[serde(default)]
    pub words: toml::Table,
    /// Reminders before dates: events, dates asked, waits, payments (docs/reminders.md).
    #[serde(default)]
    pub reminders: ReminderSettings,
    /// How long informative notices last (`[notices]`, docs/notifications.md).
    #[serde(default)]
    pub notices: crate::notice::Settings,
    /// What each kind of notification did at each time, before `[attention]`
    /// (`[notify]`): read once, to seed it (`attention::seeded`).
    #[serde(default)]
    pub notify: crate::attention::NotifySettings,
    /// What reaches you, and when: a row per who on each channel and per kind
    /// (`[attention]`, `attention::Attention`, docs/attention.md); none while
    /// never written, the older keys seeding it.
    #[serde(default)]
    pub attention: Option<crate::attention::Settings>,
    /// Free time, the global pause (`[free_time]`, docs/pauses.md).
    #[serde(default)]
    pub free_time: crate::pause::FreeTimeSettings,
    /// The pause, set up on a calm day (`[pause]`, docs/pauses.md).
    #[serde(default)]
    pub pause: crate::pause::PauseSettings,
    /// Do-not-disturb on every device: what turns it on, who gets through (`[dnd]`, docs/do-not-disturb.md).
    #[serde(default)]
    pub dnd: crate::everywhere::DndSettings,
    /// The call screening, apart from do-not-disturb (`[screening]`,
    /// `screening::Screening::of`, docs/android.md, "Calls"): each key
    /// unsaid at its first value; none while never written.
    #[serde(default)]
    pub screening: Option<crate::screening::Settings>,
    /// Paper letters: where their scans arrive, and their folder once Sioul's
    /// lists left the notes folder (docs/porch.md, docs/notes-folder.md).
    #[serde(default)]
    pub letters: LetterSettings,
    /// Papers: their folder once Sioul's lists left the notes folder (docs/papers.md).
    #[serde(default)]
    pub papers: PaperSettings,
    /// Notes, papers and letters as plain files on the person's server
    /// (`[plain]`, docs/database.md, "Plain files on your server"): how they
    /// go where no sync app carries them, with which account, into which
    /// folders there. A Sioul before it passes the table over.
    #[serde(default)]
    pub plain: PlainSettings,
    /// « In writing »: which note says how to communicate with you, which folder holds your ready
    /// sentences (`[written]`, docs/written-kit.md).
    #[serde(default)]
    pub written: crate::phrases::WrittenSettings,
    /// Supplies: where their tasks to resupply go (docs/supplies.md).
    #[serde(default)]
    pub supplies: SupplySettings,
    /// Where this device keeps Sioul's own lists (`storage::Storage`): read
    /// from the state folder by `load`, never from this file, which travels.
    #[serde(skip)]
    pub storage: crate::storage::Storage,
    /// Step by step (« Pas à pas », once Routines; docs/tasks.md, "Step by step"):
    /// sequences (`[[routine]]`) of steps played one at a time, a step given
    /// minutes with a timer, and whether the next step starts by itself when one's time is up.
    #[serde(rename = "routine", default)]
    pub routines: Vec<crate::routines::Routine>,
    /// The place of the weather in the status line; none, no weather.
    #[serde(default)]
    pub weather: WeatherSettings,
    /// Your Bitwarden account, to fill sites' forms; read here, nothing installed.
    #[serde(default)]
    pub bitwarden: BitwardenSettings,
    /// GitHub's issues and pull requests as tasks: off unless asked (docs/github.md).
    #[serde(default)]
    pub github: GithubSettings,
    /// Who sends your invoices, and what an hour costs by default.
    #[serde(default)]
    pub invoice: InvoiceSettings,
    /// What an AI agent connected to `sioul mcp` may use (`[mcp]`, docs/mcp.md).
    #[serde(default)]
    pub mcp: McpSettings,
    /// Where the extensions' list is read (`[extensions]`, docs/extensions.md).
    #[serde(default)]
    pub extensions: ExtensionSettings,
    /// Clients' files: their templates and the options that protect
    /// (`[clients]`, docs/clients.md). Read leniently, part by part.
    #[serde(default)]
    pub clients: crate::clients::template::Settings,
    /// The optional features switched on or off (`[features]`,
    /// docs/features.md): one key per feature, only what was set, written by
    /// `features::set` and `features::restore` alone;
    /// one never set reads as on. Shared with the settings, one entry per
    /// key. Read leniently (review of 22 December 2026, finding 3): a value
    /// that is no table reads as none, a key or a value Sioul does not know
    /// is passed over, and the configuration still loads; an older Sioul
    /// keeps the table as it is.
    #[serde(default, deserialize_with = "any_table")]
    pub features: toml::Table,
    /// The window's keys the person changed (`[keys]`, `shortcuts`): a
    /// command's name, its key. Shared with the settings, one entry per
    /// command; read leniently, as `features`.
    #[serde(default, deserialize_with = "any_table")]
    pub keys: toml::Table,
    /// The features offered once already, each with its day (`[offers]`,
    /// `features::offer`), and how much data each held when switched off
    /// (`<id>-held`, `features::set_with`), read as leniently.
    #[serde(default, deserialize_with = "any_table")]
    pub offers: toml::Table,
    /// Your accounts, those switched on (`Config::load` sets the others aside).
    #[serde(rename = "account", default)]
    pub accounts: Vec<Account>,
    /// Sites kept open in Sioul (docs/sites.md): not accounts, they hold no
    /// sign-in of Sioul's. Older files kept them as `[[account]]` of kind
    /// "portal": `Config::load` reads them here, `migrate_sites` moves them.
    #[serde(rename = "site", default)]
    pub sites: Vec<Account>,
    /// The order the Sites page shows them in, by their ids, as last chosen on
    /// any device (`move_site`): your devices share each site apart (format 2,
    /// docs/database.md), and this order with them. Sites it does not name
    /// come after, in the file's order.
    #[serde(default)]
    pub site_order: Vec<String>,
    /// Accounts switched off: kept with their settings, neither synced nor shown.
    #[serde(skip)]
    pub accounts_off: Vec<Account>,
    /// Your working windows (`[[window]]`), used to plan tasks and reminders.
    #[serde(rename = "window", default)]
    pub windows: Vec<AdminWindow>,
    /// The hours for « Ménage » (`[[household_window]]`: day, start, end;
    /// journeys-chores B3, M2), a list of their own, never `kind =
    /// "household"` in `[[window]]`, which a build of before would read as
    /// working hours. Unset, nothing changes: chores come at any hour. Set,
    /// the plan lays chores in them alone, and they are a time of their own
    /// (`areas::Time::Household`). A build of before passes over the list.
    #[serde(rename = "household_window", default)]
    pub household_windows: Vec<AdminWindow>,
    /// Time for you (`[[for_you]]`, `for_you::ForYou`, docs/areas.md): hours
    /// you keep for what you enjoy, from an hour to an hour on the days
    /// ticked, with a few words of your own if you want. The plan lays nothing
    /// in them and work waits. Read leniently: an entry that does not read is
    /// passed over. A Sioul before it passes the list over and keeps it in
    /// the file; the sharing carries it whole.
    #[serde(rename = "for_you", default, deserialize_with = "crate::for_you::lenient")]
    pub for_you: Vec<crate::for_you::ForYou>,
    /// Rotations (`[[rotation]]`, the custody planner's first phase,
    /// `rotation::Rotation`): who holds what, turn by turn, and the pattern
    /// that lays the turns. Read leniently; a Sioul before it passes the list
    /// over and keeps it in the file; the sharing carries it whole.
    #[serde(rename = "rotation", default, deserialize_with = "crate::rotation::lenient")]
    pub rotations: Vec<crate::rotation::Rotation>,
    /// When offices are open, for tasks that need one; Monday to Friday 9:00–17:00 when unsaid.
    #[serde(rename = "office_hours", default)]
    pub office_hours: Vec<AdminWindow>,
    /// Your vacations: holidays, sick leave; quiet from the first day to the
    /// last. Read through `vacations::DaysOff` alone, which adds the public
    /// holidays of a subscribed calendar. An entry that does not read is
    /// passed over (`time_off_entries`), the rest still read.
    #[serde(rename = "time_off", default, deserialize_with = "time_off_entries")]
    pub time_off: Vec<TimeOff>,
    /// Whose your vacations are and when they last changed (`[vacations]`,
    /// 19 November 2026): what a series that pauses during them notes
    /// (`series::Source::Vacations`, `series::Version::Edited`). Shared with
    /// the settings; read leniently (a field that does not read is unsaid).
    #[serde(default, deserialize_with = "vacations_mark")]
    pub vacations: VacationsMark,
    /// Quiet-time choices that determine which reminders and notifications wait.
    #[serde(default)]
    pub quiet: QuietSettings,
    /// The Porch's own choices (docs/porch.md).
    #[serde(default)]
    pub porch: PorchSettings,
    /// Who may reach you when, on each channel, before `[attention]`: read
    /// once, to seed it (`attention::seeded`).
    #[serde(default)]
    pub reach: ReachSettings,
    /// The camera, microphone and speaker calls in sites use (docs/sites.md).
    #[serde(default)]
    pub calls: CallSettings,
    /// The record of sleep (`[sleep]`, Health ⚙, docs/health.md « Sleep noted »).
    #[serde(default)]
    pub sleep: SleepSettings,
    /// The list of medicines' names (`[medicines]`, Health ⚙, docs/supplies.md « A box's name »).
    #[serde(default)]
    pub medicines: MedicineListSettings,
    /// The presets the rules' engine runs (the Rules page;
    /// `wiring::call`), each as you set it, by its id: `[presets.missed-call-task]`.
    /// Format 3; an older Sioul passes over it.
    #[serde(default)]
    pub presets: std::collections::BTreeMap<String, PresetSettings>,
    /// The settings' format (`FORMAT`): 2 once your availability is a list
    /// (`[[agenda.availabilities]]`, `migrate_availability`); 3 once the
    /// call presets' switches are in `[presets]` (`migrate_presets`); 4 once
    /// the matrix's row of the working day before is taken out
    /// (`migrate_attention`); 5 once every availability's horizon of before
    /// is a year (`migrate_horizons`, with its own marker `[agenda]
    /// year_ahead`); 6 once « Ménage » may be written where a domain is kept
    /// (`migrate_household`, `areas::HOUSEHOLD_FORMAT`); unset, 1. An
    /// older Sioul passes over it.
    #[serde(default)]
    pub format: Option<u32>,
}

/// The settings' format: 2 from 5 November 2026, when the single share of
/// your availability (`[agenda.availability]`) became a list of
/// availabilities, each with its shares and mirrors; 3 from 26 November
/// 2026, when the call-back switches of Porch ⚙ ▸ Calls became the presets'
/// own (`[presets]`, `migrate_presets`); 4 from 28 November 2026, when the
/// matrix's row "Events, the working day before" (`[attention] day-before`)
/// was taken out (`migrate_attention`); 5 from 23 December 2026 (0.6.0),
/// when every availability's horizon became a year, the person's to shorten
/// on its card (`migrate_horizons`); 6 from 23 December 2026 (0.6.0), when
/// « Ménage » (`household`) may be written where a domain is kept, and its
/// hours have a list of their own (`[[household_window]]`,
/// `migrate_household`). A build of before reads `household` alone as nothing
/// said in the settings, but refuses an app's area that says it
/// (`app-notes.toml`, a phone's own file): until the settings are marked 6,
/// no app's area says it (`appnotes::Choices::save`,
/// `areas::household_held`), and the install recipe refuses to put a build
/// of before back over settings marked 6.
pub const FORMAT: u32 = 6;

/// The settings marked format 6 (`FORMAT`): from then on « Ménage » may be
/// written where a domain is kept (`areas::HOUSEHOLD_FORMAT`). Nothing else
/// moves: the hours of « Ménage » are a list of their own
/// (`[[household_window]]`), which a build of before passes over. Returns
/// whether it wrote. Run once at the start, on the migrations' thread
/// (`backend::migrate_at_start`); a file not there yet is left (the first
/// one written by this build is marked then).
pub fn migrate_household(path: &Path) -> Result<bool, String> {
    if !path.present() {
        return Ok(false);
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if doc.get("format").and_then(Item::as_integer).is_some_and(|f| f >= i64::from(crate::areas::HOUSEHOLD_FORMAT)) {
            return Ok(false);
        }
        mark_format(&mut doc);
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// The settings' format of the file at `path`: None when there is no file
/// yet (a new profile), 1 when it says none.
pub fn format_at(path: &Path) -> Option<i64> {
    let text = crate::files::read_to_string(path).ok()?;
    let doc: DocumentMut = text.parse().ok()?;
    Some(doc.get("format").and_then(Item::as_integer).unwrap_or(1))
}



/// Every availability's horizon made a year (`availability::HORIZON`),
/// once, by a marker of its own that travels with the settings
/// (`[agenda] year_ahead`, never the settings' `format`, which another
/// migration or an agent's preset may mark first: review of
/// planity-unavailable, 2). Until December 2026 the horizon was its first
/// audience's, never the person's choice: two weeks for a link, sixty days
/// otherwise (or unsaid, sixty); from then on it is a year unless the person
/// shortens it on the availability's card. Only those old defaults move (14,
/// 60, unsaid): any other horizon is the person's and stays, so that a
/// device updated late, its copy older, never undoes a horizon chosen since
/// on another device (review, 3). Nothing else is touched; an older Sioul
/// reads the year as it is and passes over the marker. A file with no
/// availability yet gets the marker too (review 15 R15-4): one made later
/// keeps the horizon chosen for it. The settings' format is marked (`FORMAT`,
/// 5) with the marker. Returns whether it wrote. Run once at the start, on
/// the migrations' thread (`backend::migrate_at_start`, review, 1).
pub fn migrate_horizons(path: &Path) -> Result<bool, String> {
    if !path.present() {
        return Ok(false);
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let done = doc.get("agenda").and_then(Item::as_table_like).and_then(|t| t.get("year_ahead")).and_then(Item::as_bool) == Some(true);
        if done {
            return Ok(false);
        }
        let year = i64::from(crate::availability::HORIZON);
        // The marker is written even with no availability yet (review 15 R15-4): one made later at
        // 14 or 60 days is the person's choice, never turned into a year at a next start.
        if let Some(list) = crate::agendas::availabilities_in(&mut doc, false).map_err(|e| format!("{}: {e}", path.display()))? {
            for table in list.iter_mut() {
                if matches!(table.get("horizon").and_then(Item::as_integer).unwrap_or(0), 0 | 14 | 60) {
                    table.insert("horizon", value(year));
                }
            }
        }
        let agenda = doc.entry("agenda").or_insert(Item::Table(Table::new()));
        let Some(table) = agenda.as_table_like_mut() else { return Err(format!("{}: `agenda` is not a table", path.display())) };
        table.insert("year_ahead", value(true));
        mark_format(&mut doc);
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// A preset the rules' engine runs, as you set it on the Rules page
/// (`[presets.<id>]`): on or off, and the choices it takes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct PresetSettings {
    /// Unsaid: as Sioul ships it, on except for `declare::OFF_UNTIL_SAID`.
    #[serde(default)]
    pub on: Option<bool>,
    /// The ways of the calls it answers ("in": theirs you missed; "out":
    /// yours that did not reach them), for "missed-call-task"; unsaid, both.
    #[serde(default)]
    pub ways: Option<Vec<String>>,
    /// Its parameters as you changed them in the rules' editor (the list a
    /// task goes to, the days asked, how a notice reaches you), by the
    /// parameter's id (`wiring::declare`); unsaid, as Sioul ships it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub params: std::collections::BTreeMap<String, String>,
    /// When it was last turned on (Unix seconds), written by the switch: it
    /// travels with the settings, so a device that did not run while it was
    /// off still acts only from then (`wiring::engine::turned_on`, review of
    /// rules-3-4, A2). Unsaid: as each device saw it. An older Sioul passes over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
}

/// The record of sleep (`[sleep]`): whether the nights and naps said are noted
/// (`sleep::write_said_in`). No format bump: an older Sioul passes the table over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct SleepSettings {
    /// « Noter mes nuits et mes siestes »: unsaid, on. Off, the statements still move
    /// the day and nothing is added to the record; what it holds stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noted: Option<bool>,
}

impl SleepSettings {
    /// Whether the nights and naps said are noted: on unless turned off.
    pub fn noted(&self) -> bool {
        self.noted != Some(false)
    }
}

/// The list that names a medicine's box by its code (`medicine_list`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, serde::Serialize)]
pub struct MedicineListSettings {
    /// Renewed by itself once a month: unsaid, on where the country is France.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renew: Option<bool>,
    /// The folder on the web its two files are in, over https; unsaid, the official site's (`medicine_list::ADDRESS`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

impl Config {
    /// Whether the medicines' list is renewed by itself: as said, else where
    /// the country is France (`reach::region`): the list names
    /// boxes sold in France alone.
    pub fn medicines_renewed(&self) -> bool {
        self.medicines.renew.unwrap_or_else(|| crate::reach::region(self).is_some_and(|r| r.code == "FR"))
    }

    /// Where the medicines' list is asked for.
    pub fn medicines_address(&self) -> &str {
        self.medicines.address.as_deref().map(str::trim).filter(|a| !a.is_empty()).unwrap_or(crate::medicine_list::ADDRESS)
    }
}

/// The devices of calls in sites, by the names the system gives them; unsaid, the system's own.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, serde::Serialize)]
pub struct CallSettings {
    #[serde(default)]
    pub camera: Option<String>,
    #[serde(default)]
    pub microphone: Option<String>,
    #[serde(default)]
    pub speaker: Option<String>,
}

/// What the Porch shows of what Sioul knows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PorchSettings {
    /// Projects whose lane the Porch leaves out: their mail stays on their page in Projects.
    #[serde(default)]
    pub hidden_projects: Vec<String>,
    /// The calls your phones declined, listed on the Porch of every device
    /// (docs/porch.md, "Calls declined"); off, each phone lists its own only,
    /// and the computers none. On unless said.
    #[serde(default = "yes")]
    pub calls: bool,
    /// The preset "missed-call-task" for the calls you missed, as a Sioul
    /// before format 3 kept it (Porch ⚙ ▸ Calls, "A task to call back"): now
    /// written only for those (`migrate_presets`, `config::set_preset`),
    /// and read to carry a change one of them made. On unless said.
    #[serde(default = "yes")]
    pub call_back: bool,
    /// The same for your calls that did not reach them ("A task to call
    /// again"). On unless said.
    #[serde(default = "yes")]
    pub call_again: bool,
    /// Shorter than this (seconds), a call of yours reached their voicemail,
    /// likely, not them; at least this long, either way, you spoke
    /// (`calls::Call::spoke`). 90 unless said; 60, 90 and 120 offered
    /// (`calls::VOICEMAIL_SECONDS`).
    #[serde(default = "voicemail_seconds")]
    pub voicemail_seconds: u32,
}

fn voicemail_seconds() -> u32 {
    crate::calls::VOICEMAIL_DEFAULT
}

impl Default for PorchSettings {
    fn default() -> PorchSettings {
        PorchSettings { hidden_projects: Vec::new(), calls: true, call_back: true, call_again: true, voicemail_seconds: voicemail_seconds() }
    }
}

/// Who may reach you when, channel by channel, as an older Sioul wrote it
/// before `[attention]`: each row the columns ticked for it ("work",
/// "admin", "leisure", "meals", "sleep", "pause"); mail's rows at the top of
/// `[reach]`, calls' in `[reach.calls]`, messages' in `[reach.messages]`; a
/// row left out kept its usual times, an empty one was never. Read once, to
/// seed the matrix of what reaches you (`attention::seeded`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ReachSettings {
    #[serde(default)]
    pub safe: Option<Vec<String>>,
    #[serde(default)]
    pub neutral: Option<Vec<String>>,
    #[serde(default)]
    pub restricted: Option<Vec<String>>,
    /// Mail from strangers. Its absence says the rows were written before the
    /// five states: strangers then as the neutral, each row's pause as its sleep.
    #[serde(default)]
    pub stranger: Option<Vec<String>>,
    #[serde(default)]
    pub calls: RowSettings,
    #[serde(default)]
    pub messages: RowSettings,
}

/// One channel's rows, each the columns ticked for it; a row left out keeps its usual times.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct RowSettings {
    #[serde(default)]
    pub safe: Option<Vec<String>>,
    #[serde(default)]
    pub neutral: Option<Vec<String>>,
    #[serde(default)]
    pub restricted: Option<Vec<String>>,
    #[serde(default)]
    pub stranger: Option<Vec<String>>,
    /// Calls only: hidden numbers.
    #[serde(default)]
    pub hidden: Option<Vec<String>>,
}

/// A vacation you typed, from one day to another, both included.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TimeOff {
    /// Its id, given when the sharing takes format 2 (one id per day off); empty before.
    #[serde(default)]
    pub id: String,
    #[serde(deserialize_with = "crate::budget::dates::required")]
    pub from: jiff::civil::Date,
    #[serde(deserialize_with = "crate::budget::dates::required")]
    pub until: jiff::civil::Date,
    #[serde(default)]
    pub label: String,
    /// "vacation", "sick" or "other" (18 November 2026); unsaid, or a word
    /// this Sioul does not know, a vacation. An older Sioul passes over it.
    /// One that is not a word reads as unsaid, never the whole vacation (F30).
    #[serde(default, deserialize_with = "word_or_unsaid")]
    pub kind: String,
}

/// A word, or "" for anything else (a number, a table): one field that does
/// not read never takes its entry with it.
fn word_or_unsaid<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(toml::Value::deserialize(d).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
}

/// Your vacations' own marks (`[vacations]`), shared with the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VacationsMark {
    /// An opaque id of your settings, random, made once (`vacations_owner`):
    /// a series pausing during your vacations names them by it, so that
    /// another person's Sioul that writes the same calendar does not take
    /// them for its own. Nothing personal.
    pub owner: String,
    /// When Sioul last changed the days of your vacations, as an instant
    /// ("2026-11-19T10:00:00Z"); the same on every device that has the
    /// settings of that change. Unsaid: never.
    pub stamp: String,
}

impl VacationsMark {
    /// When your vacations were last changed, Unix seconds; 0 unsaid.
    pub fn edited(&self) -> i64 {
        let stamp = self.stamp.trim();
        stamp
            .parse::<jiff::Timestamp>()
            .ok()
            .or_else(|| jiff::civil::DateTime::strptime("%Y%m%dT%H%M%S", stamp.trim_end_matches(['Z', 'z'])).ok().and_then(|d| d.to_zoned(jiff::tz::TimeZone::UTC).ok()).map(|z| z.timestamp()))
            .map_or(0, |t| t.as_second())
    }
}

/// A table read leniently (`[features]`, `[offers]`): anything else (a hand
/// edit, a shape a later Sioul gives it) reads as an empty table, so that the
/// configuration still loads and nothing is hidden on a misreading.
fn any_table<'de, D: serde::Deserializer<'de>>(d: D) -> Result<toml::Table, D::Error> {
    Ok(toml::Value::deserialize(d).ok().and_then(|v| v.as_table().cloned()).unwrap_or_default())
}

/// `[vacations]` read leniently: a field that is not a word reads as unsaid,
/// a value that is not a table as nothing said.
fn vacations_mark<'de, D: serde::Deserializer<'de>>(d: D) -> Result<VacationsMark, D::Error> {
    let value = toml::Value::deserialize(d).ok();
    let word = |field: &str| value.as_ref().and_then(|v| v.get(field)).and_then(toml::Value::as_str).unwrap_or_default().to_string();
    Ok(VacationsMark { owner: word("owner"), stamp: word("stamp") })
}

/// Your vacations' owner id (`VacationsMark::owner`), made and written into
/// the settings at `path` when there is none yet, with a stamp of now when
/// none was said. Asked when a series is first made to pause during your vacations.
pub fn vacations_owner(path: &Path) -> Result<String, String> {
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let said = doc.get("vacations").and_then(|v| v.get("owner")).and_then(Item::as_str).map(str::trim).filter(|o| crate::subscribed::valid_id(o)).map(str::to_string);
        if let Some(owner) = said {
            return Ok(owner);
        }
        let owner = crate::ids::new();
        let table = doc.entry("vacations").or_insert(Item::Table(Table::new()));
        let Some(table) = table.as_table_like_mut() else { return Err("vacations: not a table".into()) };
        table.insert("owner", value(owner.as_str()));
        if table.get("stamp").and_then(Item::as_str).is_none() {
            table.insert("stamp", value(jiff::Timestamp::now().to_string()));
        }
        write_document(path, &doc)?;
        Ok(owner)
    })
}

/// The days of the vacations a settings document holds, as spans (`series::spans`).
fn vacation_spans(doc: &DocumentMut) -> crate::series::Spans {
    let list: Vec<TimeOff> = doc.get("time_off").and_then(Item::as_array_of_tables).map(|tables| tables.iter().filter_map(|t| toml::from_str::<TimeOff>(&t.to_string()).ok()).collect()).unwrap_or_default();
    crate::series::spans(list.iter().map(|t| (t.from, t.until)))
}

/// The `[[time_off]]` entries that read: one without its two days, or whose
/// day is no date, is passed over, never the whole configuration (before 18
/// November 2026 it stopped the configuration from loading). A list that is
/// not a list reads as none.
fn time_off_entries<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<TimeOff>, D::Error> {
    let value = toml::Value::deserialize(d)?;
    let toml::Value::Array(entries) = value else { return Ok(Vec::new()) };
    Ok(entries.into_iter().filter_map(|entry| entry.try_into::<TimeOff>().ok()).collect())
}

/// What quiet time keeps: the categories of tasks that are yours (family,
/// friends, leisure). Read through the word lists (`words::TaskWords`:
/// `personal`, `work`), which these settings replace while written.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct QuietSettings {
    /// Task categories that stay in view in quiet time; the languages' own
    /// (`words.tasks.personal`: "joy", "personal", "family"…) when unsaid.
    #[serde(default)]
    pub personal: Option<Vec<String>>,
    /// Task categories that are work: never in view in quiet time; the
    /// languages' own (`words.tasks.work`: "work", "travail", "pro"…) when unsaid.
    #[serde(default)]
    pub work: Option<Vec<String>>,
}

impl Config {
    /// Your word on this device's kind (Settings ▸ This device), when it names one.
    pub fn device_kind(&self) -> Option<crate::device_kind::DeviceKind> {
        self.device_kind.as_deref().and_then(crate::device_kind::DeviceKind::read)
    }
}

impl Config {
    /// Working hours, for quiet time: the days written with an end (by the week's
    /// editor). Older admin windows, a start and minutes, keep opening the Porch
    /// and leave quiet time off until working hours are set.
    pub fn working_hours(&self) -> Vec<AdminWindow> {
        self.windows.iter().filter(|w| w.end.is_some() && w.kind() == "work").cloned().collect()
    }

    /// The week's hours: work's and admin's (docs/areas.md). Leisure is
    /// every other time: the free time an older Sioul set as hours is read
    /// and left aside, kept in the file.
    pub fn week_hours(&self) -> Vec<AdminWindow> {
        self.windows.iter().filter(|w| w.end.is_some() && matches!(w.kind(), "work" | "admin")).cloned().collect()
    }

    /// The week's hours of every kind that makes a time (`quiet::mode`,
    /// `quiet::frames`, the plan's room): work's and admin's
    /// (`week_hours`), and those for « Ménage » (`[[household_window]]`)
    /// marked `household` in memory alone, never so in the file. Read where
    /// the time now and the plan's room are made; every other reader of the
    /// week's hours (working days, the end of work, the Porch) keeps
    /// `week_hours`, where chores' hours are no working hours.
    pub fn day_hours(&self) -> Vec<AdminWindow> {
        let mut hours = self.week_hours();
        if self.household_hours() {
            hours.extend(self.household_windows.iter().filter(|w| w.end.is_some()).cloned().map(|w| AdminWindow { kind: Some("household".into()), ..w }));
        }
        hours
    }

    /// Whether « Ménage » has hours of its own that make a time: its list,
    /// and hours of work or admin beside it (with none, every time is open
    /// to everything, as before any hours were set: `quiet::by_hours`).
    pub fn household_hours(&self) -> bool {
        self.household_windows.iter().any(|w| w.end.is_some()) && !self.week_hours().is_empty()
    }

    /// The hours that open the Porch: work's and admin's, older admin
    /// windows (a start and minutes) among them. Leisure never opens it, as it
    /// is never among the week's hours (`week_hours`).
    pub fn porch_windows(&self) -> Vec<AdminWindow> {
        self.windows.iter().filter(|w| matches!(w.kind(), "work" | "admin")).cloned().collect()
    }

    /// When offices are open: the configuration's, else Monday to Friday 9:00–17:00.
    pub fn office_hours(&self) -> Vec<AdminWindow> {
        if self.office_hours.is_empty() { crate::window::default_office_hours() } else { self.office_hours.clone() }
    }
}

/// How long text reads (docs/client.md, "Calm first"): lines need air.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Reading {
    /// A font family; empty for the desktop's.
    #[serde(default)]
    pub family: String,
    #[serde(default = "Reading::default_size")]
    pub size: u32,
    /// Line height, as a multiple of the font's.
    #[serde(default = "Reading::default_spacing")]
    pub spacing: f64,
    /// How emoji are drawn in the whole window: "colour" (the system's
    /// colour font) or "mono" (the bundled Noto Emoji, in black and white);
    /// read once at start (`Reading::emoji`).
    #[serde(default)]
    pub emoji: String,
    /// The whole window's font (Settings ▸ Display ▸ « Police », 17 December 2026):
    /// "system" (the system's, as before), or one of the two fonts Sioul carries,
    /// "atkinson" (Atkinson Hyperlegible Next) or "opendyslexic" (OpenDyslexic);
    /// read through `Reading::face`.
    #[serde(default)]
    pub face: String,
}

impl Reading {
    /// The emoji's two ways.
    pub const EMOJI: [&'static str; 2] = ["colour", "mono"];

    /// The window's fonts: the system's first, then the two Sioul carries.
    pub const FACES: [&'static str; 3] = ["system", "atkinson", "opendyslexic"];

    /// How emoji are drawn, one of `EMOJI`: anything else reads as "colour".
    pub fn emoji(&self) -> &'static str {
        Reading::EMOJI.iter().copied().find(|e| *e == self.emoji.trim()).unwrap_or("colour")
    }

    /// The window's font, one of `FACES`: anything else (a later version's
    /// font, a typo by hand) reads as "system".
    pub fn face(&self) -> &'static str {
        Reading::FACES.iter().copied().find(|f| *f == self.face.trim()).unwrap_or("system")
    }

    fn default_size() -> u32 {
        16
    }

    fn default_spacing() -> f64 {
        1.5
    }
}

/// How the lists' rows look (Settings ▸ Display ▸ « Lignes des listes »),
/// this device's own: the senders' pictures in colour, in black and white or
/// hidden, and how strong; the address's colour coding; the messages' marks;
/// the category's icon. « Sobre » (the default) and « Détaillé » set the five
/// at once (`Rows::SOBER`, `Rows::DETAILED`); nothing stores which. No setting
/// takes away the dot, the faded ink, the row's word, the hour, nor the signs
/// of usurped and unwanted mail.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Rows {
    /// "colour", "grey", "hidden".
    #[serde(default = "Rows::default_pictures")]
    pub pictures: String,
    /// The pictures' opacity, 0.6 to 1.0 by 0.1 (`Rows::opacity`).
    #[serde(default = "Rows::default_opacity")]
    pub opacity: f64,
    /// The colour of the address that received a message, an edge at the
    /// row's left, where the unified mailbox mixes addresses (« Codage couleur »).
    #[serde(default)]
    pub colour_coding: bool,
    /// Answered, attachment, followed and what it asks of you, as small icons.
    #[serde(default = "Rows::yes")]
    pub marks: bool,
    /// The category's icon before the subject, its name in a tooltip.
    #[serde(default)]
    pub category_icon: bool,
    /// Emoji taken out of the mail rows' subjects and names (`emoji::strip`);
    /// the message and its card keep them. Outside the presets.
    #[serde(default)]
    pub no_emoji: bool,
}

impl Rows {
    fn default_pictures() -> String {
        "grey".into()
    }

    fn default_opacity() -> f64 {
        0.8
    }

    fn yes() -> bool {
        true
    }

    /// The pictures' three ways.
    pub const PICTURES: [&'static str; 3] = ["colour", "grey", "hidden"];

    /// « Sobre »: black and white at 80 %, no colour coding, the marks, no category icon.
    pub fn sober() -> Rows {
        Rows { pictures: "grey".into(), opacity: 0.8, colour_coding: false, marks: true, category_icon: false, no_emoji: false }
    }

    /// « Détaillé »: in colour at 100 %, colour coding, the marks, the category's icon.
    pub fn detailed() -> Rows {
        Rows { pictures: "colour".into(), opacity: 1.0, colour_coding: true, marks: true, category_icon: true, no_emoji: false }
    }

    /// The pictures' way as one of `PICTURES`: an unknown word reads as the default.
    pub fn pictures(&self) -> &'static str {
        Rows::PICTURES.iter().copied().find(|p| *p == self.pictures.trim()).unwrap_or("grey")
    }

    /// The opacity brought into its range and onto its steps: 0.6 to 1.0 by 0.1.
    pub fn opacity(&self) -> f64 {
        let o = if self.opacity.is_finite() { self.opacity } else { 0.8 };
        (o.clamp(0.6, 1.0) * 10.0).round() / 10.0
    }

    /// Which preset the five settings equal: "sober", "detailed", or "" when set by hand.
    pub fn preset(&self) -> &'static str {
        let same = |p: &Rows| self.pictures() == p.pictures && (self.opacity() - p.opacity).abs() < 0.01 && self.colour_coding == p.colour_coding && self.marks == p.marks && self.category_icon == p.category_icon;
        if same(&Rows::sober()) {
            "sober"
        } else if same(&Rows::detailed()) {
            "detailed"
        } else {
            ""
        }
    }
}

impl Default for Rows {
    fn default() -> Rows {
        Rows::sober()
    }
}

impl Default for Reading {
    fn default() -> Reading {
        Reading { family: String::new(), size: Reading::default_size(), spacing: Reading::default_spacing(), emoji: String::new(), face: String::new() }
    }
}

/// Sioul's own spam filter (`[spam]`, docs/spam-filter.md): what it does with
/// each verdict, and how sure it must be. One filter for every account.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SpamSettings {
    /// An older Sioul's one choice, read until the matrix is first changed
    /// (`spam::Actions::of_mode`): "off", "say", "act".
    #[serde(default)]
    pub mode: Option<String>,
    /// What is done with probable spam, with a doubt, with probable ham:
    /// "move" (into the Junk folder on the server), "flag" (the review
    /// queue), "nothing". Unsaid: as `mode` said, else spam and doubts flagged.
    #[serde(default)]
    pub action_spam: Option<String>,
    #[serde(default)]
    pub action_unsure: Option<String>,
    #[serde(default)]
    pub action_ham: Option<String>,
    /// From this probability on, spam: 0.95 when unsaid.
    #[serde(default)]
    pub threshold_spam: Option<f32>,
    /// From this one on, unsure: 0.5 when unsaid, never above the other.
    #[serde(default)]
    pub threshold_unsure: Option<f32>,
    /// Trained again by itself, once a week, on the computer that made the
    /// table in use, when it is plugged in and idle (`sioul_learn::auto`):
    /// on when unsaid.
    #[serde(default)]
    pub train_by_itself: Option<bool>,
    /// This device trains its own filter and topics, once a week while it
    /// charges and is idle (`sioul_learn::auto`): on when unsaid, every
    /// device, phones included. This device's own, never shared (sioul-sync's
    /// `CONFIG_LOCAL`); the shared `train_by_itself` an older Sioul writes
    /// never decides it.
    #[serde(default)]
    pub train_here: Option<bool>,
    /// The networks the training's download may use, this device's own:
    /// "any" (unsaid), or "unmetered" (Wi-Fi or another network the system
    /// does not call metered). Never shared either.
    #[serde(default)]
    pub train_network: Option<String>,
    /// Proven mail your provider called spam (`spam::vouched`): "bring-back"
    /// (into the inbox as it arrives; unsaid), "mark" (left in the Junk
    /// folder, marked), "nothing".
    #[serde(default)]
    pub proven: Option<String>,
}

impl SpamSettings {
    /// What is done with proven mail your provider called spam (bring it back unless said).
    pub fn proven(&self) -> crate::spam::vouched::Proven {
        self.proven.as_deref().and_then(crate::spam::vouched::Proven::read).unwrap_or_default()
    }

    /// Whether the filter trains again by itself (on unless said otherwise).
    pub fn trains_by_itself(&self) -> bool {
        self.train_by_itself.unwrap_or(true)
    }

    /// Whether this device trains its own filter and topics: its own word,
    /// else on. Never the shared `train_by_itself`: an older device's switch
    /// would turn training off on every device that never set its own.
    pub fn trains_here(&self) -> bool {
        self.train_here.unwrap_or(true)
    }

    /// Whether the training's download may use a network the system calls
    /// metered (`Some(true)`), not (`Some(false)`), or does not say (`None`,
    /// taken as not metered): always, unless kept to unmetered networks.
    pub fn downloads_on(&self, metered: Option<bool>) -> bool {
        !(self.unmetered_only() && metered == Some(true))
    }

    /// The download kept to Wi-Fi or other unmetered networks.
    pub fn unmetered_only(&self) -> bool {
        self.train_network.as_deref().is_some_and(|n| n.trim().eq_ignore_ascii_case("unmetered"))
    }

    /// The matrix: each class's action as written, else as an older `mode`
    /// meant it, else spam and doubts flagged, nothing done with the rest.
    pub fn actions(&self) -> crate::spam::Actions {
        use crate::spam::{Action, Actions, Class};
        let base = self.mode.as_deref().and_then(Actions::of_mode).unwrap_or_default();
        [(Class::Spam, &self.action_spam), (Class::Unsure, &self.action_unsure), (Class::Ham, &self.action_ham)]
            .into_iter()
            .fold(base, |actions, (class, written)| match written.as_deref().and_then(Action::read) {
                Some(action) => actions.with(class, action),
                None => actions,
            })
    }

    /// The thresholds, spam then unsure: each between 0 and 1 (its default
    /// otherwise), the unsure one never above the other.
    pub fn thresholds(&self) -> (f32, f32) {
        let valid = |t: Option<f32>| t.filter(|t| t.is_finite() && (0.0..=1.0).contains(t));
        let spam = valid(self.threshold_spam).unwrap_or(crate::spam::THRESHOLD_SPAM);
        let unsure = valid(self.threshold_unsure).unwrap_or(crate::spam::THRESHOLD_UNSURE);
        (spam, unsure.min(spam))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct MailSettings {
    /// Folders shown by conversation, your answers from Sent among them.
    #[serde(default)]
    pub threads: bool,
    /// The mail filters, one list for every account, in their order
    /// (`[[mail.filter]]`, `rules::Filter`): one that does not read is left
    /// out alone (`rules::lenient`); written whole by `set_filters`.
    #[serde(default, rename = "filter", deserialize_with = "crate::rules::lenient")]
    pub filters: Vec<crate::rules::Filter>,
    /// When you say Spam, its list is left too if it offers one click
    /// (docs/client.md, "Unsubscribing"); unset, it is: `leave_on_spam`.
    #[serde(default)]
    pub leave_on_spam: Option<bool>,
    /// Pictures from Gravatar beside the people who write (`faces`), asked by
    /// their address's hash: on when unsaid.
    #[serde(default)]
    pub gravatar: Option<bool>,
    /// The networks pictures from the web come over (Gravatar's, a site's
    /// icon): "unmetered" (unsaid: Wi-Fi or another network the system does
    /// not call metered) or "any".
    #[serde(default)]
    pub pictures_network: Option<String>,
    /// The pictures of the network a message shows (docs/client.md,
    /// "Pictures"): "ask" (unsaid), "always" or "never". A tracking picture
    /// never shows; spam and forged mail ask under "always". An older Sioul
    /// ignores the key and shows no picture.
    #[serde(default)]
    pub images: Option<String>,
    /// The senders whose pictures come without asking ("Always for this
    /// sender"), by address, in lower case.
    #[serde(default)]
    pub images_from: Vec<String>,
}

impl TaskSettings {
    /// How a new task's domain is preset: as said, else the hours within its list.
    pub fn new_area(&self) -> crate::areas::NewTaskArea {
        self.new_area.as_deref().and_then(crate::areas::NewTaskArea::parse).unwrap_or_default()
    }
}

impl MailSettings {
    /// Whether saying Spam also leaves the message's list: on unless you said otherwise.
    pub fn leave_on_spam(&self) -> bool {
        self.leave_on_spam.unwrap_or(true)
    }

    /// Whether Gravatar is asked for people's pictures: on unless you said otherwise.
    pub fn gravatar(&self) -> bool {
        self.gravatar.unwrap_or(true)
    }

    /// The pictures of the network a message shows: "ask", "always" or "never".
    pub fn images(&self) -> &'static str {
        match self.images.as_deref().map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("always") => "always",
            Some(v) if v.eq_ignore_ascii_case("never") => "never",
            _ => "ask",
        }
    }

    /// Whether a sender's pictures come without asking, said for them alone.
    pub fn images_always_from(&self, address: &str) -> bool {
        let address = address.trim();
        !address.is_empty() && self.images_from.iter().any(|a| a.trim().eq_ignore_ascii_case(address))
    }

    /// Whether pictures from the web may come now, the network metered or not.
    pub fn pictures_on(&self, metered: bool) -> bool {
        !metered || self.pictures_network.as_deref().is_some_and(|n| n.trim().eq_ignore_ascii_case("any"))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TaskSettings {
    /// The list new tasks go into: "account/id".
    #[serde(default)]
    pub list: Option<String>,
    /// How a new task's domain is preset in its form: "hours" (unsaid) or
    /// "list" (`areas::NewTaskArea`). An older Sioul ignores the key.
    #[serde(default)]
    pub new_area: Option<String>,
    /// Minutes counted for a task without an estimate.
    #[serde(default)]
    pub estimate: Option<u32>,
    /// The kinds of task, as you named them (`[[tasks.kind]]`); Sioul's when unsaid.
    #[serde(rename = "kind", default)]
    pub kinds: Option<Vec<TaskKind>>,
    /// The calendar time blocks go into, "account/id" (docs/tasks.md, "Pinned
    /// to a time"); unsaid: "Planned tasks", made at first use with the task's list.
    #[serde(default)]
    pub blocks: Option<String>,
    /// An alarm in each block made or moved, five minutes before it; off when
    /// unsaid (Sioul reminds of blocks as of events; a phone would remind twice).
    #[serde(default)]
    pub block_alarms: bool,
    /// What « Par temps sec » means (`[tasks.dry]`, Tasks ⚙, conditions
    /// §1.2): each threshold unsaid takes its default. An older Sioul ignores
    /// the table.
    #[serde(default)]
    pub dry: DrySettings,
}

/// The thresholds of « Par temps sec », in whole numbers: a chance of rain
/// under `rain_chance` %, at most `rain_mm` mm falling in an hour, at least
/// `min_temperature` °C, gusts under `gusts` km/h (`conditions::DryLimits`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DrySettings {
    /// The chance of rain must be under it, percent (30 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub rain_chance: Option<u8>,
    /// The rain falling in an hour must be at most this, mm (0 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub rain_mm: Option<u32>,
    /// The temperature must be at least this, °C (3 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub min_temperature: Option<i32>,
    /// The gusts must be under this, km/h (40 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub gusts: Option<u32>,
}

/// The time to get to a place (`itinerary`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct TravelSettings {
    /// How the person usually goes (`anchors::Way`'s id: "walk", "bike", "car", "bus", "train",
    /// "other"). Unsaid, by a bus, a train or another way: no time is worked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    /// How much longer the way is than the straight line (1.5 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detour: Option<f64>,
    /// The share of its own way there and back under which a stop joins a trip (0.5 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<f64>,
    /// The minutes a stop that joins a trip adds to it at most (15 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub join_most: Option<u32>,
    /// Minutes kept to go to an errand's place, and as many to come back, where the task says
    /// none itself (20 when unsaid, 0 for none, 120 at most).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub unknown: Option<u32>,
    /// How many days an errand with no date waits for a trip that passes near it (7 when unsaid, 0
    /// for none, 30 at most).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub wait: Option<u32>,
    /// A trip on foot or by bicycle goes in dry weather alone, by the limits of `[tasks.dry]`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry: bool,
    /// A trip on foot or by bicycle goes in daylight alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daylight: bool,
    /// The speed of each way.
    #[serde(default, skip_serializing_if = "SpeedSettings::is_unsaid")]
    pub speed: SpeedSettings,
}

impl TravelSettings {
    /// `detour` as taken.
    pub fn detour(&self) -> f64 {
        self.detour.filter(|d| d.is_finite()).unwrap_or(crate::itinerary::DETOUR).clamp(1.0, 5.0)
    }
}

/// How fast the person goes, km/h (`[travel.speed]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpeedSettings {
    /// On foot (4 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub walk: Option<u32>,
    /// By bicycle (15 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub bike: Option<u32>,
    /// By car, door to door (25 when unsaid).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_number")]
    pub car: Option<u32>,
}

impl SpeedSettings {
    /// The speed of a way, said or not; a bus, a train and another way have none.
    pub fn of(&self, way: crate::anchors::Way) -> u32 {
        use crate::anchors::Way;
        match way {
            Way::Walk => self.walk.unwrap_or(4),
            Way::Bike => self.bike.unwrap_or(15),
            Way::Car => self.car.unwrap_or(25),
            Way::Bus | Way::Train | Way::Other => 0,
        }
    }

    fn is_unsaid(&self) -> bool {
        *self == SpeedSettings::default()
    }
}

/// A threshold as written by hand or by a later Sioul (review 20, R20-9.3): a
/// whole number, or a decimal one rounded (`rain_mm = 0.5`); anything else,
/// or a number out of the type's range, reads as unsaid, never failing the
/// whole settings file.
fn lenient_number<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: TryFrom<i64>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Whole(i64),
        Decimal(f64),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Number::deserialize(deserializer)? {
        Number::Whole(n) => T::try_from(n).ok(),
        Number::Decimal(x) if x.is_finite() && x.abs() < 1e12 => T::try_from(x.round() as i64).ok(),
        Number::Decimal(_) | Number::Other(_) => None,
    })
}

impl DrySettings {
    /// The limits these say, each unsaid one its default; out of range, the nearest bound.
    pub fn limits(&self) -> crate::conditions::DryLimits {
        let usual = crate::conditions::DryLimits::default();
        crate::conditions::DryLimits {
            rain_chance: self.rain_chance.map_or(usual.rain_chance, |v| v.min(100)),
            rain_mm: self.rain_mm.map_or(usual.rain_mm, |v| v.min(50) as f32),
            min_temperature: self.min_temperature.map_or(usual.min_temperature, |v| v.clamp(-30, 40) as f32),
            gusts: self.gusts.map_or(usual.gusts, |v| v.min(200) as f32),
        }
    }
}

impl TaskSettings {
    /// What « Par temps sec » means (`DrySettings::limits`).
    pub fn dry_limits(&self) -> crate::conditions::DryLimits {
        self.dry.limits()
    }
}

/// What a day holds, as the plan learns it from your days (docs/capacity.md).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct PlanningSettings {
    /// The days learned from, back from today: 28 when unsaid, 14 to 90.
    #[serde(default)]
    pub window_days: Option<u32>,
    /// Days kept even: no full day then an empty one (energy-limiting illness).
    #[serde(default)]
    pub even_days: bool,
    /// Where what a day holds starts: "as-now" (unsaid), "lighter", "much-lighter".
    #[serde(default)]
    pub start: Option<String>,
    /// Two slots of time for you a day, silent; on when unsaid.
    #[serde(default)]
    pub gain_slots: Option<bool>,
    /// How the plan follows changes: "adaptive" (unsaid), each change
    /// followed at once; "steady", today's order kept as first planned until
    /// the person plans again (`steady`, `today::Today::kept`, docs/tasks.md,
    /// "A steady plan"). An older Sioul ignores the key.
    #[serde(default)]
    pub pace: Option<String>,
    /// Where the person usually is outside their hours ("home", `me/<id>`; `[[window]] place` says
    /// it within them): what Now supposes then, never more (`whereabouts::Hours`). None: unsaid.
    #[serde(default)]
    pub outside_place: Option<String>,
}

impl PlanningSettings {
    pub fn window(&self) -> u32 {
        self.window_days.unwrap_or(crate::capacity::WINDOW_DEFAULT).clamp(crate::capacity::WINDOW_LEAST, crate::capacity::WINDOW_MOST)
    }

    pub fn start(&self) -> crate::capacity::Start {
        crate::capacity::Start::parse(self.start.as_deref().unwrap_or(""))
    }

    pub fn gain_slots(&self) -> bool {
        self.gain_slots.unwrap_or(true)
    }

    /// A steady plan (`pace = "steady"`): today's order kept as first planned.
    pub fn steady(&self) -> bool {
        self.pace.as_deref().is_some_and(|pace| pace.trim().eq_ignore_ascii_case("steady"))
    }
}

/// A kind of task, as you named it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TaskKind {
    /// Written in the task's concept: "call", "errand".
    pub id: String,
    /// Empty for Sioul's own kinds: named in your language.
    #[serde(default)]
    pub label: String,
}

/// Sioul's kinds, before you name your own.
fn default_kinds() -> Vec<TaskKind> {
    crate::tasks::KINDS.iter().map(|k| TaskKind { id: k.to_string(), label: String::new() }).collect()
}

impl Config {
    /// The kinds of task, id and name: yours as you named them, else Sioul's in your language.
    pub fn task_kinds(&self, tr: &crate::i18n::Translator) -> Vec<(String, String)> {
        self.tasks
            .kinds
            .clone()
            .unwrap_or_else(default_kinds)
            .into_iter()
            .filter(|k| crate::tasks::is_kind_id(&k.id))
            .map(|k| {
                let label = if k.label.trim().is_empty() { tr.text(&format!("task-kind-{}", k.id), None) } else { k.label.trim().to_string() };
                (k.id, label)
            })
            .collect()
    }
}

/// A kind renamed (`from` and `to`), taken away (`to` empty) or added (`from`
/// empty, `to` its name). Tasks keep the kind they have: taking a kind away
/// only takes it off the choices. The kinds are read under the file's lock,
/// which the sharing takes too, as the file holds them then: a kind another
/// device's change brought in meanwhile stays.
pub fn change_kind(path: &Path, from: &str, to: &str) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let config = if path.present() { Config::load(path)? } else { Config::default() };
        let mut kinds = config.tasks.kinds.clone().unwrap_or_else(default_kinds);
        let to = to.trim();
        if from.is_empty() {
            if to.is_empty() {
                return Ok(());
            }
            let taken: Vec<String> = kinds.iter().map(|k| k.id.clone()).collect();
            kinds.push(TaskKind { id: crate::projects::new_id(to, &taken), label: to.to_string() });
        } else if to.is_empty() {
            kinds.retain(|k| k.id != from);
        } else {
            let kind = kinds.iter_mut().find(|k| k.id == from).ok_or_else(|| format!("{from}: no such kind"))?;
            kind.label = to.to_string();
        }
        let mut doc = read_document(path)?;
        if !doc.contains_key("tasks") {
            doc["tasks"] = toml_edit::table();
        }
        let tasks = doc["tasks"].as_table_mut().ok_or_else(|| format!("{}: tasks is not a table", path.display()))?;
        if kinds.is_empty() {
            tasks["kind"] = toml_edit::value(toml_edit::Array::new());
        } else {
            let mut list = toml_edit::ArrayOfTables::new();
            for kind in &kinds {
                let mut table = toml_edit::Table::new();
                table["id"] = toml_edit::value(kind.id.as_str());
                if !kind.label.is_empty() {
                    table["label"] = toml_edit::value(kind.label.as_str());
                }
                list.push(table);
            }
            tasks["kind"] = Item::ArrayOfTables(list);
        }
        write_document(path, &doc)
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct AgendaSettings {
    /// The hour the day planning opens on.
    #[serde(default)]
    pub day_start: Option<u32>,
    /// The calendars subscribed by their web address (18 November 2026,
    /// `subscribed`): `[agenda.subscriptions."<id>"]`, the address and what
    /// the calendar is, typed once and carried with the settings, one entry
    /// per field; each device fetches it by itself into
    /// `calendars/subscribed/<id>/`, which the sharing never carries. An
    /// entry that does not read is passed over (`subscribed::entries`).
    #[serde(default, deserialize_with = "crate::subscribed::entries")]
    pub subscriptions: std::collections::BTreeMap<String, crate::subscribed::Subscription>,
    /// Where a new event goes ("account/id"), Agenda ⚙; unset: the
    /// first calendar that takes events, as before (`agenda::default_calendar`).
    #[serde(default)]
    pub calendar: Option<String>,
    /// Minutes you keep between two events, Agenda ⚙ (22 October
    /// 2026): closer, they are said too close (`overlaps`); unset, none.
    #[serde(default)]
    pub between: Option<u32>,
    /// The time zone to show and enter times in, Settings ▸ Hours since 24 November 2026 (Agenda ⚙ from 30 October
    /// 2026): a name of the time zone database ("America/New_York"); unset,
    /// this device's own, followed as it changes (`zone::current`). This
    /// device's own, never shared (sioul-sync's `CONFIG_LOCAL`).
    #[serde(default)]
    pub time_zone: Option<String>,
    /// What each agenda is, as you said it (Agenda ⚙, 4 November 2026):
    /// `[agenda.calendars."<account>/<id>"]`, whose it is, what it is for,
    /// when it reaches you, what you may do with it; only what you said,
    /// the rest by default (`agendas`). It travels with the settings, one
    /// entry per field; a Sioul before skips it.
    #[serde(default)]
    pub calendars: std::collections::BTreeMap<String, crate::agendas::Said>,
    /// Which agendas warn when their events overlap, as you ticked them:
    /// `"<a>|<b>" = true`, the two places sorted, an agenda with itself
    /// `"<a>|<a>"`; unsaid, the defaults (`agendas::Matrix`).
    #[serde(default)]
    pub overlaps: std::collections::BTreeMap<String, bool>,
    /// Where your stand-ins of a child's events go, by kind ("dentist" =
    /// `<account>/<id>`); unsaid, your personal agenda (`holders`).
    #[serde(default)]
    pub stand_ins: std::collections::BTreeMap<String, String>,
    /// A follow-up task after a held event of a kind with a rhythm
    /// ("Book Tom's next dentist appointment"): on unless said off.
    #[serde(default)]
    pub follow_ups: Option<bool>,
    /// Months between such events, by kind; unsaid, the kind's own (the
    /// dentist six, a check-up twelve), 0 none.
    #[serde(default)]
    pub rhythms: std::collections::BTreeMap<String, u32>,
    /// Named sets of agendas for the filter (`[agenda.sets."<name>"]`, `agendas::Set`).
    #[serde(default)]
    pub sets: std::collections::BTreeMap<String, crate::agendas::Set>,
    /// Your availability as one share, as Sioul wrote it until 5 November
    /// 2026 (`[agenda.availability]`): read once and made an availability
    /// (`migrate_availability`), then taken out.
    #[serde(default)]
    pub availability: Option<crate::availability::Single>,
    /// What you give of your time, and to whom (`[[agenda.availabilities]]`,
    /// `availability`): each with its agendas, words, shares and mirrors.
    #[serde(default)]
    pub availabilities: Vec<crate::availability::Availability>,
    /// The accounts whose server Sioul tells your working hours (Settings ▸
    /// Hours), for its free/busy (`availability::working_hours`, written as
    /// Nextcloud's own settings page does): off at first, by account id.
    #[serde(default)]
    pub send_hours: Vec<String>,
    /// Set once every availability's horizon of before was carried to a year
    /// (`migrate_horizons`, settings' format 5): travels with the settings, so
    /// that no device carries it again. An older Sioul passes over it.
    #[serde(default)]
    pub year_ahead: bool,
    /// Minutes a new event lasts when made from the agenda's timeline or its
    /// form, Agenda ⚙ (5 November 2026); unset, 30.
    #[serde(default)]
    pub new_event: Option<u32>,
    /// Addresses suggested while a place is typed, from the network (the
    /// Base Adresse Nationale in France, else Photon), Agenda ⚙
    /// (5 November 2026); unset, on. Places you used before are suggested
    /// either way, from this device alone.
    #[serde(default)]
    pub suggest_addresses: Option<bool>,
}

impl AgendaSettings {
    /// Whether follow-up tasks are made: on unless you said off.
    pub fn follow_ups(&self) -> bool {
        self.follow_ups.unwrap_or(true)
    }

    /// Months between a kind's events, for its follow-up; none, no follow-up.
    pub fn rhythm(&self, kind: crate::holders::Kind) -> Option<u32> {
        self.rhythms.get(kind.id()).copied().or_else(|| kind.rhythm()).filter(|m| *m > 0)
    }

    /// The time kept between two events: yours, else none.
    pub fn between(&self) -> u32 {
        self.between.unwrap_or(0).min(24 * 60)
    }

    /// Whether what is typed in a place is sent to suggest addresses: on unless you said off.
    pub fn suggests_addresses(&self) -> bool {
        self.suggest_addresses.unwrap_or(true)
    }

    /// How long a new event lasts: yours, else 30 minutes; 5 minutes to a day.
    pub fn new_event_minutes(&self) -> u32 {
        self.new_event.unwrap_or(30).clamp(5, 24 * 60)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct MapSettings {
    /// Raster tiles, "https://…/{z}/{x}/{y}.png"; OpenStreetMap's when unset.
    #[serde(default)]
    pub tiles: Option<String>,
    /// Postal addresses may be sent to OpenStreetMap's geocoder, once each, to place contacts.
    #[serde(default)]
    pub geocode: bool,
    /// The map's search service, for the contacts' map and a lookup's
    /// (`mapsearch`): unset, OpenStreetMap's Nominatim; "none", neither asks.
    #[serde(default)]
    pub search: Option<String>,
}

/// How the contacts read phone numbers (docs/client.md, "Duplicates").
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ContactSettings {
    /// The country of numbers written without one, by its ISO code ("FR"),
    /// to compare "04 65…" with "+33 4 65…"; unset: the system's locale's,
    /// else Sioul's language's (`phones::chosen`).
    #[serde(default)]
    pub region: Option<String>,
    /// What you said of each address book (`[contacts.books."<account>/<id>"]`,
    /// Contacts ⚙ ▸ Address books): only what you said, the rest by default.
    /// It travels with the settings, so that every device agrees.
    #[serde(default)]
    pub books: std::collections::BTreeMap<String, BookSaid>,
    /// Where a new contact goes ("account/id"), Contacts ⚙ (28 November
    /// 2026), as Agenda ⚙ says it for events (`agenda.calendar`) and Tasks ⚙
    /// for tasks (`tasks.list`); unset, as before: the book the list shows
    /// alone, else the last one used here, else the first
    /// (`contacts::book_for_new`). A Sioul before it passes over the key.
    #[serde(default)]
    pub book: Option<String>,
    /// Public services' hours looked up by themselves (Contacts ⚙, decided 15
    /// December 2026): the one switch of the presets H.1 to H.4
    /// (`wiring::declare::PUBLIC_HOURS_PRESETS`); on unless said. It travels
    /// with the settings; a Sioul before it passes over the key.
    #[serde(default)]
    pub public_hours: Option<bool>,
}

impl ContactSettings {
    /// Whether public services' hours are looked up by themselves: on unless you said otherwise.
    pub fn public_hours(&self) -> bool {
        self.public_hours.unwrap_or(true)
    }
}

/// What you said of one address book.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct BookSaid {
    /// "Its groups decide who may reach me", as you set it for `writers`
    /// (`addressbooks::groups_count`); unsaid, on for a book only you can
    /// write, off for one someone else can write.
    #[serde(default)]
    pub groups: Option<bool>,
    /// Who else could write the book when you said it: when they change,
    /// what you said no longer holds, and the default comes back.
    #[serde(default)]
    pub writers: Vec<String>,
}

/// Paper letters (docs/porch.md): the folder their scans arrive in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct LetterSettings {
    /// Unset: `inbox` in the letters' folder (`letters/inbox` in the notes folder before the move).
    #[serde(default)]
    pub inbox: Option<String>,
    /// The letters' folder, its scans filed by year (`letters.folder`, this
    /// device's own, never shared); read once Sioul's lists left the notes
    /// folder. Unset: `Letters` in the documents folder (`storage::default_letters`).
    #[serde(default)]
    pub folder: Option<String>,
    /// A written letter's country format when it names none (Letters ▸ ⚙,
    /// docs/letters.md): "fr", "us", "us-modified". Unset: France's. An older Sioul passes it over.
    #[serde(default)]
    pub format: Option<String>,
    /// A written letter's envelope when it names none: "dl", "c5", "us10",
    /// "none", or one of `envelopes`. Unset: the format's own.
    #[serde(default)]
    pub envelope: Option<String>,
    /// Your own window envelopes, measured on a test sheet
    /// (`letter::own`): `[letters.envelopes.<id>]`. An older Sioul passes them over.
    #[serde(default)]
    pub envelopes: std::collections::BTreeMap<String, crate::letter::own::OwnEnvelope>,
    /// What follows the sender's address on a written letter: "phone",
    /// "email". Unset: the e-mail address alone.
    #[serde(default)]
    pub from_shows: Option<Vec<String>>,
}

/// Papers (docs/papers.md).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct PaperSettings {
    /// The papers' folder (`papers.folder`, this device's own, never
    /// shared); read once Sioul's lists left the notes folder. Unset:
    /// `Papers` in the documents folder (`storage::default_papers`).
    #[serde(default)]
    pub folder: Option<String>,
}

/// Notes, papers and letters as plain files on the person's server
/// (`[plain]`; `sioul_sync::plain`, the window's `plainsync`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct PlainSettings {
    /// How they go where no sync app carries them (`plain.carry`, this
    /// device's own): "plain", as plain files on the server; "sealed", in
    /// the sharing between devices (its parts Notes and Papers). Unset:
    /// plain, but on a device that shared its notes or papers sealed before
    /// this setting came, which is set to "sealed" once (the window's
    /// `plainsync::settle`): nothing it did changes by itself.
    #[serde(default)]
    pub carry: Option<String>,
    /// The account whose server keeps them (`plain.account`, this device's
    /// own): a Nextcloud's contacts and calendars account. Unset: none, and
    /// nothing goes.
    #[serde(default)]
    pub account: Option<String>,
    /// Their folders there, by their paths among the account's files
    /// (`plain.notes`, `plain.papers`, `plain.letters`, travelling with the
    /// settings so that every device uses the same): unset or blank, "Notes"
    /// (Nextcloud Notes' own), "Papers" and "Letters".
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub papers: Option<String>,
    #[serde(default)]
    pub letters: Option<String>,
}

impl PlainSettings {
    /// Whether they go as plain files (else sealed, in the sharing).
    pub fn plain(&self) -> bool {
        self.carry.as_deref() != Some("sealed")
    }

    /// Whether the folder there of `kind` was typed in Settings ▸ Sharing:
    /// only then may Sioul make it there (the hard rule of 3 December 2026).
    pub fn typed(&self, kind: &str) -> bool {
        let said = match kind {
            "notes" => &self.notes,
            "papers" => &self.papers,
            "letters" => &self.letters,
            _ => return false,
        };
        said.as_deref().is_some_and(|p| !p.trim().trim_matches(['/', '\\']).is_empty())
    }

    /// The folder there of "notes", "papers" or "letters", its path among
    /// the account's files; none for another kind, or a path that would
    /// leave them ("..").
    pub fn place(&self, kind: &str) -> Option<String> {
        let (said, default) = match kind {
            "notes" => (&self.notes, "Notes"),
            "papers" => (&self.papers, "Papers"),
            "letters" => (&self.letters, "Letters"),
            _ => return None,
        };
        let said = said.as_deref().map(|p| p.trim().replace('\\', "/")).filter(|p| !p.trim_matches('/').is_empty()).unwrap_or_else(|| default.to_string());
        let parts: Vec<&str> = said.split('/').filter(|part| !part.is_empty()).collect();
        (!parts.iter().any(|part| *part == ".." || *part == ".")).then(|| parts.join("/"))
    }
}

/// Supplies (docs/supplies.md): the Supplies page's own setting, behind its ⚙.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SupplySettings {
    /// The task list the tasks to resupply go to ("account/id", `supplies.list`);
    /// unset: as Health's errands choose theirs (`supplies::resupply_list`).
    #[serde(default)]
    pub list: Option<String>,
    /// "Compare prices": the address opened in the browser for a product's
    /// EAN, `{ean}` standing for it (`supplies.compare`); unset: `COMPARE`.
    #[serde(default)]
    pub compare: Option<String>,
    /// The supplies' own fields (`[supplies.field.<id>]`), as the clients'
    /// records define theirs (`clients::template::FieldDef`, docs/clients.md):
    /// a name, a type, a place, and the version it was added or removed at.
    #[serde(default, deserialize_with = "crate::clients::template::lenient_map")]
    pub field: std::collections::BTreeMap<String, crate::clients::template::FieldDef>,
    /// The fields' version, raised at each of their changes.
    #[serde(default)]
    pub fields_version: u32,
}

impl SupplySettings {
    /// "Compare prices" by default: Google Shopping's search (checked 5 December
    /// 2026: Google sends a browser on to its Shopping tab, `udm=28`).
    pub const COMPARE: &'static str = "https://www.google.com/search?tbm=shop&q={ean}";

    /// The address that compares prices for `ean`: the setting's, else
    /// `COMPARE`, `{ean}` replaced (put at the end when it lacks one).
    pub fn compare_address(&self, ean: &str) -> String {
        let template = self.compare.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(SupplySettings::COMPARE);
        let ean: String = ean.chars().filter(char::is_ascii_digit).collect();
        if template.contains("{ean}") { template.replace("{ean}", &ean) } else { format!("{template}{ean}") }
    }

    /// The fields shown, in their order: not removed.
    pub fn fields(&self) -> Vec<(&String, &crate::clients::template::FieldDef)> {
        let mut out: Vec<_> = self.field.iter().filter(|(_, f)| f.removed == 0).collect();
        out.sort_by_key(|(id, f)| (f.place, (*id).clone()));
        out
    }
}

/// Reminders before dates (docs/reminders.md): one quiet notification each, never again.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ReminderSettings {
    /// Events told at the end of the working day before: no longer read
    /// since 13 November 2026 (the notifications' decision 3: the agenda
    /// leaves the notifications); kept so that a configuration saying it reads.
    #[serde(default = "yes")]
    pub events: bool,
    /// A date asked: so many working days before, when work starts; 0 for none.
    #[serde(default = "two")]
    pub asked_days: u32,
    /// A payment planned: so many working days before, when work starts; 0 for none.
    #[serde(default = "two")]
    pub payment_days: u32,
    /// A wait after a step done (an answer due), once it is over.
    #[serde(default = "yes")]
    pub waits: bool,
    /// What sites notified, gathered in one notification at set times (a site
    /// in real time, and a call, come at once).
    #[serde(default = "yes")]
    pub gather: bool,
    /// The times of the gathered notification: "09:00"; unsaid, three a day.
    #[serde(default)]
    pub gathered: Option<Vec<String>>,
    /// Doses reminded during sleep, when nothing else disturbs (docs/health.md):
    /// you set their times, a dose at 05:00 is meant to wake you. Off, they
    /// wait for waking. The matrix's cell now (`[attention] doses`), read from
    /// here once to seed it while no `[attention]` is written.
    #[serde(default = "yes")]
    pub doses_in_sleep: bool,
    /// Minutes before an event, counted before its margin "before" (getting
    /// ready, getting there), its reminder; 0 for none. Each event may say its
    /// own (`X-SIOUL-REMIND`, docs/reminders.md).
    #[serde(default = "fifteen")]
    pub before_event: u32,
    /// New mail notified, once per batch, at the times it may come (docs/porch.md, "Notifications").
    #[serde(default = "yes")]
    pub mail: bool,
    /// Newsletters among it (the Filed lane's lists); automatic senders (a bill from no-reply) are.
    #[serde(default)]
    pub mail_newsletters: bool,
    /// Every other key of `[reminders]`: the automatic reminders' own tables,
    /// `[reminders.<preset>]` with `on`, `lead` and `how` (`remindpresets`),
    /// read after the keys above; and whatever a newer Sioul writes there,
    /// kept as it is. An older Sioul reads past them.
    #[serde(flatten)]
    pub presets: toml::Table,
}

impl ReminderSettings {
    /// When sites' notifications are gathered: yours, else 9:00, 13:00 and 18:00
    /// (three a day helped most in a field trial: Fitz et al. 2019).
    pub fn gathered_times(&self) -> Vec<String> {
        self.gathered.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| ["09:00", "13:00", "18:00"].iter().map(|t| t.to_string()).collect())
    }
}

impl Default for ReminderSettings {
    fn default() -> Self {
        ReminderSettings { events: true, asked_days: 2, payment_days: 2, waits: true, gather: true, gathered: None, doses_in_sleep: true, before_event: 15, mail: true, mail_newsletters: false, presets: toml::Table::new() }
    }
}

fn two() -> u32 {
    2
}

fn fifteen() -> u32 {
    15
}

/// What GitHub brings, once asked; its token is in the keyring.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GithubSettings {
    #[serde(default)]
    pub enabled: bool,
    /// Issues and pull requests assigned to you.
    #[serde(default = "yes")]
    pub assigned: bool,
    /// Pull requests whose review is asked of you.
    #[serde(default = "yes")]
    pub reviews: bool,
    /// What you opened.
    #[serde(default)]
    pub created: bool,
    /// Where you are mentioned.
    #[serde(default)]
    pub mentioned: bool,
}

fn yes() -> bool {
    true
}

/// Where the extensions' list is read (`[extensions]`, docs/extensions.md).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ExtensionSettings {
    /// The manifest's address: `https://…`, or a file on this device (a path
    /// or `file://…`), for trials. Read only once the person said on this
    /// device that they trust it (`extensions::state::State::source`), and
    /// from its own host alone (`extensions::origin`). None: the repository's.
    /// This device's own (`CONFIG_LOCAL`).
    #[serde(default)]
    pub manifest: Option<String>,
    /// The private lists this device reads beside the repository's
    /// (`[extensions] private_lists = ["https://…"]`, docs/extensions.md, "Private
    /// lists"): each the address of a list of extensions that the
    /// repository's list does not hold, pasted by the person on Settings ▸
    /// Extensions. Read only once the person said on this device that they
    /// trust it (`extensions::state::State::lists`), from its own host alone,
    /// each with a serial of its own. This device's own (`CONFIG_LOCAL`): each
    /// device is given the address and trusts it apart. Read leniently: an
    /// entry that is no text is passed over, never the configuration refused.
    #[serde(default, deserialize_with = "extension_private_lists")]
    pub private_lists: Vec<String>,
    /// The calendar each agenda an extension brings goes into
    /// (`[extensions.calendars]`, `"<extension>/<agenda>" = "<account>/<id>"`):
    /// a calendar of the person's own, chosen in Settings ▸ Extensions; an
    /// ordinary shared setting, so that every device that runs the extension
    /// writes into the same one. Read leniently: an entry that is no text is
    /// passed over, never the configuration refused.
    #[serde(default, deserialize_with = "extension_calendars")]
    pub calendars: std::collections::BTreeMap<String, String>,
    /// Whether each agenda an extension brings counts as the person's own busy
    /// time (`[extensions.busy]`, `"<extension>/<agenda>" = true/false`): the
    /// door writes `TRANSP:OPAQUE` when it does, `TRANSPARENT` otherwise. The
    /// person's per-agenda choice, chosen in Settings ▸ Extensions beside the
    /// calendar; an ordinary shared setting, like the calendar choice, so that
    /// every device writes the same transparency. An agenda not named here
    /// falls back to the extension's suggestion (`AgendaReply::busy`): Planity
    /// on, a pupil's Skolengo off. Read leniently: an entry that is no boolean
    /// is passed over, never the configuration refused.
    #[serde(default, deserialize_with = "extension_busy")]
    pub busy: std::collections::BTreeMap<String, bool>,
    /// The address book each set of contacts an extension brings goes into
    /// (`[extensions.addressbooks]`, `"<extension>/<set>" = "<account>/<id>"`):
    /// one of the person's own that can be written, chosen in Settings ▸
    /// Extensions as an agenda's calendar is; an ordinary shared setting, so
    /// that every device that runs the extension writes into the same one.
    /// Read leniently, as the calendars are.
    #[serde(default, deserialize_with = "extension_calendars")]
    pub addressbooks: std::collections::BTreeMap<String, String>,
    /// Whether the people of each set of contacts an extension brings are the
    /// person's clients (`[extensions.clients]`, `"<extension>/<set>" =
    /// false` for "They are not my clients"), keyed as an agenda's calendar;
    /// a set not named here follows the extension's own word
    /// (`ContactSet::clients`, docs/clients.md). Read leniently, as `busy`.
    #[serde(default, deserialize_with = "extension_busy")]
    pub clients: std::collections::BTreeMap<String, bool>,
    /// The task list each set of tasks an extension brings goes into
    /// (`[extensions.lists]`, `"<extension>/<set>" = "<account>/<id>"`): one
    /// of the person's own that can be written and keeps Sioul's lines,
    /// chosen in Settings ▸ Extensions as an agenda's calendar is; a set not
    /// named here is not brought. An ordinary shared setting, so that every
    /// device that runs the extension writes into the same list; a device
    /// before it keeps the table as it is. Read leniently, as the calendars are.
    #[serde(default, deserialize_with = "extension_calendars")]
    pub lists: std::collections::BTreeMap<String, String>,
    /// The bank account card each account an extension brings goes into
    /// (`[extensions.accounts]`, `"<extension>/<account>" = "<card id>"`),
    /// chosen in Settings ▸ Extensions as a task list is; an account not
    /// named here is not taken in. An ordinary shared setting, so that every
    /// device writes into the same card; a device before it keeps the table
    /// as it is. Read leniently, as the calendars are.
    #[serde(default, deserialize_with = "extension_calendars")]
    pub accounts: std::collections::BTreeMap<String, String>,
    /// The people let go from the sets of contacts that let go of deleted
    /// cards (`[extensions.let_go]`, `"<mark>" = true`, one key per person, so
    /// that two devices letting go at once keep both): each the mark of a card
    /// the person deleted in Sioul, a hash of the extension's id, the set's and
    /// the person's (for GitHub, the account's number), never their name. The
    /// door never makes or binds them again, on any device
    /// (`cards::let_go_of_removed`, `cards::take_with`). A shared setting;
    /// kept when the extension is removed. Read leniently: an entry that is
    /// no `true` is passed over.
    #[serde(default, deserialize_with = "extension_let_go")]
    pub let_go: std::collections::BTreeSet<String>,
    /// The extensions the person let act on their service
    /// (`[extensions.writes]`, `"<extension>" = true`): only then does the
    /// window offer its acts (`Offer::acts`: finalize, delete a draft there),
    /// each one the person's own press, and only then is an act's call made.
    /// Off by default: an extension reads alone, whatever its sign-in's token
    /// could do. A shared setting, so that every device says the same. Read
    /// leniently: an entry that is no `true` is off.
    #[serde(default, deserialize_with = "extension_let_go")]
    pub writes: std::collections::BTreeSet<String>,
}

/// Whether the person let the extension `id` act on their service
/// (`[extensions.writes]`), written in the shared settings: off takes the
/// key out. Under the file's lock.
pub fn set_extension_writes(path: &Path, id: &str, on: bool) -> Result<(), String> {
    edit_extension_map(path, "writes", |map| {
        if on {
            map.insert(id, value(true));
        } else {
            map.remove(id);
        }
    })
}

/// `[extensions] private_lists`, its texts alone, trimmed, each once, in their order.
fn extension_private_lists<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let found: toml::Value = serde::Deserialize::deserialize(d)?;
    let mut lists: Vec<String> = Vec::new();
    for address in found.as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(str::trim).filter(|a| !a.is_empty()) {
        if !lists.iter().any(|l| l == address) {
            lists.push(address.to_string());
        }
    }
    Ok(lists)
}

/// A private list's address added to this device's `[extensions] private_lists`
/// (Settings ▸ Extensions, once the person trusted it), at the end, once.
/// Under the file's lock.
pub fn add_extension_list(path: &Path, address: &str) -> Result<(), String> {
    edit_private_lists(path, |lists| {
        let address = address.trim();
        if !address.is_empty() && !lists.iter().any(|l| l.as_str().map(str::trim) == Some(address)) {
            lists.push(address);
        }
    })
}

/// A private list's address taken out of this device's `[extensions] private_lists`
/// ("Forget this list"). Under the file's lock.
pub fn forget_extension_list(path: &Path, address: &str) -> Result<(), String> {
    edit_private_lists(path, |lists| lists.retain(|l| l.as_str().map(str::trim) != Some(address.trim())))
}

/// `[extensions] private_lists` changed in place, under the file's lock; an empty one taken out.
fn edit_private_lists(path: &Path, change: impl FnOnce(&mut Array)) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if !doc.contains_key("extensions") {
            let mut table = Table::new();
            table.set_implicit(true);
            doc["extensions"] = Item::Table(table);
        }
        let extensions = doc["extensions"].as_table_mut().ok_or_else(|| format!("{}: extensions is not a table", path.display()))?;
        let mut lists = extensions.get("private_lists").and_then(Item::as_array).cloned().unwrap_or_default();
        change(&mut lists);
        if lists.is_empty() {
            extensions.remove("private_lists");
        } else {
            extensions.insert("private_lists", value(lists));
        }
        write_document(path, &doc)
    })
}

/// `[extensions.let_go]`, its keys whose value is `true`.
fn extension_let_go<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeSet<String>, D::Error> {
    let found: toml::Value = serde::Deserialize::deserialize(d)?;
    Ok(found.as_table().map(|t| t.iter().filter(|(_, v)| v.as_bool() == Some(true)).map(|(k, _)| k.clone()).collect()).unwrap_or_default())
}

/// A person let go (`mark`, their card's), kept in the shared settings: one
/// key of its own, written whatever this device knows of the set. Under the file's lock.
pub fn add_let_go(path: &Path, mark: &str) -> Result<(), String> {
    edit_extension_map(path, "let_go", |marks| {
        if !marks.contains_key(mark) {
            marks.insert(mark, value(true));
        }
    })
}

/// `[extensions.calendars]` or `[extensions.addressbooks]`, its texts alone.
fn extension_calendars<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<String, String>, D::Error> {
    let found: toml::Value = serde::Deserialize::deserialize(d)?;
    Ok(found.as_table().map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().to_string()))).filter(|(_, v)| !v.is_empty()).collect()).unwrap_or_default())
}

/// `[extensions.busy]`, its booleans alone.
fn extension_busy<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<String, bool>, D::Error> {
    let found: toml::Value = serde::Deserialize::deserialize(d)?;
    Ok(found.as_table().map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_bool()?))).collect()).unwrap_or_default())
}

/// The key of an agenda's calendar in `[extensions.calendars]`.
pub fn extension_calendar_key(extension: &str, agenda: &str) -> String {
    format!("{extension}/{agenda}")
}

/// The calendar an extension's agenda goes into (`place`, "account/id"),
/// written in the shared settings; "" takes it out. Under the file's lock.
pub fn set_extension_calendar(path: &Path, extension: &str, agenda: &str, place: &str) -> Result<(), String> {
    edit_extension_map(path, "calendars", |calendars| {
        let key = extension_calendar_key(extension, agenda);
        if place.trim().is_empty() {
            calendars.remove(&key);
        } else {
            calendars.insert(&key, value(place.trim()));
        }
    })
}

/// Whether an extension's agenda counts as the person's own busy time, written
/// in the shared settings (`[extensions.busy]`, same key as its calendar):
/// always an explicit boolean, so every device writes the same transparency;
/// an agenda never set falls back to the extension's suggestion. Under the
/// file's lock.
pub fn set_extension_busy(path: &Path, extension: &str, agenda: &str, counts: bool) -> Result<(), String> {
    edit_extension_map(path, "busy", |busy| {
        busy.insert(&extension_calendar_key(extension, agenda), value(counts));
    })
}

/// The address book an extension's set of contacts goes into (`place`,
/// "account/id"), written in the shared settings (`[extensions.addressbooks]`,
/// keyed as a calendar is); "" takes it out. Under the file's lock.
pub fn set_extension_book(path: &Path, extension: &str, set: &str, place: &str) -> Result<(), String> {
    edit_extension_map(path, "addressbooks", |books| {
        let key = extension_calendar_key(extension, set);
        if place.trim().is_empty() {
            books.remove(&key);
        } else {
            books.insert(&key, value(place.trim()));
        }
    })
}

/// Whether the people of an extension's set are the person's clients,
/// written in the shared settings (`[extensions.clients]`, keyed as a
/// calendar is): false is "They are not my clients"; true takes that back.
/// Under the file's lock.
pub fn set_extension_clients(path: &Path, extension: &str, set: &str, clients: bool) -> Result<(), String> {
    edit_extension_map(path, "clients", |map| {
        let key = extension_calendar_key(extension, set);
        if clients {
            map.remove(&key);
        } else {
            map.insert(&key, value(false));
        }
    })
}

/// The task list an extension's set of tasks goes into (`place`,
/// "account/id"), written in the shared settings (`[extensions.lists]`,
/// keyed as a calendar is); "" takes it out: the set is not brought. Under the file's lock.
pub fn set_extension_list(path: &Path, extension: &str, set: &str, place: &str) -> Result<(), String> {
    edit_extension_map(path, "lists", |lists| {
        let key = extension_calendar_key(extension, set);
        if place.trim().is_empty() {
            lists.remove(&key);
        } else {
            lists.insert(&key, value(place.trim()));
        }
    })
}

/// The bank account card an extension's account goes into (`card`, its id
/// among the ledger's bank accounts), written in the shared settings
/// (`[extensions.accounts]`, keyed as a calendar is); "" takes it out: the
/// account is not taken in. Under the file's lock.
pub fn set_extension_account(path: &Path, extension: &str, set: &str, card: &str) -> Result<(), String> {
    edit_extension_map(path, "accounts", |accounts| {
        let key = extension_calendar_key(extension, set);
        if card.trim().is_empty() {
            accounts.remove(&key);
        } else {
            accounts.insert(&key, value(card.trim()));
        }
    })
}

/// Everything chosen for an extension taken out of the shared settings
/// (Remove, its lessons taken out): its calendars, its busy choices, its
/// address books, its task lists, its accounts' cards and its leave to act on
/// the service. Another device that still runs it then writes nothing until a
/// calendar, an address book, a list or a card is chosen again.
pub fn forget_extension(path: &Path, extension: &str) -> Result<(), String> {
    forget_extension_maps(path, extension, &["calendars", "busy", "addressbooks", "clients", "lists", "accounts"])?;
    set_extension_writes(path, extension, false)
}

/// The address books, task lists and cards chosen for an extension's sets
/// taken out of the shared settings alone (Remove, whether or not its
/// lessons stay: its contacts, its tasks and its lines always stay where they are).
pub fn forget_extension_books(path: &Path, extension: &str) -> Result<(), String> {
    forget_extension_maps(path, extension, &["addressbooks", "lists", "accounts"])?;
    // Its leave to act on the service goes with it: installed again, it reads alone.
    set_extension_writes(path, extension, false)
}

fn forget_extension_maps(path: &Path, extension: &str, maps: &[&str]) -> Result<(), String> {
    let prefix = format!("{extension}/");
    for which in maps {
        edit_extension_map(path, which, |map| {
            let gone: Vec<String> = map.iter().map(|(k, _)| k.to_string()).filter(|k| k.starts_with(&prefix)).collect();
            for key in gone {
                map.remove(&key);
            }
        })?;
    }
    Ok(())
}

/// One sub-table of `[extensions]` (`calendars`, `busy`, `addressbooks` or `lists`)
/// changed in place, under the file's lock; an empty one taken out.
fn edit_extension_map(path: &Path, which: &str, change: impl FnOnce(&mut Table)) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if !doc.contains_key("extensions") {
            let mut table = Table::new();
            table.set_implicit(true);
            doc["extensions"] = Item::Table(table);
        }
        let extensions = doc["extensions"].as_table_mut().ok_or_else(|| format!("{}: extensions is not a table", path.display()))?;
        if !extensions.contains_key(which) {
            extensions.insert(which, Item::Table(Table::new()));
        }
        let map = extensions.get_mut(which).and_then(Item::as_table_mut).ok_or_else(|| format!("{}: extensions.{which} is not a table", path.display()))?;
        change(map);
        if map.is_empty() {
            extensions.remove(which);
        }
        write_document(path, &doc)
    })
}

/// The extensions' repository's manifest, when the configuration names none.
pub const EXTENSIONS_MANIFEST: &str = "https://raw.githubusercontent.com/aurelienpierre/sioul-extensions/main/manifest.toml";

impl ExtensionSettings {
    /// The manifest's address: the one set, else the repository's.
    pub fn manifest_address(&self) -> &str {
        self.manifest.as_deref().map(str::trim).filter(|m| !m.is_empty()).unwrap_or(EXTENSIONS_MANIFEST)
    }

    /// Whether an agenda counts as the person's own busy time: the person's
    /// choice (`[extensions.busy]`) when they made one, else the extension's
    /// `suggestion` (`AgendaReply::busy`).
    pub fn busy_for(&self, extension: &str, agenda: &str, suggestion: bool) -> bool {
        self.busy.get(&extension_calendar_key(extension, agenda)).copied().unwrap_or(suggestion)
    }
}

/// What an AI agent connected to `sioul mcp` may use, beyond reading and
/// adding (`[mcp]`, docs/mcp.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct McpSettings {
    /// Whether what the person has not set opens to agents (the owner's rule
    /// 5 of 15 December 2026: default access is conservative). Unsaid, false:
    /// a type's row never set, things in no project, the spam filter's tools
    /// and a new project are kept from agents until opened. A profile from
    /// before that day has it written true once (`migrate_agents_defaults`),
    /// so that nothing it reached is closed by the update; a new
    /// configuration file is born with it false (`read_document`).
    #[serde(default)]
    pub open_unsaid: bool,
    /// The card that says what agents still reach on a profile from before
    /// 15 December 2026 was answered (`agents::earlier_to_say`), on any
    /// device: once. A profile it never concerns has it unsaid.
    #[serde(default)]
    pub earlier_said: bool,
    /// The spam filter's tools (`spam_status`… `spam_label`): its numbers,
    /// its worst errors, what it would do, the review queue, a label, the
    /// corpus's download and a training run apart. Unsaid, as `open_unsaid`
    /// says (on before 15 December 2026); the page's spam row writes it.
    #[serde(default)]
    pub spam: Option<bool>,
    /// Things in no project (the Porch's other mail, tasks of no project,
    /// general notes, the agenda, contacts, the phone's messages, papers,
    /// letters, budgets no project uses), `outside_projects` in the file:
    /// unsaid, as `open_unsaid` says (open since 0.5.2 until 15 December
    /// 2026; read it through `outside_projects()`). Projects are each opened
    /// on their own (`ai` in `sioul-projects.toml`, `consent`); health and
    /// the persons of the household keep their own switches.
    #[serde(default, rename = "outside_projects")]
    pub outside: Option<bool>,
    /// Your texts (SMS and MMS, docs/texts.md): read and searched, a draft
    /// written that waits in the Texts page. Off unless set to true: texts
    /// carry other people's words.
    #[serde(default)]
    pub texts: bool,
    /// The mail of work and school Microsoft accounts (docs/microsoft.md):
    /// kept from agents whatever its projects unless set to true, since
    /// Microsoft's terms count the organisation among whom must allow it.
    #[serde(default)]
    pub work_accounts: bool,
    /// How far agents reach each type of thing (`[mcp.reach]`, Settings ▸ AI
    /// agents, `agents::TYPES`): "off", "read" or "write", one key per type,
    /// only what you set. A type never set is read and written, the texts and
    /// the spam filter as their switches above say (`agents::reach_in`). A
    /// word or a type Sioul does not know is passed over; an older Sioul
    /// leaves the table as it is.
    #[serde(default, deserialize_with = "reach_table")]
    pub reach: std::collections::BTreeMap<String, crate::agents::Reach>,
    /// One-time codes and passwords given to agents as written (Settings ▸ AI
    /// agents, `agents::Protection::Codes`): masked unless set to true.
    #[serde(default)]
    pub show_codes: bool,
    /// Account, card and social security numbers and the links that sign
    /// in, reset or confirm, given whole (`agents::Protection::Numbers`):
    /// masked unless set to true.
    #[serde(default)]
    pub show_numbers: bool,
    /// An agent may delete for good a message already in the trash, when the
    /// person asks (`agents::Protection::PurgeTrash`): closed unless set to true.
    #[serde(default)]
    pub purge_trash: bool,
    /// The calls of your phones (`agents::Protection::Calls`): a switch of
    /// their own since 14 December 2026. Unsaid, they follow the texts, as
    /// they did before.
    #[serde(default)]
    pub calls: Option<bool>,
    /// An agent may turn rules on, Sioul's own and its own, when the person
    /// asks (`agents::Protection::RulesOn`, rule 4 of 15 December 2026):
    /// closed unless set to true.
    #[serde(default)]
    pub rules_on: bool,
    /// An agent may turn on a rule that answers mail by itself (an automatic
    /// reply), with `rules_on` (`agents::Protection::Autoreplies`): closed
    /// unless set to true.
    #[serde(default)]
    pub autoreplies: bool,
    /// An agent may unsubscribe the person from a mailing list, when the
    /// person asks (`agents::Protection::Unsubscribe`): closed unless set to true.
    #[serde(default)]
    pub unsubscribe: bool,
    /// An agent may set a reminder that rings (« Sonner ») on an event or a
    /// task, when the person asks (`agents::Protection::Ring`): closed
    /// unless set to true. One that only tells needs nothing.
    #[serde(default)]
    pub ring: bool,
    /// An agent may change who sees an availability and the calendars kept
    /// for it (its `shares` and `mirrors`, `agents::Protection::ShareAvailability`),
    /// when the person asks: closed unless set to true (the owner's decision
    /// of 23 December 2026, review 15 R15-7). Reading them needs nothing.
    #[serde(default)]
    pub share_availability: bool,
    /// Where the person is now, and what recognises their places (their
    /// networks, their points): kept from agents unless set to true
    /// (`agents::Access::whereabouts`). Closed, an agent's plan is the one
    /// of somebody who was not seen, and it says nothing of where they are.
    #[serde(default)]
    pub whereabouts: Option<bool>,
}

impl McpSettings {
    /// Whether things in no project reach agents: as set, else as what is unsaid (`open_unsaid`).
    pub fn outside_projects(&self) -> bool {
        self.outside.unwrap_or(self.open_unsaid)
    }
}

// Said one by one: what an agent is given starts closed.
#[allow(clippy::derivable_impls)]
impl Default for McpSettings {
    fn default() -> Self {
        McpSettings { open_unsaid: false, earlier_said: false, spam: None, outside: None, texts: false, work_accounts: false, reach: std::collections::BTreeMap::new(), show_codes: false, show_numbers: false, purge_trash: false, calls: None, rules_on: false, autoreplies: false, unsubscribe: false, ring: false, share_availability: false, whereabouts: None }
    }
}

/// `[mcp.reach]` read leniently: a type's word Sioul does not know ("off",
/// "read" and "write" are known), or a value that is no word, is passed
/// over; anything but a table reads as nothing set. The configuration still
/// loads, and nothing is opened on a misreading: a type passed over takes
/// its default (`agents::reach_in`).
fn reach_table<'de, D: serde::Deserializer<'de>>(d: D) -> Result<std::collections::BTreeMap<String, crate::agents::Reach>, D::Error> {
    let value = toml::Value::deserialize(d).ok();
    Ok(value.as_ref().and_then(toml::Value::as_table).map(|table| table.iter().filter_map(|(id, word)| Some((id.clone(), crate::agents::Reach::parse(word.as_str()?)?))).collect()).unwrap_or_default())
}

impl Default for GithubSettings {
    fn default() -> Self {
        GithubSettings { enabled: false, assigned: true, reviews: true, created: false, mentioned: false }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct BitwardenSettings {
    /// The account's e-mail.
    #[serde(default)]
    pub email: Option<String>,
    /// "bitwarden.com" when unset, "bitwarden.eu", or your server's address.
    #[serde(default)]
    pub server: Option<String>,
    /// Minutes the open vault waits unused before Sioul locks it, as
    /// Bitwarden's own apps do; 0 or none: until Sioul closes (decided 3
    /// November 2026). An older Sioul skips the line.
    #[serde(default)]
    pub lock_after: Option<u32>,
}

/// What "Lock Bitwarden after" offers, in minutes: never, then five
/// minutes to four hours (`BitwardenSettings::lock_after`).
pub const BITWARDEN_LOCK_AFTER: [u32; 6] = [0, 5, 15, 30, 60, 240];

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct WeatherSettings {
    /// "Lyon, Auvergne-Rhône-Alpes, France".
    #[serde(default)]
    pub place: Option<String>,
    /// Latitude of the chosen place, paired with `longitude` when a name cannot identify it.
    #[serde(default)]
    pub latitude: Option<f64>,
    /// Longitude of the chosen place, paired with `latitude` when a name cannot identify it.
    #[serde(default)]
    pub longitude: Option<f64>,
    /// The air quality, pollens and desert dust beside the weather
    /// (docs/weather.md), Settings ▸ Display ▸ Weather: on unless false; off,
    /// Open-Meteo's air quality service is not asked. An older Sioul skips the line.
    #[serde(default)]
    pub air_quality: Option<bool>,
}

impl WeatherSettings {
    /// Whether the air quality is shown, and asked for: on unless said off.
    pub fn air(&self) -> bool {
        self.air_quality != Some(false)
    }
}

/// Settings ▸ Invoices: who issues invoices and how (docs/projects.md,
/// "Invoices"). The country's preset, the legal form, the income regime and
/// the VAT scheme are four settings of their own: a French EI
/// micro-entrepreneur may be liable for VAT, a company under the franchise.
/// A table from before November 2026 (name, address, siret, vat, prefix,
/// payment) keeps working as it was: its `vat` mentioning 293 B makes it
/// France, an EI, the micro regime and the franchise with that very
/// mention; any other is "elsewhere", its lines printed as they were
/// (`invoice::life::issuer_on`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct InvoiceSettings {
    #[serde(default)]
    pub name: String,
    /// Postal address, on lines (the street, or the whole address as on an envelope).
    #[serde(default)]
    pub address: String,
    /// SIRET, or the business number where you are (before November 2026;
    /// now an identifier among `ids`, read as one when `ids` has none).
    #[serde(default)]
    pub siret: String,
    /// The VAT line: "TVA non applicable, art. 293 B du CGI" for a French
    /// micro-entrepreneur under the franchise (before November 2026; now the
    /// franchise's mention, `tax`).
    #[serde(default)]
    pub vat: String,
    /// Invoice numbers start with it: "2026-" (before November 2026; now `pattern`).
    #[serde(default)]
    pub prefix: String,
    /// An hour's fee when a project does not say.
    #[serde(default)]
    pub rate: f64,
    #[serde(default)]
    pub currency: String,
    /// Where the PDFs of invoices go; "~/Documents/Invoices" when unsaid.
    #[serde(default)]
    pub folder: String,
    /// Where the PDFs of invoices marked as care (`Invoice::health`) go,
    /// since such a PDF names the patient (`invoice::CareFolder`): a folder,
    /// "same" (the invoices' folder, as the others), "none" (nowhere: shown
    /// from Sioul alone, through a temporary copy). Unset: Sioul asks at the
    /// first one and copies nothing meanwhile. An older Sioul passes it over
    /// and copies them where invoices go.
    #[serde(default)]
    pub care_folder: String,
    /// Payment details printed at the bottom: IBAN, terms.
    #[serde(default)]
    pub payment: String,
    /// The country's preset (`invoice::presets`): "fr", "de", "be", "uk",
    /// "ch", "elsewhere"; empty: from `vat`, as before.
    #[serde(default)]
    pub preset: String,
    /// A legal form of the preset's: "ei" (France: « EI » printed after the
    /// name), "sasu", "sole", "company"…
    #[serde(default)]
    pub legal_form: String,
    /// The income regime for the books: "micro", "reel".
    #[serde(default)]
    pub regime: String,
    #[serde(default)]
    pub trade_name: String,
    #[serde(default)]
    pub postcode: String,
    #[serde(default)]
    pub city: String,
    /// The address's country, ISO 3166-1 ("FR"); the preset's when empty.
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub email: String,
    /// Identifiers: `[[invoice.id]]` kind, value, printed.
    #[serde(default, rename = "id")]
    pub ids: Vec<IdSetting>,
    /// The VAT scheme from a day on: `[[invoice.tax]]` from, scheme ("none",
    /// "franchise", "care", "liable"), mention (the franchise's or care's, editable).
    #[serde(default)]
    pub tax: Vec<TaxSetting>,
    /// Options printed: "debits" (France: VAT on debits).
    #[serde(default)]
    pub options: Vec<String>,
    /// A company's share capital, as printed: "1 000 €".
    #[serde(default)]
    pub capital: String,
    /// Activities for the books: "goods-bic", "services-bic", "bnc", "cipav".
    #[serde(default)]
    pub activity: Vec<String>,
    /// Payment terms: days after the invoice (the preset's when unsaid), at the end of that month or not.
    #[serde(default)]
    pub terms_days: Option<u32>,
    #[serde(default)]
    pub end_of_month: bool,
    /// The late-payment rate, in percent, when not the preset's default (France: ECB rate + 10 points).
    #[serde(default)]
    pub penalty_rate: Option<f64>,
    /// Bank accounts: `[[invoice.bank]]` holder, iban, bic.
    #[serde(default, rename = "bank")]
    pub banks: Vec<BankSetting>,
    /// Professional insurance, as printed: insurer, contact, coverage.
    #[serde(default)]
    pub insurance: String,
    /// The numbering pattern: "{YYYY}-{N:3}"; from `prefix` when empty.
    #[serde(default)]
    pub pattern: String,
    /// "yearly", "daily" or "never"; with `pattern` only.
    #[serde(default)]
    pub reset: String,
    /// Credit notes' own pattern; empty: the invoices' series.
    #[serde(default)]
    pub credit_pattern: String,
    /// The legal lines: `[[invoice.line]]` id (a preset line's, to change or
    /// take out with `off = true`; none for a line of your own), text, subject.
    #[serde(default, rename = "line")]
    pub lines: Vec<LineSetting>,
    /// The invoices' language by default ("en", "fr"); a client's own first.
    #[serde(default)]
    pub language: String,
    /// The books (`books`): how often turnover is declared, "month" or
    /// "quarter"; unsaid, as a budget that declares says, else the preset's first.
    #[serde(default)]
    pub declare: String,
    /// The versement libératoire of income tax, paid with each declaration (France).
    #[serde(default)]
    pub vl: bool,
    /// The trade the training contribution (CFP) is counted for: "commerce",
    /// "craft", "liberal"; unsaid, from the activity where it tells.
    #[serde(default)]
    pub trade: String,
    /// The day the activity started, "2026-03-01": the first year's
    /// thresholds are prorated, the first declaration gathers its first periods.
    #[serde(default)]
    pub started: String,
    /// The VAT summary's period: "month" (unsaid) or "quarter".
    #[serde(default)]
    pub vat_period: String,
    /// Contribution rates of your own, each over the preset's from a day
    /// (ACRE's, a rate URSSAF gave you): `[[invoice.contribution]]` kind
    /// ("social", "vl", "cfp"), activity, rate (percent), from, until.
    #[serde(default, rename = "contribution")]
    pub contributions: Vec<ContributionSetting>,
    /// Thresholds of your own, each over the preset's from a day:
    /// `[[invoice.threshold]]` id (the preset's), amount, from.
    #[serde(default, rename = "threshold")]
    pub thresholds: Vec<ThresholdSetting>,
    /// The EPC payment QR code on euro invoices with an IBAN; on unless `false`.
    #[serde(default)]
    pub qr: Option<bool>,
    /// The e-invoicing platform you use (France's plateforme agréée, a PA),
    /// by its name: until Sioul sends through it, you upload each invoice's
    /// PDF there, its Factur-X data inside (the guide says how).
    #[serde(default)]
    pub platform: String,
}

/// A contribution rate of your own, from a day, until a day.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ContributionSetting {
    pub kind: String,
    /// The activity ("bnc") or, for the CFP, the trade ("liberal").
    pub activity: String,
    /// In percent: 12.8 for 12.8 %.
    pub rate: f64,
    /// "2026-03-01"; empty: always.
    #[serde(default)]
    pub from: String,
    /// The last day it holds; empty: no end.
    #[serde(default)]
    pub until: String,
}

/// A threshold of your own, over the preset's of the same id from a day.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ThresholdSetting {
    pub id: String,
    /// In the preset's currency: 37500 for €37,500.
    pub amount: f64,
    #[serde(default)]
    pub from: String,
}

/// An identifier as Settings keeps it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct IdSetting {
    pub kind: String,
    pub value: String,
    #[serde(default = "yes")]
    pub printed: bool,
}

/// The VAT scheme from a day on.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TaxSetting {
    /// "2026-01-01"; empty: always.
    #[serde(default)]
    pub from: String,
    pub scheme: String,
    #[serde(default)]
    pub mention: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct BankSetting {
    /// Name of the account holder printed with the invoice payment details.
    #[serde(default)]
    pub holder: String,
    /// IBAN printed on invoices and used to form the EPC payment QR code.
    #[serde(default)]
    pub iban: String,
    /// BIC printed alongside the IBAN when provided.
    #[serde(default)]
    pub bic: String,
}

/// A legal line as Settings keeps it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LineSetting {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub off: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Imap,
    Jmap,
    /// A site kept open in Sioul (`[[site]]`, docs/sites.md): the bank, the tax
    /// office, Proton without Bridge. Not an account: it holds no sign-in of
    /// Sioul's. A `[[site]]` says no kind.
    #[default]
    Portal,
    /// Contacts and calendars on a CardDAV and CalDAV server.
    Dav,
}

/// How the connection to the mail server is encrypted. There is no plain option.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    /// TLS from the first byte, usually port 993; preferred by RFC 8314 §3.
    #[default]
    Tls,
    /// A plain connection upgraded by STARTTLS before anything else is said, usually port 143.
    Starttls,
}

impl Security {
    pub fn as_str(self) -> &'static str {
        match self {
            Security::Tls => "tls",
            Security::Starttls => "starttls",
        }
    }
}

/// How an account's mail ranks against the others'.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    /// Its mail comes first in every lane.
    Above,
    #[default]
    Average,
    /// Its mail skips the screener and waits folded at the bottom of the Porch:
    /// notifications read sometimes, never answered. Codes still come at once.
    Below,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::Above => "above",
            Priority::Average => "average",
            Priority::Below => "below",
        }
    }

    pub fn parse(text: &str) -> Option<Priority> {
        match text.trim().to_ascii_lowercase().as_str() {
            "above" => Some(Priority::Above),
            "average" => Some(Priority::Average),
            "below" => Some(Priority::Below),
            _ => None,
        }
    }
}

/// Days of mail the first sync brings, when the account does not say.
pub const DEFAULT_SYNC_DAYS: u32 = 14;

/// Microsoft's IMAP server, for every mail account signed in with Microsoft
/// (`auth = "microsoft"`, docs/microsoft.md): Outlook.com's and Microsoft 365's alike.
pub const MICROSOFT_IMAP: &str = "outlook.office365.com";
/// Microsoft's SMTP server for personal accounts (Outlook.com, Hotmail, Live, MSN).
pub const MICROSOFT_SMTP_PERSONAL: &str = "smtp-mail.outlook.com";
/// Microsoft's SMTP server for work and school accounts (Microsoft 365).
pub const MICROSOFT_SMTP_WORK: &str = "smtp.office365.com";

#[derive(Debug, Clone, Deserialize)]
pub struct Account {
    /// Stable identifier used by Sioul to refer to this account in settings and sync state.
    pub id: String,
    /// Account kind: `imap`, `jmap`, `dav` or `portal`; sites normally omit it and default to `portal`.
    #[serde(default)]
    pub kind: AccountKind,
    /// Switched off in Accounts: kept with its settings, neither synced nor shown.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Email address / account identity used to discover servers and identify mail.
    #[serde(default)]
    pub address: Option<String>,
    /// Where this account's mail is kept on disk (Maildir); see [`Account::maildir_path`].
    #[serde(default)]
    pub maildir: Option<String>,
    /// For portals: the address of the web mailbox.
    #[serde(default)]
    pub url: Option<String>,
    /// For portals, what the site is: "mailbox" (a secure mailbox), "chat", "dating", "other".
    #[serde(default)]
    pub site: Option<String>,
    /// For portals: its notifications shown at once, not at your pace.
    #[serde(default)]
    pub realtime: bool,
    /// For portals: its sounds silenced.
    #[serde(default)]
    pub muted: bool,
    /// For portals: kept open while the window is, to receive its notifications.
    #[serde(default)]
    pub background: Option<bool>,
    /// For portals: the microphone, the camera, sharing the screen, for calls;
    /// unsaid, as its kind goes (chats, video calls and dating sites have them).
    #[serde(default)]
    pub microphone: Option<bool>,
    /// For portals, allow the page to use the camera; unset follows the site's permission default.
    #[serde(default)]
    pub camera: Option<bool>,
    /// For portals, allow the page to share the screen; unset follows the site's permission default.
    #[serde(default)]
    pub screen: Option<bool>,
    /// For portals: the page may read the clipboard (Qt gives a page's "Copy"
    /// and reading by one permission); unsaid, yes, as before (decision 40 of
    /// 26 November 2026: a switch per site). An older Sioul passes over it.
    #[serde(default)]
    pub clipboard: Option<bool>,
    /// For portals on a computer: its page let go after an hour hidden, to
    /// give its memory back, when it is not kept open to hear from it and no
    /// call goes on there; it loads again when shown (decision 48 of 26
    /// November 2026: a switch per site, off). An older Sioul passes over it.
    #[serde(default)]
    pub discard: bool,
    /// For portals: your own categories, any words ("Banque", "Santé"): the list filters by them.
    #[serde(default)]
    pub categories: Vec<String>,
    /// For portals: the domains whose mail says something waits there ("you have a new
    /// message in your secure mailbox"); the site's own domain when unsaid.
    #[serde(default)]
    pub announced_by: Vec<String>,
    /// "personal" for an address, or a site, of yours outside work: it stays in view in quiet time.
    #[serde(default)]
    pub area: Option<String>,
    /// The authserv-id your provider writes in Authentication-Results (RFC 8601).
    #[serde(default)]
    pub trusted_authserv_ids: Vec<String>,
    /// The IMAP server, found from the address when the account is added.
    #[serde(default)]
    pub host: Option<String>,
    /// IMAP port; discovered from the provider when omitted (usually 993 with TLS, 143 with STARTTLS).
    #[serde(default)]
    pub port: Option<u16>,
    /// Encryption for the IMAP connection: `tls` or `starttls`; there is no plaintext mode.
    #[serde(default)]
    pub security: Security,
    /// The login, when it is not the address.
    #[serde(default)]
    pub username: Option<String>,
    /// How many days of mail the first sync brings.
    #[serde(default)]
    pub sync_days: Option<u32>,
    /// How it signs in: "google" for Google's OAuth, "microsoft" for
    /// Microsoft's, "yahoo" and "aol" for Yahoo's (their tokens in the
    /// keyring); a password otherwise. An
    /// older Sioul reading "microsoft" takes it for a password account,
    /// whose login then fails, said as such.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<String>,
    /// Folders not kept here, by their server names: they stay on the server only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip_folders: Vec<String>,
    /// The folder forged mail moves into, by its server name ("Usurpations"),
    /// apart from Junk: one you chose, or made under a name you typed, never
    /// one Sioul made by itself (`forged`). None until you chose: forged mail
    /// stays where it arrived. An older Sioul reads the account without it,
    /// and sees that folder as one of yours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forged_folder: Option<String>,
    /// A message you said is forged ("It is forged") is marked `$Phishing`
    /// on the server as it moves into `forged_folder`, so that your other
    /// mail apps see it too (the keyword of IANA's IMAP keywords registry).
    /// Off by default; never for what Sioul found forged by itself.
    #[serde(default)]
    pub mark_phishing: bool,
    /// Forged mail moves into `forged_folder` by itself as it arrives, each
    /// move said with Undo. Off by default, apart from choosing the folder:
    /// until it is on, forged mail is only marked (its banner, the Porch's
    /// Forged lane) and moves only on your word ("It is forged", `sioul
    /// forged scan --move`).
    #[serde(default)]
    pub forged_move: bool,
    /// How far back this account's mail reaches, in weeks, 0 for everything;
    /// the configuration's `history_weeks` when unset.
    #[serde(default)]
    pub history_weeks: Option<u32>,
    /// How its mail ranks against the other accounts'.
    #[serde(default)]
    pub priority: Priority,
    /// Your name as the From line shows it.
    #[serde(default)]
    pub name: Option<String>,
    /// The SMTP submission server, found from the address when first needed.
    #[serde(default)]
    pub smtp_host: Option<String>,
    /// SMTP submission port; discovered from the provider when omitted.
    #[serde(default)]
    pub smtp_port: Option<u16>,
    /// Encryption for SMTP submission: `tls` or `starttls`.
    #[serde(default)]
    pub smtp_security: Security,
    /// The words of its signature, below what you write, in Markdown (`mailsign`).
    #[serde(default)]
    pub signature: Option<String>,
    /// The signature's photo, beside its words: a kept picture's name (`mailsign::Picture::name`), never a path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_photo: Option<String>,
    /// The signature's logo, below its words: a kept picture's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_logo: Option<String>,
    /// The signature's links, in their order: "Site <https://example.org>" each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signature_links: Vec<String>,
    /// The signature's photo and logo go with replies too, not with new messages and forwards alone.
    #[serde(default)]
    pub signature_pictures_in_replies: bool,
    /// Minutes between two fetches of this account, when it should come more or less often than the rest.
    #[serde(default)]
    pub fetch_minutes: Option<u32>,
    /// A public address that may bring hostile mail: its mail is read first, held, and summarised (`shield`).
    #[serde(default)]
    pub shield: bool,
    /// For a shielded account, an AI may read its new mail to say its tone and topic (docs/ai.md).
    #[serde(default)]
    pub shield_ai: bool,
    /// Mail signed in with Microsoft: "personal" (Outlook.com, Hotmail, Live,
    /// MSN) or "work" (work or school, Microsoft 365), as its sign-in found
    /// it (the ID token's tenant). Kept apart from the sending server, so that
    /// an edit of that server cannot turn a work account personal; none (an
    /// account signed in before it was kept) counts as work until the next
    /// sign-in (docs/microsoft.md).
    #[serde(default)]
    pub microsoft_kind: Option<String>,
    /// Its mark's colour in the mailbox (the unified mailbox's part 4): one
    /// of the palette's eight (0 to 7); unset, the palette's colours in the
    /// order of the addresses' priority. In config.toml, which the sharing
    /// carries, so that every device draws the same; an older Sioul skips it.
    #[serde(default)]
    pub colour: Option<u8>,
}

impl Account {
    /// How far back this account's mail reaches, in days; None for everything.
    pub fn history_days(&self) -> Option<i64> {
        history_days(self.history_weeks)
    }

    /// A mail account fetched over IMAP; `username` only when it differs from the address.
    pub fn imap(id: &str, address: &str, host: &str, port: u16, security: Security, username: Option<&str>) -> Account {
        Account {
            id: id.to_string(),
            kind: AccountKind::Imap,
            enabled: true,
            address: Some(address.to_string()),
            maildir: None,
            url: None,
            site: None,
            realtime: false,
            muted: false,
            background: None,
            microphone: None,
            camera: None,
            screen: None,
            clipboard: None,
            discard: false,
            categories: Vec::new(),
            announced_by: Vec::new(),
            area: None,
            auth: None,
            skip_folders: Vec::new(),
            forged_folder: None,
            mark_phishing: false,
            forged_move: false,
            trusted_authserv_ids: Vec::new(),
            host: Some(host.to_string()),
            port: Some(port),
            security,
            username: username.filter(|u| *u != address).map(str::to_string),
            sync_days: None,
            history_weeks: None,
            priority: Priority::Average,
            name: None,
            smtp_host: None,
            smtp_port: None,
            smtp_security: Security::Tls,
            signature: None,
            signature_photo: None,
            signature_logo: None,
            signature_links: Vec::new(),
            signature_pictures_in_replies: false,
            fetch_minutes: None,
            shield: false,
            shield_ai: false,
            microsoft_kind: None,
            colour: None,
        }
    }

    /// The Maildir of this account: `maildir` if set, else `~/.local/share/sioul/mail/<id>`.
    pub fn maildir_path(&self) -> PathBuf {
        self.maildir.as_deref().map_or_else(|| data_dir().join("mail").join(&self.id), expand_home)
    }

    /// The name to log in with: `username`, else the address.
    pub fn login(&self) -> Option<&str> {
        self.username.as_deref().or(self.address.as_deref())
    }

    /// Mail signed in with Microsoft (`auth = "microsoft"`): its tokens in the
    /// keyring, no password (docs/microsoft.md).
    pub fn is_microsoft(&self) -> bool {
        self.kind == AccountKind::Imap && self.auth.as_deref() == Some("microsoft")
    }

    /// Mail signed in with Microsoft that belongs to an organisation (a work
    /// or school account, Microsoft 365), or whose kind is not known: its
    /// `microsoft_kind` is not "personal" (the sending server is not read for
    /// it: an edit there changes nothing). Microsoft's terms count the
    /// organisation among whom must allow its mail to go further than
    /// syncing, so the AI shield is not offered for it, agents leave it out
    /// unless you open it to them (`[mcp] work_accounts`), and the spam
    /// filter does not learn from it.
    pub fn is_microsoft_work(&self) -> bool {
        self.is_microsoft() && self.microsoft_kind.as_deref() != Some("personal")
    }

    /// Whether the AI reads this address's new mail first (its shield, and
    /// the AI allowed): never a work or school Microsoft account's, whatever
    /// the file says (docs/microsoft.md).
    pub fn ai_reads(&self) -> bool {
        self.shield && self.shield_ai && !self.is_microsoft_work()
    }

    /// The port to use: `port`, else the usual one for the encryption.
    pub fn port_or_default(&self) -> u16 {
        self.port.unwrap_or(match self.security {
            Security::Tls => 993,
            Security::Starttls => 143,
        })
    }

    /// The SMTP port to use: `smtp_port`, else the usual one for the encryption (RFC 8314).
    pub fn smtp_port_or_default(&self) -> u16 {
        self.smtp_port.unwrap_or(match self.smtp_security {
            Security::Tls => 465,
            Security::Starttls => 587,
        })
    }

    /// Whether Sioul fetches this account's mail itself.
    pub fn syncs(&self) -> bool {
        self.kind == AccountKind::Imap && self.host.is_some()
    }

    /// A contacts-and-calendars account: `host` names its keyring entry, `url` is where its server was found.
    pub fn dav(id: &str, address: &str, host: &str, url: Option<&str>, username: Option<&str>) -> Account {
        Account {
            kind: AccountKind::Dav,
            url: url.map(str::to_string),
            port: None,
            ..Account::imap(id, address, host, 0, Security::Tls, username)
        }
    }

    /// Whether Sioul syncs this account's contacts and calendars.
    pub fn is_dav(&self) -> bool {
        self.kind == AccountKind::Dav && self.host.is_some()
    }
}

/// A folder of mail to read, the account it belongs to, and the provider ids to trust for it.
#[derive(Debug, Clone)]
pub struct Source {
    pub account: Option<String>,
    /// The account's own address.
    pub address: Option<String>,
    pub folder: PathBuf,
    pub trusted_ids: Vec<String>,
    pub priority: Priority,
    /// A public address whose mail is read first (`shield`).
    pub shielded: bool,
    /// The words looked for, as the configuration makes them (`words::Words::of`).
    pub words: std::sync::Arc<crate::words::Words>,
    /// Sioul's own spam filter, one for every account; none, no learned verdict.
    pub spam: Option<crate::spam::Filter>,
}

impl Config {
    /// The mail account a stored message belongs to, from where its file is.
    pub fn account_of(&self, file: &Path) -> Option<&Account> {
        let syncing = || self.accounts.iter().filter(|a| a.syncs());
        // Compared as written first; then each path as the system resolves it, where a
        // folder sits behind a link (macOS's /var is /private/var; a mail folder linked
        // elsewhere): a path found through the link and its account's would not match.
        syncing().find(|a| file.starts_with(a.maildir_path())).or_else(|| {
            let file = crate::files::canonicalize(file).ok()?;
            syncing().find(|a| crate::files::canonicalize(a.maildir_path()).is_ok_and(|root| file.starts_with(root)))
        })
    }

    /// Reads a configuration file; each account takes the general history
    /// unless it has its own. Sites written as accounts by older files join
    /// the sites; accounts switched off are set aside.
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = crate::files::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_text(path, &text)
    }

    /// What `load` makes of the text of the file at `path` once it is read:
    /// an error here is the text's own, and stays while the text does.
    pub fn from_text(path: &Path, text: &str) -> Result<Config, String> {
        let mut config: Config = toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
        config.settle();
        config.storage = crate::storage::Storage::here();
        Ok(config)
    }

    /// What `load` does once the file is read: sites apart, accounts switched off apart.
    pub fn settle(&mut self) {
        let (sites, accounts): (Vec<Account>, Vec<Account>) = std::mem::take(&mut self.accounts).into_iter().partition(|a| a.kind == AccountKind::Portal);
        let mut all_sites = sites;
        all_sites.append(&mut self.sites);
        for site in &mut all_sites {
            site.kind = AccountKind::Portal;
        }
        if !self.site_order.is_empty() {
            all_sites.sort_by_key(|site| self.site_order.iter().position(|id| *id == site.id).unwrap_or(usize::MAX));
        }
        self.sites = all_sites;
        let (on, off): (Vec<Account>, Vec<Account>) = accounts.into_iter().partition(|a| a.enabled);
        self.accounts = on;
        self.accounts_off = off;
        let history = self.history_weeks;
        for account in self.accounts.iter_mut().chain(self.accounts_off.iter_mut()) {
            account.history_weeks = account.history_weeks.or(history);
        }
        // A preset's category still named as the preset shows in the window's language (question 20, 16 December 2026).
        if self.topics.iter().any(|t| t.preset.is_some()) {
            let language = self.language.clone().filter(|l| !l.is_empty()).unwrap_or_else(crate::i18n::system_language);
            crate::topics::presets::localize(&mut self.topics, &crate::topics::presets::built_in(), &language);
        }
    }

    /// The site with this id.
    pub fn site(&self, id: &str) -> Option<&Account> {
        self.sites.iter().find(|s| s.id == id)
    }

    /// Every account, those switched off too, in the file's order of each.
    pub fn every_account(&self) -> impl Iterator<Item = &Account> {
        self.accounts.iter().chain(self.accounts_off.iter())
    }

    /// How far back mail and the agenda reach, in days; None for everything.
    pub fn history_days(&self) -> Option<i64> {
        history_days(self.history_weeks)
    }

    /// The notes folder, with `~` expanded. On a phone, unset: Sioul's own
    /// folder in its private storage (`Phone::private_notes`), as every
    /// version has had it; written down at the first start (`settle_phone_notes`).
    /// The folder of the days' pages, in the notes folder (`days::path_of`):
    /// as said, else `days::FOLDER`; None without a notes folder.
    pub fn days_dir(&self) -> Option<PathBuf> {
        self.notes_root_path().map(|root| root.join(crate::days::folder_of(self.days_folder.as_deref().unwrap_or_default())))
    }

    pub fn notes_root_path(&self) -> Option<PathBuf> {
        self.notes_root_path_on(Phone::here().as_ref())
    }

    /// `notes_root_path` on a given system: `phone` for a phone's folders,
    /// none for a computer (the tests run a phone's choices on a computer).
    pub fn notes_root_path_on(&self, phone: Option<&Phone>) -> Option<PathBuf> {
        // Blank is none, as everywhere the setting is read (`notes_folder`).
        self.notes_root.as_deref().filter(|root| !root.trim().is_empty()).map(expand_home).or_else(|| phone.map(Phone::private_notes))
    }

    /// Where Sioul's stores read and write on this device (docs/notes-folder.md,
    /// "What lives where"): all under the notes folder until this device's
    /// lists moved (`storage::Places::under`; none without a notes folder),
    /// then the lists in the data folder's `records/`, the papers and the
    /// letters in their own folders (`storage::Places::apart`); none while
    /// the state of the move is lost (`storage::Storage::lost`).
    pub fn places(&self) -> Option<crate::storage::Places> {
        self.places_on(Phone::here().as_ref())
    }

    /// `places` on a given system (`notes_root_path_on`).
    pub fn places_on(&self, phone: Option<&Phone>) -> Option<crate::storage::Places> {
        // Where the lists are is not known now (`Storage::lost`): none read nor written anywhere.
        if self.storage.lost.is_some() {
            return None;
        }
        if self.storage.is_moved() {
            let notes = self.notes_root_path_on(phone);
            return Some(crate::storage::Places::apart(&data_dir().join(crate::storage::RECORDS), notes.as_deref(), &self.papers_folder_on(phone), &self.letters_folder_on(phone)));
        }
        self.notes_root_path_on(phone).map(|root| crate::storage::Places::under(&root))
    }

    /// Where Sioul's own lists are: the notes folder until they moved, then
    /// the data folder's `records/` (`places`).
    pub fn records_root(&self) -> Option<PathBuf> {
        self.places().map(|places| places.records)
    }

    /// The papers' folder once the lists moved: `papers.folder`, else `Papers` in the documents folder.
    pub fn papers_folder(&self) -> PathBuf {
        self.papers_folder_on(Phone::here().as_ref())
    }

    /// `papers_folder` on a given system.
    pub fn papers_folder_on(&self, phone: Option<&Phone>) -> PathBuf {
        self.papers.folder.as_deref().filter(|f| !f.trim().is_empty()).map_or_else(|| crate::storage::documents_on(self.notes_root_path_on(phone).as_deref(), phone).join("Papers"), expand_home)
    }

    /// The letters' folder once the lists moved: `letters.folder`, else `Letters` in the documents folder.
    pub fn letters_folder(&self) -> PathBuf {
        self.letters_folder_on(Phone::here().as_ref())
    }

    /// `letters_folder` on a given system.
    pub fn letters_folder_on(&self, phone: Option<&Phone>) -> PathBuf {
        self.letters.folder.as_deref().filter(|f| !f.trim().is_empty()).map_or_else(|| crate::storage::documents_on(self.notes_root_path_on(phone).as_deref(), phone).join("Letters"), expand_home)
    }

    /// Where scans arrive: `letters.inbox`, else `inbox` in the letters' folder of now.
    pub fn letters_inbox(&self) -> Option<PathBuf> {
        match self.letters.inbox.as_deref().filter(|f| !f.trim().is_empty()) {
            Some(inbox) => Some(expand_home(inbox)),
            None => self.places().map(|places| places.letters.folder.join("inbox")),
        }
    }

    /// Where scans arrive to be read: the arrival folder (`letters_inbox`),
    /// and, once the lists moved and no arrival folder is set by hand, the
    /// old one in the notes folder too while it is there: a scanner app or a
    /// helper set on it goes on writing there (review S40).
    pub fn letters_inboxes(&self) -> Vec<PathBuf> {
        let mut inboxes: Vec<PathBuf> = self.letters_inbox().into_iter().collect();
        if self.letters.inbox.as_deref().is_none_or(|inbox| inbox.trim().is_empty())
            && let Some(old) = self.storage.from_path().map(|from| from.join(crate::storage::OLD_LETTERS).join("inbox"))
            && old.present_dir()
            && !inboxes.contains(&old)
        {
            inboxes.push(old);
        }
        inboxes
    }

    /// The notes folder as this device finds it (docs/notes-folder.md): one
    /// that reads, one set that does not read (a drive not plugged in, a
    /// folder moved), or none set (on a phone, its private `Notes` counts as
    /// set). The Notes page asks for it when it is not ready, rather than
    /// show nothing.
    pub fn notes_folder(&self) -> NotesFolder {
        self.notes_folder_on(Phone::here().as_ref())
    }

    /// `notes_folder` on a given system. Only Sioul's own default folders
    /// (`Phone::is_own_default`) are made here when missing; a folder the
    /// person chose that is missing is said, never made.
    pub fn notes_folder_on(&self, phone: Option<&Phone>) -> NotesFolder {
        let reads = |path: &Path| crate::files::read_dir(path).is_ok();
        let own = |path: &Path| phone.is_some_and(|phone| phone.is_own_default(path)) && crate::files::create_dir_all(path).is_ok() && reads(path);
        match self.notes_root.as_deref().filter(|root| !root.trim().is_empty()) {
            Some(root) if reads(&expand_home(root)) || own(&expand_home(root)) => NotesFolder::Ready(root.to_string()),
            Some(root) => NotesFolder::Unreadable(root.to_string()),
            None => match self.notes_root_path_on(phone) {
                Some(path) if reads(&path) || own(&path) => NotesFolder::Ready(path.display().to_string()),
                _ => NotesFolder::Unset,
            },
        }
    }

    /// The known senders' file: `known_senders`, else `known-senders.txt` next to the configuration.
    pub fn known_senders_path(&self) -> PathBuf {
        self.known_senders.as_deref().map_or_else(|| config_dir().join("known-senders.txt"), expand_home)
    }

    /// The blocked senders' file: `blocked_senders`, else `blocked-senders.txt` next to the configuration.
    pub fn blocked_senders_path(&self) -> PathBuf {
        self.blocked_senders.as_deref().map_or_else(|| config_dir().join("blocked-senders.txt"), expand_home)
    }

    /// Who is safe (by default, their mail reaches you at any time): `safe-senders.txt` next to the configuration.
    pub fn safe_senders_path(&self) -> PathBuf {
        config_dir().join("safe-senders.txt")
    }

    /// Who is restricted (by default, their mail comes in working hours only): `restricted-senders.txt` next to the configuration.
    pub fn restricted_senders_path(&self) -> PathBuf {
        config_dir().join("restricted-senders.txt")
    }

    /// Who is neutral by your word, where a broader safe or blocked entry would name them otherwise.
    pub fn neutral_senders_path(&self) -> PathBuf {
        config_dir().join("neutral-senders.txt")
    }

    /// Every authserv-id of every account, for messages read outside an
    /// account (the money history, a folder given to `sioul porch`): Sioul's
    /// own checks first (`sioul_authserv_id`), as `mail_sources` gives each
    /// account's. Without them, a message only this installation's checks
    /// judged (a host that writes no results of its own) read "not verified"
    /// here where the Porch said verified, and a forgery found only by them
    /// passed (TODO of 12 December 2026, item 2).
    pub fn all_trusted_ids(&self) -> Vec<String> {
        std::iter::once(sioul_authserv_id()).chain(self.accounts.iter().flat_map(|a| a.trusted_authserv_ids.iter().cloned())).collect()
    }

    /// The account with this id.
    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// The mail folders of every account that has mail on disk (portals have none).
    /// Sioul's own checks are trusted first, then the provider's.
    pub fn mail_sources(&self) -> Vec<Source> {
        let own = sioul_authserv_id();
        let spam = crate::spam::Filter::of(self);
        let words = crate::words::Words::of(self);
        self.accounts
            .iter()
            .filter(|a| a.kind != AccountKind::Portal)
            .map(|a| Source {
                account: Some(a.id.clone()),
                address: a.address.clone(),
                folder: a.maildir_path(),
                trusted_ids: std::iter::once(own.clone()).chain(a.trusted_authserv_ids.iter().cloned()).collect(),
                priority: a.priority,
                shielded: a.shield,
                words: words.clone(),
                spam: Some(spam.clone()),
            })
            .collect()
    }

    /// Your own domains, as the Porch reads them (`porch::own_domains` over
    /// `mail_sources`): those of your accounts' addresses but a portal's, less
    /// the providers millions share (`lookalike::own_domains`). Mail, the
    /// mailbox and the Porch trust their ARC seals alike (review of 01ca9df, 2).
    pub fn own_domains(&self) -> Vec<String> {
        let words = crate::words::Words::of(self);
        crate::lookalike::own_domains(&words.brands.shared, self.accounts.iter().filter(|a| a.kind != AccountKind::Portal).filter_map(|a| a.address.as_deref()))
    }

    /// An id for a new account from its address, unused yet: "example", then "example-someone".
    pub fn free_id(&self, address: &str) -> String {
        let (local, domain) = address.rsplit_once('@').unwrap_or((address, address));
        let label = domain.split('.').next().unwrap_or(domain);
        [label.to_string(), format!("{label}-{local}")]
            .into_iter()
            .chain((2..).map(|n| format!("{label}-{n}")))
            .map(|id| slug(&id))
            // Never the name of a folder of Sioul's own beside the accounts' (F24):
            // `local`, this device's calendars; `subscribed`, those read by their address.
            .find(|id| id != crate::vdir::LOCAL && id != crate::vdir::SUBSCRIBED && self.every_account().all(|a| &a.id != id))
            .unwrap_or_default()
    }
}

/// Lowercase letters, digits and dashes: safe as a folder name and a TOML value.
pub fn slug(text: &str) -> String {
    let mapped: String = text.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    mapped.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Adds a mail account at the end of the configuration file, creating the file if needed.
pub fn add_imap_account(path: &Path, account: &Account) -> Result<(), String> {
    let host = account.host.as_deref().ok_or_else(|| format!("{}: no server", account.id))?;
    let mut table = Table::new();
    table["id"] = value(account.id.as_str());
    table["kind"] = value("imap");
    if let Some(address) = &account.address {
        table["address"] = value(address.as_str());
    }
    table["host"] = value(host);
    table["port"] = value(i64::from(account.port_or_default()));
    table["security"] = value(account.security.as_str());
    if let Some(username) = &account.username {
        table["username"] = value(username.as_str());
    }
    if let Some(days) = account.sync_days {
        table["sync_days"] = value(i64::from(days));
    }
    // Signed in with Google or Microsoft (an access token, not a password: docs/google.md, "Mail"; docs/microsoft.md).
    if let Some(auth) = &account.auth {
        table["auth"] = value(auth.as_str());
    }
    // A sending server given when it was added: written with it, in the same step.
    if let Some(host) = &account.smtp_host {
        table["smtp_host"] = value(host.as_str());
        table["smtp_port"] = value(i64::from(account.smtp_port_or_default()));
        table["smtp_security"] = value(account.smtp_security.as_str());
    }
    table["trusted_authserv_ids"] = value(account.trusted_authserv_ids.iter().map(String::as_str).collect::<Array>());
    append_account(path, table)
}

/// Adds a contacts-and-calendars account at the end of the configuration file.
pub fn add_dav_account(path: &Path, account: &Account) -> Result<(), String> {
    let host = account.host.as_deref().ok_or_else(|| format!("{}: no server", account.id))?;
    let mut table = Table::new();
    table["id"] = value(account.id.as_str());
    table["kind"] = value("dav");
    if let Some(address) = &account.address {
        table["address"] = value(address.as_str());
    }
    table["host"] = value(host);
    if let Some(url) = &account.url {
        table["url"] = value(url.as_str());
    }
    if let Some(username) = &account.username {
        table["username"] = value(username.as_str());
    }
    if let Some(auth) = &account.auth {
        table["auth"] = value(auth.as_str());
    }
    append_account(path, table)
}

/// Adds a site: a web-only mailbox, a chat, opened in Sioul's Sites.
pub fn add_portal(path: &Path, id: &str, url: &str) -> Result<(), String> {
    add_site(path, id, "", url)
}

/// Adds a site as the Sites page offers it: its name, address, type
/// ("mailbox", "chat"…), what it is for ("" for its type's), the domains whose
/// mail announces it, your categories ("Banque").
pub fn add_site_as(path: &Path, id: &str, name: &str, url: &str, kind: &str, area: &str, announced_by: &[String], categories: &[String]) -> Result<(), String> {
    let mut table = Table::new();
    table["id"] = value(id);
    if !name.trim().is_empty() {
        table["name"] = value(name.trim());
    }
    table["url"] = value(url);
    table["site"] = value(crate::sites::type_of(kind));
    if let Some(area) = crate::areas::Area::parse(area) {
        table["area"] = value(area.id());
    }
    if !announced_by.is_empty() {
        let mut list = toml_edit::Array::new();
        for domain in announced_by.iter().map(|d| d.trim().trim_start_matches('@').to_lowercase()).filter(|d| !d.is_empty()) {
            list.push(domain);
        }
        table["announced_by"] = value(list);
    }
    let categories: Vec<&str> = categories.iter().map(|c| c.trim()).filter(|c| !c.is_empty()).collect();
    if !categories.is_empty() {
        let mut list = toml_edit::Array::new();
        for category in categories {
            list.push(category);
        }
        table["categories"] = value(list);
    }
    append_site(path, table)
}

/// Adds a site with the name it shows.
pub fn add_site(path: &Path, id: &str, name: &str, url: &str) -> Result<(), String> {
    let mut table = Table::new();
    table["id"] = value(id);
    if !name.trim().is_empty() {
        table["name"] = value(name.trim());
    }
    table["url"] = value(url);
    append_site(path, table)
}

/// Sites written as `[[account]]` of kind "portal" by older files, moved to
/// `[[site]]`, in their order, each with the comments above it; their kind
/// goes. Returns whether any moved.
pub fn migrate_sites(path: &Path) -> Result<bool, String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let Some(accounts) = doc.get_mut("account").and_then(Item::as_array_of_tables_mut) else { return Ok(false) };
        let is_site = |t: &Table| t.get("kind").and_then(Item::as_str) == Some("portal");
        let moving: Vec<Table> = accounts.iter().filter(|t| is_site(t)).cloned().collect();
        if moving.is_empty() {
            return Ok(false);
        }
        accounts.retain(|t| !is_site(t));
        if accounts.is_empty() {
            doc.remove("account");
        }
        let sites = doc.entry("site").or_insert(Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("{}: `site` is not a list of tables", path.display()))?;
        for mut table in moving {
            table.remove("kind");
            sites.push(table);
        }
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// The copy of `config.toml` kept before the sites moved: `config-before-sites.toml`, beside it.
pub fn before_sites_path(path: &Path) -> PathBuf {
    path.with_file_name("config-before-sites.toml")
}

/// The sites migration as the window runs it at each start (`migrate_sites`),
/// while the file still holds a site among its accounts: the file copied
/// aside first (`before_sites_path`), once only, so that a migration that
/// fails at each start never writes over the first copy, the file as it was.
/// Returns whether any site moved.
pub fn migrate_sites_at_start(path: &Path) -> Result<bool, String> {
    if !crate::files::read_to_string(path).is_ok_and(|text| text.contains("kind = \"portal\"")) {
        return Ok(false);
    }
    let copy = before_sites_path(path);
    if !copy.present() {
        crate::files::copy(path, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    }
    migrate_sites(path)
}

/// Your availability as the one share of before (`[agenda.availability]`)
/// made one availability of the list (`[[agenda.availabilities]]`,
/// `availability::Single::migrated`): named "For Sam", or "By link", in
/// `tr`'s language; its calendar the mirror as it is (same folder, same
/// name, its share not made again); its share as it was made. The old key
/// then goes, and the settings' format is marked (`FORMAT`). An availability
/// of the same id already there (another device migrated it first, and the
/// sync brought it) is kept as it is. Returns the id of the availability it
/// became, if one did; an old key that does not read stays as it is.
pub fn migrate_availability(path: &Path, tr: &crate::i18n::Translator, today: jiff::civil::Date) -> Result<Option<String>, String> {
    if !crate::files::read_to_string(path).is_ok_and(|text| text.contains("availability")) {
        return Ok(None);
    }
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let made = migrated_availability(&mut doc, tr, today)?;
        // Said to every view of the agendas by the writer, `[agenda]` changed.
        if made.is_some() {
            write_document(path, &doc)?;
        }
        Ok(made)
    })
}

/// `migrate_availability` on a document: the id of the availability made, if any.
pub fn migrated_availability(doc: &mut DocumentMut, tr: &crate::i18n::Translator, today: jiff::civil::Date) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        agenda: OldAgenda,
    }
    #[derive(Deserialize, Default)]
    struct OldAgenda {
        #[serde(default)]
        availability: Option<crate::availability::Single>,
    }
    if !doc.get("agenda").and_then(Item::as_table_like).is_some_and(|agenda| agenda.contains_key("availability")) {
        return Ok(None);
    }
    let Ok(Old { agenda: OldAgenda { availability: Some(single) } }) = toml::from_str::<Old>(&doc.to_string()) else { return Ok(None) };
    let with = single.with.trim();
    let name = if with.is_empty() && !single.calendar.is_empty() {
        tr.text("availability-name-link", None)
    } else {
        let mut args = crate::i18n::args();
        args.set("who", with.to_string());
        tr.text("availability-name-for", Some(&args))
    };
    let availability = single.migrated(&name, &today.to_string());
    let list = crate::agendas::availabilities_in(doc, true)?.ok_or("agenda: no list of availabilities")?;
    if !list.iter().any(|t| t.get("id").and_then(Item::as_str) == Some(availability.id.as_str())) {
        list.push(crate::agendas::availability_table(&availability));
    }
    if let Some(agenda) = doc.get_mut("agenda").and_then(Item::as_table_like_mut) {
        agenda.remove("availability");
    }
    mark_format(doc);
    Ok(Some(availability.id))
}

/// The call-back switches of Porch ⚙ ▸ Calls before format 3
/// (`[porch] call_back`, `call_again`, on unless said) carried into the
/// preset "missed-call-task" (`[presets.missed-call-task]`: on when either
/// was, its ways those that were; both off, off with both ways kept), once:
/// a preset already there (another device migrated, and the sharing brought
/// it) is left as it is. The old keys are left as they were (a device before
/// format 3 still reads them; one unsaid stays unsaid). The settings' format
/// is marked (`FORMAT`). Returns whether it wrote.
pub fn migrate_presets(path: &Path) -> Result<bool, String> {
    if !path.present() {
        return Ok(false);
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if doc.get("presets").and_then(Item::as_table_like).is_some_and(|t| t.contains_key(MISSED_CALL_TASK)) {
            return Ok(false);
        }
        let flag = |key: &str| doc.get("porch").and_then(|p| p.get(key)).and_then(Item::as_bool).unwrap_or(true);
        let (back, again) = (flag("call_back"), flag("call_again"));
        write_missed_call_preset(&mut doc, preset_of_switches(back, again, None), false);
        mark_format(&mut doc);
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// The preset that turns missed calls into tasks (`wiring::call`).
pub const MISSED_CALL_TASK: &str = "missed-call-task";

/// The rows of `[attention]` taken out of the matrix, by their ids: the
/// working day before's (`day-before`, taken out on 28 November 2026: no
/// notice of Sioul's read it since 13 November, the evening reminder of the
/// next working day's events having left the notifications then).
pub const ATTENTION_ROWS_OUT: &[&str] = &["day-before"];

/// The rows of `[attention]` taken out of the matrix (`ATTENTION_ROWS_OUT`,
/// a key written "Day_Before" by hand too) taken out of the file, once,
/// before format 4: nothing else is touched, every other key and comment kept
/// as it was. The settings' format is marked (`FORMAT`) when it wrote. Run
/// at each start; a file of format 4 or later is left as it is, so a row an
/// older Sioul writes back later stays, unread here (`attention::Row::read`
/// knows it no more) and kept by every write of the table
/// (`set_table_ranked` leaves the keys it does not name). Returns whether it
/// wrote.
pub fn migrate_attention(path: &Path) -> Result<bool, String> {
    if !path.present() {
        return Ok(false);
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if doc.get("format").and_then(Item::as_integer).is_some_and(|f| f >= 4) {
            return Ok(false);
        }
        let out = |key: &str| ATTENTION_ROWS_OUT.contains(&key.trim().to_ascii_lowercase().replace('_', "-").as_str());
        let Some(table) = doc.get_mut("attention").and_then(Item::as_table_like_mut) else { return Ok(false) };
        let keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).filter(|key| out(key)).collect();
        if keys.is_empty() {
            return Ok(false);
        }
        for key in &keys {
            table.remove(key);
        }
        mark_format(&mut doc);
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// A configuration file as Sioul starts it: what the person has not set
/// stays kept from AI agents (`McpSettings::open_unsaid`, rule 5 of 15
/// December 2026), said in the file so that no later start takes the
/// profile for one from before (`migrate_agents_defaults`).
const BORN: &str = "# Sioul configuration (examples/config.toml explains each setting).\n\n[mcp]\n# What you have not set stays kept from AI agents (Settings ▸ AI agents).\nopen_unsaid = false\n";

/// Whether a profile holds things already, as its settings say: an account
/// (on or off) or a site (rule 2 of 15 December 2026: configuration on a
/// populated profile honours the types' rows; `migrate_agents_defaults`).
/// The settings alone, so that the answer never depends on what another
/// store on this computer holds.
pub fn populated(config: &Config) -> bool {
    !config.accounts.is_empty() || !config.accounts_off.is_empty() || !config.sites.is_empty()
}

/// What AI agents reach on a profile from before 15 December 2026, kept as
/// it was (the owner's rule 5 that day: default access is conservative, and
/// nothing the person opened is closed by the update): `[mcp] open_unsaid = true`
/// written once, when the file says nothing of it and the profile is
/// populated (`populated`) or already says something of agents (`[mcp]`).
/// A file that says it, either way, is left as it is; a file that is not
/// there is left to be born (`read_document`, false). Run at each start of
/// the window and of `sioul mcp`, before anything reads `[mcp]`. Returns
/// whether it wrote.
pub fn migrate_agents_defaults(path: &Path) -> Result<bool, String> {
    if !path.present() {
        return Ok(false);
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let said = doc.get("mcp").and_then(Item::as_table_like).is_some_and(|mcp| mcp.contains_key("open_unsaid"));
        if said {
            return Ok(false);
        }
        let config = Config::from_text(path, &doc.to_string())?;
        let from_before = doc.get("mcp").is_some() || populated(&config);
        let mcp = doc.entry("mcp").or_insert(Item::Table(Table::new()));
        let Some(table) = mcp.as_table_like_mut() else { return Err(format!("{}: `mcp` is not a table", path.display())) };
        table.insert("open_unsaid", value(from_before));
        write_document(path, &doc)?;
        Ok(true)
    })
}

/// The two old switches (`[porch] call_back`, `call_again`) as the preset
/// says them: on when either is; its ways those that are on; both off, off,
/// its ways as they were (`kept`), else both.
pub fn preset_of_switches(back: bool, again: bool, kept: Option<&[String]>) -> PresetSettings {
    let both = || vec!["in".to_string(), "out".to_string()];
    if !back && !again {
        return PresetSettings { on: Some(false), ways: Some(kept.map(<[String]>::to_vec).filter(|w| !w.is_empty()).unwrap_or_else(both)), ..PresetSettings::default() };
    }
    let ways: Vec<String> = [(back, "in"), (again, "out")].into_iter().filter(|(on, _)| *on).map(|(_, w)| w.to_string()).collect();
    PresetSettings { on: Some(true), ways: Some(ways), ..PresetSettings::default() }
}

/// The old switches a preset stands for, as a device before format 3 reads
/// them: (`call_back`, `call_again`).
pub fn switches_of_preset(preset: &PresetSettings) -> (bool, bool) {
    if preset.on == Some(false) {
        return (false, false);
    }
    let ways = preset.ways.clone().unwrap_or_else(|| vec!["in".into(), "out".into()]);
    (ways.iter().any(|w| w == "in"), ways.iter().any(|w| w == "out"))
}

/// `[presets.missed-call-task]` written in `doc`, and the old switches it
/// stands for (`switches_of_preset`), for a device before format 3; only
/// when they differ from what the file says (`always`: whatever it says),
/// so that the migration never writes a switch it only read as unsaid (its
/// "on" would beat, key by key, an older device's word in the same exchange).
fn write_missed_call_preset(doc: &mut DocumentMut, preset: PresetSettings, always: bool) {
    let (back, again) = switches_of_preset(&preset);
    let presets = doc.entry("presets").or_insert(Item::Table(Table::new()));
    if let Some(table) = presets.as_table_mut() {
        table.set_implicit(true);
        let entry = table.entry(MISSED_CALL_TASK).or_insert(Item::Table(Table::new()));
        if let Some(entry) = entry.as_table_mut() {
            entry["on"] = value(preset.on.unwrap_or(true));
            let ways: Array = preset.ways.unwrap_or_else(|| vec!["in".into(), "out".into()]).iter().map(String::as_str).collect();
            entry["ways"] = value(ways);
        }
    }
    let said = |doc: &DocumentMut, key: &str| doc.get("porch").and_then(|p| p.get(key)).and_then(Item::as_bool);
    let writes: Vec<(&str, bool)> = [("call_back", back), ("call_again", again)].into_iter().filter(|(key, on)| always || said(doc, key).unwrap_or(true) != *on).collect();
    if writes.is_empty() {
        return;
    }
    let porch = doc.entry("porch").or_insert(Item::Table(Table::new()));
    if let Some(porch) = porch.as_table_like_mut() {
        for (key, on) in writes {
            porch.insert(key, value(on));
        }
    }
}

/// A preset of the rules' engine set (`[presets.<id>]`): on or off (left as
/// it is when unsaid), its parameters, and for
/// "missed-call-task" its ways, with the old switches it stands for written
/// beside it (`write_missed_call_preset`); the settings' format marked.
pub fn set_preset(path: &Path, id: &str, preset: &PresetSettings) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if id == MISSED_CALL_TASK {
            write_missed_call_preset(&mut doc, preset.clone(), true);
        } else {
            let presets = doc.entry("presets").or_insert(Item::Table(Table::new()));
            if let Some(table) = presets.as_table_mut() {
                table.set_implicit(true);
                let entry = table.entry(id).or_insert(Item::Table(Table::new()));
                if let Some(entry) = entry.as_table_mut() {
                    // Its switch written only when said: a preset off until turned on
                    // (`declare::OFF_UNTIL_SAID`) stays off when only its parameters change.
                    if let Some(on) = preset.on {
                        entry["on"] = value(on);
                    }
                    if let Some(ways) = &preset.ways {
                        entry["ways"] = value(ways.iter().map(String::as_str).collect::<Array>());
                    }
                    if let Some(since) = preset.since {
                        entry["since"] = value(since);
                    }
                    if preset.params.is_empty() {
                        entry.remove("params");
                    } else {
                        let mut params = toml_edit::InlineTable::new();
                        for (key, said) in &preset.params {
                            params.insert(key, said.as_str().into());
                        }
                        entry["params"] = value(params);
                    }
                }
            }
        }
        mark_format(&mut doc);
        write_document(path, &doc)
    })
}

/// The settings' format marked (`FORMAT`) where it is unset or lower.
pub(crate) fn mark_format(doc: &mut DocumentMut) {
    if doc.get("format").and_then(Item::as_integer).is_none_or(|f| f < i64::from(FORMAT)) {
        doc.insert("format", value(i64::from(FORMAT)));
    }
}

fn append_site(path: &Path, mut table: Table) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        migrate_sites(path)?;
        let mut doc = read_document(path)?;
        let trailing = doc.trailing().as_str().unwrap_or("").trim_end().to_string();
        table.decor_mut().set_prefix(if trailing.trim().is_empty() { "\n".to_string() } else { format!("{trailing}\n\n") });
        doc.set_trailing("");
        let sites = doc.entry("site").or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
        let sites = sites.as_array_of_tables_mut().ok_or_else(|| format!("{}: `site` is not a list of tables", path.display()))?;
        sites.push(table);
        write_document(path, &doc)
    })
}

/// Moves a site `delta` places in the list: the order the Sites page shows
/// (`site_order`, then the file's). At either end, it stays. The file's
/// tables take that order. With `order` (the sharing writes format 2, where
/// each site travels apart: docs/database.md, "The format of what travels"),
/// `site_order` says it too, for your other devices; without, the list's
/// own order travels with it, as it always did, and `site_order`, if there,
/// follows it.
pub fn move_site(path: &Path, id: &str, delta: i64, order: bool) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        migrate_sites(path)?;
        let mut doc = read_document(path)?;
        let chosen: Vec<String> = doc.get("site_order").and_then(Item::as_array).map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let Some(sites) = doc.get_mut("site").and_then(Item::as_array_of_tables_mut) else { return Ok(()) };
        let id_of = |table: &Table| table.get("id").and_then(Item::as_str).unwrap_or_default().to_string();
        let mut tables: Vec<Table> = sites.iter().cloned().collect();
        let slots: Vec<Option<isize>> = tables.iter().map(Table::position).collect();
        tables.sort_by_key(|table| chosen.iter().position(|chosen| *chosen == id_of(table)).unwrap_or(usize::MAX));
        let Some(from) = tables.iter().position(|t| id_of(t) == id) else { return Ok(()) };
        let Some(to) = usize::try_from(from as i64 + delta).ok().filter(|to| *to < tables.len()) else { return Ok(()) };
        tables.swap(from, to);
        // Each table takes the slot of its new place; each keeps the comments above it.
        let (with_order, order): (bool, Array) = (order, tables.iter().map(id_of).collect());
        let mut moved = ArrayOfTables::new();
        for (mut table, slot) in tables.into_iter().zip(slots) {
            table.set_position(slot);
            moved.push(table);
        }
        *sites = moved;
        if with_order || doc.contains_key("site_order") {
            doc["site_order"] = value(order);
        }
        write_document(path, &doc)
    })
}

/// Two tables trade places. Each read from the file keeps its place in it
/// (`Table::position`), which orders the file when written: the places stay
/// with the slots, or the file would come back in its old order.
fn swap_tables(tables: &mut [Table], from: usize, to: usize) {
    let (a, b) = (tables[from].position(), tables[to].position());
    tables.swap(from, to);
    tables[from].set_position(a);
    tables[to].set_position(b);
}

/// Takes a site out of the configuration; what its pages kept (sign-ins, cookies) stays in its profile.
pub fn remove_site(path: &Path, id: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        migrate_sites(path)?;
        let mut doc = read_document(path)?;
        let Some(sites) = doc.get_mut("site").and_then(Item::as_array_of_tables_mut) else { return Ok(()) };
        let before = sites.len();
        sites.retain(|t| t.get("id").and_then(Item::as_str) != Some(id));
        if sites.len() == before {
            return Err(format!("{}: no site {id}", path.display()));
        }
        write_document(path, &doc)
    })
}

/// An account switched on or off: off, it keeps its settings and is neither synced nor shown.
pub fn set_enabled(path: &Path, id: &str, on: bool) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        if on {
            table.remove("enabled");
        } else {
            table["enabled"] = value(false);
        }
        write_document(path, &doc)
    })
}

fn append_account(path: &Path, mut table: Table) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        // Comments at the end of the file stay above what is appended, where they
        // were written: below it, a commented `language = …` would land inside the account.
        let trailing = doc.trailing().as_str().unwrap_or("").trim_end().to_string();
        table.decor_mut().set_prefix(if trailing.trim().is_empty() { "\n".to_string() } else { format!("{trailing}\n\n") });
        doc.set_trailing("");
        let accounts = doc.entry("account").or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
        let accounts = accounts.as_array_of_tables_mut().ok_or_else(|| format!("{}: `account` is not a list of tables", path.display()))?;
        accounts.push(table);
        write_document(path, &doc)
    })
}

/// Moves an account `delta` places among those of its kind (sites among
/// sites): the order the lists show them in. At either end, it stays.
pub fn move_account(path: &Path, id: &str, delta: i64) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let Some(accounts) = doc.get_mut("account").and_then(Item::as_array_of_tables_mut) else { return Ok(()) };
        let mut tables: Vec<Table> = accounts.iter().cloned().collect();
        let kind_of = |t: &Table| t.get("kind").and_then(Item::as_str).unwrap_or("").to_string();
        let Some(from) = tables.iter().position(|t| t.get("id").and_then(Item::as_str) == Some(id)) else { return Ok(()) };
        let kind = kind_of(&tables[from]);
        let same: Vec<usize> = tables.iter().enumerate().filter(|(_, t)| kind_of(t) == kind).map(|(i, _)| i).collect();
        let at = same.iter().position(|&i| i == from).unwrap_or(0) as i64;
        let Some(&to) = usize::try_from(at + delta).ok().and_then(|t| same.get(t)) else { return Ok(()) };
        // The tables trade places; each keeps the comments above it.
        swap_tables(&mut tables, from, to);
        let mut moved = ArrayOfTables::new();
        for table in tables {
            moved.push(table);
        }
        *accounts = moved;
        write_document(path, &doc)
    })
}

/// Removes an account from the configuration. Its mail and its password are not touched here.
pub fn remove_account(path: &Path, id: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let accounts = doc.get_mut("account").and_then(Item::as_array_of_tables_mut);
        let Some(accounts) = accounts else { return Ok(()) };
        let index = accounts.iter().position(|t| t.get("id").and_then(Item::as_str) == Some(id));
        if let Some(index) = index {
            accounts.remove(index);
        }
        write_document(path, &doc)
    })
}

/// Records the authserv-ids to trust for an account (learned at its first sync).
pub fn set_trusted_ids(path: &Path, id: &str, ids: &[String]) -> Result<(), String> {
    set_account_item(path, id, "trusted_authserv_ids", value(ids.iter().map(String::as_str).collect::<Array>()))
}

/// How an account signs in: `Some("google")` for Google's sign-in,
/// `Some("microsoft")` for Microsoft's (an access token), None for a password
/// (an app password given instead).
pub fn set_auth(path: &Path, id: &str, auth: Option<&str>) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        match auth {
            Some(auth) => set_account_item(path, id, "auth", value(auth)),
            None => {
                let mut doc = read_document(path)?;
                let table = doc
                    .get_mut("account")
                    .and_then(Item::as_array_of_tables_mut)
                    .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
                    .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
                table.remove("auth");
                write_document(path, &doc)
            }
        }
    })
}

/// An account signed in again with Microsoft's sign-in (docs/microsoft.md),
/// one added with a password before among them: how it signs in, its
/// servers and its user name, written at once from `account`.
pub fn set_sign_in(path: &Path, account: &Account) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let id = account.id.as_str();
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        match &account.auth {
            Some(auth) => table["auth"] = value(auth.as_str()),
            None => drop(table.remove("auth")),
        }
        if let Some(host) = &account.host {
            table["host"] = value(host.as_str());
        }
        table["port"] = value(i64::from(account.port_or_default()));
        table["security"] = value(account.security.as_str());
        match &account.username {
            Some(username) => table["username"] = value(username.as_str()),
            None => drop(table.remove("username")),
        }
        match &account.microsoft_kind {
            Some(kind) => table["microsoft_kind"] = value(kind.as_str()),
            None => drop(table.remove("microsoft_kind")),
        }
        if let Some(host) = &account.smtp_host {
            table["smtp_host"] = value(host.as_str());
            table["smtp_port"] = value(i64::from(account.smtp_port_or_default()));
            table["smtp_security"] = value(account.smtp_security.as_str());
        }
        write_document(path, &doc)
    })
}

/// An account's servers and user name as `account` has them, written at once
/// (`sioul_sync::servers::correct`): its receiving server; its sending
/// server, or none (found again at the first message sent). Nothing else of
/// it changes.
pub fn set_servers(path: &Path, account: &Account) -> Result<(), String> {
    let host = account.host.as_deref().ok_or_else(|| format!("{}: no server", account.id))?;
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let id = account.id.as_str();
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        table["host"] = value(host);
        table["port"] = value(i64::from(account.port_or_default()));
        table["security"] = value(account.security.as_str());
        match &account.username {
            Some(username) => table["username"] = value(username.as_str()),
            None => drop(table.remove("username")),
        }
        match &account.smtp_host {
            Some(host) => {
                table["smtp_host"] = value(host.as_str());
                table["smtp_port"] = value(i64::from(account.smtp_port_or_default()));
                table["smtp_security"] = value(account.smtp_security.as_str());
            }
            None => ["smtp_host", "smtp_port", "smtp_security"].iter().for_each(|key| drop(table.remove(key))),
        }
        write_document(path, &doc)
    })
}

/// Records an account's sending server (found from its address when first needed).
pub fn set_smtp(path: &Path, id: &str, host: &str, port: u16, security: Security) -> Result<(), String> {
    set_account_item(path, id, "smtp_host", value(host))?;
    set_account_item(path, id, "smtp_port", value(i64::from(port)))?;
    set_account_item(path, id, "smtp_security", value(security.as_str()))
}

/// Days of history from a setting in weeks: two weeks by default, None for everything (0).
pub fn history_days(weeks: Option<u32>) -> Option<i64> {
    match weeks.unwrap_or(DEFAULT_HISTORY_WEEKS) {
        0 => None,
        weeks => Some(i64::from(weeks) * 7),
    }
}

/// Weeks of history when the configuration says nothing.
pub const DEFAULT_HISTORY_WEEKS: u32 = 2;

/// Minutes between two fetches of the folders the server does not push.
pub const DEFAULT_FETCH_MINUTES: u32 = 5;

/// Sets how far back mail and the agenda reach, in weeks (0 for everything).
pub fn set_history(path: &Path, weeks: u32) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        doc["history_weeks"] = value(i64::from(weeks));
        write_document(path, &doc)
    })
}

/// Sets an account's priority; "average", the default, is written too, so the choice shows.
pub fn set_priority(path: &Path, id: &str, priority: Priority) -> Result<(), String> {
    set_account_item(path, id, "priority", value(priority.as_str()))
}

/// Sets an address's colour in the mailbox (one of the palette's eight);
/// none takes it out, back to the palette's order of priority.
pub fn set_colour(path: &Path, id: &str, colour: Option<u8>) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        match colour.filter(|c| usize::from(*c) < PALETTE) {
            Some(colour) => table["colour"] = value(i64::from(colour)),
            None => {
                table.remove("colour");
            }
        }
        write_document(path, &doc)
    })
}

/// How many colours an address's mark may take (Theme.qml's tints).
pub const PALETTE: usize = 8;

/// Your name as recipients see it and your signature, as the form « Name and signature » gives them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Writing {
    pub name: String,
    /// In Markdown.
    pub signature: String,
    /// Kept pictures' names, "" for none.
    pub photo: String,
    pub logo: String,
    /// As `Account::signature_links` holds them.
    pub links: Vec<String>,
    pub pictures_in_replies: bool,
}

/// Sets your name as recipients see it and your signature; what is empty is removed. What is as
/// the form opened with it (`opened`) is left as the file has it now, which another device may
/// have changed meanwhile.
pub fn set_writing(path: &Path, id: &str, writing: &Writing, opened: Option<&Writing>) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        let texts = |w: &Writing| [("name", w.name.trim().to_string()), ("signature", w.signature.trim().to_string()), ("signature_photo", w.photo.trim().to_string()), ("signature_logo", w.logo.trim().to_string())];
        let before = opened.map(texts);
        for (key, text) in texts(writing) {
            if before.as_ref().is_some_and(|before| before.contains(&(key, text.clone()))) {
                continue;
            }
            if text.is_empty() {
                table.remove(key);
            } else {
                table[key] = value(text);
            }
        }
        if opened.is_none_or(|opened| opened.links != writing.links) {
            if writing.links.is_empty() {
                table.remove("signature_links");
            } else {
                table["signature_links"] = value(writing.links.iter().map(String::as_str).collect::<toml_edit::Array>());
            }
        }
        if opened.is_none_or(|opened| opened.pictures_in_replies != writing.pictures_in_replies) {
            if writing.pictures_in_replies {
                table["signature_pictures_in_replies"] = value(true);
            } else {
                table.remove("signature_pictures_in_replies");
            }
        }
        write_document(path, &doc)
    })
}

/// A setting's value, as the window gives it back.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Ints(Vec<i64>),
    Texts(Vec<String>),
    Windows(Vec<WindowValue>),
    TimeOff(Vec<TimeOffValue>),
    /// Times for you (`[[for_you]]`): each needs its from and to, so that a
    /// list of routes or of names never reads as one.
    ForYou(Vec<crate::for_you::ForYou>),
    Routes(Vec<crate::projects::RouteValue>),
    /// Names with their ids: kinds of task, categories. Shown, never read back.
    Named(Vec<NamedValue>),
    /// One name changed: renamed (`from`, `to`), taken away (`to` empty), added (`from` empty).
    Rename(RenameValue),
}

/// A name and what it stands for.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NamedValue {
    pub id: String,
    pub label: String,
    /// Why it cannot be renamed or taken away here (Google's calendars); empty when it can.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub locked: String,
    /// Said beside it, not part of its name: where a calendar lives.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// One name changed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RenameValue {
    pub from: String,
    pub to: String,
}

/// Days off, as the settings edit them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TimeOffValue {
    /// Its id, when it has one (`TimeOff::id`): an edit of it names it so.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// "2026-12-24".
    pub from: String,
    pub until: String,
    #[serde(default)]
    pub label: String,
    /// "vacation", "sick", "other" (`TimeOff::kind`); "" a vacation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}

/// A day's hours, as the settings edit them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WindowValue {
    pub day: String,
    pub start: String,
    /// "17:00".
    #[serde(default)]
    pub end: String,
    /// Older form of the end, read and not written.
    #[serde(default)]
    pub minutes: u32,
    /// Where the person usually is then (`AdminWindow::place`): None, as the range had it (a
    /// writer that knows nothing of it takes nothing away); "" takes it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// Where the person usually is during each of `windows`: what it says; where it says nothing
/// (None), what the file had (`tables`) for the same range, or for the one it was before its start
/// or its end moved (the day's ranges that are no longer there, as many as there are new ones).
fn window_places<'a>(tables: impl Iterator<Item = &'a Table>, windows: &[WindowValue]) -> Vec<Option<String>> {
    type Range = (String, String, String);
    let text = |t: &Table, key: &str| t.get(key).and_then(Item::as_str).unwrap_or_default().trim().to_string();
    let new: Vec<Range> = windows.iter().map(|w| (w.day.trim().to_lowercase(), w.start.trim().to_string(), w.end.trim().to_string())).collect();
    let had: Vec<(Range, String)> = tables.map(|t| ((text(t, "day").to_lowercase(), text(t, "start"), text(t, "end")), text(t, "place"))).collect();
    let moved = |day: &str| -> Option<Vec<(usize, &str)>> {
        let gone: Vec<&str> = had.iter().filter(|(range, _)| range.0 == day && !new.contains(range)).map(|(_, place)| place.as_str()).collect();
        let come: Vec<usize> = (0..new.len()).filter(|&i| new[i].0 == day && !had.iter().any(|(range, _)| *range == new[i])).collect();
        (gone.len() == come.len()).then(|| come.into_iter().zip(gone).collect())
    };
    let kept = |i: usize| match had.iter().find(|(range, _)| *range == new[i]) {
        Some((_, place)) => Some(place.clone()),
        None => moved(&new[i].0)?.into_iter().find(|(at, _)| *at == i).map(|(_, place)| place.to_string()),
    };
    windows.iter().enumerate().map(|(i, w)| w.place.clone().or_else(|| kept(i)).map(|p| p.trim().to_string()).filter(|p| !p.is_empty())).collect()
}

impl SettingValue {
    /// As a TOML item: an empty text or list removes the key (the default comes back).
    fn item(&self) -> Option<Item> {
        Some(match self {
            SettingValue::Bool(b) => value(*b),
            SettingValue::Int(n) => value(*n),
            SettingValue::Float(f) => value(*f),
            SettingValue::Text(t) if t.trim().is_empty() => return None,
            SettingValue::Text(t) => value(t.trim()),
            SettingValue::Ints(list) if list.is_empty() => return None,
            SettingValue::Ints(list) => value(list.iter().copied().collect::<Array>()),
            SettingValue::Texts(list) if list.is_empty() => return None,
            SettingValue::Texts(list) => value(list.iter().map(String::as_str).collect::<Array>()),
            SettingValue::Windows(_) | SettingValue::TimeOff(_) | SettingValue::ForYou(_) | SettingValue::Routes(_) | SettingValue::Named(_) | SettingValue::Rename(_) => return None,
        })
    }
}

/// The times for you (`[[for_you]]`) as `list` says them, in its order:
/// each one already there, named by its id, keeps its own table (what a
/// newer Sioul wrote in it stays), its fields set; a new one takes an id; one
/// whose hours do not read is refused, said; an entry of the file that does
/// not read is kept as it is, at the end. Nothing about what the person did
/// is written: there is no such field.
fn set_for_you(doc: &mut DocumentMut, list: &[crate::for_you::ForYou]) -> Result<(), String> {
    let key = "for_you";
    let mut there: Vec<Table> = doc.get(key).and_then(Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
    let reads = |t: &Table| toml::from_str::<crate::for_you::ForYou>(&t.to_string()).is_ok();
    let unread: Vec<Table> = there.iter().filter(|t| !reads(t)).cloned().collect();
    there.retain(reads);
    let mut tables = ArrayOfTables::new();
    let mut ids: Vec<String> = Vec::new();
    for one in list {
        let Some((from, to)) = one.times() else {
            return Err(format!("{key}: two times, as 18:00 and 19:30"));
        };
        if from == to {
            return Err(format!("{key}: its end differs from its start"));
        }
        let id = Some(one.id.trim().to_string()).filter(|id| !id.is_empty() && !ids.contains(id)).unwrap_or_else(crate::for_you::new_id);
        ids.push(id.clone());
        let mut table = match there.iter().position(|t| t.get("id").and_then(Item::as_str) == Some(id.as_str())) {
            Some(at) => there.remove(at),
            None => Table::new(),
        };
        table["id"] = value(id.as_str());
        let text = |table: &mut Table, name: &str, text: &str| {
            if text.trim().is_empty() {
                table.remove(name);
            } else {
                table[name] = value(text.trim());
            }
        };
        text(&mut table, "name", &one.name);
        table["from"] = value(crate::for_you::hh_mm(from));
        table["to"] = value(crate::for_you::hh_mm(to));
        // Every day, the default, is written too: what a list says reads the same on every Sioul.
        table["days"] = value(one.days.iter().copied().collect::<Array>());
        table["before"] = value(one.before);
        table["opening"] = value(one.opening);
        text(&mut table, "open", &one.open);
        tables.push(table);
    }
    for table in unread {
        tables.push(table);
    }
    if tables.is_empty() {
        doc.remove(key);
    } else {
        doc[key] = Item::ArrayOfTables(tables);
    }
    Ok(())
}

/// Sets one setting in the file, in place, keeping its comments and order:
/// `history_weeks`, `reading.size` (a table's key), `account.<id>.priority`
/// (an account's), `window` (every admin window at once). An empty value
/// removes the key, so its default comes back.
pub fn set_value(path: &Path, key: &str, setting: &SettingValue) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if key == "time_off" {
            let days: &[TimeOffValue] = match setting {
                SettingValue::TimeOff(days) => days,
                // An empty list reads as the first kind of list it fits, numbers: none.
                SettingValue::Ints(none) if none.is_empty() => &[],
                _ => return Err(format!("{key}: days off expected")),
            };
            let date = |text: &str| -> Result<toml_edit::Datetime, String> {
                let d: jiff::civil::Date = text.trim().parse().map_err(|_| format!("{text}: a day as 2026-12-24"))?;
                Ok(toml_edit::Datetime { date: Some(toml_edit::Date { year: d.year() as u16, month: d.month() as u8, day: d.day() as u8 }), time: None, offset: None })
            };
            // Each day off already there keeps its table (its id, given when the
            // sharing took format 2, and what else it holds); a new one takes an
            // id of its own once the list carries ids (format 2: one id per day off).
            let mut there: Vec<Table> = doc.get(key).and_then(Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
            let with_ids = there.iter().any(|t| t.get("id").and_then(Item::as_str).is_some_and(|id| !id.is_empty()));
            // A vacation's kind, written only when it is not a vacation (unsaid reads as one).
            let kind_of = |kind: &str| -> Option<&'static str> {
                match kind.trim() {
                    "sick" => Some("sick"),
                    "other" => Some("other"),
                    _ => None,
                }
            };
            let same = |t: &Table, from: &toml_edit::Datetime, until: &toml_edit::Datetime, label: &str, kind: Option<&str>| {
                t.get("from").and_then(Item::as_datetime) == Some(from) && t.get("until").and_then(Item::as_datetime) == Some(until) && t.get("label").and_then(Item::as_str).unwrap_or_default() == label && t.get("kind").and_then(Item::as_str).and_then(kind_of) == kind
            };
            // An entry that does not read (no day, or no date) is shown nowhere: kept as it is, at the end.
            let reads = |t: &Table| toml::from_str::<TimeOff>(&t.to_string()).is_ok();
            let unread: Vec<Table> = there.iter().filter(|t| !reads(t)).cloned().collect();
            there.retain(reads);
            let mut tables = ArrayOfTables::new();
            for off in days {
                let (from, until, label, kind) = (date(&off.from)?, date(&off.until)?, off.label.trim(), kind_of(&off.kind));
                let set_kind = |table: &mut Table| match kind {
                    Some(kind) => table["kind"] = value(kind),
                    None => {
                        table.remove("kind");
                    }
                };
                // Named by its id: changed in its own table, which keeps its id and the rest.
                if let Some(at) = there.iter().position(|t| !off.id.is_empty() && t.get("id").and_then(Item::as_str) == Some(off.id.as_str())) {
                    let mut table = there.remove(at);
                    table["from"] = value(from);
                    table["until"] = value(until);
                    if label.is_empty() {
                        table.remove("label");
                    } else {
                        table["label"] = value(label);
                    }
                    set_kind(&mut table);
                    tables.push(table);
                    continue;
                }
                if let Some(at) = there.iter().position(|t| same(t, &from, &until, label, kind)) {
                    tables.push(there.remove(at));
                    continue;
                }
                let mut table = Table::new();
                // A sick leave or another kind takes an id even before the sharing's format 2:
                // a Sioul 0.0.11 changes an entry named by its id in its own table, its kind
                // kept, where it rewrote one without an id whole, the kind lost (F31).
                if with_ids || kind.is_some() {
                    table["id"] = value(crate::ids::new());
                }
                table["from"] = value(from);
                table["until"] = value(until);
                if !label.is_empty() {
                    table["label"] = value(label);
                }
                set_kind(&mut table);
                tables.push(table);
            }
            for table in unread {
                tables.push(table);
            }
            let before = vacation_spans(&doc);
            if tables.is_empty() {
                doc.remove(key);
            } else {
                doc[key] = Item::ArrayOfTables(tables);
            }
            // Their days changed: stamped now, in the shared settings, for the
            // series that pause during them (`series::Version::Edited`).
            if vacation_spans(&doc) != before {
                let mark = doc.entry("vacations").or_insert(Item::Table(Table::new()));
                if let Some(mark) = mark.as_table_like_mut() {
                    mark.insert("stamp", value(jiff::Timestamp::now().to_string()));
                }
            }
            return write_document(path, &doc);
        }
        if key == "for_you" {
            let list: &[crate::for_you::ForYou] = match setting {
                SettingValue::ForYou(list) => list,
                // An empty list reads as the first kind of list it fits, numbers: none.
                SettingValue::Ints(none) if none.is_empty() => &[],
                _ => return Err(format!("{key}: times for you expected")),
            };
            set_for_you(&mut doc, list)?;
            return write_document(path, &doc);
        }
        if key == "window" || key == "window.admin" || key == "window.leisure" || key == "window.household" || key == "office_hours" {
            let windows: &[WindowValue] = match setting {
                SettingValue::Windows(windows) => windows,
                // An empty list reads as the first kind of list it fits, numbers: none.
                SettingValue::Ints(none) if none.is_empty() => &[],
                _ => return Err(format!("{key}: windows expected")),
            };
            // The week's hours of one kind: those of the other kinds stay as they are.
            let (table_key, kind) = match key {
                "window.admin" => ("window", "admin"),
                "window.leisure" => ("window", "leisure"),
                "window" => ("window", "work"),
                // « Ménage »'s hours are a list of their own (`[[household_window]]`), whole, no kind written.
                "window.household" => ("household_window", ""),
                other => (other, ""),
            };
            let kind_of = |t: &Table| match t.get("kind").and_then(Item::as_str) {
                Some("admin") => "admin",
                Some("leisure") => "leisure",
                _ => "work",
            };
            let mut tables = ArrayOfTables::new();
            if !kind.is_empty()
                && let Some(old) = doc.get(table_key).and_then(Item::as_array_of_tables)
            {
                for table in old.iter().filter(|t| kind_of(t) != kind) {
                    tables.push(table.clone());
                }
            }
            // A day holds one range or several (09:00–12:00 and 14:00–17:00, as
            // Settings ▸ Hours offers them); only the same range given twice is
            // written once. Up to Sioul 0.2.5 a day kept its first range alone here,
            // and a second range saved in the window was lost.
            let mut seen: Vec<(String, String, String, u32)> = Vec::new();
            let places = window_places(doc.get(table_key).and_then(Item::as_array_of_tables).into_iter().flat_map(ArrayOfTables::iter).filter(|t| kind.is_empty() || kind_of(t) == kind), windows);
            for (w, place) in windows.iter().zip(places) {
                let same = (w.day.trim().to_lowercase(), w.start.trim().to_string(), w.end.trim().to_string(), w.minutes);
                if seen.contains(&same) {
                    continue;
                }
                seen.push(same);
                let mut table = Table::new();
                table["day"] = value(w.day.as_str());
                table["start"] = value(w.start.as_str());
                if w.end.is_empty() {
                    table["minutes"] = value(i64::from(w.minutes));
                } else {
                    table["end"] = value(w.end.as_str());
                }
                if kind == "admin" || kind == "leisure" {
                    table["kind"] = value(kind);
                }
                if let Some(place) = place {
                    table["place"] = value(place);
                }
                tables.push(table);
            }
            if tables.is_empty() {
                doc.remove(table_key);
            } else {
                doc[table_key] = Item::ArrayOfTables(tables);
            }
            return write_document(path, &doc);
        }
        // A site's field: in `[[site]]`, where an older file's sites are moved first.
        if let Some(rest) = key.strip_prefix("site.") {
            let (id, field) = rest.rsplit_once('.').ok_or_else(|| format!("{key}: site.<id>.<field> expected"))?;
            drop(doc);
            migrate_sites(path)?;
            let mut doc = read_document(path)?;
            let table = doc
                .get_mut("site")
                .and_then(Item::as_array_of_tables_mut)
                .and_then(|sites| sites.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
                .ok_or_else(|| format!("{}: no site {id}", path.display()))?;
            match setting.item() {
                Some(item) => table[field] = item,
                None => {
                    table.remove(field);
                }
            }
            return write_document(path, &doc);
        }
        if let Some(rest) = key.strip_prefix("account.") {
            let (id, field) = rest.rsplit_once('.').ok_or_else(|| format!("{key}: account.<id>.<field> expected"))?;
            let table = doc
                .get_mut("account")
                .and_then(Item::as_array_of_tables_mut)
                .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
                .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
            match setting.item() {
                Some(item) => table[field] = item,
                None => {
                    table.remove(field);
                }
            }
            return write_document(path, &doc);
        }
        match key.split_once('.') {
            Some((table, field)) => {
                if !doc.contains_key(table) {
                    doc[table] = toml_edit::table();
                }
                // A table written inline (`reading = { size = 18 }`) is a table too.
                let mut section = doc[table].as_table_like_mut().ok_or_else(|| format!("{}: {table} is not a table", path.display()))?;
                // A key of a table inside it (`tasks.dry.rain_chance`): each table on the way made when missing.
                let mut field = field;
                while let Some((inner, rest)) = field.split_once('.') {
                    if section.get(inner).is_none() {
                        section.insert(inner, toml_edit::table());
                    }
                    section = section.get_mut(inner).and_then(Item::as_table_like_mut).ok_or_else(|| format!("{}: {inner} is not a table", path.display()))?;
                    field = rest;
                }
                match setting.item() {
                    // In place: the comments above the key stay.
                    Some(item) => match section.get_mut(field) {
                        Some(slot) => *slot = item,
                        None => {
                            section.insert(field, item);
                        }
                    },
                    None => {
                        section.remove(field);
                    }
                }
            }
            None => match setting.item() {
                Some(item) => doc[key] = item,
                None => {
                    doc.remove(key);
                }
            },
        }
        write_document(path, &doc)
    })
}

fn set_account_item(path: &Path, id: &str, key: &str, item: Item) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        let table = doc
            .get_mut("account")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|accounts| accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)))
            .ok_or_else(|| format!("{}: no account {id}", path.display()))?;
        table[key] = item;
        write_document(path, &doc)
    })
}

/// A table's keys written at once, each a list of words (`Some`) or taken
/// out (`None`), the table kept even empty (it says it was written); and
/// `remove`, keys or tables taken out ("reach", "pause.doses"): one write,
/// the comments kept (`attention`'s rows, the older keys they replace).
pub fn set_table(path: &Path, table: &str, keys: &[(String, Option<Vec<String>>)], remove: &[&str]) -> Result<(), String> {
    set_table_ranked(path, table, &words_items(keys), remove, &|_: &str| None)
}

/// Each key's words as the value a table holds (a list of words), or none.
pub fn words_items(keys: &[(String, Option<Vec<String>>)]) -> Vec<(String, Option<Item>)> {
    keys.iter().map(|(key, words)| (key.clone(), words.as_ref().map(|w| value(w.iter().map(String::as_str).collect::<Array>())))).collect()
}

/// A key's place among a table's keys (`set_table_ranked`): none for a key it
/// says nothing of.
pub type Rank<'a> = &'a dyn Fn(&str) -> Option<(u32, String)>;

/// `set_table` with values of any kind, a key set for the first time put
/// among the others as `rank` orders them: right before the nearest key it
/// ranks after it, else at the end; a key it does not rank, and the keys
/// already there, stay where they are, their comments with them. So a key
/// taken out and set again comes back where it was, and a table Sioul wrote
/// reads the same byte for byte (`attention::rank`: the start, the matrix's
/// rows in their order, then the sources' by id).
pub fn set_table_ranked(path: &Path, table: &str, keys: &[(String, Option<Item>)], remove: &[&str], rank: Rank) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        for key in remove {
            match key.split_once('.') {
                Some((outer, field)) => {
                    if let Some(section) = doc.get_mut(outer).and_then(Item::as_table_like_mut) {
                        section.remove(field);
                    }
                }
                None => {
                    doc.remove(key);
                }
            }
        }
        if !doc.contains_key(table) {
            doc[table] = toml_edit::table();
        }
        if doc[table].as_table_like().is_none() {
            return Err(format!("{}: {table} is not a table", path.display()));
        }
        for (key, item) in keys {
            match item {
                Some(item) => {
                    let item = item.clone();
                    if let Some(slot) = doc[table].as_table_like_mut().and_then(|s| s.get_mut(key)) {
                        *slot = item;
                        continue;
                    }
                    match doc[table].as_table_mut() {
                        Some(section) => insert_ranked(section, key, item, rank),
                        // A table written inline (`attention = { … }`): at its end.
                        None => {
                            if let Some(section) = doc[table].as_table_like_mut() {
                                section.insert(key, item);
                            }
                        }
                    }
                }
                None => {
                    if let Some(section) = doc[table].as_table_like_mut() {
                        section.remove(key);
                    }
                }
            }
        }
        write_document(path, &doc)
    })
}

/// A table taken out of the file when it holds no key any more (a section
/// left empty by the last key taken out of it).
pub fn drop_empty_table(path: &Path, table: &str) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if doc.get(table).and_then(Item::as_table_like).is_some_and(|t| t.is_empty()) {
            doc.remove(table);
            return write_document(path, &doc);
        }
        Ok(())
    })
}

/// A key new to `section`, put right before the nearest key `rank` orders
/// after it (those from there on taken out with their comments and put
/// back after it, in their order); else at the end.
fn insert_ranked(section: &mut Table, key: &str, item: Item, rank: Rank) {
    let Some(mine) = rank(key) else {
        section.insert(key, item);
        return;
    };
    let names: Vec<String> = section.iter().map(|(k, _)| k.to_string()).collect();
    let at = names.iter().enumerate().filter_map(|(i, k)| rank(k).filter(|r| *r > mine).map(|r| (r, i))).min().map(|(_, i)| i);
    let Some(at) = at else {
        section.insert(key, item);
        return;
    };
    let moved: Vec<(toml_edit::Key, Item)> = names[at..].iter().filter_map(|k| section.remove_entry(k)).collect();
    section.insert(key, item);
    for (k, v) in moved {
        section.insert_formatted(&k, v);
    }
}

/// A day as people write it: as ISO 8601 (2027-01-01), or day first, with
/// slashes, dots or dashes (01/01/2027, 1.1.2027, 01-01-2027), as a French
/// form, a German one or a British letter writes it; the year in four
/// digits. None for anything else, an empty text too: a day that does not
/// read is said where it matters (`invoice::life::checks`, `books::unread_of`),
/// never taken for another.
pub fn read_day(text: &str) -> Option<jiff::civil::Date> {
    let text = text.trim();
    if let Some(day) = text.get(..10).and_then(|d| d.parse::<jiff::civil::Date>().ok()) {
        return Some(day);
    }
    let parts: Vec<&str> = text.split(['/', '.', '-']).map(str::trim).collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let n = |p: &str| p.parse::<i16>().ok();
    let (year, month, day) = if parts[0].len() == 4 {
        (n(parts[0])?, n(parts[1])?, n(parts[2])?)
    } else if parts[2].len() == 4 {
        (n(parts[2])?, n(parts[1])?, n(parts[0])?)
    } else {
        return None;
    };
    jiff::civil::Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
}

/// The lists of `[invoice]` Settings ▸ Invoices writes whole: identifiers,
/// the dated VAT schemes, bank accounts, legal lines, your contribution rates.
pub const INVOICE_LISTS: [&str; 5] = ["id", "tax", "bank", "line", "contribution"];

/// Writes one of `[invoice]`'s lists whole (`INVOICE_LISTS`), as
/// `[[invoice.<list>]]` tables in their order, each a table of its texts,
/// numbers and switches; an empty one is taken out. The rest of the file
/// and its comments stay; what would not read back is refused
/// (`write_document`).
pub fn set_invoice_list(path: &Path, list: &str, rows: &[toml::Table]) -> Result<(), String> {
    if !INVOICE_LISTS.contains(&list) {
        return Err(format!("invoice.{list}: no such list"));
    }
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        if !doc.contains_key("invoice") {
            doc["invoice"] = Item::Table(Table::new());
        }
        let invoice = doc["invoice"].as_table_mut().ok_or_else(|| format!("{}: invoice is not a table", path.display()))?;
        if rows.is_empty() {
            invoice.remove(list);
        } else {
            let mut tables = ArrayOfTables::new();
            for row in rows {
                let written: DocumentMut = toml::to_string(row).map_err(|e| e.to_string())?.parse().map_err(|e| format!("{e}"))?;
                let mut table = Table::new();
                for (key, item) in written.iter() {
                    table.insert(key, item.clone());
                }
                tables.push(table);
            }
            invoice.insert(list, Item::ArrayOfTables(tables));
        }
        write_document(path, &doc)
    })
}

/// Writes the mail filters whole, in their order, as `[[mail.filter]]`
/// tables, each condition and each action an inline table on a line of its
/// own (`rules::Filter`); the rest of the file and its comments stay. None:
/// the list is taken out.
pub fn set_filters(path: &Path, filters: &[crate::rules::Filter]) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = read_document(path)?;
        // A filter a newer Sioul wrote, holding what this one does not know
        // (`Filter::unknown`), is written back as it was while nothing of it
        // changed here: its words kept, not "unknown".
        let before: Vec<(crate::rules::Filter, Table)> = doc
            .get("mail")
            .and_then(|mail| mail.get("filter"))
            .and_then(Item::as_array_of_tables)
            .map(|list| list.iter().filter_map(|table| toml::from_str::<crate::rules::Filter>(&table.to_string()).ok().map(|filter| (filter, table.clone()))).collect())
            .unwrap_or_default();
        if !doc.contains_key("mail") {
            let mut mail = Table::new();
            mail.set_implicit(true);
            doc["mail"] = Item::Table(mail);
        }
        let mail = doc["mail"].as_table_mut().ok_or_else(|| format!("{}: mail is not a table", path.display()))?;
        if filters.is_empty() {
            mail.remove("filter");
        } else {
            let mut tables = ArrayOfTables::new();
            for filter in filters {
                match before.iter().find(|(was, _)| filter.unknown() && was == filter) {
                    // Its values as they were, in a table of its own (not its old place in the file).
                    Some((_, was)) => {
                        let mut kept = Table::new();
                        for (key, item) in was.iter() {
                            kept.insert(key, item.clone());
                        }
                        tables.push(kept);
                    }
                    None => tables.push(filter_table(filter)?),
                }
            }
            mail.insert("filter", Item::ArrayOfTables(tables));
        }
        write_document(path, &doc)
    })
}

/// One filter as its table, through what `rules::Filter` writes (the usual
/// values left out); its lists of conditions and actions inline.
fn filter_table(filter: &crate::rules::Filter) -> Result<Table, String> {
    let text = toml::to_string(filter).map_err(|e| e.to_string())?;
    let written: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let mut table = Table::new();
    for (key, item) in written.iter() {
        let item = match item {
            Item::ArrayOfTables(list) => {
                let mut array = Array::new();
                for element in list.iter() {
                    let mut inline = element.clone().into_inline_table();
                    inline.fmt();
                    let mut element = toml_edit::Value::InlineTable(inline);
                    element.decor_mut().set_prefix("\n    ");
                    array.push_formatted(element);
                }
                array.set_trailing_comma(true);
                array.set_trailing("\n");
                value(array)
            }
            other => other.clone(),
        };
        table.insert(key, item);
    }
    Ok(table)
}

pub(crate) fn read_document(path: &Path) -> Result<DocumentMut, String> {
    let text = match crate::files::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::from(BORN),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {}", path.display(), toml_parse_error(&text, e.span(), &e.to_string())))
}

/// A parser's byte span as a position in the exact TOML text presented to it.
fn toml_parse_error(text: &str, span: Option<std::ops::Range<usize>>, detail: &str) -> String {
    let mut offset = span.map_or(0, |span| span.start).min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
    format!("TOML syntax error at line {line}, column {column} (byte {offset}): {detail}")
}

/// Sets one dotted table key to a TOML literal, preserving the rest of the
/// document. `write_document` validates the resulting Config and routes its
/// atomic write through the sealed-store filesystem door.
pub fn set_toml_literal(path: &Path, dotted_key: &str, literal: &str) -> Result<(), String> {
    let parts: Vec<&str> = dotted_key.split('.').collect();
    if parts.is_empty() || parts.iter().any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')) {
        return Err("the key is a dotted path of plain TOML table keys, such as mcp.texts; array entries and quoted keys are not supported".into());
    }
    let wrapped = format!("value = {literal}\n");
    let value_document: DocumentMut = wrapped.parse().map_err(|e: toml_edit::TomlError| {
        let span = e.span().map(|span| span.start.saturating_sub("value = ".len())..span.end.saturating_sub("value = ".len()));
        format!("value is not a TOML literal: {}", toml_parse_error(literal, span, &e.to_string()))
    })?;
    let replacement = value_document.get("value").cloned().ok_or_else(|| "value is not a TOML literal".to_string())?;
    crate::filelock::with_lock(path, || {
        let mut document = read_document(path)?;
        set_value_in_table(document.as_table_mut(), &parts, replacement)?;
        write_document(path, &document)
    })
}

/// Takes one dotted table key out (an agent's setting given null: Sioul's
/// default again), the rest of the document kept; a table left empty by it
/// stays, as `set_toml_literal` leaves one. Nothing there, nothing written.
pub fn remove_toml_key(path: &Path, dotted_key: &str) -> Result<(), String> {
    let parts: Vec<&str> = dotted_key.split('.').collect();
    if parts.is_empty() || parts.iter().any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')) {
        return Err("the key is a dotted path of plain TOML table keys, such as reading.size".into());
    }
    crate::filelock::with_lock(path, || {
        let mut document = read_document(path)?;
        if !remove_in(document.as_table_mut(), &parts) {
            return Ok(());
        }
        write_document(path, &document)
    })
}

/// The key at `parts` taken out of `table`, down its tables: whether it was there.
fn remove_in(table: &mut dyn toml_edit::TableLike, parts: &[&str]) -> bool {
    match parts {
        [] => false,
        [last] => table.remove(last).is_some(),
        [first, rest @ ..] => table.get_mut(first).and_then(Item::as_table_like_mut).is_some_and(|inner| remove_in(inner, rest)),
    }
}

fn set_value_in_table(table: &mut Table, path: &[&str], replacement: Item) -> Result<(), String> {
    let (key, rest) = path.split_first().ok_or_else(|| "the key is empty".to_string())?;
    if rest.is_empty() {
        table.insert(key, replacement);
        return Ok(());
    }
    if !table.contains_key(key) {
        let mut nested = Table::new();
        nested.set_implicit(true);
        table.insert(key, Item::Table(nested));
    }
    let item = table.get_mut(key).expect("just inserted or found");
    let nested = item.as_table_mut().ok_or_else(|| format!("{key} is not a TOML table, so the remaining dotted key cannot be set"))?;
    set_value_in_table(nested, rest, replacement)
}

/// Writes next to the file, then renames, so a crash never leaves half a
/// configuration. A configuration that is a link (kept in a dotfiles folder)
/// is written where it points, the link kept.
pub(crate) fn write_document(path: &Path, doc: &DocumentMut) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let target = crate::files::canonicalize(path).ok().filter(|_| path.is_symlink());
    let path = target.as_deref().unwrap_or(path);
    let old = crate::files::read_to_string(path).ok();
    let before: Option<DocumentMut> = old.as_deref().and_then(|old| old.parse().ok());
    // Never blank once its last setting is taken out: as Sioul's own lists.
    let text = crate::files::list_text(keep_comments_on_top(before.as_ref(), doc));
    // What Sioul could read before, it reads after: a value of the wrong kind
    // (a number with decimals where a whole one goes) is refused, never written.
    if let Err(e) = toml::from_str::<Config>(&text)
        && old.as_deref().is_some_and(|old| toml::from_str::<Config>(old).is_ok())
    {
        return Err(format!("{}: {e}", path.display()));
    }
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    // What changed, said to the window once written (`changes::config_kinds`):
    // the kinds of the top-level keys whose value differs, each once.
    let changed = changed_kinds(before.as_ref(), doc);
    let temporary = path.with_extension("toml.new");
    crate::files::write(&temporary, text).map_err(fail)?;
    crate::files::rename(&temporary, path).map_err(fail)?;
    for kind in changed {
        crate::changes::said(kind);
    }
    Ok(())
}

/// `doc`'s text, the person's comments of a file that held nothing else
/// (`before`) kept at its top: toml_edit keeps such comments as the
/// document's trailing text, which it writes after the first table added.
fn keep_comments_on_top(before: Option<&DocumentMut>, doc: &DocumentMut) -> String {
    let head = before.filter(|b| b.as_table().is_empty()).and_then(|b| b.trailing().as_str()).filter(|head| !head.trim().is_empty());
    match head {
        Some(head) if !doc.as_table().is_empty() && doc.trailing().as_str() == Some(head) => {
            let mut moved = doc.clone();
            moved.set_trailing("");
            let head = if head.ends_with('\n') { head.to_string() } else { format!("{head}\n") };
            format!("{head}{moved}")
        }
        _ => doc.to_string(),
    }
}

/// The kinds whose settings differ between `before` (None: no file yet) and
/// `after`, by their top-level keys (`changes::config_kinds`), each once.
pub(crate) fn changed_kinds(before: Option<&DocumentMut>, after: &DocumentMut) -> std::collections::BTreeSet<crate::changes::Kind> {
    // Each key's item whole, the tables below it included, as a document of
    // its own writes it: an item's own text leaves its sub-tables out
    // (`[[agenda.availabilities]]`, `[device.<id>]`), so a change made there
    // said nothing (the 0.5.2 train's run, 13 December 2026: an availability
    // written told no view of the agendas).
    let shown = |doc: Option<&DocumentMut>, key: &str| {
        doc.and_then(|d| d.get(key)).map(|item| {
            let mut alone = DocumentMut::new();
            alone.insert(key, item.clone());
            alone.to_string()
        })
    };
    let mut keys: std::collections::BTreeSet<String> = after.iter().map(|(key, _)| key.to_string()).collect();
    if let Some(before) = before {
        keys.extend(before.iter().map(|(key, _)| key.to_string()));
    }
    keys.iter().filter(|key| shown(before, key) != shown(Some(after), key)).flat_map(|key| crate::changes::config_kinds(key).iter().copied()).collect()
}

/// The name under which Sioul writes its own checks of a message (RFC 8601
/// authserv-id): unique to this installation and under `.invalid`, so no
/// sender can write results that pass for Sioul's. Made once, kept in the state folder.
pub fn sioul_authserv_id() -> String {
    let path = state_dir().join("authserv-id");
    if let Some(id) = crate::files::read_to_string(&path).ok().map(|t| t.trim().to_string()).filter(|t| t.ends_with(".invalid")) {
        return id;
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::time::SystemTime::now().hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    path.hash(&mut hasher);
    let id = format!("sioul-{:012x}.invalid", hasher.finish() & 0xffff_ffff_ffff);
    // Made once, by whoever comes first: two processes (or threads) starting
    // together keep the one written first, never two ids for one installation.
    let _ = crate::files::create_dir_all(state_dir());
    match crate::files::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            use std::io::Write;
            let _ = file.write_all(id.as_bytes());
            id
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // Written by another just now: read once it holds its id.
            for _ in 0..50 {
                if let Some(id) = crate::files::read_to_string(&path).ok().map(|t| t.trim().to_string()).filter(|t| t.ends_with(".invalid")) {
                    return id;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            id
        }
        Err(_) => id,
    }
}

/// Where the configuration lives by default.
pub fn default_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// Whether this process writes Sioul's files in folders of its own: the
/// four folders XDG_CONFIG_HOME, XDG_DATA_HOME, XDG_STATE_HOME and
/// XDG_CACHE_HOME each set, each holding the mark of a folder made for tests
/// (`STAND_IN_MARK`, which the runners leave), and Sioul's folder in none
/// the person's own, inside it or holding it (`~/.config`, `~/.local/share`,
/// `~/.local/state`, `~/.cache`). Every test that writes health, state,
/// config or calendars where Sioul reads them asks it first
/// (`stand_ins_only`; rules.md; review of 36002ea, can-wait 11; the check of
/// 1b6795e, M10).
pub fn stand_in_folders() -> bool {
    stand_ins(|variable| std::env::var_os(variable))
}

/// The four folders Sioul's own live in, each variable with its default.
const XDG_FOLDERS: [(&str, &str); 4] = [("XDG_CONFIG_HOME", "~/.config"), ("XDG_DATA_HOME", "~/.local/share"), ("XDG_STATE_HOME", "~/.local/state"), ("XDG_CACHE_HOME", "~/.cache")];

/// `stand_in_folders` on the variables `var` reads.
fn stand_ins(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    stand_ins_by(var, |mark| crate::files::symlink_metadata(mark).is_ok_and(|m| m.present_file()), |path| crate::files::canonicalize(path))
}

/// `stand_ins` with the calls that say whether a mark is a file (`marked`)
/// and where a path resolves (`canonical`): the door's, or the system's for
/// the tests' guard, which the door itself asks (`stand_in_guard`).
fn stand_ins_by(var: impl Fn(&str) -> Option<std::ffi::OsString>, marked: impl Fn(&Path) -> bool, canonical: impl Fn(&Path) -> std::io::Result<PathBuf>) -> bool {
    // As the disk resolves it (a link followed), whole when it is not there yet.
    let resolved = |path: &Path| canonical(path).unwrap_or_else(|_| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    // Each of the four set and made for tests, holding the runners' mark: a
    // folder is never taken for a stand-in because it is not the default
    // (review of 1b6795e, M10), since Sioul reads whatever the variables name.
    // Then, as a second check, Sioul's folder in it neither the person's own,
    // nor inside it, nor holding it; never `CI=true` alone (review of
    // 36002ea's check, A2): a runner gives its tests folders of their own too
    // (build.yml: under its temporary folder, marked).
    XDG_FOLDERS.iter().all(|(variable, own)| {
        let Some(set) = var(variable).filter(|v| !v.is_empty()).map(PathBuf::from) else { return false };
        let marked = marked(&set.join(STAND_IN_MARK));
        let (theirs, own) = (resolved(&set).join("sioul"), resolved(&expand_home(own)).join("sioul"));
        marked && !theirs.starts_with(&own) && !own.starts_with(&theirs)
    })
}

/// The mark each folder made for tests holds, a file of this name in it:
/// tools/final-pass.sh, build.yml and the sync and command line tests' own
/// homes leave it (`mark_stand_in`). `stand_in_folders` accepts no folder
/// without it, so that a folder the person chose is never taken
/// for a test's.
pub const STAND_IN_MARK: &str = ".sioul-stand-in";

/// Makes `folder` and leaves the mark of a folder made for tests in it
/// (`STAND_IN_MARK`): for a test's own home, which nothing else uses.
pub fn mark_stand_in(folder: &Path) -> std::io::Result<()> {
    crate::files::create_dir_all(folder)?;
    crate::files::write(folder.join(STAND_IN_MARK), b"A folder made for Sioul's tests.\n")
}

/// For a test that writes Sioul's files where it reads them: refuses to go
/// on, before it writes anything, unless its folders are stand-ins
/// (`stand_in_folders`), so that it never writes the person's own.
pub fn stand_ins_only() {
    assert!(stand_in_folders(), "{STAND_INS_ONLY}");
}

/// What a test run without stand-in folders is told before it stops.
const STAND_INS_ONLY: &str = "this test writes Sioul's files: run it with folders of its own (XDG_CONFIG_HOME, XDG_DATA_HOME, XDG_STATE_HOME and XDG_CACHE_HOME set, each made for tests and holding the file .sioul-stand-in, as tools/final-pass.sh makes them), never with the person's own";

/// `$XDG_CONFIG_HOME/sioul`, else `~/.config/sioul`.
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", "~/.config").join("sioul")
}

/// `$XDG_DATA_HOME/sioul`, else `~/.local/share/sioul`: the mail.
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", "~/.local/share").join("sioul")
}

/// `$XDG_STATE_HOME/sioul`, else `~/.local/state/sioul`: where sync and the Porch stopped.
pub fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", "~/.local/state").join("sioul")
}

/// `$<variable>/sioul` when the variable is set, on every system (tests set
/// them); else Linux's XDG fallback, and the system's own folders on Windows
/// (`%APPDATA%`, `%LOCALAPPDATA%`) and macOS (`~/Library/Application Support`).
fn xdg(variable: &str, fallback: &str) -> PathBuf {
    xdg_with(variable, fallback, |name| std::env::var_os(name))
}

/// `xdg` on the variables `var` reads. In this crate's own tests, and in the
/// test programs of the crates built on it (the feature `stand-in-guard`),
/// Sioul's folders are given only when all four are stand-ins
/// (`stand_in_guard`): every reader and writer asks for them here first, the
/// door included, so a test run without them stops before it touches anything.
fn xdg_with(variable: &str, fallback: &str, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    #[cfg(any(test, feature = "stand-in-guard"))]
    stand_in_guard::refuse_unless(&var);
    if let Some(value) = var(variable).filter(|v| !v.is_empty()) {
        return PathBuf::from(value);
    }
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(dirs) = directories::BaseDirs::new() {
        return match variable {
            "XDG_CONFIG_HOME" => dirs.config_dir().to_path_buf(),
            "XDG_CACHE_HOME" => dirs.cache_dir().to_path_buf(),
            "XDG_STATE_HOME" => dirs.data_local_dir().join("state"),
            _ => dirs.data_local_dir().to_path_buf(),
        };
    }
    expand_home(fallback)
}

/// `$XDG_CACHE_HOME/sioul`, else `~/.cache/sioul`: copies made to open attachments.
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", "~/.cache").join("sioul")
}

/// Makes Sioul's own folders (configuration, data, state, cache) yours
/// alone, as they hold mail, keys, drafts and caches: made with mode 0700 on
/// Unix, and narrowed to it when they exist already. Their parents are made
/// as usual and never changed, and a folder that is a link is left as it is.
/// Nothing to do elsewhere: a Windows profile's folders are the user's own.
/// Called at start; what cannot be done is left, said by the first write that fails.
pub fn make_private_dirs() {
    #[cfg(unix)]
    for dir in [config_dir(), data_dir(), state_dir(), cache_dir()] {
        let _ = private_dir(&dir);
    }
}

/// One folder of Sioul's own, made or narrowed to 0700.
#[cfg(unix)]
fn private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = dir.parent() {
        crate::files::create_dir_all(parent)?;
    }
    match crate::files::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = crate::files::symlink_metadata(dir)?;
            if metadata.present_dir() && metadata.permissions().mode() & 0o077 != 0 {
                crate::files::set_permissions(dir, crate::files::Permissions::from_mode(0o700))?;
            }
            Ok(())
        }
        other => other,
    }
}

/// A phone's own folders, as Android gives them to Sioul (docs/notes-folder.md,
/// "On a phone"): its private storage (`home`, the app's `files/`, which no
/// other app reads), and the shared storage its `Documents` folder is on.
/// Said apart from the system so that a computer's tests run a phone's choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phone {
    pub home: PathBuf,
    pub shared: PathBuf,
}

impl Phone {
    /// This system's folders when it is a phone; none on a computer.
    pub fn here() -> Option<Phone> {
        cfg!(target_os = "android").then(|| Phone { home: expand_home("~"), shared: phone_shared_storage() })
    }

    /// Sioul's own notes folder, in its private storage: `files/Notes`.
    pub fn private_notes(&self) -> PathBuf {
        self.home.join("Notes")
    }

    /// The shared `Documents` folder, which other apps read.
    pub fn documents(&self) -> PathBuf {
        self.shared.join("Documents")
    }

    /// `Documents/Notes`: the notes there once Android gives Sioul "All files
    /// access" and the person says yes (`notes_to_documents`).
    pub fn documents_notes(&self) -> PathBuf {
        self.documents().join("Notes")
    }

    /// Whether a folder is on the phone's shared storage, by any of its names.
    pub fn is_shared(&self, folder: &Path) -> bool {
        folder.starts_with(&self.shared) || folder.starts_with("/storage") || folder.starts_with("/sdcard")
    }

    /// Sioul's own default notes folders, the only ones Sioul makes when
    /// missing: the private `Notes`, and `Documents/Notes`.
    pub fn is_own_default(&self, folder: &Path) -> bool {
        folder == self.private_notes() || folder == self.documents_notes()
    }
}

/// What a phone's Notes page offers once (docs/notes-folder.md, "On a
/// phone"): on a blank phone, to keep the notes in `Documents/Notes`; open
/// until answered, then declined (never asked again) or taken. A phone that
/// was not blank is never offered it there: Notes ▸ ⚙ holds the choice.
/// This device's own, in its state folder (`DOCUMENTS_OFFER`), never shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentsOffer {
    #[default]
    None,
    Open,
    Declined,
    Taken,
}

/// The offer's file, in the state folder.
pub const DOCUMENTS_OFFER: &str = "notes-documents.toml";

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct OfferFile {
    #[serde(default)]
    offer: DocumentsOffer,
}

/// The offer as `state` keeps it; none when never written or unreadable.
pub fn documents_offer(state: &Path) -> DocumentsOffer {
    crate::files::read_to_string(state.join(DOCUMENTS_OFFER)).ok().and_then(|t| toml::from_str::<OfferFile>(&t).ok()).map(|f| f.offer).unwrap_or_default()
}

/// The offer written, in `state`.
pub fn set_documents_offer(state: &Path, offer: DocumentsOffer) -> Result<(), String> {
    let path = state.join(DOCUMENTS_OFFER);
    let text = toml::to_string(&OfferFile { offer }).map_err(|e| e.to_string())?;
    crate::files::create_dir_all(state).map_err(|e| format!("{}: {e}", state.display()))?;
    crate::filelock::replace(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// What the first start found on a phone (`settle_phone_notes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// A notes folder was written down already: nothing changed.
    AlreadySet,
    /// An install from before (a configuration, the private `Notes`, or the
    /// lists' move already there): its private `Notes` written down, nothing moved.
    Existing,
    /// A blank phone: its private `Notes` written down and made, its lists
    /// kept in its records' folder from the start, and the offer of
    /// `Documents/Notes` opened on the Notes page.
    Blank,
}

/// A phone's notes folder written down once, the first time it is resolved,
/// never derived again at each read (docs/notes-folder.md, "On a phone"):
/// Sioul's private `Notes`, by its whole path, on a blank phone as on an
/// install from before. A blank phone also keeps its lists out of any notes
/// folder from the start: they are in the data folder's `records/` (private,
/// sealed with the rest when the store seals the phone), its state saying
/// the lists' move made with nothing to move (`storage::Storage`), so that a
/// notes folder moved later to `Documents` never takes the money and client
/// lists with it. Called at the window's start on a phone.
pub fn settle_phone_notes(config_path: &Path, state: &Path, phone: &Phone) -> Result<Settled, String> {
    let config = if config_path.present() { Config::load(config_path)? } else { Config::default() };
    if config.notes_root.as_deref().is_some_and(|root| !root.trim().is_empty()) {
        return Ok(Settled::AlreadySet);
    }
    let private = phone.private_notes();
    let existing = config_path.present() || private.present_dir() || state.join(crate::storage::STATE_FILE).present() || state.join(crate::storage::JOURNAL).present();
    crate::files::create_dir_all(&private).map_err(|e| format!("{}: {e}", private.display()))?;
    if !existing {
        let now = jiff::Timestamp::now().as_second();
        crate::storage::Storage { moved: now, cleaned: now, ..crate::storage::Storage::default() }.write(state)?;
        set_documents_offer(state, DocumentsOffer::Open)?;
    }
    set_value(config_path, "case_store", &SettingValue::Text(private.display().to_string()))?;
    Ok(if existing { Settled::Existing } else { Settled::Blank })
}

/// Why the notes could not go to `Documents/Notes` (`notes_to_documents`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentsRefused {
    /// Android does not give Sioul "All files access": without it, notes
    /// other apps put there would be hidden from Sioul.
    NoAccess,
    /// Sioul's lists are still in the notes folder: they stay in Sioul's
    /// private storage, so the lists' move comes first.
    ListsInNotes,
    Other(String),
}

/// The notes folder set to `Documents/Notes` on the phone's shared storage,
/// with Android's "All files access" given (`access`), Sioul's lists out of
/// the notes folder (moved), and the papers' and letters' folders written
/// down first so that they do not follow: on a blank phone that holds no
/// paper nor letter yet, `Documents/Papers` and `Documents/Letters`;
/// elsewhere where they are now. Nothing is copied or moved. Returns the
/// folder.
pub fn notes_to_documents(config_path: &Path, state: &Path, phone: &Phone, access: bool) -> Result<PathBuf, DocumentsRefused> {
    if !access {
        return Err(DocumentsRefused::NoAccess);
    }
    let other = DocumentsRefused::Other;
    let config = if config_path.present() { Config::load(config_path).map_err(other)? } else { Config::default() };
    if !config.storage.is_moved() {
        return Err(DocumentsRefused::ListsInNotes);
    }
    let blank = documents_offer(state) == DocumentsOffer::Open
        && config.places_on(Some(phone)).is_some_and(|places| {
            crate::papers::Wallet::load_at(&places).is_ok_and(|w| w.papers.is_empty()) && crate::letters::Letters::load_at(&places).is_ok_and(|l| l.list.is_empty())
        });
    let text = |path: &Path| SettingValue::Text(path.display().to_string());
    for (key, set, now, documents) in [("papers.folder", &config.papers.folder, config.papers_folder_on(Some(phone)), phone.documents().join("Papers")), ("letters.folder", &config.letters.folder, config.letters_folder_on(Some(phone)), phone.documents().join("Letters"))] {
        if set.as_deref().is_none_or(|f| f.trim().is_empty()) {
            set_value(config_path, key, &text(if blank { &documents } else { &now })).map_err(other)?;
        }
    }
    let notes = phone.documents_notes();
    crate::files::create_dir_all(&notes).map_err(|e| other(format!("{}: {e}", notes.display())))?;
    set_value(config_path, "case_store", &text(&notes)).map_err(other)?;
    if documents_offer(state) == DocumentsOffer::Open {
        set_documents_offer(state, DocumentsOffer::Taken).map_err(other)?;
    }
    Ok(notes)
}

/// The notes folder set back to Sioul's private `Notes` (Notes ▸ ⚙): nothing
/// copied or moved; the papers' and letters' folders stay as written.
pub fn notes_to_private(config_path: &Path, phone: &Phone) -> Result<PathBuf, String> {
    let private = phone.private_notes();
    crate::files::create_dir_all(&private).map_err(|e| format!("{}: {e}", private.display()))?;
    set_value(config_path, "case_store", &SettingValue::Text(private.display().to_string()))?;
    Ok(private)
}

/// The phone's shared storage, the one its Documents folder is on: what
/// Android names `EXTERNAL_STORAGE` (`/sdcard`, this user's own), else the
/// first user's.
pub fn phone_shared_storage() -> PathBuf {
    // `/sdcard` is a link: the name the phone's folder chooser gives (`/storage/emulated/<user>`), one name for one folder.
    let named = std::env::var_os("EXTERNAL_STORAGE").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from("/storage/emulated/0"), PathBuf::from);
    crate::files::canonicalize(&named).unwrap_or(named)
}

/// Where the desktop puts downloads: `XDG_DOWNLOAD_DIR` on Linux, the system's elsewhere.
pub fn downloads_dir() -> PathBuf {
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(dir) = directories::UserDirs::new().and_then(|u| u.download_dir().map(Path::to_path_buf)) {
        return dir;
    }
    let dirs = expand_home("~/.config/user-dirs.dirs");
    let named = crate::files::read_to_string(dirs).ok().and_then(|text| {
        let line = text.lines().find(|l| l.trim_start().starts_with("XDG_DOWNLOAD_DIR="))?;
        let value = line.split_once('=')?.1.trim().trim_matches('"');
        Some(PathBuf::from(value.replace("$HOME", &std::env::var("HOME").unwrap_or_default())))
    });
    named.unwrap_or_else(|| expand_home("~/Downloads"))
}

/// The notes folder as `Config::notes_folder` finds it, as the window reads it:
/// `{"state": "ready" | "unreadable" | "unset", "path": "…"}` (no path when unset).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", content = "path", rename_all = "lowercase")]
pub enum NotesFolder {
    /// Set and read: its path as set.
    Ready(String),
    /// Set, and not read: its path as set, for the page to say.
    Unreadable(String),
    /// None set.
    Unset,
}

/// Expands a leading `~` to the home folder (`USERPROFILE` on Windows):
/// "~/Notes", and "~\Notes" as Windows writes it. On Windows each `/` is
/// read as the system's `\`: a folder chosen in Qt's dialog comes as
/// "C:/Users/…/Notes", and a file joined to it would read
/// "C:/Users/…/Notes\sioul-projects.toml", one path in two styles, in every
/// message that names it.
pub fn expand_home(path: &str) -> PathBuf {
    // Windows' own first there: a Unix shell's HOME may read "/c/Users/…".
    let (first, second) = if cfg!(windows) { ("USERPROFILE", "HOME") } else { ("HOME", "USERPROFILE") };
    let home = std::env::var_os(first).or_else(|| std::env::var_os(second)).map(PathBuf::from);
    expand_home_on(path, home, cfg!(windows))
}

/// `expand_home` for one system (`windows`) and one home, said apart for the tests.
fn expand_home_on(path: &str, home: Option<PathBuf>, windows: bool) -> PathBuf {
    let path = if windows { path.replace('/', "\\") } else { path.to_string() };
    match (path.strip_prefix('~'), home) {
        // A rest starting with a separator would replace the home when joined.
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(path),
    }
}

/// The guard of this crate's own tests (25 October 2026: a test wrote two
/// tasks into the person's profile before its own check for stand-ins ran,
/// local-collections/design.md, finding 3). In a test build every path of
/// Sioul's four folders is asked for through `xdg_with`, which asks here
/// first: unless the four variables name stand-in folders (`stand_ins_by`),
/// the test stops with `STAND_INS_ONLY` before it reads or writes anything,
/// whether or not it called `stand_ins_only` itself. The check reads through
/// the door (`stand_ins`), which asks for these folders on every path
/// (`sealed::files`): its own asks while this thread checks are let through. It
/// remembers each set of the four found to be stand-ins, as the door asks
/// often. The same in the test programs of the
/// crates built on this one (sioul-sync, sioul-app, sioul-cli turn the
/// feature `stand-in-guard` on for their tests; review of rules-crud, A: the
/// guard covered sioul-core's own tests alone): there it holds in a program
/// cargo built to run tests (in its build folder: `deps`, or a unit's `out`
/// since Rust 1.100), never in a program built beside them, which a test
/// starts with folders of its own.
#[cfg(any(test, feature = "stand-in-guard"))]
pub(crate) mod stand_in_guard {
    use std::ffi::OsString;
    use std::sync::{Mutex, OnceLock, PoisonError};

    /// What a build with the guard carries: a test build, never shipped.
    pub(crate) const MARK: &str = "SIOUL_TEST_BUILD_STAND_IN_GUARD: this build refuses Sioul's folders unless they are stand-ins";

    /// The sets of the four variables found to be stand-ins.
    static FOUND: Mutex<Vec<Vec<Option<OsString>>>> = Mutex::new(Vec::new());

    std::thread_local! {
        /// This thread is checking a set: the door's own asks for the folders meanwhile pass.
        static CHECKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Whether this program runs tests: this crate's own, or one cargo built
    /// to run a crate's tests (`in_build_folder`); a program built beside
    /// them (`target/<profile>/sioul`) is not one.
    fn armed() -> bool {
        static ARMED: OnceLock<bool> = OnceLock::new();
        cfg!(test) || *ARMED.get_or_init(|| std::env::current_exe().ok().is_some_and(|exe| in_build_folder(&exe)))
    }

    /// Whether `program` lies where cargo builds the tests' programs: a
    /// folder named `deps` (`target/<profile>/deps/<name>-<hash>`), or, in
    /// the build folder's layout of Rust 1.100 (CI on 5 December 2026: the
    /// guard was off there, a test without stand-ins ran on), the `out`
    /// folder of one unit (`target/<profile>/build/<package>/<hash>/out/<name>-<hash>`).
    pub(crate) fn in_build_folder(program: &std::path::Path) -> bool {
        let named = |folder: Option<&std::path::Path>, name: &str| folder.and_then(std::path::Path::file_name).is_some_and(|f| f == name);
        let parent = program.parent();
        let unit = parent.and_then(std::path::Path::parent).and_then(std::path::Path::parent);
        named(parent, "deps") || (named(parent, "out") && named(unit.and_then(std::path::Path::parent), "build"))
    }

    /// Stops the test unless the four variables `var` reads name stand-in folders.
    pub(crate) fn refuse_unless(var: &impl Fn(&str) -> Option<OsString>) {
        // The feature's mark, for the shipping check (tools/check-test-marks.sh) to find.
        let _ = std::hint::black_box(MARK);
        if !armed() || CHECKING.get() {
            return;
        }
        let set: Vec<Option<OsString>> = super::XDG_FOLDERS.iter().map(|(variable, _)| var(variable)).collect();
        if FOUND.lock().unwrap_or_else(PoisonError::into_inner).contains(&set) {
            return;
        }
        // Read through the door, as `stand_in_folders` reads: the door's own asks for the four
        // folders, while this thread checks, are let through (they read; nothing is written).
        CHECKING.set(true);
        let stand_ins = super::stand_ins(var);
        CHECKING.set(false);
        assert!(stand_ins, "{}", super::STAND_INS_ONLY);
        FOUND.lock().unwrap_or_else(PoisonError::into_inner).push(set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A configuration that held only the person's comments keeps them on
    /// top once Sioul writes its first table (they went below it); a comment
    /// after a file's last table stays where it was.
    #[test]
    fn the_person_s_comments_stay_on_top_of_a_file_that_held_nothing_else() {
        let before: DocumentMut = "# mine\n# second\n".parse().unwrap();
        let mut doc = before.clone();
        doc["features"] = toml_edit::table();
        doc["features"]["invoices"] = value(true);
        let text = keep_comments_on_top(Some(&before), &doc);
        assert!(text.starts_with("# mine\n# second\n[features]\ninvoices = true"), "{text}");
        assert_eq!(text.matches("# mine").count(), 1, "{text}");
        let ended: DocumentMut = "[a]\nx = 1\n# end\n".parse().unwrap();
        assert_eq!(keep_comments_on_top(Some(&ended), &ended), ended.to_string());
        assert_eq!(keep_comments_on_top(None, &doc), doc.to_string(), "no file before");
    }

    /// The last setting taken out leaves a file of no setting that is not
    /// blank: the sharing takes a blank one for settings lost, and brings
    /// the setting back. A comment of the person's alone is enough.
    #[test]
    fn the_last_setting_taken_out_never_leaves_a_blank_file() {
        let dir = std::env::temp_dir().join(format!("sioul-last-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");
        for (held, kept) in [("history_weeks = 4\n", None), ("# mine\nhistory_weeks = 4\n# end\n", Some("# end"))] {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, held).unwrap();
            let mut doc = read_document(&path).unwrap();
            doc.remove("history_weeks");
            write_document(&path, &doc).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.starts_with('#') && kept.is_none_or(|kept| text.contains(kept)), "{text:?}");
            assert!(read_document(&path).unwrap().as_table().is_empty());
            // A setting said again: one comment at most beside it.
            set_history(&path, 6).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains("history_weeks = 6") && text.matches('#').count() == 1, "{text:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn things_outside_projects_follow_what_is_unsaid() {
        // A new profile: kept until opened (rule 5 of 15 December 2026).
        assert!(!McpSettings::default().outside_projects());
        assert!(!toml::from_str::<Config>("").unwrap().mcp.outside_projects());
        assert!(!toml::from_str::<Config>("[mcp]\nspam = false\n").unwrap().mcp.outside_projects());
        assert!(toml::from_str::<Config>("[mcp]\noutside_projects = true\n").unwrap().mcp.outside_projects());
        // A profile from before: open, as since 0.5.2, unless closed.
        assert!(toml::from_str::<Config>("[mcp]\nopen_unsaid = true\n").unwrap().mcp.outside_projects());
        assert!(!toml::from_str::<Config>("[mcp]\nopen_unsaid = true\noutside_projects = false\n").unwrap().mcp.outside_projects());
        // What stays closed until opened whatever is unsaid: texts and calls, work and school
        // accounts, the special permissions.
        let open = toml::from_str::<Config>("[mcp]\nopen_unsaid = true\n").unwrap().mcp;
        assert!(!open.texts && !open.work_accounts && !open.rules_on && !open.autoreplies && !open.unsubscribe);
    }

    /// Rule 5 of 15 December 2026: a profile from before keeps what its
    /// agents reached (`open_unsaid = true` written once: populated, or
    /// already saying something of agents); a new one stays conservative (a
    /// file Sioul starts says `open_unsaid = false`, which no later start
    /// turns, even once the profile holds an account); a file that says it
    /// is left as it is; no file, nothing written.
    #[test]
    fn a_profile_from_before_keeps_what_its_agents_reached() {
        let dir = std::env::temp_dir().join(format!("sioul-agents-defaults-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, text: &str| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let account = "[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n";
        // An older profile: accounts, nothing said of agents. Written once, its comments kept.
        let older = file("older.toml", &format!("# mine\nlanguage = \"fr\"\n\n{account}"));
        assert!(migrate_agents_defaults(&older).unwrap());
        let text = std::fs::read_to_string(&older).unwrap();
        assert!(text.starts_with("# mine\n") && text.contains("open_unsaid = true"), "{text}");
        let config = Config::load(&older).unwrap();
        assert!(config.mcp.open_unsaid && config.mcp.outside_projects() && crate::agents::reach_in(&config.mcp, "mail") == crate::agents::Reach::Write);
        assert!(!migrate_agents_defaults(&older).unwrap(), "once");
        // A profile that said something of agents already, with no account: from before too.
        let said = file("said.toml", "[mcp]\nshow_codes = true\n");
        assert!(migrate_agents_defaults(&said).unwrap() && Config::load(&said).unwrap().mcp.open_unsaid);
        // An empty profile of before: conservative, and said, so that a later account changes nothing.
        let empty = file("empty.toml", "language = \"en\"\n");
        assert!(migrate_agents_defaults(&empty).unwrap());
        assert!(!Config::load(&empty).unwrap().mcp.open_unsaid);
        std::fs::write(&empty, format!("{}\n{account}", std::fs::read_to_string(&empty).unwrap())).unwrap();
        assert!(!migrate_agents_defaults(&empty).unwrap() && !Config::load(&empty).unwrap().mcp.open_unsaid);
        // A file Sioul starts: conservative, said, kept so whatever it holds later.
        let born = dir.join("born.toml");
        set_toml_literal(&born, "language", "\"en\"").unwrap();
        let text = std::fs::read_to_string(&born).unwrap();
        assert!(text.contains("open_unsaid = false"), "{text}");
        std::fs::write(&born, format!("{text}\n{account}")).unwrap();
        assert!(!migrate_agents_defaults(&born).unwrap() && !Config::load(&born).unwrap().mcp.open_unsaid);
        // No file: nothing written.
        assert!(!migrate_agents_defaults(&dir.join("none.toml")).unwrap() && !dir.join("none.toml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Settings ▸ AI agents' keys in `[mcp]` (`agents`): each type's reach
    /// read leniently, a word or a value Sioul does not know passed over and
    /// the rest kept; the protections closed unless set; the calls unsaid.
    #[test]
    fn the_agents_page_s_keys_read_leniently() {
        let mcp = toml::from_str::<Config>("[mcp]
show_codes = true
[mcp.reach]
mail = \"read\"
notes = \"off\"
tasks = \"everything\"
money = 3
").unwrap().mcp;
        assert_eq!(mcp.reach.get("mail"), Some(&crate::agents::Reach::Read));
        assert_eq!(mcp.reach.get("notes"), Some(&crate::agents::Reach::Off));
        assert!(!mcp.reach.contains_key("tasks") && !mcp.reach.contains_key("money"), "passed over, never a failure");
        assert!(mcp.show_codes && !mcp.show_numbers && !mcp.purge_trash && mcp.calls.is_none());
        let odd = toml::from_str::<Config>("[mcp]
reach = \"write\"
").unwrap().mcp;
        assert!(odd.reach.is_empty(), "no table: nothing set");
        assert_eq!(toml::from_str::<Config>("").unwrap().mcp, McpSettings::default());
    }

    /// The notes folder: none set, set and read, set and not read (a drive not
    /// plugged in); the window reads its state as JSON.
    /// A folder as Qt's dialog gives it on Windows ("C:/Users/…"), and one
    /// from the home: one style of path, the system's, whatever file is joined
    /// to it (a report on 0.0.1 read "…/Documents/Notes\\sioul-projects.toml").
    /// Elsewhere a `\\` is a name's character, and stays.
    #[test]
    fn a_folder_on_windows_reads_with_its_own_separators() {
        let home = Some(PathBuf::from("C:\\Users\\name"));
        let windows = |text: &str| expand_home_on(text, home.clone(), true).display().to_string();
        assert_eq!(windows("C:/Users/name/Documents/Notes"), "C:\\Users\\name\\Documents\\Notes");
        assert_eq!(windows("//server/share/Notes"), "\\\\server\\share\\Notes");
        assert!(windows("~/Documents/Notes").ends_with("Documents\\Notes"), "{}", windows("~/Documents/Notes"));
        assert_eq!(expand_home_on("/home/name/a\\b", None, false), PathBuf::from("/home/name/a\\b"));
        assert_eq!(expand_home_on("~/Notes", Some(PathBuf::from("/home/name")), false), PathBuf::from("/home/name/Notes"));
    }

    #[test]
    fn the_notes_folder_is_ready_unset_or_unreadable() {
        let dir = std::env::temp_dir().join(format!("sioul-notes-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Notes")).unwrap();
        let notes = dir.join("Notes").display().to_string().replace('\\', "/");
        let of = |text: &str| toml::from_str::<Config>(text).unwrap().notes_folder();
        if !cfg!(target_os = "android") {
            assert_eq!(of(""), NotesFolder::Unset);
            assert_eq!(of("case_store = \"  \"\n"), NotesFolder::Unset, "blank is none");
        }
        assert_eq!(of(&format!("case_store = \"{notes}\"\n")), NotesFolder::Ready(notes.clone()));
        let gone = format!("{notes}/not-plugged-in");
        assert_eq!(of(&format!("case_store = \"{gone}\"\n")), NotesFolder::Unreadable(gone.clone()));
        assert_eq!(serde_json::to_string(&NotesFolder::Unreadable(gone.clone())).unwrap(), format!("{{\"state\":\"unreadable\",\"path\":\"{gone}\"}}"));
        assert_eq!(serde_json::to_string(&NotesFolder::Unset).unwrap(), "{\"state\":\"unset\"}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An agenda's busy choice (`[extensions.busy]`) round-trips; an agenda
    /// never set falls back to the extension's suggestion; forgetting an
    /// extension clears both its calendars and its busy choices.
    #[test]
    fn an_extension_s_busy_choice_round_trips_and_falls_back() {
        let path = std::env::temp_dir().join(format!("sioul-extension-busy-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap_or_default()).unwrap().extensions;
        // Chosen false for Planity, true for a child's agenda.
        set_extension_busy(&path, "planity", "me", false).unwrap();
        set_extension_busy(&path, "skolengo", "alex", true).unwrap();
        set_extension_calendar(&path, "skolengo", "alex", "local/kids").unwrap();
        let settings = read();
        assert_eq!(settings.busy.get(&extension_calendar_key("planity", "me")), Some(&false), "false round-trips (not dropped)");
        assert_eq!(settings.busy.get(&extension_calendar_key("skolengo", "alex")), Some(&true));
        // The choice wins where set; the suggestion where it is not.
        assert!(!settings.busy_for("planity", "me", true), "the person's false overrides the suggestion");
        assert!(settings.busy_for("skolengo", "alex", false), "the person's true overrides the suggestion");
        assert!(settings.busy_for("planity", "other", true), "never set: the extension's suggestion stands");
        assert!(!settings.busy_for("planity", "other", false));
        // Forgetting one extension clears both of its maps, the other's left.
        forget_extension(&path, "skolengo").unwrap();
        let settings = read();
        assert!(!settings.busy.contains_key(&extension_calendar_key("skolengo", "alex")), "its busy choice gone");
        assert!(!settings.calendars.contains_key(&extension_calendar_key("skolengo", "alex")), "its calendar gone");
        assert_eq!(settings.busy.get(&extension_calendar_key("planity", "me")), Some(&false), "the other extension's choice stays");
        let _ = std::fs::remove_file(&path);
    }

    /// A set of tasks' list (`[extensions.lists]`) round-trips; "" takes it
    /// out (the set is not brought); Remove forgets it whether or not the
    /// lessons stay, another extension's left; a device before it keeps the table.
    #[test]
    fn an_extension_s_task_list_round_trips_and_is_forgotten() {
        let path = std::env::temp_dir().join(format!("sioul-extension-lists-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap_or_default()).unwrap().extensions;
        set_extension_list(&path, "github", "assigned", " local/github ").unwrap();
        set_extension_list(&path, "github", "reviews", "local/github").unwrap();
        set_extension_list(&path, "other", "assigned", "cloud/other").unwrap();
        let settings = read();
        assert_eq!(settings.lists.get(&extension_calendar_key("github", "assigned")).map(String::as_str), Some("local/github"), "trimmed");
        set_extension_list(&path, "github", "reviews", "").unwrap();
        assert!(!read().lists.contains_key(&extension_calendar_key("github", "reviews")), "\"\" takes it out");
        forget_extension_books(&path, "github").unwrap();
        assert!(!read().lists.contains_key(&extension_calendar_key("github", "assigned")), "Remove forgets its lists");
        assert_eq!(read().lists.len(), 1, "the other extension's list stays");
        forget_extension(&path, "other").unwrap();
        assert!(read().lists.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// A private list's address (`[extensions] private_lists`) is added once,
    /// trimmed, beside the task lists' table of the same section, and
    /// forgotten; a value that is no text is passed over.
    #[test]
    fn a_private_list_s_address_is_added_once_and_forgotten() {
        let path = std::env::temp_dir().join(format!("sioul-extension-private-lists-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap_or_default()).unwrap().extensions;
        set_extension_list(&path, "github", "assigned", "local/github").unwrap();
        add_extension_list(&path, " https://shop.example.org/sioul/abc/manifest.toml ").unwrap();
        add_extension_list(&path, "https://shop.example.org/sioul/abc/manifest.toml").unwrap();
        add_extension_list(&path, "https://other.example.org/list.toml").unwrap();
        let settings = read();
        assert_eq!(settings.private_lists, vec!["https://shop.example.org/sioul/abc/manifest.toml".to_string(), "https://other.example.org/list.toml".to_string()], "once each, trimmed, in order");
        assert_eq!(settings.lists.len(), 1, "the task lists' table stays");
        forget_extension_list(&path, "https://shop.example.org/sioul/abc/manifest.toml").unwrap();
        assert_eq!(read().private_lists, vec!["https://other.example.org/list.toml".to_string()]);
        forget_extension_list(&path, "https://other.example.org/list.toml").unwrap();
        assert!(read().private_lists.is_empty());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("private_lists"), "an empty one taken out");
        let lenient: Config = toml::from_str("[extensions]\nprivate_lists = [3, \" https://a.example.org/l.toml \", \"https://a.example.org/l.toml\"]\n").unwrap();
        assert_eq!(lenient.extensions.private_lists, vec!["https://a.example.org/l.toml".to_string()]);
        let _ = std::fs::remove_file(&path);
    }

    /// A set of contacts' address book (`[extensions.addressbooks]`)
    /// round-trips beside the calendars; "" takes it out; forgetting an
    /// extension clears its three maps, the address books alone when only
    /// they go, another extension's choices left.
    #[test]
    fn an_extension_s_address_book_round_trips_and_is_forgotten() {
        let path = std::env::temp_dir().join(format!("sioul-extension-books-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        std::fs::write(&path, "# Kept as written.\nlanguage = \"fr\"\n").unwrap();
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap_or_default()).unwrap().extensions;
        set_extension_book(&path, "bookings", "clients", " cloud/clients ").unwrap();
        set_extension_book(&path, "bookings", "staff", "local/staff").unwrap();
        set_extension_book(&path, "other", "clients", "cloud/other").unwrap();
        set_extension_calendar(&path, "bookings", "me", "cloud/work").unwrap();
        set_extension_busy(&path, "bookings", "me", true).unwrap();
        let settings = read();
        assert_eq!(settings.addressbooks.get(&extension_calendar_key("bookings", "clients")).map(String::as_str), Some("cloud/clients"), "trimmed");
        assert_eq!(settings.addressbooks.len(), 3);
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Kept as written.\n"), "the file's own lines kept");
        set_extension_book(&path, "bookings", "staff", "").unwrap();
        assert!(!read().addressbooks.contains_key(&extension_calendar_key("bookings", "staff")), "\"\" takes it out");
        // A value that is no text is passed over, never the configuration refused.
        let lenient: Config = toml::from_str("[extensions.addressbooks]\n\"a/b\" = 3\n\"a/c\" = \"cloud/c\"\n").unwrap();
        assert_eq!(lenient.extensions.addressbooks.len(), 1);
        // Remove with its lessons kept: the address books alone go.
        forget_extension_books(&path, "bookings").unwrap();
        let settings = read();
        assert!(!settings.addressbooks.contains_key(&extension_calendar_key("bookings", "clients")));
        assert_eq!(settings.calendars.get(&extension_calendar_key("bookings", "me")).map(String::as_str), Some("cloud/work"), "its calendar stays");
        assert_eq!(settings.busy.get(&extension_calendar_key("bookings", "me")), Some(&true));
        // Remove with its lessons taken out: all three maps.
        set_extension_book(&path, "bookings", "clients", "cloud/clients").unwrap();
        forget_extension(&path, "bookings").unwrap();
        let settings = read();
        assert!(!settings.addressbooks.contains_key(&extension_calendar_key("bookings", "clients")));
        assert!(settings.calendars.is_empty() && settings.busy.is_empty());
        assert_eq!(settings.addressbooks.get(&extension_calendar_key("other", "clients")).map(String::as_str), Some("cloud/other"), "the other extension's book stays");
        let _ = std::fs::remove_file(&path);
    }

    /// The person's leave for an extension to act on their service
    /// (`[extensions.writes]`): off unless said, written and taken back, read
    /// leniently, and gone when the extension is removed, whatever its lessons.
    #[test]
    fn an_extension_s_leave_to_act_is_the_person_s_and_goes_with_it() {
        let path = std::env::temp_dir().join(format!("sioul-extension-writes-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let read = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap_or_default()).unwrap().extensions;
        assert!(read().writes.is_empty(), "off by default");
        set_extension_writes(&path, "ledger", true).unwrap();
        set_extension_writes(&path, "other", true).unwrap();
        assert_eq!(read().writes, ["ledger".to_string(), "other".to_string()].into());
        set_extension_writes(&path, "other", false).unwrap();
        assert_eq!(read().writes, ["ledger".to_string()].into());
        let lenient: Config = toml::from_str("[extensions.writes]\nledger = \"yes\"\nother = true\n").unwrap();
        assert_eq!(lenient.extensions.writes, ["other".to_string()].into(), "no true is off");
        forget_extension_books(&path, "ledger").unwrap();
        assert!(read().writes.is_empty(), "removed, its lessons kept: off");
        set_extension_writes(&path, "ledger", true).unwrap();
        forget_extension(&path, "ledger").unwrap();
        assert!(read().writes.is_empty(), "removed with its lessons: off");
        let _ = std::fs::remove_file(&path);
    }

    /// A day as people type it (the review of phase 3, F19): ISO, a day
    /// first with slashes, dots or dashes, a year first; never a day that
    /// is not one, nor words.
    #[test]
    fn a_day_reads_as_people_type_it() {
        let read = |t: &str| read_day(t).map(|d| d.to_string());
        assert_eq!((read("2027-01-01"), read(" 01/01/2027 "), read("1.2.2027"), read("2027/02/01"), read("2027-01-01T00:00")), (Some("2027-01-01".into()), Some("2027-01-01".into()), Some("2027-02-01".into()), Some("2027-02-01".into()), Some("2027-01-01".into())));
        assert_eq!((read("31/02/2027"), read("1er janvier 2027"), read("01/01/27"), read(""), read("2027-1")), (None, None, None, None, None));
    }

    /// An address's colour written into its table, the other keys and
    /// comments kept, taken out again; read back by `Account`.
    #[test]
    fn an_address_s_colour_is_written_and_read() {
        let dir = std::env::temp_dir().join(format!("sioul-colour-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[[account]]\nid = \"work\" # kept\nkind = \"imap\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\n").unwrap();
        set_colour(&path, "home", Some(5)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine") && text.contains("# kept") && text.contains("colour = 5"), "{text}");
        let config: Config = toml::from_str(&text).unwrap();
        assert_eq!(config.accounts.iter().map(|a| a.colour).collect::<Vec<_>>(), [None, Some(5)]);
        set_colour(&path, "home", Some(8)).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("colour"), "out of the palette: taken out");
        set_colour(&path, "home", Some(2)).unwrap();
        set_colour(&path, "home", None).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("colour"));
        assert!(set_colour(&path, "nobody", Some(1)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Folders count as a test's only when each of the four holds the
    /// runners' mark: set and other than the defaults is not enough (review
    /// of 1b6795e, M10); one unset, or a mark that is no file, and they are
    /// not stand-ins.
    #[test]
    fn only_folders_marked_for_tests_are_stand_ins() {
        let root = std::env::temp_dir().join(format!("sioul-stand-in-mark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let four = ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME"];
        let all = |variable: &str| Some(root.join(variable).into_os_string());
        for variable in four {
            std::fs::create_dir_all(root.join(variable)).unwrap();
        }
        assert!(!stand_ins(all), "set, not the defaults, but made for no test");
        for variable in four {
            mark_stand_in(&root.join(variable)).unwrap();
        }
        assert!(stand_ins(all));
        assert!(!stand_ins(|variable: &str| (variable != "XDG_CACHE_HOME").then(|| root.join(variable).into_os_string())), "one unset");
        assert!(!stand_ins(|variable: &str| Some(if variable == "XDG_DATA_HOME" { std::ffi::OsString::new() } else { root.join(variable).into_os_string() })), "one empty");
        std::fs::remove_file(root.join("XDG_STATE_HOME").join(STAND_IN_MARK)).unwrap();
        std::fs::create_dir(root.join("XDG_STATE_HOME").join(STAND_IN_MARK)).unwrap();
        assert!(!stand_ins(all), "a mark that is a folder");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The guard of the crate's tests: without stand-in folders no folder of
    /// Sioul's is given, so a test stops before it reads or writes anything
    /// (`stand_in_guard`; a test wrote into the person's profile on 25
    /// October 2026): nothing set (the person's own), set but made for no
    /// test; given once each holds the mark.
    #[test]
    fn without_stand_ins_no_folder_of_sioul_is_given() {
        let root = std::env::temp_dir().join(format!("sioul-stand-in-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let all = |variable: &str| Some(root.join(variable).into_os_string());
        let refused = |var: &dyn Fn(&str) -> Option<std::ffi::OsString>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| xdg_with("XDG_DATA_HOME", "~/.local/share", var))).is_err();
        assert!(refused(&|_: &str| None), "nothing set: the person's own folders");
        for (variable, _) in XDG_FOLDERS {
            std::fs::create_dir_all(root.join(variable)).unwrap();
        }
        assert!(refused(&all), "set, but made for no test");
        for (variable, _) in XDG_FOLDERS {
            std::fs::write(root.join(variable).join(STAND_IN_MARK), "A folder made for Sioul's tests.\n").unwrap();
        }
        assert_eq!(xdg_with("XDG_DATA_HOME", "~/.local/share", all), root.join("XDG_DATA_HOME"), "stand-ins: given");
        let _ = std::fs::remove_dir_all(&root);
        // In the crates built on this one, the test programs cargo builds are guarded, not the programs beside them.
        assert!(stand_in_guard::in_build_folder(Path::new("/work/target/debug/deps/sioul_sync-4080d82e9535666c")));
        assert!(stand_in_guard::in_build_folder(Path::new("/work/target/debug/build/sioul-cli/0ce7e086fc289b69/out/sioul-0ce7e086fc289b69")), "Rust 1.100's layout");
        assert!(!stand_in_guard::in_build_folder(Path::new("/work/target/debug/sioul")));
        assert!(!stand_in_guard::in_build_folder(Path::new("/work/target/debug/out/sioul")));
        assert!(stand_in_guard::in_build_folder(&std::env::current_exe().unwrap()), "this very test program");
    }

    /// A message found by the path the system resolves (macOS's /var is
    /// /private/var) still has its account, the account's folder named
    /// through a link.
    #[cfg(unix)]
    #[test]
    fn an_account_is_found_through_a_link() {
        let dir = std::env::temp_dir().join(format!("sioul-account-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("real/mail-a/cur")).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let file = dir.join("real/mail-a/cur/1.x:2,S");
        std::fs::write(&file, "Subject: x\r\n\r\nx").unwrap();
        let config: Config = toml::from_str(&format!("[[account]]\nid = \"a\"\nkind = \"imap\"\nhost = \"imap.example.org\"\nmaildir = \"{}\"\n", dir.join("link/mail-a").display())).unwrap();
        let resolved = std::fs::canonicalize(&file).unwrap();
        assert_eq!(config.account_of(&resolved).map(|a| a.id.as_str()), Some("a"));
        assert_eq!(config.account_of(&dir.join("link/mail-a/cur/1.x:2,S")).map(|a| a.id.as_str()), Some("a"));
        assert!(config.account_of(&dir.join("elsewhere/1.x")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A setting taken out at any depth (an agent's null: the default
    /// again), the rest kept; one not there writes nothing.
    #[test]
    fn a_setting_is_taken_out_at_any_depth() {
        let path = std::env::temp_dir().join(format!("sioul-remove-key-{}.toml", std::process::id()));
        std::fs::write(&path, "language = \"fr\"\n# kept\n[made_up.inner]\nwatch = true\nother = 1\n").unwrap();
        remove_toml_key(&path, "made_up.inner.watch").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("watch") && text.contains("other = 1") && text.contains("# kept"), "{text}");
        remove_toml_key(&path, "reading.size").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing there: nothing written");
        assert!(remove_toml_key(&path, "account[0].x").is_err());
        let _ = std::fs::remove_file(&path);
    }

    /// Settings ▸ Hours ▸ Time for you writes its list in place: each one
    /// already there keeps its own table (a field a newer Sioul wrote stays),
    /// a new one takes an id, hours that do not read are refused; an older
    /// Sioul (up to 0.5.x), which knows nothing of the list, reads the file
    /// whole and keeps the list when it writes another setting; the last
    /// one taken out leaves no key.
    #[test]
    fn times_for_you_are_written_in_place_and_kept_by_older_devices() {
        use crate::for_you::ForYou;
        let dir = std::env::temp_dir().join(format!("sioul-for-you-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n\n[[for_you]]\nid = \"m\"\nfrom = \"18:00\"\nto = \"19:30\"\nnewer = 3\n").unwrap();
        let music = ForYou { id: "m".into(), name: "Music".into(), from: "18:00".into(), to: "19:30".into(), ..ForYou::default() };
        let walk = ForYou { name: "Walk".into(), from: "7:00".into(), to: "08:00".into(), days: [true, true, true, true, true, false, false], before: false, opening: true, ..ForYou::default() };
        set_value(&path, "for_you", &SettingValue::ForYou(vec![music.clone(), walk])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine") && text.contains("newer = 3") && text.contains("name = \"Music\""), "{text}");
        let read = Config::load(&path).unwrap();
        assert_eq!(read.for_you.len(), 2);
        assert!(!read.for_you[1].id.is_empty() && read.for_you[1].id != "m", "a new one takes an id of its own");
        assert_eq!((read.for_you[1].from.as_str(), read.for_you[1].before, read.for_you[1].opening), ("07:00", false, true));
        // Hours that do not read are refused, the file left as it was.
        assert!(set_value(&path, "for_you", &SettingValue::ForYou(vec![ForYou { from: "soon".into(), to: "19:00".into(), ..ForYou::default() }])).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // An older Sioul: its settings read whole, the list passed over, kept when it writes another setting.
        #[derive(serde::Deserialize)]
        struct Older {
            language: Option<String>,
            #[serde(rename = "window", default)]
            windows: Vec<AdminWindow>,
        }
        let older: Older = toml::from_str(&text).unwrap();
        assert_eq!((older.language.as_deref(), older.windows.len()), (Some("fr"), 0));
        set_value(&path, "language", &SettingValue::Text("en".into())).unwrap();
        set_value(&path, "window", &SettingValue::Windows(vec![WindowValue { day: "monday".into(), start: "09:00".into(), end: "17:00".into(), minutes: 0, place: None }])).unwrap();
        assert_eq!(Config::load(&path).unwrap().for_you.len(), 2, "kept");
        // The whole list taken out: no key left.
        set_value(&path, "for_you", &SettingValue::Ints(Vec::new())).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("for_you"));
        // The window's JSON reads as a list of times for you, never as routes or names.
        let sent: SettingValue = serde_json::from_str(r#"[{"id":"m","name":"Music","from":"18:00","to":"19:30","days":[true,true,true,true,true,true,true],"before":true,"opening":false,"open":""}]"#).unwrap();
        assert_eq!(sent, SettingValue::ForYou(vec![music]));
        // A key of a table inside a table (Tasks ⚙ ▸ « Par temps sec »): written there, read back,
        // the table made when missing; an empty value takes it out.
        set_value(&path, "tasks.dry.rain_chance", &SettingValue::Int(40)).unwrap();
        set_value(&path, "tasks.dry.gusts", &SettingValue::Int(30)).unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((read.tasks.dry.rain_chance, read.tasks.dry.gusts, read.tasks.dry_limits().rain_chance), (Some(40), Some(30), 40));
        set_value(&path, "tasks.dry.gusts", &SettingValue::Text(String::new())).unwrap();
        assert_eq!(Config::load(&path).unwrap().tasks.dry.gusts, None, "back to its default");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 20, R20-9.3: thresholds written by hand as decimals read rounded; a value that
    /// is no number reads as unsaid; the rest of the settings still read.
    #[test]
    fn dry_thresholds_read_leniently() {
        let read: Config = toml::from_str("language = \"fr\"\n[tasks.dry]\nrain_mm = 0.5\nmin_temperature = -2.5\ngusts = \"strong\"\nrain_chance = 300\n").unwrap();
        assert_eq!(read.language.as_deref(), Some("fr"));
        assert_eq!((read.tasks.dry.rain_mm, read.tasks.dry.min_temperature, read.tasks.dry.gusts, read.tasks.dry.rain_chance), (Some(1), Some(-3), None, None));
    }

    /// The usual place of a range of hours: kept when the hours are saved by what says nothing of it
    /// (the hours' editor), moved with its range, written and taken out by what says it; what is
    /// outside the hours beside it.
    #[test]
    fn a_range_keeps_its_usual_place() {
        let dir = std::env::temp_dir().join(format!("sioul-range-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "case_store = \"~/Notes\"\n").unwrap();
        let range = |day: &str, start: &str, place: Option<&str>| WindowValue { day: day.into(), start: start.into(), end: "17:00".into(), minutes: 0, place: place.map(Into::into) };
        let places = || Config::load(&path).unwrap().working_hours().iter().map(|w| format!("{} {} {}", w.day, w.start, w.usual_place().unwrap_or("-"))).collect::<Vec<_>>();
        let save = |windows: Vec<WindowValue>| set_value(&path, "window", &SettingValue::Windows(windows)).unwrap();
        save(vec![range("monday", "09:00", Some("work")), range("tuesday", "09:00", Some("me/a"))]);
        assert_eq!(places(), ["monday 09:00 work", "tuesday 09:00 me/a"]);
        save(vec![range("monday", "09:00", None), range("tuesday", "10:00", None), range("friday", "09:00", None)]);
        assert_eq!(places(), ["monday 09:00 work", "tuesday 10:00 me/a", "friday 09:00 -"], "kept, and moved with its range");
        save(vec![range("monday", "09:00", Some("")), range("tuesday", "10:00", Some("home"))]);
        assert_eq!(places(), ["monday 09:00 -", "tuesday 10:00 home"], "taken out, changed");
        set_value(&path, "planning.outside_place", &SettingValue::Text("home".into())).unwrap();
        assert_eq!(Config::load(&path).unwrap().planning.outside_place.as_deref(), Some("home"));
        set_value(&path, "planning.outside_place", &SettingValue::Text(String::new())).unwrap();
        assert_eq!(Config::load(&path).unwrap().planning.outside_place, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_are_written_in_place() {
        let dir = std::env::temp_dir().join(format!("sioul-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# Mine.\ncase_store = \"~/Notes\"\n\n[[account]]\nid = \"a\"\nkind = \"imap\"\n").unwrap();
        set_value(&path, "reading.spacing", &SettingValue::Float(1.6)).unwrap();
        set_value(&path, "some_days", &SettingValue::Ints(vec![30, 30, 30, 30, 30, 0, 0])).unwrap();
        set_value(&path, "account.a.shield", &SettingValue::Bool(true)).unwrap();
        set_value(&path, "window", &SettingValue::Windows(vec![WindowValue { day: "tuesday".into(), start: "10:00".into(), end: "17:00".into(), minutes: 0, place: None }])).unwrap();
        // Hours for admin beside working hours: each kind kept when the other is saved.
        set_value(&path, "window.admin", &SettingValue::Windows(vec![WindowValue { day: "tuesday".into(), start: "18:00".into(), end: "19:00".into(), minutes: 0, place: None }])).unwrap();
        let both = Config::load(&path).unwrap();
        assert_eq!(both.working_hours().len(), 1);
        assert_eq!(both.week_hours().iter().filter(|w| w.kind() == "admin").count(), 1);
        set_value(&path, "window", &SettingValue::Windows(vec![WindowValue { day: "monday".into(), start: "09:00".into(), end: "17:00".into(), minutes: 0, place: None }])).unwrap();
        let again = Config::load(&path).unwrap();
        assert_eq!(again.working_hours()[0].day, "monday");
        // A day of two ranges, a lunch between, keeps both; the same range given twice is written once.
        let range = |start: &str, end: &str| WindowValue { day: "thursday".into(), start: start.into(), end: end.into(), minutes: 0, place: None };
        set_value(&path, "window", &SettingValue::Windows(vec![range("09:00", "12:00"), range("14:00", "17:00"), range("14:00", "17:00")])).unwrap();
        let split = Config::load(&path).unwrap();
        assert_eq!(split.working_hours().iter().map(|w| (w.start.as_str(), w.end_text())).collect::<Vec<_>>(), vec![("09:00", "12:00".to_string()), ("14:00", "17:00".to_string())]);
        set_value(&path, "window", &SettingValue::Windows(vec![WindowValue { day: "monday".into(), start: "09:00".into(), end: "17:00".into(), minutes: 0, place: None }])).unwrap();
        assert_eq!(again.week_hours().iter().filter(|w| w.kind() == "admin").map(|w| w.start.as_str()).collect::<Vec<_>>(), vec!["18:00"]);
        set_value(&path, "case_store", &SettingValue::Text("~/Notes".into())).unwrap();
        set_value(&path, "reading.size", &SettingValue::Int(18)).unwrap();
        set_value(&path, "reading.size", &SettingValue::Text(String::new())).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!((config.reading.spacing, config.accounts[0].shield), (1.6, true));
        assert!(std::fs::read_to_string(&path).unwrap().contains("some_days = [30, 30, 30, 30, 30, 0, 0]"));
        assert_eq!((config.windows.len(), config.notes_root.as_deref(), config.reading.size), (2, Some("~/Notes"), 16));
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# Mine."));
        // The last day off, the last hours taken away: the window's JSON `[]` reads as numbers.
        let empty: SettingValue = serde_json::from_str("[]").unwrap();
        set_value(&path, "time_off", &SettingValue::TimeOff(vec![TimeOffValue { id: String::new(), from: "2026-12-24".into(), until: "2026-12-26".into(), label: String::new(), kind: String::new() }])).unwrap();
        set_value(&path, "time_off", &empty).unwrap();
        // F31: a sick leave takes an id even before the sharing's format 2, so that an older Sioul keeps its kind.
        set_value(&path, "time_off", &SettingValue::TimeOff(vec![TimeOffValue { id: String::new(), from: "2026-12-24".into(), until: "2026-12-26".into(), label: String::new(), kind: "sick".into() }])).unwrap();
        let sick = Config::load(&path).unwrap();
        assert!(!sick.time_off[0].id.is_empty() && sick.time_off[0].kind == "sick");
        assert!(!sick.vacations.stamp.is_empty(), "the vacations' days changed: stamped");
        set_value(&path, "time_off", &empty).unwrap();
        set_value(&path, "window.admin", &empty).unwrap();
        let config = Config::load(&path).unwrap();
        assert!(config.time_off.is_empty() && config.week_hours().iter().all(|w| w.kind() != "admin"));
        // A table written inline takes a setting too, its comment above it kept.
        std::fs::write(&path, "# Mine.\n# Easier to read.\nreading = { size = 18 }\n").unwrap();
        set_value(&path, "reading.spacing", &SettingValue::Float(1.8)).unwrap();
        set_value(&path, "reading.size", &SettingValue::Int(20)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Easier to read.\nreading = {"), "{text}");
        assert_eq!((Config::load(&path).unwrap().reading.size, Config::load(&path).unwrap().reading.spacing), (20, 1.8));
        // A value Sioul could not read back is refused: the file stays readable.
        assert!(set_value(&path, "reading.size", &SettingValue::Float(1.5)).is_err());
        assert_eq!(Config::load(&path).unwrap().reading.size, 20);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn toml_literal_edits_preserve_and_validate_the_document() {
        let dir = std::env::temp_dir().join(format!("sioul-toml-literal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# Keep this note.\n[reading]\nsize = 18\n").unwrap();
        set_toml_literal(&path, "mcp.texts", "true").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Keep this note."), "{text}");
        assert!(text.contains("texts = true"), "{text}");
        assert!(Config::load(&path).unwrap().mcp.texts);
        let before = text;
        let syntax = set_toml_literal(&path, "mcp.texts", "[").unwrap_err();
        assert!(syntax.contains("TOML syntax error at line 1, column "), "{syntax}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        assert!(set_toml_literal(&path, "reading.size", "1.5").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        assert!(set_toml_literal(&path, "reading..size", "20").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sites_keep_the_order_chosen() {
        let dir = std::env::temp_dir().join(format!("sioul-order-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "# Mine.\n[[site]]\nid = \"a\"\nurl = \"https://a.example.org\"\n\n# The second.\n[[site]]\nid = \"b\"\nurl = \"https://b.example.org\"\n").unwrap();
        move_site(&path, "b", -1, true).unwrap();
        let ids = |path: &Path| Config::load(path).unwrap().sites.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&path), ["b", "a"]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# The second.\n[[site]]\nid = \"b\""), "{text}");
        std::fs::write(&path, "[[account]]\nid = \"one\"\nkind = \"imap\"\n\n[[account]]\nid = \"two\"\nkind = \"imap\"\n").unwrap();
        move_account(&path, "two", -1).unwrap();
        assert_eq!(Config::load(&path).unwrap().accounts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["two", "one"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The sites' order as its own setting (`site_order`), once each site
    /// travels apart (format 2 of the sharing): written by a move, it orders
    /// the sites wherever their tables stand in the file, those it does not
    /// name after; before format 2, a move writes the tables' order alone.
    #[test]
    fn the_sites_order_travels_as_its_own_setting() {
        let dir = std::env::temp_dir().join(format!("sioul-site-order-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        let ids = |path: &Path| Config::load(path).unwrap().sites.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let three = "[[site]]\nid = \"a\"\nurl = \"https://a.example.org\"\n\n[[site]]\nid = \"b\"\nurl = \"https://b.example.org\"\n\n[[site]]\nid = \"c\"\nurl = \"https://c.example.org\"\n";
        std::fs::write(&path, three).unwrap();
        move_site(&path, "c", -1, false).unwrap();
        assert_eq!(ids(&path), ["a", "c", "b"]);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("site_order"), "format 1: the list's own order travels");
        move_site(&path, "a", 1, true).unwrap();
        assert_eq!(ids(&path), ["c", "a", "b"]);
        assert!(std::fs::read_to_string(&path).unwrap().contains("site_order = [\"c\", \"a\", \"b\"]"));
        // Another device's order, its tables where they stood, a site pinned since last.
        std::fs::write(&path, format!("site_order = [\"b\", \"a\"]\n{three}")).unwrap();
        assert_eq!(ids(&path), ["b", "a", "c"]);
        move_site(&path, "c", -1, true).unwrap();
        assert_eq!(ids(&path), ["b", "c", "a"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A configuration kept in a dotfiles folder, linked from its place: written there, the link kept.
    #[cfg(unix)]
    #[test]
    fn a_linked_configuration_stays_linked() {
        let dir = std::env::temp_dir().join(format!("sioul-linked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let (real, link) = (dir.join("dotfiles").join("config.toml"), dir.join("config.toml"));
        std::fs::write(&real, "# Mine.\n").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        set_history(&link, 4).unwrap();
        assert!(link.is_symlink());
        assert!(std::fs::read_to_string(&real).unwrap().contains("history_weeks = 4"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn history_goes_above_the_accounts() {
        let path = std::env::temp_dir().join(format!("sioul-history-{}.toml", std::process::id()));
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n\n[[account]]\nid = \"a\"\nkind = \"imap\"\n").unwrap();
        set_history(&path, 0).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.find("history_weeks = 0").unwrap() < text.find("[[account]]").unwrap(), "{text}");
        let config = Config::load(&path).unwrap();
        assert_eq!((config.history_days(), config.accounts[0].history_days()), (None, None));
        set_history(&path, 6).unwrap();
        assert_eq!(Config::load(&path).unwrap().accounts[0].history_days(), Some(42));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn kinds_named_your_way() {
        let path = std::env::temp_dir().join(format!("sioul-kinds-{}.toml", std::process::id()));
        std::fs::write(&path, "# mine\n[tasks]\nestimate = 20\n\n[[account]]\nid = \"a\"\nkind = \"imap\"\n").unwrap();
        let tr = crate::i18n::Translator::new("en");
        let ids = |config: &Config| config.task_kinds(&tr).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        let config = Config::load(&path).unwrap();
        assert_eq!(ids(&config).len(), crate::tasks::KINDS.len(), "Sioul's kinds until you name yours");
        change_kind(&path, "", "Rendez-vous").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(ids(&config).last().map(String::as_str), Some("rendez-vous"));
        change_kind(&path, "call", "Phone").unwrap();
        change_kind(&path, "think", "").unwrap();
        let config = Config::load(&path).unwrap();
        let kinds = config.task_kinds(&tr);
        assert!(kinds.contains(&("call".to_string(), "Phone".to_string())));
        assert!(kinds.contains(&("write".to_string(), "Writing".to_string())), "the others keep Sioul's names");
        assert!(!kinds.iter().any(|(id, _)| id == "think"));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine") && text.contains("estimate = 20") && config.accounts.len() == 1, "{text}");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn reads_the_example() {
        let config: Config = toml::from_str(include_str!("../../../examples/config.toml")).unwrap();
        assert!(config.sites.iter().any(|s| s.id == "proton" && s.kind == AccountKind::Portal));
        assert_eq!((config.windows.len(), config.working_hours().len(), config.time_off.len()), (3, 3, 1));
        assert_eq!(config.account("personal").and_then(|a| a.area.as_deref()), Some("personal"));
        let gmail = config.account("gmail").unwrap();
        assert_eq!(gmail.port_or_default(), 993);
        assert!(gmail.syncs());
    }

    #[test]
    fn an_account_signed_in_again_with_microsoft_is_written_at_once() {
        let dir = std::env::temp_dir().join(format!("sioul-config-microsoft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[[account]]\nid = \"old\"\nkind = \"imap\"\naddress = \"old@hotmail.com\"\nhost = \"outlook.office365.com\"\nport = 993\nusername = \"Old@Hotmail.com\"\nsmtp_host = \"smtp.example.org\"\n").unwrap();
        let mut account = Config::load(&path).unwrap().account("old").unwrap().clone();
        account.auth = Some("microsoft".into());
        account.username = None;
        account.smtp_host = Some(MICROSOFT_SMTP_PERSONAL.into());
        account.smtp_port = Some(587);
        account.smtp_security = Security::Starttls;
        account.microsoft_kind = Some("personal".into());
        set_sign_in(&path, &account).unwrap();
        let back = Config::load(&path).unwrap().account("old").unwrap().clone();
        assert_eq!((back.auth.as_deref(), back.username.as_deref(), back.smtp_host.as_deref(), back.smtp_port, back.smtp_security), (Some("microsoft"), None, Some("smtp-mail.outlook.com"), Some(587), Security::Starttls));
        assert_eq!(back.microsoft_kind.as_deref(), Some("personal"));
        assert!(back.is_microsoft() && !back.is_microsoft_work());
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# mine"), "the file's comments stay");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The review of 15 October 2026, L4: a work account's kind is its own;
    /// its sending server set by hand to Outlook.com's does not make it
    /// personal (the AI shield and agents would follow); none said counts as work.
    #[test]
    fn a_microsoft_accounts_kind_is_its_own() {
        let config: Config = toml::from_str(
            "[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"you@contoso.example\"\nhost = \"outlook.office365.com\"\nauth = \"microsoft\"\nmicrosoft_kind = \"work\"\nsmtp_host = \"smtp-mail.outlook.com\"\nshield = true\nshield_ai = true\n\
             [[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"you@outlook.com\"\nhost = \"outlook.office365.com\"\nauth = \"microsoft\"\nmicrosoft_kind = \"personal\"\nsmtp_host = \"smtp.office365.com\"\n\
             [[account]]\nid = \"older\"\nkind = \"imap\"\naddress = \"me@hotmail.com\"\nhost = \"outlook.office365.com\"\nauth = \"microsoft\"\nsmtp_host = \"smtp-mail.outlook.com\"\n",
        )
        .unwrap();
        let work = config.account("work").unwrap();
        assert!(work.is_microsoft_work() && !work.ai_reads(), "Outlook.com's server, by hand: still a work account");
        assert!(!config.account("home").unwrap().is_microsoft_work());
        assert!(config.account("older").unwrap().is_microsoft_work(), "no kind said: work, until signed in again");
    }

    #[test]
    fn a_mail_account_signed_in_with_google_keeps_it() {
        let dir = std::env::temp_dir().join(format!("sioul-config-google-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        let mut account = Account::imap("gmail", "you@gmail.com", "imap.gmail.com", 993, Security::Tls, None);
        account.auth = Some("google".into());
        add_imap_account(&path, &account).unwrap();
        assert_eq!(Config::load(&path).unwrap().account("gmail").and_then(|a| a.auth.clone()).as_deref(), Some("google"));
        // An account with a password says nothing of it.
        add_imap_account(&path, &Account::imap("other", "you@example.org", "imap.example.org", 993, Security::Tls, None)).unwrap();
        assert_eq!(Config::load(&path).unwrap().account("other").and_then(|a| a.auth.clone()), None);
        assert_eq!(Config::load(&path).unwrap().account("other").and_then(|a| a.smtp_host.clone()), None, "no sending server given: none written");
        // A sending server given with the account: written with it, in the same step.
        let mut typed = Account::imap("typed", "jane@example.org", "ssl0.host.example", 993, Security::Tls, None);
        typed.smtp_host = Some("ssl0.host.example".into());
        typed.smtp_port = Some(587);
        typed.smtp_security = Security::Starttls;
        add_imap_account(&path, &typed).unwrap();
        let kept = Config::load(&path).unwrap().account("typed").cloned().unwrap();
        assert_eq!((kept.smtp_host.as_deref(), kept.smtp_port, kept.smtp_security), (Some("ssl0.host.example"), Some(587), Security::Starttls));
        // Given an app password instead: a password's account again.
        set_auth(&path, "gmail", None).unwrap();
        assert_eq!(Config::load(&path).unwrap().account("gmail").and_then(|a| a.auth.clone()), None);
        set_auth(&path, "gmail", Some("google")).unwrap();
        assert_eq!(Config::load(&path).unwrap().account("gmail").and_then(|a| a.auth.clone()).as_deref(), Some("google"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writes_accounts_and_keeps_comments() {
        let dir = std::env::temp_dir().join(format!("sioul-config-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "# My settings.\ncase_store = \"~/Notes\"\n\n# Uncomment to choose:\n# language = \"en\"\n").unwrap();
        let account = Account::imap("example", "someone@example.org", "imap.example.org", 993, Security::Tls, Some("someone@example.org"));
        assert_eq!(account.username, None);
        add_imap_account(&path, &account).unwrap();
        add_portal(&path, "portal", "https://mail.example.net").unwrap();
        set_trusted_ids(&path, "example", &["mx.example.org".into()]).unwrap();
        set_priority(&path, "example", Priority::Below).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# My settings.\n"));
        assert!(text.find("# language").unwrap() < text.find("[[account]]").unwrap(), "{text}");
        // A site is no account: it has its own list.
        assert!(text.contains("[[site]]") && !text.contains("kind = \"portal\""), "{text}");
        let config = Config::load(&path).unwrap();
        assert_eq!((config.accounts.len(), config.sites.len()), (1, 1));
        assert_eq!(config.accounts[0].trusted_authserv_ids, vec!["mx.example.org"]);
        assert_eq!(config.accounts[0].priority, Priority::Below);
        assert_eq!(config.free_id("someone@example.org"), "example-someone");
        // Switched off: kept, set aside.
        set_enabled(&path, "example", false).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!((config.accounts.len(), config.accounts_off.len()), (0, 1));
        assert_eq!(config.free_id("someone@example.org"), "example-someone", "an id stays taken while off");
        set_enabled(&path, "example", true).unwrap();
        remove_account(&path, "example").unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(config.accounts.len(), 0);
        assert_eq!(config.free_id("someone@example.org"), "example");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A form saved writes what was changed in it alone: what another device wrote while it was open stays.
    #[test]
    fn a_signature_saved_keeps_what_came_meanwhile() {
        let dir = std::env::temp_dir().join(format!("sioul-writing-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "[[account]]\nid = \"home\"\nname = \"Sam\"\nsignature = \"Sam\"\nsignature_photo = \"old.png\"\nhost = \"imap.example.org\"\nuser = \"sam@example.org\"\n").unwrap();
        let opened = Writing { name: "Sam".into(), signature: "Sam".into(), photo: "old.png".into(), ..Writing::default() };
        let other = Writing { photo: "new.png".into(), links: vec!["web https://example.org".into()], pictures_in_replies: true, ..opened.clone() };
        set_writing(&path, "home", &other, Some(&opened)).unwrap();
        set_writing(&path, "home", &Writing { signature: "Sam Example".into(), ..opened.clone() }, Some(&opened)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        for said in ["signature = \"Sam Example\"", "new.png", "example.org\"]", "signature_pictures_in_replies = true"] {
            assert!(text.contains(said), "{said}: {text}");
        }
        // With nothing said of how it opened, all of it is written.
        set_writing(&path, "home", &opened, None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("old.png") && !text.contains("signature_links") && !text.contains("in_replies"), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sites_moved_out_of_the_accounts() {
        let dir = std::env::temp_dir().join(format!("sioul-sites-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "[[account]]\nid = \"mail\"\nkind = \"imap\"\nhost = \"imap.example.org\"\n\n# My bank.\n[[account]]\nid = \"bank\"\nkind = \"portal\"\nurl = \"https://bank.example.org\"\nrealtime = true\n").unwrap();
        // Read before moving: among the sites already.
        let config = Config::load(&path).unwrap();
        assert_eq!((config.accounts.len(), config.sites.len()), (1, 1));
        assert!(migrate_sites(&path).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# My bank.\n[[site]]\nid = \"bank\"") && !text.contains("portal"), "{text}");
        assert!(!migrate_sites(&path).unwrap(), "once");
        set_value(&path, "site.bank.muted", &SettingValue::Bool(true)).unwrap();
        move_site(&path, "bank", -1, false).unwrap();
        let config = Config::load(&path).unwrap();
        assert!(config.site("bank").is_some_and(|s| s.muted && s.realtime));
        remove_site(&path, "bank").unwrap();
        assert!(Config::load(&path).unwrap().sites.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// At each start, the file is copied aside before its sites move, once:
    /// a migration that fails again and again keeps the first copy.
    #[test]
    fn the_copy_before_the_sites_move_is_made_once() {
        let dir = std::env::temp_dir().join(format!("sioul-sites-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let copy = before_sites_path(&path);
        // Nothing to move: no copy.
        std::fs::write(&path, "[[account]]\nid = \"mail\"\nkind = \"imap\"\n").unwrap();
        assert!(!migrate_sites_at_start(&path).unwrap());
        assert!(!copy.exists());
        // A "site" that is no list of tables: the move fails, the file as it was copied aside.
        let first = "site = 1\n\n[[account]]\nid = \"bank\"\nkind = \"portal\"\nurl = \"https://bank.example.org\"\n";
        std::fs::write(&path, first).unwrap();
        assert!(migrate_sites_at_start(&path).is_err());
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), first);
        // Started again, changed meanwhile, failing again: the first copy stays.
        std::fs::write(&path, format!("{first}\n[[account]]\nid = \"post\"\nkind = \"portal\"\nurl = \"https://post.example.org\"\n")).unwrap();
        assert!(migrate_sites_at_start(&path).is_err());
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), first, "never written over");
        // Mended: the sites move, the copy as it was.
        std::fs::write(&path, first.replace("site = 1\n\n", "")).unwrap();
        assert!(migrate_sites_at_start(&path).unwrap());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("portal"));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), first);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn sioul_folders_are_yours_alone() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let root = std::env::temp_dir().join(format!("sioul-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Made: 0700.
        let new = root.join("share").join("sioul");
        private_dir(&new).unwrap();
        assert_eq!(mode(&new), 0o700);
        // There already, open to others: narrowed; its parent is left as it was.
        let old = root.join("state").join("sioul");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(root.join("state"), std::fs::Permissions::from_mode(0o755)).unwrap();
        private_dir(&old).unwrap();
        assert_eq!((mode(&old), mode(&root.join("state"))), (0o700, 0o755));
        // A link to a folder elsewhere is left as its owner made it.
        let elsewhere = root.join("synced");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = root.join("cache");
        std::fs::create_dir_all(&link).unwrap();
        std::os::unix::fs::symlink(&elsewhere, link.join("sioul")).unwrap();
        private_dir(&link.join("sioul")).unwrap();
        assert_eq!(mode(&elsewhere), 0o755);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn filters_are_written_whole_a_newer_one_as_it_was() {
        use crate::rules::{Act, Condition, Field, Filter, Test};
        let path = std::env::temp_dir().join(format!("sioul-filters-{}.toml", std::process::id()));
        std::fs::write(
            &path,
            "# Mine\nfetch_minutes = 15\n\n[mail]\nthreads = true # by conversation\n\n\
             [[mail.filter]]\nname = \"Newer\"\nif = [{ field = \"frobnicate\", test = \"contains\", value = \"x\" }]\nthen = [{ do = \"read\" }]\n\n\
             [[mail.filter]]\nname = \"Bank\"\nif = [{ field = \"from\", test = \"contains\", value = \"@bank.example\" }]\nthen = [{ do = \"read\" }]\n",
        )
        .unwrap();
        let read = |path: &Path| Config::load(path).unwrap().mail.filters;
        let mut filters = read(&path);
        assert_eq!(filters.len(), 2);
        assert!(filters[0].unknown() && !filters[1].unknown());
        // The bank's filter changed and put first, one added, the newer one untouched.
        filters[1].actions.push(Act::Archive);
        filters.swap(0, 1);
        filters.push(Filter { name: "Lists".into(), conditions: vec![Condition::new(Field::List, Test::Exists, "")], actions: vec![Act::Read], ..Filter::default() });
        set_filters(&path, &filters).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Mine") && text.contains("# by conversation"), "comments kept: {text}");
        assert!(text.contains("frobnicate") && !text.contains("unknown"), "a newer Sioul's words kept: {text}");
        let again = read(&path);
        assert_eq!(again.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Bank", "Newer", "Lists"]);
        assert_eq!(again[0].actions, vec![Act::Read, Act::Archive]);
        // Changed here, it is written as this Sioul reads it.
        let mut renamed = again.clone();
        renamed[1].name = "Renamed".into();
        set_filters(&path, &renamed).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("field = \"unknown\""));
        // None: the list taken out, the rest kept.
        set_filters(&path, &[]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(read(&path).is_empty() && !text.contains("[[mail.filter]]") && text.contains("threads = true"), "{text}");
        let _ = std::fs::remove_file(&path);
    }

    /// Settings ▸ Invoices writes `[invoice]`'s lists whole, the rest of the
    /// file and its comments kept; an empty list taken out; a list Sioul
    /// does not know, or rows that would not read, refused.
    #[test]
    fn invoice_lists_are_written_whole() {
        let path = std::env::temp_dir().join(format!("sioul-invoice-lists-{}.toml", std::process::id()));
        std::fs::write(&path, "# Mine\n[invoice]\nname = \"Camille Exemple\" # as printed\n\n[[invoice.bank]]\niban = \"FR76 3000 6000 0112 3456 7890 189\"\n").unwrap();
        let row = |pairs: &[(&str, toml::Value)]| pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<toml::Table>();
        let banks = [
            row(&[("holder", "Camille Exemple".into()), ("iban", "FR76 3000 6000 0112 3456 7890 189".into()), ("bic", "EXMPFRPP".into())]),
            row(&[("iban", "BE68 5390 0754 7034".into())]),
        ];
        set_invoice_list(&path, "bank", &banks).unwrap();
        let read = |path: &Path| Config::load(path).unwrap().invoice;
        let invoice = read(&path);
        assert_eq!(invoice.banks.iter().map(|b| (b.holder.as_str(), b.bic.as_str())).collect::<Vec<_>>(), [("Camille Exemple", "EXMPFRPP"), ("", "")]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Mine") && text.contains("# as printed"), "{text}");
        set_invoice_list(&path, "id", &[row(&[("kind", "siret".into()), ("value", "732 829 320 00017".into()), ("printed", true.into())])]).unwrap();
        set_invoice_list(&path, "tax", &[row(&[("from", "2026-01-01".into()), ("scheme", "franchise".into())]), row(&[("from", "2027-03-14".into()), ("scheme", "liable".into())])]).unwrap();
        let invoice = read(&path);
        assert_eq!((invoice.ids.len(), invoice.tax.len(), invoice.banks.len(), invoice.name.as_str()), (1, 2, 2, "Camille Exemple"));
        set_invoice_list(&path, "bank", &[]).unwrap();
        assert!(read(&path).banks.is_empty() && !std::fs::read_to_string(&path).unwrap().contains("[[invoice.bank]]"));
        assert!(set_invoice_list(&path, "nope", &[]).is_err());
        assert!(set_invoice_list(&path, "tax", &[row(&[("from", "2026-01-01".into())])]).is_err(), "a scheme is asked: never written");
        assert_eq!(read(&path).tax.len(), 2);
        let _ = std::fs::remove_file(&path);
    }

    /// The one share of before becomes one availability, whatever its shape:
    /// Google's busy-only share, a Nextcloud calendar shared with one
    /// person, the same by link. Its agendas and words kept, exact and a
    /// year ahead, its calendar the mirror as it is, its share as it was made; the
    /// old key gone, the format marked, the rest of the file as it was. Two
    /// devices migrating the same file write the same bytes; a list another
    /// device migrated first is kept; an older Sioul reads the file, finding
    /// no single share any more.
    #[test]
    fn the_single_share_of_before_becomes_one_availability() {
        use crate::availability::{Mirror, Share};
        let en = crate::i18n::Translator::new("en");
        let today = jiff::civil::date(2026, 11, 5);
        let migrate = |text: &str, tr: &crate::i18n::Translator| {
            let mut doc: DocumentMut = text.parse().unwrap();
            let id = migrated_availability(&mut doc, tr, today).unwrap();
            (doc.to_string(), id)
        };
        let read = |text: &str| -> Config {
            let mut config: Config = toml::from_str(text).unwrap();
            config.settle();
            config
        };
        let google = "# mine\nlanguage = \"en\"\n\n[agenda]\nbetween = 10\n\n[agenda.availability]\naccount = \"g\"\nagendas = [\"g/primary\", \"g/work\"]\nwith = \"sam@example.org\"\nshared = true\n";
        let (text, id) = migrate(google, &en);
        let config = read(&text);
        let a = &config.agenda.availabilities;
        assert!(id.is_some() && config.agenda.availability.is_none() && config.format == Some(FORMAT) && config.agenda.between == Some(10) && text.contains("# mine"), "{text}");
        assert_eq!((a.len(), a[0].name.as_str(), a[0].agendas.clone(), a[0].rounding, a[0].horizon, a[0].closing), (1, "For sam@example.org", vec!["g/primary".to_string(), "g/work".to_string()], 0, crate::availability::HORIZON, false));
        assert_eq!(a[0].shares, [Share { audience: "person".into(), who: "sam@example.org".into(), way: "google-freebusy".into(), account: "g".into(), link: String::new(), made: "2026-11-05".into() }]);
        assert!(a[0].mirrors.is_empty(), "Google: nothing copied");
        let person = "[agenda.availability]\naccount = \"cloud\"\nagendas = [\"cloud/personal\", \"work/main\"]\nwith = \"sam\"\nwords = { \"work/main\" = \"Work\" }\ncalendar = \"busy-1\"\nshared = true\n";
        let (text, _) = migrate(person, &en);
        let a = read(&text).agenda.availabilities;
        assert_eq!((a[0].name.as_str(), a[0].words.get("work/main").map(String::as_str)), ("For sam", Some("Work")));
        assert_eq!(a[0].mirrors, [Mirror { account: "cloud".into(), calendar: "busy-1".into(), transparent: false }], "the calendar of before, as it is");
        assert_eq!((a[0].shares[0].way.as_str(), a[0].shares[0].who.as_str(), a[0].shares[0].audience.as_str()), ("mirror-share", "sam", "person"));
        let link = "[agenda.availability]\naccount = \"cloud\"\nagendas = [\"cloud/personal\"]\nlink = true\ncalendar = \"busy-2\"\n";
        let (text, _) = migrate(link, &en);
        let a = read(&text).agenda.availabilities;
        assert_eq!((a[0].name.as_str(), a[0].shares[0].way.as_str(), a[0].shares[0].audience.as_str(), a[0].shares[0].made.as_str()), ("By link", "mirror-link", "link", ""), "not shared yet: no day");
        let fr = crate::i18n::Translator::new("fr");
        assert_eq!(read(&migrate(link, &fr).0).agenda.availabilities[0].name, "Par lien");
        assert_eq!(read(&migrate(person, &fr).0).agenda.availabilities[0].name, "Pour sam");
        // Two devices, the same file: the same bytes; once migrated, nothing more.
        let (once, _) = migrate(person, &en);
        assert_eq!(once, migrate(person, &en).0);
        assert_eq!(migrate(&once, &en), (once.clone(), None));
        // The list from another device that migrated first, beside the old key not taken out here yet: kept, one.
        let both = format!("{person}{}", once.split("[[agenda.availabilities]]").nth(1).map(|rest| format!("\n[[agenda.availabilities]]{rest}")).unwrap());
        let (text, _) = migrate(&both, &en);
        assert_eq!(read(&text).agenda.availabilities.len(), 1, "{text}");
        // An older Sioul reads the file: no single share any more, nothing it cannot read.
        #[derive(Deserialize)]
        struct OlderAgenda {
            #[serde(default)]
            availability: Option<crate::availability::Single>,
            between: Option<u32>,
        }
        #[derive(Deserialize)]
        struct Older {
            agenda: OlderAgenda,
        }
        let older: Older = toml::from_str(&migrate(google, &en).0).unwrap();
        assert_eq!((older.agenda.availability, older.agenda.between), (None, Some(10)));
        // A file without one: nothing.
        assert_eq!(migrate("language = \"en\"\n", &en).1, None);
        // On the disk: written, and said to every view of the agendas; once only.
        let dir = std::env::temp_dir().join(format!("sioul-migrate-availability-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, person).unwrap();
        let (made, said) = crate::changes::heard(|| migrate_availability(&path, &en, today).unwrap());
        assert!(made.is_some() && said == [crate::changes::Kind::Agendas], "{said:?}");
        assert_eq!(Config::load(&path).unwrap().agenda.availabilities.len(), 1);
        assert_eq!(crate::changes::heard(|| migrate_availability(&path, &en, today).unwrap()), (None, Vec::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The old defaults of every availability's horizon become a year, once
    /// (format 5): a link's two weeks, the sixty days of the others, an
    /// unsaid one; a horizon the person chose (30, 366) stays; nothing else
    /// of the file moves; the marker `[agenda] year_ahead` written with the
    /// format. Once marked, never again, even when another migration or an
    /// agent marked the format 5 first (review of planity-unavailable, 2): a
    /// file already at format 5 without the marker is carried; one marked,
    /// whose horizon is back at sixty days (the person's choice since), is
    /// left. A file with no availability, or none, is not written.
    #[test]
    fn every_availability_s_horizon_of_before_becomes_a_year_once() {
        crate::config::stand_ins_only();
        let dir = crate::config::state_dir().join(format!("horizons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let before = "# mine\nlanguage = \"en\"\nformat = 4\n\n[agenda]\nbetween = 5\n\n[[agenda.availabilities]]\nid = \"link\"\nname = \"By link\"\nagendas = [\"cloud/personal\"]\nrounding = 15\nhorizon = 14\nclosing = false\n\n[[agenda.availabilities]]\nid = \"sam\"\nname = \"For Sam\"\nagendas = [\"cloud/personal\"]\nrounding = 0\nhorizon = 60\nclosing = false\n\n[[agenda.availabilities]]\nid = \"chosen\"\nname = \"Chosen\"\nagendas = [\"cloud/personal\"]\nhorizon = 30\n\n[[agenda.availabilities]]\nid = \"long\"\nname = \"Long\"\nagendas = [\"cloud/personal\"]\nhorizon = 366\n\n[[agenda.availabilities]]\nid = \"unsaid\"\nname = \"Unsaid\"\nagendas = [\"cloud/personal\"]\n";
        std::fs::write(&path, before).unwrap();
        assert!(migrate_horizons(&path).unwrap());
        let config = Config::load(&path).unwrap();
        let horizons: Vec<u32> = config.agenda.availabilities.iter().map(|a| a.horizon).collect();
        assert_eq!(horizons, [365, 365, 30, 366, 365], "the old defaults alone");
        assert_eq!((config.format, config.agenda.between, config.agenda.availabilities[0].rounding, config.agenda.year_ahead), (Some(FORMAT), Some(5), 15, true), "nothing else moved");
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("# mine\nlanguage = \"en\"\n"), "the file's own lines kept");
        // Once: shortened since by the person to sixty days, it stays.
        let shortened = std::fs::read_to_string(&path).unwrap().replacen("horizon = 365", "horizon = 60", 1);
        std::fs::write(&path, &shortened).unwrap();
        assert!(!migrate_horizons(&path).unwrap());
        assert_eq!(Config::load(&path).unwrap().agenda.availabilities[0].horizon, 60);
        // Marked 5 by another migration or an agent's preset, without the marker: carried all the same.
        std::fs::write(&path, before.replace("format = 4", "format = 5")).unwrap();
        assert!(migrate_horizons(&path).unwrap());
        assert_eq!(Config::load(&path).unwrap().agenda.availabilities[1].horizon, 365);
        // No availability yet (review 15 R15-4): the marker written all the same, so that an
        // availability made later at fourteen days keeps them at the next start.
        std::fs::write(&path, "format = 3\n").unwrap();
        assert!(migrate_horizons(&path).unwrap());
        assert!(std::fs::read_to_string(&path).unwrap().contains("year_ahead = true"));
        let later = format!("{}\n[[agenda.availabilities]]\nid = \"later\"\nname = \"Later\"\nagendas = [\"cloud/personal\"]\nhorizon = 14\n", std::fs::read_to_string(&path).unwrap());
        std::fs::write(&path, &later).unwrap();
        assert!(!migrate_horizons(&path).unwrap());
        assert_eq!(Config::load(&path).unwrap().agenda.availabilities[0].horizon, 14, "the person's fourteen days stay");
        // No file: nothing written, nothing made.
        assert!(!migrate_horizons(&dir.join("none.toml")).unwrap());
        assert!(!dir.join("none.toml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M2: the migration marks the settings format 6 once, moving nothing
    /// else; an app's area (`app-notes.toml`, beside the settings) says
    /// « Ménage » only once they are, as an older Sioul reads that file
    /// strictly and would lose every app's choice; one that already said it
    /// keeps it. Every other place reads it as nothing said on an older Sioul,
    /// and is written freely (review 22 R22-20).
    #[test]
    fn the_settings_are_marked_format_6_and_an_app_s_area_waits_for_it() {
        crate::config::stand_ins_only();
        let dir = crate::config::state_dir().join(format!("household-format-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let desk = "0d0f3a52-6f0c-4f4e-9b62-2f0f6f1f7a11";
        std::fs::write(&path, "# mine\nlanguage = \"en\"\nformat = 5\n").unwrap();
        crate::device_said::set_area(&path, desk, "household").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(migrate_household(&path).unwrap());
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("format = 6") && !after.contains("format = 5"), "{after}");
        assert_eq!(after.lines().filter(|l| !l.starts_with("format")).collect::<Vec<_>>(), text.lines().filter(|l| !l.starts_with("format")).collect::<Vec<_>>(), "nothing else moved");
        assert!(!migrate_household(&path).unwrap());
        assert_eq!((format_at(&path), format_at(&dir.join("none.toml"))), (Some(6), None), "what `sioul share formats` prints as `config 6`");
        assert!(!migrate_household(&dir.join("none.toml")).unwrap() && !dir.join("none.toml").exists());
        std::fs::write(&path, "format = 5\n").unwrap();
        let apps = dir.join("app-notes.toml");
        let mut choices = crate::appnotes::Choices::default();
        choices.app.insert("org.example.chat".into(), crate::appnotes::AppChoice { area: Some(crate::areas::Area::HOUSEHOLD), ..Default::default() });
        assert!(choices.save(&apps).is_err() && !apps.exists());
        std::fs::write(&path, "format = 6\n").unwrap();
        choices.save(&apps).unwrap();
        std::fs::write(&path, "format = 5\n").unwrap();
        choices.app.get_mut("org.example.chat").unwrap().label = "Chat".into();
        choices.save(&apps).unwrap();
        let _ = std::fs::remove_file(&path);
        choices.app.insert("org.example.bank".into(), crate::appnotes::AppChoice { area: Some(crate::areas::Area::HOUSEHOLD), ..Default::default() });
        choices.save(&apps).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod train_here_tests {
    /// C1 (review of 7 November 2026): an older device's "Train by itself"
    /// switch, shared, never reaches "Train here", this device's own.
    #[test]
    fn an_older_device_s_switch_never_reaches_train_here() {
        let shared_from_older: super::Config = toml::from_str("[spam]\ntrain_by_itself = false\n").unwrap();
        assert!(shared_from_older.spam.trains_here(), "unset: on, whatever the shared switch says");
        let off: super::Config = toml::from_str("[spam]\ntrain_by_itself = true\ntrain_here = false\n").unwrap();
        assert!(!off.spam.trains_here());
    }

    /// The calendars' review, F24 and F30: an account is never named as a
    /// folder of Sioul's own beside the accounts (`local`, `subscribed`); a
    /// vacation whose kind is not a word reads, its kind unsaid.
    #[test]
    fn reserved_ids_and_a_kind_that_is_no_word() {
        let config = super::Config::default();
        assert_eq!(config.free_id("me@subscribed.example"), "subscribed-me");
        assert_eq!(config.free_id("me@local.example"), "local-me");
        let read: super::Config = toml::from_str("[[time_off]]\nfrom = 2030-08-01\nuntil = 2030-08-15\nkind = 2\n").unwrap();
        assert_eq!((read.time_off.len(), read.time_off[0].kind.as_str()), (1, ""));
        let mark: super::Config = toml::from_str("vacations = 3\n").unwrap();
        assert_eq!(mark.vacations, super::VacationsMark::default(), "a mark that is no table is nothing said");
    }
}
