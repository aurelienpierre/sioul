// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's core: what Sioul knows and decides, the same for every interface.
//!
//! Everything the interface shows is decided here, so that the command line,
//! the Qt interface and AI agents all see the same Porch. The interface holds
//! no logic of its own (docs/architecture.md). The core reads and writes plain
//! files (Maildir, vdir, TOML, Markdown) and never uses the network: talking
//! to servers is the work of `sioul-sync`.
//!
//! Sioul has five crates, all in the repository's `crates/` folder:
//!
//! - **sioul-core**, this one: the library at the centre.
//! - **[sioul-sync](../sioul_sync/index.html)**: what talks to the world: mail
//!   servers, calendars and contacts, the keyring, sharing between devices.
//! - **[sioul](../sioul/index.html)** (`crates/sioul-cli`): the command line,
//!   and `sioul mcp`, the server for AI agents.
//! - **[sioul-app](../sioul_app/index.html)**: the window's Rust side, under
//!   its QML pages.
//! - **[sioul-learn](../sioul_learn/index.html)**: the spam filter's training,
//!   on computers only (docs/spam-filter.md).
//!
//! # Where to start reading
//!
//! - **How new mail is judged**: [`porch::triage`] takes a [`card::Card`],
//!   what is known of one message before it is opened, and gives it a lane and
//!   the reasons for it ([`porch::Triaged`]).
//! - **What the window shows**: [`view`] and [`taskview`]. Their functions
//!   return plain data, every sentence already in your language; the window
//!   receives it as JSON and only lays it out. [`view::porch`] makes the Porch.
//! - **Tasks and the plan**: [`tasks`] reads and writes the task files;
//!   [`plan::plan`] works out the plan from them each time it is asked.
//! - **Words**: every sentence goes through [`i18n::Translator`], from the
//!   Fluent files in `crates/sioul-core/locales/` (docs/i18n.md).
//! - **Settings**: [`config::Config`], the configuration file.
//!
//! Names such as docs/porch.md are the design notes in the repository's
//! `docs/` folder. The website shows them too, under the same name:
//! <https://sioul.aurelienpierre.com/dev/porch.html>.
//!
//! # Modules, by theme
//!
//! Each module is one file of `crates/sioul-core/src/`: [`porch`] is
//! `porch.rs`.
//!
//! ## What the window shows
//!
//! - [`view`]: the Porch, mail, budgets, accounts, the agenda and contacts, as plain data.
//! - [`taskview`]: the task pages in words: the next step and why, the board, the list, the timeline.
//! - [`dayview`]: the day, seen: today's events and the plan's steps laid into your hours.
//!
//! ## The Porch: new mail, checked and sorted
//!
//! - [`porch`]: where new mail waits, checked and sorted into lanes, until you look.
//! - [`card`]: what the Porch knows about one message before you open it.
//! - [`state`]: what the Porch remembers between windows: where you closed it.
//! - [`trust`]: who really sent a message, from what the servers recorded.
//! - [`lookalike`]: senders who borrow a name.
//! - [`codes`]: one-time codes, password resets, sign-in links and addresses to confirm.
//! - [`payments`]: mail about money: a payment made or received, a bill, an order, a refund.
//! - [`shield`]: the shield of a public address: its mail read first, its tone and topic.
//! - [`rules`]: the vocabulary of sorting: what a rule may propose.
//! - [`text`]: text helpers shared by the detectors.
//! - [`words`]: the words the detectors look for: shipped packs by language and country, and your changes.
//! - [`reach`]: who reaches you, on which channel, and the clock that says what time it is, ahead.
//! - [`attention`]: what reaches you, and when: one matrix of who and what by time, its pipeline, its words.
//! - [`behaviours`]: the matrix read as a few choices for Settings ▸ What reaches you: a behaviour per circle, Sioul's own notices in four groups.
//! - [`exceptions`]: what reaches you read as the usual rule and its exceptions: every store read as differences from the start, said in sentences, written back in the same shapes; which line decides.
//! - [`mailnote`]: new mail as a notification, at the times it may come.
//! - [`letters`]: paper letters: a scan read by OCR, understood, and shown as a card.
//! - [`letter`]: written letters: a Markdown source with a YAML header, laid out by country and rendered as a PDF.
//! - [`voicemail`]: voicemail that the phone operator sends by mail.
//! - [`spam`]: Sioul's own spam filter, as every device runs it (docs/spam-filter.md); its training
//!   is in [sioul-learn](../sioul_learn/index.html).
//!
//! ## Mail: on disk, read and written
//!
//! - [`maildir`]: messages on disk: a Maildir, or a plain folder of `.eml` files.
//! - [`headers`]: the raw header block, unfolded.
//! - [`mailcache`]: what each message of a folder says, read once, ever: one small index per folder.
//! - [`mailindex`]: messages by their Message-ID, to follow `mid:` links.
//! - [`mailfind`]: a message found by its address, here, else on its servers.
//! - [`mailsearch`]: searching the mail by conditions, here and on the servers.
//! - [`folders`]: mail folders: what each is for, its name as you read it, where it is kept.
//! - [`threads`]: conversations, tied by Message-ID, never by subject alone.
//! - [`topics`]: mail topics, one quiet word per message at most: the sender's words, the first topics from folders, projects and contacts' categories, the folded table every device judges with (docs/topics.md).
//! - [`reading`]: a message laid out for reading: its text, what it quotes, what it forwards.
//! - [`compose`]: writing: Markdown in, mail out.
//! - [`mailto`]: `mailto:` addresses: the message a link asks to write.
//! - [`handed`]: files, text and `mailto:` links other applications hand Sioul: each a draft.
//! - [`pgp`]: OpenPGP for mail, with Sequoia.
//! - [`securitykey`]: your OpenPGP keys on a security key (a YubiKey): signing and opening there, its certificate checked.
//! - [`unsubscribe`]: leaving a mailing list in one click: when it may be done.
//!
//! ## Tasks, projects, notes and links
//!
//! - [`tasks`]: to-dos (VTODO) in CalDAV task lists, one per file, and what ties them to the rest.
//! - [`plan`]: the plan: what can start, the one next step, when each task could happen.
//! - [`capture`]: quick capture: one line typed, a task made.
//! - [`blocks`]: time blocks: a task pinned to a time, as an event in a calendar.
//! - [`demands`]: what a task or an event asks of you, and what it gives back.
//! - [`capacity`]: what a day can hold, learned from your own days.
//! - [`routines`]: routines: timed steps played one at a time.
//! - [`stopped`]: where you stopped: one line kept when something interrupts you.
//! - [`today`]: today's own choices: how the day is, the steps put off for today.
//! - [`projects`]: projects, every matter you follow, and the file in your notes folder that names them.
//! - [`projectview`]: a project on one page: everything dated in it.
//! - [`github`]: GitHub's issues and pull requests that are yours, as tasks.
//! - [`connections`]: the connection log: what left this device, for whom, and how it went.
//! - [`notes`]: a folder of Markdown files, read the way Obsidian reads a vault.
//! - [`description`]: the notes of a task or an event, Markdown drawn safely: no HTML, no picture, links for the browser.
//! - [`pairs`]: an appointment and the task that prepares it, tied both ways; the steps waiting for a date when it is gone.
//! - [`composed`]: composed tasks changed: a task made a step, a step a task, an item a step, a bigger task closing with its last step.
//! - [`checklist`]: checklists in the notes of a task or an event: GitHub task lists, ticked one character at a time.
//! - [`links`]: links between everything: mail, tasks, events, contacts, notes, budget lines.
//! - [`ties`]: every tie Sioul knows, read from both ends, in memory; never written anywhere.
//! - [`chain`]: the chain of ties from one thing: the strongest chains, collections stopped and counted.
//! - [`adding`]: Add…, on every card: what a new thing is made from, by the kind of the thing open.
//!
//! ## Time and money
//!
//! - [`timelog`]: time spent on tasks, and the focus session running now.
//! - [`ids`]: the ids given to money lines, splits, presets and sessions when they are made, by which your devices merge them.
//! - [`timereport`]: time spent, as the Time page and a project's page show it.
//! - [`invoice`]: invoices for work done for someone, from a project's billable time.
//! - [`budget`]: budgets, reserves, and the lines between them.
//! - [`accounts`]: bank accounts, and the budgets each movement goes to.
//! - [`bank`]: the money watch: the bank's exports held against the recurring payments.
//! - [`books`]: the receipts book from the invoices' payments, the declarations of turnover, the VAT summary, the thresholds watched, the DES.
//! - [`movements`]: money movements: each sum in or out once, with every source that tells of it.
//! - [`matching`]: telling that two things tell of one payment: keys, a score, one to one.
//! - [`einvoice`]: Factur-X and UBL invoices, which carry their own data.
//! - [`due`]: what money is due or expected soon, for the Porch.
//! - [`ahead`]: each bank account from one income to the next: whether it holds, what is left, its lowest point.
//! - [`moneyview`]: the budgets page in words: each budget, what is coming, week by week.
//! - [`money`]: exact amounts, and the amounts written in mail.
//! - [`contracts`]: contracts and subscriptions: when each renews, how to stop it.
//! - [`papers`]: the papers wallet: the papers asked again and again, and when each ends.
//! - [`pdfform`]: PDF forms: their fields read and filled, a signature placed, the copy flattened.
//! - [`signature`]: a person's signature as a picture, drawn or taken from a scan.
//!
//! ## Hours, pauses and reminders
//!
//! - [`areas`]: what things are for (work, your admin, leisure), and which time is for what.
//! - [`areafilter`]: a page's filter by area (Mail's All addresses): ticked as the hours say, or as you ticked until they change.
//! - [`device_said`]: what you said of each of your devices: the name you give it, what it is for.
//! - [`window`]: working hours: the days and hours work can reach you.
//! - [`quiet`]: the time now (work, admin, a meal, sleep, leisure), and what comes then.
//! - [`needs`]: the day's needs, set first: meals, naps and night sleep.
//! - [`pause`]: the two pauses: Free time, and Paused.
//! - [`everywhere`]: do-not-disturb on every device.
//! - [`busy`]: the stretches you are marked busy: your own events marked busy, a task marked busy while its timer runs.
//! - [`reminders`]: reminders before dates: one quiet notification for each.
//! - [`reviews`]: how each day went, as you said it.
//! - [`sounds`]: sounds to rest by or to focus with, all made here.
//!
//! ## Health
//!
//! - [`health`]: prescriptions, medicines and when to take them, pauses to move, a limit on chats.
//! - [`doses`]: each dose that fell due, as a record your devices share.
//!
//! ## Contacts and calendars
//!
//! - [`contacts`]: contacts, one vCard per person.
//! - [`addressbooks`]: address books, as the Contacts page manages them: whose each is, what it allows, made, merged, removed.
//! - [`contactfilter`]: the Contacts page's filters, combined: by book, by group, has or lacks, the name.
//! - [`contactbatch`]: many contacts at once: planned, kept, run through the doors, undone as a whole.
//! - [`contactimport`]: contacts from a vCard or a CSV file, matched with those already here and completed.
//! - [`csv`]: CSV files as spreadsheets write them: the separator and the encoding found, quoted cells.
//! - [`titles`]: titles at the start of a name (Mr, Mme…), as data.
//! - [`agenda`]: calendars: events from iCalendar files, repeating ones expanded.
//! - [`agendas`]: several agendas: whose each one is, when it reaches you, what you may do with it, which warn of overlaps.
//! - [`agendamoves`]: a calendar or a task list emptied before it goes: what it holds, where its items may move, the copy a removal sets aside, put back.
//! - [`agentwrites`]: what an AI agent changed, said in the window with Undo.
//! - [`agentmail`]: what an AI agent asked of mail, done by the window as the person's own acts, with Undo.
//! - [`appointments`]: a task made an appointment, an appointment made a task, as the person says.
//! - [`vdir`]: address books and calendars on disk: one folder per collection, one file per item.
//! - [`refused`]: what did not reach its server, item by item: one log for every synced type, its causes and its ways out.
//! - [`lines`]: content lines, the text format that vCard and iCalendar share.
//! - [`phones`]: phone numbers, compared rather than rewritten.
//! - [`places`]: where postal addresses are, to show contacts on a map.
//! - [`duplicates`]: duplicates in the address books, found and cleaned when you ask.
//! - [`overlaps`]: two events at once.
//! - [`capabilities`]: what each kind of server keeps of a task or a contact.
//! - [`extensions`]: programs apart from Sioul that bring an agenda from a service it does not speak: their signed list, their replies, this device's record of them.
//!
//! ## On a phone
//!
//! - [`calls`]: calls screened on a phone.
//! - [`screening`]: the call screening, apart: numbers nobody knows, ARCEP's numbers for machines.
//! - [`appnotes`]: other apps' notifications on a phone: shown now, or held until their time.
//! - [`texts`]: the phone's texts, read on your computers, and texts written there that the phone sends.
//! - [`mms`]: multimedia messages sent from a computer: written as Android sends them, measured, and the carrier's answer.
//!
//! ## Settings, words and files
//!
//! - [`config`]: the configuration file: accounts, working hours, the notes folder.
//! - [`settings`]: settings, shown where they apply, and written into the configuration.
//! - [`i18n`]: every sentence Sioul shows, in your language.
//! - [`sites`]: sites kept open in Sioul (a bank's secure mailbox, a chat), and what they notified.
//! - [`presets`]: sites people commonly keep, offered when adding one.
//! - [`ways`]: how long the person's own ways take, between two places.
//! - [`weather`]: the weather at a place you chose, for the status line.
//! - [`air`]: the air there, hour by hour (the index, pollens, desert dust), and one line for effort outdoors when something is high.
//! - [`filelock`]: one writer at a time on a file that two parts of Sioul change.

/// Every line on the error output cleared of what could be the person's (`sioul_core::logline`).
macro_rules! eprintln {
    () => { $crate::logline::said(::std::format_args!("")) };
    ($($words:tt)*) => { $crate::logline::said(::std::format_args!($($words)*)) };
}

pub mod accounts;
pub mod adding;
pub mod amount;
pub mod agenda;
pub mod agendas;
pub mod agendaview;
pub mod anyof;
pub mod agendamoves;
pub mod anchors;
#[cfg(test)]
mod test_marks_tests;
// Every network client of the programs made in a door, or named with why (tests/network-doors.txt).
#[cfg(test)]
mod network_doors_tests;
// The programs' sources as the guards that scan them read them (agenda's, the network's doors).
#[cfg(test)]
#[path = "source_scan_tests.rs"]
pub(crate) mod source_scan;
pub mod agents;
// Locks for this crate's tests alone, one per file of the stand-in home they share (TODO 15az).
#[cfg(test)]
#[path = "test_locks_tests.rs"]
pub(crate) mod test_locks;
pub mod agentmail;
pub mod agentwrites;
// The air at the weather's place, for effort outdoors (docs/weather.md).
pub mod air;
pub mod appointments;
pub mod appnotes;
pub mod areafilter;
pub mod areas;
pub mod availability;
// Tasks in the background: on your mind while your hands are on another (docs/tasks.md, "In the background").
pub mod background;
pub mod attention;
pub mod behaviours;
/// The usual bag of a rotation: the things that go along at every handover.
pub mod bag;
pub mod bank;
pub mod bins;
pub mod brands;
pub mod barcodes;
pub mod boxes;
pub mod busy;
pub mod blocks;
pub mod books;
pub mod budget;
pub mod build;
pub mod callback;
pub mod calls;
pub mod calls_line;
pub mod capabilities;
// The chain of ties from one thing (docs/research/link-graph.md).
pub mod chain;
pub mod clients;
pub mod capacity;
pub mod bookmarks;
pub mod capture;
pub mod changes;
pub mod checklist;
pub mod card;
pub mod consent;
pub mod codes;
pub mod compose;
pub mod composed;
// A task's conditions beside its place: in daylight, in dry weather (docs/tasks.md).
pub mod conditions;
pub mod config;
// connections: what left this device and how it went (docs/connections.md).
pub mod connections;
pub mod contracts;
pub mod coredump;
// crashlog: a crash log on every system, named at the next start (docs/crash-log.md).
pub mod crashlog;
// What goes on the error output, the system's own log, cleared of what could be the person's.
pub mod logline;
#[cfg(test)]
mod logline_tests;
pub mod dated;
pub mod dayorder;
pub mod days;
pub mod due;
pub mod ahead;
pub mod dayview;
pub mod demands;
pub mod device_kind;
pub mod device_said;
pub mod description;
pub mod dosemeals;
pub mod doses;
pub mod downloads;
pub mod draftcopies;
// draftserver: each draft's copy in its account's Drafts folder, for other mail programs (docs/client.md, "Drafts on the server").
pub mod draftserver;
pub mod dose_backs;
pub mod dose_reminders;
pub mod dose_repeats;
pub mod faces;
// fields: each data type's fields and how agents reach each one (the standing rule of 12 December 2026).
pub mod fields;
// sheets: each type's side card as a table: the field asked, its pills, its details, its editors (side cards, 23 December 2026).
pub mod sheets;
pub mod filelock;
pub mod contacts;
pub mod addressbooks;
pub mod contactbatch;
pub mod contactfilter;
pub mod contactimport;
pub mod csv;
pub mod titles;
pub mod told;
// Every thread named, so that the system's list of threads and the store's counts say whose each is.
pub mod thread_names;
// What a thread that may take long is doing, said in the log once a step lasts (a phone's alarm thread, 15 December 2026).
pub mod stages;
pub mod duplicates;
pub mod einvoice;
// Emoji taken out of the mail rows' subjects and names, on request (Settings ▸ Display).
pub mod emoji;
pub mod everywhere;
pub mod exceptions;
pub mod extensions;
pub mod features;
pub mod folders;
pub mod forged;
pub mod for_you;
pub mod frommarkup;
pub mod gestures;
pub mod github;
pub mod handed;
pub mod headers;
#[allow(clippy::manual_is_multiple_of, clippy::unit_arg)]
pub mod health;
pub mod healthsupplies;
#[cfg(test)]
mod frozen_tests;
pub mod holders;
pub mod i18n;
pub mod ids;
pub mod interop;
pub mod invoice;
// issues: the warnings and errors that need fixing, sealed (docs/issues.md).
pub mod issues;
pub mod languages;
pub mod looks;
pub mod lines;
// Errands and places: what is done elsewhere, gathered by place, never between two others (docs/tasks.md, "Errands and places").
pub mod itinerary;
// A task's or an event's place by pointer: a card's address, one of your places (docs/tasks.md, "Where").
pub mod location;
pub mod letter;
pub mod letters;
// What links reach and the tie index, kept and updated from what changed (docs/database.md, "The local index").
pub mod kept;
pub mod later;
pub mod linemerge;
pub mod links;
pub mod lookalike;
pub mod mailcache;
pub mod mailfind;
pub mod mailbox;
pub mod mailindex;
pub mod mailmoved;
pub mod mailsearch;
pub mod maildir;
pub mod matching;
pub mod mailnote;
// htmlwords: the one way from an HTML page to its words, for what agents are given and what the masks look through (docs/mcp.md).
pub mod htmlwords;
// mask: what no AI is handed as it is (codes, links that sign in, account and card numbers), for agents and the AI shield alike.
pub mod mask;
// mailpass: readers of every message kept on this device, each read once (money, topics).
pub mod mailpass;
pub mod mailsign;
pub mod mailto;
// mealtie: a cooking tied « Avant » a meal, laid in its getting-ready time (docs/tasks.md, « A cooking and its meal »).
pub mod mealtie;
// IBANs, card numbers and social security numbers hidden from what is copied out of mail.
pub mod masking;
// mms: multimedia messages sent from a computer through the phone (docs/texts.md).
pub mod mms;
pub mod money;
pub mod moneyindex;
pub mod moneylist;
pub mod moneyview;
pub mod meeting_lines;
pub mod moves;
pub mod movements;
pub mod needs;
// sleep: the nights and naps as said, the record of health in the plan (docs/health.md, « Sleep noted »).
pub mod sleep;
// readings: the body's charge a watch's service gave through an extension, one a day (docs/health.md, « Your watch's readings »).
pub mod readings;
pub mod ongoing;
// opening: an office's opening hours on its card, and the hours a task that needs an open office follows.
pub mod opening;
// hourslookup: an office's hours looked up when the person asks (the administration's directory, OpenStreetMap).
pub mod holidays;
pub mod hourslookup;
// publicservices: a public service named by a task, an appointment or a card, its hours asked of the State's directory by type and commune's code alone.
pub mod publicservices;
// communes: France's communes shipped with Sioul, so that a town becomes its code on the device.
pub mod communes;
// mapsearch: the map's search service (the contacts' map, an event's map, a lookup), its setting and its refusals.
pub mod mapsearch;
pub mod organizer;
pub mod overlaps;
pub mod ownremind;
pub mod own_time;
pub mod event_categories;
pub mod pairs;
pub mod notecard;
pub mod notes;
// notice: one notification about one thing, its class and how it is posted (docs/notifications.md).
pub mod notice;
pub mod notices;
// What a task or an event asks to pay (« À payer », docs/tasks.md).
pub mod pay;
pub mod payments;
pub mod pgp;
pub mod phonemsgs;
pub mod phones;
// A call's card: what to say first, the references, the words that confirm it in writing.
pub mod callcard;
// A project handed to someone who helps: one page made from what it holds.
pub mod dossier;
// « In writing »: the sheet and the ready sentences, kept as notes (docs/written-kit.md).
pub mod phrases;
pub mod plan;
pub mod places;
pub mod pool;
pub mod porch;
pub mod possible;
pub mod presets;
pub mod processors;
pub mod papers;
// PDF forms read, filled, signed and flattened (docs/pdf-forms.md).
pub mod pdfform;
pub mod persons;
// A person's signature as a picture: drawn, or taken from a scan (docs/pdf-forms.md).
pub mod signature;
pub mod pause;
pub mod quiet;
pub mod reach;
// receipts: the declaration view and the receipts register (docs/accounting.md, "The declaration").
pub mod receipts;
pub mod reviews;
pub mod routines;
pub mod runs;
pub mod remindkept;
pub mod remindlog;
pub mod remindpresets;
pub mod reminders;
pub mod replies;
pub mod projects;
pub mod projectview;
// Routes that make a task of each message they take (docs/notes-folder.md, "Routes that make tasks").
pub mod ridewind;
pub mod rotation;
pub mod routetasks;
pub mod reading;
// What did not reach its server, item by item (docs/client.md, "What did not reach its server").
pub mod refused;
pub mod rules;
pub mod stars;
pub mod screening;
// The sealed store: the one door through which Sioul's files are to be read and written, sealed (docs/store.md).
pub mod sealed;
/// Every file call goes through the sealed store's door through paths (docs/store.md, "Paths").
pub(crate) use sealed::files;
pub mod securitykey;
pub mod settings;
// A series that ends, and pauses during your vacations and holidays (docs/client.md).
pub mod series;
pub mod shield;
pub mod shortcuts;
pub mod sounds;
pub mod statements;
pub mod spam;
// When to start a task spread over hours (docs/tasks.md, "When to start").
pub mod spread;
pub mod standing;
/// S/MIME mail: signatures checked, others' certificates kept.
pub mod smime;
pub mod subject;
pub mod sites;
pub mod state;
pub mod storage;
pub mod stopped;
// Calendars subscribed by their web address (docs/client.md, "Calendars by their address").
pub mod subscribed;
// What a medicine needs beside the health file: its reminders' repeat, its stock ahead, its takes' meals (docs/health.md).
pub mod medicine_extras;
// The names of France's medicines by their boxes' codes, on the device (docs/supplies.md, "A box's name").
pub mod medicine_list;
pub mod medicine_returns;
// Supplies: what is used or sold, their movements, and the tasks that use them (docs/supplies.md).
pub mod supplies;
pub mod supplyneeds;
pub mod taskview;
pub mod thingsearch;
// texts: SMS phase (b), read and sent through the phone (docs/texts.md).
pub mod textpictures;
pub mod texts;
pub mod tasks;
pub mod text;
pub mod textdraft;
pub mod threads;
// Every tie Sioul knows, from both ends, in memory (docs/research/link-graph.md).
pub mod ties;
pub mod tiewindow;
pub mod uidrename;
pub mod topics;
pub mod timeline;
pub mod together;
pub mod timelog;
pub mod timereport;
pub mod today;
pub mod trust;
pub mod turns;
pub mod unsubscribe;
// Your days off, and why: one answer for every reader (docs/areas.md).
pub mod vacations;
pub mod vdir;
pub mod view;
pub mod viewdisplay;
pub mod voicemail;
pub mod ways;
pub mod weather;
pub mod whereabouts;
pub mod wind;
pub mod window;
// The wiring: "when this happens, do that" (docs/rules.md).
pub mod wiring;
pub mod words;
pub mod zone;
