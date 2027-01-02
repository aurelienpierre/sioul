// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul`: the Porch, projects, admin windows, budgets and mail accounts, from the terminal.
//!
//! The terminal is the first interface because agents and scripts use it too;
//! the Qt interface comes on top of the same core (docs/roadmap.md). Every
//! sentence goes through the translator: the language is the configuration's,
//! else the session's (docs/i18n.md).
//!
//! This crate is `crates/sioul-cli` in the repository; the program it builds,
//! and so this reference, are named `sioul`. It decides nothing itself: it
//! reads and judges with [sioul-core](../sioul_core/index.html), reaches
//! servers with [sioul-sync](../sioul_sync/index.html), and prints. `sioul
//! --help`, or `sioul <command> --help`, says what each command takes.
//!
//! # Where to start reading
//!
//! - [`Command`]: one variant per command (`sioul porch`, `sioul tasks …`).
//!   Its comments are also the help the program prints, through `clap`.
//!   [`Cli`] holds the options every command takes.
//! - [`main`]: reads the command line, makes the [`Session`] (the
//!   configuration, where it lives, the language), then runs the command.
//! - The commands that have commands of their own are in the modules below;
//!   the others (`sioul porch`, `sioul budgets`, `sioul block`…) are
//!   functions of this file, named after them ([`porch_command`]).
//!
//! Names such as docs/mcp.md are the design notes in the repository's `docs/`
//! folder. The website shows them too, under the same name:
//! <https://sioul.aurelienpierre.com/dev/mcp.html>.
//!
//! # Modules
//!
//! - [`accounts`]: mail accounts and sync: `sioul account …`, `sioul sync`, `sioul watch`.
//! - [`mail`]: the mail client: `sioul mail folders | list | act | send`.
//! - [`pgp`]: OpenPGP keys: `sioul pgp list | make | import | export | lookup`.
//! - [`dav`]: contacts and calendars: `sioul dav …`, `sioul contacts`, `sioul agenda`, `sioul event`.
//! - [`docs`]: `sioul docs`, Sioul's own documentation, offline and by topic: the index, a page, a section, a search.
//! - [`devices`]: `sioul devices`, your devices in one table: what each is, when it last shared, what it is for.
//! - [`issues`]: `sioul issues`, what does not work and needs fixing, on this device and the others.
//! - [`connections`]: `sioul connections`, the last connections of this device: what left it, and how each went.
//! - [`tasks`]: tasks, notes, links and focus: `sioul tasks …`, `sioul focus …`, `sioul notes`, `sioul links`.
//! - [`remind`]: reminders before dates: `sioul remind`, and `--watch` with the window closed.
//! - [`mcp`]: `sioul mcp`, what Sioul keeps served to AI agents over the Model Context Protocol.
//! - [`spam`]: `sioul spam`, the spam filter learned on this computer (docs/spam-filter.md); computers only.
//! - [`topics`]: `sioul topics`, mail topics measured on this computer (docs/topics.md); computers only.

// The agents' tools tests build large JSON values with `json!`, past its default depth.
#![recursion_limit = "256"]

/// The error output whole for who ran this, cleared in the system's journal (`sioul_core::logline`).
macro_rules! eprintln {
    () => { sioul_core::logline::answered(::std::format_args!("")) };
    ($($words:tt)*) => { sioul_core::logline::answered(::std::format_args!($($words)*)) };
}

/// Every file call goes through the sealed store's door through paths (docs/store.md, "Paths").
pub(crate) use sioul_core::sealed::files;
mod accounts;
mod agendas;
mod bookmarks;
mod connections;
mod dav;
mod devices;
mod extensions;
mod issues;
// Sioul's documentation, offline and by topic: `sioul docs` and the MCP server's `docs` tool.
mod docs;
mod forged;
mod mail;
mod help;
mod books;
// A client's records written out as databases and tables (`sioul store export --clients`).
mod clientsdb;
mod invoices;
mod letter;
mod mcp;
mod money;
mod pgp;
mod remind;
mod rules;
mod store;
// The spam filter learned on this device (sioul-learn): every device trains its own.
mod spam;
mod tasks;
// Mail topics learned and measured on this device (sioul-learn).
mod topics;
mod waysout;

#[allow(unused_imports)]
use crate::files::Probe as _;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use jiff::{Timestamp, Zoned};
use sioul_core::budget::{self, Ledger};
use sioul_core::projects::ProjectStore;
use sioul_core::config::{self, Config, Source};
use sioul_core::i18n::{self, Translator};
use sioul_core::porch::{self, KnownSenders, Lane, SenderList, Triaged};
use sioul_core::state::{MoneyState, PorchState};
use sioul_core::{maildir, trust, view, window};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
// `sioul --version`: the version and the commit it was built from (docs/building.md, "Which build").
#[command(name = "sioul", version = sioul_core::build::DESCRIBED, about = "Calm admin: the Porch, projects and admin windows.")]
struct Cli {
    /// Configuration file (default: ~/.config/sioul/config.toml).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Language of the sentences ("fr", "en"); default: the configuration's, else the session's.
    #[arg(long, global = true)]
    language: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// What came, checked and sorted. Outside admin windows, only one-time codes show.
    Porch {
        /// Read this Maildir or folder of .eml files instead of the configured accounts.
        #[arg(long)]
        maildir: Vec<PathBuf>,
        /// Show everything now, even outside an admin window.
        #[arg(long)]
        open: bool,
        /// Also show what was there when the Porch was last closed.
        #[arg(long)]
        all: bool,
    },
    /// Closes the Porch on what it shows: what comes next waits for the next window.
    Done,
    /// One message: its card, its lane and the reasons (a developer's view).
    Card { file: PathBuf },
    /// Moves Sioul's lists out of a notes folder, its papers and letters to
    /// folders of their own, without the window and without the sharing
    /// (docs/notes-folder.md, "What lives where"): a trial on a copy of real
    /// files. Every folder is given; nothing of this device's own is moved.
    MoveLists {
        /// The notes folder the lists leave.
        #[arg(long)]
        notes: PathBuf,
        /// Where the lists go (a device's own: the data folder's records).
        #[arg(long)]
        records: PathBuf,
        /// Where the papers' files go.
        #[arg(long)]
        papers: PathBuf,
        /// Where the letters' scans go.
        #[arg(long)]
        letters: PathBuf,
        /// Where the dated copy of everything moved goes.
        #[arg(long)]
        kept: PathBuf,
        /// Where the move's journal and its state file go.
        #[arg(long)]
        state: PathBuf,
        /// Only list what would move, and where.
        #[arg(long)]
        plan: bool,
        /// Then take the old files out of the notes folder, as once every device moved.
        #[arg(long)]
        clean: bool,
    },
    /// The projects of the notes folder, and the files they name.
    #[command(alias = "cases")]
    Projects {
        /// The notes folder (default: case_store in the configuration).
        #[arg(long)]
        store: Option<PathBuf>,
    },
    /// When the next admin window opens.
    Window,
    /// Each account until its next income, each budget in words, what is coming, the reserves, and the lines mail proposes.
    Budgets {
        /// The budget file (default: sioul-budgets.toml at the root of the notes folder).
        #[arg(long)]
        file: Option<PathBuf>,
        /// Read mail about money in this Maildir or folder of .eml files, instead of the accounts'.
        #[arg(long)]
        maildir: Vec<PathBuf>,
    },
    /// Every money movement, newest first: the full ledger, with its filters.
    Movements(money::MovementsArgs),
    /// One money movement: shown, made, changed, removed, put back.
    #[command(subcommand)]
    Movement(money::MovementCommand),
    /// Every mail about money kept on this computer, newest first, and what became of each.
    MoneyMail(money::MoneyMailArgs),
    /// The receipts book of the declaration's period: what to declare, and each payment received.
    Receipts(money::ReceiptsArgs),
    /// The books: the receipts book, the declarations, the VAT summary, the thresholds, the DES.
    Books {
        #[command(subcommand)]
        command: Option<books::BooksCommand>,
    },
    /// Bookmarks: web pages and files kept as knowledge about the world, and their captures, read as text with their tables.
    Bookmarks {
        #[command(subcommand)]
        command: Option<bookmarks::BookmarksCommand>,
    },
    /// Written letters: a letter's Markdown source rendered as its PDF.
    Letter {
        #[command(subcommand)]
        command: letter::LetterCommand,
    },
    /// The invoices you issued and your drafts: list, show, export, draft, issue, credit, pay.
    Invoices {
        #[command(subcommand)]
        command: Option<invoices::InvoicesCommand>,
    },
    /// Your devices, this one first: what each is, how it is now, when it last opened and shared, its Sioul, what you say it is for, what comes forward on it at each time, what it shares. `for` and `at` say what a device is for.
    Devices {
        /// The table in JSON: a row per device, this device first, each with its cells; and the grid's own lines.
        #[arg(long)]
        json: bool,
        /// For the sync's measures: a line per other device, from what this device kept of it (its id's first eight characters, when it was last heard and seen changing, how late the news of its openings comes, its marks). No name, nothing of your health.
        #[arg(long)]
        knowing: bool,
        #[command(subcommand)]
        command: Option<devices::DevicesCommand>,
    },
    /// What does not work and needs fixing, on this device and on your others: accounts, servers, sharing, extensions. Each leaves by itself once it works again.
    Issues(issues::Asked),
    /// The extensions on this device: where each stands; `refresh` refreshes one.
    Extensions {
        /// The list in JSON, as the agents' tool gives it
        #[arg(long)]
        json: bool,
        #[command(subcommand)]
        command: Option<extensions::ExtensionsCommand>,
    },
    /// Refreshes everything, as the window's button: mail, calendars, contacts, files, sharing, extensions. Asked of Sioul's window, which must be open.
    Refresh,
    /// The last connections of this device: which server, what was sent, whether it went through. Kept on this device alone.
    Connections(connections::Asked),
    /// Mail accounts: add, list, test, change a password, remove.
    #[command(subcommand)]
    Account(accounts::AccountCommand),
    /// The mail client: folders, messages, what you do to them, writing and sending.
    #[command(subcommand)]
    Mail(mail::MailCommand),
    /// OpenPGP keys: yours and others'.
    #[command(subcommand)]
    Pgp(pgp::PgpCommand),
    /// The texts kept from your phones: written out for any other program.
    #[command(subcommand)]
    Texts(waysout::TextsCommand),
    /// The sharing folder between your devices: written out plain with its passphrase.
    #[command(subcommand)]
    Share(waysout::ShareCommand),
    /// Contacts and calendars on a CardDAV and CalDAV server: add an account, sync.
    #[command(subcommand)]
    Dav(dav::DavCommand),
    /// Your contacts, or those matching a name, an address, a number.
    Contacts { query: Option<String> },
    /// Adds a contact to the first address book, and sends it.
    Contact {
        #[arg(long)]
        name: String,
        #[arg(long)]
        email: Vec<String>,
        #[arg(long)]
        phone: Vec<String>,
    },
    /// What comes: today, then the next days.
    Agenda {
        #[arg(long, default_value_t = 15, value_parser = clap::value_parser!(i64).range(1..=366))]
        days: i64,
    },
    /// Your agendas and task lists: whose each one is, who sees it, what you may do with it, whether it counts as busy time. Reads only.
    Agendas {
        /// Each one's fields in JSON, as AI agents read them.
        #[arg(long)]
        json: bool,
    },
    /// Adds an event to the first calendar, and sends it. Times: "2026-10-05T09:00", or a date with --all-day.
    Event {
        #[arg(long)]
        title: String,
        #[arg(long)]
        start: String,
        #[arg(long)]
        end: Option<String>,
        #[arg(long)]
        all_day: bool,
        #[arg(long)]
        location: Option<String>,
        /// daily, weekly, monthly or yearly.
        #[arg(long)]
        repeat: Option<String>,
    },
    /// Blocks a sender (an address, or @domain for everyone there): their mail is set aside
    /// for good, never shown, never counted. Without an argument, lists who is blocked.
    Block { entry: Option<String> },
    /// Unblocks a sender.
    Unblock { entry: String },
    /// Checks SPF, DKIM, DMARC, ARC and reverse DNS on the mail Sioul has not checked yet
    /// (mail fetched from now on is checked as it arrives).
    Verify {
        /// Check all the mail again, replacing earlier results.
        #[arg(long)]
        again: bool,
    },
    /// Tasks: the next step, the list, the board, the timeline; adding, importing.
    #[command(subcommand)]
    Tasks(tasks::TasksCommand),
    /// A focus session on one task: start, status, stop.
    #[command(subcommand)]
    Focus(tasks::FocusCommand),
    /// What a thing is tied to, both ways: `sioul:task/<UID>`, `mid:<Message-ID>`, `sioul:note/<path>`…
    Links {
        uri: String,
        /// The chain of ties from it, as an outline: what it is tied to, what those are tied to,
        /// up to four steps, the strongest chains first; collections stop it, counted.
        #[arg(long)]
        chain: bool,
        /// With --chain: steps from it, at most (1 to 4; 4 when unsaid).
        #[arg(long)]
        depth: Option<usize>,
        /// With --chain: the things whose "+" is pressed, by address; one named twice, pressed twice.
        #[arg(long, num_args = 1..)]
        open: Vec<String>,
        /// With --chain: the chain as the window reads it, in JSON.
        #[arg(long)]
        json: bool,
    },
    /// Notes of the notes folder: those matching, or one with --path.
    Notes {
        query: Vec<String>,
        #[arg(long)]
        path: Option<String>,
    },
    /// Fetches new mail, changing nothing on the server: from every account, or one.
    Sync {
        #[arg(long)]
        account: Option<String>,
    },
    /// Stays open and fetches mail as it arrives; verified codes come as notifications.
    Watch,
    /// Reminders before dates: what comes in the next two weeks, and what was told.
    Remind {
        /// Stays open, with Sioul's window closed too: each minute, what is due becomes one
        /// quiet notification, never repeated (the window marks the same ones).
        #[arg(long)]
        watch: bool,
        /// With --watch: started for the session, when reminders come with the window
        /// closed (Settings); leaves once that is turned off.
        #[arg(long, requires = "watch")]
        session: bool,
    },
    /// What the shield of a public address makes of its mail: tone, topic, and the words
    /// that weighed. Hostile mail shows neither its sender's name nor its subject.
    Shield {
        /// The account, by its id; every shielded one by default.
        #[arg(long)]
        account: Option<String>,
        /// First lets the AI read what it has not read yet, where the address allows it.
        #[arg(long)]
        read: bool,
    },
    /// Serves Sioul to AI agents (Claude Code, Claude Desktop…) over MCP, on standard input
    /// and output: they read and write this computer's files only, and never send (docs/mcp.md).
    Mcp,
    /// Sioul's own documentation, offline, in Markdown: the index of pages, one page, one section
    /// of it, or the pages about a few words; at most 30 KB at a time (docs/mcp.md).
    Docs(docs::DocsArgs),
    /// Sioul's own spam filter, learned on this computer from your mail: the training
    /// corpus, training, its numbers, and why it judges a message as it does.
    #[command(subcommand)]
    Spam(spam::SpamCommand),
    /// Forged mail, not from who it claims to be: what each account holds, moved into a folder
    /// of its own apart from Junk, its folder chosen or made, moves undone, a message said genuine.
    #[command(subcommand)]
    Forged(forged::ForgedCommand),
    /// Mail topics measured on this computer: the topics your folders, projects and
    /// contacts' categories would propose, and how well a model of them sorts your mail.
    #[command(subcommand)]
    Topics(topics::TopicsCommand),
    /// Your rules: older settings (projects' routes and their tasks, topics' senders, rules an
    /// older Sioul saved) converted into rules of the list, `migrate --dry-run` saying what changes;
    /// rules that do what another one does, listed by `twins --dry-run` and removed by `twins`.
    #[command(subcommand)]
    Rules(rules::RulesCommand),
    /// What Sioul keeps on this device, sealed: its files read and written through the seal.
    #[command(subcommand)]
    Store(store::StoreCommand),
    /// One of Sioul's settings, read or changed as the window does.
    #[command(subcommand)]
    Settings(store::SettingsCommand),
}

/// What every command needs: the configuration, where it lives, and the language.
pub(crate) struct Session {
    pub config: Config,
    pub config_path: PathBuf,
    pub tr: Translator,
}

impl Session {
    /// A sentence with its arguments.
    pub fn say(&self, id: &str, pairs: &[(&str, String)]) -> String {
        let mut args = i18n::args();
        for (key, value) in pairs {
            // A whole number goes as a number, so that "one" and "other" choose by
            // it ("1 message", "2 messages"); one written otherwise ("007") stays as written.
            match value.parse::<i32>() {
                Ok(n) if n.to_string() == *value => args.set(key.to_string(), n),
                _ => args.set(key.to_string(), value.clone()),
            }
        }
        self.tr.text(id, Some(&args))
    }
}

/// Words from elsewhere (mail, invitations, contacts, file names) on one
/// line, as they are shown: a line break or a tab becomes a space, and the
/// other control characters go (a terminal's escape sequences, the marks that
/// turn text right to left), so that they can neither break a line of what is
/// shown, nor pass for it, nor drive the terminal.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' | '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c if hidden(c) => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

/// Words from elsewhere that keep their lines (a task's notes, what a server
/// answered): line breaks and tabs stay, the other control characters go, as
/// in `one_line`.
pub(crate) fn plain_lines(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .map(|c| if matches!(c, '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}') { '\n' } else { c })
        .filter(|&c| c == '\n' || c == '\t' || !hidden(c))
        .collect()
}

/// A control character (escape sequences start with one), or a mark that
/// turns text right to left: never printed.
fn hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The session's language: its variables (LC_ALL, LC_MESSAGES, LANG) when it
/// has them, as in a Linux terminal; else the system's own setting, as
/// Windows' and macOS' terminals may set none (as sioul-app's backend.rs).
fn session_language() -> String {
    let said = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().any(|v| std::env::var(v).is_ok_and(|l| !l.trim().is_empty()));
    if said {
        return i18n::system_language();
    }
    system_locale().unwrap_or_else(i18n::system_language)
}

/// Windows' language for the user ("fr-FR").
#[cfg(windows)]
fn system_locale() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, size: i32) -> i32;
    }
    // LOCALE_NAME_MAX_LENGTH characters, the final zero included.
    let mut name = [0u16; 85];
    // SAFETY: a buffer of `name.len()` UTF-16 characters, as the function asks; it writes no further.
    let written = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    let length = usize::try_from(written).ok().filter(|n| *n > 1 && *n <= name.len())?;
    Some(String::from_utf16_lossy(&name[..length - 1]))
}

/// The first of the languages chosen in macOS's settings ("fr-FR").
#[cfg(target_os = "macos")]
fn system_locale() -> Option<String> {
    // `defaults` prints them as a list: ( "fr-FR", "en-FR" ).
    let out = std::process::Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).split('"').nth(1).map(str::to_string).filter(|l| !l.is_empty())
}

/// Elsewhere the session's variables say it all.
#[cfg(not(any(windows, target_os = "macos")))]
fn system_locale() -> Option<String> {
    None
}

fn main() -> ExitCode {
    // A panic's words cleared: a service's go to the system's log.
    sioul_core::crashlog::hook_panics_said();
    // Let go last: what the program asked of the network is in its log before it ends.
    let _settled = sioul_core::connections::Settled;
    // Before anything else: no crate logs above "info", a security key's PIN never.
    sioul_sync::securitykey::cap_logging();
    // Nor a core file of a crash, which would hold them (SIOUL_CORE_DUMP=1 to debug one).
    if let Err(e) = sioul_core::coredump::no_core_file() {
        eprintln!("sioul: a crash may leave a core file: {e}");
    }
    // What Sioul keeps on this device, sealed (docs/store.md): opened at the
    // first file call that needs it, its key read from the keyring without
    // asking it to open; never made nor moved here (the window does).
    sioul_sync::storekey::open_on_demand("cli");
    // The store's counts (SIOUL_STORE_COUNTS, docs/store.md, "Bench"), the variable read here
    // once: this thread's, and every thread's started from it (`thread_names::spawn_named`).
    sioul_core::sealed::Counts::install(sioul_core::sealed::Counts::of_environment());
    // The configuration and the language first, from the arguments as given:
    // the help itself is written in that language (help.rs).
    let early = help::Early::of(std::env::args_os());
    let config_path = early.config.clone().unwrap_or_else(config::default_path);
    // No file yet: Sioul's defaults. A file that cannot be read is said, not taken for none.
    let config = Config::load(&config_path).unwrap_or_else(|e| {
        if config_path.present() {
            eprintln!("{e}");
        }
        Config::default()
    });
    let language = early.language.clone().or_else(|| config.language.clone()).unwrap_or_else(session_language);
    let tr = Translator::new(&language);
    let matches = help::translated(Cli::command(), &tr).get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    // Read as clap reads them, should the two ever differ.
    let (config_path, config, tr) = if cli.config.as_ref().is_none_or(|c| *c == config_path) && cli.language == early.language {
        (config_path, config, tr)
    } else {
        let config_path = cli.config.clone().unwrap_or_else(config::default_path);
        let config = Config::load(&config_path).unwrap_or_default();
        let language = cli.language.clone().or_else(|| config.language.clone()).unwrap_or_else(session_language);
        (config_path, config, Translator::new(&language))
    };
    // Mail, keys, drafts and caches are kept in folders that are yours alone.
    config::make_private_dirs();
    // What it changes (a task, a contact, a note for an agent) the window shows at once:
    // it watches a stamp per kind (`changes`), this program having no window of its own.
    sioul_core::changes::stamp_for_the_window();
    // The words this program looks for (`words::current`: a server's folder names).
    sioul_core::words::set_current(sioul_core::words::Words::of(&config));
    // Each secret bound to the servers the settings name, once per device, before any
    // command (the agents' server among them) reads one or changes a setting (`bound`).
    if let Err(e) = sioul_sync::bound::migrate_at(&config_path) {
        eprintln!("sioul: {}", e.sentence(&tr, "bound"));
    }
    let session = Session { tr, config, config_path };
    let result = match cli.command {
        Command::Porch { maildir, open, all } => porch_command(&session, &maildir, open, all),
        Command::Done => done_command(&session),
        Command::Card { file } => card_command(&session, &file),
        Command::Projects { store } => projects_command(&session, store),
        Command::Window => window_command(&session),
        Command::MoveLists { notes, records, papers, letters, kept, state, plan, clean } => move_lists_command(&session, sioul_core::storage::Folders { notes, records, papers, letters, kept, state }, plan, clean),
        Command::Budgets { file, maildir } => budgets_command(&session, file, &maildir),
        Command::Movements(args) => money::list(&session, args),
        Command::Movement(command) => money::run(&session, command),
        Command::MoneyMail(args) => money::money_mail(&session, args),
        Command::Receipts(args) => money::receipts(&session, args),
        Command::Books { command } => books::run(&session, command),
        Command::Bookmarks { command } => bookmarks::run(&session, command),
        Command::Invoices { command } => invoices::run(&session, command),
        Command::Letter { command } => letter::run(&session, command),
        Command::Devices { json, knowing, command } => devices::run(&session, json, knowing, command),
        Command::Issues(asked) => issues::run(&session, &asked),
        Command::Extensions { json, command } => extensions::run(&session, json, command),
        Command::Refresh => extensions::refresh(&session, None),
        Command::Connections(asked) => connections::run(&session, &asked),
        Command::Account(command) => accounts::run(&session, command),
        Command::Mail(command) => mail::run(&session, command),
        Command::Dav(command) => dav::run(&session, command),
        Command::Pgp(command) => pgp::run(&session, command),
        Command::Store(command) => store::run(&session, command),
        Command::Settings(command) => store::settings(&session, command),
        Command::Contacts { query } => dav::list_contacts(&session, query.as_deref().unwrap_or("")),
        Command::Contact { name, email, phone } => dav::new_contact(&session, &name, &email, &phone),
        Command::Agenda { days } => dav::list_agenda(&session, days),
        Command::Agendas { json } => agendas::run(&session, json),
        Command::Event { title, start, end, all_day, location, repeat } => {
            let edit = sioul_core::agenda::EventEdit {
                end: end.unwrap_or_else(|| start.clone()),
                title,
                start,
                all_day,
                location: location.unwrap_or_default(),
                repeat: repeat.unwrap_or_default(),
                notes: String::new(),
                ..sioul_core::agenda::EventEdit::default()
            };
            dav::new_event(&session, &edit)
        }
        Command::Block { entry } => block_command(&session, entry.as_deref()),
        Command::Unblock { entry } => unblock_command(&session, &entry),
        Command::Verify { again } => verify_command(&session, again),
        Command::Tasks(command) => tasks::run(&session, command),
        Command::Focus(command) => tasks::focus(&session, command),
        Command::Links { uri, chain, depth, open, json } => tasks::links_command(&session, &uri, chain.then_some(tasks::Chain { depth, open, json })),
        Command::Notes { query, path } => tasks::notes_command(&session, &query.join(" "), path.as_deref()),
        Command::Sync { account } => accounts::sync_command(&session, account.as_deref()),
        Command::Watch => accounts::watch_command(&session),
        Command::Remind { watch: false, .. } => remind::list(&session),
        Command::Remind { watch: true, session: for_session } => remind::watch(&session, for_session),
        Command::Shield { account, read } => shield_command(&session, account.as_deref(), read),
        Command::Mcp => mcp::run(&session),
        Command::Docs(args) => docs::run(&session, args),
        Command::Texts(command) => waysout::texts(&session, command),
        Command::Share(command) => waysout::share(&session, command),
        Command::Spam(command) => spam::run(&session, command),
        Command::Forged(command) => forged::run(&session, command),
        Command::Topics(command) => topics::run(&session, command),
        Command::Rules(command) => rules::run(&session, command),
    };
    result.map_or_else(
        |message| {
            // What went wrong may quote a server's answer, or a title from a mail.
            eprintln!("{}", plain_lines(&message));
            ExitCode::FAILURE
        },
        |()| ExitCode::SUCCESS,
    )
}

/// The configured accounts' mail, or the folders given instead.
fn sources(config: &Config, maildirs: &[PathBuf]) -> Vec<Source> {
    if maildirs.is_empty() {
        return config.mail_sources();
    }
    let ids = config.all_trusted_ids();
    maildirs.iter().map(|m| Source { account: None, address: None, folder: m.clone(), trusted_ids: ids.clone(), priority: Default::default(), shielded: false, words: sioul_core::words::Words::of(config), spam: Some(sioul_core::spam::Filter::of(config)) }).collect()
}

pub(crate) fn load_store(config: &Config) -> Option<ProjectStore> {
    let places = config.places()?;
    // With the mail tied to projects, so their conversations follow.
    let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    ProjectStore::open(&places).map_err(|e| eprintln!("{}", plain_lines(&e))).ok().map(|s| s.with_ties(&ties).with_people(config))
}

fn porch_command(s: &Session, maildirs: &[PathBuf], open: bool, all: bool) -> Result<(), String> {
    let sources = sources(&s.config, maildirs);
    if sources.is_empty() {
        return Err(s.tr.text("error-no-mail", None));
    }
    let store = load_store(&s.config);
    let known = KnownSenders::load(&s.config.known_senders_path());
    let senders = porch::Senders::load(&s.config);
    let state = if all { PorchState::default() } else { PorchState::load(&PorchState::default_path()) };
    let now = sioul_core::zone::now();
    let triaged = porch::gather(&sources, store.as_ref(), &known, &senders, &state, now.timestamp().as_second());
    print_right_now(s, &triaged);
    let windows = s.config.porch_windows();
    let is_open = open || windows.is_empty() || window::current(&windows, &now).is_some();
    if is_open {
        print_open_porch(s, &triaged, store.as_ref());
    } else {
        print_closed_porch(s, &now);
    }
    Ok(())
}

fn shield_command(s: &Session, account: Option<&str>, read: bool) -> Result<(), String> {
    use sioul_core::shield::{self, AiCache, Tone};
    let accounts: Vec<_> = s.config.accounts.iter().filter(|a| a.shield && account.is_none_or(|id| a.id == id)).collect();
    if accounts.is_empty() {
        return Err(s.tr.text("shield-none", None));
    }
    if read {
        let done = sioul_sync::shield_ai::read_new(&s.config).map_err(|e| e.sentence(&s.tr, "Anthropic"))?;
        println!("{}", s.say("shield-read", &[("n", done.read.to_string()), ("left", done.left.to_string())]));
    }
    for account in accounts {
        println!("{}", account.address.as_deref().unwrap_or(&account.id));
        let cache = AiCache::load(&account.id);
        // Newest first, as the Porch reads a public address.
        for card in maildir::read_messages(&account.maildir_path()).iter().rev() {
            let assessment = shield::reading(card, Some(&cache.messages));
            let tone = s.tr.text(&format!("tone-{}", match assessment.tone { Tone::Calm => "calm", Tone::Rude => "rude", Tone::Hostile => "hostile" }), None);
            let (sender, subject) = if assessment.tone == Tone::Hostile {
                let domain = card.from_address.as_deref().and_then(|a| a.rsplit_once('@')).map(|(_, d)| d.to_string()).unwrap_or_default();
                (s.say("hostile-someone-at", &[("domain", domain)]), s.tr.text("hostile-subject", None))
            } else {
                (card.sender().to_string(), sioul_core::subject::shown(&sioul_core::words::Words::of(&s.config), &card.subject).to_string())
            };
            println!("  {tone:<8} {:<16} {} · {}", s.tr.topic(assessment.topic), one_line(&sender), one_line(&subject));
            if !assessment.summary.is_empty() {
                println!("           {}", one_line(&assessment.summary));
            } else if !assessment.words.is_empty() && assessment.tone != Tone::Hostile {
                println!("           {}", one_line(&s.say("shield-words", &[("words", assessment.words.join(", "))])));
            }
        }
    }
    Ok(())
}

fn done_command(s: &Session) -> Result<(), String> {
    let path = PorchState::default_path();
    let mut state = PorchState::load(&path);
    let senders = porch::Senders::load(&s.config);
    let shown = porch::gather(&s.config.mail_sources(), None, &KnownSenders::default(), &senders, &state, Timestamp::now().as_second());
    let newest = PorchState::newest_shown(&shown);
    if newest.is_empty() {
        println!("{}", s.tr.text("done-nothing", None));
        return Ok(());
    }
    state.close(&newest);
    if let Some(copy) = state.save(&path)? {
        println!("{}", sioul_core::filelock::broken_set_aside(&s.tr, &path, &copy));
    }
    println!("{}", s.tr.text("done-closed", None));
    Ok(())
}

/// The one exception to the windows: verified codes, shown whatever the time.
pub(crate) fn print_right_now(s: &Session, triaged: &[Triaged]) {
    let codes: Vec<&Triaged> = triaged.iter().filter(|t| t.lane == Lane::RightNow).collect();
    if codes.is_empty() {
        return;
    }
    println!("{}", s.tr.text("right-now-title", None));
    for t in codes {
        let Some(code) = &t.code else { continue };
        println!("  {}", one_line(&s.tr.right_now(code.kind, t.card.sender(), t.trust, code.code.as_deref(), code.expires_minutes)));
    }
    println!();
}

fn print_closed_porch(s: &Session, now: &Zoned) {
    let next = window::next_opening(&s.config.porch_windows(), now);
    let mut args = sioul_core::i18n::args();
    args.set("when", next.map_or_else(String::new, |z| s.tr.when(&z)));
    println!("{}", s.tr.text("porch-closed", Some(&args)));
    println!("{}", s.tr.text("porch-open-hint", None));
}

fn print_open_porch(s: &Session, triaged: &[Triaged], store: Option<&ProjectStore>) {
    println!("{}\n", plain_lines(&s.tr.summary(&porch::summarise(triaged), store)));
    for project in store.map_or(&[][..], |st| &st.projects[..]) {
        print_lane(s, &project.title, triaged, &[Lane::Project(project.id.clone())], false, store);
    }
    print_lane(s, &s.tr.text("lane-people", None), triaged, &[Lane::People], false, store);
    print_lane(s, &s.tr.text("lane-screener", None), triaged, &[Lane::Screener], true, store);
    print_lane(s, &s.tr.text("lane-filed", None), triaged, &[Lane::Filed], false, store);
    print_lane(s, &s.tr.text("lane-low", None), triaged, &[Lane::Low], false, store);
    // One section for what a filter keeps out, as on the window's Porch.
    print_lane(s, &s.tr.text("lane-junk", None), triaged, &[Lane::Review, Lane::SetAside], true, store);
    print_lane(s, &s.tr.text("lane-forged", None), triaged, &[Lane::Forged], true, store);
}

fn print_lane(s: &Session, title: &str, triaged: &[Triaged], lanes: &[Lane], with_reason: bool, store: Option<&ProjectStore>) {
    let items: Vec<&Triaged> = triaged.iter().filter(|t| lanes.contains(&t.lane)).collect();
    if items.is_empty() {
        return;
    }
    println!("{}", one_line(title));
    let words = sioul_core::words::Words::of(&s.config);
    for t in items {
        // The last reason is the one that chose the lane, or the warning that follows it.
        let reason = match (with_reason, t.reasons.last()) {
            (true, Some(r)) => format!(" ({})", one_line(&s.tr.reason(r, store))),
            _ => String::new(),
        };
        println!("  · {} ({}) · {} · {}{reason}", one_line(t.card.sender()), s.tr.trust(t.trust), one_line(sioul_core::subject::shown(&words, &t.card.subject)), date(s, t.card.date));
    }
    println!();
}

/// One message as the window judges it (the Porch's `porch::gather` and
/// `porch::judge`, the mailbox's `view::mail_item`, an agent's
/// `read_message`): with its account's trusted checks, this installation's
/// own first (`Config::mail_sources`), so that `sioul card` says the verdict
/// the window says (TODO of 12 December 2026, item 2: it read the providers'
/// checks alone, and said "not verified" where the Porch said verified). A
/// file in no account's folder is read with every account's checks, Sioul's
/// own first (`sources`). The ids it was read with come back with it, and
/// the projects it was read with.
pub(crate) fn judged_file(s: &Session, file: &Path) -> Result<(Triaged, Vec<String>, Option<ProjectStore>), String> {
    let gone = || format!("{}: ?", file.display());
    let card = maildir::read_one(file).ok_or_else(gone)?;
    let senders = porch::Senders::load(&s.config);
    if senders.who_of(&card) == sioul_core::reach::Who::Blocked {
        return Err(s.say("ui-blocked", &[("entry", card.from_address.clone().unwrap_or_default())]));
    }
    // The file and the folders resolved alike: one reached through a link
    // (macOS's /var, Windows' \\?\ form) would otherwise be in none of them.
    let resolved = crate::files::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let mut read: Vec<Source> = s
        .config
        .mail_sources()
        .into_iter()
        .map(|mut src| {
            src.folder = crate::files::canonicalize(&src.folder).unwrap_or(src.folder);
            src
        })
        .collect();
    if !read.iter().any(|src| resolved.starts_with(&src.folder)) {
        read = sources(&s.config, &[resolved.parent().map_or_else(PathBuf::new, Path::to_path_buf)]);
    }
    let trusted = read.iter().find(|src| resolved.starts_with(&src.folder)).map(|src| src.trusted_ids.clone()).unwrap_or_default();
    let store = load_store(&s.config);
    let known = KnownSenders::load(&s.config.known_senders_path());
    let judged = porch::judge(std::slice::from_ref(&resolved), &read, store.as_ref(), &known, &senders, Timestamp::now().as_second());
    let t = judged.into_iter().next().ok_or_else(gone)?;
    Ok((t, trusted, store))
}

fn card_command(s: &Session, file: &Path) -> Result<(), String> {
    let (t, ids, store) = judged_file(s, file)?;
    let words = sioul_core::words::Words::of(&s.config);
    // The checks the verdict rests on: Sioul's own when it made them, else the provider's.
    let auth = trust::read_auth_results(&t.card.headers, &ids);
    let spam = trust::read_spam_verdict(&t.card.headers);
    let route: Vec<String> = trust::route_ips(&t.card.headers).iter().map(ToString::to_string).collect();
    println!("From      {} <{}>", one_line(t.card.sender()), one_line(t.card.from_address.as_deref().unwrap_or("?")));
    // The subject shown, and the tags a filter on the way wrote before it (`subject::split`).
    let (tags, subject) = sioul_core::subject::split(&words, &t.card.subject);
    println!("Subject   {}", one_line(subject));
    if !tags.is_empty() {
        println!("Tagged    {}", one_line(tags));
    }
    println!("Date      {}", date(s, t.card.date));
    println!("Trust     {}", s.tr.trust(t.trust));
    println!("Lane      {:?}", t.lane);
    for reason in &t.reasons {
        println!("          · {}", one_line(&s.tr.reason(reason, store.as_ref())));
    }
    println!("Checks    {auth:?}");
    println!("Spam      {spam:?}");
    println!("Route     {}", route.join(" ← "));
    if let Some(code) = &t.code {
        println!("Code      {code:?}");
    }
    if let Some(reading) = sioul_core::reading::read(file) {
        for a in &reading.attachments {
            println!("Attached  {} ({}, {} bytes)", one_line(&a.name), one_line(&a.mime), a.size);
        }
        for part in &reading.parts {
            let line = format!("{part:?}").replace('\n', " ⏎ ");
            println!("Part      {}", line.chars().take(110).collect::<String>());
        }
    }
    Ok(())
}

/// The move of Sioul's lists on folders given (`sioul_core::storage::move_now`), no sharing held.
fn move_lists_command(s: &Session, folders: sioul_core::storage::Folders, plan: bool, clean: bool) -> Result<(), String> {
    use sioul_core::storage;
    let absolute = |p: PathBuf| std::path::absolute(&p).map_err(|e| format!("{}: {e}", p.display()));
    let folders = storage::Folders { notes: absolute(folders.notes)?, records: absolute(folders.records)?, papers: absolute(folders.papers)?, letters: absolute(folders.letters)?, kept: absolute(folders.kept)?, state: absolute(folders.state)? };
    // One sentence naming what it is about (`$what`), as the window says it.
    let said = |fault: storage::Fault| {
        let mut args = i18n::args();
        args.set("what", fault.what.clone());
        s.tr.text(&format!("storage-{}", fault.code), Some(&args))
    };
    // A trial on copies only (review S20): no folder given is, holds or sits inside this
    // device's own configuration, data or state folder, nor its notes, papers or letters folder.
    let own: Vec<(&'static str, PathBuf)> = [("configuration", config::config_dir()), ("data", config::data_dir()), ("state", config::state_dir()), ("notes", s.config.notes_root_path().unwrap_or_default()), ("papers", s.config.papers_folder()), ("letters", s.config.letters_folder())].into_iter().collect();
    if let Some((flag, what)) = storage::clash(&folders, &own) {
        let mut args = sioul_core::i18n::args();
        args.set("flag", format!("--{flag}"));
        args.set("own", what);
        return Err(s.tr.text("storage-trial-own", Some(&args)));
    }
    if plan {
        storage::check_folders(&folders).map_err(said)?;
        let survey = storage::survey(&folders).map_err(said)?;
        for entry in &survey.entries {
            println!("{}  →  {}", one_line(&entry.from), one_line(&entry.to));
        }
        for file in &survey.left {
            println!("left in the notes folder, no list naming it: {}", one_line(file));
        }
        return Ok(());
    }
    let now = jiff::Timestamp::now().as_second();
    if storage::Storage::read(&folders.state).is_moved() {
        println!("{}", s.tr.text("storage-moved-already", None));
    } else {
        let moved = storage::move_now(&folders, now, || Ok::<(), String>(())).map_err(said)?;
        println!("lists {} · papers {} · letters {} · bytes {} · paths named anew {}", moved.lists, moved.papers, moved.letters, moved.bytes, moved.named);
        for to in &moved.alone {
            println!("kept, its source no longer in the notes folder: {}", one_line(to));
        }
        for to in &moved.earlier {
            println!("left by an earlier try in folders chosen otherwise since: {}", one_line(to));
        }
    }
    if clean {
        let cleaned = storage::clean(&folders.state, now)?;
        println!("taken out of the notes folder: {}", cleaned.removed);
        for file in &cleaned.changed {
            println!("kept, changed since its copy: {}", one_line(file));
        }
        // Kept for another reason, each with its code (a link on its way, its copy missing or
        // different, the same file, the system refusing): the trial says why.
        for (file, why) in &cleaned.kept {
            println!("kept ({why}): {}", one_line(file));
        }
    }
    Ok(())
}

/// A project's line in `sioul projects`: its id, its title, and where it
/// stands unless open (`Project::state`: an archived one said so, a word no
/// Sioul knows as closed).
fn project_line(project: &sioul_core::projects::Project) -> String {
    let status = Some(project.state()).filter(|st| *st != sioul_core::projects::State::Open).map_or(String::new(), |st| format!(" [{}]", st.id()));
    format!("{} · {}{status}", one_line(&project.id), one_line(&project.title))
}

fn projects_command(s: &Session, store: Option<PathBuf>) -> Result<(), String> {
    let store = match store {
        Some(root) => ProjectStore::load(&root)?,
        None => ProjectStore::open(&s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?)?,
    };
    let missing = store.missing_files();
    for project in &store.projects {
        println!("{}", project_line(project));
        for file in &project.files {
            let gone = missing.iter().any(|(id, f)| id == &project.id && f == file);
            println!("    {}{}", one_line(file), if gone { "  (?)" } else { "" });
        }
    }
    Ok(())
}

fn window_command(s: &Session) -> Result<(), String> {
    let windows = s.config.porch_windows();
    if windows.is_empty() {
        return Err(s.tr.text("error-no-windows", None));
    }
    let now = sioul_core::zone::now();
    let mut args = sioul_core::i18n::args();
    let id = match window::current(&windows, &now) {
        Some((_, closing)) => {
            args.set("time", closing.strftime("%H:%M").to_string());
            "window-open-until"
        }
        None => {
            let next = window::next_opening(&windows, &now).ok_or_else(|| s.tr.text("window-none", None))?;
            args.set("when", s.tr.when(&next));
            "window-next"
        }
    };
    println!("{}", s.tr.text(id, Some(&args)));
    Ok(())
}

fn budgets_command(s: &Session, file: Option<PathBuf>, maildirs: &[PathBuf]) -> Result<(), String> {
    let path = file
        .or_else(|| s.config.records_root().map(|root| root.join(budget::LEDGER)))
        .ok_or_else(|| s.tr.text("error-no-ledger", None))?;
    let ledger = Ledger::load_file(&path)?;
    let today = sioul_core::zone::now().date();
    let words = sioul_core::words::Words::of(&s.config);
    // Each money movement counted once: the bank accounts' lines read from the
    // exports beside the file, joined to what was planned and announced
    // (`movements::books`); each account from one income to the next, each
    // budget in words, what is coming (docs/accounting.md, "The budgets page").
    let books = path.parent().map(|root| sioul_core::movements::books(root, &words, today));
    let empty = sioul_core::bank::Bank::default();
    let (counted, bank, movements, own) = match &books {
        // Another file than its folder's own: its own lines and presets, nothing of the folder's.
        Some(books) if books.ledger.budgets.len() == ledger.budgets.len() && books.ledger.lines.len() == ledger.lines.len() => (&books.counted, &books.bank, books.movements.as_slice(), Some(books.as_ref())),
        _ => (&ledger, &empty, &[][..], None),
    };
    let store = path.parent().and_then(|root| sioul_core::movements::Store::load(root).ok()).unwrap_or_default();
    let page = view::MoneyPage { ledger: counted, bank, movements, mail: &[], shown: sioul_core::areas::Area::ALL, own: false, books: own, imports: &store.imports };
    let mut shown = view::budgets_page(&page, &s.tr, today);
    // A budget that declares: its line from the books, as `sioul receipts` says it.
    if let Some(money) = own {
        let folder = sioul_core::invoice::folder();
        let settings = sioul_core::books::Settings::of(&s.config.invoice, Some(&money.ledger));
        let invoices = sioul_core::invoice::all_in(&folder);
        let lives = sioul_core::invoice::lives::Lives::load(&folder);
        let declared = sioul_core::books::declared_days(&lives);
        let input = sioul_core::books::Input { settings: &settings, invoices: &invoices, booked: &lives.booked, declared: &declared, money: Some(money), budget: None };
        if let Some(line) = sioul_core::books::declarations::overview_line(&input, today, &s.tr) {
            shown.say_declared(&line);
        }
    }
    for line in view::budgets_lines(&shown) {
        let indent = line.len() - line.trim_start().len();
        println!("{}{}", &line[..indent], one_line(line.trim_start()));
    }
    print_mail_lines(s, counted, maildirs);
    Ok(())
}

/// The budgets' mail rules, the rules' list's that propose included; a list
/// that cannot be read leaves the file's alone, and is said.
pub(crate) fn mail_rules(ledger: &Ledger) -> Vec<budget::MailRule> {
    let (rules, unread) = budget::mail_rules_at(ledger, &sioul_core::wiring::store::path());
    if let Some(e) = unread {
        eprintln!("sioul: the rules' list cannot be read, so its rules propose no budget line: {e}");
    }
    rules
}

/// Mail about money, from every account (or the folders given), and what becomes of it.
fn print_mail_lines(s: &Session, ledger: &Ledger, maildirs: &[PathBuf]) {
    let store = load_store(&s.config);
    let known = KnownSenders::load(&s.config.known_senders_path());
    let senders = porch::Senders::load(&s.config);
    let now = sioul_core::zone::now();
    // Every message, the ones the Porch was closed on included: payments are not news.
    let items = porch::gather(&sources(&s.config, maildirs), store.as_ref(), &known, &senders, &PorchState::default(), now.timestamp().as_second());
    let ignored = MoneyState::load(&MoneyState::default_path()).ignored;
    let lines = budget::mail_lines(ledger, &mail_rules(ledger), &items, &ignored, &sioul_core::words::Words::of(&s.config));
    let shown = view::budgets(ledger, &lines, &s.tr, now.date());
    if shown.mail.is_empty() {
        return;
    }
    println!("\n{}", shown.mail_title);
    for row in &shown.mail {
        let budget = row.budget.as_deref().map_or("?", |b| ledger.budget_title(b));
        let amount = if row.amount.is_empty() { "—" } else { row.amount.as_str() };
        println!("  {} · {} · {} · {amount} · {}", row.date, row.kind_label, one_line(&row.party), one_line(budget));
        let doubtful = row.doubtful && row.state == "proposed";
        for note in [row.note.clone(), if doubtful { s.tr.text("note-doubtful", None) } else { String::new() }] {
            if !note.is_empty() {
                println!("      {}", one_line(&note));
            }
        }
    }
}

fn block_command(s: &Session, entry: Option<&str>) -> Result<(), String> {
    let path = s.config.blocked_senders_path();
    let Some(entry) = entry else {
        // Addresses and patterns, then numbers and cards, as their lines write them.
        let list = SenderList::load(&path);
        let entries: Vec<String> = list.entries().into_iter().chain(list.numbers().iter().map(|n| format!("{}{n}", porch::TEL))).chain(list.cards().iter().map(|c| format!("{}{c}", porch::CONTACT))).collect();
        if entries.is_empty() {
            println!("{}", s.tr.text("blocked-none", None));
        }
        for e in entries {
            println!("{}", one_line(&e));
        }
        return Ok(());
    };
    porch::set_standing(&s.config, entry, porch::Standing::Blocked)?;
    println!("{}", s.say("ui-blocked", &[("entry", entry.trim().to_ascii_lowercase())]));
    Ok(())
}

fn verify_command(s: &Session, again: bool) -> Result<(), String> {
    for source in s.config.mail_sources() {
        let written = sioul_sync::verify::verify_folder(&source.folder, again);
        // The window's index reads them again, with their checks (`mailcache::forget`).
        if let Some(account) = source.account.as_deref() {
            let uniques: Vec<String> = written.iter().filter_map(|p| p.file_name()).map(|n| sioul_core::maildir::unique_part(&n.to_string_lossy()).to_string()).collect();
            sioul_core::mailcache::forget(account, "", &uniques);
        }
        let mut args = s.tr.counted(written.len());
        args.set("account", source.account.unwrap_or_default());
        println!("{}", s.tr.text("verify-done", Some(&args)));
    }
    Ok(())
}

fn unblock_command(s: &Session, entry: &str) -> Result<(), String> {
    // Out of the blocked list; neutral when a category or a domain would still block it.
    porch::unblock(&s.config, entry)?;
    println!("{}", s.say("ui-unblocked", &[("entry", entry.trim().to_ascii_lowercase())]));
    Ok(())
}

pub(crate) fn date(s: &Session, seconds: Option<i64>) -> String {
    seconds
        .and_then(|sec| Timestamp::from_second(sec).ok())
        .map_or_else(|| s.tr.text("no-date", None), |t| s.tr.date(&t.to_zoned(sioul_core::zone::current()), true))
}

/// `sioul card` and the window say one verdict for one message (TODO of 12
/// December 2026, item 2): the CLI read the providers' checks alone, never
/// this installation's own stamp, and said "not verified" where the Porch
/// said verified. Invented messages, in folders of their own.
#[cfg(test)]
mod card_tests {
    use super::*;
    use sioul_core::trust::Trust;

    /// A message whose only checks are this installation's own (a host that
    /// writes none of its own), written into `folder`'s `cur`.
    fn stamped(folder: &Path, name: &str, from: &str, results: &str) -> PathBuf {
        let own = config::sioul_authserv_id();
        let date = jiff::Timestamp::now().strftime("%a, %d %b %Y %H:%M:%S +0000").to_string();
        let raw = format!("Authentication-Results: {own};\r\n\t{results}\r\nMessage-ID: <{name}@example.org>\r\nFrom: Example Bank <{from}>\r\nTo: Sam <sam@home.example.org>\r\nSubject: Your statement is ready\r\nDate: {date}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nYour monthly statement is ready.\r\n");
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(folder.join(sub)).unwrap();
        }
        let file = folder.join("cur").join(format!("1777000000.U1-{name}.stand{}2,", maildir::INFO));
        std::fs::write(&file, raw).unwrap();
        file
    }

    /// The window's verdicts on `file`: the Porch's (`porch::gather`) and the mailbox's (`view::mail_item`).
    fn window(config: &Config, file: &Path) -> (Trust, String) {
        let sources = config.mail_sources();
        let senders = porch::Senders::load(config);
        let all = porch::gather(&sources, None, &KnownSenders::default(), &senders, &PorchState::default(), Timestamp::now().as_second());
        let wanted = crate::files::canonicalize(file).unwrap();
        let porch = all.iter().find(|t| t.card.path.as_deref().and_then(|p| crate::files::canonicalize(p).ok()).as_deref() == Some(wanted.as_path())).map(|t| t.trust).expect("on the Porch");
        let account = config.account_of(file).expect("in its account");
        let trusted = sources.iter().find(|s| s.account.as_deref() == Some(account.id.as_str())).map(|s| s.trusted_ids.clone()).unwrap();
        let card = maildir::read_one(file).unwrap();
        let item = view::mail_item(&card, sioul_core::folders::Role::Inbox, false, "", &trusted, &config.own_domains(), &sioul_core::words::Words::of(config), &Translator::new("en"));
        (porch, item.trust_level.to_string())
    }

    #[test]
    fn the_command_line_and_the_window_say_one_verdict() {
        // The installation's own id lives in the shared state folder, which the agents' tests
        // make again: held apart from them, the id read here is the one the message was stamped with.
        let _home = crate::mcp::tests::home_lock();
        // The agents' home made first: its making points the four XDG folders at its own, which,
        // done by a test beside this one between the stamp and the window's read, gave the window
        // another installation id (it said "unverified").
        crate::mcp::tests::home();
        let id = format!("card-{}", std::process::id());
        let root = std::env::temp_dir().join(format!("sioul-{id}"));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("mail");
        let text = format!("language = \"en\"\n[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"sam@home.example.org\"\nhost = \"imap.home.example.org\"\nmaildir = '{}'\ntrusted_authserv_ids = [\"mx.provider.example\"]\n", folder.display());
        let config: Config = toml::from_str(&text).unwrap();
        let s = Session { config: config.clone(), config_path: PathBuf::new(), tr: Translator::new("en") };
        let verified = stamped(&folder, "good", "alerts@bank.example", "dkim=pass header.d=bank.example header.s=s1;\r\n\tspf=pass smtp.mailfrom=bank.example;\r\n\tdmarc=pass header.from=bank.example");
        let forged = stamped(&folder, "fake", "alerts@bank.example", "dkim=none;\r\n\tspf=fail smtp.mailfrom=sender.example;\r\n\tdmarc=fail header.from=bank.example policy.dmarc=reject");
        for (file, trust, level) in [(&verified, Trust::Verified, "verified"), (&forged, Trust::Forged, "forged")] {
            let (cli, ids, _) = judged_file(&s, file).unwrap();
            // This installation's own checks first, by their form: the id itself is made again
            // when a test running beside this one clears the shared state folder.
            assert!(ids.first().is_some_and(|id| id.starts_with("sioul-") && id.ends_with(".invalid")), "this installation's own checks first: {ids:?}");
            assert_eq!(cli.trust, trust, "the command line: {:?}", cli.reasons);
            assert_eq!(window(&config, file), (trust, level.to_string()), "the window");
        }
        // A copy in no account's folder: every account's checks, Sioul's own first, as the money history reads them.
        let outside = root.join("given");
        let copy = stamped(&outside, "copy", "alerts@bank.example", "dkim=pass header.d=bank.example header.s=s1;\r\n\tdmarc=pass header.from=bank.example");
        let (cli, ids, _) = judged_file(&s, &copy).unwrap();
        assert_eq!((cli.trust, ids), (Trust::Verified, config.all_trusted_ids()));
        assert_eq!(config.all_trusted_ids(), [config::sioul_authserv_id(), "mx.provider.example".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod terminal_tests {
    use super::*;

    #[test]
    fn what_is_printed_cannot_drive_the_terminal() {
        // A subject with a title change, a clipboard write (OSC 52) and a right-to-left mark.
        let subject = "Invoice\u{1b}]0;pwned\u{7}\u{1b}]52;c;Y2F0\u{7} \u{202e}fdp.exe\r\nBcc: x";
        let line = one_line(subject);
        assert!(!line.contains(['\u{1b}', '\u{7}', '\u{202e}', '\r', '\n']), "{line:?}");
        let lines = plain_lines("First line\r\nsecond\u{1b}[2J\rthird\ttab");
        assert_eq!(lines, "First line\nsecond[2J\nthird\ttab");
    }

    /// `sioul projects` says where each project stands, by its state.
    #[test]
    fn a_project_s_line_says_where_it_stands() {
        use sioul_core::projects::Project;
        let project = |status: Option<&str>, archived: bool| Project { id: "garden".into(), title: "Garden".into(), status: status.map(str::to_string), archived, ..Project::default() };
        assert_eq!(project_line(&project(None, false)), "garden · Garden");
        assert_eq!(project_line(&project(Some("waiting"), false)), "garden · Garden [waiting]");
        assert_eq!(project_line(&project(Some("closed"), true)), "garden · Garden [archived]");
        assert_eq!(project_line(&project(Some("closed"), false)), "garden · Garden [closed]");
        // A state this Sioul does not know reads as open (the owner's word of 28 December 2026).
        assert_eq!(project_line(&project(Some("someday"), false)), "garden · Garden");
    }

    #[test]
    fn numbers_choose_the_plural() {
        let s = Session { config: Config::default(), config_path: PathBuf::new(), tr: Translator::new("en") };
        let one = s.say("shield-read", &[("n", "1".to_string()), ("left", "0".to_string())]);
        assert!(one.contains("1 message;"), "{one}");
        let many = s.say("shield-read", &[("n", "2".to_string()), ("left", "0".to_string())]);
        assert!(many.contains("2 messages;"), "{many}");
    }
}

/// The guard of the tests' folders holds in this crate's test programs too
/// (sioul-core's feature `stand-in-guard`, `config::stand_in_guard`; review
/// of rules-crud, A): run in folders not made for tests, a test that asks for
/// Sioul's folders stops before it is given one, and nothing is written.
#[cfg(test)]
mod guard_tests {
    /// Run alone by the test below, in folders not made for tests: never on its own.
    #[test]
    #[ignore = "run by a_test_without_stand_ins_stops_before_any_folder, in folders of its own"]
    fn asks_for_a_folder() {
        let state = sioul_core::config::state_dir();
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("written"), "a test wrote here").unwrap();
    }

    #[test]
    fn a_test_without_stand_ins_stops_before_any_folder() {
        let root = std::env::temp_dir().join(format!("sioul-guard-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args(["--ignored", "--exact", "guard_tests::asks_for_a_folder"]);
        for (variable, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            command.env(variable, root.join(folder));
        }
        let ran = command.output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert!(!ran.status.success() && said.contains("1 failed"), "{said}");
        assert!(said.contains("run it with folders of its own"), "the guard's words: {said}");
        let left: Vec<_> = ["config", "data", "state", "cache"].iter().flat_map(|f| std::fs::read_dir(root.join(f)).unwrap()).collect();
        assert!(left.is_empty(), "nothing written: {left:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
